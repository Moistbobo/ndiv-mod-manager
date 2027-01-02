//! `ndivmm-cli` on the kinds of file beyond guns and shields: each change leaves the files the
//! window would, and `check` reports what the window would not allow.

mod common;

use std::path::Path;
use std::sync::Arc;

use common::*;
use ndiv_mod_manager::equipment::{
    self, Document, ItemRef, Lockable, Locks, MachineFcs, ModelSlot, NOZZLE, Part, PendingFiles,
    Side, machine_specs, set_lock,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{
    FIELDS, FieldSpec, HANGAR_FIELDS, LOCK_FIELDS, ProjectileKind, RACK_FIELDS,
};
use ndiv_mod_manager::session::Locked;
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::tscn::{self, Layout, Nose, Picked};
use serde_json::json;

const CORE: &str = "app/store/core";

/// The ranges `mod_reference.json` states for what the README leaves out.
const REFERENCE: &str = r#"{"format":1,"files":[
    {"path":"data/equipment/guns/<id>.json","title":"Gun","keys":[
        {"key":"projectile.damage","min":0,"max":500},
        {"key":"lock.time_s","min":0.05,"max":5},
        {"key":"drag","min":0,"max":0.3}
    ]},
    {"path":"data/equipment/racks/<id>.json","title":"Rack","keys":[
        {"key":"missiles","min":1,"max":24}
    ]},
    {"path":"data/tsf_stats/<id>.json","title":"Machine","keys":[
        {"key":"armour.torso","min":0,"max":100},
        {"key":"move.walk_speed","min":0.5,"max":2}
    ]}
]}"#;

fn reference(dir: &Path) {
    write(
        &dir.join("mods/MODDING_KIT/mod_reference.json"),
        REFERENCE.as_bytes(),
    );
}

/// The mod's item at `rel`, opened as the editor opens it.
fn item(locked: &Locked, mods: &[StoreMod], rel: &str) -> (StoreMod, ItemRef, Vec<u8>, Document) {
    let m = core(mods).clone();
    let items = equipment::items(&m).unwrap();
    let item = items.into_iter().find(|i| i.rel == rel).unwrap();
    let opened = equipment::read(&m, &item.rel).unwrap();
    let game_files = equipment::game_files(locked.config.game_dir.as_deref().unwrap());
    let mut doc = equipment::parse_item(&item, &opened, &game_files).unwrap();
    doc.inherit(equipment::inherited_blocks(&m, &item, &doc, &game_files));
    assert!(equipment::has_form(&item, &doc), "the window has no form");
    (m, item, opened, doc)
}

/// Saves what `change` makes of the item, as the editor's Save does.
fn save(
    locked: &mut Locked,
    mods: &[StoreMod],
    rel: &str,
    change: impl FnOnce(&mut Document, &Limits),
) {
    let (m, item, opened, mut doc) = item(locked, mods, rel);
    let limits = Limits::for_game(locked.config.game_dir.as_deref().unwrap()).unwrap();
    change(&mut doc, &limits);
    let new = doc.to_bytes();
    let file = Some((opened.as_slice(), new.as_slice(), &Default::default()));
    locked.write_item(&m, &item, file, None).unwrap();
}

/// Refused, with the range in the error and nothing written.
fn out_of_range(dir: &Path, args: &[&str], range: &str) {
    let before = files(dir);
    let error = refused(dir, args);
    let said = error["error"].as_str().unwrap();
    assert!(said.contains(range), "{args:?}: {said}");
    assert_eq!(files(dir), before, "{args:?}");
}

fn problems(dir: &Path) -> String {
    ok(dir, &["check", "core"])["problems"].to_string()
}

fn field(key: &str) -> &'static FieldSpec {
    FIELDS
        .iter()
        .chain(LOCK_FIELDS)
        .chain(HANGAR_FIELDS)
        .chain(RACK_FIELDS)
        .find(|spec| spec.path().join(".") == key)
        .unwrap()
}

const POD: &str = "data/equipment/racks/pod.json";

