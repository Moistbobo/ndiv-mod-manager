//! Localizations: the user's `.po` translations, each switched on or off in the game.
//!
//! The game lists the `.po` files in `user-dropbox/` under its language setting. One switched on
//! here is a hard link from there to the file in the library, or a copy when the game is on another
//! drive, made and removed by `Deployment` like a zipped mod. The folder also holds the player's
//! own music, so nothing in it is touched unless the journal says it is ours or the player asks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::deploy::{Deployment, DesiredLink, Journal};
use crate::error::{Error, Result};
use crate::game;
use crate::link::{self, LinkKind};
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalizationState {
    /// Only in the library.
    Off,
    /// The game has our link to the library file.
    Linked,
    /// The game has a file we did not put there.
    InGame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Localization {
    /// File name, which is how the game and the journal refer to it.
    pub name: String,
    /// The `Language` header, such as `zh_CN`; empty when the file doesn't say.
    pub language: String,
    pub state: LocalizationState,
    /// The library file, or the game's own file when `InGame`.
    pub path: PathBuf,
}

pub struct Localizations {
    library: PathBuf,
    /// The game's `user-dropbox/`.
    in_game: PathBuf,
    journal: PathBuf,
}

fn refuse(message: impl Into<String>) -> Error {
    Error::Localization(message.into())
}

pub fn is_translation(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(game::TRANSLATION_EXTENSION))
}

/// The `.po` files directly in `dir`, or none when it doesn't exist yet.
fn translations(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let path = entry.map_err(Error::io(dir))?.path();
        if path.is_file() && is_translation(&path) {
            found.push(path);
        }
    }
    Ok(found)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The `Language` line of the header, which sits at the very top of a `.po` file.
fn language_of(path: &Path) -> String {
    let mut head = Vec::new();
    let read = fs::File::open(path).and_then(|f| f.take(4096).read_to_end(&mut head));
    if read.is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&head)
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"Language:"))
        .map(|v| {
            v.trim_end_matches('"')
                .trim_end_matches("\\n")
                .trim()
                .to_owned()
        })
        .unwrap_or_default()
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    Ok(fs::read(a).map_err(Error::io(a))? == fs::read(b).map_err(Error::io(b))?)
}

impl Localizations {
    pub fn new(library: impl Into<PathBuf>, game_dir: &Path, journal: impl Into<PathBuf>) -> Self {
        Self {
            library: library.into(),
            in_game: game::translations_dir(game_dir),
            journal: journal.into(),
        }
    }

    pub fn deployment(&self) -> Deployment {
        Deployment::new(&self.in_game, &self.journal)
    }

    /// Whether the game's `name` is the link or copy the journal says we made.
    fn is_ours(&self, journal: &Journal, name: &str) -> bool {
        journal.entries.get(name).is_some_and(|e| {
            e.identity
                .as_ref()
                .is_some_and(|id| link::verify(e.kind, id, &self.in_game.join(name)))
        })
    }

    /// Every translation in the game or the library, by file name.
    pub fn list(&self) -> Result<Vec<Localization>> {
        let journal = self.deployment().load_journal()?;
        // Keyed by lower case name: Windows file names are case-insensitive.
        let mut found = BTreeMap::<String, Localization>::new();
        let mut add = |name: String, state, path: PathBuf| {
            found
                .entry(name.to_lowercase())
                .or_insert_with(|| Localization {
                    name,
                    language: language_of(&path),
                    state,
                    path,
                });
        };
        for path in translations(&self.in_game)? {
            let name = file_name(&path);
            match journal.entries.get(&name) {
                // Without the library file, the game's is the only one left.
                Some(entry) if entry.src.is_file() && self.is_ours(&journal, &name) => {
                    add(name, LocalizationState::Linked, entry.src.clone());
                }
                _ => add(name, LocalizationState::InGame, path),
            }
        }
        for path in translations(&self.library)? {
            add(file_name(&path), LocalizationState::Off, path);
        }
        Ok(found.into_values().collect())
    }

    /// Switches a translation on or off in the game. The game must not be running.
    pub fn set(&self, name: &str, on: bool) -> Result<()> {
        if on {
            if !self.library.join(name).is_file() {
                // Already in the game, and not from here.
                return Ok(());
            }
            return self.link(name, true);
        }
        let journal = self.deployment().load_journal()?;
        if self.library.join(name).is_file() && self.is_ours(&journal, name) {
            return self.link(name, false);
        }
        self.move_to_library(name)
    }

