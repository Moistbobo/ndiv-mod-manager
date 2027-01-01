//! What `ndivmm-cli` does beside the window: each command leaves the files the window would, and
//! refuses when it would.

mod common;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use common::*;
use ndiv_mod_manager::config::AppPaths;
use ndiv_mod_manager::equipment::{self, Document, ModelSlot, PendingFiles, number};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::pilot_style::{DECIMALS, Edits, span_value};
use ndiv_mod_manager::projectile::{
    FIELDS, FieldSpec, HANGAR_FIELDS, LOCK_FIELDS, PRIORITY, ProjectileKind,
};
use ndiv_mod_manager::replacement;
use ndiv_mod_manager::session::{Locked, Session};
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::{self, Layout, Nose, Picked};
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

fn files_under(at: &Path, base: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, base, found);
        } else {
            let rel = path.strip_prefix(base).unwrap().display().to_string();
            found.insert(rel, std::fs::read(path).unwrap());
        }
    }
}

/// Every file of the mods, their backups and the pilots, by its path under the app folder.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let app = dir.join("app");
    let mut found = BTreeMap::new();
    for folder in ["store", "edit_backups", "custom_pilots"] {
        files_under(&app.join(folder), &app, &mut found);
    }
    found
}

/// The window's side of a comparison: the library, on a sandbox of its own.
fn window(dir: &Path, change: impl FnOnce(&mut Locked, &[StoreMod])) {
    let app = dir.join("app");
    let (mut session, errors) = Session::open(AppPaths::in_dir(&app), &app);
    assert_eq!(errors, Vec::<String>::new());
    let mut locked = session.lock().unwrap();
    let mods = locked.scan().unwrap().mods;
    change(&mut locked, &mods);
}

/// Two sandboxes alike, one changed by the command line and one as the window does it, which
/// must end up with the same files.
fn alike(
    prepare: impl Fn(&Path),
    args: &[&str],
    change: impl FnOnce(&Path, &mut Locked, &[StoreMod]),
) -> (Sandbox, Value) {
    let [cli_side, window_side] = [0, 1].map(|_| {
        let tmp = setup(&[("core", "[]"), ("extra", "[]")]);
        kit(tmp.path());
        prepare(tmp.path());
        tmp
    });
    let printed = ok(cli_side.path(), args);
    window(window_side.path(), |locked, mods| {
        change(window_side.path(), locked, mods);
    });
    let (made, wanted) = (files(cli_side.path()), files(window_side.path()));
    assert_eq!(
        made.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>()
    );
    for (rel, bytes) in &made {
        assert_eq!(
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(&wanted[rel]),
            "{rel}"
        );
        assert_eq!(bytes, &wanted[rel], "{rel}");
    }
    (cli_side, printed)
}

fn core(mods: &[StoreMod]) -> &StoreMod {
    mods.iter().find(|m| m.manifest.id == "core").unwrap()
}

const GAME_GUN: &str = "data/equipment/guns/type87.json";

fn game_gun(dir: &Path) {
    put(
        dir,
        &format!("mods/MODDING_KIT/game_files/{GAME_GUN}"),
        &json!({ "name": "Type 87" }),
    );
}

fn replaceable(dir: &Path) {
    write(&dir.join("mods/game_files.txt"), b"res://assets/sign.png\n");
    image::RgbaImage::new(2, 2)
        .save(dir.join("sign.png"))
        .unwrap();
}

#[test]
fn a_mod_is_made_as_the_window_makes_it() {
    let (_tmp, printed) = alike(
        |_| {},
        &["mods", "new", "My Mod"],
        |_, locked, _| {
            locked.create_mod("My Mod").unwrap();
        },
    );
    assert_eq!(printed["added"], "my_mod");
}

#[test]
fn a_patch_and_a_tree_are_added_once() {
    let (tmp, printed) = alike(
        game_gun,
        &["items", "patch", "core", GAME_GUN],
        |_, locked, mods| {
            locked.add_patch(core(mods), GAME_GUN).unwrap();
        },
    );
    assert_eq!(printed["path"], format!("patches/core/{GAME_GUN}"));
    let again = refused(tmp.path(), &["items", "patch", "core", GAME_GUN]);
    assert!(again["error"].as_str().unwrap().contains("already"));
    let unknown = refused(tmp.path(), &["items", "patch", "core", "data/nope.json"]);
    let targets = says(&unknown, "targets");
    for target in [GAME_GUN, "data/pilot_ranks.json", "data/servo_strain.json"] {
        assert!(targets.contains(target), "{targets}");
    }

    let (tmp, _) = alike(
        |_| {},
        &["items", "tree", "core"],
        |_, locked, mods| {
            locked.add_tree(core(mods)).unwrap();
        },
    );
    refused(tmp.path(), &["items", "tree", "core"]);
}

