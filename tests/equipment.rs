use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use ndiv_mod_manager::Error;
use ndiv_mod_manager::deploy::Deployment;
use ndiv_mod_manager::equipment::{self, Backup, Backups, Document, ItemRef, Kind, STATS};
use ndiv_mod_manager::store::{Store, StoreMod};

const GUN: &str = "data/equipment/guns/g.json";
const ORIGINAL: &[u8] = br#"{"name":"G","points":{"muzzle":[0,1.5,-18.98]},"future":{"x":1},"stats":{"rate":20,"dmg":8.0}}"#;

fn manifest(id: &str) -> String {
    format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#)
}

fn make_zip(path: &Path) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in [
        ("mod.json", manifest("zipmod").as_bytes()),
        (GUN, ORIGINAL),
        ("assets/model.glb", &[7u8; 4096][..]),
        ("data/equipment/shields/s.json", b"{}"),
        ("data/equipment/guns/readme.txt", b"no"),
        ("data/equipment/guns/deeper/x.json", b"{}"),
    ] {
        z.start_file(name, opts).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
}

struct Fixture {
    tmp: tempfile::TempDir,
    store: Store,
    backups: Backups,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(store_dir.join("foldermod/data/equipment/guns")).unwrap();
    fs::write(store_dir.join("foldermod/mod.json"), manifest("foldermod")).unwrap();
    fs::write(store_dir.join("foldermod").join(GUN), ORIGINAL).unwrap();
    make_zip(&store_dir.join("zipmod.zip"));
    Fixture {
        store: Store::new(store_dir),
        backups: Backups::new(tmp.path().join("backups")),
        tmp,
    }
}

impl Fixture {
    fn get(&self, id: &str) -> (StoreMod, ItemRef) {
        let m = self.store.scan().unwrap().mods;
        let m = m.into_iter().find(|m| m.manifest.id == id).unwrap();
        let item = equipment::items(&m).unwrap().remove(0);
        (m, item)
    }
}

fn with_rate(bytes: &[u8], rate: f64) -> Vec<u8> {
    let mut doc = Document::parse(bytes).unwrap();
    doc.set_stat(&STATS[0], Some(rate));
    doc.to_bytes()
}

#[test]
fn lists_only_item_files_guns_first() {
    let f = fixture();
    let (m, _) = f.get("zipmod");
    let found: Vec<(Kind, String)> = equipment::items(&m)
        .unwrap()
        .iter()
        .map(|i| (i.kind, i.id().to_owned()))
        .collect();
    assert_eq!(found, [(Kind::Gun, "g".into()), (Kind::Shield, "s".into())]);
}

#[test]
fn an_edit_keeps_everything_it_did_not_touch() {
    let text = String::from_utf8(with_rate(ORIGINAL, 30.0)).unwrap();
    let after: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut before: serde_json::Value = serde_json::from_slice(ORIGINAL).unwrap();
    before["stats"]["rate"] = 30.0.into();
    assert_eq!(after, before);
    let order: Vec<_> = ["name", "points", "future", "stats"]
        .iter()
        .map(|k| text.find(&format!("\"{k}\"")).unwrap())
        .collect();
    assert!(order.is_sorted(), "{text}");
}

