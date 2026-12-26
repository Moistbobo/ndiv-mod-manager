use std::cell::RefCell;
use std::rc::Rc;

use ndiv_mod_manager::equipment::{Kind, LockTarget};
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
    let dir = tempfile::tempdir().unwrap();
    let lib = dir.path().join("lib/data/research");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(
        dir.path().join("lib/mod.json"),
        r#"{"id":"lib","name":"Library","version":"1"}"#,
    )
    .unwrap();
    std::fs::write(
        lib.join("lib.json"),
        r#"{"currencies":[{"id":"lib_xp","name":"FIELD NOTES"}]}"#,
    )
    .unwrap();
    let scan = Store::new(dir.path().to_path_buf()).scan().unwrap();
    let trees: Vec<Tree> = scan.mods.iter().flat_map(equipment::trees).collect();
    let me = manifest(r#"{"id":"m","name":"Mine","version":"1"}"#);
    let library = scan.mods[0].manifest.clone();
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
        tech: None,
    }];
    let locks = Rc::new(RefCell::new(Locks::new()));
    let edit = Rc::new(RefCell::new(ManifestEdit::default()));
    let (drawn_locks, drawn_edit) = (locks.clone(), edit.clone());
    let doc = Document::parse(TREE.as_bytes()).unwrap();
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
