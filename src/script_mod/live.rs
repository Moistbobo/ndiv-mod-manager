//! Puts the script mods that are on into the game: their folders and loose files beside the
//! executable, and one block in `override.cfg` with the settings of them all.
//!
//! `Live::sync` takes the block out, then changes the links, then puts the new block in. So a
//! crash never leaves a line that names a missing script. Running it again finishes the job, and
//! when nothing has changed it writes nothing.
//!
//! A folder that one mod brings is a junction to the library, so what a script writes there lands
//! in the library. A folder that several bring is built from hard links in `.merged`, with the
//! file of the last mod winning. What is written there is copied back by `collect`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{ScriptMod, Version, folders_in};
use crate::agent;
use crate::config::{self, Versioned};
use crate::deploy::{self, Action, Deployment, DesiredLink};
use crate::error::{Error, Result};
use crate::link::{self, LinkKind};
use crate::override_cfg::block::{self, Refusal, Setting, Written};
use crate::override_cfg::{self, OVERRIDE_FILE};
use crate::{store, text};

const MERGED_DIR: &str = ".merged";
const MERGED_FILE: &str = "merged.json";
/// Where a merged folder is built before it is renamed into place.
const BUILDING_DIR: &str = ".building";

/// A script mod that is on, with the version in use.
#[derive(Debug, Clone, Copy)]
pub struct Active<'a> {
    pub id: &'a str,
    pub version: &'a Version,
}

/// What the manager put in the `override.cfg` of one game folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Block {
    written: Written,
    /// Hash of the player's part. A file with this hash has no block in it, whatever `written`
    /// says: the manager stopped before it put it in, or after it took it out.
    players: String,
    /// The manager made the file, so it goes once nothing is left in it.
    created: bool,
}

/// `script_blocks.json`. The block's markers don't survive the game writing the file, so this
/// says what is the manager's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blocks {
    version: u32,
    games: BTreeMap<PathBuf, Block>,
}

impl Default for Blocks {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            games: BTreeMap::new(),
        }
    }
}

impl Versioned for Blocks {
    const VERSION: u32 = 1;
}

impl Blocks {
    /// `override.cfg` without what the manager put in it.
    pub fn players_part(&self, game_dir: &Path, bytes: &[u8]) -> Vec<u8> {
        match self.of(game_dir) {
            Some(block) if block.players == hash(bytes) => bytes.to_vec(),
            Some(block) => block::players_part(bytes, &block.written),
            None => block::players_part(bytes, &Written::default()),
        }
    }

    /// The path may be spelled in another way than when it was saved.
    fn of(&self, game_dir: &Path) -> Option<&Block> {
        let mut games = self.games.iter();
        let found = games.find(|(dir, _)| agent::same_folder(dir, game_dir));
        found.map(|(_, block)| block)
    }

    /// The game folders that may hold a block.
    pub fn games(&self) -> impl Iterator<Item = &PathBuf> {
        self.games.keys()
    }

    fn put(&mut self, path: &Path, game_dir: &Path, block: Option<Block>) -> Result<()> {
        if self.of(game_dir) == block.as_ref() {
            return Ok(());
        }
        self.games
            .retain(|dir, _| !agent::same_folder(dir, game_dir));
        if let Some(block) = block {
            self.games.insert(game_dir.to_path_buf(), block);
        }
        config::save(path, self)
    }
}

fn hash(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Why something that is on is not in the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// It is on, but not in the library.
    Gone { id: String },
    /// Something the manager did not put there has the name of one of its folders or files.
    Blocked { name: String, path: PathBuf },
    /// The player's own `override.cfg` can't take a block, so no script mod is in the game.
    Override(Refusal),
    /// A folder or file that could not be put in the game, or taken out of it.
    Link { name: String, why: String },
    /// Script mods are on, and a drive can't hold them.
    Unsupported,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = match self {
            Self::Gone { id } => text::script_mod_gone(id),
            Self::Blocked { name, path } => text::script_mod_blocked(name, &path.display()),
            Self::Override(Refusal::NotPlain { line }) => text::script_mods_bad_line(*line),
            Self::Override(_) => text::script_mods_second_file().into(),
            Self::Link { name, why } => format!("{name}: {why}"),
            Self::Unsupported => text::code_mods_need_ntfs().into(),
        };
        f.write_str(&said)
    }
}

