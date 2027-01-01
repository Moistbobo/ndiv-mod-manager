//! `ndivmm-cli` as a script sees it: its JSON, its exit code and what it leaves on disk.

mod common;

use std::path::Path;

use common::*;
use ndiv_mod_manager::render;
use serde_json::{Value, json};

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
fn a_mod_put_in_the_game_by_hand_is_listed_apart_from_the_linked_ones() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    ok(dir, &["mods", "enable", "core"]);
    ok(dir, &["sync"]);
    let manifest = json!({ "id": "hand", "name": "n".repeat(1000), "version": "2" });
    write(
        &dir.join("mods/hand/mod.json"),
        manifest.to_string().as_bytes(),
    );
    let status = ok(dir, &["status"]);
    assert_eq!(status["linked"], json!(["core"]));
    let by_hand = status["added_in_game"].as_array().unwrap();
    assert_eq!(by_hand.len(), 1);
    assert_eq!(by_hand[0]["id"], "hand");
    assert_eq!(by_hand[0]["version"], "2");
    assert!(by_hand[0]["name"].as_str().unwrap().chars().count() <= 201);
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

#[test]
fn a_folder_command_that_cannot_be_done_changes_nothing() {
    let tmp = setup(&[("left", "[]"), ("right", "[]")]);
    let dir = tmp.path();
    let pack = json!({ "id": "pack", "name": "Pack", "version": "1", "author": "a",
        "requires": ["left", "right"] });
    for id in ["left", "right"] {
        let member = json!({ "id": id, "name": id, "version": "1", "author": "a" });
        write(
            &dir.join("app/store").join(id).join("mod.json"),
            member.to_string().as_bytes(),
        );
    }
    write(
        &dir.join("app/store/pack/mod.json"),
        pack.to_string().as_bytes(),
    );
    ok(dir, &["folders", "create", "mods", "Mine"]);
    ok(dir, &["folders", "create", "mods", "Yours"]);
    let file = dir.join("app/folders.json");
    let before = std::fs::read(&file).unwrap();

    for args in [
        &["folders", "create", "mods", "MINE"][..],
        &["folders", "create", "mods", "  "],
        &["folders", "rename", "mods", "Mine", "yours"],
        &["folders", "rename", "mods", "Theirs", "Ours"],
        &["folders", "delete", "mods", "Mine"],
        &["folders", "move", "mods", "pack", "nope", "--to", "Mine"],
        &["folders", "move", "mods", "pack"],
        &["folders", "move", "mods", "pack", "--to", "Mine", "--out"],
    ] {
        refused(dir, args);
    }
    let unknown = refused(dir, &["folders", "move", "mods", "pack", "--to", "Theirs"]);
    assert_eq!(unknown["folders"], json!(["Mine", "Yours"]));
    let member = refused(dir, &["folders", "move", "mods", "left", "--to", "Mine"]);
    assert!(
        member["error"].as_str().unwrap().contains("pack"),
        "{member}"
    );
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn folders_that_cannot_be_read_are_not_written_over() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let file = dir.join("app/folders.json");
    write(&file, b"{ mine");
    for args in [
        &["folders", "list", "mods"][..],
        &["folders", "create", "mods", "Mine"],
        &["folders", "move", "mods", "core", "--out"],
        &["folders", "sort", "--yes"],
    ] {
        let error = refused(dir, args);
        assert!(
            error["error"]
                .as_str()
                .unwrap()
                .contains("could not be read"),
            "{error}"
        );
    }
    assert_eq!(std::fs::read(&file).unwrap(), b"{ mine");
}

