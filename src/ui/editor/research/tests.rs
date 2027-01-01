use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ndiv_mod_manager::equipment::{self, Kind, LockTarget};
use ndiv_mod_manager::store::Store;

use super::super::test_page::Page;
use super::*;

const TREE: &str = r#"{
    "currencies": [{"id": "m_cd", "name": "COMBAT DATA", "short": "CD"}],
    "earn": {"m_cd": {"sortie": 4}},
    "nodes": [{"id": "m_field", "name": "FIELD", "cost": {"m_cd": 10, "lib_xp": 1}}]
}"#;

struct Shown {
    page: Page,
    locks: Rc<RefCell<Locks>>,
    edit: Rc<RefCell<ManifestEdit>>,
}

fn manifest(json: &str) -> ModManifest {
    ModManifest::parse(json.as_bytes()).unwrap()
}

/// The page of mod `m`'s tree, beside `lib`, whose points one node costs.
fn page(game_version: Option<&'static str>) -> Shown {
    page_of(TREE, None, game_version)
}

/// The same with `tree` as `m`'s saved file, and `held` as what already unlocks the Carbine.
fn page_of(
    tree: &'static str,
    held: Option<&'static str>,
    game_version: Option<&'static str>,
) -> Shown {
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib/data/research");
    std::fs::create_dir_all(&lib).unwrap();
    let own = dir.path().join("m/data/research");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(
        dir.path().join("m/mod.json"),
        r#"{"id":"m","name":"Mine","version":"1"}"#,
    )
    .unwrap();
    std::fs::write(own.join("m.json"), tree).unwrap();
    std::fs::write(
        dir.path().join("lib/mod.json"),
        r#"{"id":"lib","name":"Library","version":"1"}"#,
    )
    .unwrap();
    std::fs::write(
        lib.join("lib.json"),
        r#"{"currencies":[{"id":"lib_xp","name":"FIELD NOTES"}],
            "nodes":[{"id":"lib_radar","name":"RADAR","unlocks":"lib_alias"}]}"#,
    )
    .unwrap();
    let scan = Store::new(dir.path().to_path_buf()).scan().unwrap();
    let trees: Vec<Tree> = scan.mods.iter().flat_map(equipment::trees).collect();
    let me = manifest(r#"{"id":"m","name":"Mine","version":"1"}"#);
    let library = scan.mods.iter().find(|m| m.manifest.id == "lib");
    let library = library.unwrap().manifest.clone();
    let item = ItemRef {
        mod_id: "m".into(),
        kind: Kind::Research,
        rel: "data/research/m.json".into(),
    };
    let lockables = [Lockable {
        target: LockTarget {
            rel: "data/equipment/guns/g.json".into(),
            key: vec!["requires_tech".into()],
        },
        name: "Carbine".into(),
        tech: held.map(str::to_owned),
    }];
    let lockables = BTreeMap::from([("m".to_owned(), Vec::from(lockables))]);
    let locks = Rc::new(RefCell::new(Locks::new()));
    let edit = Rc::new(RefCell::new(ManifestEdit::default()));
    let (drawn_locks, drawn_edit) = (locks.clone(), edit.clone());
    let doc = Document::parse(tree.as_bytes()).unwrap();
    let page = Page::new(doc, move |ui, doc| {
        let mods = [&me, &library];
        let shared = Shared {
            item: &item,
            trees: &trees,
            lockables: &lockables,
            mods: &mods,
            saved: Some(&me),
        };
        let (mut locks, mut edit) = (drawn_locks.borrow_mut(), drawn_edit.borrow_mut());
        cards(ui, &shared, doc, &mut locks, &mut edit, game_version);
    });
    Shown { page, locks, edit }
}

#[test]
fn costs_name_points_in_full_and_name_the_other_mod() {
    let mut shown = page(None);
    assert!(shown.page.shows("COMBAT DATA"));
    assert!(shown.page.shows(&text::from_mod("FIELD NOTES", "Library")));
    let found = shown.page.frame(vec![]);
    let add_points = found.iter().find(|(words, _)| words == text::add_points());
    let points_end = add_points.unwrap().1.y;
    // Below the points table, no cost or earn row uses the short name.
    assert!(
        !found
            .iter()
            .any(|(words, at)| words == "CD" && at.y > points_end)
    );
}

