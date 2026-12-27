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