#[derive(Debug, Default)]
pub struct Report {
    /// Ids of the script mods that are in the game now, in order of priority.
    pub in_game: Vec<String>,
    pub troubles: Vec<Trouble>,
    /// Settings of the player's own that a mod gives another value.
    pub hides: Vec<String>,
    /// Whether the game folder was changed.
    pub changed: bool,
}

/// Where several mods bring something different. `mods` are their places in the order of
/// priority, and the last one wins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub what: Clashing,
    pub mods: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clashing {
    File(String),
    Setting(String),
}

/// Goes by the files as they came, not by what was changed in them since.
pub fn clashes(active: &[Active]) -> Vec<Clash> {
    let settings: Vec<&[Setting]> = active
        .iter()
        .map(|a| a.version.record.settings.as_slice())
        .collect();
    let settings = block::combine(&settings).1.into_iter().map(|c| Clash {
        what: Clashing::Setting(c.path),
        mods: c.mods,
    });
    let mut files: BTreeMap<String, Vec<(usize, &str, &str)>> = BTreeMap::new();
    for (at, mod_) in active.iter().enumerate() {
        let linked = mod_.version.linked();
        for (file, hash) in &mod_.version.record.files {
            if file.contains('/') || linked.files.contains(file) {
                let found = files.entry(file.to_lowercase()).or_default();
                found.push((at, file, hash));
            }
        }
    }
    let files = files.into_values().filter_map(|found| {
        let (_, file, first) = found[0];
        found
            .iter()
            .any(|(_, _, hash)| *hash != first)
            .then(|| Clash {
                what: Clashing::File(file.to_owned()),
                mods: found.iter().map(|(at, ..)| *at).collect(),
            })
    });
    settings.chain(files).collect()
}

/// One name beside the game's executable, and the mods that bring it.
struct Root {
    /// As the last mod spells it.
    name: String,
    is_file: bool,
    mods: Vec<usize>,
}

/// By lower case name.
fn roots(active: &[Active]) -> BTreeMap<String, Root> {
    let mut roots: BTreeMap<String, Root> = BTreeMap::new();
    for (at, mod_) in active.iter().enumerate() {
        let linked = mod_.version.linked();
        let folders = linked.folders.into_iter().map(|name| (name, false));
        for (name, is_file) in folders.chain(linked.files.into_iter().map(|name| (name, true))) {
            let root = roots.entry(name.to_lowercase()).or_insert_with(|| Root {
                name: name.clone(),
                is_file,
                mods: Vec::new(),
            });
            if root.is_file != is_file {
                root.mods.clear();
                root.is_file = is_file;
            }
            root.name = name;
            root.mods.push(at);
        }
    }
    roots
}

/// `merged.json`: where the files of a merged folder came from. Paths are relative to the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Merged {
    version: u32,
    folder: String,
    /// Path in the folder to the library's file.
    sources: BTreeMap<String, String>,
    /// The folder in the library that a new file goes to.
    winner: String,
}

impl Versioned for Merged {
    const VERSION: u32 = 1;
}

fn relative(library: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(library).unwrap_or(path);
    let parts = rel.components().map(|c| c.as_os_str().to_string_lossy());
    parts.collect::<Vec<_>>().join("/")
}