fn pod(dir: &Path) {
    reference(dir);
    put(
        dir,
        &format!("{CORE}/{POD}"),
        &json!({ "name": "Pod", "model": "res://assets/mods/core/pod.tscn", "heat": 1 }),
    );
    write(&dir.join(format!("{CORE}/assets/mods/core/pod.tscn")), b"x");
}

#[test]
fn a_rack_is_saved_as_the_window_saves_it() {
    let args = [
        "items",
        "set",
        "core",
        "rack:pod",
        "name=Big pod",
        "missiles=8",
        "salvo_gap=0.25",
        "muzzle=1,2,3",
        "projectile.damage=40",
        "lock.time_s=1.5",
        "picker=other",
    ];
    let (tmp, printed) = alike(pod, &args, |_, locked, mods| {
        save(locked, mods, POD, |doc, limits| {
            doc.set_text("name", "Big pod");
            doc.set_field_number(field("missiles"), 8.0, Some(limits));
            doc.set_field_number(field("salvo_gap"), 0.25, Some(limits));
            doc.set_muzzle(Some([1.0, 2.0, 3.0]));
            doc.set_field_number(field("projectile.damage"), 40.0, Some(limits));
            doc.set_field_number(field("lock.time_s"), 1.5, Some(limits));
            doc.set_text("picker", "other");
        });
    });
    assert_eq!(printed["kind"], "rack");
    assert_eq!(printed["fields"]["missiles"]["max"], 24.0);
    let dir = tmp.path();
    assert_eq!(doc_kind(dir), ProjectileKind::Missile);
    let listed = ok(dir, &["items", "list", "core"]);
    assert_eq!(listed["items"][0]["kind"], "rack");
    ok(dir, &["items", "restore", "core", "pod"]);
    let restored = ok(dir, &["items", "show", "core", "pod"]);
    assert_eq!(restored["file"]["name"], "Pod");
}

/// What the rack fires.
fn doc_kind(dir: &Path) -> ProjectileKind {
    let bytes = std::fs::read(dir.join(format!("{CORE}/{POD}"))).unwrap();
    Document::parse_rack(&bytes)
        .unwrap()
        .projectile_kind()
        .unwrap()
}

#[test]
fn a_rack_out_of_range_is_refused_and_checked() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    pod(dir);
    out_of_range(
        dir,
        &["items", "set", "core", "pod", "missiles=25"],
        "1 to 24",
    );
    out_of_range(
        dir,
        &["items", "set", "core", "pod", "muzzle=0,0,51"],
        "-50 to 50",
    );
    out_of_range(
        dir,
        &["items", "set", "core", "pod", "projectile.damage=501"],
        "0 to 500",
    );
    let forced = [
        "items",
        "set",
        "core",
        "pod",
        "missiles=25",
        "muzzle=0,0,51",
    ];
    ok(dir, &[&forced[..], &["--force"]].concat());
    // The window's rack page has no sounds.
    let error = refused(dir, &["items", "set", "core", "pod", "sound.fire=bang"]);
    assert!(error.to_string().contains("no setting"), "{error}");
    let found = problems(dir);
    for wanted in ["missiles is 25", "muzzle is [0.0,0.0,51.0], outside"] {
        assert!(found.contains(wanted), "{wanted}: {found}");
    }
}

const F4_PATCH: &str = "patches/core/data/tsf_stats/f4.json";

/// A whole file of one machine and a patch of another.
fn machines(dir: &Path) {
    reference(dir);
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/tsf_stats/f4.json",
        &json!({ "armour": { "torso": 20, "head": 10 } }),
    );
    put(
        dir,
        &format!("{CORE}/data/tsf_stats/mine.json"),
        &json!({ "armour": { "torso": 30 } }),
    );
    put(dir, &format!("{CORE}/{F4_PATCH}"), &json!({}));
}