#[test]
fn needs_are_written_and_a_loop_is_refused() {
    let (tmp, _) = alike(
        |_| {},
        &["mods", "needs", "core", "--set", "extra"],
        |_, locked, mods| {
            locked.set_needs(core(mods), vec!["extra".into()]).unwrap();
        },
    );
    let dir = tmp.path();
    assert_eq!(
        ok(dir, &["mods", "needs", "core"])["requires"],
        json!(["extra"])
    );
    let before = files(dir);
    refused(dir, &["mods", "needs", "extra", "--set", "core"]);
    refused(dir, &["mods", "needs", "core", "--set", "extra,nowhere"]);
    assert_eq!(files(dir), before);
    ok(dir, &["mods", "needs", "core", "--clear"]);
    assert_eq!(ok(dir, &["mods", "needs", "core"])["requires"], json!([]));
}

#[test]
fn a_picture_is_replaced_as_the_window_does_it() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let file = dir.join("sign.png").display().to_string();
    let no_list = refused(dir, &["mods", "replace", "core", "assets/sign.png", &file]);
    assert!(
        no_list["error"]
            .as_str()
            .unwrap()
            .contains("--mods-list-files")
    );

    let picked = tempfile::tempdir().unwrap();
    let source = picked.path().join("sign.png");
    image::RgbaImage::new(2, 2).save(&source).unwrap();
    let (tmp, _) = alike(
        replaceable,
        &[
            "mods",
            "replace",
            "core",
            "assets/sign.png",
            &source.display().to_string(),
        ],
        |_, locked, mods| {
            let bytes = replacement::load(&source, "assets/sign.png").unwrap();
            locked
                .replace_file(core(mods), "assets/sign.png", bytes)
                .unwrap();
        },
    );
    let other = ["mods", "replace", "core", "assets/other.png"];
    refused(
        tmp.path(),
        &[&other[..], &[&source.display().to_string()]].concat(),
    );
}

#[test]
fn a_folder_of_mods_adds_each_one_and_no_scripts() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let package = dir.join("package");
    for id in ["core", "one", "two"] {
        put(
            &package,
            &format!("mods/{id}/mod.json"),
            &json!({ "id": id, "name": id, "version": "1" }),
        );
    }
    write(&package.join("override.cfg"), b"[autoload]\n");
    let added = ok(dir, &["mods", "add", &package.display().to_string()]);
    let ids: Vec<&Value> = added["added_mods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["id"])
        .collect();
    assert_eq!(ids, ["one", "two"]);
    assert_eq!(added["already_installed"], 1);
    assert!(says(&added, "warnings").contains("scripts"));
    assert!(dir.join("app/store/two/mod.json").is_file());
    assert!(!dir.join("app/store/override.cfg").exists());
}

/// A process from `NDIV.exe` in the sandbox, so that its game counts as running.
struct Running(std::process::Child);

