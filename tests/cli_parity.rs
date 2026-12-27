//! What `ndivmm-cli` does beside the window: each command leaves the files the window would, and
//! refuses when it would.

mod common;

use std::path::Path;

use common::*;
use serde_json::{Value, json};

fn put(dir: &Path, rel: &str, value: &Value) {
    write(&dir.join(rel), value.to_string().as_bytes());
}

fn says(value: &Value, key: &str) -> String {
    value[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

const CORE: &str = "app/store/core";

#[test]
fn check_looks_at_every_file_and_names_what_it_cannot_check() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/equipment/guns/type87.json",
        &json!({ "name": "Type 87", "stats": { "dmg": 2 } }),
    );
    let file = |rel: &str| format!("{CORE}/{rel}");
    put(
        dir,
        &file("patches/core/data/equipment/guns/type87.json"),
        &json!({ "stats": { "dmg": 999 } }),
    );
    put(
        dir,
        &file("data/equipment/racks/pod.json"),
        &json!({ "model": "res://assets/mods/core/pod.glb", "projectile": { "kind": "round" } }),
    );
    put(
        dir,
        &file("data/research/core.json"),
        &json!({ "nodes": [{ "id": "a", "cost": { "nope": 1 }, "requires": ["gone"] }] }),
    );
    put(dir, &file("tsf/mine/tsf.json"), &json!({ "base": "f99" }));
    put(dir, &file("data/pylon_fcs.json"), &json!({}));
    write(&dir.join(file("data/extra.json")), b"{ broken");
    write(&dir.join(file("hello.gd")), b"extends Node");

    let checked = ok(dir, &["check", "core"]);
    let problems = says(&checked, "problems");
    for wanted in [
        "type87.json: dmg is 999",
        "assets/mods/core/pod.glb is not in the mod",
        "cannot fire a projectile of kind \"round\"",
        "a costs nope",
        "a requires gone",
        "tsf.json: base is not one of",
        "res://tsf/mine/mine.glb is not in the mod",
        "data/extra.json:",
    ] {
        assert!(problems.contains(wanted), "{wanted}: {problems}");
    }
    assert!(!problems.contains("no name"), "{problems}");
    let warnings = says(&checked, "warnings");
    assert!(warnings.contains("data/pylon_fcs.json"), "{warnings}");
    assert!(warnings.contains("1 .gd"), "{warnings}");
}

#[test]
fn a_healthy_mod_has_no_problems() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    put(
        dir,
        &format!("{CORE}/data/equipment/guns/rifle.json"),
        &json!({ "name": "Rifle", "stats": { "dmg": 2 } }),
    );
    put(
        dir,
        &format!("{CORE}/data/research/core.json"),
        &json!({ "currencies": [{ "id": "core_p" }], "nodes": [{ "id": "a", "cost": { "core_p": 1 } }] }),
    );
    assert_eq!(ok(dir, &["check", "core"])["problems"], json!([]));
}

/// Adds version `version` of the mod `core`, with one gun named after it.
fn add_version(dir: &Path, version: &str) {
    let from = dir.join("sources").join(version).join("core");
    put(
        &from,
        "mod.json",
        &json!({ "id": "core", "name": "Core", "version": version }),
    );
    ok(dir, &["mods", "add", &from.display().to_string()]);
}

fn listed(dir: &Path) -> Value {
    ok(dir, &["mods", "list"])["mods"][0].clone()
}

#[test]
fn a_version_is_chosen_and_deleted_on_its_own() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    add_version(dir, "1.0");
    add_version(dir, "2.0");
    assert_eq!(listed(dir)["version"], "2.0");
    ok(dir, &["mods", "use", "core", "1.0"]);
    assert_eq!(listed(dir)["version"], "1.0");
    let unknown = refused(dir, &["mods", "use", "core", "3.0"]);
    assert_eq!(unknown["versions"], json!(["2.0", "1.0"]));

    let delete = ["mods", "delete", "core", "--version", "1.0"];
    let asked = refused(dir, &delete);
    assert_eq!(asked["would_delete"].as_array().unwrap().len(), 1);
    assert_eq!(listed(dir)["versions"], json!(["2.0", "1.0"]));
    let deleted = ok(dir, &[&delete[..], &["--yes"]].concat());
    assert_eq!(deleted["deleted_versions"], json!(["1.0"]));
    assert_eq!(listed(dir)["version"], "2.0");

    let only = refused(
        dir,
        &["mods", "delete", "core", "--version", "2.0", "--yes"],
    );
    assert!(only["error"].as_str().unwrap().contains("only version"));
    assert_eq!(listed(dir)["version"], "2.0");
}

#[test]
fn status_tells_each_script_apart_and_records_nothing() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    for name in ["same", "edited", "off"] {
        write(&dir.join(format!("scripts/{name}.gd")), b"extends Node");
    }
    write(
        &dir.join("override.cfg"),
        b"[autoload]\n\
          Same=\"*res://scripts/same.gd\"\n\
          Edited=\"*res://scripts/edited.gd\"\n\
          ;ndivmm-off Off=\"*res://scripts/off.gd\"\n\
          Gone=\"*res://scripts/gone.gd\"\n\
          Opaque=\"*uid://abc\"\n",
    );
    ok(dir, &["status"]);
    let config = dir.join("app/config.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&config).unwrap()).unwrap();
    let game = saved["game_dir"].as_str().unwrap().to_owned();
    saved["script_hashes"] = json!({ game: { "Edited": "an older hash" } });
    std::fs::write(&config, saved.to_string()).unwrap();

    let status = ok(dir, &["status"]);
    let script = |name: &str| {
        let all = status["scripts"].as_array().unwrap();
        let found = all.iter().find(|s| s["name"] == name).expect(name);
        [&found["on"], &found["changed"], &found["missing"]].map(Clone::clone)
    };
    let flags = |on: bool, changed: bool, missing: bool| [on, changed, missing].map(Value::from);
    assert_eq!(script("Same"), flags(true, false, false));
    assert_eq!(script("Edited"), flags(true, true, false));
    assert_eq!(script("Off"), flags(false, false, false));
    assert_eq!(script("Gone"), flags(true, false, true));
    assert_eq!(script("Opaque"), [json!(true), Value::Null, Value::Null]);
    assert_eq!(
        std::fs::read(&config).unwrap(),
        saved.to_string().as_bytes()
    );
}