#[test]
fn a_machine_and_its_patch_are_saved_as_the_window_saves_them() {
    let changes = [
        "armour.torso=40",
        "move.walk_speed=1.25",
        "pauldron_mounts.left=true",
        "pauldron_mounts.left.offset=-0.9,1.3,0.4",
        "pauldron_mounts.left.rot=0,10,0",
        "aux_pylons.right=true",
        "aux_pylons.right.part=hips",
        "aux_pylons.right.offset=1,2,3",
        "aux_pylons.right.yaw=-90,90",
        "aux_pylons.right.reach=3",
        "pylon_fcs=standard,standard",
    ];
    for (name, rel) in [("mine", "data/tsf_stats/mine.json"), ("f4", F4_PATCH)] {
        let args = [&["items", "set", "core", name][..], &changes].concat();
        let (tmp, printed) = alike(machines, &args, |_, locked, mods| {
            save(locked, mods, rel, |doc, limits| {
                let spec = |key| machine_specs().find(|s| s.key == key).unwrap();
                for (key, value) in [("armour.torso", 40.0), ("move.walk_speed", 1.25)] {
                    doc.set_machine(std::slice::from_ref(spec(key)), value, Some(limits));
                }
                doc.set_rack_mount_on(Side::Left, true);
                doc.set_rack_offset(Side::Left, [-0.9, 1.3, 0.4]);
                doc.set_rack_rot(Side::Left, [0.0, 10.0, 0.0]);
                doc.set_arm_on(Side::Right, true);
                doc.set_arm_part(Side::Right, Part::Hips);
                doc.set_arm_offset(Side::Right, [1.0, 2.0, 3.0]);
                doc.set_arm_yaw(Side::Right, [-90.0, 90.0]);
                doc.set_arm_reach(Side::Right, 3.0);
                let standard = "standard".to_owned();
                doc.set_machine_fcs(MachineFcs::Split([standard.clone(), standard]));
            });
        });
        assert_eq!(printed["kind"], "machine");
        assert_eq!(printed["fields"]["armour.torso"]["in_file"], 40);
        assert_eq!(problems(tmp.path()), "[]");
    }
}

#[test]
fn a_machine_out_of_range_is_refused_and_checked() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    machines(dir);
    let set = ["items", "set", "core", "f4"];
    out_of_range(dir, &[&set[..], &["armour.torso=101"]].concat(), "0 to 100");
    out_of_range(
        dir,
        &[
            &set[..],
            &[
                "pauldron_mounts.left=true",
                "pauldron_mounts.left.offset=11,0,0",
            ],
        ]
        .concat(),
        "-10 to 10",
    );
    out_of_range(
        dir,
        &[
            &set[..],
            &["aux_pylons.left=true", "aux_pylons.left.reach=9"],
        ]
        .concat(),
        "0.5 to 8",
    );
    refused(dir, &[&set[..], &["aux_pylons.left.reach=3"]].concat());
    let bad = [
        "armour.torso=101",
        "aux_pylons.left=true",
        "aux_pylons.left.yaw=-181,0",
        "pylon_fcs=nobody",
        "--force",
    ];
    ok(dir, &[&set[..], &bad].concat());
    let found = problems(dir);
    for wanted in [
        "f4.json: armour.torso is 101, outside 0 to 100",
        "aux_pylons.left.yaw is [-181,0], outside -180 to 180",
        "pylon_fcs is \\\"nobody\\\"",
    ] {
        assert!(found.contains(wanted), "{wanted}: {found}");
    }
}

#[test]
fn an_empty_value_for_one_side_leaves_the_games_parts_in_a_patched_machine() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    machines(dir);
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/tsf_stats/f4.json",
        &json!({
            "pauldron_mounts": [{ "side": "left", "offset": [1, 1, 1] }],
            "aux_pylons": [{ "side": "left", "part": "torso", "reach": 1 }],
        }),
    );
    let before = files(dir);
    for key in [
        "pauldron_mounts.left",
        "aux_pylons.left",
        "aux_pylons.left.reach",
    ] {
        let error = refused(dir, &["items", "set", "core", "f4", &format!("{key}=")]);
        assert!(error.to_string().contains("patch"), "{key}: {error}");
    }
    assert_eq!(files(dir), before);
}

const TSF: &str = "tsf/mine/tsf.json";

