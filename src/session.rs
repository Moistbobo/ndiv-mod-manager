//! The manager's operations, shared by the window and the command line: what is read at startup,
//! and each change to the mods, profiles, pilots, user files and the game folder, with its rules.
//! Methods return what happened; the caller words it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write as _;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::added::Added;
use crate::agent;
use crate::collection;
use crate::config::{self, AppPaths, Config};
use crate::deploy::{Deployment, Journal, SyncReport};
use crate::dropbox::{self, AddOutcome, Dropbox, FileKind, FileState, UserFile};
use crate::equipment::{self, Locks};
use crate::equipment::{Backups, ItemRef, PendingFiles};
use crate::error::{Error, Result};
use crate::folders::Folders;
use crate::game::{self, MusicPlace};
use crate::link::{self, LinkKind, Progress};
use crate::manifest::ManifestEdit;
use crate::manifest::ModManifest;
use crate::override_cfg;
use crate::package;
use crate::pilot_style::Edits;
use crate::pilots::{PilotState, Pilots};
use crate::profiles::Profiles;
use crate::requires::{self, Refusal};
use crate::script_mod::live::{self, Active, Blocks, Live, Overridden, Trouble};
use crate::script_mod::{self, Library, ScriptMod, Staged};
use crate::store::{self, Scan, Store, StoreMod};
use crate::text;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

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
    /// `None` when folders.json could not be read, so that it is not overwritten.
    pub folders: Option<Folders>,
    /// `None` when pilot_folders.json could not be read, so that it is not overwritten.
    pub pilot_folders: Option<Folders>,
    /// The state files as this session last read or wrote them.
    seen: Snapshot,
    /// Set when `lock` found that someone else had written, until the caller takes it.
    reloaded: bool,
    /// The only game folder changes may be made for, when the command line is held to one.
    pinned_game_dir: Option<PathBuf>,
}

/// The files another manager process can change under this one: config, profiles and dates
/// added, then the four journals, the record of `override.cfg` and the folders.
type Snapshot = [Option<Vec<u8>>; 10];

fn snapshot(paths: &AppPaths) -> Snapshot {
    [
        &paths.config,
        &paths.profiles,
        &paths.added,
        &paths.journal,
        &paths.pilot_journal,
        &paths.dropbox_journal,
        &paths.script_journal,
        &paths.script_blocks,
        &paths.folders,
        &paths.pilot_folders,
    ]
    .map(|path| std::fs::read(path).ok())
}

/// The one lock every change takes, so the window and the command line never write over each
/// other. Waits up to `wait` for another to let go, and is released when the file is dropped.
fn lock_file(paths: &AppPaths, wait: Duration) -> Result<File> {
    let path = paths.config.with_file_name(LOCK_FILE);
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(Error::io(&path))?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(TryLockError::WouldBlock) => return Err(Error::Busy),
            Err(TryLockError::Error(e)) => return Err(Error::io(&path)(e)),
        }
    }
}

/// What a new file of manual overrides says. In English, like the game's own settings files.
const OVERRIDES_START: &str = "\
; My overrides for {game}\r
;\r
; Settings here win over your mods with code and over the lines you put in override.cfg.\r
; The manager adds them to override.cfg at Launch. Delete a line to undo it.\r
; Use the format of override.cfg, with each setting on one line:\r
;\r
; [display]\r
; window/vsync/vsync_mode=0\r
\r
";

pub(crate) const LOCK_FILE: &str = "ndiv_mod_manager.lock";
/// Long enough for another's change to finish, and short enough that a stuck one does not hang.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// A session holding the lock, with the state as it is on disk now. Everything that writes is
/// here, so nothing can be changed without the lock.
pub struct Locked<'a> {
    session: &'a mut Session,
    lock: Option<File>,
}

/// The lock of a `Locked` whose change goes on elsewhere. Dropping it releases it.
pub struct Lock(Option<File>);

impl Locked<'_> {
    /// Keeps the lock for a change made on another thread. `Session::take_back` ends it.
    pub fn hand_over(mut self) -> Lock {
        Lock(self.lock.take())
    }
}

impl Deref for Locked<'_> {
    type Target = Session;

    fn deref(&self) -> &Session {
        self.session
    }
}

impl DerefMut for Locked<'_> {
    fn deref_mut(&mut self) -> &mut Session {
        self.session
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // What was written under the lock is ours, not a change to read back.
        self.session.seen = snapshot(&self.session.paths);
    }
}

/// Keeps the folder found beside the exe, or drops a saved one that is no longer the game's.
fn settle_game_dir(config: &mut Config, exe_dir: &Path) {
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
}

/// What a change to several pilots or files did.
#[derive(Debug, Default)]
pub struct Outcome {
    pub done: Vec<String>,
    pub errors: Vec<Error>,
}

/// One name `override.cfg` loads scripts under, as the files are now.
#[derive(Debug)]
pub struct ScriptStatus {
    pub entry: override_cfg::Entry,
    /// `None` when the files cannot be fingerprinted.
    pub print: Option<override_cfg::Fingerprint>,
    /// The fingerprint the player last allowed.
    pub allowed: Option<String>,
}

/// The script mods in the library, and what could not be read.
#[derive(Debug, Default)]
pub struct ScriptMods {
    pub mods: Vec<ScriptMod>,
    pub problems: Vec<String>,
}

#[derive(Debug)]
pub struct AddedScriptMod {
    pub added: ScriptMod,
    /// The ordinary mods that came with it and were not there yet. What failed is an error.
    pub bundled: Vec<Result<StoreMod>>,
    /// Whether the versions they are to use could be saved.
    pub saved: Result<()>,
}

/// What ticking or unticking mods did.
#[derive(Debug)]
pub struct Ticked {
    /// Mods that changed because others needed them, or needed the ones unticked.
    pub also: Vec<String>,
    pub saved: Result<()>,
}

#[derive(Debug)]
pub struct AddedMod {
    pub added: StoreMod,
    /// Whether the version it is to use could be saved.
    pub saved: Result<()>,
}

#[derive(Debug)]
pub struct AddedMods {
    /// One for each source, in order.
    pub results: Vec<Result<StoreMod>>,
    /// Whether the versions they are to use could be saved.
    pub saved: Result<()>,
}