impl Running {
    fn start(dir: &Path) -> Self {
        let system = std::env::var("SystemRoot").unwrap();
        let game = dir.join("NDIV.exe");
        std::fs::copy(Path::new(&system).join("System32/PING.EXE"), &game).unwrap();
        let child = Command::new(game)
            .args(["-n", "120", "127.0.0.1"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn nothing_the_window_refuses_while_the_game_runs_is_done() {
    let tmp = setup(&[("extra", "[]")]);
    let dir = tmp.path();
    kit(dir);
    game_gun(dir);
    replaceable(dir);
    add_version(dir, "1.0");
    add_version(dir, "2.0");
    put(
        dir,
        "app/store/extra/data/equipment/guns/rifle.json",
        &json!({ "name": "Rifle" }),
    );
    let before = files(dir);
    let sign = dir.join("sign.png").display().to_string();
    let running = Running::start(dir);
    assert_eq!(ok(dir, &["status"])["game_running"], true);
    let refusals: &[&[&str]] = &[
        &["mods", "needs", "core", "--set", "extra"],
        &["mods", "replace", "core", "assets/sign.png", &sign],
        &["mods", "delete", "core", "--version", "1.0", "--yes"],
        &["items", "patch", "core", GAME_GUN],
        &["items", "tree", "core"],
        &["items", "set", "extra", "rifle", "name=Other"],
    ];
    for args in refusals {
        let error = refused(dir, args);
        assert!(
            error["error"].as_str().unwrap().contains("lose"),
            "{args:?}: {error}"
        );
    }
    drop(running);
    assert_eq!(files(dir), before);
}

const RIFLE: &str = "data/equipment/guns/rifle.json";
/// The ranges `mod_reference.json` states for what the README leaves out.
const REFERENCE: &str = r#"{"format":1,"files":[
    {"path":"data/equipment/guns/<id>.json","title":"Gun","keys":[
        {"key":"projectile.damage","min":0,"max":500},
        {"key":"lock.time_s","min":0.05,"max":5},
        {"key":"drag","min":0,"max":0.3}
    ]}
]}"#;

fn rifle(dir: &Path) {
    write(
        &dir.join("mods/MODDING_KIT/mod_reference.json"),
        REFERENCE.as_bytes(),
    );
    put(
        dir,
        &format!("{CORE}/{RIFLE}"),
        &json!({ "name": "Rifle", "stats": { "dmg": 2 } }),
    );
    put(
        dir,
        &format!("{CORE}/data/research/core.json"),
        &json!({ "nodes": [{ "id": "core_node" }] }),
    );
}

/// Saves what `change` makes of the rifle, as the editor's Save does.
fn edit(
    locked: &mut Locked,
    mods: &[StoreMod],
    change: impl FnOnce(&mut Document, &Limits, &StoreMod, &mut PendingFiles),
) {
    let m = core(mods);
    let items = equipment::items(m).unwrap();
    let item = items.iter().find(|i| i.rel == RIFLE).unwrap();
    let opened = equipment::read(m, &item.rel).unwrap();
    let mut doc = Document::parse(&opened).unwrap();
    let limits = Limits::for_game(locked.config.game_dir.as_deref().unwrap()).unwrap();
    let mut added = PendingFiles::new();
    change(&mut doc, &limits, m, &mut added);
    let new = doc.to_bytes();
    let file = Some((opened.as_slice(), new.as_slice(), &added));
    locked.write_item(m, item, file, None).unwrap();
}

fn field(key: &str) -> &'static FieldSpec {
    FIELDS
        .iter()
        .chain(LOCK_FIELDS)
        .chain(HANGAR_FIELDS)
        .find(|spec| spec.path().join(".") == key)
        .unwrap()
}

fn set(args: &[&'static str]) -> Vec<&'static str> {
    [&["items", "set", "core", "rifle"], args].concat()
}

#[test]
fn gun_settings_are_written_as_the_window_writes_them() {
    let args = set(&[
        "projectile.kind=missile",
        "projectile.damage=40",
        "projectile.smoke=false",
        "projectile.tracer.color=#ff8000",
        "lock.time_s=1.5",
        "lock.priority=tank,laser",
        "pylon=true",
        "pylon.offset=1,2,3",
        "pylon.scale=2",
        "drag=0.1",
        "issued=true",
        "picker=other",
        "requires_tech=core_node",
    ]);
    alike(rifle, &args, |_, locked, mods| {
        edit(locked, mods, |doc, limits, _, _| {
            doc.set_projectile_kind(ProjectileKind::Missile);
            doc.set_field_number(field("projectile.damage"), 40.0, Some(limits));
            doc.set_field_flag(field("projectile.smoke"), false);
            doc.set_tracer_color([255, 128, 0]);
            doc.set_field_number(field("lock.time_s"), 1.5, Some(limits));
            let order = ["tank", "laser", "tsf", "destroyer", "grappler", "warrior"];
            doc.set_value(PRIORITY, Some(json!(order)));
            doc.set_pylon(true);
            doc.set_pylon_offset([1.0, 2.0, 3.0]);
            doc.set_pylon_scale(2.0);
            doc.set_field_number(field("drag"), 0.1, Some(limits));
            doc.set_field_flag(field("issued"), true);
            doc.set_text("picker", "other");
            doc.set_text("requires_tech", "core_node");
        });
    });
}

#[test]
fn an_empty_value_resets_and_a_bad_one_writes_nothing() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    rifle(dir);
    let file = dir.join(GUN);
    let original = std::fs::read(&file).unwrap();
    for bad in [
        &["projectile.radius=5"][..],
        &["lock.time_s=1"],
        &["projectile.kind=laser"],
        &["projectile.kind=missile", "projectile.damage=501"],
        &["pylon.scale=2"],
        &["pylon=true", "pylon.scale=9"],
        &["requires_tech=nowhere"],
        &["picker=pocket"],
        &["drag=1"],
    ] {
        refused(dir, &set(bad));
    }
    refused(
        dir,
        &[&set(&["name=Other"])[..], &["--nose", "up"]].concat(),
    );
    assert_eq!(std::fs::read(&file).unwrap(), original);
    ok(dir, &[&set(&["drag=1"])[..], &["--force"]].concat());
    ok(dir, &set(&["pylon=true", "projectile.kind=beam"]));
    let shown = ok(dir, &set(&["pylon=", "projectile.kind=", "drag="]));
    assert_eq!(shown["file"]["pylon"], Value::Null);
    assert_eq!(shown["file"]["drag"], Value::Null);
    assert_eq!(shown["file"]["projectile"]["kind"], Value::Null);
}

#[test]
fn a_projectile_model_is_converted_as_the_window_converts_it() {
    let picked = tempfile::tempdir().unwrap();
    let source = picked.path().join("shot.glb");
    write(&source, &triangle());
    let arg = format!("projectile.model={}", source.display());
    let args = ["items", "set", "core", "rifle", &arg, "--nose", "up"];
    let (tmp, _) = alike(rifle, &args, |_, locked, mods| {
        edit(locked, mods, |doc, _, m, added| {
            let Picked::Model(model) = tscn::load(&source).unwrap() else {
                panic!("a .glb is converted");
            };
            let scene = tscn::write(&model, Nose::Up, Layout::Single)
                .unwrap()
                .into_bytes();
            let rel = equipment::model_path(m, added, "shot.glb", &scene).unwrap();
            doc.set_model(ModelSlot::Projectile, &format!("res://{rel}"));
            added.insert(rel, Rc::new(scene));
        });
    });
    assert!(
        tmp.path()
            .join(CORE)
            .join("assets/mods/core/editor_models/shot.tscn")
            .is_file()
    );
}

#[test]
fn an_emptied_projectile_model_takes_its_size_with_it() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    put(
        dir,
        GUN,
        &json!({ "projectile": { "model": "res://shot.tscn", "model_scale": 3 } }),
    );
    let shown = ok(dir, &set(&["projectile.model="]));
    assert_eq!(shown["file"]["projectile"]["model"], Value::Null);
    assert_eq!(shown["file"]["projectile"]["model_scale"], Value::Null);
}

/// A `.glb` of one triangle.
fn triangle() -> Vec<u8> {
    let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let binary: Vec<u8> = corners.iter().flat_map(|c| c.to_le_bytes()).collect();
    let mut json = json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "byteLength": binary.len() }],
        "bufferViews": [{ "buffer": 0, "byteLength": binary.len() }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0] }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "nodes": [{ "mesh": 0 }],
        "scenes": [{ "nodes": [0] }],
        "scene": 0,
    })
    .to_string()
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let length = 12 + 8 + json.len() + 8 + binary.len();
    let word = |n: usize| (n as u32).to_le_bytes();
    let mut glb = b"glTF".to_vec();
    glb.extend(word(2));
    glb.extend(word(length));
    glb.extend(word(json.len()));
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend(word(binary.len()));
    glb.extend(b"BIN\0");
    glb.extend(binary);
    glb
}