/// The folder that `root`'s link leads to, built if several mods share it.
fn folder_source(library: &Path, root: &Root, active: &[Active]) -> Result<PathBuf> {
    let folders = root.mods.iter().map(|at| {
        let version = active[*at].version;
        let spelled = version.linked().folders;
        let name = spelled
            .iter()
            .find(|f| f.to_lowercase() == root.name.to_lowercase());
        version.files_dir().join(name.unwrap_or(&root.name))
    });
    let folders: Vec<PathBuf> = folders.collect();
    let winner = folders.last().expect("a root has a mod");
    if folders.len() == 1 {
        return Ok(winner.clone());
    }
    // Lower case path to its spelling and its source. A later mod takes the place of an earlier.
    let mut files: BTreeMap<String, (String, PathBuf)> = BTreeMap::new();
    for folder in &folders {
        let mut found = Vec::new();
        if folder.is_dir() {
            store::walk(folder, "", &mut found)?;
        }
        for file in found {
            let source = folder.join(&file);
            files.insert(file.to_lowercase(), (file, source));
        }
    }
    let mut digest = Sha256::new();
    digest.update(relative(library, winner));
    for (file, source) in files.values() {
        let identity = link::identity(LinkKind::Hardlink, source)?;
        digest.update(format!(
            "\0{file}\0{}\0{identity:?}",
            relative(library, source)
        ));
    }
    let digest: String = digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let merged = library.join(MERGED_DIR);
    let done = merged.join(&digest[..32]);
    let source = done.join(&root.name);
    if source.is_dir() {
        return Ok(source);
    }

    let building = merged.join(BUILDING_DIR);
    if fs::symlink_metadata(&building).is_ok() {
        link::delete_path(&building)?;
    }
    let folder = link::ensure_dir(
        library,
        &format!("{MERGED_DIR}/{BUILDING_DIR}/{}", root.name),
    )?;
    let record = Merged {
        version: Merged::VERSION,
        folder: root.name.clone(),
        sources: files
            .values()
            .map(|(file, source)| (file.clone(), relative(library, source)))
            .collect(),
        winner: relative(library, winner),
    };
    for (file, source) in files.values() {
        let parent = match file.rsplit_once('/') {
            Some((parent, _)) => link::ensure_dir(&folder, parent)?,
            None => folder.clone(),
        };
        link::create(LinkKind::Hardlink, source, &parent.join(short(file)))?;
    }
    config::save(&building.join(MERGED_FILE), &record)?;
    fs::rename(&building, &done).map_err(Error::io(&done))?;
    Ok(source)
}

fn short(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// Every merged folder there is, by its place.
fn merged_folders(library: &Path) -> Result<Vec<PathBuf>> {
    let found = folders_in(&library.join(MERGED_DIR))?.into_iter();
    let done = found.filter(|(name, _)| name != BUILDING_DIR);
    Ok(done.map(|(_, path)| path).collect())
}

/// Copies what was written in the merged folders to the mods they are made of: a new file to the
/// one that wins, and a changed file to the one it came from.
pub fn collect(library: &Path) -> Result<()> {
    for merged in merged_folders(library)? {
        let record: Merged = config::load(&merged.join(MERGED_FILE))?;
        let folder = link::child(&merged, &record.folder)?;
        let mut files = Vec::new();
        if folder.is_dir() {
            store::walk(&folder, "", &mut files)?;
        }
        for file in files {
            let from = folder.join(&file);
            let to = match record.sources.get(&file) {
                Some(source) => source.clone(),
                None => format!("{}/{file}", record.winner),
            };
            let version = to.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
            if !library.join(&version).is_dir() {
                log::warn!("script mods: {} belongs to no mod now", from.display());
                continue;
            }
            copy_back(library, &from, &to)?;
        }
    }
    Ok(())
}

fn copy_back(library: &Path, from: &Path, to: &str) -> Result<()> {
    let target = link::confined_rel(library, to)?;
    let identity = |path: &Path| link::identity(LinkKind::Hardlink, path);
    if target.is_file() {
        if identity(from)? == identity(&target)? {
            return Ok(());
        }
        let changed = |path: &Path| fs::metadata(path).and_then(|m| m.modified());
        let newer = changed(from).map_err(Error::io(from))?
            > changed(&target).map_err(Error::io(&target))?;
        if !newer || same_contents(from, &target)? {
            return Ok(());
        }
    }
    let parent = match to.rsplit_once('/') {
        Some((parent, _)) => link::ensure_dir(library, parent)?,
        None => library.to_path_buf(),
    };
    let mut source = fs::File::open(from).map_err(Error::io(from))?;
    let mut temp = tempfile::NamedTempFile::new_in(&parent).map_err(Error::io(&parent))?;
    std::io::copy(&mut source, &mut temp).map_err(Error::io(from))?;
    temp.persist(&target)
        .map_err(|e| Error::io(&target)(e.error))?;
    log::info!("script mods: kept {to}, written in the game");
    Ok(())
}

fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    Ok(link::identity(LinkKind::Copy, a)? == link::identity(LinkKind::Copy, b)?)
}

