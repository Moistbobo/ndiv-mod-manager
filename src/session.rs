//! The manager's operations, shared by the window and the command line: what is read at startup,
//! and each change to the mods, profiles, pilots, user files and the game folder, with its rules.
//! Methods return what happened; the caller words it.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use crate::added::Added;
use crate::config::{self, AppPaths, Config};
use crate::deploy::{Deployment, SyncReport};
use crate::dropbox::{self, AddOutcome, Dropbox, FileState, UserFile};
use crate::equipment::{Backups, ItemRef, PendingSounds};
use crate::error::{Error, Result};
use crate::game::{self, MusicPlace};
use crate::link::LinkKind;
use crate::manifest::ModManifest;
use crate::pilots::{PilotState, Pilots};
use crate::profiles::Profiles;
use crate::requires;
use crate::store::{self, Store, StoreMod};
use crate::text;

pub struct Session {
    pub paths: AppPaths,
    pub exe_dir: PathBuf,
    pub config: Config,
    /// False when config.json is there but unreadable, so it must not be written unasked.
    pub config_read: bool,
    /// `None` when profiles.json or the old ticks could not be read: nothing is ticked, and
    /// nothing is linked or unlinked.
    pub profiles: Option<Profiles>,
    pub store: Store,
    /// `None` when added.json could not be read, so that it is not overwritten.
    pub added: Option<Added>,
}

/// What a change to several pilots or files did.
#[derive(Debug, Default)]
pub struct Outcome {
    pub done: Vec<String>,
    pub errors: Vec<Error>,
}

/// What ticking or unticking mods did.
#[derive(Debug)]
pub struct Ticked {
    /// Mods that changed because others needed them, or needed the ones unticked.
    pub also: Vec<String>,
    pub saved: Result<()>,
}

#[derive(Debug, Default)]
pub struct DeletedMods {
    /// Ids of the mods that are gone.
    pub ids: Vec<String>,
    /// Entry names kept because they could not be taken out of the game, and why.
    pub kept: Vec<(String, String)>,
    pub errors: Vec<Error>,
}

/// What putting the links into a changed game folder did.
#[derive(Debug)]
pub enum Restore {
    /// The links are already in this folder, or there is no folder to restore into.
    Settled,
    /// The game is running; these many links wait for it to close.
    Waiting {
        pilots: usize,
        files: usize,
    },
    /// Nothing could be made, because these many sources cannot be reached.
    Unreachable {
        pilots: usize,
        files: usize,
    },
    Ran(Restored),
}

#[derive(Debug, Default)]
pub struct Restored {
    pub pilots: usize,
    pub files: usize,
    /// Names already taken in the new folder.
    pub refused: Vec<String>,
    pub failed: Vec<(String, String)>,
    pub errors: Vec<Error>,
    /// Pilots and files still to restore because their sources cannot be reached.
    pub away: Option<(usize, usize)>,
}

/// The entries of these journals that the game folder lacks: those that can be made now, and
/// those whose source cannot be reached. A journal that cannot be read counts as none here, and
/// the restore reports it.
fn lacking(deps: impl Iterator<Item = Deployment>) -> (usize, usize) {
    deps.filter_map(|d| d.lacking().ok())
        .fold((0, 0), |(a, b), (there, away)| (a + there, b + away))
}

impl Session {
    /// Reads config.json, the profiles and the dates added, and finds the game folder. The
    /// errors are what could not be read; the session works without it.
    pub fn open(paths: AppPaths, exe_dir: &Path) -> (Self, Vec<String>) {
        text::set_lang(config::LanguageChoice::System.lang());
        let mut errors = Vec::new();
        let loaded = config::load::<Config>(&paths.config);
        let config_read = loaded.is_ok();
        let mut config = loaded.unwrap_or_else(|e| {
            errors.push(e.to_string());
            Config::default()
        });
        text::set_lang(config.language.lang());
        // Without config.json the old ticks are unknown, so no first profile is made from them.
        let profiles = (config_read || paths.profiles.exists())
            .then(|| Profiles::open(&paths.profiles, &config.enabled))
            .and_then(|p| p.map_err(|e| errors.push(e.to_string())).ok());
        if profiles.is_some() {
            config.enabled.clear();
        }
        // Before detection replaces `game_dir`: a config from before this was recorded made its
        // links in the folder it saved.
        if config.linked_game_dir.is_none() {
            config.linked_game_dir.clone_from(&config.game_dir);
        }
        if let Some(dir) = game::detect_game_dir(exe_dir) {
            config.game_dir = Some(dir);
        } else if config
            .game_dir
            .as_deref()
            .is_some_and(|d| !game::is_game_dir(d))
        {
            config.game_dir = None;
        }
        let added = config::load::<Added>(&paths.added)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
        // Translations and music now share one folder. Carry the old default `localizations\`
        // folder and the journal's paths over once, unless a folder of the user's own was chosen.
        if config_read && config.user_dropbox_source.is_none() {
            let old = paths.user_dropbox.with_file_name("localizations");
            match dropbox::carry_over_library(&old, &paths.user_dropbox, &paths.dropbox_journal) {
                Ok(true) => log::info!(
                    "moved {} to {}",
                    old.display(),
                    paths.user_dropbox.display()
                ),
                Ok(false) => {}
                Err(e) => errors.push(e.to_string()),
            }
        }
        let session = Self {
            store: Store::new(config.store_dir(&paths)),
            paths,
            exe_dir: exe_dir.to_path_buf(),
            config,
            config_read,
            profiles,
            added,
        };
        (session, errors)
    }

