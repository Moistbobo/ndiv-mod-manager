use std::fs;

use ndiv_mod_manager::equipment::{
    self, Backups, Document, Kind, PendingSounds, SERVO_STRAIN_FILE,
};
use ndiv_mod_manager::store::{ModKind, StoreMod};
use serde_json::json;

fn mod_at(root: &std::path::Path) -> StoreMod {
    let path = root.join("store/mine");
    fs::create_dir_all(&path).unwrap();
    let manifest = r#"{"id":"mine","name":"Mine","version":"1","game_version":"0.7.10"}"#;
    fs::write(path.join("mod.json"), manifest).unwrap();
    StoreMod {
        manifest: serde_json::from_str(manifest).unwrap(),
        path,
        kind: ModKind::Folder,
    }
}

#[test]
fn an_added_patch_is_saved_with_only_the_change() {
    let t = tempfile::tempdir().unwrap();
    let m = mod_at(t.path());
    let item = equipment::add_patch(&m, SERVO_STRAIN_FILE).unwrap();
    assert_eq!(item.kind, Kind::Strain);
    assert_eq!(item.rel, "patches/mine/data/servo_strain.json");
    assert_eq!(equipment::items(&m).unwrap(), std::slice::from_ref(&item));

    let original = equipment::read(&m, &item.rel).unwrap();
    let mut doc = Document::parse(&original).unwrap();
    doc.set_strain(&["moves", "vault", "strain"], 40.into(), Some(&25.into()));
    Backups::new(t.path().join("backups"))
        .save(&m, &item, &original, &doc.to_bytes(), &PendingSounds::new())
        .unwrap();
    let written = fs::read(m.path.join(&item.rel)).unwrap();
    println!("{}", String::from_utf8_lossy(&written));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&written).unwrap(),
        json!({"moves": {"vault": {"strain": 40}}})
    );
}

#[test]
fn a_whole_file_is_listed_too() {
    let t = tempfile::tempdir().unwrap();
    let m = mod_at(t.path());
    fs::create_dir_all(m.path.join("data")).unwrap();
    fs::write(m.path.join(SERVO_STRAIN_FILE), "{}").unwrap();
    let items = equipment::items(&m).unwrap();
    assert_eq!(items[0].kind, Kind::Strain);
    assert!(!items[0].is_patch());
}
