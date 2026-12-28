//! `ndivmm-cli` as a script sees it: its JSON, its exit code and what it leaves on disk.

use std::path::Path;
use std::process::Command;

use ndiv_mod_manager::agent::Access;
use serde_json::{Value, json};

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The registry key a test keeps its own permission under, named after its folder.
fn key(dir: &Path) -> String {
    let name = dir.file_name().unwrap().to_string_lossy();
    format!(r"Software\NDIVModManagerTest\{name}")
}

struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .delete_subkey_all(key(self.path()));
    }
}

/// An app folder inside a game folder, so that the game is found, with these mods.
fn setup(mods: &[(&str, &str)]) -> Sandbox {
    let tmp = unallowed(mods);
    Access::at(key(tmp.path()))
        .allow(&tmp.path().join("app"), tmp.path())
        .unwrap();
    tmp
}

/// As `setup`, before the player has allowed the command line.
fn unallowed(mods: &[(&str, &str)]) -> Sandbox {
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
    Sandbox(tmp)
}

/// Whether the command succeeded, and what it printed.
fn cli(dir: &Path, args: &[&str]) -> (bool, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_ndivmm-cli"))
        .arg("--app-dir")
        .arg(dir.join("app"))
        .args(args)
        .env("NDIV_AGENT_KEY", key(dir))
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

/// Adds version `version` of the mod `core`, with one gun named after it.
fn add_version(dir: &Path, version: &str) -> Value {
    let from = dir.join("sources").join(version).join("core");
    let manifest = json!({ "id": "core", "name": "Core", "version": version });
    write(&from.join("mod.json"), manifest.to_string().as_bytes());
    let gun = json!({ "name": format!("Rifle {version}") });
    write(
        &from.join("data/equipment/guns/rifle.json"),
        gun.to_string().as_bytes(),
    );
    ok(dir, &["mods", "add", &from.display().to_string()])
}

#[test]
fn deleting_a_mod_deletes_every_version_of_it() {
    let tmp = setup(&[("other", "[]")]);
    let dir = tmp.path();
    for version in ["1", "3", "2"] {
        add_version(dir, version);
    }
    ok(dir, &["mods", "enable", "core", "other"]);
    ok(dir, &["sync"]);
    let store = dir.join("app").join("store");
    let files = ["core (3)", "core (2)", "core"].map(|name| store.join(name));
    let error = refused(dir, &["mods", "delete", "core"]);
    assert_eq!(error["would_delete"], json!(files));
    assert!(files.iter().all(|f| f.exists()));

    let deleted = ok(dir, &["mods", "delete", "core", "--yes"]);
    assert_eq!(deleted["deleted"], json!(["core"]));
    assert!(files.iter().all(|f| !f.exists()));
    assert!(!dir.join("mods/core").exists());
    let listed = ok(dir, &["mods", "list"]);
    assert_eq!(listed["mods"].as_array().unwrap().len(), 1);
    assert_eq!(ok(dir, &["status"])["ticked"], json!(["other"]));
}

#[test]
fn the_chosen_version_is_the_one_listed_linked_and_edited() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    add_version(dir, "2");
    // Older, so it is used only because it was added last.
    let added = add_version(dir, "1");
    let in_use = |version: &str, path: &Path| {
        let listed = ok(dir, &["mods", "list"]);
        assert_eq!(listed["mods"].as_array().unwrap().len(), 1);
        assert_eq!(listed["mods"][0]["version"], version);
        assert_eq!(listed["mods"][0]["versions"], json!(["2", "1"]));
        assert_eq!(listed["mods"][0]["path"], json!(path));
        let items = ok(dir, &["items", "list", "core"]);
        assert_eq!(items["items"][0]["name"], format!("Rifle {version}"));
        ok(dir, &["sync"]);
        let linked = std::fs::read(dir.join("mods/core/mod.json")).unwrap();
        assert_eq!(linked, std::fs::read(path.join("mod.json")).unwrap());
    };
    let store = dir.join("app").join("store");
    assert_eq!(added["path"], json!(store.join("core (1)")));
    ok(dir, &["mods", "enable", "core"]);
    in_use("1", &store.join("core (1)"));

    // As the window saves another choice.
    let config = dir.join("app/config.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
    assert_eq!(saved["mod_versions"], json!({ "core": "1" }));
    saved["mod_versions"]["core"] = json!("2");
    write(&config, saved.to_string().as_bytes());
    in_use("2", &store.join("core"));
    ok(dir, &["items", "set", "core", "rifle", "name=New"]);
    let edited = std::fs::read_to_string(dir.join(GUN)).unwrap();
    assert!(edited.contains("New"), "{edited}");
}

#[test]
fn a_config_that_cannot_be_read_is_not_written_over_by_an_added_version() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    add_version(dir, "1");
    let config = dir.join("app/config.json");
    write(&config, b"{ mine");
    let from = dir.join("sources/2/core");
    let manifest = json!({ "id": "core", "name": "Core", "version": "2" });
    write(&from.join("mod.json"), manifest.to_string().as_bytes());
    let added = refused(dir, &["mods", "add", &from.display().to_string()]);
    assert_eq!(added["errors"].as_array().unwrap().len(), 1);
    assert_eq!(std::fs::read(&config).unwrap(), b"{ mine");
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

/// The smallest `.glb` there is: a header and a JSON chunk.
fn glb() -> Vec<u8> {
    let json = br#"{"asset":{"version":"2.0"}} "#;
    let mut file = b"glTF".to_vec();
    file.extend(2u32.to_le_bytes());
    file.extend((20 + json.len() as u32).to_le_bytes());
    file.extend((json.len() as u32).to_le_bytes());
    file.extend(b"JSON");
    file.extend(json);
    file
}

#[test]
fn pilots_and_user_files_go_in_and_out_of_the_game() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    write(&dir.join("sources/Aiko.glb"), &glb());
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

/// The part of the modding kit's README the ranges are read from.
fn kit(dir: &Path) {
    let mut readme = String::from(
        "(32 characters at most)\n\
         charges (0-20), \"plates\" style only\n\
         two-handed guns: 1 to 4 zoom levels, 2 to 30 (Z steps through)\n\
         A gun's numbers (\"stats\"). Give only the ones you want.\n",
    );
    for spec in ndiv_mod_manager::equipment::STATS {
        let row = match spec.key {
            "dmg" => "0.1 - 50 1.5 2.5",
            "rate" => "0.5 - 40 18 18",
            _ => "0 - 5000 1 1",
        };
        readme.push_str(&format!("  {} {row} words\n", spec.key));
    }
    readme.push_str(
        "Pellets x rate can't be more than 40 a second for one gun.\n\
         by name: bang ...\n\
         An .ogg, .wav or .mp3 up to 4 MB works.\n",
    );
    write(&dir.join("mods/MODDING_KIT/README.txt"), readme.as_bytes());
}

const GUN: &str = "app/store/core/data/equipment/guns/rifle.json";

#[test]
fn an_item_is_changed_within_the_games_ranges_and_restored() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    let original = b"{\"name\":\"Rifle\",\"stats\":{\"dmg\":2}}";
    write(&dir.join(GUN), original);

    let error = refused(dir, &["items", "set", "core", "rifle", "dmg=80"]);
    assert!(error["error"].as_str().unwrap().contains("0.1 to 50"));
    assert_eq!(std::fs::read(dir.join(GUN)).unwrap(), original);

    let shown = ok(dir, &["items", "set", "core", "rifle", "dmg=3.5", "mag="]);
    assert_eq!(shown["stats"]["dmg"]["in_file"], 3.5);
    assert_eq!(shown["edited"], true);

    ok(dir, &["items", "restore", "core", "rifle"]);
    assert_eq!(std::fs::read(dir.join(GUN)).unwrap(), original);
}