    pub fn deployment(&self) -> Option<Deployment> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Deployment::new(
            game::mods_dir(game_dir),
            &self.paths.journal,
        ))
    }

    pub fn pilots(&self) -> Option<Pilots> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Pilots::new(
            self.config.pilots_dir(&self.paths),
            game_dir,
            &self.paths.pilot_journal,
        ))
    }

    pub fn dropbox(&self) -> Option<Dropbox> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Dropbox::new(
            self.config.user_dropbox_dir(&self.paths),
            game_dir,
            &self.paths.dropbox_journal,
        ))
    }

    /// The User Dropbox's folder for `place`.
    pub fn dropbox_at(&self, place: MusicPlace) -> Option<Dropbox> {
        self.dropbox().map(|d| d.at(place))
    }

    pub fn backups(&self) -> Backups {
        Backups::new(&self.paths.edit_backups)
    }

    pub fn game_running(&self) -> bool {
        self.config.game_dir.as_deref().is_some_and(|dir| {
            game::is_running(dir, game::running_exes().iter().map(PathBuf::as_path))
        })
    }

    fn refuse_while_running(&self, why: &'static str) -> Result<()> {
        if self.game_running() {
            Err(Error::GameRunning(why))
        } else {
            Ok(())
        }
    }

    /// The mods ticked in the active profile.
    pub fn enabled(&self) -> &BTreeSet<String> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        self.profiles.as_ref().map_or(&NONE, Profiles::enabled)
    }

    pub fn save_config(&self) -> Result<()> {
        config::save(&self.paths.config, &self.config)
    }

    pub fn save_profiles(&self) -> Result<()> {
        match &self.profiles {
            Some(profiles) => config::save(&self.paths.profiles, profiles),
            None => Ok(()),
        }
    }

    pub fn save_added(&self) -> Result<()> {
        match &self.added {
            Some(added) => config::save(&self.paths.added, added),
            None => Ok(()),
        }
    }

    /// Undoes whatever a crash left half done. Each entry is the names rolled back in one of the
    /// game's folders, or why that folder could not be recovered.
    pub fn recover(&self) -> Vec<Result<Vec<String>>> {
        let pilots = self.pilots().map(|p| p.deployment());
        let folders = MusicPlace::ALL.map(|p| self.dropbox_at(p).map(|d| d.deployment()));
        [self.deployment(), pilots]
            .into_iter()
            .chain(folders)
            .flatten()
            .map(|dep| dep.load_journal().and_then(|mut j| dep.recover(&mut j)))
            .collect()
    }

    /// Puts the pilots and user files that were on into a game folder that has just changed.
    /// While the game is running, or while a source cannot be reached, the restore stays pending.
    pub fn restore_links(&mut self, running: bool) -> Restore {
        let Some(dir) = self.config.game_dir.clone() else {
            return Restore::Settled;
        };
        if !self.config_read || self.config.linked_game_dir.as_ref() == Some(&dir) {
            return Restore::Settled;
        }
        let mut report = Restored::default();
        // With nothing recorded yet, there is no earlier folder to restore from.
        if self.config.linked_game_dir.is_some() {
            let pilots = self.pilots();
            let files = MusicPlace::ALL.map(|p| self.dropbox_at(p));
            let (ready_pilots, away_pilots) = lacking(pilots.iter().map(Pilots::deployment));
            let (ready_files, away_files) =
                lacking(files.iter().flatten().map(Dropbox::deployment));
            if running {
                return Restore::Waiting {
                    pilots: ready_pilots,
                    files: ready_files,
                };
            }
            let away = away_pilots + away_files;
            // A retry with nothing new to make is left alone, as this runs on every poll.
            if away > 0 && ready_pilots + ready_files == 0 {
                return Restore::Unreachable {
                    pilots: away_pilots,
                    files: away_files,
                };
            }
            report.pilots = pilots.map_or(0, |p| report.count(p.restore()));
            for files in files.into_iter().flatten() {
                report.files += report.count(files.restore());
            }
            if away > 0 {
                report.away = Some((away_pilots, away_files));
                return Restore::Ran(report);
            }
        }
        self.config.linked_game_dir = Some(dir);
        if let Err(e) = self.save_config() {
            report.errors.push(e);
        }
        Restore::Ran(report)
    }

    /// The journal's entries that are still in the game's mods folder.
    pub fn deployed(&self) -> Result<Vec<(String, LinkKind)>> {
        let Some(dep) = self.deployment() else {
            return Ok(Vec::new());
        };
        // A presence check only: verifying a copied mod would hash it on every tick.
        Ok(dep
            .load_journal()?
            .entries
            .into_iter()
            .filter(|(n, _)| std::fs::symlink_metadata(dep.mods_dir.join(n)).is_ok())
            .map(|(n, e)| (n, e.kind))
            .collect())
    }

    /// The ids of the mods in the game's folder that the manager did not put there.
    pub fn mods_put_in_game(&self, deployed: &[(String, LinkKind)]) -> BTreeSet<String> {
        let Some(dir) = self.config.game_dir.as_deref().map(game::mods_dir) else {
            return BTreeSet::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return BTreeSet::new();
        };
        let ours: HashSet<&str> = deployed.iter().map(|(n, _)| n.as_str()).collect();
        entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !game::is_reserved_entry(&name) && !ours.contains(name.as_str())
            })
            .filter_map(|e| store::read_manifest(&e.path()).ok())
            .map(|(manifest, _)| manifest.id)
            .collect()
    }

    /// Ticks or unticks mods in the active profile. Ticking also ticks what they need, and
    /// unticking also unticks what needs them. `None` when the profiles could not be read.
    pub fn set_mods(
        &mut self,
        mods: &[StoreMod],
        deployed: &[(String, LinkKind)],
        ids: Vec<String>,
        on: bool,
    ) -> Option<Ticked> {
        let asked: BTreeSet<String> = ids.into_iter().collect();
        let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
        let mut also = if on {
            &requires::needs_of(&manifests, &asked) - &self.mods_put_in_game(deployed)
        } else {
            requires::dependents_of(&manifests, &asked)
        };
        also.retain(|id| self.enabled().contains(id) != on);
        let profiles = self.profiles.as_mut()?;
        for id in asked.iter().chain(&also) {
            profiles.set(id, on);
        }
        Some(Ticked {
            also: also.into_iter().collect(),
            saved: self.save_profiles(),
        })
    }

    /// Links the ticked mods into the game and unlinks the rest.
    pub fn sync(&self, mods: &[StoreMod]) -> Result<SyncReport> {
        let dep = self.deployment().ok_or(Error::GameNotFound)?;
        if self.profiles.is_none() {
            return Err(Error::ProfilesUnread);
        }
        dep.sync_enabled(mods, self.enabled())
    }

    pub fn refuse_launch_while_running(&self) -> Result<()> {
        self.refuse_while_running(text::running_no_launch())
    }

    pub fn delete_mods(&mut self, targets: &[StoreMod]) -> Result<DeletedMods> {
        self.refuse_while_running(text::close_before_delete())?;
        let mut report = DeletedMods::default();
        // Out of the game first: a hard link or a copy would outlive the mod.
        let mut kept = BTreeSet::new();
        if let Some(dep) = self.deployment() {
            let names = targets.iter().map(StoreMod::entry_name).collect();
            let unlinked = dep.unlink(&names)?;
            for (name, why) in unlinked.refused.into_iter().chain(unlinked.failed) {
                kept.insert(name.clone());
                report.kept.push((name, why));
            }
        }
        for m in targets.iter().filter(|m| !kept.contains(&m.entry_name())) {
            if let Err(e) = self.store.delete(m) {
                report.errors.push(e);
                continue;
            }
            let id = &m.manifest.id;
            log::info!("deleted {}", m.path.display());
            if let Some(profiles) = &mut self.profiles {
                profiles.forget_mod(id);
            }
            if let Some(added) = &mut self.added {
                added.mods.remove(id);
            }
            report.ids.push(id.clone());
        }
        report.errors.extend(self.save_profiles().err());
        report.errors.extend(self.save_added().err());
        Ok(report)
    }

    /// Switches on or off those of `names` that are not already there.
    pub fn set_pilots(&self, names: &[String], on: bool) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_pilots())?;
        let pilots = self.pilots().ok_or(Error::GameNotFound)?;
        let mut outcome = Outcome::default();
        // Switching on a pilot the game added would fail, so only the others are touched.
        for pilot in pilots.list()? {
            if (pilot.state != PilotState::Off) == on || !names.contains(&pilot.name) {
                continue;
            }
            match pilots.set(&pilot.name, on) {
                Ok(()) => outcome.done.push(pilot.name),
                Err(e) => outcome.errors.push(e),
            }
        }
        Ok(outcome)
    }

    /// `done` holds the names of the deleted pilots.
    pub fn delete_pilots(&mut self, names: &[String]) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_delete())?;
        let pilots = self.pilots().ok_or(Error::GameNotFound)?;
        let mut outcome = Outcome::default();
        for name in names {
            if let Err(e) = pilots.delete(name) {
                outcome.errors.push(e);
                continue;
            }
            log::info!("deleted pilot {name}");
            if let Some(added) = &mut self.added {
                added.pilots.remove(&name.to_lowercase());
            }
            outcome.done.push(name.clone());
        }
        outcome.errors.extend(self.save_added().err());
        Ok(outcome)
    }

    pub fn set_background(&self, pilot: &str, background: &str) -> Result<()> {
        self.refuse_while_running(text::close_before_background())?;
        let pilots = self.pilots().ok_or(Error::GameNotFound)?;
        pilots.set_background(pilot, background)
    }

    /// Switches on or off those of `files` that are not already there.
    pub fn set_user_files(&self, files: &[UserFile], on: bool) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_user_files())?;
        let mut outcome = Outcome::default();
        for file in files.iter().filter(|f| (f.state != FileState::Off) != on) {
            let dropbox = self.dropbox_at(file.place).ok_or(Error::GameNotFound)?;
            match dropbox.set(&file.name, on) {
                Ok(()) => outcome.done.push(file.name.clone()),
                Err(e) => outcome.errors.push(e),
            }
        }
        Ok(outcome)
    }

    /// Moves songs to the folder the game plays at `place`. `done` holds their names.
    pub fn move_music(&mut self, songs: &[UserFile], place: MusicPlace) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_user_files())?;
        let mut outcome = Outcome::default();
        for song in songs.iter().filter(|s| s.place != place) {
            let (Some(from), Some(to)) = (self.dropbox_at(song.place), self.dropbox_at(place))
            else {
                return Err(Error::GameNotFound);
            };
            if let Err(e) = from.move_song(&song.name, &to) {
                outcome.errors.push(e);
                continue;
            }
            outcome.done.push(song.name.clone());
            let mut moved = song.clone();
            moved.place = place;
            if let Some(added) = &mut self.added
                && let Some(date) = added.music.remove(&song.key())
            {
                added.music.insert(moved.key(), date);
            }
        }
        if !outcome.done.is_empty() {
            outcome.errors.extend(self.save_added().err());
        }
        Ok(outcome)
    }

    /// `done` holds the keys of the deleted files.
    pub fn delete_user_files(&mut self, files: &[UserFile]) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_delete())?;
        let mut outcome = Outcome::default();
        for file in files {
            let dropbox = self.dropbox_at(file.place).ok_or(Error::GameNotFound)?;
            if let Err(e) = dropbox.delete(&file.name) {
                outcome.errors.push(e);
                continue;
            }
            log::info!("deleted user file {}", file.name);
            let key = file.key();
            if let Some(added) = &mut self.added {
                added.music.remove(&key);
                added.localizations.remove(&key);
            }
            outcome.done.push(key);
        }
        outcome.errors.extend(self.save_added().err());
        Ok(outcome)
    }

    /// Copies a translation or song into the User Dropbox folder. `listed` is the songs already
    /// there, which decide where an update goes.
    pub fn add_user_file(
        &self,
        listed: &[UserFile],
        path: &Path,
    ) -> Result<(MusicPlace, AddOutcome)> {
        let place = dropbox::place_for_drop(listed, path);
        let files = self.dropbox_at(place).ok_or(Error::GameNotFound)?;
        let outcome = files.add_for_drop(path, self.game_running())?;
        Ok((place, outcome))
    }

    /// Writes an item file, as `(bytes it was read as, new bytes, sounds to add)`, and the mod's
    /// author.
    pub fn write_item(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        file: Option<(&[u8], &[u8], &PendingSounds)>,
        author: Option<&str>,
    ) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        if let Some((opened, new, sounds)) = file {
            self.backups().save(m, item, opened, new, sounds)?;
        }
        if let Some(author) = author {
            self.backups().set_author(m, author.trim())?;
        }
        Ok(())
    }
}

impl Restored {
    /// Keeps what one restore could not do, and counts what it did.
    fn count(&mut self, report: Result<SyncReport>) -> usize {
        match report {
            Ok(report) => {
                let failed = &report.apply.failed;
                let made = report
                    .created()
                    .iter()
                    .filter(|n| !failed.iter().any(|(f, _)| f == *n))
                    .count();
                self.refused
                    .extend(report.apply.refused.into_iter().map(|(name, _)| name));
                self.failed.extend(report.apply.failed);
                made
            }
            Err(e) => {
                self.errors.push(e);
                0
            }
        }
    }
}