#[derive(Debug, Default)]
pub struct DeletedMods {
    /// Ids of the mods that are gone.
    pub ids: Vec<String>,
    /// Deleted versions of mods that still have another.
    pub versions: Vec<ModManifest>,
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
    /// Pilots and files dropped because they were renamed or deleted.
    pub gone: Vec<String>,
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
        let lock = lock_file(&paths, LOCK_WAIT)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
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
        settle_game_dir(&mut config, exe_dir);
        let added = config::load::<Added>(&paths.added)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
        let folders = config::load::<Folders>(&paths.folders)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
        let pilot_folders = config::load::<Folders>(&paths.pilot_folders)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
        // Translations and music now share one folder. Carry the old default `localizations\`
        // folder and the journal's paths over once, unless a folder of the user's own was chosen.
        if lock.is_some() && config_read && config.user_dropbox_source.is_none() {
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
        let seen = snapshot(&paths);
        drop(lock);
        let session = Self {
            seen,
            reloaded: false,
            pinned_game_dir: None,
            store: Store::new(config.store_dir(&paths)),
            paths,
            exe_dir: exe_dir.to_path_buf(),
            config,
            config_read,
            profiles,
            added,
            folders,
            pilot_folders,
        };
        (session, errors)
    }

    /// Takes the lock and reads whatever another process has written since this session last
    /// did. A file that can no longer be read refuses the change rather than be written over.
    pub fn lock(&mut self) -> Result<Locked<'_>> {
        let file = lock_file(&self.paths, LOCK_WAIT)?;
        let now = snapshot(&self.paths);
        if now != self.seen {
            if now[0] != self.seen[0] {
                let mut config = config::load::<Config>(&self.paths.config)?;
                if self.profiles.is_some() {
                    config.enabled.clear();
                }
                settle_game_dir(&mut config, &self.exe_dir);
                self.store = Store::new(config.store_dir(&self.paths));
                self.config = config;
                self.config_read = true;
            }
            if now[1] != self.seen[1] {
                self.profiles = Some(Profiles::open(&self.paths.profiles, &self.config.enabled)?);
            }
            if now[2] != self.seen[2] {
                self.added = Some(config::load::<Added>(&self.paths.added)?);
            }
            if now[8] != self.seen[8] {
                self.folders = Some(config::load::<Folders>(&self.paths.folders)?);
            }
            if now[9] != self.seen[9] {
                self.pilot_folders = Some(config::load::<Folders>(&self.paths.pilot_folders)?);
            }
            self.seen = now;
            self.reloaded = true;
        }
        // After reading, so that a config changed since the check cannot move the target.
        if let Some(pin) = &self.pinned_game_dir
            && !self
                .config
                .game_dir
                .as_deref()
                .is_some_and(|dir| agent::same_folder(dir, pin))
        {
            return Err(Error::AgentAccessOff);
        }
        Ok(Locked {
            session: self,
            lock: Some(file),
        })
    }

    /// The lock again, after a change made with `Locked::hand_over`. What that wrote is ours.
    pub fn take_back(&mut self, lock: Lock) -> Locked<'_> {
        Locked {
            session: self,
            lock: lock.0,
        }
    }

    /// Refuses any further change once the game folder is not this one.
    pub fn pin_game_dir(&mut self, dir: PathBuf) {
        self.pinned_game_dir = Some(dir);
    }

    pub fn changed_on_disk(&self) -> bool {
        snapshot(&self.paths) != self.seen
    }

    /// Whether `lock` has read someone else's changes since this was last asked.
    pub fn take_reloaded(&mut self) -> bool {
        std::mem::take(&mut self.reloaded)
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

    /// The decals of the User Dropbox.
    pub fn decals(&self) -> Option<Dropbox> {
        Some(Dropbox::decals(
            &self.config.user_dropbox_dir(&self.paths),
            self.config.game_dir.as_deref()?,
            &self.paths.dropbox_journal,
        ))
    }

    /// Where a file of this kind lives. `place` only matters for music.
    pub fn shelf(&self, kind: FileKind, place: MusicPlace) -> Option<Dropbox> {
        match kind {
            FileKind::Decal => self.decals(),
            FileKind::Translation | FileKind::Music => self.dropbox_at(place),
        }
    }

    /// Every folder of user files: one for each `MusicPlace`, and the decals.
    pub fn shelves(&self) -> impl Iterator<Item = Dropbox> {
        MusicPlace::ALL
            .into_iter()
            .filter_map(|p| self.dropbox_at(p))
            .chain(self.decals())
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

    /// The mods folder as it is now, with the versions the player chose in use.
    pub fn scan(&self) -> Result<Scan> {
        let mut scan = self.store.scan()?;
        scan.choose(&self.config.mod_versions);
        Ok(scan)
    }

    /// The mods ticked in the active profile.
    pub fn enabled(&self) -> &BTreeSet<String> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        self.profiles.as_ref().map_or(&NONE, Profiles::enabled)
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

    /// Mod ids in the order the game loads them, as far as its MODS list has them.
    pub fn load_order(&self, mods: &[StoreMod]) -> Vec<String> {
        let listed = game::mods_list_order(&game::settings_text());
        let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
        requires::load_order(&manifests, &listed)
    }

    /// The ticked mods the game will skip, with the mods they need that won't load.
    pub fn unmet(
        &self,
        mods: &[StoreMod],
        deployed: &[(String, LinkKind)],
    ) -> BTreeMap<String, Vec<String>> {
        // Read here because the game folder may have just changed.
        let installed = self
            .config
            .game_dir
            .as_deref()
            .and_then(game::installed_version);
        if installed.is_some_and(|v| game::is_older(&v, game::REQUIRES_SINCE)) {
            return BTreeMap::new();
        }
        let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
        requires::unmet(&manifests, self.enabled(), &self.mods_put_in_game(deployed))
    }

    /// The ids of the mods in the game's folder that the manager did not put there.
    pub fn mods_put_in_game(&self, deployed: &[(String, LinkKind)]) -> BTreeSet<String> {
        self.mods_added_by_hand(deployed)
            .into_iter()
            .map(|m| m.id)
            .collect()
    }

    /// The mods in the game's folder that the manager did not put there.
    pub fn mods_added_by_hand(&self, deployed: &[(String, LinkKind)]) -> Vec<ModManifest> {
        let Some(dir) = self.config.game_dir.as_deref().map(game::mods_dir) else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let ours: HashSet<&str> = deployed.iter().map(|(n, _)| n.as_str()).collect();
        entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !game::is_reserved_entry(&name) && !ours.contains(name.as_str())
            })
            .filter_map(|e| store::read_manifest(&e.path()).ok())
            .map(|(manifest, _)| manifest)
            .collect()
    }

    /// `override.cfg` beside the game, and the scripts it loads that are not a script mod's of the
    /// manager. A missing file is an empty list.
    pub fn scripts(&self) -> std::io::Result<(Vec<u8>, Vec<ScriptStatus>)> {
        let game_dir = self.config.game_dir.as_deref();
        let Some(game_dir) = game_dir.filter(|dir| game::is_game_dir(dir)) else {
            return Ok(Default::default());
        };
        let bytes = match override_cfg::read(game_dir) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
            Err(e) => return Err(e),
        };
        let players = self.players_override(&bytes);
        let settings = game::settings_file();
        let user_dir = settings.as_deref().and_then(Path::parent);
        let allowed = self.config.script_hashes.get(game_dir);
        let mut prints = override_cfg::Fingerprinter::new(game_dir, user_dir);
        let known = self.config.scripts_off.get(game_dir);
        let lost = known.map_or_else(Vec::new, |k| override_cfg::lost_entries(&players, k));
        let in_file = override_cfg::entries(&players);
        let first_lost = in_file.len();
        let found = in_file
            .into_iter()
            .chain(lost)
            .map(|entry| ScriptStatus {
                print: prints.of(&entry.targets),
                allowed: allowed.and_then(|a| a.get(&entry.name)).cloned(),
                entry,
            })
            .enumerate()
            // A script that is in neither the file nor its folder was uninstalled.
            .filter(|(i, s)| *i < first_lost || s.print.as_ref().is_none_or(|p| !p.missing))
            .map(|(_, script)| script)
            .collect();
        Ok((bytes, found))
    }

    pub fn script_library(&self) -> Library {
        Library::new(&self.paths.script_mods)
    }

    pub fn script_mods(&self) -> Result<ScriptMods> {
        let (mods, problems) = self.script_library().scan()?;
        Ok(ScriptMods { mods, problems })
    }

    /// Script mods need junctions in the game and hard links in the library, so neither drive may
    /// be one without them, such as an exFAT drive.
    pub fn script_mods_supported(&self) -> bool {
        // A folder that isn't there yet can't be asked, and the one above it is on the same drive.
        let links = |dir: &Path| {
            let there = dir.ancestors().find(|d| d.is_dir());
            there.is_none_or(|d| link::holds_links(false, d))
        };
        self.config.game_dir.as_deref().is_none_or(links) && links(&self.paths.script_mods)
    }

    /// The script mods that are on in the active profile, where the last wins a clash, and the ids
    /// of those that are not in the library. None is on where script mods are not supported.
    pub fn active_scripts<'a>(&'a self, mods: &'a [ScriptMod]) -> (Vec<Active<'a>>, Vec<&'a str>) {
        let on = self.profiles.as_ref().map_or(&[][..], Profiles::scripts);
        let on = if self.script_mods_supported() {
            on
        } else {
            &[]
        };
        let mut active = Vec::new();
        let mut gone = Vec::new();
        for id in on {
            match mods.iter().find(|m| m.id == *id) {
                Some(m) => {
                    let version = m.in_use(&self.config.script_versions);
                    if !version.record.unaccepted {
                        active.push(Active { id, version });
                    }
                }
                None => gone.push(id.as_str()),
            }
        }
        (active, gone)
    }

    pub(crate) fn live<'a>(&'a self, game_dir: &'a Path, manual: &'a Path) -> Live<'a> {
        Live {
            library: &self.paths.script_mods,
            game_dir,
            journal: &self.paths.script_journal,
            blocks: &self.paths.script_blocks,
            manual,
        }
    }

    /// Where the player's manual overrides for this game folder are kept. The name says which
    /// folder it is for, and ends in `.txt` so that it opens in a text editor.
    pub(crate) fn overrides_file(&self, game_dir: &Path) -> PathBuf {
        let name = game_dir.file_name().unwrap_or_default().to_string_lossy();
        let name: String = name.chars().take(40).collect();
        let hash = Sha256::digest(agent::folder_key(game_dir));
        let hash: String = hash[..8].iter().map(|b| format!("{b:02x}")).collect();
        self.paths.overrides.join(format!("{name}-{hash}.txt"))
    }

    /// Where the player's own settings win over those of the script mods that are `active`, going
    /// by the files as they are now.
    pub fn overridden(&self, active: &[Active]) -> Vec<Overridden> {
        let Some(game_dir) = &self.config.game_dir else {
            return Vec::new();
        };
        if active.is_empty() {
            return Vec::new();
        }
        let players = match override_cfg::read(game_dir) {
            Ok(bytes) => self.players_override(&bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(_) => return Vec::new(),
        };
        // A file that can't be used has no say at launch either, where the player is told.
        let manual = live::read_manual(&self.overrides_file(game_dir)).unwrap_or_default();
        live::overridden(active, &players, &manual.settings)
    }

    /// `override.cfg` as read from the game folder, without what the manager put in it for script
    /// mods.
    pub fn players_override(&self, bytes: &[u8]) -> Vec<u8> {
        let Some(game_dir) = &self.config.game_dir else {
            return bytes.to_vec();
        };
        let blocks = config::load::<Blocks>(&self.paths.script_blocks).unwrap_or_else(|e| {
            log::warn!("script mods: {e}");
            Blocks::default()
        });
        blocks.players_part(game_dir, bytes)
    }

    pub fn refuse_launch_while_running(&self) -> Result<()> {
        self.refuse_while_running(text::running_no_launch())
    }
}