#[test]
fn check_names_what_is_wrong_in_a_mod() {
    let tmp = setup(&[("core", r#"["gone"]"#)]);
    let dir = tmp.path();
    kit(dir);
    write(
        &dir.join(GUN),
        b"{\"stats\":{\"dmg\":80},\"sounds\":{\"fire\":\"res://assets/none.ogg\"}}",
    );
    let problems = ok(dir, &["check", "core"])["problems"].to_string();
    for expected in ["needs gone", "no name", "dmg is 80", "none.ogg"] {
        assert!(problems.contains(expected), "{expected}: {problems}");
    }
}

#[test]
fn conflicts_list_the_file_two_ticked_mods_replace() {
    let tmp = setup(&[("one", "[]"), ("two", "[]")]);
    let dir = tmp.path();
    for id in ["one", "two"] {
        write(&dir.join("app/store").join(id).join("data/x.txt"), b"x");
    }
    ok(dir, &["mods", "enable", "one", "two"]);
    let conflicts = ok(dir, &["conflicts"]);
    assert_eq!(conflicts["conflicts"][0]["path"], "data/x.txt");
}

#[test]
fn a_contact_sheet_of_a_pilot_is_written_as_a_jpg() {
    if ndiv_mod_manager::render::headless_gpu().is_none() {
        eprintln!("skipped: no graphics adapter");
        return;
    }
    let tmp = setup(&[]);
    let dir = tmp.path();
    let glb = ndiv_mod_manager::render::test_models::triangle_glb();
    write(&dir.join("app/custom_pilots/Aiko.glb"), &glb);
    let out = dir.join("aiko").display().to_string();
    let made = ok(dir, &["sheet", "pilot", "Aiko", "--out", &out]);
    let path = dir.join("aiko.jpg");
    assert_eq!(made["sheet"], json!(path));
    assert!(std::fs::read(path).unwrap().starts_with(&[0xff, 0xd8]));
    let again = refused(dir, &["sheet", "pilot", "Aiko", "--out", &out]);
    assert!(again["error"].as_str().unwrap().contains("--force"));
}

#[test]
fn nothing_is_touched_until_the_player_allows_the_folder() {
    let tmp = unallowed(&[("core", "[]")]);
    let dir = tmp.path();
    for args in [&["status"][..], &["mods", "enable", "core"], &["launch"]] {
        let error = refused(dir, args);
        assert!(
            error["error"]
                .as_str()
                .unwrap()
                .contains("agent access is off")
        );
    }
    let left: Vec<_> = std::fs::read_dir(dir.join("app"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["store"]);
}

#[test]
fn the_permission_covers_one_game_folder() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    ok(dir, &["status"]);
    // A game found inside the manager's folder would now be the one used.
    write(&dir.join("app/NDIV.exe"), b"");
    refused(dir, &["launch"]);
}

#[test]
fn a_background_is_read_from_a_text_file_of_a_size_that_can_be_kept() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    write(&dir.join("app/custom_pilots/Aiko.glb"), b"glb");
    write(&dir.join("secret.env"), b"SECRET=1");
    write(&dir.join("huge.txt"), &vec![b'a'; 300 * 1024]);
    let file = |name: &str| dir.join(name).display().to_string();
    let set = |name: &str| {
        refused(
            dir,
            &["pilots", "background", "Aiko", "--file", &file(name)],
        )
    };
    assert!(
        set("secret.env")["error"]
            .as_str()
            .unwrap()
            .contains(".txt")
    );
    assert!(
        set("huge.txt")["error"]
            .as_str()
            .unwrap()
            .contains("too large")
    );
}

#[test]
fn what_a_mod_writes_is_cut_short_and_cannot_reorder_text() {
    let tmp = setup(&[]);
    let name = format!("a\u{202e}b{}", "c".repeat(1000));
    let manifest = json!({ "id": "core", "name": name, "version": "1" });
    write(
        &tmp.path().join("app/store/core/mod.json"),
        manifest.to_string().as_bytes(),
    );
    let listed = ok(tmp.path(), &["mods", "list"]);
    let shown = listed["mods"][0]["name"].as_str().unwrap();
    assert!(shown.starts_with("abccc"), "{shown}");
    assert!(shown.chars().count() <= 201);
}

#[test]
fn a_mod_with_many_sounds_is_checked_quickly() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let sounds: serde_json::Map<String, Value> = (0..2000)
        .map(|i| (format!("s{i}"), json!("res://assets/none.ogg")))
        .collect();
    write(
        &dir.join(GUN),
        json!({ "name": "Rifle", "sounds": sounds })
            .to_string()
            .as_bytes(),
    );
    let problems = ok(dir, &["check", "core"])["problems"].to_string();
    assert!(problems.contains("2000 sounds"), "{problems}");
}
