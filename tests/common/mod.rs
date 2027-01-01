//! A throwaway game folder with a manager in it, and `ndivmm-cli` run against it.
// Not every test binary uses every helper.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use ndiv_mod_manager::agent::Access;
use ndiv_mod_manager::config::AppPaths;
use ndiv_mod_manager::session::{Locked, Session};
use ndiv_mod_manager::store::StoreMod;
use serde_json::{Value, json};

pub fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The registry key a test keeps its own permission under, named after its folder.
pub fn key(dir: &Path) -> String {
    let name = dir.file_name().unwrap().to_string_lossy();
    format!(r"Software\NDIVModManagerTest\{name}")
}

pub struct Sandbox(tempfile::TempDir);

impl Sandbox {
    pub fn path(&self) -> &Path {
        self.0.path()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .delete_subkey_all(key(self.path()));
    }
}

/// An app folder inside a game folder, so that the game is found, with these mods.
pub fn setup(mods: &[(&str, &str)]) -> Sandbox {
    let tmp = unallowed(mods);
    Access::at(key(tmp.path()))
        .allow(&tmp.path().join("app"), tmp.path())
        .unwrap();
    tmp
}

/// As `setup`, before the player has allowed the command line.
pub fn unallowed(mods: &[(&str, &str)]) -> Sandbox {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("NDIV.exe"), b"");
    std::fs::create_dir(tmp.path().join("app")).unwrap();
    for (id, requires) in mods {
        let manifest =
            format!(r#"{{"id":"{id}","name":"{id}","version":"1","requires":{requires}}}"#);
        write(
            &tmp.path().join("app/store").join(id).join("mod.json"),
            manifest.as_bytes(),
        );
    }
    Sandbox(tmp)
}

/// `ndivmm-cli`, ready to run against the manager in `dir`.
pub fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ndivmm-cli"));
    command
        .arg("--app-dir")
        .arg(dir.join("app"))
        .args(args)
        .env("NDIV_AGENT_KEY", key(dir))
        // So that no test reads the player's Godot settings.
        .env("APPDATA", dir.join("appdata"));
    command
}

/// Whether the command succeeded, and what it printed.
pub fn cli(dir: &Path, args: &[&str]) -> (bool, Value) {
    let output = command(dir, args).output().unwrap();
    let ok = output.status.success();
    let printed = if ok || !output.stdout.is_empty() {
        output.stdout
    } else {
        output.stderr
    };
    let value = serde_json::from_slice(&printed)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&printed)));
    (ok, value)
}

pub fn ok(dir: &Path, args: &[&str]) -> Value {
    let (ok, value) = cli(dir, args);
    assert!(ok, "{args:?}: {value}");
    value
}

pub fn refused(dir: &Path, args: &[&str]) -> Value {
    let (ok, value) = cli(dir, args);
    assert!(!ok, "{args:?}: {value}");
    value
}

/// The part of the modding kit's README the ranges are read from.
pub fn kit(dir: &Path) {
    let mut readme = String::from(
        "(32 characters at most)\n\
         charges (0-20), \"plates\" style only\n\
         two-handed guns: 1 to 4 zoom levels, 2 to 30 (Z steps through)\n\
         A gun's numbers (\"stats\"). Give only the ones you want.\n",
    );
    for spec in ndiv_mod_manager::equipment::STATS {
        let row = match spec.key {
            "dmg" => "0.1 - 50 1.5 2.5",
            "rate" => "0.5 - 40 18 18",
            _ => "0 - 5000 1 1",
        };
        readme.push_str(&format!("  {} {row} words\n", spec.key));
    }
    readme.push_str(
        "Pellets x rate can't be more than 40 a second for one gun.\n\
         by name: bang ...\n\
         An .ogg, .wav or .mp3 up to 4 MB works.\n",
    );
    write(&dir.join("mods/MODDING_KIT/README.txt"), readme.as_bytes());
}

pub const GUN: &str = "app/store/core/data/equipment/guns/rifle.json";

pub fn put(dir: &Path, rel: &str, value: &Value) {
    write(&dir.join(rel), value.to_string().as_bytes());
}

/// Every file under `at`, by its path under `base`.
pub fn files_under(at: &Path, base: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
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
pub fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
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
pub fn window(dir: &Path, change: impl FnOnce(&mut Locked, &[StoreMod])) {
    let app = dir.join("app");
    let (mut session, errors) = Session::open(AppPaths::in_dir(&app), &app);
    assert_eq!(errors, Vec::<String>::new());
    let mut locked = session.lock().unwrap();
    let mods = locked.scan().unwrap().mods;
    change(&mut locked, &mods);
}

/// Two sandboxes alike, one changed by the command line and one as the window does it, which
/// must end up with the same files.
pub fn alike(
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

pub fn core(mods: &[StoreMod]) -> &StoreMod {
    mods.iter().find(|m| m.manifest.id == "core").unwrap()
}

/// A .glb of one triangle.
pub fn triangle() -> Vec<u8> {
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