/// Moves the files that a mod or the player added from the other versions of a mod to the one in
/// use. One that is there already stays where it is.
pub fn carry_added(mod_: &ScriptMod, to: &Version) -> Result<()> {
    let into = to.files_dir();
    let shipped: HashSet<String> = to.record.files.keys().map(|f| f.to_lowercase()).collect();
    for version in mod_.versions.iter().filter(|v| *v != to) {
        for file in version.added_files()? {
            let target = link::confined_rel(&into, &file)?;
            if shipped.contains(&file.to_lowercase()) || fs::symlink_metadata(&target).is_ok() {
                continue;
            }
            if let Some((parent, _)) = file.rsplit_once('/') {
                link::ensure_dir(&into, parent)?;
            }
            let from = version.files_dir().join(&file);
            fs::rename(&from, &target).map_err(Error::io(&target))?;
        }
    }
    Ok(())
}

/// One game folder, and where the manager keeps what it put there.
pub struct Live<'a> {
    pub library: &'a Path,
    pub game_dir: &'a Path,
    pub journal: &'a Path,
    pub blocks: &'a Path,
}

impl Live<'_> {
    fn deployment(&self) -> Deployment {
        Deployment::new(self.game_dir, self.journal)
    }

    fn read_override(&self) -> Result<Option<Vec<u8>>> {
        match override_cfg::read(self.game_dir) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::io(self.game_dir.join(OVERRIDE_FILE))(e)),
        }
    }

    /// Makes the game folder hold exactly these mods, in this order. `collect` comes first, as
    /// this deletes the merged folders that are no longer used. The caller holds the session
    /// lock, and has seen that the game is not running.
    pub fn sync(&self, active: &[Active]) -> Result<Report> {
        let mut report = Report::default();
        let mut blocks: Blocks = config::load(self.blocks)?;
        let block = blocks.of(self.game_dir).cloned();
        let mut current = self.read_override()?;
        let created = current.is_none() || block.is_some_and(|b| b.created);
        let players = current
            .as_deref()
            .map(|bytes| blocks.players_part(self.game_dir, bytes))
            .unwrap_or_default();

        let mut active = active.to_vec();
        if let Err(refusal) = block::with_block(&players, &settings_of(&active)) {
            report.troubles.push(Trouble::Override(refusal));
            active.clear();
        }

        let dep = self.deployment();
        let mut journal = dep.load_journal()?;
        dep.recover(&mut journal)?;
        let on_disk = dep.scan_disk(&journal)?;
        let taken: HashSet<String> = on_disk
            .iter()
            .filter(|(_, entry)| !entry.verified)
            .map(|(name, _)| name.to_lowercase())
            .collect();
        for (name, root) in roots(&active) {
            if taken.contains(&name) {
                report
                    .troubles
                    .extend(root.mods.iter().map(|at| Trouble::Blocked {
                        name: active[*at].version.record.name.clone(),
                        path: self.game_dir.join(&root.name),
                    }));
            }
        }
        active.retain(|a| {
            let names = roots(std::slice::from_ref(a));
            names.keys().all(|name| !taken.contains(name))
        });

        let mut brought_by: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut desired = Vec::new();
        for root in roots(&active).into_values() {
            let last = active[*root.mods.last().expect("a root has a mod")].version;
            let (src, kind) = if root.is_file {
                let src = last.files_dir().join(&root.name);
                let kind = LinkKind::into_dir(false, &src, self.game_dir);
                (src, kind)
            } else {
                // A junction can lead to another drive. A copy could not take part in keeping
                // what a script writes in its folder.
                let src = folder_source(self.library, &root, &active)?;
                (src, LinkKind::Junction)
            };
            let ids = root.mods.iter().map(|at| active[*at].id.to_owned());
            brought_by.insert(root.name.clone(), ids.collect());
            desired.push(DesiredLink {
                name: root.name,
                src,
                kind,
            });
        }

        let none = BTreeSet::new();
        let settled = deploy::plan(&desired, &none, &journal, &on_disk).is_empty();
        let mut file = Wanted::of(&players, created, &active)?;
        if !settled || current != file.bytes {
            report.changed = true;
            if current.as_ref().is_some_and(|bytes| *bytes != players) {
                self.take_block_out(&mut blocks, &mut current, &players, created)?;
            }
            if !settled {
                let failed = self.relink(&dep, &desired, &journal, &mut report)?;
                active.retain(|a| {
                    let lacks = |name: &String| {
                        let ids = brought_by.get(name);
                        ids.is_some_and(|ids| ids.iter().any(|id| id == a.id))
                    };
                    !failed.iter().any(lacks)
                });
                file = Wanted::of(&players, created, &active)?;
            }
        }
        report.hides = hidden_by(&file.written);
        report.in_game = active.iter().map(|a| a.id.to_owned()).collect();
        // Before the file, so that whatever is in the file is on record.
        let record = (created || !file.written.settings.is_empty()) && file.bytes.is_some();
        let record = record.then(|| Block {
            written: file.written,
            players: hash(&players),
            created,
        });
        if file.bytes.is_some() {
            blocks.put(self.blocks, self.game_dir, record)?;
            self.write(&mut current, file.bytes)?;
        } else {
            self.write(&mut current, None)?;
            blocks.put(self.blocks, self.game_dir, None)?;
        }

        // Only what the game no longer leads to.
        let kept: Vec<&Path> = desired.iter().filter_map(|d| d.src.parent()).collect();
        let linked = dep.load_journal()?;
        for merged in merged_folders(self.library)? {
            let in_use = kept.contains(&merged.as_path())
                || linked.entries.values().any(|e| e.src.starts_with(&merged));
            if !in_use {
                link::delete_path(&merged)?;
            }
        }
        Ok(report)
    }

    /// Changes the links, and gives the names that could not be made.
    fn relink(
        &self,
        dep: &Deployment,
        desired: &[DesiredLink],
        journal: &deploy::Journal,
        report: &mut Report,
    ) -> Result<Vec<String>> {
        // First, as a name may come back in another spelling, which Windows takes for the same.
        let stale: BTreeSet<String> = journal
            .entries
            .keys()
            .filter(|name| desired.iter().all(|d| d.name != **name))
            .cloned()
            .collect();
        let gone = dep.unlink(&stale)?;
        let made = dep.sync(desired, &BTreeSet::new())?;
        let mut failed = Vec::new();
        for (name, why) in [
            gone.refused,
            gone.failed,
            made.apply.refused,
            made.apply.failed,
        ]
        .into_iter()
        .flatten()
        {
            let trouble = Trouble::Link {
                name: name.clone(),
                why,
            };
            if !report.troubles.contains(&trouble) {
                report.troubles.push(trouble);
            }
            failed.push(name);
        }
        for action in &made.planned {
            if let Action::Create(link) = action {
                log::info!("script mods: {} leads to {}", link.name, link.src.display());
            }
        }
        Ok(failed)
    }

    fn take_block_out(
        &self,
        blocks: &mut Blocks,
        current: &mut Option<Vec<u8>>,
        players: &[u8],
        created: bool,
    ) -> Result<()> {
        let left = Wanted::of(players, created, &[])?.bytes;
        let record = (created && left.is_some()).then(|| Block {
            written: Written::default(),
            players: hash(players),
            created,
        });
        self.write(current, left)?;
        blocks.put(self.blocks, self.game_dir, record)
    }

    fn write(&self, current: &mut Option<Vec<u8>>, new: Option<Vec<u8>>) -> Result<()> {
        if *current == new {
            return Ok(());
        }
        let path = self.game_dir.join(OVERRIDE_FILE);
        match (&*current, &new) {
            (Some(old), Some(new)) => override_cfg::replace(&path, old, new)?,
            (None, Some(new)) => override_cfg::create(&path, new)?,
            (Some(old), None) => override_cfg::remove(&path, old)?,
            (None, None) => {}
        }
        *current = new;
        Ok(())
    }

    /// Takes the block out of this game folder, and leaves the links.
    pub fn clear_override(&self) -> Result<()> {
        let mut blocks: Blocks = config::load(self.blocks)?;
        let created = blocks.of(self.game_dir).is_some_and(|b| b.created);
        let mut current = self.read_override()?;
        let Some(bytes) = &current else {
            return blocks.put(self.blocks, self.game_dir, None);
        };
        let players = blocks.players_part(self.game_dir, bytes);
        self.take_block_out(&mut blocks, &mut current, &players, created)
    }

    /// Changes the player's part of `override.cfg`, if the file still holds `seen`, and keeps the
    /// block as it is.
    pub fn edit_players(&self, seen: &[u8], edit: impl FnOnce(&[u8]) -> Vec<u8>) -> Result<()> {
        let mut blocks: Blocks = config::load(self.blocks)?;
        let block = blocks.of(self.game_dir).cloned();
        let was = blocks.players_part(self.game_dir, seen);
        let players = edit(&was);
        let Some(block) = block.filter(|_| was != seen) else {
            return override_cfg::replace(&self.game_dir.join(OVERRIDE_FILE), seen, &players);
        };
        // A file the block fits in is one that can be edited, so this is not expected to fail.
        let (new, written) = block::with_block(&players, &block.written.settings)
            .map_err(|_| Error::OverrideChanged)?;
        override_cfg::replace(&self.game_dir.join(OVERRIDE_FILE), seen, &new)?;
        let block = Block {
            written,
            players: hash(&players),
            ..block
        };
        blocks.put(self.blocks, self.game_dir, Some(block))
    }
}

fn settings_of(active: &[Active]) -> Vec<Setting> {
    let settings: Vec<&[Setting]> = active
        .iter()
        .map(|a| a.version.record.settings.as_slice())
        .collect();
    block::combine(&settings).0
}

/// What `override.cfg` is to be.
struct Wanted {
    /// `None` for no file.
    bytes: Option<Vec<u8>>,
    written: Written,
}

impl Wanted {
    fn of(players: &[u8], created: bool, active: &[Active]) -> Result<Self> {
        // The caller has tried the player's part with more settings than these.
        let (bytes, written) =
            block::with_block(players, &settings_of(active)).map_err(|_| Error::OverrideChanged)?;
        let nothing = created && written.settings.is_empty() && block::sets_nothing(players);
        Ok(Self {
            bytes: (!nothing).then_some(bytes),
            written,
        })
    }
}

/// The player's settings that the block gives another value.
fn hidden_by(written: &Written) -> Vec<String> {
    written
        .hidden
        .iter()
        .filter(|own| {
            let mut set = written.settings.iter();
            set.any(|s| s.path == own.path && !block::same_value(&s.value, &own.value))
        })
        .map(|own| own.path.clone())
        .collect()
}

#[cfg(all(test, windows))]
mod tests;