fn custom_tsf(dir: &Path) {
    reference(dir);
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/tsf_stats/f4.json",
        &json!({ "armour": { "torso": 20, "head": 10 }, "move": { "turn": 1.5 } }),
    );
    put(
        dir,
        &format!("{CORE}/{TSF}"),
        &json!({ "name": "Mine", "base": "f4", "rig": { "nozzle_dir": [0, 0, 1] } }),
    );
    write(&dir.join(format!("{CORE}/tsf/mine/mine.glb")), b"x");
    put(
        dir,
        &format!("{CORE}/data/research/core.json"),
        &json!({ "nodes": [{ "id": "core_node" }] }),
    );
}

#[test]
fn a_custom_tsf_is_saved_as_the_window_saves_it() {
    let args = [
        "items",
        "set",
        "core",
        "tsf:mine",
        "armour.head=12",
        "nozzle.r.x=0.5",
        "nozzle.r.pitch=10",
        "nozzle.mirror=false",
        "nozzle.l.size=1.5",
        "cockpit=hide",
        "cockpit_offset=0,0.5,0",
        "cockpit_voice=german",
        "requires_tech=core_node",
    ];
    let (tmp, printed) = alike(custom_tsf, &args, |_, locked, mods| {
        save(locked, mods, TSF, |doc, limits| {
            let machine = |key| machine_specs().find(|s| s.key == key).unwrap();
            let nozzle = |key| NOZZLE.iter().find(|s| s.key == key).unwrap();
            let head = std::slice::from_ref(machine("armour.head"));
            doc.set_machine(head, 12.0, Some(limits));
            doc.set_nozzle(Side::Right, nozzle("x"), 0.5);
            doc.set_nozzle(Side::Right, nozzle("pitch"), 10.0);
            doc.set_nozzle_mirrored(Side::Right, false);
            doc.set_nozzle(Side::Left, nozzle("size"), 1.5);
            doc.set_cockpit_hidden(true);
            doc.set_cockpit_offset([0.0, 0.5, 0.0]);
            doc.set_cockpit_voice("german");
            doc.set_text("requires_tech", "core_node");
        });
    });
    assert_eq!(printed["kind"], "tsf");
    assert_eq!(printed["fields"]["move.turn"]["game"], 1.5);
    // The block it inherited goes in with the first number written to it.
    assert_eq!(
        printed["file"]["armour"],
        json!({ "torso": 20, "head": 12 })
    );
    assert_eq!(problems(tmp.path()), "[]");
}

#[test]
fn a_custom_tsf_out_of_range_is_refused_and_checked() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    custom_tsf(dir);
    let set = ["items", "set", "core", "mine"];
    out_of_range(
        dir,
        &[&set[..], &["nozzle.r.size=3"]].concat(),
        "0.4 to 2.5",
    );
    out_of_range(
        dir,
        &[&set[..], &["cockpit_offset=0,11,0"]].concat(),
        "-10 to 10",
    );
    refused(dir, &[&set[..], &["cockpit_voice=martian"]].concat());
    refused(dir, &[&set[..], &["requires_tech=nowhere"]].concat());
    let bad = ["nozzle.r.size=3", "requires_tech=nowhere", "--force"];
    ok(dir, &[&set[..], &bad].concat());
    let found = problems(dir);
    for wanted in [
        "tsf.json: nozzle.r.size is 3, outside 0.4 to 2.5",
        "requires_tech is \\\"nowhere\\\"",
    ] {
        assert!(found.contains(wanted), "{wanted}: {found}");
    }
}

const FCS: &str = "patches/core/data/pylon_fcs.json";

fn aim_profiles(dir: &Path) {
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/tsf_stats/f4.json",
        &json!({}),
    );
    put(dir, &format!("{CORE}/{FCS}"), &json!({}));
}

