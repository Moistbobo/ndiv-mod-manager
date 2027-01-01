use std::fs;
use std::path::Path;
use std::sync::Arc;

use ndiv_mod_manager::equipment::{
    Document, FCS_FILE, IdProblem, ItemRef, Kind, STANDARD_PROFILE, add_patch, fcs_profiles, items,
};
use ndiv_mod_manager::store::{Store, StoreMod};
use serde_json::{Value, json};

fn whole(file: Value) -> Document {
    Document::parse(file.to_string().as_bytes()).unwrap()
}

/// A patch on the empty file that stands for the game's, which the kit leaves out.
fn patch() -> Document {
    Document::patched(Arc::default(), b"{}").unwrap()
}

fn saved(doc: &Document) -> Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

fn a_mod(root: &Path, files: &[(&str, &[u8])]) -> StoreMod {
    for (rel, bytes) in files {
        let path = root.join("m").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fs::create_dir_all(root.join("m")).unwrap();
    let manifest = r#"{"id":"m","name":"M","version":"1"}"#;
    fs::write(root.join("m/mod.json"), manifest).unwrap();
    Store::new(root).scan().unwrap().mods.remove(0)
}

#[test]
fn a_new_profile_is_saved_and_listed_even_while_empty() {
    let mut doc = patch();
    doc.add_profile("mk2_fcs").unwrap();
    assert_eq!(saved(&doc), json!({"profiles": {"mk2_fcs": {}}}));
    let t = tempfile::tempdir().unwrap();
    let rel = format!("patches/m/{FCS_FILE}");
    let m = a_mod(t.path(), &[(&rel, &doc.to_bytes())]);
    assert_eq!(
        fcs_profiles(&m).into_iter().collect::<Vec<_>>(),
        ["mk2_fcs"]
    );
}

#[test]
fn profiles_come_from_the_whole_file_and_the_patch() {
    let t = tempfile::tempdir().unwrap();
    let whole = br#"{"profiles":{"a":{},"standard":{},"about":{},"_b":{},"c":1}}"#;
    let patch = br#"{"profiles":{"d":{"spread":0.01}}}"#;
    let rel = format!("patches/m/{FCS_FILE}");
    let m = a_mod(t.path(), &[(FCS_FILE, whole), (&rel, patch)]);
    assert_eq!(fcs_profiles(&m).into_iter().collect::<Vec<_>>(), ["a", "d"]);
}

#[test]
fn a_patch_of_the_profiles_is_listed_as_fcs() {
    let t = tempfile::tempdir().unwrap();
    let m = a_mod(t.path(), &[]);
    let added = add_patch(&m, FCS_FILE).unwrap();
    assert_eq!(added.kind, Kind::Fcs);
    let listed: Vec<Kind> = items(&m)
        .unwrap()
        .iter()
        .map(|i: &ItemRef| i.kind)
        .collect();
    assert_eq!(listed, [Kind::Fcs]);
}

#[test]
fn a_name_is_checked() {
    let mut doc = whole(json!({"profiles": {"taken": {}}}));
    for (id, problem) in [
        ("", IdProblem::Empty),
        (&"x".repeat(41), IdProblem::TooLong),
        ("about", IdProblem::Note),
        ("_x", IdProblem::Note),
        ("taken", IdProblem::Taken),
        (STANDARD_PROFILE, IdProblem::Taken),
    ] {
        assert_eq!(doc.add_profile(id), Err(problem), "{id}");
    }
    assert_eq!(doc.add_profile(&"x".repeat(40)), Ok(()));
}

#[test]
fn resetting_the_last_value_keeps_the_profile() {
    for mut doc in [whole(json!({})), patch()] {
        doc.add_profile("mine").unwrap();
        doc.set_profile_value("mine", &["slew_deg_s"], 160.0, 0);
        doc.set_profile_value("mine", &["range", "grappler"], 800.0, 0);
        assert_eq!(
            saved(&doc),
            json!({"profiles": {"mine": {"slew_deg_s": 160, "range": {"grappler": 800}}}})
        );
        doc.reset_profile_value("mine", &["slew_deg_s"]);
        doc.reset_profile_value("mine", &["range", "grappler"]);
        assert_eq!(saved(&doc), json!({"profiles": {"mine": {}}}));
        doc.remove_profile("mine");
        assert_eq!(saved(&doc), json!({}));
    }
}

#[test]
fn what_a_profile_leaves_out_is_standards() {
    let mut doc = whole(json!({"profiles": {
        "standard": {"fire_deg": 4, "score": {"tank": null}},
        "mine": {"spread": 0.01, "score": {"warrior": 5, "laser": null}},
    }}));
    let value = |doc: &Document, path: &[&str]| doc.profile_value("mine", path);
    assert_eq!(value(&doc, &["spread"]), Some(0.01));
    assert_eq!(value(&doc, &["fire_deg"]), Some(4.0));
    assert_eq!(value(&doc, &["scan_s"]), Some(0.25));
    assert_eq!(value(&doc, &["score", "warrior"]), Some(5.0));
    assert_eq!(value(&doc, &["score", "laser"]), None);
    assert_eq!(value(&doc, &["score", "tank"]), None);
    assert_eq!(value(&doc, &["score", "grappler"]), Some(60.0));
    assert_eq!(value(&doc, &["range", "warrior"]), Some(300.0));
    doc.reset_profile_value("mine", &["score", "laser"]);
    assert_eq!(value(&doc, &["score", "laser"]), Some(100.0));
}