fn aiko(dir: &Path) {
    write(&dir.join("app/custom_pilots/Aiko/Aiko.glb"), b"glb");
    put(
        dir,
        "app/custom_pilots/Aiko/pilot.json",
        &json!({ "background": "kept", "skill": { "react": 0.5 } }),
    );
}

const STYLE: &[&str] = &[
    "pilots",
    "style",
    "aiko",
    "name=Ai",
    "height=1.1",
    "style.range=close",
    "style.blade=0.5",
    "skill.react=",
    "melee.tempo=1,2",
];

#[test]
fn a_pilots_style_is_saved_as_the_window_saves_it() {
    let (tmp, printed) = alike(aiko, STYLE, |_, locked, _| {
        let pilot = locked.pilots().unwrap().list().unwrap().remove(0);
        let edits = Edits::from([
            ("name", Some(json!("Ai"))),
            ("height", Some(number(1.1, DECIMALS))),
            ("style.range", Some(json!("close"))),
            ("style.blade", Some(number(0.5, DECIMALS))),
            ("skill.react", None),
            ("melee.tempo", Some(span_value(1.0, 2.0))),
        ]);
        locked
            .set_pilot(&pilot.name, &pilot.record().unwrap(), &edits)
            .unwrap();
    });
    assert_eq!(printed["style"]["melee.tempo"], json!([1.0, 2.0]));
    assert_eq!(printed["style"]["skill.react"], Value::Null);
    let dir = tmp.path();
    let before = files(dir);
    for bad in ["height=2", "skill.dash=2", "style.range=far", "mine=1"] {
        refused(dir, &["pilots", "style", "Aiko", bad]);
    }
    let _running = Running::start(dir);
    refused(dir, &["pilots", "style", "Aiko", "height=0.9"]);
    assert_eq!(
        ok(dir, &["pilots", "style", "Aiko"])["style"]["height"],
        1.1
    );
    assert_eq!(files(dir), before);
}

