use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ndiv_mod_manager::equipment::{self, Backup, Backups, Document, ItemRef, Kind, PendingSounds};
use ndiv_mod_manager::manifest::{ManifestEdit, ModManifest};
use ndiv_mod_manager::model::{self, Source};
use ndiv_mod_manager::store::{ModKind, Store, StoreMod, read_manifest};

const GUN: &str = "data/equipment/guns/g.json";
const ORIGINAL: &[u8] = br#"{"name":"G","stats":{"rate":20}}"#;

const LIMIT_MANIFEST_BYTES: usize = 1024 * 1024;
const LIMIT_ENTRY_BYTES: usize = 16 * 1024 * 1024;
const LIMIT_MODEL_BYTES: usize = 128 * 1024 * 1024;
const LIMIT_ENTRIES: usize = 10_000;

fn manifest(id: &str) -> String {
    format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#)
}

fn start_file(z: &mut zip::ZipWriter<fs::File>, name: &str, bytes: &[u8]) {
    z.start_file(name, zip::write::SimpleFileOptions::default())
        .unwrap();
    z.write_all(bytes).unwrap();
}

fn start_zeros(z: &mut zip::ZipWriter<fs::File>, name: &str, len: usize) {
    let options = zip::write::SimpleFileOptions::default().compression_level(Some(1));
    z.start_file(name, options).unwrap();
    let chunk = [0_u8; 64 * 1024];
    let mut left = len;
    while left > 0 {
        let n = left.min(chunk.len());
        z.write_all(&chunk[..n]).unwrap();
        left -= n;
    }
}

fn hostile_zip(path: &Path) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let entries: [(&str, Vec<u8>); 8] = [
        ("mod.json", manifest("evil").into_bytes()),
        (GUN, ORIGINAL.to_vec()),
        ("../../escape.txt", b"bad".to_vec()),
        ("..\\..\\escape.txt", b"bad".to_vec()),
        ("/abs/path/escape.txt", b"bad".to_vec()),
        ("C:/drive/escape.txt", b"bad".to_vec()),
        (
            "data/equipment/guns/..\\..\\..\\..\\escape.json",
            b"bad".to_vec(),
        ),
        ("assets\\..\\..\\outside.glb", b"bad".to_vec()),
    ];
    for (name, bytes) in entries {
        start_file(&mut z, name, &bytes);
    }
    let options = zip::write::SimpleFileOptions::default();
    z.add_symlink("assets/link.glb", "../../outside", options)
        .unwrap();
    z.add_symlink("assets\\..\\link.glb", "../../outside", options)
        .unwrap();
    z.finish().unwrap();
}

fn scan_mod(store: &Store, id: &str) -> StoreMod {
    store
        .scan()
        .unwrap()
        .mods
        .into_iter()
        .find(|m| m.manifest.id == id)
        .unwrap()
}

fn files_under(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out
}

fn escaped_files(root: &Path) -> Vec<PathBuf> {
    files_under(root)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.contains("escape"))
        })
        .collect()
}

fn authored(author: &str) -> ManifestEdit {
    ManifestEdit {
        author: Some(author.into()),
        ..Default::default()
    }
}

#[test]
fn lists_ignore_hostile_names_and_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    hostile_zip(&store_dir.join("evil.zip"));

    let store = Store::new(&store_dir);
    let m = scan_mod(&store, "evil");
    let files: BTreeSet<String> = m.list_files().unwrap().into_iter().collect();
    assert_eq!(
        files,
        BTreeSet::from(["mod.json".to_string(), GUN.to_string()])
    );

    let found = equipment::items(&m).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].rel, GUN);
    assert_eq!(found[0].kind, Kind::Gun);
}

#[test]
fn hostile_paths_are_not_read() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(store_dir.join("foldermod/data/equipment/guns")).unwrap();
    fs::write(store_dir.join("foldermod/mod.json"), manifest("foldermod")).unwrap();
    fs::write(store_dir.join("foldermod").join(GUN), ORIGINAL).unwrap();
    hostile_zip(&store_dir.join("evil.zip"));

    let store = Store::new(&store_dir);
    let hostile = [
        "../../escape.txt",
        "..\\..\\escape.txt",
        "/abs/path/escape.txt",
        "C:/drive/escape.txt",
        "assets\\..\\..\\outside.glb",
    ];
    for id in ["evil", "foldermod"] {
        let m = scan_mod(&store, id);
        for rel in hostile {
            assert!(equipment::read(&m, rel).is_err(), "{id}: {rel}");
        }
    }

    let m = scan_mod(&store, "evil");
    let pending = PendingSounds::new();
    for bad in [
        "res://../escape.glb",
        "res:///abs/path/escape.txt",
        "res://C:/drive/escape.txt",
        "res://..\\..\\escape.glb",
        "res://assets\\..\\..\\outside.glb",
    ] {
        assert_eq!(
            equipment::model_source(&m, bad, None).unwrap(),
            None,
            "model: {bad}"
        );
        assert_eq!(
            equipment::sound_bytes(&m, bad, &pending, None, None).unwrap(),
            None,
            "sound: {bad}"
        );
    }
}

