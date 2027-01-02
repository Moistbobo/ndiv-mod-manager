use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use ndiv_mod_manager::equipment::{
    self, ARMOUR, ARMOUR_PAIRS, Backups, DRAG, Document, Kind, NOZZLE, NozzleSpec, PendingFiles,
    Side, custom_base, custom_model_path, inherited_stats, nozzle_direction,
};
use ndiv_mod_manager::model::{Source, nozzle_joints};
use ndiv_mod_manager::store::{Store, StoreMod};
use serde_json::{Value, json};

const TSF: &str = "tsf/f5/tsf.json";
const MANIFEST: &str = r#"{"id":"m","name":"M","version":"1"}"#;

fn folder_mod(root: &Path, files: &[(&str, &str)]) -> StoreMod {
    let mods = root.join("mods");
    for (rel, text) in [("mod.json", MANIFEST)].iter().chain(files) {
        let path = mods.join("m").join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    Store::new(mods).scan().unwrap().mods.remove(0)
}

fn zip_mod(root: &Path, files: &[(&str, &str)]) -> StoreMod {
    let mods = root.join("mods");
    fs::create_dir_all(&mods).unwrap();
    let mut zip = zip::ZipWriter::new(fs::File::create(mods.join("m.zip")).unwrap());
    for (rel, text) in [("mod.json", MANIFEST)].iter().chain(files) {
        zip.start_file(*rel, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    Store::new(mods).scan().unwrap().mods.remove(0)
}

fn doc(value: Value) -> Document {
    Document::parse(value.to_string().as_bytes()).unwrap()
}

fn saved(doc: &Document) -> Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

fn spec(key: &str) -> &'static NozzleSpec {
    NOZZLE.iter().find(|s| s.key == key).unwrap()
}

#[test]
fn a_custom_tsf_is_listed_as_a_machine_under_its_folder() {
    let files = [
        (TSF, "{}"),
        ("tsf/a/b/tsf.json", "{}"),
        ("tsf/tsf.json", "{}"),
        ("patches/m/tsf/f5/tsf.json", "{}"),
    ];
    let t = tempfile::tempdir().unwrap();
    let z = tempfile::tempdir().unwrap();
    for m in [folder_mod(t.path(), &files), zip_mod(z.path(), &files)] {
        let items = equipment::items(&m).unwrap();
        let machines: Vec<_> = items.iter().filter(|i| i.kind == Kind::Machine).collect();
        assert_eq!(machines.len(), 1, "{items:?}");
        assert_eq!((machines[0].rel.as_str(), machines[0].id()), (TSF, "f5"));
        assert_eq!(items.len(), 1, "{items:?}");
    }
}

#[test]
fn saving_a_change_keeps_joints_and_unknown_keys() {
    let original = json!({
        "id": "f5", "base": "f4", "model": "res://tsf/f5/f5.glb",
        "rig": {"hip_height": 10.929399, "arm": [2.765, -2e-6, 0.958197]},
        "materials": "own", "later": {"deep": [1, 2.5, "x"]},
        "nozzle": {"r": {"glow": 3, "z": 0.5}},
    });
    let text = original.to_string();
    let t = tempfile::tempdir().unwrap();
    let z = tempfile::tempdir().unwrap();
    for (root, m) in [
        (t.path(), folder_mod(t.path(), &[(TSF, &text)])),
        (z.path(), zip_mod(z.path(), &[(TSF, &text)])),
    ] {
        let item = equipment::items(&m).unwrap().remove(0);
        let opened = equipment::read(&m, TSF).unwrap();
        let mut draft = Document::parse(&opened).unwrap();
        draft.set_nozzle(Side::Right, spec("z"), 1.25);
        let backups = Backups::new(root.join("backups"));
        backups
            .save(&m, &item, &opened, &draft.to_bytes(), &PendingFiles::new())
            .unwrap();
        let written: Value = serde_json::from_slice(&equipment::read(&m, TSF).unwrap()).unwrap();
        let mut expected = original.clone();
        expected["nozzle"]["r"]["z"] = json!(1.25);
        assert_eq!(written, expected);
    }
}

#[test]
fn flame_voice_and_cockpit_settings_are_written_and_taken_out() {
    let mut doc = doc(json!({}));
    for spec in NOZZLE {
        doc.set_nozzle(Side::Right, spec, 1.5);
    }
    doc.set_cockpit_voice("german");
    doc.set_cockpit_hidden(true);
    doc.set_cockpit_offset([0.0, -0.254, 1.0]);
    doc.set_text("requires_tech", "ex_carbine");
    let written = saved(&doc);
    assert_eq!(
        written["nozzle"],
        json!({"r": {"x": 1.5, "y": 1.5, "z": 1.5, "pitch": 1.5, "yaw": 1.5, "size": 1.5,
                     "roll": 1.5, "width": 1.5, "thickness": 1.5}})
    );
    assert_eq!(written["cockpit_voice"], "german");
    assert_eq!(written["cockpit"], "hide");
    assert_eq!(written["cockpit_offset"], json!([0.0, -0.25, 1.0]));
    assert_eq!(written["requires_tech"], "ex_carbine");

    for spec in NOZZLE {
        doc.reset_nozzle(Side::Right, spec);
    }
    doc.set_cockpit_voice("japanese");
    doc.set_cockpit_hidden(false);
    doc.set_cockpit_offset([0.0, 0.0, 0.001]);
    doc.reset(&["requires_tech"]);
    assert_eq!(saved(&doc), json!({}));
}

#[test]
fn one_unit_stands_for_both_until_they_are_separated() {
    for (file, key) in [("r", "r"), ("l", "l")] {
        let mut doc = doc(json!({"nozzle": {file: {"x": 0.5}}}));
        assert!(doc.nozzle_mirrored());
        for side in Side::ALL {
            assert_eq!(doc.nozzle(side, spec("x")), Some(0.5));
        }
        doc.set_nozzle(Side::Left, spec("y"), 1.0);
        doc.set_nozzle(Side::Right, spec("z"), 2.0);
        assert_eq!(
            saved(&doc),
            json!({"nozzle": {key: {"x": 0.5, "y": 1, "z": 2}}})
        );
    }
}

#[test]
fn separating_copies_the_shown_unit_and_mirroring_keeps_it() {
    let mut doc = doc(json!({"nozzle": {"l": {"x": 0.5, "glow": 1}, "note": "kept"}}));
    doc.set_nozzle_mirrored(Side::Right, false);
    assert!(!doc.nozzle_mirrored());
    let unit = json!({"x": 0.5, "glow": 1});
    assert_eq!(
        saved(&doc)["nozzle"],
        json!({"l": unit, "r": unit, "note": "kept"})
    );
    doc.set_nozzle(Side::Left, spec("x"), -1.0);
    doc.set_nozzle_mirrored(Side::Left, true);
    assert_eq!(
        saved(&doc)["nozzle"],
        json!({"l": {"x": -1, "glow": 1}, "note": "kept"})
    );
}

#[test]
fn a_unit_emptied_while_separate_does_not_fall_back_to_the_other() {
    let mut doc = doc(json!({}));
    doc.set_nozzle_mirrored(Side::Right, false);
    assert_eq!(saved(&doc)["nozzle"], json!({"r": {"x": 0}, "l": {"x": 0}}));
    assert!(!doc.nozzle_is_set(Side::Right, spec("x")));
    doc.set_nozzle(Side::Left, spec("y"), 1.0);
    doc.set_nozzle(Side::Right, spec("y"), 2.0);
    doc.reset_nozzle(Side::Right, spec("x"));
    doc.reset_nozzle(Side::Right, spec("y"));
    assert!(!doc.nozzle_mirrored());
    assert_eq!(saved(&doc)["nozzle"]["r"], json!({"x": 0}));
    assert_eq!(doc.nozzle(Side::Right, spec("y")), None);
}

fn kit_files() -> BTreeMap<String, Arc<serde_json::Map<String, Value>>> {
    let f4 = json!({"flight": {"drag_fwd": 1.15, "drag_side": 3.45}});
    BTreeMap::from([(
        "data/tsf_stats/f4.json".to_owned(),
        Arc::new(f4.as_object().unwrap().clone()),
    )])
}

fn inheriting(m: &StoreMod, file: Value) -> Document {
    let mut doc = doc(file);
    let blocks = inherited_stats(m, "f5", custom_base(&doc), &kit_files());
    doc.inherit(Some(Arc::new(blocks)));
    doc
}

#[test]
fn the_first_write_into_an_inherited_block_brings_the_rest_of_it() {
    let t = tempfile::tempdir().unwrap();
    let m = folder_mod(t.path(), &[(TSF, "{}")]);
    let mut doc = inheriting(&m, json!({}));
    assert_eq!(doc.machine_fallback(&DRAG[1], None), Some(3.45));
    assert_eq!(saved(&doc), json!({}));
    doc.set_machine(&DRAG[..1], 1.3, None);
    assert_eq!(
        saved(&doc),
        json!({"flight": {"drag_fwd": 1.3, "drag_side": 3.45}})
    );
}

#[test]
fn a_block_the_file_has_takes_nothing_from_the_base() {
    let t = tempfile::tempdir().unwrap();
    let m = folder_mod(t.path(), &[(TSF, "{}")]);
    let doc = inheriting(&m, json!({"flight": {"drag_fwd": 1.0}}));
    assert_eq!(doc.machine_fallback(&DRAG[1], None), None);
}

#[test]
fn the_mods_own_stats_replace_the_bases_block() {
    let t = tempfile::tempdir().unwrap();
    let own = r#"{"flight":{"drag_fwd":1.5},"armour":{"torso":300,"l_arm":50,"r_arm":80}}"#;
    let m = folder_mod(t.path(), &[(TSF, "{}"), ("data/tsf_stats/f5.json", own)]);
    let mut doc = inheriting(&m, json!({}));
    assert_eq!(doc.machine_fallback(&DRAG[0], None), Some(1.5));
    assert_eq!(doc.machine_fallback(&DRAG[1], None), None);
    assert_eq!(doc.machine_fallback(&ARMOUR[0], None), Some(300.0));
    assert!(!doc.armour_sides_match(None));
    doc.copy_armour_to_right(None);
    assert!(doc.armour_sides_match(None));
    assert_eq!(doc.machine(&ARMOUR_PAIRS[0].sides[1]), Some(50.0));
    assert_eq!(saved(&doc)["armour"]["torso"], 300);
}

/// A glb that is only its nodes.
fn glb(nodes: Value) -> Vec<u8> {
    let json = json!({"asset": {"version": "2.0"}, "nodes": nodes}).to_string();
    let mut chunk = json.into_bytes();
    chunk.resize(chunk.len().next_multiple_of(4), b' ');
    let mut bytes = b"glTF".to_vec();
    bytes.extend(2u32.to_le_bytes());
    bytes.extend((chunk.len() as u32 + 20).to_le_bytes());
    bytes.extend((chunk.len() as u32).to_le_bytes());
    bytes.extend(b"JSON");
    bytes.extend(chunk);
    bytes
}

fn joints_of(bytes: &[u8]) -> Option<[Vec3; 2]> {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("m.glb");
    fs::write(&path, bytes).unwrap();
    nozzle_joints(&Source::File(path))
}

#[test]
fn nozzle_joints_follow_their_turned_parents() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let nodes = json!([
        {"name": "hips", "translation": [0, 10, 0], "children": [1, 2]},
        {"name": "unit", "translation": [1, 0, 0], "rotation": [0, half, 0, half],
         "children": [3]},
        {"name": "JOINT_nozzlel", "translation": [-2, 0, 3]},
        {"name": "JOINT_nozzler", "translation": [0, 0, 2]},
    ]);
    let [left, right] = joints_of(&glb(nodes)).unwrap();
    assert!(left.distance(Vec3::new(-2.0, 10.0, 3.0)) < 1e-4, "{left}");
    assert!(right.distance(Vec3::new(3.0, 10.0, 0.0)) < 1e-4, "{right}");
}

#[test]
fn a_model_without_both_joints_or_unreadable_has_none() {
    assert_eq!(joints_of(&glb(json!([{"name": "JOINT_nozzler"}]))), None);
    assert_eq!(joints_of(b"glTF broken"), None);
    assert_eq!(joints_of(b""), None);
}

#[test]
fn the_flame_tips_up_and_outward_on_either_side() {
    for (side, out) in [(Side::Right, 1.0), (Side::Left, -1.0)] {
        let flame = |pitch, yaw| nozzle_direction(Vec3::Z, pitch, yaw, side);
        assert!(flame(0.0, 0.0).distance(Vec3::Z) < 1e-6);
        assert!(flame(30.0, 0.0).y > 0.49);
        assert!(flame(0.0, 30.0).x * out > 0.49);
        let turned = nozzle_direction(Vec3::X, 0.0, 0.0, side);
        assert!(turned.distance(Vec3::X * out) < 1e-6);
    }
}

#[test]
fn the_model_is_only_ever_looked_for_beside_the_tsf_json() {
    for model in [
        "f5.glb",
        "res://tsf/f5/f5.glb",
        r"C:\x\f5.glb",
        "../../f5.glb",
        "",
    ] {
        assert_eq!(
            custom_model_path("f5", model),
            "res://tsf/f5/f5.glb",
            "{model}"
        );
    }
    let t = tempfile::tempdir().unwrap();
    let m = folder_mod(t.path(), &[(TSF, "{}")]);
    let outside = custom_model_path("f5", "a/..");
    assert_eq!(equipment::model_source(&m, &outside, None).unwrap(), None);
}