#[test]
fn aim_profiles_are_saved_as_the_window_saves_them() {
    let args = [
        "items",
        "set",
        "core",
        "fcs:pylon_fcs",
        "profiles.mk2=true",
        "profiles.mk2.spread=0.002",
        "profiles.mk2.score.laser=250.4",
        "profiles.standard.range.tank=900",
        "profiles.standard.scan_s=0.5",
        "profiles.standard.scan_s=",
    ];
    let (tmp, printed) = alike(aim_profiles, &args, |_, locked, mods| {
        save(locked, mods, FCS, |doc, _| {
            doc.add_profile("mk2").unwrap();
            doc.set_profile_value("mk2", &["spread"], 0.002, 4);
            doc.set_profile_value("mk2", &["score", "laser"], 250.4, 0);
            doc.set_profile_value("standard", &["range", "tank"], 900.0, 0);
            doc.set_profile_value("standard", &["scan_s"], 0.5, 2);
            doc.reset_profile_value("standard", &["scan_s"]);
        });
    });
    assert_eq!(
        printed["fields"]["profiles.mk2.score.laser"]["in_file"],
        250
    );
    let dir = tmp.path();
    assert_eq!(problems(dir), "[]");
    let set = ["items", "set", "core", "pylon_fcs"];
    out_of_range(
        dir,
        &[&set[..], &["profiles.mk2.fire_deg=31"]].concat(),
        "0.5 to 30",
    );
    out_of_range(
        dir,
        &[&set[..], &["profiles.mk2.range.tank=3001"]].concat(),
        "0 to 3000",
    );
    refused(dir, &[&set[..], &["profiles.other.spread=0.002"]].concat());
    refused(dir, &[&set[..], &["profiles.standard=true"]].concat());
    ok(
        dir,
        &[&set[..], &["profiles.mk2.fire_deg=31", "--force"]].concat(),
    );
    let found = problems(dir);
    let wanted = "pylon_fcs.json: profiles.mk2.fire_deg is 31, outside 0.5 to 30";
    assert!(found.contains(wanted), "{found}");
    let removed = ok(dir, &[&set[..], &["profiles.mk2=false"]].concat());
    assert_eq!(removed["fields"]["profiles.mk2"], serde_json::Value::Null);
}

const BETA: &str = "patches/core/data/beta_kinds.json";

fn beta_classes(dir: &Path) {
    write(
        &dir.join("mods/MODDING_KIT/mod_reference.json"),
        br#"{"format":1,"files":[{"path":"data/beta_kinds.json","title":"BETA","keys":[
            {"key":"kinds.tank.hp","min":1,"max":100},
            {"key":"kinds.tank.armour.front.rifle","min":0,"max":4}
        ]}]}"#,
    );
    put(
        dir,
        "mods/MODDING_KIT/game_files/data/beta_kinds.json",
        &json!({ "kinds": { "tank": { "hp": 7, "armour": { "front": { "rifle": 1 } } } } }),
    );
    put(dir, &format!("{CORE}/{BETA}"), &json!({}));
}

#[test]
fn beta_classes_are_saved_as_the_window_saves_them() {
    let args = [
        "items",
        "set",
        "core",
        "beta:beta_kinds",
        "kinds.tank.hp=12",
        "kinds.tank.armour.front.rifle=0.5",
    ];
    let (tmp, printed) = alike(beta_classes, &args, |_, locked, mods| {
        save(locked, mods, BETA, |doc, _| {
            doc.set_beta(&["kinds", "tank", "hp"], 12.0);
            doc.set_beta(&["kinds", "tank", "armour", "front", "rifle"], 0.5);
        });
    });
    assert_eq!(printed["fields"]["kinds.tank.hp"]["game"], 7);
    let dir = tmp.path();
    assert_eq!(problems(dir), "[]");
    let set = ["items", "set", "core", "beta_kinds"];
    out_of_range(
        dir,
        &[&set[..], &["kinds.tank.hp=101"]].concat(),
        "1 to 100",
    );
    refused(dir, &[&set[..], &["kinds.tank.speed=1"]].concat());
    ok(dir, &[&set[..], &["kinds.tank.hp=101", "--force"]].concat());
    let found = problems(dir);
    let wanted = "beta_kinds.json: kinds.tank.hp is 101, outside 1 to 100";
    assert!(found.contains(wanted), "{found}");
    let reset = ok(dir, &[&set[..], &["kinds.tank.hp="]].concat());
    assert_eq!(
        reset["file"]["kinds"]["tank"]["hp"],
        serde_json::Value::Null
    );
}