#[test]
fn resetting_every_stat_drops_the_block_and_matches_a_file_without_one() {
    let bare = Document::parse(br#"{"name":"G"}"#).unwrap();
    let mut doc = bare.clone();
    doc.set_stat(&STATS[0], Some(30.0));
    doc.set_sound("fire", "ac57");
    assert_ne!(doc, bare);
    doc.set_stat(&STATS[0], None);
    doc.set_sound("fire", "");
    assert_eq!(doc, bare);
}

#[test]
fn defaults_depend_on_the_hands_and_the_game_limits_apply() {
    let one = Document::parse(b"{}").unwrap();
    let two = Document::parse(br#"{"points":{"two_hand":true}}"#).unwrap();
    assert_eq!((one.effective("dmg"), two.effective("dmg")), (1.5, 2.5));
    let shotgun = Document::parse(br#"{"stats":{"pellets":8,"rate":30,"dmg":1000}}"#).unwrap();
    assert_eq!(shotgun.effective("rate"), 5.0);
    assert_eq!(shotgun.effective("dmg"), 20.0);
}

#[test]
fn save_and_restore_in_a_folder_and_in_a_zip() {
    let f = fixture();
    for id in ["foldermod", "zipmod"] {
        let (m, item) = f.get(id);
        let first = with_rate(ORIGINAL, 25.0);
        f.backups.save(&m, &item, ORIGINAL, &first).unwrap();
        assert_eq!(equipment::read(&m, GUN).unwrap(), first);
        let second = with_rate(&first, 30.0);
        f.backups.save(&m, &item, &first, &second).unwrap();
        // The original stays the one from before the first save.
        let Backup::Edited { original } = f.backups.state(&item, &second) else {
            panic!("{id}: not marked as edited");
        };
        assert_eq!(original, ORIGINAL);
        f.backups.save(&m, &item, &second, &original).unwrap();
        assert_eq!(equipment::read(&m, GUN).unwrap(), ORIGINAL);
        assert_eq!(f.backups.state(&item, ORIGINAL), Backup::Untouched);
    }
    assert!(!f.store.root().join("zipmod.zip.tmp").exists());
    let zip = fs::File::open(f.store.root().join("zipmod.zip")).unwrap();
    let mut zip = zip::ZipArchive::new(zip).unwrap();
    assert_eq!(zip.len(), 6);
    let mut model = Vec::new();
    zip.by_name("assets/model.glb")
        .unwrap()
        .read_to_end(&mut model)
        .unwrap();
    assert_eq!(model, [7u8; 4096]);
}

#[test]
fn a_rebuilt_mod_is_noticed_and_becomes_the_new_original() {
    let f = fixture();
    let (m, item) = f.get("foldermod");
    let edited = with_rate(ORIGINAL, 25.0);
    f.backups.save(&m, &item, ORIGINAL, &edited).unwrap();
    let rebuilt = with_rate(ORIGINAL, 1.0);
    fs::write(m.path.join(GUN), &rebuilt).unwrap();
    assert_eq!(f.backups.state(&item, &rebuilt), Backup::Overwritten);

    let stale = f.backups.save(&m, &item, &edited, &with_rate(&edited, 9.0));
    assert!(matches!(stale, Err(Error::ChangedOnDisk { .. })));
    assert_eq!(equipment::read(&m, GUN).unwrap(), rebuilt);

    let again = with_rate(&rebuilt, 12.0);
    f.backups.save(&m, &item, &rebuilt, &again).unwrap();
    assert_eq!(
        f.backups.state(&item, &again),
        Backup::Edited { original: rebuilt }
    );
}

#[test]
fn a_hard_linked_zip_reaches_the_game_at_the_next_sync() {
    let f = fixture();
    let mods_dir = f.tmp.path().join("game/mods");
    let dep = Deployment::new(&mods_dir, f.tmp.path().join("deployed.json"));
    let on = BTreeSet::from(["zipmod".to_string()]);
    let (m, item) = f.get("zipmod");
    dep.sync_enabled(std::slice::from_ref(&m), &on).unwrap();

    let edited = with_rate(ORIGINAL, 25.0);
    f.backups.save(&m, &item, ORIGINAL, &edited).unwrap();
    let report = dep.sync_enabled(std::slice::from_ref(&m), &on).unwrap();
    assert!(report.apply.refused.is_empty() && report.apply.failed.is_empty());

    let mut in_game = m.clone();
    in_game.path = mods_dir.join("zipmod.zip");
    assert_eq!(equipment::read(&in_game, GUN).unwrap(), edited);
}
