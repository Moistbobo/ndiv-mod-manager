use std::sync::Arc;

use ndiv_mod_manager::equipment::{Document, STATS};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::pylon::Placement;
use ndiv_mod_manager::reference::Reference;
use serde_json::{Value, json};

fn parse(value: Value) -> Document {
    Document::parse(value.to_string().as_bytes()).unwrap()
}

fn patched(game: Value, patch: Value) -> Document {
    let game = Arc::new(game.as_object().unwrap().clone());
    Document::patched(game, patch.to_string().as_bytes()).unwrap()
}

fn saved(doc: &Document) -> Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

fn switched_on() -> Value {
    json!({"ok": true, "offset": [0.0, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": 1.0})
}

/// Made-up numbers in the wording of the kit's README.
fn readme() -> String {
    let rows: String = STATS
        .iter()
        .map(|spec| format!("  {}   0 - 100  5  5\n", spec.key))
        .collect();
    format!(
        "(24 characters at most)\ncharges (1-9)\n1 to 3 zoom levels, 4 to 12 (Z)\n\
         A gun's numbers (\"stats\"). \n{rows}Pellets x rate can't be more than 60\n\
         by name: bang ... \n.mp3 up to 2 MB\n"
    )
}

#[test]
fn switching_on_writes_a_block_and_off_removes_it() {
    for mut doc in [
        parse(json!({"name": "a"})),
        patched(json!({"name": "a"}), json!({})),
    ] {
        doc.set_pylon(true);
        assert!(doc.pylon_on());
        assert_eq!(saved(&doc)["pylon"], switched_on());
        doc.set_pylon(false);
        assert!(!doc.pylon_on());
        assert!(saved(&doc).get("pylon").is_none());
    }
}

#[test]
fn switching_on_keeps_what_the_block_already_says() {
    let mut doc = parse(json!({"pylon": {"ok": false, "offset": [1, 2, 3], "mirror": true}}));
    doc.set_pylon(true);
    let block = &saved(&doc)["pylon"];
    assert_eq!(block["offset"], json!([1, 2, 3]));
    assert_eq!(block["mirror"], json!(true));
    assert_eq!(block["ok"], json!(true));
}

#[test]
fn saving_another_field_keeps_the_block_as_it_was_read() {
    for block in [
        json!({"ok": true}),
        json!({"ok": false, "offset": "far", "later": 4}),
    ] {
        let mut doc = parse(json!({"pylon": block}));
        doc.set_text("name", "b");
        assert_eq!(saved(&doc)["pylon"], block);
        assert_eq!(doc.pylon_placement(), Placement::default());
    }
}

#[test]
fn switching_off_a_block_of_the_games_file_writes_null() {
    let game = json!({"pylon": {"ok": true}});
    let mut doc = patched(game, json!({}));
    assert!(doc.pylon_on());
    doc.set_pylon(false);
    assert_eq!(saved(&doc), json!({"pylon": null}));
    assert!(!doc.pylon_on());
    doc.set_pylon(true);
    assert!(doc.pylon_on());
}

#[test]
fn a_setter_writes_only_its_own_key_rounded() {
    let mut doc = parse(json!({"pylon": {"ok": true}}));
    doc.set_pylon_rot([1.26, 0.0, -90.0]);
    assert_eq!(
        saved(&doc)["pylon"],
        json!({"ok": true, "rot": [1.3, 0.0, -90.0]})
    );
    doc.set_pylon_offset([0.126, 0.0, 0.0]);
    doc.set_pylon_scale(1.504);
    let placement = doc.pylon_placement();
    assert_eq!(placement.offset, [0.13, 0.0, 0.0]);
    assert_eq!(placement.scale, 1.5);
}

#[test]
fn a_number_that_did_not_change_stays_as_the_file_has_it() {
    let block = json!({"ok": true, "offset": [0, 0.126, 1], "rot": [12.34, 0, 5]});
    let mut doc = parse(json!({"pylon": block}));
    let mut rot = doc.pylon_placement().rot;
    rot[1] = 90.06;
    doc.set_pylon_rot(rot);
    doc.set_pylon_offset(doc.pylon_placement().offset);
    let expected = json!({"ok": true, "offset": [0, 0.126, 1], "rot": [12.34, 90.1, 5]});
    assert_eq!(saved(&doc)["pylon"], expected);
}

#[test]
fn the_references_ranges_are_used() {
    let mut limits = Limits::parse(&readme(), None).unwrap();
    assert_eq!(limits.pylon_offset, None);
    let file = "data/equipment/guns/<id>.json";
    let key = |key: &str, min: f64, max: f64| json!({"key": key, "min": min, "max": max});
    let said = json!({"format": 1, "files": [{"path": file, "title": "Gun", "keys": [
        key("pylon.offset", -50.0, 50.0),
        key("pylon.rot", -360.0, 360.0),
        key("pylon.scale", 0.1, 5.0),
    ]}]});
    limits.apply(&Reference::parse(said.to_string().as_bytes()).unwrap());
    assert_eq!(limits.pylon_offset, Some(-50.0..=50.0));
    assert_eq!(limits.pylon_rot, Some(-360.0..=360.0));
    assert_eq!(limits.pylon_scale, Some(0.1..=5.0));
}
