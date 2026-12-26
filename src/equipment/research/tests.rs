use std::io::Write;
use std::path::Path;

use super::*;
use crate::store::Store;

/// The shape of the kit's research_example, with a key the manager does not know.
const TREE: &str = r#"{
    "tree": "m_rnd",
    "name": "EXAMPLE R&D",
    "future": 1,
    "currencies": [{"id": "m_cd", "name": "COMBAT DATA", "short": "CD", "start": 0, "cap": 500}],
    "earn": {"m_cd": {"sortie": 4, "outcome": {"victory": 6}, "grade": {"S": 10}, "max": 40}},
    "nodes": [
        {"id": "m_field", "name": "FIELD", "cost": {"m_cd": 10}},
        {"id": "m_carbine", "cost": {"m_cd": 20}, "requires": "m_field", "unlocks": ["m_extra"]}
    ]
}"#;

const TREE_REL: &str = "data/research/m.json";
const GUN: &str = "data/equipment/guns/g.json";
const RACK: &str = "data/equipment/racks/r.json";
const TSF: &str = "tsf/own/tsf.json";
const MODELS: &str = "patches/m/data/tsf_models.json";

const FILES: [(&str, &str); 6] = [
    ("mod.json", r#"{"id":"m","name":"My mod","version":"1"}"#),
    (TREE_REL, TREE),
    (GUN, r#"{"name":"Gun","future":2}"#),
    (RACK, r#"{"name":"Rack","requires_tech":"m_field"}"#),
    (TSF, r#"{"id":"own","name":"Own TSF","future":3}"#),
    (
        "data/equipment/guns/type87v3.json",
        r#"{"name":"AC Type 87"}"#,
    ),
];

fn scan(root: &Path) -> StoreMod {
    let scan = Store::new(root.to_path_buf()).scan().unwrap();
    scan.mods.into_iter().next().unwrap()
}

fn folder_mod(root: &Path) -> StoreMod {
    for (rel, body) in FILES {
        let path = root.join("m").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    scan(root)
}

fn zip_mod(root: &Path) -> StoreMod {
    let file = fs::File::create(root.join("m.zip")).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    for (rel, body) in FILES {
        zip.start_file(rel, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    scan(root)
}

fn tree_item() -> ItemRef {
    ItemRef {
        mod_id: "m".into(),
        kind: Kind::Research,
        rel: TREE_REL.into(),
    }
}

fn target(m: &StoreMod, name: &str) -> LockTarget {
    let found = lockables(m, &BTreeMap::new()).unwrap();
    let lockable = found.into_iter().find(|l| l.name == name).expect(name);
    lockable.target
}

fn json(m: &StoreMod, rel: &str) -> Value {
    serde_json::from_slice(&read(m, rel).unwrap()).unwrap()
}

/// The tree with a new cost, and locks on a gun, the mod's machine and a built-in one.
fn edit(m: &StoreMod) -> (Vec<u8>, Vec<u8>, Locks) {
    let opened = read(m, TREE_REL).unwrap();
    let mut doc = Document::parse(&opened).unwrap();
    let cost = serde_json::json!({"m_cd": 30});
    doc.entry_mut("nodes", 1)
        .unwrap()
        .insert("cost".into(), cost);
    let locks = Locks::from([
        (target(m, "g"), Some("m_carbine".into())),
        (target(m, "r"), None),
        (target(m, "Own TSF"), Some("m_extra".into())),
        (target(m, "TYPE-94 SHIRANUI"), Some("m_field".into())),
    ]);
    (opened, doc.to_bytes(), locks)
}

fn saves_the_tree_and_the_items(make: fn(&Path) -> StoreMod) {
    let t = tempfile::tempdir().unwrap();
    let store = t.path().join("store");
    fs::create_dir_all(&store).unwrap();
    let m = make(&store);
    let backups = Backups::new(t.path().join("backups"));
    let (opened, new, locks) = edit(&m);
    backups
        .save_tree(&m, &tree_item(), &opened, &new, &locks)
        .unwrap();

    let tree = json(&m, TREE_REL);
    assert_eq!(tree["nodes"][1]["cost"]["m_cd"], 30);
    assert_eq!(tree["nodes"][1]["requires"], "m_field");
    assert_eq!(tree["future"], 1);
    assert_eq!(json(&m, GUN)["requires_tech"], "m_carbine");
    assert_eq!(json(&m, GUN)["future"], 2);
    assert!(json(&m, RACK).get("requires_tech").is_none());
    assert_eq!(json(&m, TSF)["requires_tech"], "m_extra");
    assert_eq!(json(&m, TSF)["future"], 3);
    assert_eq!(json(&m, MODELS)["requires_tech"]["t94"], "m_field");
}

#[test]
fn a_folder_mod_gets_the_tree_and_the_items() {
    saves_the_tree_and_the_items(folder_mod);
}

#[test]
fn a_zip_mod_gets_the_tree_and_the_items() {
    saves_the_tree_and_the_items(zip_mod);
}

#[test]
fn a_failed_write_changes_no_file() {
    let t = tempfile::tempdir().unwrap();
    let store = t.path().join("store");
    let m = folder_mod(&store);
    let backups = Backups::new(t.path().join("backups"));
    let (opened, new, locks) = edit(&m);
    let before: Vec<Vec<u8>> = [GUN, RACK, TSF, TREE_REL]
        .map(|rel| read(&m, rel).unwrap())
        .into();
    // The tree is written last, so every other file has changed by the time it fails.
    let path = m.path.join(TREE_REL);
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions.clone()).unwrap();

    let result = backups.save_tree(&m, &tree_item(), &opened, &new, &locks);

    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
    assert!(result.is_err());
    let after: Vec<Vec<u8>> = [GUN, RACK, TSF, TREE_REL]
        .map(|rel| read(&m, rel).unwrap())
        .into();
    assert_eq!(after, before);
    assert!(!m.path.join(MODELS).exists());
}

#[test]
fn a_tree_changed_on_disk_or_an_unreadable_item_stops_the_save() {
    let t = tempfile::tempdir().unwrap();
    let store = t.path().join("store");
    let m = folder_mod(&store);
    let backups = Backups::new(t.path().join("backups"));
    let (opened, new, locks) = edit(&m);
    let stale = backups.save_tree(&m, &tree_item(), b"{}", &new, &locks);
    assert!(matches!(stale, Err(Error::ChangedOnDisk { .. })));

    fs::write(m.path.join(TSF), "not json").unwrap();
    assert!(
        backups
            .save_tree(&m, &tree_item(), &opened, &new, &locks)
            .is_err()
    );
    assert_eq!(read(&m, TREE_REL).unwrap(), opened);
    assert!(json(&m, GUN).get("requires_tech").is_none());

    fs::remove_file(m.path.join(TSF)).unwrap();
    let gone = backups.save_tree(&m, &tree_item(), &opened, &new, &locks);
    assert!(matches!(gone, Err(Error::ChangedOnDisk { .. })));
    assert!(!m.path.join(TSF).exists());
}

#[test]
fn what_can_be_locked_leaves_out_what_the_game_never_locks() {
    let t = tempfile::tempdir().unwrap();
    let m = folder_mod(&t.path().join("store"));
    let found = lockables(&m, &BTreeMap::new()).unwrap();
    let named: Vec<&str> = found.iter().map(|l| l.name.as_str()).collect();
    assert!(named.contains(&"Own TSF"));
    assert!(named.contains(&"TYPE-94 SHIRANUI"));
    assert!(!named.contains(&"type87v3"));
    assert!(
        !found
            .iter()
            .any(|l| l.target.key.last().is_some_and(|k| k == "f4"))
    );
    let rack = found.iter().find(|l| l.name == "r").unwrap();
    assert_eq!(rack.tech.as_deref(), Some("m_field"));
}

#[test]
fn a_tree_is_added_once() {
    let t = tempfile::tempdir().unwrap();
    let store = t.path().join("store");
    fs::create_dir_all(store.join("m")).unwrap();
    fs::write(store.join("m/mod.json"), FILES[0].1).unwrap();
    let m = scan(&store);
    let item = add_tree(&m).unwrap();
    assert_eq!(items(&m).unwrap(), std::slice::from_ref(&item));
    assert_eq!(json(&m, &item.rel)["name"], "My mod");

    fs::write(m.path.join(&item.rel), TREE).unwrap();
    add_tree(&m).unwrap();
    assert_eq!(json(&m, &item.rel)["future"], 1);
}

#[test]
fn a_patch_of_the_games_tree_has_no_research_page() {
    let t = tempfile::tempdir().unwrap();
    let m = folder_mod(&t.path().join("store"));
    let patch = m.path.join("patches/m/data/research/base.json");
    fs::create_dir_all(patch.parent().unwrap()).unwrap();
    fs::write(patch, r#"{"nodes":{"__merge_by_id":[{"id":"m_patched"}]}}"#).unwrap();
    let kinds: Vec<Kind> = items(&m)
        .unwrap()
        .into_iter()
        .filter(|i| i.rel.starts_with("patches/"))
        .map(|i| i.kind)
        .collect();
    assert_eq!(kinds, [Kind::Other]);
    let research = Research::of(&trees(&m), None);
    assert!(research.nodes().any(|(id, _)| id == "m_patched"));
}

fn tree(mod_id: &str, body: &str) -> Tree {
    Tree {
        mod_id: mod_id.into(),
        rel: format!("data/research/{mod_id}.json"),
        values: serde_json::from_str(body).unwrap(),
    }
}

fn problems(nodes: &str) -> Vec<Problem> {
    let other = tree("lib", r#"{"currencies":[{"id":"lib_cd","name":"DATA"}]}"#);
    let draft = format!(r#"{{"currencies":[{{"id":"m_cd"}}],"nodes":{nodes}}}"#);
    let draft = Document::parse(draft.as_bytes()).unwrap();
    let research = Research::of(&[other], Some(("m", TREE_REL, &draft)));
    research.problems("m", &draft)
}

#[test]
fn mistakes_and_other_mods_points_are_found() {
    let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for (nodes, expected) in [
        (
            r#"[{"id":"a","cost":{"m_cd":1}},{"id":"b","requires":["a"]}]"#,
            vec![],
        ),
        (
            r#"[{"id":"a","cost":{"gone":1}}]"#,
            vec![Problem::UnknownPoints {
                node: "a".into(),
                points: "gone".into(),
            }],
        ),
        (
            r#"[{"id":"a","requires":"gone"}]"#,
            vec![Problem::MissingNode {
                node: "a".into(),
                wanted: "gone".into(),
            }],
        ),
        (
            r#"[{"id":"a","requires":["a"]}]"#,
            vec![Problem::Loop(ids(&["a"]))],
        ),
        (
            r#"[{"id":"a","requires":["b"]},{"id":"b","requires":["a"]}]"#,
            vec![Problem::Loop(ids(&["a", "b"]))],
        ),
        (
            r#"[{"id":"a","requires":["b"]},{"id":"b","requires":["c"]},{"id":"c","requires":["a"]},
                {"id":"d","requires":["a"]}]"#,
            vec![Problem::Loop(ids(&["a", "b", "c"]))],
        ),
        (
            r#"[{"id":"a","cost":{"lib_cd":1}},{"id":"b","cost":{"lib_cd":2}}]"#,
            vec![Problem::OtherModsPoints {
                points: "lib_cd".into(),
                mod_id: "lib".into(),
            }],
        ),
    ] {
        assert_eq!(problems(nodes), expected, "{nodes}");
    }
}

#[test]
fn a_fresh_id_is_one_no_tree_uses_and_fits_the_kit() {
    let taken = tree("m", r#"{"nodes":[{"id":"my_mod_node1"}]}"#);
    let research = Research::of(&[taken], None);
    assert_eq!(research.fresh_id("My Mod", "node"), "my_mod_node2");
    assert_eq!(research.fresh_id(&"x".repeat(60), "points").len(), 40);
}
