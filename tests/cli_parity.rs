//! What `ndivmm-cli` does beside the window: each command leaves the files the window would, and
//! refuses when it would.

mod common;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;

use common::*;
use ndiv_mod_manager::collection;
use ndiv_mod_manager::config::AppPaths;
use ndiv_mod_manager::equipment::{self, Document, ModelSlot, PendingFiles, number};
use ndiv_mod_manager::folders;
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

/// Every file of the mods, their backups, the pilots and the folders, by its path under the app folder.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let app = dir.join("app");
    let mut found = BTreeMap::new();
    for folder in ["store", "edit_backups", "custom_pilots"] {
        files_under(&app.join(folder), &app, &mut found);
    }
    for file in ["folders.json", "pilot_folders.json"] {
        if let Ok(bytes) = std::fs::read(app.join(file)) {
            found.insert(file.into(), bytes);
        }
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
fn an_author_is_set_in_the_manifest_alone() {
    let (tmp, printed) = alike(
        |_| {},
        &["mods", "author", "core", " Xinba "],
        |_, locked, mods| {
            locked.set_author(core(mods), "Xinba".into()).unwrap();
        },
    );
    assert_eq!(printed["author"], "Xinba");
    let dir = tmp.path();
    let listed = ok(dir, &["mods", "list"])["mods"].clone();
    assert_eq!(listed[0]["author"], "Xinba");
    assert_eq!(listed[1]["author"], "");
    let core_files: Vec<_> = std::fs::read_dir(dir.join(CORE))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(core_files, ["mod.json"]);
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
fn the_paths_a_mod_can_replace_are_listed_and_filtered() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    let no_list = refused(dir, &["mods", "replaceable"]);
    assert!(
        no_list["error"]
            .as_str()
            .unwrap()
            .contains("--mods-list-files")
    );
    write(
        &dir.join("mods/game_files.txt"),
        b"res://assets/sign.png\nres://assets/wall.png\nres://audio/Sign.wav\nres://data/sign.json\n",
    );
    for own in ["assets/wall.png", "audio/Sign.wav", "assets/own.png"] {
        write(&dir.join(CORE).join(own), b"x");
    }
    let all = ok(dir, &["mods", "replaceable"]);
    assert_eq!(
        all,
        json!({ "replaceable": ["assets/sign.png", "assets/wall.png", "audio/Sign.wav"] })
    );
    let of_core = ok(dir, &["mods", "replaceable", "core"]);
    assert_eq!(of_core["replaceable"], all["replaceable"]);
    assert_eq!(
        of_core["replaced"],
        json!(["assets/wall.png", "audio/Sign.wav"])
    );
    let signs = ok(dir, &["mods", "replaceable", "core", "--filter", "SIGN"]);
    assert_eq!(
        signs["replaceable"],
        json!(["assets/sign.png", "audio/Sign.wav"])
    );
    assert_eq!(signs["replaced"], json!(["audio/Sign.wav"]));
    refused(dir, &["mods", "replaceable", "nope"]);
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
    script_mod(dir, "one", 1);
    put(
        dir,
        "app/store/extra/data/equipment/guns/rifle.json",
        &json!({ "name": "Rifle" }),
    );
    ok(dir, &["items", "patch", "extra", GAME_GUN]);
    let before = files(dir);
    let sign = dir.join("sign.png").display().to_string();
    let running = Running::start(dir);
    assert_eq!(ok(dir, &["status"])["game_running"], true);
    let refusals: &[&[&str]] = &[
        &["mods", "needs", "core", "--set", "extra"],
        &["mods", "author", "core", "Other"],
        &["mods", "replace", "core", "assets/sign.png", &sign],
        &["mods", "delete", "core", "--version", "1.0", "--yes"],
        &["items", "patch", "core", GAME_GUN],
        &["items", "tree", "core"],
        &["items", "set", "extra", "rifle", "name=Other"],
        &["script-mods", "delete", "one", "--yes"],
        &["items", "remove", "extra", "type87", "--yes"],
    ];
    for args in refusals {
        let error = refused(dir, args);
        // Deleting a mod with code has its own words, as in the window.
        let why = if args[0] == "script-mods" {
            "Close the game"
        } else {
            "lose"
        };
        assert!(
            error["error"].as_str().unwrap().contains(why),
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
    edit_item(locked, mods, RIFLE, change);
}

fn edit_item(
    locked: &mut Locked,
    mods: &[StoreMod],
    rel: &str,
    change: impl FnOnce(&mut Document, &Limits, &StoreMod, &mut PendingFiles),
) {
    let m = core(mods);
    let items = equipment::items(m).unwrap();
    let item = items.iter().find(|i| i.rel == rel).unwrap();
    let opened = equipment::read(m, &item.rel).unwrap();
    let game_dir = locked.config.game_dir.clone().unwrap();
    let mut doc = if item.is_patch() {
        let games = equipment::game_files(&game_dir);
        Document::patched(games[item.target()].clone(), &opened).unwrap()
    } else {
        Document::parse(&opened).unwrap()
    };
    let limits = Limits::for_game(&game_dir).unwrap();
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

/// A mono 16 bit WAV of half a second of silence.
fn wav() -> Vec<u8> {
    let data = 8000u32;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8000u32.to_le_bytes());
    out.extend(16000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out.resize(out.len() + data as usize, 0);
    out
}

#[test]
fn a_sound_file_is_copied_as_the_window_copies_it() {
    let picked = tempfile::tempdir().unwrap();
    let source = picked.path().join("My Boom.WAV");
    write(&source, &wav());
    let arg = format!("sound.fire={}", source.display());
    let args = ["items", "set", "core", "rifle", &arg];
    let (tmp, _) = alike(rifle, &args, |_, locked, mods| {
        edit(locked, mods, |doc, _, m, added| {
            let rel = equipment::sound_path(m, added, "My Boom.WAV", &wav()).unwrap();
            doc.set_sound("fire", &format!("res://{rel}"));
            added.insert(rel, Rc::new(wav()));
        });
    });
    let copied = "assets/mods/core/editor_sounds/my_boom.wav";
    assert!(tmp.path().join(CORE).join(copied).is_file());
    // A sound the mod already has can be named by its path.
    let kept = format!("sound.reload=res://{copied}");
    let shown = ok(tmp.path(), &["items", "set", "core", "rifle", &kept]);
    assert_eq!(shown["file"]["sounds"]["reload"], format!("res://{copied}"));
}

#[test]
fn a_sound_the_game_cannot_play_writes_nothing() {
    let picked = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = picked.path().join(name);
        write(&path, bytes);
        format!("sound.fire={}", path.display())
    };
    let mut large = wav();
    large.resize(4 * 1024 * 1024 + 1, 0);
    let bad = [
        "sound.fire=not_a_sound".to_owned(),
        "sound.fire=res://assets/none.ogg".to_owned(),
        file("large.wav", &large),
        file("renamed.ogg", &wav()),
    ];
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    kit(dir);
    rifle(dir);
    let before = files(dir);
    for arg in &bad {
        refused(dir, &["items", "set", "core", "rifle", arg]);
    }
    assert_eq!(files(dir), before);
    let error = refused(dir, &set(&["sound.fire=not_a_sound"]));
    assert_eq!(error["sounds"], json!(["bang"]));
    let shown = ok(dir, &set(&["sound.fire=not_a_sound", "--force"]));
    assert_eq!(shown["file"]["sounds"]["fire"], "not_a_sound");
    let shown = ok(dir, &set(&["sound.fire=bang"]));
    assert_eq!(shown["file"]["sounds"]["fire"], "bang");
    let shown = ok(dir, &set(&["sound.fire="]));
    assert_eq!(shown["file"]["sounds"]["fire"], Value::Null);
}

#[test]
fn without_the_kit_a_sound_name_is_written_with_a_warning() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    put(dir, GUN, &json!({ "name": "Rifle" }));
    let shown = ok(dir, &set(&["sound.fire=anything"]));
    assert_eq!(shown["file"]["sounds"]["fire"], "anything");
    assert!(shown["warnings"].to_string().contains("sound"), "{shown}");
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

const GUN_PATCH: &str = "patches/core/data/equipment/guns/type87.json";
const GAME_SHIELD: &str = "data/equipment/shields/type92.json";
const SHIELD_PATCH: &str = "patches/core/data/equipment/shields/type92.json";
const RACK: &str = "data/equipment/racks/pod.json";
const TREE: &str = "data/research/core.json";
/// What the game uses for keys that its files leave out.
const DEFAULTS: &str = r#"{"format":1,"files":[
    {"path":"data/equipment/guns/<id>.json","title":"Gun","keys":[
        {"key":"modes","default":["AUTO","SEMI"]},
        {"key":"projectile.damage","min":0,"max":500,"default":40},
        {"key":"lock.tones","default":false}
    ]}
]}"#;

/// Game files to patch, and empty patches of them in the mod.
fn patches(dir: &Path) {
    write(
        &dir.join("mods/MODDING_KIT/mod_reference.json"),
        DEFAULTS.as_bytes(),
    );
    let games = [
        (
            GAME_GUN,
            json!({
                "name": "Type 87",
                "about": "The game's own",
                "model": "res://assets/type87.glb",
                "stats": { "dmg": 2, "rate": 10 },
                "sounds": { "fire": "click" },
            }),
        ),
        (GAME_SHIELD, json!({ "name": "Type 92", "style": "plates" })),
    ];
    for (target, file) in games {
        put(dir, &format!("mods/MODDING_KIT/game_files/{target}"), &file);
        ok(dir, &["items", "patch", "core", target]);
    }
}

fn patched() -> Sandbox {
    let tmp = setup(&[("core", "[]")]);
    kit(tmp.path());
    patches(tmp.path());
    tmp
}

fn in_core(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(CORE).join(rel)).unwrap()
}

