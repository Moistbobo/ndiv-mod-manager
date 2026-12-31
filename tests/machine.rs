use std::fs;
use std::sync::Arc;

use ndiv_mod_manager::equipment::{
    ARMOUR, ARMOUR_PAIRS, DRAG, Document, MOVEMENT, MachineSpec, RackMount, Side, game_files,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::reference::Reference;
use serde_json::{Value, json};

fn patched(game: Value, patch: Value) -> Document {
    let game = Arc::new(game.as_object().unwrap().clone());
    Document::patched(game, patch.to_string().as_bytes()).unwrap()
}

fn saved(doc: &Document) -> Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

fn one(spec: &MachineSpec) -> &[MachineSpec] {
    std::slice::from_ref(spec)
}

const TORSO: &MachineSpec = &ARMOUR[0];
const DRAG_FWD: &MachineSpec = &DRAG[0];

/// Made-up ranges; the standards are the ones the tests set values back to.
fn limits() -> Limits {
    let readme = "(24 characters at most)\ncharges (1-9)\n1 to 3 zoom levels, 4 to 12 (Z)\n\
                  A gun's numbers (\"stats\"). \n";
    let rows: String = ndiv_mod_manager::equipment::STATS
        .iter()
        .map(|spec| format!("  {}   0 - 100  5  5\n", spec.key))
        .collect();
    let tail = "Pellets x rate can't be more than 60\nby name: bang ... \n.mp3 up to 2 MB\n";
    let mut limits = Limits::parse(&format!("{readme}{rows}{tail}"), None).unwrap();
    let keys: Vec<Value> = [
        ("armour.torso", 150.0, 37.5, 600.0),
        ("armour.l_arm", 100.0, 25.0, 400.0),
        ("armour.r_arm", 100.0, 25.0, 400.0),
        ("flight.drag_fwd", 1.0, 0.5, 2.0),
    ]
    .iter()
    .map(|(key, default, min, max)| json!({"key": key, "default": default, "min": min, "max": max}))
    .collect();
    let file = json!({"path": "data/tsf_stats/<id>.json", "title": "TSF", "keys": keys});
    let reference = json!({"format": 1, "files": [file]}).to_string();
    limits.apply(&Reference::parse(reference.as_bytes()).unwrap());
    limits
}

#[test]
fn a_changed_armour_value_saves_under_the_british_spelling() {
    let mut doc = patched(json!({}), json!({}));
    doc.set_machine(one(TORSO), 300.0, Some(&limits()));
    assert_eq!(saved(&doc), json!({"armour": {"torso": 300}}));
    doc.set_machine(one(TORSO), 37.5, Some(&limits()));
    assert_eq!(saved(&doc), json!({"armour": {"torso": 37.5}}));
}

#[test]
fn a_pair_and_a_copy_write_both_sides() {
    let limits = limits();
    let arms = &ARMOUR_PAIRS[0];
    let mut doc = patched(json!({}), json!({}));
    assert!(doc.armour_sides_match(Some(&limits)));
    doc.set_machine(&arms.sides, 200.0, Some(&limits));
    assert_eq!(saved(&doc)["armour"], json!({"l_arm": 200, "r_arm": 200}));

    let mut doc = patched(json!({}), json!({"armour": {"l_arm": 200, "r_leg": 50}}));
    assert!(!doc.armour_sides_match(Some(&limits)));
    doc.copy_armour_to_right(Some(&limits));
    assert!(doc.armour_sides_match(Some(&limits)));
    assert_eq!(saved(&doc)["armour"], json!({"l_arm": 200, "r_arm": 200}));
}

#[test]
fn a_side_left_at_the_standard_matches_one_that_states_it() {
    let doc = patched(json!({}), json!({"armour": {"l_arm": 100}}));
    assert!(doc.armour_sides_match(Some(&limits())));
}

#[test]
fn going_back_to_the_standard_or_the_games_value_drops_the_key() {
    let limits = limits();
    let games = json!({"flight": {"drag_fwd": 1.15}});
    let mut doc = patched(games, json!({}));
    doc.set_machine(one(TORSO), 300.0, Some(&limits));
    doc.set_machine(one(DRAG_FWD), 1.0, Some(&limits));
    assert_eq!(saved(&doc)["flight"], json!({"drag_fwd": 1}));
    doc.set_machine(one(TORSO), 150.0, Some(&limits));
    doc.set_machine(one(DRAG_FWD), 1.15, Some(&limits));
    assert!(doc.changes_nothing());
}

#[test]
fn keys_the_editor_does_not_know_survive_a_save() {
    let mut extra = json!({
        "pauldron_mounts": [{"side": "left"}],
        "armor": {"torso": 1},
        "move": {"extra": 2},
    });
    let mut whole = Document::parse(extra.to_string().as_bytes()).unwrap();
    let mut patch = patched(json!({}), extra.clone());
    let walk = &MOVEMENT[0].1[0];
    for doc in [&mut whole, &mut patch] {
        doc.set_machine(one(TORSO), 300.0, Some(&limits()));
        doc.set_machine(one(walk), 1.25, None);
        doc.reset_machine(one(TORSO));
    }
    extra["move"]["walk_speed"] = json!(1.25);
    assert_eq!(saved(&whole), extra);
    assert_eq!(saved(&patch), extra);
}

#[test]
fn the_kits_reference_gives_ranges_and_standards() {
    let limits = limits();
    let torso = limits.machine("armour.torso").unwrap();
    assert_eq!(torso.range, Some(37.5..=600.0));
    assert_eq!(torso.default, Some(json!(150.0)));
    assert!(limits.machine("move.walk_speed").is_none());
}

#[test]
fn the_kits_machines_are_listed_with_the_files_it_lacks() {
    let t = tempfile::tempdir().unwrap();
    let kit = game::modding_kit_files(t.path());
    fs::create_dir_all(kit.join("data/equipment/guns")).unwrap();
    fs::write(kit.join("data/equipment/guns/g.json"), "{}").unwrap();
    let listed = || game_files(t.path()).into_keys().collect::<Vec<_>>();
    assert_eq!(listed(), ["data/equipment/guns/g.json"]);

    fs::create_dir_all(kit.join("data/tsf_stats")).unwrap();
    fs::write(kit.join("data/tsf_stats/f4.json"), "{}").unwrap();
    assert_eq!(
        listed(),
        [
            "data/equipment/guns/g.json",
            "data/pylon_fcs.json",
            "data/tsf_stats/f4.json",
            "data/tsf_stats/s94.json",
        ]
    );
}

#[test]
fn a_shoulder_switched_on_saves_a_mount_and_off_removes_it() {
    for mut doc in [
        Document::parse(b"{}").unwrap(),
        patched(json!({}), json!({})),
    ] {
        doc.set_rack_mount_on(Side::Right, true);
        let mount = json!({"side": "right", "offset": [0, 0, 0], "rot": [0, 0, 0]});
        assert_eq!(saved(&doc), json!({"pauldron_mounts": [mount]}));
        doc.set_rack_mount_on(Side::Right, false);
        assert_eq!(saved(&doc), json!({}));
    }
}

#[test]
fn mirroring_gives_the_other_side_the_mirror_image_either_way() {
    for from in Side::ALL {
        let mut doc = patched(json!({}), json!({}));
        doc.set_rack_mount_on(from, true);
        doc.set_rack_offset(from, [0.9, 1.3, 0.4]);
        doc.set_rack_rot(from, [8.0, 5.0, 0.0]);
        doc.mirror_rack_mount(from);
        let mirrored = RackMount {
            offset: [-0.9, 1.3, 0.4],
            rot: [8.0, -5.0, 0.0],
        };
        assert_eq!(doc.rack_mount(from.other()), Some(mirrored));
        assert!(!saved(&doc).to_string().contains("-0.0,"));
    }
}

#[test]
fn editing_a_mount_keeps_what_the_editor_does_not_know() {
    let games = json!({"armour": {"torso": 150}});
    let patch = json!({
        "pauldron_mounts": [{"side": "top"}, {"side": "left", "note": "a"}],
        "move": {"extra": 2},
    });
    let mut doc = patched(games, patch);
    doc.set_rack_offset(Side::Left, [1.234, 0.0, 0.0]);
    doc.set_rack_mount_on(Side::Right, true);
    doc.set_rack_mount_on(Side::Right, false);
    assert_eq!(
        saved(&doc),
        json!({
            "pauldron_mounts": [
                {"side": "top"},
                {"side": "left", "note": "a", "offset": [1.23, 0.0, 0.0]},
            ],
            "move": {"extra": 2},
        })
    );
}
