//! Custom pilots: a list of the user's models, each switched on or off in the game.
//!
//! The game keeps one folder per pilot in `custom_pilots/`. A pilot switched on here is a junction
//! from there to its folder in the library, made and removed by `Deployment` like a folder mod. On a
//! drive without junctions it is a copy, and `take_back` brings home what was written in it.
//! What is in the game is read from disk every time, so there is no list of ticked pilots to go
//! stale, and a switch takes effect at once.
//!
//! The library holds pilot folders, and loose model files that are wrapped into a folder the first
//! time they are switched on. Which character a pilot replaces is set in the game, and this module
//! never touches that record.

use crate::agent;
use crate::bounded;
use crate::config;
use crate::text;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::deploy::{Deployment, DesiredLink, Journal, JournalEntry, SyncReport};
use crate::error::{Error, Result};
use crate::game;
use crate::link::{self, LinkKind};
use crate::pilot_style::{self, Edits};
use crate::store;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PilotState {
    /// Only in the library.
    Off,
    /// The game has our junction to the library folder, or our copy of it.
    Linked,
    /// The game has its own folder: added from the game's menu.
    InGame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pilot {
    /// Folder name, which is also how the game refers to the pilot.
    pub name: String,
    /// `GLB`; empty when the model can't be found.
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

    /// The pilot's record; empty when there is none yet.
    pub fn record(&self) -> Result<Map<String, Value>> {
        if !self.path.is_dir() {
            return Ok(Map::new());
        }
        let path = self.path.join(game::PILOT_RECORD);
        if !path.exists() {
            return Ok(Map::new());
        }
        read_record(&path)
    }
}

/// The largest pilot record the manager reads.
pub const MAX_RECORD_BYTES: u64 = 256 * 1024;

fn read_record(path: &Path) -> Result<Map<String, Value>> {
    let bytes = bounded::read_file(path, MAX_RECORD_BYTES).map_err(|source| {
        if bounded::is_too_large(&source) {
            Error::TooLarge {
                path: path.to_path_buf(),
                max_bytes: MAX_RECORD_BYTES,
            }
        } else {
            Error::Io {
                path: path.to_path_buf(),
                source,
            }
        }
    })?;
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
    // A larger one could not be read back.
    if json.len() as u64 > MAX_RECORD_BYTES {
        return Err(Error::TooLarge {
            path: path.to_path_buf(),
            max_bytes: MAX_RECORD_BYTES,
        });
    }
    if link::is_reparse_or_symlink(path) {
        return Err(link::unsafe_path(
            path.parent().unwrap_or(path),
            &file_name(path),
        ));
    }
    let tmp = path.with_extension("json.tmp");
    link::clear_tmp(&tmp)?;
    link::write_new_file(&tmp, &json)?;
    let result = fs::rename(&tmp, path).map_err(Error::io(path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Creates the pilot record at `path` when it is absent, refusing a link or reparse point there.
fn ensure_record(path: &Path, name: &str) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() || link::is_reparse_or_symlink(path) => Err(
            link::unsafe_path(path.parent().unwrap_or(path), &file_name(path)),
        ),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            link::write_new_file(path, game::new_pilot_record(name).as_bytes())
        }
        Err(e) => Err(Error::io(path)(e)),
    }
}

pub struct Pilots {
    library: PathBuf,
    /// The game's `custom_pilots/`.
    in_game: PathBuf,
    journal: PathBuf,
    /// How a pilot gets into the game: a junction, or a copy on a drive without them.
    kind: LinkKind,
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

fn same_file(a: &Path, b: &Path) -> Result<bool> {
    Ok(link::identity(LinkKind::Copy, a)? == link::identity(LinkKind::Copy, b)?)
}

/// Puts `from` at `file` in `folder`, through a temporary file, unless it is there already.
fn bring_back(from: &Path, folder: &Path, file: &str) -> Result<()> {
    let target = link::confined_rel(folder, file)?;
    if target.is_file() && same_file(from, &target)? {
        return Ok(());
    }
    let parent = match file.rsplit_once('/') {
        Some((parent, _)) => link::ensure_dir(folder, parent)?,
        None => folder.to_path_buf(),
    };
    let mut source = fs::File::open(from).map_err(Error::io(from))?;
    let mut temp = tempfile::NamedTempFile::new_in(&parent).map_err(Error::io(&parent))?;
    std::io::copy(&mut source, &mut temp).map_err(Error::io(from))?;
    temp.persist(&target)
        .map_err(|e| Error::io(&target)(e.error))?;
    Ok(())
}

/// Whether an entry of a pilots library is a pilot, as `Pilots::list` reads one.
pub(crate) fn is_library_pilot(path: &Path) -> bool {
    !link::is_reparse_or_symlink(path)
        && (model_in(path).is_some()
            || (path.is_file()
                && model_extension(path).is_some()
                && path
                    .file_stem()
                    .is_some_and(|s| link::is_plain_name(&s.to_string_lossy()))))
}

/// Writes to `record` that the manager made `library`, unless that is the game's folder.
pub(crate) fn record_made(library: &Path, in_game: Option<&Path>, record: &Path) -> Result<()> {
    let games_own = in_game.is_some_and(|dir| agent::same_folder(library, dir))
        || library.parent().is_some_and(game::is_game_dir);
    if games_own {
        return Ok(());
    }
    let path = library.to_string_lossy();
    fs::write(record, path.as_bytes()).map_err(Error::io(record))
}

fn is_junction(path: &Path) -> bool {
    crate::link::junction_exists(path)
}

impl Pilots {
    pub fn new(library: impl Into<PathBuf>, game_dir: &Path, journal: impl Into<PathBuf>) -> Self {
        let in_game = game::pilots_dir(game_dir);
        // A junction can lead to another drive, so only the game's drive matters. A folder that
        // isn't there yet can't be asked, and the one above it is on the same drive.
        let there = in_game.ancestors().find(|dir| dir.is_dir());
        let kind = if there.is_none_or(|dir| link::holds_links(true, dir)) {
            LinkKind::Junction
        } else {
            LinkKind::Copy
        };
        Self {
            library: library.into(),
            in_game,
            journal: journal.into(),
            kind,
        }
    }

    /// Creates the library and records that the manager made it, unless it is the game's folder.
    fn make_library(&self) -> Result<()> {
        if self.library.is_dir() {
            return Ok(());
        }
        fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
        let record = self.journal.with_file_name(config::PILOTS_MADE);
        record_made(&self.library, Some(&self.in_game), &record)
    }

    pub fn deployment(&self) -> Deployment {
        Deployment::new(&self.in_game, &self.journal)
    }

    /// Copies what the game wrote in a copied pilot, such as its record, into the library. A folder
    /// with another model in it is not our pilot, and is left alone. The game must not be running.
    pub fn take_back(&self) -> Result<()> {
        let dep = self.deployment();
        for (name, entry) in dep.load_journal()?.entries {
            let (Ok(copy), Some(recorded)) = (link::child(&self.in_game, &name), &entry.identity)
            else {
                continue;
            };
            let ours = entry.kind == LinkKind::Copy
                && link::is_under(&self.library, &entry.src)
                && entry.src.is_dir()
                && copy.is_dir()
                && !link::is_reparse_or_symlink(&copy);
            if !ours || link::verify(entry.kind, recorded, &copy) {
                continue;
            }
            let (Some(theirs), Some(kept)) = (model_in(&copy), model_in(&entry.src)) else {
                continue;
            };
            if !same_file(&theirs, &kept)? {
                continue;
            }
            let mut files = Vec::new();
            store::walk(&copy, "", &mut files)?;
            for file in files {
                bring_back(&copy.join(&file), &entry.src, &file)?;
            }
            dep.adopt(&name)?;
            log::info!("pilots: kept what the game wrote in {name}");
        }
        Ok(())
    }

    fn loose_models(&self, name: &str) -> Result<Vec<PathBuf>> {
        Ok(entries(&self.library)?
            .into_iter()
            .filter(|p| {
                !link::is_reparse_or_symlink(p)
                    && p.is_file()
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
            if store::is_staging(&path) {
                continue;
            }
            if link::is_reparse_or_symlink(&path) {
                if is_junction(&path)
                    && let Some(entry) = journal.entries.get(&name)
                    && link::is_under(&self.library, &entry.src)
                {
                    add(
                        name,
                        format_of(&path),
                        PilotState::Linked,
                        entry.src.clone(),
                    );
                }
                continue;
            }
            if let Some(entry) = journal.entries.get(&name)
                && entry.kind == LinkKind::Copy
                && link::is_under(&self.library, &entry.src)
                && path.is_dir()
            {
                // The library's, as through a junction.
                add(
                    name,
                    format_of(&entry.src),
                    PilotState::Linked,
                    entry.src.clone(),
                );
                continue;
            }
            if path.is_dir() && model_in(&path).is_some() {
                add(name, format_of(&path), PilotState::InGame, path);
            }
        }
        let library = entries(&self.library)?;
        for path in library
            .iter()
            .filter(|p| !link::is_reparse_or_symlink(p) && model_in(p).is_some())
        {
            add(
                file_name(path),
                format_of(path),
                PilotState::Off,
                path.clone(),
            );
        }
        for path in library.iter().filter(|p| {
            !link::is_reparse_or_symlink(p) && p.is_file() && model_extension(p).is_some()
        }) {
            if let (Some(ext), Some(stem)) = (model_extension(path), path.file_stem()) {
                let name = stem.to_string_lossy().into_owned();
                if !link::is_plain_name(&name) {
                    continue;
                }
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
        let _ = link::child(&self.library, name)?;
        self.take_back()?;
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
        if model_extension(model).is_none() || !model.is_file() {
            return Err(refuse(text::not_a_glb(&model.display())));
        }
        let name = model
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !link::is_plain_name(&name) {
            return Err(link::unsafe_path(&self.library, &name));
        }
        let dst_name = file_name(model);
        let dst = link::child(&self.library, &dst_name)?;
        let folder = link::child(&self.library, &name)?;
        if fs::symlink_metadata(&dst).is_ok() || fs::symlink_metadata(&folder).is_ok() {
            return Err(refuse(text::already_in_pilots(&name)));
        }
        let source = fs::File::open(model).map_err(Error::io(model))?;
        let len = source.metadata().map_err(Error::io(model))?.len();
        crate::model::check_container(source, len)
            .map_err(|why| refuse(text::not_a_model(&dst_name, &why)))?;
        self.make_library()?;
        link::create(LinkKind::Copy, model, &dst)?;
        Ok(name)
    }

    /// Makes `library/<name>/` a pilot folder, moving in a loose model if there is one. A loose
    /// model beside an existing folder is a newer build, and replaces the folder's model.
    fn wrap(&self, name: &str) -> Result<()> {
        let folder = link::child(&self.library, name)?;
        match fs::symlink_metadata(&folder) {
            Ok(meta) if meta.file_type().is_symlink() || link::is_reparse_or_symlink(&folder) => {
                return Err(link::unsafe_path(&self.library, name));
            }
            Ok(meta) if !meta.is_dir() => {
                return Err(link::unsafe_path(&self.library, name));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&folder)(e)),
        }
        let loose = self.loose_models(name)?;
        let model = match loose.as_slice() {
            [] => None,
            [one] => Some(one),
            _ => {
                return Err(refuse(text::many_models(name)));
            }
        };
        if let Some(model) = model {
            let model_name = file_name(model);
            let target = link::child(&folder, &model_name)?;
            if let Some(old) = model_in(&folder)
                && model_extension(&old) != model_extension(model)
            {
                return Err(refuse(text::in_the_way(&old.display(), &model.display())));
            }
            link::ensure_dir(&self.library, name)?;
            if link::is_reparse_or_symlink(&target) {
                return Err(link::unsafe_path(&folder, &model_name));
            }
            fs::rename(model, &target).map_err(Error::io(&target))?;
        }
        if model_in(&folder).is_none() {
            return Err(refuse(text::no_model_for(name)));
        }
        let record = link::confined_rel(&folder, game::PILOT_RECORD)?;
        ensure_record(&record, name)
    }

    /// Everything on disk that makes a pilot of this name, which is what `delete` removes. Any
    /// one of them left behind would keep the pilot in the list. A junction the manager made is
    /// not in it, but the folder it points to is.
    pub fn files(&self, name: &str) -> Result<Vec<PathBuf>> {
        let _ = link::child(&self.library, name)?;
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
            let copied = journal
                .entries
                .get(&entry)
                .is_some_and(|e| e.kind == LinkKind::Copy && link::is_under(&self.library, &e.src));
            if copied {
                // The copy goes when it is unlinked. The folder it was made from is the pilot's.
                if let Some(ours) = journal.entries.get(&entry)
                    && ours.src.exists()
                {
                    add(ours.src.clone());
                }
            } else if is_junction(&path) {
                let Some(ours) = journal.entries.get(&entry) else {
                    return Err(refuse(text::foreign_link(&entry)));
                };
                if !link::is_under(&self.library, &ours.src) {
                    return Err(refuse(text::foreign_link(&entry)));
                }
                if ours.src.exists() {
                    add(ours.src.clone());
                }
            } else if link::is_reparse_or_symlink(&path) {
                continue;
            } else if path.is_dir() {
                add(path);
            }
        }
        for path in entries(&self.library)? {
            if link::is_reparse_or_symlink(&path) {
                continue;
            }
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
        let _ = link::child(&self.library, name)?;
        self.take_back()?;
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

    /// Changes only the edited keys of the pilot's record. A loose model is wrapped into a folder
    /// first, as when it is switched on.
    pub fn save(&self, name: &str, edits: &Edits) -> Result<()> {
        let _ = link::child(&self.library, name)?;
        self.take_back()?;
        let pilot = self
            .list()?
            .into_iter()
            .find(|p| p.name.to_lowercase() == name.to_lowercase())
            .ok_or_else(|| refuse(text::no_longer_there(name)))?;
        let folder = if pilot.path.is_file() {
            self.wrap(&pilot.name)?;
            link::ensure_dir(&self.library, &pilot.name)?
        } else {
            pilot.path
        };
        if link::is_reparse_or_symlink(&folder)
            || !folder.is_dir()
            || !(link::is_under(&self.library, &folder) || link::is_under(&self.in_game, &folder))
        {
            return Err(link::unsafe_path(&self.library, &pilot.name));
        }
        let path = link::confined_rel(&folder, game::PILOT_RECORD)?;
        ensure_record(&path, &pilot.name)?;
        let mut record = read_record(&path)?;
        pilot_style::apply(&mut record, edits);
        write_record(&path, &record)?;
        // A junction shows the new record already. A copy has to be made again.
        let journal = self.deployment().load_journal()?;
        let copied = journal
            .entries
            .iter()
            .find(|(n, e)| n.to_lowercase() == name.to_lowercase() && e.kind == LinkKind::Copy);
        match copied {
            Some((n, _)) => self.link(n, true),
            None => Ok(()),
        }
    }

    /// The junctions the journal records, but for `except`, and the ids of the entries whose
    /// source is not to be trusted.
    fn recorded(
        &self,
        journal: &Journal,
        except: Option<&str>,
    ) -> (Vec<DesiredLink>, BTreeSet<String>) {
        let trusted = |e: &JournalEntry| {
            link::is_under(&self.library, &e.src) && !link::is_reparse_or_symlink(&e.src)
        };
        let others = || {
            journal
                .entries
                .iter()
                .filter(|(n, _)| Some(n.as_str()) != except)
        };
        let kind = self.kind;
        let desired = others()
            .filter(|(_, e)| e.src.is_dir() && trusted(e))
            .map(|(n, e)| DesiredLink {
                name: n.clone(),
                src: e.src.clone(),
                kind,
            })
            .collect();
        let missing = others()
            .filter(|(_, e)| !trusted(e))
            .map(|(n, _)| game::entry_id(n).to_owned())
            .collect();
        (desired, missing)
    }

    /// Makes every junction the journal records that this game folder lacks. A pilot of the same
    /// name already there is kept, reported as refused and dropped from the journal. The game
    /// must not be running.
    pub fn restore(&self) -> Result<SyncReport> {
        let dep = self.deployment();
        let journal = dep.load_journal()?;
        if journal.entries.is_empty() {
            return Ok(SyncReport::default());
        }
        self.take_back()?;
        let journal = dep.load_journal()?;
        let (desired, missing) = self.recorded(&journal, None);
        dep.sync_keeping_unreachable(&desired, &missing)
    }

    /// Adds or removes one junction, keeping the others this manager made.
    fn link(&self, name: &str, on: bool) -> Result<()> {
        let _ = link::child(&self.library, name)?;
        let dep = self.deployment();
        let journal: Journal = dep.load_journal()?;
        let (mut desired, missing) = self.recorded(&journal, Some(name));
        if on {
            desired.push(DesiredLink {
                name: name.into(),
                src: link::child(&self.library, name)?,
                kind: self.kind,
            });
        }
        let report = dep.sync_keeping_unreachable(&desired, &missing)?;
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
        let src = link::child(&self.in_game, name)?;
        let dst = link::child(&self.library, name)?;
        if is_junction(&src) || link::is_reparse_or_symlink(&src) {
            return Err(refuse(text::foreign_link(name)));
        }
        if !src.is_dir() {
            return Ok(());
        }
        if link::is_reparse_or_symlink(&dst) {
            return Err(link::unsafe_path(&self.library, name));
        }
        if fs::symlink_metadata(&dst).is_ok() {
            return Err(refuse(text::in_both(name)));
        }
        self.make_library()?;
        if fs::rename(&src, &dst).is_err() {
            // Another drive. The original goes only once the whole copy is there.
            link::copy_dir(&src, &dst)?;
            link::delete_path(&src)?;
        }
        Ok(())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const RECORD: &str = "ace/pilot.json";

    /// Pilots that are switched on by a copy, as on a drive without junctions.
    fn copying(root: &Path) -> Pilots {
        fs::create_dir_all(root.join("library/ace")).unwrap();
        fs::write(root.join("library/ace/ace.glb"), "model").unwrap();
        let mut pilots = Pilots::new(
            root.join("library"),
            &root.join("game"),
            root.join("journal.json"),
        );
        pilots.kind = LinkKind::Copy;
        pilots
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn state(pilots: &Pilots) -> PilotState {
        pilots.list().unwrap()[0].state
    }

    #[test]
    fn a_copied_pilot_keeps_what_the_game_wrote_when_switched_off() {
        let tmp = tempfile::tempdir().unwrap();
        let pilots = copying(tmp.path());
        pilots.set("ace", true).unwrap();
        assert_eq!(state(&pilots), PilotState::Linked);
        assert!(!link::is_reparse_or_symlink(&pilots.in_game.join("ace")));

        fs::write(pilots.in_game.join(RECORD), "{\"name\":\"GAME\"}").unwrap();
        fs::write(pilots.in_game.join("ace/portrait.png"), "face").unwrap();
        assert_eq!(state(&pilots), PilotState::Linked);
        pilots.set("ace", false).unwrap();

        assert_eq!(state(&pilots), PilotState::Off);
        assert!(!pilots.in_game.join("ace").exists());
        assert_eq!(read(pilots.library.join(RECORD)), "{\"name\":\"GAME\"}");
        assert_eq!(read(pilots.library.join("ace/portrait.png")), "face");
    }

    #[test]
    fn a_change_in_the_library_reaches_a_copied_pilot() {
        let tmp = tempfile::tempdir().unwrap();
        let pilots = copying(tmp.path());
        pilots.set("ace", true).unwrap();
        fs::write(pilots.library.join("ace/ace.glb"), "newer model").unwrap();
        pilots.set("ace", true).unwrap();
        assert_eq!(read(pilots.in_game.join("ace/ace.glb")), "newer model");
    }

    #[test]
    fn deleting_a_copied_pilot_removes_both_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let pilots = copying(tmp.path());
        pilots.set("ace", true).unwrap();
        fs::write(pilots.in_game.join(RECORD), "{}").unwrap();
        pilots.delete("ace").unwrap();
        assert!(!pilots.in_game.join("ace").exists() && !pilots.library.join("ace").exists());
        assert!(pilots.list().unwrap().is_empty());
    }

    #[test]
    fn another_model_in_the_copy_is_not_taken_into_the_library() {
        let tmp = tempfile::tempdir().unwrap();
        let pilots = copying(tmp.path());
        pilots.set("ace", true).unwrap();
        let kept = read(pilots.library.join(RECORD));
        fs::write(pilots.in_game.join("ace/ace.glb"), "someone else").unwrap();
        fs::write(pilots.in_game.join(RECORD), "{}").unwrap();
        assert!(pilots.set("ace", false).is_ok());
        assert_eq!(read(pilots.library.join("ace/ace.glb")), "model");
        assert_eq!(read(pilots.library.join(RECORD)), kept);
        assert!(pilots.in_game.join("ace/ace.glb").exists());
    }
}