const PILOTS: &str = "patches/core/data/pilot_ranks.json";

fn pilot_classes(dir: &Path) {
    put(
        dir,
        &format!("{CORE}/{PILOTS}"),
        &json!({ "classes": { "__merge_by_id": [{ "id": "ACE", "name": "Best" }] } }),
    );
}

#[test]
fn pilot_classes_are_saved_as_the_window_saves_them() {
    let args = [
        "items",
        "set",
        "core",
        "pilots:pilot_ranks",
        "ACE.skill.react=0.5",
        "VETERAN.melee.parry=0.55",
        "VETERAN.melee.tempo=1,2",
    ];
    let (tmp, _) = alike(pilot_classes, &args, |_, locked, mods| {
        save(locked, mods, PILOTS, |doc, _| {
            doc.set_class_value("ACE", "skill.react", Some(json!(0.5)));
            doc.set_class_value("VETERAN", "melee.parry", Some(json!(0.55)));
            doc.set_class_value("VETERAN", "melee.tempo", Some(json!([1.0, 2.0])));
        });
    });
    let dir = tmp.path();
    assert_eq!(problems(dir), "[]");
    let set = ["items", "set", "core", "pilot_ranks"];
    out_of_range(
        dir,
        &[&set[..], &["ACE.skill.react=21"]].concat(),
        "0 to 20",
    );
    out_of_range(
        dir,
        &[&set[..], &["ACE.melee.parry=1.5"]].concat(),
        "0 to 1",
    );
    out_of_range(
        dir,
        &[&set[..], &["ACE.melee.tempo=0,2"]].concat(),
        "0.1 to 20",
    );
    ok(
        dir,
        &[&set[..], &["ACE.skill.react=21", "--force"]].concat(),
    );
    let found = problems(dir);
    let wanted = "pilot_ranks.json: ACE.skill.react is 21, outside 0 to 20";
    assert!(found.contains(wanted), "{found}");
}

const STRAIN: &str = "patches/core/data/servo_strain.json";

fn servo_strain(dir: &Path) {
    write(
        &dir.join("mods/MODDING_KIT/mod_reference.json"),
        br#"{"format":1,"files":[{"path":"data/servo_strain.json","title":"Strain","keys":[
            {"key":"drain_per_s","default":10,"min":1,"max":100},
            {"key":"moves.<move>.strain","min":0,"max":100}
        ]}]}"#,
    );
    put(dir, &format!("{CORE}/{STRAIN}"), &json!({}));
}

#[test]
fn servo_strain_is_saved_as_the_window_saves_it() {
    let args = [
        "items",
        "set",
        "core",
        "strain:servo_strain",
        "drain_per_s=20",
        "rest_s=2.256",
        "moves.vault.strain=40.4",
        "moves.vault.joints=legs",
    ];
    let (tmp, _) = alike(servo_strain, &args, |_, locked, mods| {
        save(locked, mods, STRAIN, |doc, _| {
            doc.set_strain(&["drain_per_s"], json!(20), Some(&json!(10)));
            doc.set_strain(&["rest_s"], json!(2.26), None);
            doc.set_strain(&["moves", "vault", "strain"], json!(40), None);
            doc.set_strain(&["moves", "vault", "joints"], json!("legs"), None);
        });
    });
    let dir = tmp.path();
    assert_eq!(problems(dir), "[]");
    let set = ["items", "set", "core", "servo_strain"];
    out_of_range(dir, &[&set[..], &["drain_per_s=0"]].concat(), "1 to 100");
    out_of_range(
        dir,
        &[&set[..], &["moves.vault.strain=101"]].concat(),
        "0 to 100",
    );
    refused(dir, &[&set[..], &["moves.vault.joints=head"]].concat());
    ok(dir, &[&set[..], &["drain_per_s=0", "--force"]].concat());
    let found = problems(dir);
    let wanted = "servo_strain.json: drain_per_s is 0, outside 1 to 100";
    assert!(found.contains(wanted), "{found}");
    // The game's own number leaves the patch.
    let back = ok(dir, &[&set[..], &["drain_per_s=10"]].concat());
    assert_eq!(back["file"]["drain_per_s"], serde_json::Value::Null);
}

