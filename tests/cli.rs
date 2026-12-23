//! `ndiv-cli` as a script sees it: its JSON, its exit code and what it leaves on disk.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// An app folder inside a game folder, so that the game is found, with these mods.
fn setup(mods: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("NDIV.exe"), b"");
    std::fs::create_dir(tmp.path().join("app")).unwrap();
    for (id, requires) in mods {
        let manifest =
            format!(r#"{{"id":"{id}","name":"{id}","version":"1","requires":{requires}}}"#);
        write(
            &tmp.path().join("app/store").join(id).join("mod.json"),
            manifest.as_bytes(),
        );
    }
    tmp
}

/// Whether the command succeeded, and what it printed.
fn cli(dir: &Path, args: &[&str]) -> (bool, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_ndiv-cli"))
        .arg("--app-dir")
        .arg(dir.join("app"))
        .args(args)
        .output()
        .unwrap();
    let ok = output.status.success();
    let printed = if ok || !output.stdout.is_empty() {
        output.stdout
    } else {
        output.stderr
    };
    let value = serde_json::from_slice(&printed)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&printed)));
    (ok, value)
}

fn ok(dir: &Path, args: &[&str]) -> Value {
    let (ok, value) = cli(dir, args);
    assert!(ok, "{args:?}: {value}");
    value
}

fn refused(dir: &Path, args: &[&str]) -> Value {
    let (ok, value) = cli(dir, args);
    assert!(!ok, "{args:?}: {value}");
    value
}

#[test]
fn enabling_ticks_what_is_needed_and_sync_links_it() {
    let tmp = setup(&[("core", "[]"), ("gun", r#"["core"]"#)]);
    let dir = tmp.path();
    let ticked = ok(dir, &["mods", "enable", "gun"]);
    assert_eq!(ticked["enabled"], json!(["core", "gun"]));
    assert_eq!(ticked["also_changed"], json!(["core"]));
    assert!(!dir.join("mods/gun").exists(), "enable only ticks");
    let synced = ok(dir, &["sync"]);
    assert_eq!(synced["linked"], json!(["core", "gun"]));
    assert!(dir.join("mods/gun/mod.json").is_file());
    ok(dir, &["mods", "disable", "core"]);
    ok(dir, &["sync"]);
    assert!(!dir.join("mods/gun").exists());
}

#[test]
fn an_unknown_mod_is_refused_with_the_ones_there_are() {
    let tmp = setup(&[("core", "[]")]);
    let error = refused(tmp.path(), &["mods", "enable", "nope"]);
    assert_eq!(error["mods"], json!(["core"]));
    assert_eq!(ok(tmp.path(), &["status"])["ticked"], json!([]));
}

#[test]
fn delete_needs_yes() {
    let tmp = setup(&[("core", "[]")]);
    let store = tmp.path().join("app").join("store").join("core");
    let error = refused(tmp.path(), &["mods", "delete", "core"]);
    assert_eq!(error["would_delete"], json!([store]));
    assert!(store.exists());
    ok(tmp.path(), &["mods", "delete", "core", "--yes"]);
    assert!(!store.exists());
}

#[test]
fn profiles_keep_their_own_ticks() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    ok(dir, &["mods", "enable", "core"]);
    ok(dir, &["profiles", "create", "Test"]);
    ok(dir, &["mods", "disable", "core"]);
    let listed = ok(dir, &["profiles", "list"]);
    assert_eq!(listed["active"], "Test");
    assert_eq!(listed["profiles"]["Default"], json!(["core"]));
    assert_eq!(listed["profiles"]["Test"], json!([]));
    ok(dir, &["profiles", "rename", "Default", "Main"]);
    let listed = ok(dir, &["profiles", "delete", "Main", "--yes"]);
    assert_eq!(listed["active"], "Test");
    assert_eq!(listed["profiles"], json!({ "Test": [] }));
}

#[test]
fn changes_made_at_the_same_time_are_all_kept() {
    let ids: Vec<String> = (0..8).map(|i| format!("m{i}")).collect();
    let mods: Vec<(&str, &str)> = ids.iter().map(|id| (id.as_str(), "[]")).collect();
    let tmp = setup(&mods);
    let dir = tmp.path();
    ok(dir, &["status"]);
    std::thread::scope(|scope| {
        for id in &ids {
            scope.spawn(move || ok(dir, &["mods", "enable", id]));
        }
    });
    assert_eq!(ok(dir, &["status"])["ticked"], json!(ids));
}

#[test]
fn pilots_and_user_files_go_in_and_out_of_the_game() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    write(&dir.join("sources/Aiko.glb"), b"glb");
    write(&dir.join("sources/el.po"), b"po");
    let source = |name: &str| dir.join("sources").join(name).display().to_string();

    ok(dir, &["pilots", "add", &source("Aiko.glb")]);
    ok(dir, &["pilots", "on", "aiko"]);
    assert_eq!(ok(dir, &["pilots", "list"])["pilots"][0]["state"], "on");
    ok(dir, &["pilots", "background", "Aiko", "--set", "Quiet."]);
    assert_eq!(
        ok(dir, &["pilots", "background", "Aiko"])["background"],
        "Quiet."
    );
    ok(dir, &["pilots", "off", "Aiko"]);

    ok(dir, &["files", "add", &source("el.po")]);
    ok(dir, &["files", "on", "el.po"]);
    assert_eq!(ok(dir, &["files", "list"])["files"][0]["state"], "on");

    refused(dir, &["pilots", "delete", "Aiko"]);
    ok(dir, &["pilots", "delete", "Aiko", "--yes"]);
    assert_eq!(ok(dir, &["pilots", "list"])["pilots"], json!([]));
    ok(dir, &["files", "delete", "el.po", "--yes"]);
    assert_eq!(ok(dir, &["files", "list"])["files"], json!([]));
}