#[test]
fn editing_a_hostile_zip_writes_nothing_outside() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    hostile_zip(&store_dir.join("evil.zip"));

    let store = Store::new(&store_dir);
    let m = scan_mod(&store, "evil");
    let item = equipment::items(&m).unwrap().remove(0);
    let backups = Backups::new(tmp.path().join("backups"));
    let opened = equipment::read(&m, &item.rel).unwrap();
    let mut doc = Document::parse(&opened).unwrap();
    doc.set_text("name", "Edited");
    let edited = doc.to_bytes();
    backups
        .save(&m, &item, &opened, &edited, &PendingSounds::new())
        .unwrap();
    backups.set_manifest(&m, &authored("Someone")).unwrap();
    assert_eq!(equipment::read(&m, &item.rel).unwrap(), edited);

    let backups_root = tmp.path().join("backups").join("evil");
    assert!(backups_root.join(format!("{GUN}.orig")).is_file());
    assert!(backups_root.join(format!("{GUN}.saved")).is_file());
    assert!(backups_root.join("mod.json.orig").is_file());

    let archive_file = fs::File::open(&m.path).unwrap();
    let mut archive = zip::ZipArchive::new(archive_file).unwrap();
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        assert!(entry.is_file(), "{name} is not a regular file");
        assert!(
            !name.contains("..")
                && !name.starts_with('/')
                && !name.contains('\\')
                && !name.contains(':'),
            "{name}"
        );
        assert_ne!(name, "assets/link.glb");
    }
    assert!(escaped_files(tmp.path()).is_empty());
}

#[test]
fn backup_rejects_unsafe_item_rel() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    let rel = "data/equipment/guns/..\\..\\..\\..\\escape.json";
    let zip_path = store_dir.join("evil.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    start_file(&mut z, "mod.json", manifest("evil").as_bytes());
    start_file(&mut z, rel, br#"{"name":"Escape"}"#);
    z.finish().unwrap();

    let store = Store::new(&store_dir);
    let m = scan_mod(&store, "evil");
    let item = ItemRef {
        mod_id: "evil".into(),
        kind: Kind::Gun,
        rel: rel.into(),
    };
    let backups = Backups::new(tmp.path().join("backups"));
    let opened = br#"{"name":"Escape"}"#;
    assert_eq!(backups.state(&item, opened), Backup::Untouched);
    assert!(
        backups
            .save(
                &m,
                &item,
                opened,
                br#"{"name":"Edited"}"#,
                &PendingSounds::new()
            )
            .is_err()
    );
    assert!(backups.make_default(&item).is_err());
    assert!(escaped_files(tmp.path()).is_empty());
}

#[test]
fn symlink_manifest_is_not_read_as_mod_json() {
    let tmp = tempfile::tempdir().unwrap();
    let zip_path = tmp.path().join("link.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    z.add_symlink(
        "mod.json",
        manifest("linked"),
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    z.finish().unwrap();
    assert!(read_manifest(&zip_path).is_err());
}

#[test]
fn oversized_manifest_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    let zip_path = store_dir.join("big-manifest.zip");
    let padding = "a".repeat(LIMIT_MANIFEST_BYTES + 1);
    let json = format!(r#"{{"id":"big","name":"big","version":"1","description":"{padding}"}}"#);
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    start_file(&mut z, "mod.json", json.as_bytes());
    z.finish().unwrap();

    assert!(read_manifest(&zip_path).is_err());
    let scan = Store::new(&store_dir).scan().unwrap();
    assert!(scan.mods.is_empty());
    assert_eq!(scan.problems.len(), 1);
}

#[test]
fn oversized_entries_are_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    let zip_path = store_dir.join("big-entries.zip");
    let model_entry = "data/equipment/guns/model.glb";
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    start_file(&mut z, "mod.json", manifest("big").as_bytes());
    start_zeros(&mut z, GUN, LIMIT_ENTRY_BYTES + 1);
    start_zeros(&mut z, model_entry, LIMIT_MODEL_BYTES + 1);
    z.finish().unwrap();

    let store = Store::new(&store_dir);
    let m = scan_mod(&store, "big");
    assert!(equipment::read(&m, GUN).is_err());

    let source = Source::Zipped {
        zip: zip_path,
        entry: model_entry.into(),
    };
    assert_eq!(source.byte_len(), None);
    let error = model::load(&source).unwrap_err();
    assert!(error.to_lowercase().contains("large"), "{error}");
}

#[test]
fn too_many_entries_are_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    let zip_path = store_dir.join("huge.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    z.start_file("mod.json", options).unwrap();
    z.write_all(manifest("huge").as_bytes()).unwrap();
    for i in 0..LIMIT_ENTRIES {
        z.start_file(format!("f/{i}.txt"), options).unwrap();
    }
    z.finish().unwrap();

    assert!(read_manifest(&zip_path).is_err());
    let manifest = ModManifest::parse(manifest("huge").as_bytes()).unwrap();
    let m = StoreMod {
        manifest,
        kind: ModKind::Zip,
        path: zip_path,
    };
    assert!(m.list_files().is_err());
    let scan = Store::new(&store_dir).scan().unwrap();
    assert!(scan.mods.is_empty());
    assert_eq!(scan.problems.len(), 1);
}
