//! Custom pilots: a list of the user's models, each switched on or off in the game.
//!
//! The game keeps one folder per pilot in `custom_pilots/`. A pilot switched on here is a junction
//! from there to its folder in the library, made and removed by `Deployment` like a folder mod.
//! What is in the game is read from disk every time, so there is no list of ticked pilots to go
//! stale, and a switch takes effect at once.
//!
//! The library holds pilot folders, and loose model files that are wrapped into a folder the first
//! time they are switched on. Which character a pilot replaces is set in the game, and this module
//! never touches that record.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::deploy::{Deployment, DesiredLink, Journal};
use crate::error::{Error, Result};
use crate::game;
use crate::link::{self, LinkKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PilotState {
    /// Only in the library.
    Off,
    /// The game has our junction to the library folder.
    Linked,
    /// The game has its own folder: added from the game's menu.
    InGame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pilot {
    /// Folder name, which is also how the game refers to the pilot.
    pub name: String,
    /// `GLB` or `VRM`; empty when the model can't be found.
    pub format: String,
    pub state: PilotState,
    /// The model or pilot folder itself: never our junction to it.
    pub path: PathBuf,
}

impl Pilot {
    /// The model file, wherever the pilot is now.
    pub fn model(&self) -> Option<PathBuf> {
        if self.path.is_dir() {
            model_in(&self.path)
        } else {
            self.path.is_file().then(|| self.path.clone())
        }
    }

    /// `portrait.png` in the pilot's folder. A loose model has no folder yet.
    pub fn portrait_path(&self) -> Option<PathBuf> {
        self.path
            .is_dir()
            .then(|| self.path.join(game::PILOT_PORTRAIT))
    }

    /// The persona text in the pilot's record; empty when there is no record yet.
    pub fn background(&self) -> Result<String> {
        if !self.path.is_dir() {
            return Ok(String::new());
        }
        let path = self.path.join(game::PILOT_RECORD);
        if !path.exists() {
            return Ok(String::new());
        }
        let record = read_record(&path)?;
        Ok(record
            .get("background")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }
}

fn read_record(path: &Path) -> Result<Map<String, Value>> {
    let bytes = fs::read(path).map_err(Error::io(path))?;
    serde_json::from_slice(&bytes).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// Tab indented, as the game writes it, and through a temporary file.
fn write_record(path: &Path, record: &Map<String, Value>) -> Result<()> {
    let mut json = Vec::new();
    let tabs = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    record
        .serialize(&mut serde_json::Serializer::with_formatter(&mut json, tabs))
        .map_err(|source| Error::Json {
            path: path.to_path_buf(),
            source,
        })?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(Error::io(&tmp))?;
    fs::rename(&tmp, path).map_err(Error::io(path))
}

pub struct Pilots {
    library: PathBuf,
    /// The game's `custom_pilots/`.
    in_game: PathBuf,
    journal: PathBuf,
}

fn refuse(message: impl Into<String>) -> Error {
    Error::Pilot(message.into())
}

fn model_extension(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    game::PILOT_MODEL_EXTENSIONS
        .contains(&ext.as_str())
        .then_some(ext)
}

/// Entries of `dir`, or none when it doesn't exist yet.
fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    fs::read_dir(dir)
        .map_err(Error::io(dir))?
        .map(|e| e.map(|e| e.path()).map_err(Error::io(dir)))
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The model file directly inside a pilot folder.
fn model_in(dir: &Path) -> Option<PathBuf> {
    entries(dir)
        .ok()?
        .into_iter()
        .find(|p| p.is_file() && model_extension(p).is_some())
}

fn format_of(dir: &Path) -> String {
    model_in(dir)
        .and_then(|m| model_extension(&m))
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_default()
}

fn is_junction(path: &Path) -> bool {
    junction::exists(path).unwrap_or(false)
}

impl Pilots {
    pub fn new(library: impl Into<PathBuf>, game_dir: &Path, journal: impl Into<PathBuf>) -> Self {
        Self {
            library: library.into(),
            in_game: game::pilots_dir(game_dir),
            journal: journal.into(),
        }
    }

    pub fn deployment(&self) -> Deployment {
        Deployment::new(&self.in_game, &self.journal)
    }

    fn loose_models(&self, name: &str) -> Result<Vec<PathBuf>> {
        Ok(entries(&self.library)?
            .into_iter()
            .filter(|p| {
                p.is_file()
                    && model_extension(p).is_some()
                    && p.file_stem()
                        .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(name))
            })
            .collect())
    }

    /// Every pilot in the game or the library, by name. The game's entry wins over the library's.
    pub fn list(&self) -> Result<Vec<Pilot>> {
        let journal = self.deployment().load_journal()?;
        // Keyed by lower case name: Windows folder names are case-insensitive.
        let mut found = BTreeMap::<String, Pilot>::new();
        let mut add = |name: String, format: String, state, path: PathBuf| {
            found.entry(name.to_lowercase()).or_insert(Pilot {
                name,
                format,
                state,
                path,
            });
        };
        for path in entries(&self.in_game)? {
            let name = file_name(&path);
            let ours = journal.entries.get(&name).filter(|_| is_junction(&path));
            if let Some(entry) = ours {
                add(
                    name,
                    format_of(&path),
                    PilotState::Linked,
                    entry.src.clone(),
                );
            } else if path.is_dir() && model_in(&path).is_some() {
                add(name, format_of(&path), PilotState::InGame, path);
            }
        }
        let library = entries(&self.library)?;
        for path in library.iter().filter(|p| model_in(p).is_some()) {
            add(
                file_name(path),
                format_of(path),
                PilotState::Off,
                path.clone(),
            );
        }
        for path in library.iter().filter(|p| p.is_file()) {
            if let (Some(ext), Some(stem)) = (model_extension(path), path.file_stem()) {
                let name = stem.to_string_lossy().into_owned();
                add(
                    name,
                    ext.to_ascii_uppercase(),
                    PilotState::Off,
                    path.clone(),
                );
            }
        }
        Ok(found.into_values().collect())
    }

    /// Switches a pilot on or off in the game. The game must not be running.
    pub fn set(&self, name: &str, on: bool) -> Result<()> {
        if on {
            self.wrap(name)?;
            return self.link(name, true);
        }
        if self.deployment().load_journal()?.entries.contains_key(name) {
            return self.link(name, false);
        }
        self.move_to_library(name)
    }

    /// Copies a model file into the library.
    pub fn add(&self, model: &Path) -> Result<String> {
        if model_extension(model).is_none() {
            return Err(refuse(format!("{}: not a .glb or .vrm", model.display())));
        }
        let dst = self.library.join(file_name(model));
        let name = model
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if dst.exists() || self.library.join(&name).exists() {
            return Err(refuse(format!("{name} is already in the pilots folder")));
        }
        fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
        fs::copy(model, &dst).map_err(Error::io(&dst))?;
        Ok(name)
    }

    /// Makes `library/<name>/` a pilot folder, moving in a loose model if there is one. A loose
    /// model beside an existing folder is a newer build, and replaces the folder's model.
    fn wrap(&self, name: &str) -> Result<()> {
        let folder = self.library.join(name);
        let loose = self.loose_models(name)?;
        let model = match loose.as_slice() {
            [] => None,
            [one] => Some(one),
            _ => {
                return Err(refuse(format!(
                    "{name} has both a .glb and a .vrm in the pilots folder; keep one"
                )));
            }
        };
        if let Some(model) = model {
            let target = folder.join(file_name(model));
            if let Some(old) = model_in(&folder)
                && model_extension(&old) != model_extension(model)
            {
                return Err(refuse(format!(
                    "{} is in the way of {}; remove one",
                    old.display(),
                    model.display()
                )));
            }
            fs::create_dir_all(&folder).map_err(Error::io(&folder))?;
            fs::rename(model, &target).map_err(Error::io(&target))?;
        }
        if model_in(&folder).is_none() {
            return Err(refuse(format!("{name}: no model in the pilots folder")));
        }
        let record = folder.join(game::PILOT_RECORD);
        if !record.exists() {
            fs::write(&record, game::new_pilot_record(name)).map_err(Error::io(&record))?;
        }
        Ok(())
    }

    /// Everything on disk that makes a pilot of this name, which is what `delete` removes. Any
    /// one of them left behind would keep the pilot in the list. A junction the manager made is
    /// not in it, but the folder it points to is.
    pub fn files(&self, name: &str) -> Result<Vec<PathBuf>> {
        let wanted = name.to_lowercase();
        let journal = self.deployment().load_journal()?;
        // Keyed by lower case path, so a folder reached two ways is listed once.
        let mut files = BTreeMap::<String, PathBuf>::new();
        let mut add = |p: PathBuf| {
            files.insert(p.to_string_lossy().to_lowercase(), p);
        };
        for path in entries(&self.in_game)? {
            let entry = file_name(&path);
            if entry.to_lowercase() != wanted {
                continue;
            }
            if is_junction(&path) {
                let Some(ours) = journal.entries.get(&entry) else {
                    return Err(refuse(format!(
                        "{entry} is a link this manager did not make, so it was left alone"
                    )));
                };
                if ours.src.exists() {
                    add(ours.src.clone());
                }
            } else if path.is_dir() {
                add(path);
            }
        }
        for path in entries(&self.library)? {
            let folder = path.is_dir() && file_name(&path).to_lowercase() == wanted;
            let loose = path.is_file()
                && model_extension(&path).is_some()
                && path
                    .file_stem()
                    .is_some_and(|s| s.to_string_lossy().to_lowercase() == wanted);
            if folder || loose {
                add(path);
            }
        }
        Ok(files.into_values().collect())
    }

    /// Takes a pilot out of the game and deletes its files for good. The game must not be
    /// running.
    pub fn delete(&self, name: &str) -> Result<()> {
        let files = self.files(name)?;
        let dep = self.deployment();
        let linked: BTreeSet<String> = dep
            .load_journal()?
            .entries
            .into_keys()
            .filter(|n| n.to_lowercase() == name.to_lowercase())
            .collect();
        let report = dep.unlink(&linked)?;
        if let Some((n, why)) = report.refused.iter().chain(&report.failed).next() {
            return Err(refuse(format!("{n}: {why}")));
        }
        files.iter().try_for_each(|p| link::delete_path(p))
    }

    /// Changes only the background in the pilot's record. A loose model is wrapped into a folder
    /// first, as when it is switched on.
    pub fn set_background(&self, name: &str, text: &str) -> Result<()> {
        let pilot = self
            .list()?
            .into_iter()
            .find(|p| p.name.to_lowercase() == name.to_lowercase())
            .ok_or_else(|| refuse(format!("{name} is no longer there")))?;
        let folder = if pilot.path.is_file() {
            self.wrap(&pilot.name)?;
            self.library.join(&pilot.name)
        } else {
            pilot.path
        };
        let path = folder.join(game::PILOT_RECORD);
        if !path.exists() {
            fs::write(&path, game::new_pilot_record(&pilot.name)).map_err(Error::io(&path))?;
        }
        let mut record = read_record(&path)?;
        record.insert("background".into(), text.into());
        write_record(&path, &record)
    }

    /// Adds or removes one junction, keeping the others this manager made.
    fn link(&self, name: &str, on: bool) -> Result<()> {
        let dep = self.deployment();
        let journal: Journal = dep.load_journal()?;
        let mut desired: Vec<DesiredLink> = journal
            .entries
            .iter()
            .filter(|(n, e)| n.as_str() != name && e.src.is_dir())
            .map(|(n, e)| DesiredLink {
                name: n.clone(),
                src: e.src.clone(),
                kind: LinkKind::Junction,
            })
            .collect();
        if on {
            desired.push(DesiredLink {
                name: name.into(),
                src: self.library.join(name),
                kind: LinkKind::Junction,
            });
        }
        let report = dep.sync(&desired, &BTreeSet::new())?;
        match report
            .apply
            .refused
            .iter()
            .chain(&report.apply.failed)
            .find(|(n, _)| n == name)
        {
            Some((n, why)) => Err(refuse(format!("{n}: {why}"))),
            None => Ok(()),
        }
    }

    /// Switching off a pilot the game added: its folder is moved to the library, never deleted.
    fn move_to_library(&self, name: &str) -> Result<()> {
        let src = self.in_game.join(name);
        if is_junction(&src) {
            return Err(refuse(format!(
                "{name} is a link this manager did not make, so it was left alone"
            )));
        }
        if !src.is_dir() {
            return Ok(());
        }
        let dst = self.library.join(name);
        if dst.exists() {
            return Err(refuse(format!(
                "{name} is in both the game and the pilots folder; rename or remove one"
            )));
        }
        fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
        if fs::rename(&src, &dst).is_err() {
            // Another drive. The original goes only once the whole copy is there.
            link::copy_dir(&src, &dst)?;
            fs::remove_dir_all(&src).map_err(Error::io(&src))?;
        }
        Ok(())
    }
}
