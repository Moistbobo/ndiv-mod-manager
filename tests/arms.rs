use std::sync::Arc;

use ndiv_mod_manager::equipment::{ArmKey, Document, MachineFcs, Part, Side};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::reference::Reference;
use serde_json::{Value, json};

fn whole(file: Value) -> Document {
    Document::parse(file.to_string().as_bytes()).unwrap()
}

fn patched(game: Value, patch: Value) -> Document {
    let game = Arc::new(game.as_object().unwrap().clone());
    Document::patched(game, patch.to_string().as_bytes()).unwrap()
}

fn saved(doc: &Document) -> Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

#[test]
fn an_added_arm_saves_its_side_mount_point_reach_and_limits() {
    let mut doc = whole(json!({}));
    doc.set_arm_on(Side::Left, true);
    doc.set_arm_offset(Side::Left, [-2.0, 1.2, 1.6]);
    doc.set_arm_part(Side::Left, Part::Hips);
    doc.set_arm_rot(Side::Left, [0.0, 90.0, 0.0]);
    doc.set_arm_reach(Side::Left, 3.25);
    doc.set_arm_stow(Side::Left, 120.0);
    doc.set_arm_yaw(Side::Left, [-170.0, 170.0]);
    doc.set_arm_pitch(Side::Left, [-10.0, 60.0]);
    doc.set_arm_fcs(Side::Left, "mk2_fcs");
    assert_eq!(
        saved(&doc),
        json!({"aux_pylons": [{
            "side": "left", "offset": [-2, 1.2, 1.6], "part": "hips", "rot": [0, 90, 0],
            "reach": 3.25, "stow_deg": 120, "yaw": [-170, 170], "pitch": [-10, 60],
            "fcs": "mk2_fcs",
        }]})
    );
}

#[test]
fn an_arm_without_a_key_reads_as_the_games_default() {
    let arm = whole(json!({"aux_pylons": [{"side": "right"}]}))
        .arm(Side::Right)
        .unwrap();
    assert_eq!(arm.part, Part::Torso);
    assert_eq!((arm.reach, arm.stow_deg), (2.5, 150.0));
    assert_eq!((arm.yaw, arm.pitch), ([-150.0, 150.0], [-20.0, 70.0]));
    assert_eq!(arm.fcs, "standard");
}

#[test]
fn an_edit_keeps_what_the_editor_does_not_know() {
    let mut doc = whole(json!({"aux_pylons": [
        {"side": "left", "model": "res://a.glb", "glow": 2},
        {"side": "top"},
    ]}));
    doc.set_arm_reach(Side::Left, 4.0);
    doc.set_arm_on(Side::Right, true);
    doc.set_arm_on(Side::Right, false);
    assert_eq!(
        saved(&doc),
        json!({"aux_pylons": [
            {"side": "left", "model": "res://a.glb", "glow": 2, "reach": 4},
            {"side": "top"},
        ]})
    );
    doc.reset_arm(Side::Left, ArmKey::Reach);
    assert!(!doc.arm_has(Side::Left, ArmKey::Reach));
}

#[test]
fn removing_the_last_arm_removes_the_key() {
    let mut doc = whole(json!({"aux_pylons": [{"side": "left"}], "note": 1}));
    doc.set_arm_on(Side::Left, false);
    assert_eq!(saved(&doc), json!({"note": 1}));
}

#[test]
fn a_patch_over_a_game_file_holds_only_what_changed() {
    let mut doc = patched(json!({"armour": {"torso": 150}}), json!({}));
    doc.set_arm_on(Side::Right, true);
    doc.set_arm_reach(Side::Right, 3.0);
    assert_eq!(
        saved(&doc),
        json!({"aux_pylons": [{"side": "right", "offset": [0, 0, 0], "reach": 3}]})
    );
    doc.set_arm_on(Side::Right, false);
    assert!(doc.changes_nothing());
}

#[test]
fn the_shoulder_pylons_take_one_profile_or_one_each() {
    let mut doc = whole(json!({}));
    assert_eq!(doc.machine_fcs(), MachineFcs::Both("standard".into()));
    doc.set_machine_fcs(MachineFcs::Both("mk2".into()));
    assert_eq!(saved(&doc), json!({"pylon_fcs": "mk2"}));
    let split = MachineFcs::Split(["mk2".into(), "standard".into()]);
    doc.set_machine_fcs(split.clone());
    assert_eq!(saved(&doc), json!({"pylon_fcs": ["mk2", "standard"]}));
    assert_eq!(doc.machine_fcs(), split);
    doc.set_machine_fcs(MachineFcs::Split(["standard".into(), "standard".into()]));
    assert_eq!(saved(&doc), json!({}));
    doc.set_machine_fcs(MachineFcs::Both("standard".into()));
    assert_eq!(saved(&doc), json!({}));
}

#[test]
fn the_reference_gives_the_arm_ranges() {
    let rows: String = ndiv_mod_manager::equipment::STATS
        .iter()
        .map(|spec| format!("  {}   0 - 100  5  5\n", spec.key))
        .collect();
    let readme = format!(
        "(24 characters at most)\ncharges (1-9)\n1 to 3 zoom levels, 4 to 12 (Z)\n\
         A gun's numbers (\"stats\"). \n{rows}Pellets x rate can't be more than 60\n\
         by name: bang ... \n.mp3 up to 2 MB\n"
    );
    let mut limits = Limits::parse(&readme, None).unwrap();
    let file = json!({"path": "data/tsf_stats/<id>.json", "title": "TSF",
        "keys": [{"key": "aux_pylons[].reach", "min": 1, "max": 6}]});
    let reference = json!({"format": 1, "files": [file]}).to_string();
    limits.apply(&Reference::parse(reference.as_bytes()).unwrap());
    assert_eq!(limits.arm(ArmKey::Reach), Some(&(1.0..=6.0)));
    assert_eq!(limits.arm(ArmKey::Yaw), None);
}
