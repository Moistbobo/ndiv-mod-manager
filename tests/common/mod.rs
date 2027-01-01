//! A throwaway game folder with a manager in it, and `ndivmm-cli` run against it.
// Not every test binary uses every helper.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;

use ndiv_mod_manager::agent::Access;
use serde_json::Value;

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