impl Locked<'_> {
    pub fn save_config(&self) -> Result<()> {
        config::save(&self.paths.config, &self.config)
    }

    /// The file of manual overrides for the current game folder, made if it is not there.
    pub fn make_overrides_file(&self) -> Result<PathBuf> {
        let game_dir = self.config.game_dir.as_deref().ok_or(Error::GameNotFound)?;
        let path = self.overrides_file(game_dir);
        std::fs::create_dir_all(&self.paths.overrides).map_err(Error::io(&self.paths.overrides))?;
        match File::create_new(&path) {
            Ok(mut file) => {
                let start = OVERRIDES_START.replace("{game}", &game_dir.display().to_string());
                file.write_all(start.as_bytes()).map_err(Error::io(&path))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::io(&path)(e)),
        }
        Ok(path)
    }

    /// Switches an `override.cfg` script on or off, if the file still holds `seen`.
    pub fn switch_script(&self, seen: &[u8], name: &str, on: bool) -> Result<()> {
        self.refuse_while_running(text::running_no_script_change())?;
        let game_dir = self.config.game_dir.as_deref().ok_or(Error::GameNotFound)?;
        let known = self.config.scripts_off.get(game_dir);
        let manual = self.overrides_file(game_dir);
        self.live(game_dir, &manual).edit_players(seen, |players| {
            let players = match known.and_then(|k| k.get(name)) {
                Some(lines) if on => override_cfg::restored(players, name, lines),
                _ => players.to_vec(),
            };
            override_cfg::switched(&players, name, on)
        })
    }

    /// Puts the script mods that are on and the manual overrides into the game, and takes out the
    /// rest. Does nothing for a player who has none.
    pub fn sync_scripts(&self) -> Result<live::Report> {
        let game_dir = self.config.game_dir.as_deref().ok_or(Error::GameNotFound)?;
        let on = self.profiles.as_ref().ok_or(Error::ProfilesUnread)?;
        let paths = &self.paths;
        let manual = self.overrides_file(game_dir);
        let used = [
            &paths.script_mods,
            &paths.script_journal,
            &paths.script_blocks,
            &manual,
        ];
        if on.scripts().is_empty() && used.iter().all(|path| !path.exists()) {
            return Ok(live::Report::default());
        }
        self.refuse_while_running(text::running_no_script_change())?;
        // Before the versions change hands, so that what the game wrote goes along.
        live::collect(&paths.script_mods)?;
        let found = self.script_mods()?;
        for m in &found.mods {
            live::carry_added(m, m.in_use(&self.config.script_versions))?;
        }
        let (active, gone) = self.active_scripts(&found.mods);
        let mut report = self.live(game_dir, &manual).sync(&active)?;
        let gone = gone
            .into_iter()
            .map(|id| Trouble::Gone { id: id.to_owned() });
        report.troubles.splice(..0, gone);
        Ok(report)
    }

    /// Turns a script mod on or off in the active profile. Turning it on also ticks the ordinary
    /// mods that came with it; turning it off leaves them. The game gets it at the next sync.
    pub fn set_script_mod(&mut self, id: &str, on: bool) -> Result<Ticked> {
        if on && !self.script_mods_supported() {
            return Err(Error::ScriptModsUnsupported);
        }
        let found = self.script_mods()?;
        let known = found.mods.iter().find(|m| m.id == id);
        let bundled: Vec<String> = known
            .filter(|_| on)
            .map(|m| m.in_use(&self.config.script_versions))
            .map(|v| v.record.bundled.keys().cloned().collect())
            .unwrap_or_default();
        let profiles = self.profiles.as_mut().ok_or(Error::ProfilesUnread)?;
        profiles.set_script(id, on);
        let mods = self.scan()?.mods;
        let there = |id: &String| mods.iter().any(|m| m.manifest.id == *id);
        let bundled: Vec<String> = bundled.into_iter().filter(there).collect();
        let deployed = self.deployed()?;
        self.set_mods(&mods, &deployed, bundled, true)
            .ok_or(Error::ProfilesUnread)
    }

    /// Moves a script mod up or down among those that are on in the active profile. The game gets
    /// it at the next sync.
    pub fn move_script_mod(&mut self, id: &str, up: bool) -> Result<()> {
        let found = self.script_mods()?;
        let (active, _) = self.active_scripts(&found.mods);
        let loaded = active.iter().map(|a| a.id.to_owned()).collect();
        let profiles = self.profiles.as_mut().ok_or(Error::ProfilesUnread)?;
        profiles.move_script(id, up, &loaded);
        self.save_profiles()
    }

    /// Moves a script mod that is on to where another is. The game gets it at the next sync.
    pub fn drag_script_mod(&mut self, id: &str, onto: &str) -> Result<()> {
        let profiles = self.profiles.as_mut().ok_or(Error::ProfilesUnread)?;
        profiles.move_script_to(id, onto);
        self.save_profiles()
    }

    /// Puts an unpacked package in the library, as a new mod or as another version of `of`, which
    /// becomes the one in use, and its ordinary mods in the mods folder. A new one is off.
    pub fn add_script_mod(
        &mut self,
        staged: &Staged,
        of: Option<&str>,
        today: &str,
    ) -> std::result::Result<AddedScriptMod, script_mod::Problem> {
        if !self.script_mods_supported() {
            return Err(Error::ScriptModsUnsupported.into());
        }
        let found = self.script_mods()?;
        let updated = of.and_then(|of| found.mods.iter().find(|m| m.id == of));
        let before = updated.map(|m| m.in_use(&self.config.script_versions));
        let (added, release) = self.script_library().add(staged, of, today)?;
        let new = package::read(&self.store, staged.bundled_dir())?.unwrap_or_default();
        let mut bundled = if new.new.is_empty() {
            Vec::new()
        } else {
            self.store.add_all(&new.new)?
        };
        bundled.extend(new.unreadable.into_iter().map(|(_, e)| Err(e)));
        let saved = self.choose_script_version(&added, &release, before);
        Ok(AddedScriptMod {
            added,
            bundled,
            saved,
        })
    }

    /// Puts one installed version of a script mod in use, with the versions of the ordinary mods
    /// that came with it. `false` when it is not installed. The game gets it at the next sync.
    pub fn use_script_version(&mut self, id: &str, release: &str) -> Result<bool> {
        let found = self.script_mods()?;
        let known = found.mods.iter().find(|m| m.id == id);
        let Some(known) = known.filter(|m| m.version(release).is_some()) else {
            return Ok(false);
        };
        let before = known.in_use(&self.config.script_versions);
        self.choose_script_version(known, release, Some(before))?;
        Ok(true)
    }

    fn choose_script_version(
        &mut self,
        m: &ScriptMod,
        release: &str,
        before: Option<&script_mod::Version>,
    ) -> Result<()> {
        let Some(version) = m.version(release) else {
            return Ok(());
        };
        let release = version.record.release.clone();
        self.config.script_versions.insert(m.id.clone(), release);
        self.choose_bundled_versions(version)?;
        if let Some(before) = before {
            self.tick_new_bundled(&m.id, before, version)?;
            self.save_profiles()?;
        }
        self.save_choices()
    }

    /// Puts in use the versions of the ordinary mods that came with `version`.
    fn choose_bundled_versions(&mut self, version: &script_mod::Version) -> Result<()> {
        let scan = self.store.scan()?;
        for (id, wanted) in &version.record.bundled {
            let installed = scan.versions.get(id).into_iter().flatten();
            // The only version is not a choice. See `use_added`.
            if let Some(found) = installed.into_iter().find(|m| m.is_version(wanted)) {
                let version = found.manifest.version.clone();
                self.config.mod_versions.insert(id.clone(), version);
            }
        }
        Ok(())
    }

    /// Ticks the ordinary mods that `to` brings and `from` did not, wherever the script mod is on.
    /// Those that both bring stay as the player left them.
    fn tick_new_bundled(
        &mut self,
        id: &str,
        from: &script_mod::Version,
        to: &script_mod::Version,
    ) -> Result<()> {
        let new = to.record.bundled.keys();
        let new = new.filter(|id| !from.record.bundled.contains_key(*id));
        let mods = self.scan()?.mods;
        let there = |id: &&String| mods.iter().any(|m| m.manifest.id == **id);
        let mut new: BTreeSet<String> = new.filter(there).cloned().collect();
        let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
        let needs = requires::needs_of(&manifests, &new);
        let by_hand = self.mods_put_in_game(&self.deployed()?);
        new.extend(needs.difference(&by_hand).cloned());
        if let Some(profiles) = &mut self.profiles {
            profiles.tick_where_script_on(id, &new);
        }
        Ok(())
    }

    /// Accepts the scripts of the version in use as they are now.
    pub fn accept_script_mod(&self, id: &str) -> Result<()> {
        let found = self.script_mods()?;
        if let Some(m) = found.mods.iter().find(|m| m.id == id) {
            m.in_use(&self.config.script_versions).clone().accept()?;
        }
        Ok(())
    }

    /// How many files the mod or the player put in a script mod's folders since it was added, and
    /// their size. Deleting all of it deletes them.
    pub fn added_to_script_mod(&self, id: &str) -> Result<(usize, u64)> {
        // What a merged folder was given goes back to the library first.
        if !self.game_running() {
            live::collect(&self.paths.script_mods)?;
        }
        let found = self.script_mods()?;
        let (mut count, mut bytes) = (0, 0);
        for version in found
            .mods
            .iter()
            .filter(|m| m.id == id)
            .flat_map(|m| &m.versions)
        {
            for file in version.added_files()? {
                let path = version.files_dir().join(file);
                count += 1;
                bytes += std::fs::metadata(&path).map_or(0, |meta| meta.len());
            }
        }
        Ok((count, bytes))
    }

    /// Deletes one version of a script mod, or with `None` all of it. The files that the mod or
    /// the player added go to the version then in use, or with the last one. The rest of the game
    /// folder is brought in line with the ticks too, as at launch.
    pub fn delete_script_mod(&mut self, id: &str, release: Option<&str>) -> Result<live::Report> {
        self.refuse_while_running(text::close_before_delete())?;
        live::collect(&self.paths.script_mods)?;
        let found = self.script_mods()?;
        let Some(known) = found.mods.iter().find(|m| m.id == id) else {
            return Ok(live::Report::default());
        };
        let mut left = known.clone();
        let mut going = std::mem::take(&mut left.versions);
        if let Some(release) = release {
            let is_it = |v: &script_mod::Version| store::same_version(&v.record.release, release);
            (going, left.versions) = going.into_iter().partition(is_it);
        }
        if going.is_empty() {
            return Ok(live::Report::default());
        }
        let before = (self.config.clone(), self.profiles.clone());
        let chosen = self.config.script_versions.get(id);
        if chosen.is_some_and(|c| left.version(c).is_none()) {
            self.config.script_versions.remove(id);
        }
        if left.versions.is_empty() {
            if let Some(profiles) = &mut self.profiles {
                profiles.forget_script(id);
            }
        } else {
            let to = left.in_use(&self.config.script_versions).clone();
            let from = known.in_use(&before.0.script_versions);
            if from.record.release != to.record.release {
                self.choose_bundled_versions(&to)?;
                self.tick_new_bundled(id, from, &to)?;
            }
            self.config
                .script_versions
                .insert(id.to_owned(), to.record.release.clone());
            // With a game folder, the sync does it.
            if self.config.game_dir.is_none() {
                live::carry_added(known, &to)?;
            }
        }
        // Out of the game first. When that fails, everything stays as it was.
        let synced = if self.config.game_dir.is_some() {
            self.sync_scripts()
        } else {
            Ok(live::Report::default())
        };
        let linked = config::load::<Journal>(&self.paths.script_journal).map(|journal| {
            let mut links = journal.entries.values();
            links.any(|link| going.iter().any(|v| link.src.starts_with(v.files_dir())))
        });
        let mut report = match (synced, linked) {
            (Ok(report), Ok(false)) => report,
            (synced, linked) => {
                (self.config, self.profiles) = before;
                linked?;
                return synced;
            }
        };
        self.save_choices()?;
        self.save_profiles()?;
        let library = self.script_library();
        for version in &going {
            if let Err(e) = library.delete(id, version) {
                report.troubles.push(Trouble::Link {
                    name: version.record.name.clone(),
                    why: e.to_string(),
                });
            }
        }
        Ok(report)
    }

    pub fn save_profiles(&self) -> Result<()> {
        match &self.profiles {
            Some(profiles) => config::save(&self.paths.profiles, profiles),
            None => Ok(()),
        }
    }

    /// Changes the folders and saves them. Does nothing when folders.json could not be read.
    pub fn change_folders(&mut self, change: impl FnOnce(&mut Folders)) -> Result<()> {
        let Some(folders) = &mut self.folders else {
            return Ok(());
        };
        let before = folders.clone();
        change(folders);
        if *folders == before {
            return Ok(());
        }
        let saved = self.save_folders();
        if saved.is_err() {
            self.folders = Some(before);
        }
        saved
    }

    /// An install with no folders gets no file.
    pub fn save_folders(&self) -> Result<()> {
        match &self.folders {
            Some(folders) if !folders.is_empty() || self.paths.folders.exists() => {
                config::save(&self.paths.folders, folders)
            }
            _ => Ok(()),
        }
    }

    /// Changes the pilot folders and saves them. Does nothing when pilot_folders.json could not
    /// be read.
    pub fn change_pilot_folders(&mut self, change: impl FnOnce(&mut Folders)) -> Result<()> {
        let Some(folders) = &mut self.pilot_folders else {
            return Ok(());
        };
        let before = folders.clone();
        change(folders);
        if *folders == before {
            return Ok(());
        }
        let saved = self.save_pilot_folders();
        if saved.is_err() {
            self.pilot_folders = Some(before);
        }
        saved
    }

    /// An install with no pilot folders gets no file.
    pub fn save_pilot_folders(&self) -> Result<()> {
        match &self.pilot_folders {
            Some(folders) if !folders.is_empty() || self.paths.pilot_folders.exists() => {
                config::save(&self.paths.pilot_folders, folders)
            }
            _ => Ok(()),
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
        let folders = self.shelves().map(|d| Some(d.deployment()));
        let game_dir = self.config.game_dir.as_deref();
        let scripts = game_dir.map(|dir| Deployment::new(dir, &self.paths.script_journal));
        [self.deployment(), pilots, scripts]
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
            let files: Vec<Dropbox> = self.shelves().collect();
            if !running {
                let pilots = pilots.iter().map(Pilots::deployment);
                report.gone = pilots
                    .chain(files.iter().map(Dropbox::deployment))
                    .filter_map(|d| d.forget_gone().ok())
                    .flatten()
                    .collect();
            }
            let (ready_pilots, away_pilots) = lacking(pilots.iter().map(Pilots::deployment));
            let (ready_files, away_files) = lacking(files.iter().map(Dropbox::deployment));
            if running {
                return Restore::Waiting {
                    pilots: ready_pilots,
                    files: ready_files,
                };
            }
            let away = away_pilots + away_files;
            // A retry with nothing new to make is left alone, as this runs on every poll.
            if away > 0 && ready_pilots + ready_files == 0 && report.gone.is_empty() {
                return Restore::Unreachable {
                    pilots: away_pilots,
                    files: away_files,
                };
            }
            report.pilots = pilots.map_or(0, |p| report.count(p.restore()));
            for files in files {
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

    /// Ticks or unticks mods in the active profile. Ticking also ticks what they need, and
    /// unticking also unticks what needs them. `None` when the profiles could not be read.
    pub fn set_mods(
        &mut self,
        mods: &[StoreMod],
        deployed: &[(String, LinkKind)],
        ids: Vec<String>,
        on: bool,
    ) -> Option<Ticked> {
        self.set_mods_with(mods, deployed, ids, BTreeSet::new(), on)
    }

    /// `set_mods`, where `members` change along with `ids` because a collection row was ticked or
    /// unticked. They are not listed in `Ticked::also`, and unticking keeps the ones another
    /// ticked mod needs.
    pub fn set_mods_with(
        &mut self,
        mods: &[StoreMod],
        deployed: &[(String, LinkKind)],
        ids: Vec<String>,
        members: BTreeSet<String>,
        on: bool,
    ) -> Option<Ticked> {
        let asked: BTreeSet<String> = ids.into_iter().collect();
        let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
        let changed = if on {
            let named = &asked | &members;
            let needs = &requires::needs_of(&manifests, &named) - &self.mods_put_in_game(deployed);
            &named | &needs
        } else {
            collection::untick(&manifests, self.enabled(), &asked, &members)
        };
        let also: Vec<String> = changed
            .iter()
            .filter(|id| !asked.contains(*id) && !members.contains(*id))
            .filter(|id| self.enabled().contains(*id) != on)
            .cloned()
            .collect();
        let profiles = self.profiles.as_mut()?;
        for id in &changed {
            profiles.set(id, on);
        }
        Some(Ticked {
            also,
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

    /// `sync` of what the mods folder holds, to run where it holds up no window.
    pub fn sync_scanned(
        &self,
    ) -> Result<impl FnOnce(Arc<Progress>) -> Result<SyncReport> + Send + use<>> {
        let mut dep = self.deployment().ok_or(Error::GameNotFound)?;
        if self.profiles.is_none() {
            return Err(Error::ProfilesUnread);
        }
        let store = Store::new(self.store.root());
        let versions = self.config.mod_versions.clone();
        let enabled = self.enabled().clone();
        Ok(move |progress| {
            dep.progress = progress;
            let mut scan = store.scan()?;
            scan.choose(&versions);
            dep.sync_enabled(&scan.mods, &enabled)
        })
    }

    /// Saves the chosen versions, but not over a config.json that cannot be read.
    fn save_choices(&self) -> Result<()> {
        config::load::<Config>(&self.paths.config)?;
        self.save_config()
    }

    /// Puts one installed version of a mod in use; `false` when that version is not installed.
    /// The game gets it the next time the mods are linked.
    pub fn use_version(&mut self, id: &str, version: &str) -> Result<bool> {
        let scan = self.store.scan()?;
        let installed = store::installed(&scan.mods, &scan.versions, id);
        let Some(found) = installed.iter().find(|m| m.is_version(version)) else {
            return Ok(false);
        };
        let version = found.manifest.version.clone();
        self.config.mod_versions.insert(id.to_owned(), version);
        self.save_choices()?;
        Ok(true)
    }

    /// Writes what `m` needs into its mod.json.
    pub fn set_needs(&self, m: &StoreMod, needs: Vec<String>) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        let scan = self.scan()?;
        let mods: Vec<&ModManifest> = scan.mods.iter().map(|m| &m.manifest).collect();
        let before = &m.manifest.requires;
        if let Some(refused) = requires::refusal(&mods, &m.manifest.id, before, &needs) {
            return Err(Error::UserFile(match refused {
                Refusal::Loop => text::needs_loop().into(),
                Refusal::Full => text::needs_full(requires::MAX_REQUIRES),
            }));
        }
        let edit = ManifestEdit {
            author: None,
            requires: Some(needs),
        };
        self.backups().set_manifest(m, &edit)
    }

    /// Writes `m`'s author into its mod.json.
    pub fn set_author(&self, m: &StoreMod, author: String) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        let edit = ManifestEdit {
            author: Some(author),
            requires: None,
        };
        self.backups().set_manifest(m, &edit)
    }

    /// Copies a mod into the mods folder. Another version of one already there becomes the one in
    /// use.
    pub fn add_mod(&mut self, path: &Path) -> Result<AddedMod> {
        let added = self.store.add(path)?;
        let saved = self.use_added(&[&added.manifest]);
        Ok(AddedMod { added, saved })
    }

    /// `add_mod` for several mods at once. Of several versions of one mod, the highest becomes the
    /// one in use.
    pub fn add_mods(&mut self, paths: &[PathBuf]) -> Result<AddedMods> {
        let results = self.store.add_all(paths)?;
        let added: Vec<&ModManifest> = results.iter().flatten().map(|m| &m.manifest).collect();
        let saved = self.use_added(&added);
        Ok(AddedMods { results, saved })
    }

    /// Puts the versions just copied in use.
    fn use_added(&mut self, added: &[&ModManifest]) -> Result<()> {
        if added.is_empty() {
            return Ok(());
        }
        let scan = self.store.scan()?;
        let mut changed = false;
        for ModManifest { id, .. } in added {
            log::info!("added {id}");
            // The only version is not a choice, or an update put there by hand would not be used.
            let Some(installed) = scan.versions.get(id) else {
                changed |= self.config.mod_versions.remove(id).is_some();
                continue;
            };
            // Highest first.
            let pick = installed.iter().find(|v| {
                added
                    .iter()
                    .any(|a| a.id == *id && v.is_version(&a.version))
            });
            if let Some(pick) = pick {
                let version = pick.manifest.version.clone();
                self.config.mod_versions.insert(id.clone(), version);
                changed = true;
            }
        }
        if changed { self.save_choices() } else { Ok(()) }
    }

    /// Deletes these versions. What the manager keeps about a mod goes with its last version.
    pub fn delete_mods(&mut self, targets: &[StoreMod]) -> Result<DeletedMods> {
        self.refuse_while_running(text::close_before_delete())?;
        let scan = self.scan()?;
        let mut going: BTreeMap<&str, Vec<&StoreMod>> = BTreeMap::new();
        for m in targets {
            going.entry(&m.manifest.id).or_default().push(m);
        }
        let staying = |id: &str, going: &[&StoreMod]| {
            let installed = store::installed(&scan.mods, &scan.versions, id).iter();
            let stays = |m: &&StoreMod| going.iter().all(|g| g.path != m.path);
            installed.filter(stays).count()
        };
        let mut report = DeletedMods::default();
        // Out of the game first: a hard link or a copy would outlive the mod.
        let mut kept = BTreeSet::new();
        if let Some(dep) = self.deployment() {
            let mut names = BTreeSet::new();
            for (id, going) in &going {
                if staying(id, going) == 0 {
                    names.extend(going.iter().map(|m| m.entry_name()));
                    continue;
                }
                // The versions share a name in the game, so go by which one is linked.
                let paths: Vec<&Path> = going.iter().map(|m| m.path.as_path()).collect();
                names.extend(dep.made_from(&paths)?);
            }
            let unlinked = dep.unlink(&names)?;
            for (name, why) in unlinked.refused.into_iter().chain(unlinked.failed) {
                kept.insert(game::entry_id(&name).to_owned());
                report.kept.push((name, why));
            }
        }
        let mut choice_gone = false;
        for (id, going) in going {
            if kept.contains(id) {
                continue;
            }
            let mut left = staying(id, &going);
            let mut gone = Vec::new();
            for m in going {
                if let Err(e) = self.store.delete(m) {
                    report.errors.push(e);
                    left += 1;
                    continue;
                }
                log::info!("deleted {}", m.path.display());
                gone.push(m);
            }
            if gone.is_empty() {
                continue;
            }
            let chosen = self.config.mod_versions.get(id);
            if chosen.is_some_and(|v| left < 2 || gone.iter().any(|m| m.is_version(v))) {
                self.config.mod_versions.remove(id);
                choice_gone = true;
            }
            if left > 0 {
                let manifests = gone.into_iter().map(|m| m.manifest.clone());
                report.versions.extend(manifests);
                continue;
            }
            if let Some(profiles) = &mut self.profiles {
                profiles.forget_mod(id);
            }
            if let Some(added) = &mut self.added {
                added.mods.remove(id);
            }
            if let Some(folders) = &mut self.folders {
                folders.forget(id);
            }
            report.ids.push(id.to_owned());
        }
        if choice_gone {
            report.errors.extend(self.save_choices().err());
        }
        report.errors.extend(self.save_profiles().err());
        report.errors.extend(self.save_added().err());
        report.errors.extend(self.save_folders().err());
        Ok(report)
    }

    /// Switches on or off those of `names` that are not already there.
    pub fn set_pilots(&self, names: &[String], on: bool) -> Result<Outcome> {
        self.switch_pilots(names.to_vec(), on)?(&AtomicUsize::new(0))
    }

    /// `set_pilots`, to run where it holds up no window. `done` counts the names gone through.
    pub fn switch_pilots(
        &self,
        names: Vec<String>,
        on: bool,
    ) -> Result<impl FnOnce(&AtomicUsize) -> Result<Outcome> + Send + use<>> {
        self.refuse_while_running(text::close_before_pilots())?;
        let pilots = self.pilots().ok_or(Error::GameNotFound)?;
        Ok(move |done: &AtomicUsize| {
            let mut outcome = Outcome::default();
            for pilot in pilots.list()? {
                if !names.contains(&pilot.name) {
                    continue;
                }
                // Switching on a pilot the game added would fail, so only the others are touched.
                if (pilot.state != PilotState::Off) != on {
                    match pilots.set(&pilot.name, on) {
                        Ok(()) => outcome.done.push(pilot.name),
                        Err(e) => outcome.errors.push(e),
                    }
                }
                done.fetch_add(1, Ordering::Relaxed);
            }
            Ok(outcome)
        })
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
            if let Some(folders) = &mut self.pilot_folders {
                folders.forget(&name.to_lowercase());
            }
            outcome.done.push(name.clone());
        }
        outcome.errors.extend(self.save_added().err());
        outcome.errors.extend(self.save_pilot_folders().err());
        Ok(outcome)
    }

    /// Writes a research tree, as `(bytes it was read as, new bytes)`, the unlocks that go with it
    /// into the items' own files, and what was changed in the mod's mod.json.
    pub fn write_tree(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        (opened, new): (&[u8], &[u8]),
        locks: &Locks,
        edit: Option<&ManifestEdit>,
    ) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        self.backups().save_tree(m, item, opened, new, locks)?;
        if let Some(edit) = edit {
            self.backups().set_manifest(m, edit)?;
        }
        Ok(())
    }

    /// `opened` is the pilot's record as it was when the edits began.
    pub fn set_pilot(&self, pilot: &str, opened: &Map<String, Value>, edits: &Edits) -> Result<()> {
        self.refuse_while_running(text::close_before_pilot_save())?;
        let pilots = self.pilots().ok_or(Error::GameNotFound)?;
        let listed = pilots.list()?;
        if let Some(found) = listed
            .iter()
            .find(|p| p.name.to_lowercase() == pilot.to_lowercase())
            && found.record()? != *opened
        {
            return Err(Error::ChangedOnDisk {
                path: found.path.clone(),
                file: game::PILOT_RECORD.into(),
            });
        }
        pilots.save(pilot, edits)
    }

    /// Switches on or off those of `files` that are not already there.
    pub fn set_user_files(&self, files: &[UserFile], on: bool) -> Result<Outcome> {
        self.refuse_while_running(text::close_before_user_files())?;
        let mut outcome = Outcome::default();
        for file in files.iter().filter(|f| (f.state != FileState::Off) != on) {
            let dropbox = self
                .shelf(file.kind, file.place)
                .ok_or(Error::GameNotFound)?;
            match dropbox.set(&file.name, on) {
                Ok(()) => outcome.done.push(file.name.clone()),
                Err(e) => outcome.errors.push(e),
            }
        }
        Ok(outcome)
    }

    /// Switches on songs and decals that were waiting for the game to close. One whose library file is
    /// gone is skipped.
    pub fn switch_on_songs(&self, songs: &BTreeSet<(MusicPlace, String)>) -> Outcome {
        let mut outcome = Outcome::default();
        for (place, name) in songs {
            let shelf = dropbox::kind_of(Path::new(name)).and_then(|k| self.shelf(k, *place));
            let Some(files) = shelf else {
                continue;
            };
            if !files.library().join(name).is_file() {
                continue;
            }
            match files.set(name, true) {
                Ok(()) => outcome.done.push(name.clone()),
                Err(e) => outcome.errors.push(e),
            }
        }
        outcome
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
            let dropbox = self
                .shelf(file.kind, file.place)
                .ok_or(Error::GameNotFound)?;
            if let Err(e) = dropbox.delete(&file.name) {
                outcome.errors.push(e);
                continue;
            }
            log::info!("deleted user file {}", file.name);
            let key = file.key();
            if let Some(added) = &mut self.added {
                added.music.remove(&key);
                added.localizations.remove(&key);
                added.decals.remove(&key);
            }
            outcome.done.push(key);
        }
        outcome.errors.extend(self.save_added().err());
        Ok(outcome)
    }

    /// Copies a translation, song or decal into the User Dropbox folder. `listed` is the songs already
    /// there, which decide where an update goes.
    pub fn add_user_file(
        &self,
        listed: &[UserFile],
        path: &Path,
    ) -> Result<(MusicPlace, AddOutcome)> {
        let place = dropbox::place_for_drop(listed, path);
        let kind = dropbox::kind_of(path)
            .ok_or_else(|| Error::UserFile(text::not_a_user_file(&path.display()).to_string()))?;
        let files = self.shelf(kind, place).ok_or(Error::GameNotFound)?;
        let outcome = files.add_for_drop(path, self.game_running())?;
        Ok((place, outcome))
    }

    /// Adds an empty mod to the mods folder.
    pub fn create_mod(&self, name: &str) -> Result<StoreMod> {
        self.store.create(name)
    }

    /// Adds a patch of a game file to a mod.
    pub fn add_patch(&self, m: &StoreMod, target: &str) -> Result<ItemRef> {
        self.refuse_while_running(text::close_before_mod())?;
        self.with_default(equipment::add_patch(m, target)?)
    }

    /// Adds a research tree to a mod.
    pub fn add_tree(&self, m: &StoreMod) -> Result<ItemRef> {
        self.refuse_while_running(text::close_before_mod())?;
        self.with_default(equipment::add_tree(m)?)
    }

    /// Takes a patch or a research tree out of a mod, with what the backups kept of it.
    pub fn remove_item(&self, m: &StoreMod, item: &ItemRef) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        equipment::remove_item(m, item)?;
        // The file is gone by now, so this is no failure to remove it. A new file under the same
        // path clears its backups again.
        if let Err(e) = self.backups().make_default(item) {
            log::warn!("editor: {e}");
        }
        Ok(())
    }

    /// An earlier mod of this id may have left backups under a new file's path.
    fn with_default(&self, item: ItemRef) -> Result<ItemRef> {
        self.backups().make_default(&item)?;
        Ok(item)
    }

    /// Copies a file into a mod at the game path `target`.
    pub fn replace_file(&self, m: &StoreMod, target: &str, bytes: Vec<u8>) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        equipment::replace_file(m, target, bytes, &self.backups())
    }

    /// Writes an item file, as `(bytes it was read as, new bytes, files to add)`, and what was
    /// changed in the mod's mod.json.
    pub fn write_item(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        file: Option<(&[u8], &[u8], &PendingFiles)>,
        edit: Option<&ManifestEdit>,
    ) -> Result<()> {
        self.refuse_while_running(text::close_before_mod())?;
        if let Some((opened, new, files)) = file {
            self.backups().save(m, item, opened, new, files)?;
        }
        if let Some(edit) = edit {
            self.backups().set_manifest(m, edit)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_lock_is_given_up_on_and_taken_once_free() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::in_dir(tmp.path());
        let held = lock_file(&paths, Duration::ZERO).unwrap();
        let waited = lock_file(&paths, Duration::from_millis(50));
        assert!(matches!(waited, Err(Error::Busy)));
        drop(held);
        assert!(lock_file(&paths, Duration::ZERO).is_ok());
    }
}