fn patch_gun(args: &[&'static str]) -> Vec<&'static str> {
    [&["items", "set", "core", "type87"], args].concat()
}

#[test]
fn a_patch_of_a_gun_is_edited_as_the_window_edits_it() {
    // The commented values are what the game uses already, so the patch leaves them out.
    let args = patch_gun(&[
        "name=Type 87 Kai",
        "dmg=3.5",
        "rate=10", // in the game's file
        "mag=1",   // the default
        "calibre=57",
        "modes=SEMI,AUTO", // the default, in another order
        "point.muzzle2=1,2,3",
        "sound.fire=bang",
        "projectile.kind=missile",
        "projectile.damage=40", // the default
        "projectile.turn=90",
        "projectile.model_scale=1", // the default
        "projectile.smoke=true",    // the default
        "lock.tones=true",
        "picker=one_handed", // the default only while it stays one-handed
        "issued=true",       // the default
        "pylon=false",       // it has none
    ]);
    let (tmp, printed) = alike(patches, &args, |_, locked, mods| {
        edit_item(locked, mods, GUN_PATCH, |doc, limits, _, _| {
            let stat = |key: &str| {
                let spec = equipment::STATS.iter().find(|s| s.key == key);
                spec.unwrap()
            };
            doc.set_text("name", "Type 87 Kai");
            doc.set_stat(stat("dmg"), Some(3.5));
            doc.set_calibre("57");
            doc.set_point("muzzle2", Some([1.0, 2.0, 3.0]));
            doc.set_sound("fire", "bang");
            doc.set_projectile_kind(ProjectileKind::Missile);
            doc.set_field_number(field("projectile.turn"), 90.0, Some(limits));
            doc.set_field_flag(field("lock.tones"), true);
            doc.set_text("picker", "one_handed");
        });
    });
    let wanted = json!({
        "name": "Type 87 Kai",
        "stats": { "dmg": 3.5 },
        "calibre": 57,
        "points": { "muzzle2": [1.0, 2.0, 3.0] },
        "sounds": { "fire": "bang" },
        "projectile": { "kind": "missile", "turn": 90 },
        "lock": { "tones": true },
        "picker": "one_handed",
    });
    let dir = tmp.path();
    assert_eq!(printed["file"], wanted);
    let saved = in_core(dir, GUN_PATCH);
    assert_eq!(serde_json::from_str::<Value>(&saved).unwrap(), wanted);

    ok(dir, &["items", "restore", "core", "type87"]);
    assert_eq!(in_core(dir, GUN_PATCH), "{}\n");
}

#[test]
fn a_patch_of_a_shield_is_edited_as_the_window_edits_it() {
    let (tmp, printed) = alike(
        patches,
        &[
            "items",
            "set",
            "core",
            "type92",
            "plates=9",
            "block_lift=0.5",
        ],
        |_, locked, mods| {
            edit_item(locked, mods, SHIELD_PATCH, |doc, _, _, _| {
                doc.set_integer("plates", 9);
                doc.set_float("block_lift", 0.5);
            });
        },
    );
    assert_eq!(printed["file"], json!({ "plates": 9, "block_lift": 0.5 }));
    let dir = tmp.path();
    let set = |changes: &[&str]| {
        let args = [&["items", "set", "core", "type92"], changes].concat();
        ok(dir, &args)["file"].clone()
    };
    // The kit's default, which the game's file leaves out.
    assert_eq!(set(&["plates=0"]), json!({ "block_lift": 0.5 }));
    assert_eq!(
        set(&["style=edged", "block_lift="]),
        json!({ "style": "edged" })
    );
    assert_eq!(set(&["style="]), json!({}));
}

#[test]
fn an_empty_value_takes_any_change_out_of_a_patch() {
    let tmp = patched();
    let dir = tmp.path();
    let empty = in_core(dir, GUN_PATCH);
    let changes = [
        "name=N",
        "about=A",
        "dmg=3",
        "two_hand=true",
        "calibre=57",
        "modes=BURST",
        "scope=2,4",
        "point.two_palm=1,2,3",
        "sound.fire=bang",
        "projectile.kind=missile",
        "projectile.turn=90",
        "lock.priority=tank",
        "pylon=true",
        "drag=0.2",
        "picker=blade",
    ];
    ok(dir, &patch_gun(&changes));
    assert_ne!(in_core(dir, GUN_PATCH), empty);
    let undo: Vec<String> = changes
        .iter()
        .map(|change| format!("{}=", change.split_once('=').unwrap().0))
        .collect();
    let undo: Vec<&str> = undo.iter().map(String::as_str).collect();
    ok(
        dir,
        &[&["items", "set", "core", "type87"], &undo[..]].concat(),
    );
    assert_eq!(in_core(dir, GUN_PATCH), empty);

    // One that takes the game's values out, and sets what the game's gun does not use.
    let shipped = json!({ "about": null, "stats": null, "projectile": { "radius": 5 } });
    put(dir, &format!("{CORE}/{GUN_PATCH}"), &shipped);
    let before = in_core(dir, GUN_PATCH);
    for bad in [
        "plates=",
        "nope=",
        "point.nope=",
        "sound.nope=",
        "two_hand=maybe",
    ] {
        refused(dir, &["items", "set", "core", "type87", bad]);
    }
    assert_eq!(in_core(dir, GUN_PATCH), before);
    ok(dir, &patch_gun(&["about=", "dmg=", "projectile.radius="]));
    assert_eq!(in_core(dir, GUN_PATCH), empty);
}

#[test]
fn a_patch_is_restored_to_what_the_mod_came_with() {
    let tmp = patched();
    let dir = tmp.path();
    let shipped = "{ \"stats\": { \"dmg\": 9 } }";
    write(&dir.join(CORE).join(GUN_PATCH), shipped.as_bytes());
    refused(dir, &["items", "restore", "core", "type87"]);
    ok(dir, &patch_gun(&["dmg=3"]));
    assert_eq!(ok(dir, &patch_gun(&["mag=5"]))["edited"], true);
    ok(dir, &["items", "restore", "core", "type87"]);
    assert_eq!(in_core(dir, GUN_PATCH), shipped);
}

#[test]
fn a_patch_is_shown_beside_the_games_values() {
    let tmp = patched();
    let dir = tmp.path();
    put(
        dir,
        &format!("{CORE}/{GUN_PATCH}"),
        &json!({ "about": null, "stats": { "dmg": 3 }, "heat": { "glow": 1 } }),
    );
    let shown = ok(dir, &["items", "show", "core", "type87"]);
    assert_eq!(shown["patch"], true);
    assert_eq!(
        shown["changes"],
        json!([
            { "key": "about", "value": null, "game": "The game's own" },
            { "key": "stats.dmg", "value": 3, "game": 2 },
            { "key": "heat.glow", "value": 1, "game": null },
        ])
    );
    let stat = |key: &str| {
        let stat = &shown["stats"][key];
        [&stat["in_file"], &stat["in_game"]].map(Clone::clone)
    };
    assert_eq!(stat("dmg"), [json!(3.0), json!(3.0)]);
    assert_eq!(stat("rate"), [Value::Null, json!(10.0)]);

    put(dir, &format!("{CORE}/{RIFLE}"), &json!({ "name": "Rifle" }));
    let whole = ok(dir, &["items", "show", "core", "rifle"]);
    assert_eq!(whole["patch"], false);
    assert_eq!(whole["changes"], Value::Null);
}

#[test]
fn a_gun_and_a_patch_of_its_namesake_are_told_apart() {
    let tmp = patched();
    let dir = tmp.path();
    put(
        dir,
        &format!("{CORE}/{GAME_GUN}"),
        &json!({ "name": "Own" }),
    );
    let before = files(dir);
    for name in ["type87", "gun:type87"] {
        for args in [
            &["items", "show", "core", name][..],
            &["items", "set", "core", name, "dmg=3"],
            &["items", "restore", "core", name],
            &["items", "remove", "core", name, "--yes"],
        ] {
            let asked = refused(dir, args);
            assert_eq!(asked["items"], json!([GAME_GUN, GUN_PATCH]), "{args:?}");
        }
    }
    assert_eq!(files(dir), before);
    let unknown = refused(dir, &["items", "show", "core", "nope"]);
    assert_eq!(
        unknown["items"],
        json!([GAME_GUN, GUN_PATCH, "shield:type92"])
    );
    for (name, patch) in [
        (GAME_GUN, false),
        (GUN_PATCH, true),
        ("shield:type92", true),
    ] {
        assert_eq!(ok(dir, &["items", "show", "core", name])["patch"], patch);
    }
    ok(dir, &["items", "set", "core", GUN_PATCH, "dmg=3"]);
    assert_eq!(in_core(dir, GAME_GUN), r#"{"name":"Own"}"#);
}

#[test]
fn a_patch_that_cannot_be_read_on_the_games_file_is_not_edited() {
    let tmp = patched();
    let dir = tmp.path();
    let gone = "patches/core/data/equipment/guns/gone.json";
    let text = r#"{"stats":{"dmg":3}}"#;
    write(&dir.join(CORE).join(gone), text.as_bytes());
    let merging = r#"{"parts":{"__merge_by_id":[{"id":"a","n":1}]}}"#;
    write(&dir.join(CORE).join(GUN_PATCH), merging.as_bytes());

    for (name, file, why) in [
        ("gone", text, "no copy of data/equipment/guns/gone.json"),
        ("type87", merging, "by id"),
    ] {
        let sheet = ["sheet", "item", "core", name, "--out", "a.jpg"];
        for args in [&["items", "set", "core", name, "dmg=4"][..], &sheet] {
            let error = refused(dir, args)["error"].to_string();
            assert!(error.contains(why), "{args:?}: {error}");
        }
        let shown = ok(dir, &["items", "show", "core", name]);
        assert!(says(&shown, "warnings").contains(why), "{shown}");
        assert_eq!(shown["file"].to_string(), file);
        // Only the game's file could say these.
        assert_eq!(shown["score"], Value::Null);
        assert_eq!(shown["stats"]["rate"]["in_game"], Value::Null);
        assert!(shown["changes"][0].get("game").is_none(), "{shown}");

        let listed = ok(dir, &["items", "list", "core"]);
        let all = listed["items"].as_array().unwrap();
        let item = all.iter().find(|i| i["item"] == name).unwrap();
        assert_eq!(item["patch"], true);
        assert!(item.get("score").is_none(), "{item}");
        assert!(item["error"].as_str().unwrap().contains(why), "{item}");

        ok(dir, &["items", "remove", "core", name, "--yes"]);
    }
    assert!(!dir.join(CORE).join(gone).exists());
}

#[test]
fn a_patch_edited_before_the_kit_was_gone_is_still_restored() {
    let tmp = patched();
    let dir = tmp.path();
    ok(dir, &patch_gun(&["dmg=3"]));
    std::fs::remove_dir_all(dir.join("mods/MODDING_KIT")).unwrap();
    refused(dir, &patch_gun(&["dmg=4"]));
    ok(dir, &["items", "restore", "core", "type87"]);
    assert_eq!(in_core(dir, GUN_PATCH), "{}\n");
}

#[test]
fn the_list_names_the_files_that_cannot_be_edited() {
    let tmp = patched();
    let dir = tmp.path();
    put(
        dir,
        &format!("app/store/racks/{RACK}"),
        &json!({ "name": "Pod" }),
    );
    put(
        dir,
        "app/store/racks/mod.json",
        &json!({ "id": "racks", "name": "racks", "version": "1" }),
    );
    let listed = ok(dir, &["items", "list", "racks"]);
    assert_eq!(listed["items"], json!([]));
    assert_eq!(
        listed["not_editable"],
        json!([{ "path": RACK, "kind": "rack", "patch": false, "removable": false }])
    );
    let error = refused(dir, &["items", "remove", "racks", "pod", "--yes"]);
    assert!(error["error"].as_str().unwrap().contains(RACK), "{error}");
    assert!(dir.join("app/store/racks").join(RACK).is_file());

    put(dir, &format!("{CORE}/{RIFLE}"), &json!({ "name": "Rifle" }));
    ok(dir, &["items", "tree", "core"]);
    ok(dir, &["items", "patch", "core", "data/servo_strain.json"]);
    let listed = ok(dir, &["items", "list", "core"]);
    let items: Vec<[&Value; 3]> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| [&i["path"], &i["name"], &i["patch"]])
        .collect();
    assert_eq!(
        json!(items),
        json!([
            [RIFLE, "Rifle", false],
            [GUN_PATCH, "Type 87", true],
            [SHIELD_PATCH, "Type 92", true],
        ])
    );
    let others: Vec<[&Value; 3]> = listed["not_editable"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| [&i["kind"], &i["patch"], &i["removable"]])
        .collect();
    assert_eq!(
        json!(others),
        json!([["research", false, true], ["servo_strain", true, true]])
    );
}

#[test]
fn a_patch_and_a_tree_are_removed_as_the_window_removes_them() {
    let remove = |name| ["items", "remove", "core", name, "--yes"];
    let edited = |dir: &Path| {
        patches(dir);
        ok(dir, &patch_gun(&["dmg=3"]));
        ok(dir, &["items", "tree", "core"]);
    };
    for name in ["type87", "research:core"] {
        let (tmp, printed) = alike(edited, &remove(name), |_, locked, mods| {
            let m = core(mods);
            let items = equipment::items(m).unwrap();
            let rel = if name == "type87" { GUN_PATCH } else { TREE };
            let item = items.iter().find(|i| i.rel == rel).unwrap();
            locked.remove_item(m, item).unwrap();
        });
        let rel = printed["removed"].as_str().unwrap();
        assert!(!tmp.path().join(CORE).join(rel).exists(), "{rel}");
    }
}

#[test]
fn nothing_is_removed_without_yes_or_while_it_is_needed() {
    let tmp = patched();
    let dir = tmp.path();
    put(
        dir,
        &format!("{CORE}/{TREE}"),
        &json!({ "nodes": [{ "id": "core_node" }] }),
    );
    put(
        dir,
        &format!("{CORE}/{RIFLE}"),
        &json!({ "name": "Rifle", "requires_tech": "core_node" }),
    );
    let before = files(dir);
    for (name, rel) in [("type87", GUN_PATCH), ("core", TREE)] {
        let asked = refused(dir, &["items", "remove", "core", name]);
        assert_eq!(asked["would_delete"], json!([rel]));
    }
    // An item still unlocks from the tree, and the rifle is the mod's own.
    refused(dir, &["items", "remove", "core", "core", "--yes"]);
    refused(dir, &["items", "remove", "core", "rifle", "--yes"]);
    assert_eq!(files(dir), before);
    ok(dir, &["items", "set", "core", "rifle", "requires_tech="]);
    ok(dir, &["items", "remove", "core", "core", "--yes"]);
    assert!(!dir.join(CORE).join(TREE).exists());
}

#[test]
fn a_sheet_of_a_patch_is_of_the_games_model() {
    let tmp = patched();
    let dir = tmp.path();
    let out = dir.join("there.jpg");
    write(&out, b"kept");
    let args = [
        "sheet",
        "item",
        "core",
        "type87",
        "--out",
        &out.display().to_string(),
    ];
    let error = refused(dir, &args)["error"].to_string();
    assert!(error.contains(".glb"), "{error}");
    let model = "mods/MODDING_KIT/game_files/assets/type87.glb";
    write(&dir.join(model), &triangle());
    // The model is found, and only then is the file in the way seen.
    let error = refused(dir, &args)["error"].to_string();
    assert!(error.contains("--force"), "{error}");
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
    script_version(dir, id, "1.0", speed);
}

fn script_version(dir: &Path, id: &str, release: &str, speed: u32) {
    let version = dir.join(format!("app/script_mods/{id}/{release}"));
    write(&version.join(format!("files/{id}/a.gd")), b"extends Node");
    let record = json!({
        "version": 1, "name": id, "release": release, "source": "a.zip",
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

/// Accepts these as they are and turns them on, as the player does in the window.
fn turned_on(dir: &Path, ids: &[&str]) {
    window(dir, |locked, _| {
        for id in ids {
            locked.accept_script_mod(id).unwrap();
            locked.set_script_mod(id, true).unwrap().saved.unwrap();
        }
    });
}

#[test]
fn a_script_mod_is_moved_and_turned_off_but_never_on() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    script_mod(dir, "one", 1);
    script_mod(dir, "two", 2);
    script_mod(dir, "off", 3);
    ok(dir, &["mods", "enable", "core"]);
    turned_on(dir, &["one", "two"]);
    assert_eq!(ok(dir, &["status"])["script_clashes"][0]["wins"], "two");

    let moved = ok(dir, &["script-mods", "move", "two", "up"]);
    assert_eq!(moved["order"], json!(["two", "one"]));
    assert_eq!(ok(dir, &["status"])["script_clashes"][0]["wins"], "one");
    let moved = ok(dir, &["script-mods", "move", "two", "down"]);
    assert_eq!(moved["order"], json!(["one", "two"]));
    let error = refused(dir, &["script-mods", "move", "off", "up"]);
    assert!(
        error["error"].as_str().unwrap().contains("not on"),
        "{error}"
    );

    ok(dir, &["script-mods", "off", "two"]);
    let status = ok(dir, &["status"]);
    let on = [0, 1, 2].map(|at| status["script_mods"][at]["on"].clone());
    // Listed by id: off, one, two.
    assert_eq!(on, [json!(false), json!(true), json!(false)]);
    assert_eq!(status["ticked"], json!(["core"]));
    let error = refused(dir, &["script-mods", "off", "nope"]);
    assert_eq!(error["script_mods"], json!(["off", "one", "two"]));
    refused(dir, &["script-mods", "on", "two"]);
}

#[test]
fn a_version_the_player_has_not_accepted_is_not_put_in_use() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    for release in ["1.0", "2.0", "3.0"] {
        script_version(dir, "one", release, 1);
        window(dir, |locked, _| {
            assert!(locked.use_script_version("one", release).unwrap());
            locked.accept_script_mod("one").unwrap();
        });
    }
    let in_use = || ok(dir, &["status"])["script_mods"][0]["version"].clone();
    ok(dir, &["script-mods", "use", "one", "1.0"]);
    assert_eq!(in_use(), "1.0");
    write(
        &dir.join("app/script_mods/one/2.0/files/one/a.gd"),
        b"extends Node2D",
    );
    let error = refused(dir, &["script-mods", "use", "one", "2.0"]);
    assert!(
        error["error"].as_str().unwrap().contains("window"),
        "{error}"
    );
    let error = refused(dir, &["script-mods", "use", "one", "9"]);
    assert_eq!(error["versions"], json!(["3.0", "2.0", "1.0"]));
    assert_eq!(in_use(), "1.0");

    // Deleting the version in use would put 3.0 in its place.
    window(dir, |locked, _| {
        assert!(locked.use_script_version("one", "1.0").unwrap());
    });
    let path = dir.join("app/script_mods/one/3.0/package.json");
    let mut record: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    record["unaccepted"] = json!(true);
    write(&path, record.to_string().as_bytes());
    let delete = ["script-mods", "delete", "one", "--version", "1.0", "--yes"];
    let error = refused(dir, &delete);
    assert!(
        error["error"].as_str().unwrap().contains("window"),
        "{error}"
    );
    assert_eq!(in_use(), "1.0");
    assert!(dir.join("app/script_mods/one/1.0").is_dir());
}

#[test]
fn deleting_a_script_mod_needs_yes_and_counts_what_was_added() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    script_version(dir, "one", "1.0", 1);
    script_version(dir, "one", "2.0", 1);
    let saved = |release: &str| dir.join(format!("app/script_mods/one/{release}/files/one/save"));
    write(&saved("2.0"), b"mine");
    ok(dir, &["mods", "enable", "core"]);
    turned_on(dir, &["one"]);

    let error = refused(dir, &["script-mods", "delete", "one"]);
    assert_eq!(error["added_files"], json!({ "count": 1, "bytes": 4 }));
    assert_eq!(error["would_delete"]["versions"], json!(["2.0", "1.0"]));
    assert!(saved("2.0").is_file());

    // The file that the mod saved moves to the version that stays.
    window(dir, |locked, _| {
        assert!(locked.use_script_version("one", "1.0").unwrap());
        locked.accept_script_mod("one").unwrap();
        assert!(locked.use_script_version("one", "2.0").unwrap());
    });
    let one_version = ["script-mods", "delete", "one", "--version", "2.0"];
    let error = refused(dir, &one_version);
    assert_eq!(error["added_files"]["count"], 0);
    let deleted = ok(dir, &[&one_version[..], &["--yes"]].concat());
    assert_eq!(deleted["deleted_versions"], json!(["2.0"]));
    assert_eq!(std::fs::read(saved("1.0")).unwrap(), b"mine");
    let error = refused(dir, &["script-mods", "delete", "one", "--version", "1.0"]);
    assert!(
        error["error"].as_str().unwrap().contains("only version"),
        "{error}"
    );

    let deleted = ok(dir, &["script-mods", "delete", "one", "--yes"]);
    assert_eq!(deleted["deleted_versions"], json!(["1.0"]));
    let status = ok(dir, &["status"]);
    assert_eq!(status["script_mods"], json!([]));
    assert_eq!(status["ticked"], json!(["core"]));
}

#[cfg(windows)]
#[test]
fn a_script_mod_turned_off_leaves_the_game_at_the_next_sync() {
    let tmp = setup(&[("core", "[]")]);
    let dir = tmp.path();
    script_mod(dir, "one", 1);
    ok(dir, &["mods", "enable", "core"]);
    turned_on(dir, &["one"]);
    ok(dir, &["sync"]);
    assert!(dir.join("one/a.gd").is_file());
    ok(dir, &["script-mods", "off", "one"]);
    let synced = ok(dir, &["sync"]);
    assert_eq!(synced["script_mods"], json!([]));
    assert_eq!(synced["linked"], json!(["core"]));
    assert!(!dir.join("one").exists());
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

#[test]
fn a_folder_with_code_is_left_for_the_window() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    let script = ("one/a.gd", "extends Node");
    let settings = ("override.cfg", "[autoload]\none=\"*res://one/a.gd\"\n");
    let manifest = (
        "mods/two/mod.json",
        r#"{"id":"two","name":"Two","version":"1"}"#,
    );
    let add = |name: &str, files: &[(&str, &str)]| {
        let folder = dir.join(name);
        for (file, text) in files {
            write(&folder.join(file), text.as_bytes());
        }
        cli(dir, &["mods", "add", &folder.display().to_string()])
    };
    let unusable = ("override.cfg", "[autoload]\none=load(1)\n");

    for (name, files, wanted) in [
        ("code", &[script, settings][..], "mod with code"),
        ("both", &[script, settings, manifest][..], "mod with code"),
        ("unusable", &[script, unusable, manifest][..], "line 2"),
    ] {
        let (added, said) = add(name, files);
        let error = said["error"].as_str().unwrap();
        assert!(!added && error.contains(wanted), "{name}: {said}");
    }
    assert_eq!(ok(dir, &["mods", "list"])["mods"], json!([]));
    assert_eq!(ok(dir, &["status"])["script_mods"], json!([]));

    // Settings that set nothing are no reason to leave a folder's mods out.
    let nothing = ("override.cfg", "[autoload]\n");
    let (added, said) = add("nothing", &[script, nothing, manifest]);
    assert!(added, "{said}");
    assert_eq!(said["added_mods"][0]["id"], "two");
}

/// A collection `pack` of two mods, and the folder "Mine" in both lists.
fn foldered(dir: &Path) {
    for (id, requires) in [
        ("pack", json!(["left", "right"])),
        ("left", json!([])),
        ("right", json!([])),
    ] {
        put(
            dir,
            &format!("app/store/{id}/mod.json"),
            &json!({ "id": id, "name": id, "version": "1", "author": "a", "requires": requires }),
        );
    }
    write(&dir.join("app/custom_pilots/Aiko.glb"), b"glb");
    for file in ["app/folders.json", "app/pilot_folders.json"] {
        put(dir, file, &json!({ "version": 1, "names": ["Mine"] }));
    }
}

fn keys(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

#[test]
fn mods_and_pilots_are_moved_as_the_window_moves_them() {
    let (tmp, printed) = alike(
        foldered,
        &["folders", "move", "mods", "pack", "core", "--to", "mine"],
        |_, locked, _| {
            let moved = keys(&["core", "left", "pack", "right"]);
            locked
                .change_folders(|folders| folders.file(&moved, Some("Mine")))
                .unwrap();
        },
    );
    assert_eq!(printed["moved"], json!(["core", "left", "pack", "right"]));
    let listed = ok(tmp.path(), &["folders", "list", "mods"]);
    assert_eq!(
        listed["folders"],
        json!([{ "name": "Mine", "mods": ["core", "left", "pack", "right"] }])
    );

    let (tmp, _) = alike(
        foldered,
        &["folders", "move", "pilots", "AIKO", "--to", "Mine"],
        |_, locked, _| {
            locked
                .change_pilot_folders(|folders| folders.file(&keys(&["aiko"]), Some("Mine")))
                .unwrap();
        },
    );
    let dir = tmp.path();
    assert_eq!(ok(dir, &["pilots", "list"])["pilots"][0]["folder"], "Mine");
    assert_eq!(
        ok(dir, &["folders", "list", "pilots"])["folders"],
        json!([{ "name": "Mine", "pilots": ["Aiko"] }])
    );
    ok(dir, &["folders", "move", "pilots", "Aiko", "--out"]);
    assert_eq!(
        ok(dir, &["pilots", "list"])["pilots"][0]["folder"],
        Value::Null
    );
}

#[test]
fn a_folder_is_made_renamed_and_deleted_as_the_window_does_it() {
    alike(
        foldered,
        &["folders", "create", "mods", " Big ones "],
        |_, locked, _| {
            locked
                .change_folders(|folders| {
                    folders.create("Big ones");
                })
                .unwrap();
        },
    );
    alike(
        foldered,
        &["folders", "rename", "pilots", "MINE", "Aces"],
        |_, locked, _| {
            locked
                .change_pilot_folders(|folders| {
                    folders.rename("Mine", "Aces");
                })
                .unwrap();
        },
    );
    let filed = |dir: &Path| {
        foldered(dir);
        ok(dir, &["folders", "move", "mods", "core", "--to", "Mine"]);
    };
    let (tmp, _) = alike(
        filed,
        &["folders", "delete", "mods", "mine", "--yes"],
        |_, locked, _| {
            locked
                .change_folders(|folders| folders.delete("Mine"))
                .unwrap();
        },
    );
    let listed = ok(tmp.path(), &["mods", "list"]);
    let mods = listed["mods"].as_array().unwrap();
    let core = mods.iter().find(|m| m["id"] == "core").expect("core stays");
    assert_eq!(core["folder"], Value::Null);
}

#[test]
fn mods_are_sorted_as_the_window_sorts_them() {
    let sortable = |dir: &Path| {
        foldered(dir);
        put(
            dir,
            &format!("{CORE}/data/equipment/guns/rifle.json"),
            &json!({ "name": "Rifle" }),
        );
        ok(dir, &["folders", "move", "mods", "extra", "--to", "Mine"]);
        ok(dir, &["mods", "enable", "core"]);
    };
    let (tmp, printed) = alike(
        sortable,
        &["folders", "sort", "--yes"],
        |_, locked, mods| {
            let manifests: Vec<_> = mods.iter().map(|m| &m.manifest).collect();
            let collections = collection::collections(&manifests);
            let plan = folders::plan(mods, &collections, locked.folders.as_ref().unwrap());
            locked
                .change_folders(|folders| folders.apply(&plan))
                .unwrap();
        },
    );
    let moved = &printed["moved"];
    assert_eq!(moved["extra"], Value::Null, "{moved}");
    for id in ["core", "pack", "left", "right"] {
        assert!(moved[id].is_string(), "{id}: {moved}");
    }
    let dir = tmp.path();
    assert_eq!(ok(dir, &["status"])["ticked"], json!(["core"]));
    assert_eq!(ok(dir, &["folders", "sort"])["moved"], json!({}));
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

/// An export of `from`, with a mod, a mod with code, a pilot and a user file.
fn backup(from: &Path) -> String {
    ok(from, &["status"]);
    script_mod(from, "one", 1);
    write(&from.join("app/custom_pilots/Aiko.glb"), b"glb");
    write(&from.join("el.po"), b"po");
    let po = from.join("el.po").display().to_string();
    ok(from, &["files", "add", &po]);
    ok(from, &["mods", "enable", "core"]);
    let zip = from.join("backup.zip").display().to_string();
    let made = ok(from, &["export", "--out", &zip]);
    assert_eq!(made["export"], json!(zip));
    assert_eq!(made["left_out"], json!([]));
    zip
}

#[test]
fn an_export_is_listed_without_yes_and_added_with_it() {
    let from = setup(&[("core", "[]")]);
    let zip = backup(from.path());
    let to = setup(&[]);
    let dir = to.path();
    ok(dir, &["status"]);
    let before = files(dir);

    let preview = ok(dir, &["import", &zip]);
    assert_eq!(preview["imported"], false);
    for (kind, name) in [
        ("mod", "core"),
        ("code_mod", "one"),
        ("pilot", "Aiko"),
        ("user_file", "el.po"),
        ("profile", "Default"),
    ] {
        let item = json!({ "kind": kind, "name": name });
        assert!(
            preview["holds"].as_array().unwrap().contains(&item),
            "{preview}"
        );
    }
    assert_eq!(files(dir), before);

    let imported = ok(dir, &["import", &zip, "--yes"]);
    for kind in ["mods", "code_mods", "pilots", "user_files"] {
        assert_eq!(imported["added"][kind], 1, "{imported}");
    }
    assert_eq!(ok(dir, &["status"])["ticked"], json!(["core"]));
    let code = &ok(dir, &["status"])["script_mods"][0];
    assert_eq!(code["on"], false);
    assert_eq!(code["unaccepted"], true);

    let again = ok(dir, &["import", &zip, "--yes"]);
    assert_eq!(again["added"]["mods"], 0);
    for kind in ["mod", "code_mod", "pilot", "user_file", "profile"] {
        let skipped = again["skipped"].as_array().unwrap();
        assert!(skipped.iter().any(|s| s["kind"] == kind), "{kind}: {again}");
    }
}

#[test]
fn another_version_is_added_and_the_one_in_use_is_kept() {
    let from = setup(&[]);
    add_version(from.path(), "2.0");
    let zip = from.path().join("backup.zip").display().to_string();
    ok(from.path(), &["export", "--out", &zip]);
    let to = setup(&[]);
    add_version(to.path(), "1.0");
    let imported = ok(
        to.path(),
        &["import", &zip, "--yes", "--new-profile", "Back"],
    );
    assert_eq!(imported["added"]["mods"], 1);
    assert_eq!(imported["kept"][0]["version"], "1.0");
    assert_eq!(ok(to.path(), &["profiles", "list"])["active"], "Back");
}

#[test]
fn a_refused_import_changes_nothing() {
    let from = setup(&[("core", "[]")]);
    let zip = backup(from.path());
    let to = setup(&[]);
    let dir = to.path();
    ok(dir, &["status"]);
    let damaged = dir.join("damaged.zip");
    let bytes = std::fs::read(&zip).unwrap();
    std::fs::write(&damaged, &bytes[..bytes.len() / 2]).unwrap();
    let damaged = damaged.display().to_string();
    let before = files(dir);

    refused(dir, &["import", &damaged, "--yes"]);
    refused(dir, &["import", &zip, "--new-profile", "Default"]);
    refused(dir, &["import", &zip, "--yes", "--new-profile", "Default"]);
    let running = Running::start(dir);
    refused(dir, &["import", &zip, "--yes"]);
    drop(running);
    assert_eq!(files(dir), before);
}

#[test]
fn an_export_is_not_written_over_a_file_by_accident() {
    let tmp = setup(&[]);
    let dir = tmp.path();
    let out = dir.join("backup.zip");
    write(&out, b"mine");
    let path = out.display().to_string();
    let error = refused(dir, &["export", "--out", &path]);
    assert!(error["error"].as_str().unwrap().contains("--force"));
    assert_eq!(std::fs::read(&out).unwrap(), b"mine");
    ok(dir, &["export", "--out", &path, "--force"]);
    assert_ne!(std::fs::read(&out).unwrap(), b"mine");

    let config = dir.join("app/config.json");
    let saved = std::fs::read(&config).unwrap();
    let path = config.display().to_string();
    refused(dir, &["export", "--out", &path, "--force"]);
    assert_eq!(std::fs::read(&config).unwrap(), saved);
}