/// Writes a script mod into the library and the profile, as the window leaves it.
fn script_mod(dir: &Path, id: &str, speed: u32) {
    let version = dir.join(format!("app/script_mods/{id}/1.0"));
    write(&version.join(format!("files/{id}/a.gd")), b"extends Node");
    let record = json!({
        "version": 1, "name": id, "release": "1.0", "source": "a.zip",
        "settings": [
            { "path": format!("autoload/{id}"), "value": format!("\"res://{id}/a.gd\"") },
            { "path": "game/speed", "value": speed.to_string() },
        ],
        "files": { (format!("{id}/a.gd")): "hash" },
    });
    write(&version.join("package.json"), record.to_string().as_bytes());
}

#[cfg(windows)]
#[test]
fn script_mods_the_player_turned_on_are_listed_and_synced() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    ok(dir, &["status"]);
    script_mod(dir, "one", 1);
    script_mod(dir, "two", 2);
    let off = ok(dir, &["status"]);
    assert_eq!(off["script_mods"][0]["on"], false);
    assert_eq!(off["script_clashes"], json!([]));

    let path = dir.join("app/profiles.json");
    let mut profiles: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    profiles["scripts"] = json!({ "Default": ["two", "one", "gone"] });
    std::fs::write(&path, profiles.to_string()).unwrap();
    let status = ok(dir, &["status"]);
    let orders = [0, 1].map(|at| status["script_mods"][at]["order"].clone());
    assert_eq!(orders, [json!(2), json!(1)]);
    let clash = json!([{ "setting": "game/speed", "mods": ["two", "one"], "wins": "one" }]);
    assert_eq!(status["script_clashes"], clash);
    assert!(says(&status, "warnings").contains("gone"));

    profiles["scripts"] = json!({ "Default": ["two", "one"] });
    std::fs::write(&path, profiles.to_string()).unwrap();
    let synced = ok(dir, &["sync"]);
    assert_eq!(synced["script_mods"], json!(["two", "one"]));
    let cfg = std::fs::read_to_string(dir.join("override.cfg")).unwrap();
    assert!(
        cfg.contains("speed=1") && cfg.contains("res://two/a.gd"),
        "{cfg}"
    );
    assert!(dir.join("one/a.gd").is_file());
    assert_eq!(ok(dir, &["status"])["scripts"], json!([]));
}

/// Changes the record of a mod that `script_mod` wrote.
fn edit_record(dir: &Path, id: &str, change: impl FnOnce(&mut Value)) {
    let path = dir.join(format!("app/script_mods/{id}/1.0/package.json"));
    let mut record = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    change(&mut record);
    write(&path, record.to_string().as_bytes());
}

fn edit_script(dir: &Path, id: &str) {
    let script = dir.join(format!("app/script_mods/{id}/1.0/files/{id}/a.gd"));
    write(&script, b"extends Node2D");
}

#[test]
fn status_tells_a_changed_script_mod_from_an_untouched_one() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    script_mod(dir, "one", 1);
    script_mod(dir, "two", 2);
    window(dir, |locked, _| {
        locked.accept_script_mod("one").unwrap();
        locked.accept_script_mod("two").unwrap();
    });
    edit_script(dir, "one");
    // Twice, as looking must not record the change as seen.
    for _ in 0..2 {
        let mods = ok(dir, &["status"])["script_mods"].clone();
        assert_eq!([&mods[0]["id"], &mods[1]["id"]], ["one", "two"]);
        assert_eq!(mods[0]["changed"], true);
        assert_eq!(mods[1]["changed"], false);
        assert_eq!(mods[1]["unaccepted"], false);
        assert_eq!(mods[1]["replaces"], json!([]));
    }
}

#[cfg(windows)]
#[test]
fn an_unaccepted_script_mod_is_shown_and_stays_out_of_the_game() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    script_mod(dir, "one", 1);
    edit_record(dir, "one", |record| record["unaccepted"] = json!(true));
    window(dir, |locked, _| {
        locked.set_script_mod("one", true).unwrap().saved.unwrap();
    });
    assert_eq!(ok(dir, &["sync"])["script_mods"], json!([]));
    let shown = &ok(dir, &["status"])["script_mods"][0];
    assert_eq!(shown["unaccepted"], true);
    assert_eq!(shown["on"], false);
}