const TREE: &str = "data/research/core.json";
const RIFLE: &str = "data/equipment/guns/rifle.json";

fn research_tree(dir: &Path) {
    put(
        dir,
        &format!("{CORE}/{TREE}"),
        &json!({
            "name": "Core",
            "currencies": [{ "id": "core_points1" }],
            "earn": {},
            "nodes": [
                { "id": "core_node1" },
                { "id": "core_node2", "requires": ["core_node1"] }
            ]
        }),
    );
    put(
        dir,
        &format!("{CORE}/{RIFLE}"),
        &json!({ "name": "Rifle", "requires_tech": "core_node2" }),
    );
}

/// Saves the tree and its unlocks as the editor's Save does.
fn save_tree(
    locked: &mut Locked,
    mods: &[StoreMod],
    change: impl FnOnce(&mut Document, &[Lockable], &mut Locks),
) {
    let (m, item, opened, mut doc) = item(locked, mods, TREE);
    let lockables = equipment::lockables(&m, &Default::default()).unwrap();
    let mut locks = Locks::new();
    change(&mut doc, &lockables, &mut locks);
    let new = doc.to_bytes();
    locked
        .write_tree(&m, &item, (&opened, &new), &locks, None)
        .unwrap();
}

fn json_at(dir: &Path, rel: &str) -> serde_json::Value {
    let bytes = std::fs::read(dir.join(format!("{CORE}/{rel}"))).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn a_tree_and_its_unlocks_are_saved_as_the_window_saves_them() {
    let args = [
        "items",
        "set",
        "core",
        "research:core",
        "desc=Ours",
        "currencies.core_points1.name=Data",
        "currencies.core_points1.cap=500",
        "earn.core_points1.sortie=4",
        "earn.core_points1.kill=0.05",
        "nodes.core_node1.cost.core_points1=10",
        "nodes.core_node1.unlocks=gun:rifle,machine:f15",
        "add=node",
    ];
    let (tmp, printed) = alike(research_tree, &args, |_, locked, mods| {
        save_tree(locked, mods, |doc, lockables, locks| {
            doc.set_text("desc", "Ours");
            doc.set_record("currencies", 0, "name", Some("Data".into()));
            doc.set_record("currencies", 0, "cap", Some(json!(500)));
            doc.set_value(&["earn", "core_points1", "sortie"], Some(json!(4)));
            doc.set_value(&["earn", "core_points1", "kill"], Some(json!(0.05)));
            doc.set_record("nodes", 0, "cost", Some(json!({ "core_points1": 10 })));
            for l in lockables {
                let rifle = l.target.rel == RIFLE;
                let f15 = l.target.key.last().is_some_and(|key| key == "f15");
                if rifle || f15 {
                    set_lock(locks, l, Some("core_node1".into()));
                }
            }
            let id = [("id".to_owned(), "core_node3".into())];
            doc.push_entry("nodes", id.into_iter().collect());
        });
    });
    assert_eq!(printed["kind"], "research");
    let dir = tmp.path();
    assert_eq!(json_at(dir, RIFLE)["requires_tech"], "core_node1");
    assert_eq!(
        json_at(dir, "patches/core/data/tsf_models.json")["requires_tech"]["f15"],
        "core_node1"
    );
    assert_eq!(json_at(dir, TREE)["desc"], "Ours");
    assert_eq!(problems(dir), "[]");

    // Removing the node takes the unlock and the need for it along.
    let set = ["items", "set", "core", "research:core"];
    ok(dir, &[&set[..], &["nodes.core_node1=false"]].concat());
    assert_eq!(
        json_at(dir, RIFLE)["requires_tech"],
        serde_json::Value::Null
    );
    assert_eq!(
        json_at(dir, TREE)["nodes"],
        json!([{ "id": "core_node2" }, { "id": "core_node3" }])
    );
}

#[test]
fn a_tree_out_of_range_is_refused_and_checked() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    research_tree(dir);
    let set = ["items", "set", "core", "research:core"];
    out_of_range(
        dir,
        &[&set[..], &["currencies.core_points1.cap=2000000"]].concat(),
        "0 to 1000000",
    );
    out_of_range(
        dir,
        &[&set[..], &["nodes.core_node1.cost.core_points1=-1"]].concat(),
        "0 to 1000000",
    );
    refused(
        dir,
        &[&set[..], &["nodes.core_node1.unlocks=gun:nope"]].concat(),
    );
    refused(
        dir,
        &[&set[..], &["nodes.core_node1.requires=nope"]].concat(),
    );
    let bad = ["currencies.core_points1.cap=2000000", "--force"];
    ok(dir, &[&set[..], &bad].concat());
    let found = problems(dir);
    let wanted = "core.json: currencies.core_points1.cap is 2000000, outside 0 to 1000000";
    assert!(found.contains(wanted), "{found}");
}