#[test]
fn add_to_needs_adds_the_mod_and_drops_the_note() {
    let mut shown = page(None);
    let note = text::points_from("FIELD NOTES", "Library");
    assert!(shown.page.shows(&note));
    shown.page.click(text::add_to_needs());
    assert_eq!(shown.edit.borrow().requires, Some(vec!["lib".to_owned()]));
    assert!(!shown.page.shows(&note));
}

#[test]
fn an_unlock_is_picked_and_taken_away_without_leaving_a_change() {
    let mut shown = page(None);
    // The lowest "Add…" is the node's Unlocks, under its Needs.
    shown.page.click_lowest(text::add_more());
    shown.page.click("Carbine");
    let picked: Vec<Option<String>> = shown.locks.borrow().values().cloned().collect();
    assert_eq!(picked, [Some("m_field".to_owned())]);
    shown.page.click("Carbine  ×");
    assert!(shown.locks.borrow().is_empty());
}

#[test]
fn a_new_node_gets_the_mods_id_and_a_new_points_row_too() {
    let mut shown = page(None);
    shown.page.click(text::add_node());
    shown.page.click(text::add_points());
    assert_eq!(shown.page.doc.entries("nodes")[1]["id"], "m_node1");
    assert_eq!(shown.page.doc.entries("currencies")[1]["id"], "m_points1");
}

#[test]
fn drawing_the_page_changes_nothing() {
    let mut shown = page(None);
    shown.page.frame(vec![]);
    assert_eq!(shown.page.doc, Document::parse(TREE.as_bytes()).unwrap());
}

#[test]
fn an_old_game_is_named() {
    let old = text::old_research("0.7.9", game::RESEARCH_SINCE);
    assert!(page(Some("0.7.9")).page.shows(&old));
    let new = text::old_research("0.7.10", game::RESEARCH_SINCE);
    assert!(!page(Some("0.7.10")).page.shows(&new));
}

#[test]
fn a_deleted_id_is_not_given_to_a_new_row() {
    let saved = r#"{
        "currencies": [{"id": "m_points1"}],
        "nodes": [{"id": "m_node1", "cost": {"m_points1": 10}}]
    }"#;
    let mut shown = page_of(saved, None, None);
    // The points' button is the highest, then the node's.
    shown.page.click("×");
    shown.page.click(text::add_points());
    assert_eq!(shown.page.doc.entries("currencies")[0]["id"], "m_points2");
    shown.page.doc.remove_entry("nodes", 0);
    shown.page.click(text::add_node());
    assert_eq!(shown.page.doc.entries("nodes")[0]["id"], "m_node2");
}

#[test]
fn an_id_that_is_only_referred_to_is_not_given_out() {
    let saved = r#"{"nodes": [{"id": "m_a", "cost": {"m_points1": 1}, "requires": "m_node1"}]}"#;
    let mut shown = page_of(saved, Some("m_node2"), None);
    shown.page.click(text::add_points());
    shown.page.click(text::add_node());
    assert_eq!(shown.page.doc.entries("currencies")[0]["id"], "m_points2");
    assert_eq!(shown.page.doc.entries("nodes")[1]["id"], "m_node3");
}

#[test]
fn the_unlocks_menu_names_the_node_that_holds_an_item() {
    let other_mods = text::from_mod("RADAR", "Library");
    for (held, node) in [
        ("m_other", "OTHER"),
        ("lib_radar", other_mods.as_str()),
        ("lib_alias", other_mods.as_str()),
    ] {
        let saved = r#"{"nodes": [{"id": "m_other", "name": "OTHER"}, {"id": "m_a"}]}"#;
        let mut shown = page_of(saved, Some(held), None);
        // The lowest "Add…" is the last node's Unlocks.
        shown.page.click_lowest(text::add_more());
        let marked = text::locked_by("Carbine", node);
        assert!(shown.page.shows(&marked), "{held}");
        shown.page.click(&marked);
        let picked: Vec<Option<String>> = shown.locks.borrow().values().cloned().collect();
        assert_eq!(picked, [Some("m_a".to_owned())]);
    }
}