#[test]
fn sorting_asks_first_and_names_folders_in_the_players_language() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    write(&dir.join(GUN), br#"{"name":"Rifle"}"#);
    ok(dir, &["status"]);
    let config = dir.join("app/config.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
    saved["language"] = json!("de");
    write(&config, saved.to_string().as_bytes());

    let asked = refused(dir, &["folders", "sort"]);
    assert!(asked["error"].as_str().unwrap().contains("pass --yes"));
    assert_eq!(asked["would_move"], json!({ "core": "Waffen" }));
    assert!(!dir.join("app/folders.json").exists());
    let sorted = ok(dir, &["folders", "sort", "--yes"]);
    assert_eq!(sorted["moved"], json!({ "core": "Waffen" }));
    assert_eq!(ok(dir, &["mods", "list"])["mods"][0]["folder"], "Waffen");
    // Everything else stays in English.
    let taken = refused(dir, &["folders", "create", "mods", "waffen"]);
    assert_eq!(taken["error"], "There is already a folder with that name.");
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
fn overwritten_defaults_are_what_restore_goes_back_to() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    write(
        &dir.join(GUN),
        b"{\"name\":\"Rifle\",\"stats\":{\"dmg\":2}}",
    );
    let overwrite = ["items", "overwrite-defaults", "core", "rifle", "--yes"];
    let unedited = refused(dir, &overwrite);
    assert!(unedited["error"].as_str().unwrap().contains("not edited"));

    ok(dir, &["items", "set", "core", "rifle", "dmg=3"]);
    let asked = refused(dir, &overwrite[..4]);
    assert!(asked["error"].as_str().unwrap().contains("--yes"));
    assert_eq!(ok(dir, &["items", "show", "core", "rifle"])["edited"], true);

    let kept = std::fs::read(dir.join(GUN)).unwrap();
    assert_eq!(ok(dir, &overwrite)["edited"], false);
    assert_eq!(std::fs::read(dir.join(GUN)).unwrap(), kept);
    ok(dir, &["items", "set", "core", "rifle", "dmg=5"]);
    ok(dir, &["items", "restore", "core", "rifle"]);
    assert_eq!(std::fs::read(dir.join(GUN)).unwrap(), kept);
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
fn conflicts_count_a_mods_option_only_while_it_is_switched_on() {
    let tmp = setup(&[("one", "[]"), ("two", "[]")]);
    let dir = tmp.path();
    for id in ["one", "two"] {
        let store = dir.join("app/store").join(id);
        let manifest =
            format!(r#"{{"id":"{id}","name":"{id}","version":"1","settings":[{{"id":"hard"}}]}}"#);
        write(&store.join("mod.json"), manifest.as_bytes());
        write(&store.join("options/hard/data/x.json"), b"{}");
    }
    ok(dir, &["mods", "enable", "one", "two"]);
    assert_eq!(ok(dir, &["conflicts"])["conflicts"], json!([]));
    write(
        &dir.join("appdata/Godot/app_userdata/NDIV/settings.cfg"),
        b"[mod_settings]\n\none/hard=true\ntwo/hard=true\n",
    );
    let conflicts = ok(dir, &["conflicts"]);
    assert_eq!(conflicts["conflicts"][0]["path"], "data/x.json");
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
fn a_contact_sheet_is_drawn_only_with_the_graphics_api_asked_for() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    let glb = ndiv_mod_manager::render::test_models::triangle_glb();
    write(&dir.join("app/custom_pilots/Aiko.glb"), &glb);
    let out = dir.join("aiko.jpg").display().to_string();
    // Metal is not there on Windows, so any sheet would be drawn with an API not asked for.
    let output = command(dir, &["sheet", "pilot", "Aiko", "--out", &out])
        .env("WGPU_BACKEND", "metal")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("no graphics adapter"), "{error}");
}

#[test]
fn a_contact_sheet_finds_every_item_that_has_a_model() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let glb = render::test_models::triangle_glb();
    let core = dir.join("app/store/core");
    for (rel, bytes) in [
        ("assets/pod.glb", &glb[..]),
        ("tsf/mine/mine.glb", &glb),
        ("tsf/mine/tsf.json", b"{}"),
        (
            "data/equipment/racks/pod.json",
            br#"{"name":"Pod","model":"res://assets/pod.glb"}"#,
        ),
        (
            "data/equipment/racks/scene.json",
            br#"{"model":"res://assets/pod.tscn"}"#,
        ),
        (
            "patches/core/data/equipment/guns/type87.json",
            br#"{"stats":{}}"#,
        ),
    ] {
        write(&core.join(rel), bytes);
    }
    let kit = dir.join("mods/MODDING_KIT/game_files");
    write(&kit.join("assets/type87.glb"), &glb);
    write(
        &kit.join("data/equipment/guns/type87.json"),
        br#"{"name":"Type 87","model":"res://assets/type87.glb"}"#,
    );
    let sheet = |item: &str| {
        let out = dir.join(format!("{}.jpg", item.replace(['/', ':'], "_")));
        let out_arg = out.display().to_string();
        let args = ["sheet", "item", "core", item, "--out", &out_arg];
        (cli(dir, &args), out)
    };

    let ((found, unknown), _) = sheet("nope");
    assert!(!found);
    assert_eq!(
        unknown["items"],
        json!([
            "patches/core/data/equipment/guns/type87.json",
            "rack:pod",
            "rack:scene",
            "machine:mine"
        ])
    );
    let ((drawn, no_model), _) = sheet("rack:scene");
    assert!(!drawn);
    assert!(no_model["error"].as_str().unwrap().contains(".glb"));

    let has_gpu = render::headless_gpu().is_some();
    for item in ["pod", "machine:mine", "type87"] {
        let ((drawn, printed), out) = sheet(item);
        if !has_gpu {
            // The model was found, or it would say so instead.
            let error = printed["error"].as_str().unwrap();
            assert!(error.contains("no graphics adapter"), "{item}: {error}");
            continue;
        }
        assert!(drawn, "{item}: {printed}");
        let size = image::image_dimensions(out).unwrap();
        assert_eq!(size, (render::SHEET_W, render::SHEET_H), "{item}");
    }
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