#[test]
fn a_large_tree_is_still_checked_and_edited() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    let nodes: Vec<_> = (0..200).map(|n| json!({ "id": format!("n{n}") })).collect();
    let mut nodes = json!(nodes);
    nodes[150]["cost"] = json!({ "core_points1": -1 });
    put(
        dir,
        &format!("{CORE}/{TREE}"),
        &json!({ "currencies": [{ "id": "core_points1" }], "nodes": nodes }),
    );
    let found = problems(dir);
    assert!(
        found.contains("nodes.n150.cost.core_points1 is -1, outside 0 to 1000000"),
        "{found}"
    );
    let set = ["items", "set", "core", "research:core"];
    ok(
        dir,
        &[
            &set[..],
            &["nodes.n7.cost.core_points1=3", "nodes.n7.name=Seven"],
        ]
        .concat(),
    );
    let node = &json_at(dir, TREE)["nodes"][7];
    assert_eq!(node["cost"], json!({ "core_points1": 3 }));
    assert_eq!(node["name"], "Seven");
}

#[test]
fn a_racks_model_is_converted_as_the_window_converts_it() {
    let picked = tempfile::tempdir().unwrap();
    let source = picked.path().join("box.glb");
    write(&source, &triangle());
    let arg = format!("model={}", source.display());
    let args = ["items", "set", "core", "pod", &arg, "--nose", "up"];
    let (tmp, _) = alike(pod, &args, |_, locked, mods| {
        let (m, item, opened, mut doc) = item(locked, mods, POD);
        let Picked::Model(model) = tscn::load(&source).unwrap() else {
            panic!("a .glb is converted");
        };
        let scene = tscn::write(&model, Nose::Up, Layout::Rack)
            .unwrap()
            .into_bytes();
        let mut added = PendingFiles::new();
        let rel = equipment::model_path(&m, &added, "box.glb", &scene).unwrap();
        doc.set_model(ModelSlot::Rack, &format!("res://{rel}"));
        added.insert(rel, Arc::new(scene));
        let new = doc.to_bytes();
        let file = Some((opened.as_slice(), new.as_slice(), &added));
        locked.write_item(&m, &item, file, None).unwrap();
    });
    let scene = format!("{CORE}/assets/mods/core/editor_models/box.tscn");
    assert!(tmp.path().join(scene).is_file());
}

#[test]
fn a_patch_without_the_kits_file_is_refused_and_named_by_check() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    put(dir, &format!("{CORE}/{BETA}"), &json!({}));
    let error = refused(dir, &["items", "show", "core", "beta_kinds"]);
    let said = error["error"].as_str().unwrap();
    assert!(said.contains("no form"), "{said}");
    let checked = ok(dir, &["check", "core"]);
    assert!(checked["warnings"].to_string().contains(BETA), "{checked}");
}