#[test]
fn status_names_the_parts_of_the_game_a_script_mod_replaces() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    script_mod(dir, "one", 1);
    edit_record(dir, "one", |record| {
        record["settings"] = json!([{ "path": "autoload/Mods", "value": "\"*res://one/a.gd\"" }]);
    });
    let shown = &ok(dir, &["status"])["script_mods"][0];
    assert_eq!(shown["replaces"], json!(["Mods"]));
}

#[cfg(windows)]
#[test]
fn sync_warns_about_a_changed_script_mod_and_still_puts_it_in() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    for (id, speed) in [("one", 1), ("two", 2), ("off", 3)] {
        script_mod(dir, id, speed);
    }
    window(dir, |locked, _| {
        for id in ["one", "two", "off"] {
            locked.accept_script_mod(id).unwrap();
        }
        locked.set_script_mod("one", true).unwrap().saved.unwrap();
        locked.set_script_mod("two", true).unwrap().saved.unwrap();
    });
    assert_eq!(ok(dir, &["sync"])["warnings"], Value::Null);
    edit_script(dir, "one");
    edit_script(dir, "off");
    // Twice, as putting it in must not record the change as seen.
    for _ in 0..2 {
        let synced = ok(dir, &["sync"]);
        assert_eq!(synced["script_mods"], json!(["one", "two"]));
        let warnings = synced["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].as_str().unwrap().starts_with("one: "));
    }
    let script = std::fs::read_to_string(dir.join("one/a.gd")).unwrap();
    assert_eq!(script, "extends Node2D");
}