    /// Copies a file into the library. A file of the same name is replaced, which is how a newer
    /// translation is installed. Returns the name and whether one was there.
    pub fn add(&self, file: &Path) -> Result<(String, bool)> {
        if !file.is_file() || !is_translation(file) {
            return Err(refuse(text::not_a_po(&file.display())));
        }
        let name = file_name(file);
        let dst = self.library.join(&name);
        let existed = dst.is_file();
        if existed && same_contents(file, &dst)? {
            return Ok((name, true));
        }
        fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
        // Through a rename, so the game's hard link keeps the old text until it is relinked.
        let tmp = dst.with_extension("po.tmp");
        fs::copy(file, &tmp).map_err(Error::io(&tmp))?;
        fs::rename(&tmp, &dst).map_err(Error::io(&dst))?;
        Ok((name, existed))
    }

    /// Relinks what is switched on, after a library file changed.
    pub fn sync(&self) -> Result<()> {
        self.apply(None)
    }

    /// What `delete` removes: the library file, and the game's file when it isn't our link to it.
    pub fn files(&self, name: &str) -> Result<Vec<PathBuf>> {
        let journal = self.deployment().load_journal()?;
        let library = self.library.join(name);
        let game = self.in_game.join(name);
        let linked = library.is_file() && self.is_ours(&journal, name);
        Ok([
            (library.is_file(), library),
            (game.is_file() && !linked, game),
        ]
        .into_iter()
        .filter_map(|(there, path)| there.then_some(path))
        .collect())
    }

    /// Takes a translation out of the game and deletes it for good. The game must not be running.
    pub fn delete(&self, name: &str) -> Result<()> {
        let files = self.files(name)?;
        let dep = self.deployment();
        if self.is_ours(&dep.load_journal()?, name) && !files.contains(&self.in_game.join(name)) {
            let report = dep.unlink(&BTreeSet::from([name.to_owned()]))?;
            if let Some((n, why)) = report.refused.iter().chain(&report.failed).next() {
                return Err(refuse(format!("{n}: {why}")));
            }
        }
        files.iter().try_for_each(|p| link::delete_path(p))
    }

    fn link(&self, name: &str, on: bool) -> Result<()> {
        self.apply(Some((name, on)))
    }

    /// Brings the game's folder to the files already linked, plus or minus `change`.
    fn apply(&self, change: Option<(&str, bool)>) -> Result<()> {
        let dep = self.deployment();
        let journal = dep.load_journal()?;
        let changed = change.map(|(name, _)| name);
        let desired_link = |name: &str, src: PathBuf| DesiredLink {
            name: name.to_owned(),
            kind: LinkKind::choose(false, link::same_volume(&src, &self.in_game)),
            src,
        };
        let mut desired: Vec<DesiredLink> = journal
            .entries
            .iter()
            .filter(|(n, e)| Some(n.as_str()) != changed && e.src.is_file())
            .filter(|(n, _)| self.is_ours(&journal, n))
            .map(|(n, e)| desired_link(n, e.src.clone()))
            .collect();
        if let Some((name, true)) = change {
            desired.push(desired_link(name, self.library.join(name)));
        }
        // A link whose library file is gone is the last copy of it: leave it where it is.
        let orphaned: BTreeSet<String> = journal
            .entries
            .iter()
            .filter(|(n, e)| Some(n.as_str()) != changed && !e.src.is_file())
            .map(|(n, _)| game::entry_id(n).to_owned())
            .collect();
        fs::create_dir_all(&self.in_game).map_err(Error::io(&self.in_game))?;
        let report = dep.sync(&desired, &orphaned)?;
        match report
            .apply
            .refused
            .iter()
            .chain(&report.apply.failed)
            .find(|(n, _)| Some(n.as_str()) == changed)
        {
            Some((n, why)) => Err(refuse(format!("{n}: {why}"))),
            None => Ok(()),
        }
    }

    /// Switching off a file we did not put in the game: it is moved to the library, never deleted.
    fn move_to_library(&self, name: &str) -> Result<()> {
        let src = self.in_game.join(name);
        if !src.is_file() {
            return Ok(());
        }
        let dst = self.library.join(name);
        if dst.is_file() {
            if !same_contents(&src, &dst)? {
                return Err(refuse(text::translation_in_both(name)));
            }
        } else {
            fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
            fs::copy(&src, &dst).map_err(Error::io(&dst))?;
        }
        fs::remove_file(&src).map_err(Error::io(&src))
    }
}