#[test]
fn a_zip_with_code_is_left_for_the_window() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    let add = |name: &str, files: &[(&str, &str)]| {
        let path = dir.join(name);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (file, text) in files {
            zip.start_file(*file, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        cli(dir, &["mods", "add", &path.display().to_string()])
    };
    let script = ("one/a.gd", "extends Node");
    let settings = ("override.cfg", "[autoload]\none=\"*res://one/a.gd\"\n");

    let (added, said) = add("code.zip", &[script, settings]);
    let error = said["error"].as_str().unwrap();
    assert!(!added);
    assert!(
        error.contains("mod with code") && error.contains("window"),
        "{error}"
    );
    let (added, said) = add("neither.zip", &[("notes.txt", "hello")]);
    let error = said["error"].as_str().unwrap();
    assert!(!added);
    assert!(error.contains("no mod.json"), "{error}");
    assert_eq!(ok(dir, &["mods", "list"])["mods"], json!([]));
    assert_eq!(ok(dir, &["status"])["script_mods"], json!([]));

    let manifest = ("mod.json", r#"{"id":"core","name":"Core","version":"1"}"#);
    let (added, said) = add("both.zip", &[script, settings, manifest]);
    assert!(added, "{said}");
    assert_eq!(listed(dir)["id"], "core");
}

/// A game with a kit and these mods, each with one file.
fn multiplayer(version: &str, mods: &[(&str, Value, &str)]) -> Sandbox {
    let tmp = setup(&[]);
    let dir = tmp.path();
    write(&dir.join("CHANGELOG.txt"), version.as_bytes());
    put(
        dir,
        "mods/MODDING_KIT/mod_reference.json",
        &json!({ "format": 1, "files": [] }),
    );
    for (id, more, file) in mods {
        let mut manifest = json!({ "id": id, "name": format!("The {id}"), "version": "1" });
        for (key, value) in more.as_object().unwrap() {
            manifest[key] = value.clone();
        }
        put(dir, &format!("app/store/{id}/mod.json"), &manifest);
        put(dir, &format!("app/store/{id}/{file}"), &json!({}));
    }
    tmp
}

fn game_settings(dir: &Path, text: &str) {
    let path = dir.join("appdata/Godot/app_userdata/NDIV/settings.cfg");
    write(&path, text.as_bytes());
}

/// Runs `compare` on `text` saved as a file.
fn compared(dir: &Path, text: &[u8]) -> (bool, Value) {
    let file = dir.join("theirs.txt");
    write(&file, text);
    let file = file.display().to_string();
    cli(dir, &["multiplayer", "compare", "--file", &file])
}

#[test]
fn the_multiplayer_list_holds_the_ticked_mods_that_change_the_games_data() {
    let tmp = multiplayer(
        "0.8.1",
        &[
            (
                "guns",
                json!({ "settings": [{ "id": "hard" }] }),
                "data/a.json",
            ),
            ("old", json!({ "game_version": "0.6" }), "data/b.json"),
            ("looks", json!({}), "assets/a.png"),
            ("island", json!({}), "data/zones/map_island.json"),
            ("off", json!({}), "data/c.json"),
        ],
    );
    let dir = tmp.path();
    put(dir, "app/store/guns/options/hard/data/d.json", &json!({}));
    put(
        dir,
        "mods/byhand/mod.json",
        &json!({ "id": "byhand", "name": "Old tank pack", "version": "1" }),
    );
    ok(dir, &["mods", "enable", "guns", "old", "looks", "island"]);

    let listed = ok(dir, &["multiplayer", "list"]);
    assert_eq!(
        listed["text"],
        "NDIV multiplayer list\ngame 0.8.1 | 1 mods\nguns | 52ca0104adce | 1 | The guns\n"
    );
    let guns = &listed["mods"][0];
    assert_eq!(listed["mods"].as_array().unwrap().len(), 1);
    assert_eq!(guns["files"], json!(["data/a.json"]));
    assert_eq!(
        listed["warnings"],
        json!([
            text::mp_wrong_game("The old", "0.6"),
            text::mp_not_ticked("The guns"),
            text::mp_added_by_hand("Old tank pack"),
        ])
    );

    game_settings(
        dir,
        "[mods]\n\nenabled=[\"guns\"]\n\n[mod_settings]\n\nguns/hard=true\n",
    );
    let switched = ok(dir, &["multiplayer", "list"]);
    assert_eq!(
        switched["mods"][0]["files"],
        json!(["data/a.json", "data/d.json"])
    );
    assert_ne!(switched["mods"][0]["code"], guns["code"]);
    let warnings = says(&switched, "warnings");
    assert!(!warnings.contains("MODS menu"), "{warnings}");
}

#[test]
fn a_pasted_multiplayer_list_is_compared_as_in_the_window() {
    let mod_of = |id, file| (id, json!({}), file);
    let tmp = multiplayer(
        "0.8.1",
        &[
            mod_of("first", "data/shared.json"),
            mod_of("second", "data/shared.json"),
            mod_of("changed", "data/a.json"),
            mod_of("newer", "data/a.json"),
            mod_of("off", "data/a.json"),
            ("old", json!({ "game_version": "0.6" }), "data/a.json"),
            mod_of("extra", "data/a.json"),
        ],
    );
    let dir = tmp.path();
    game_settings(dir, "[mods]\n\norder=[\"first\", \"second\"]\n");
    let ticked = ["first", "second", "changed", "newer", "old", "extra"];
    ok(dir, &[&["mods", "enable"][..], &ticked].concat());
    let listed = ok(dir, &["multiplayer", "list"]);
    let code = |id: &str| {
        let mods = listed["mods"].as_array().unwrap();
        let found = mods.iter().find(|m| m["id"] == id).unwrap();
        found["code"].as_str().unwrap().to_owned()
    };
    let (shared, a) = (code("first"), code("changed"));
    let other = "0123456789ab";
    let pasted = format!(
        "here you go\n```\nNDIV multiplayer list\ngame 0.8.0 | 7 mods\n\
         second | {shared} | 1 | Second\n\
         first | {shared} | 1 | First\n\
         changed | {other} | 1 | Changed\n\
         newer | {other} | 2 | Newer\n\
         off | {a} | 1 | Off\n\
         old | {a} | 1 | Old\n\
         gone | {other} | 3 | Go\u{202e}ne\n```\n"
    );
    let (done, result) = compared(dir, pasted.as_bytes());
    assert!(done, "{result}");
    let row = |id: &str, name: &str, yours: Value, theirs: Value, difference: &str, to_do: &str| {
        json!({
            "id": id, "name": name, "yours": yours, "theirs": theirs,
            "difference": difference, "to_do": to_do,
        })
    };
    let one = || json!("1");
    let get_2 = text::mp_get_version("2");
    assert_eq!(
        result["rows"],
        json!([
            row("second", "Second", one(), one(), "same", ""),
            row("first", "First", one(), one(), "same", ""),
            row(
                "changed",
                "Changed",
                one(),
                one(),
                "other_version",
                text::mp_get_their_copy()
            ),
            row("newer", "Newer", one(), json!("2"), "other_version", &get_2),
            row("off", "Off", one(), one(), "turn_on", text::mp_tick_it()),
            row(
                "old",
                "Old",
                one(),
                one(),
                "turn_on",
                text::mp_see_warnings()
            ),
            row(
                "gone",
                "Gone",
                Value::Null,
                json!("3"),
                "needed",
                text::mp_get_file()
            ),
            row(
                "extra",
                "The extra",
                one(),
                Value::Null,
                "only_yours",
                text::mp_send_or_untick()
            ),
        ])
    );
    assert_eq!(result["differences"], 6);
    assert_eq!(
        result["game_version"],
        json!({ "yours": "0.8.1", "theirs": "0.8.0" })
    );
    assert_eq!(
        result["warnings"],
        json!([
            text::mp_other_game("0.8.0", "0.8.1"),
            text::mp_order("The second", "The first"),
            text::mp_wrong_game("The old", "0.6"),
            text::mp_no_guarantee(),
        ])
    );

    // As `Get-Clipboard > theirs.txt` saves it in Windows PowerShell.
    let utf16 = pasted.encode_utf16().flat_map(u16::to_le_bytes);
    let utf16: Vec<u8> = [0xff, 0xfe].into_iter().chain(utf16).collect();
    assert_eq!(compared(dir, &utf16), (true, result));
}

#[test]
fn text_that_is_not_a_multiplayer_list_is_refused() {
    let tmp = multiplayer("0.8.1", &[]);
    let dir = tmp.path();
    let listed = ok(dir, &["multiplayer", "list"]);
    let long = listed["text"].as_str().unwrap().to_owned() + &" ".repeat(300 * 1024);
    for text in [
        "hello",
        "NDIV multiplayer list\ngame 0.8.1 | 1 mods\n",
        &long,
    ] {
        let (done, error) = compared(dir, text.as_bytes());
        assert!(!done, "{error}");
        assert_eq!(error, json!({ "error": text::mp_not_a_list() }));
    }
}

#[test]
fn multiplayer_lists_need_the_kit_and_a_new_enough_game() {
    let tmp = multiplayer("0.7.9", &[]);
    let dir = tmp.path();
    let why = |dir| {
        let error = refused(dir, &["multiplayer", "list"]);
        error["error"].as_str().unwrap().to_owned()
    };
    assert!(why(dir).contains("0.7.10 or newer, and this is 0.7.9"));
    write(&dir.join("CHANGELOG.txt"), b"0.7.10");
    ok(dir, &["multiplayer", "list"]);
    std::fs::remove_file(dir.join("mods/MODDING_KIT/mod_reference.json")).unwrap();
    assert!(why(dir).contains("modding kit"));
}

#[test]
fn multiplayer_commands_change_nothing() {
    let tmp = multiplayer("0.8.1", &[("off", json!({}), "data/b.json")]);
    let dir = tmp.path();
    let guns = std::fs::File::create(dir.join("app/store/guns.zip")).unwrap();
    let mut guns = zip::ZipWriter::new(guns);
    let manifest = r#"{"id":"guns","name":"guns","version":"1"}"#;
    for (name, text) in [("mod.json", manifest), ("data/a.json", "{}")] {
        guns.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        guns.write_all(text.as_bytes()).unwrap();
    }
    guns.finish().unwrap();
    game_settings(dir, "[mods]\n\nenabled=[\"guns\"]\n");
    ok(dir, &["mods", "enable", "guns"]);
    ok(dir, &["sync"]);
    // Ticked and not linked, and the other way round, so that a sync would show.
    ok(dir, &["mods", "enable", "off"]);
    ok(dir, &["mods", "disable", "guns"]);
    let _running = Running::start(dir);
    let theirs = ok(dir, &["multiplayer", "list"])["text"].clone();
    let all = || {
        let mut found = BTreeMap::new();
        files_under(dir, dir, &mut found);
        found.retain(|path, _| !path.ends_with(".log") && path != "theirs.txt");
        found
    };
    let before = all();
    assert!(before.contains_key(r"mods\guns.zip"));
    let listed = ok(dir, &["multiplayer", "list"]);
    assert_eq!(
        says(&listed, "warnings").lines().next(),
        Some(text::mp_running())
    );
    let empty = "NDIV multiplayer list\ngame 0.8.1 | 0 mods\n";
    let (_, result) = compared(dir, empty.as_bytes());
    assert_eq!(result["differences"], 1, "{result}");
    assert_eq!(
        compared(dir, theirs.as_str().unwrap().as_bytes()).1["differences"],
        0
    );
    assert_eq!(all(), before);
}
