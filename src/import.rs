//! Reads an export (see `export`) and adds what it holds to the library. Nothing is deleted or
//! replaced.
//!
//! `inspect` checks the whole archive from its headers. `stage` unpacks it into a folder of its
//! own inside each destination folder. `commit` renames those into place under the session lock.
//! Until `commit`, the library is as it was.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File, TryLockError};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::added::Added;
use crate::archive;
use crate::config::{self, Versioned};
use crate::dropbox::{self, FileKind};
use crate::error::{Error, Result};
use crate::export::{self, Counts, Manifest, Section, Settings};
use crate::folders::Folders;
use crate::game::{self, MusicPlace};
use crate::link::{self, LinkKind};
use crate::pilots;
use crate::profiles::{self, Profiles};
use crate::script_mod;
use crate::session::{Locked, Session};
use crate::store::{self, StoreMod};
use crate::text;

/// The start of the name of a folder an import unpacks into. Library listings pass over it.
pub(crate) const STAGING_PREFIX: &str = ".ndiv-import-";
const STAGING_LOCK: &str = ".lock";
/// Inside the staging folder, so that the staging folder never looks like a pilot or a mod.
const STAGING_ITEMS: &str = "items";
pub(crate) const CHUNK: usize = 1024 * 1024;
const SPACE_MARGIN: u64 = 64 * 1024 * 1024;
const HEADERS: [&str; 6] = [
    "manifest.json",
    "settings.json",
    "profiles.json",
    "added.json",
    "folders.json",
    "pilot_folders.json",
];

struct Entry {
    index: usize,
    section: Section,
    /// The `/`-separated path under the section's folder.
    rel: String,
    size: u64,
}

impl Entry {
    fn top(&self) -> &str {
        self.rel.split('/').next().unwrap_or_default()
    }
}

/// An export that has passed every check that needs no unpacking.
pub struct Archive {
    zip: zip::ZipArchive<File>,
    path: PathBuf,
    size: u64,
    manifest: Manifest,
    settings: Settings,
    profiles: Profiles,
    added: Added,
    folders: Folders,
    pilot_folders: Folders,
    entries: Vec<Entry>,
}

impl Archive {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The size of the file.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// What the archive holds, counted from its entries.
    pub fn contents(&self) -> Counts {
        let tops = |section| {
            self.entries
                .iter()
                .filter(|e| e.section == section)
                .map(Entry::top)
                .collect::<BTreeSet<_>>()
        };
        Counts {
            script_mods: tops(Section::ScriptMods).len(),
            mods: tops(Section::Mods).len(),
            pilots: tops(Section::Pilots)
                .into_iter()
                .map(pilot_key)
                .collect::<BTreeSet<_>>()
                .len(),
            user_files: self
                .entries
                .iter()
                .filter(|e| e.section == Section::UserFiles)
                .count(),
            profiles: self.profiles.names().len(),
        }
    }

    /// What the archive holds, by name: a mod by its file or folder, a mod with code by its id.
    pub fn items(&self) -> Vec<(Kind, String)> {
        let found: BTreeSet<(u8, String)> = self
            .entries
            .iter()
            .filter_map(|e| match e.section {
                Section::Mods => Some((0, e.top().to_owned())),
                Section::ScriptMods => Some((1, e.top().to_owned())),
                Section::Pilots => Some((2, pilot_name(e.top()))),
                Section::UserFiles => Some((3, e.rel.clone())),
                Section::EditBackups => None,
            })
            .collect();
        let kinds = [Kind::Mod, Kind::CodeMod, Kind::Pilot, Kind::UserFile];
        let profiles = self.profiles.names().into_iter();
        found
            .into_iter()
            .map(|(kind, name)| (kinds[usize::from(kind)], name))
            .chain(profiles.map(|name| (Kind::Profile, name.to_owned())))
            .collect()
    }
}

/// The name of the pilot an entry at the top of a pilots folder belongs to, in lower case.
fn pilot_key(top: &str) -> String {
    pilot_name(top).to_lowercase()
}

fn pilot_name(top: &str) -> String {
    let path = Path::new(top);
    let model = path.extension().is_some_and(|e| {
        game::PILOT_MODEL_EXTENSIONS
            .iter()
            .any(|m| e.eq_ignore_ascii_case(m))
    });
    let name = match path.file_stem() {
        Some(stem) if model => stem.to_string_lossy(),
        _ => top.into(),
    };
    name.into_owned()
}

fn refuse(message: impl Into<String>) -> Error {
    Error::Import(message.into())
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn damaged(path: &Path, why: impl std::fmt::Display) -> Error {
    log::warn!("import: {}: {why}", path.display());
    refuse(text::import_damaged(&file_label(path)))
}

/// Reads the archive's list of entries and its headers, and refuses anything an import would not
/// write. Writes nothing.
pub fn inspect(path: &Path) -> Result<Archive> {
    let file = File::open(path).map_err(Error::io(path))?;
    let size = file.metadata().map_err(Error::io(path))?.len();
    let mut zip = archive::open_reader_within(file, path, export::MAX_ENTRIES).map_err(|e| {
        if matches!(e, Error::Zip { .. }) {
            damaged(path, e)
        } else {
            e
        }
    })?;

    if zip.index_for_name("manifest.json").is_none() {
        return Err(refuse(text::import_not_export()));
    }
    let manifest = header_value(&mut zip, path, "manifest.json")?;
    if manifest["format"] != export::FORMAT {
        return Err(refuse(text::import_not_export()));
    }
    let manifest: Manifest = versioned(path, manifest)?;
    let settings = header_value(&mut zip, path, "settings.json")?;
    let settings: Settings = serde_json::from_value(settings).map_err(|e| damaged(path, e))?;
    let profiles = header_value(&mut zip, path, "profiles.json")?;
    let profiles: Profiles = versioned(path, profiles)?;
    let added = header_value(&mut zip, path, "added.json")?;
    let added: Added = versioned(path, added)?;
    let folders: Folders = if zip.index_for_name("folders.json").is_some() {
        let folders = header_value(&mut zip, path, "folders.json")?;
        versioned(path, folders)?
    } else {
        Folders::default()
    };
    let pilot_folders: Folders = if zip.index_for_name("pilot_folders.json").is_some() {
        let pilot_folders = header_value(&mut zip, path, "pilot_folders.json")?;
        versioned(path, pilot_folders)?
    } else {
        Folders::default()
    };

    let entries = entries(&mut zip, path)?;
    check_sections(&entries)?;
    check_profile_names(path, &profiles)?;
    Ok(Archive {
        zip,
        path: path.to_path_buf(),
        size,
        manifest,
        settings,
        profiles: profiles.without_scripts(),
        added,
        folders,
        pilot_folders,
        entries,
    })
}

/// Whether a dropped zip is an export, or has a `manifest.json` too damaged to tell.
pub(crate) fn may_be_export<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, path: &Path) -> bool {
    zip.index_for_name("manifest.json").is_some()
        && header_value(zip, path, "manifest.json")
            .map_or(true, |manifest| manifest["format"] == export::FORMAT)
}

fn header_value<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    path: &Path,
    name: &str,
) -> Result<Value> {
    let mut entry = zip.by_name(name).map_err(|e| damaged(path, e))?;
    let bytes = archive::read_entry(&mut entry, config::MAX_CONFIG_BYTES)
        .map_err(|e| damaged(path, e.into_error(path, name)))?;
    serde_json::from_slice(&bytes).map_err(|e| damaged(path, e))
}

fn versioned<T: Versioned>(path: &Path, value: Value) -> Result<T> {
    let found = value.get("version").and_then(Value::as_u64);
    match found {
        Some(found) if found > u64::from(T::VERSION) => Err(refuse(text::import_newer())),
        Some(1..) => serde_json::from_value(value).map_err(|e| damaged(path, e)),
        _ => Err(damaged(path, "no usable version")),
    }
}

/// A name Windows reads as a device, whatever its extension.
fn is_device_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|port| {
            stem.strip_prefix(port)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        })
}

pub(crate) fn is_writable_name(name: &str) -> bool {
    archive::is_safe_name(name)
        && name.split('/').all(|part| {
            link::is_plain_name(part)
                && !is_device_name(part)
                && !part
                    .chars()
                    .any(|c| c.is_control() || r#"<>"|?*"#.contains(c))
        })
}

/// The paths an archive has named so far: lower case path to the spelling first seen and whether it
/// is a folder. Windows ignores case, so two spellings would be written to one place.
#[derive(Default)]
pub(crate) struct Names(HashMap<String, (String, bool)>);

impl Names {
    /// Takes in a file and the folders above it. False when it can't be written beside the others.
    pub(crate) fn add_file(&mut self, name: &str) -> bool {
        let ends = name.match_indices('/').map(|(at, _)| at);
        ends.chain([name.len()]).all(|end| {
            let prefix = &name[..end];
            let folder = end < name.len();
            let known = self
                .0
                .entry(prefix.to_lowercase())
                .or_insert_with(|| (prefix.to_owned(), folder));
            known.0 == prefix && known.1 == folder
        })
    }
}

/// Whether an entry is a plain file or folder that can be read.
pub(crate) fn is_plain_entry<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> bool {
    let kind = entry.unix_mode().map_or(0, |mode| mode & 0o170_000);
    !entry.encrypted() && !entry.is_symlink() && matches!(kind, 0 | 0o100_000 | 0o040_000)
}

/// Every file entry outside the headers, with its name checked.
fn entries(zip: &mut zip::ZipArchive<File>, path: &Path) -> Result<Vec<Entry>> {
    let mut found = Vec::new();
    let mut seen = Names::default();
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index).map_err(|e| damaged(path, e))?;
        let name = entry.name().map_err(|e| damaged(path, e))?.into_owned();
        let trimmed = name.strip_suffix('/').unwrap_or(&name);
        if !is_writable_name(trimmed) || !is_plain_entry(&entry) {
            return Err(refuse(text::import_unsafe(&name)));
        }
        if name.ends_with('/') || HEADERS.contains(&name.as_str()) {
            continue;
        }
        if !entry.is_file() || !seen.add_file(&name) {
            return Err(refuse(text::import_unsafe(&name)));
        }
        let (section, rel) = name
            .split_once('/')
            .and_then(|(top, rel)| {
                let section = match top {
                    "mods" => Section::Mods,
                    "script_mods" => Section::ScriptMods,
                    "pilots" => Section::Pilots,
                    "user_files" => Section::UserFiles,
                    "edit_backups" => Section::EditBackups,
                    _ => return None,
                };
                Some((section, rel))
            })
            .ok_or_else(|| refuse(text::import_unsafe(&name)))?;
        // A crash in the mod editor can leave other files among the backups. They are not copied.
        if section == Section::EditBackups && !is_backup(rel) {
            continue;
        }
        found.push(Entry {
            index,
            section,
            rel: rel.to_owned(),
            size: entry.size(),
        });
    }
    Ok(found)
}

fn is_backup(rel: &str) -> bool {
    rel.contains('/')
        && Path::new(rel)
            .extension()
            .is_some_and(|e| e == "orig" || e == "saved")
}

/// The shelf of the User Dropbox folder that `rel` is for, and its file name there.
fn shelf_of(rel: &str) -> (Option<&str>, &str) {
    match rel.rsplit_once('/') {
        Some((folder, name)) => (Some(folder), name),
        None => (None, rel),
    }
}

fn check_sections(entries: &[Entry]) -> Result<()> {
    let names: HashSet<String> = entries
        .iter()
        .map(|e| format!("{:?}/{}", e.section, e.rel.to_lowercase()))
        .collect();
    let no_game = Path::new("");
    let extension = |name: &str| {
        Path::new(name)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    };
    let model = |name: &str| game::PILOT_MODEL_EXTENSIONS.contains(&extension(name).as_str());
    let pilot_folders: HashSet<&str> = entries
        .iter()
        .filter(|e| e.section == Section::Pilots)
        .filter_map(|e| e.rel.split_once('/'))
        .filter(|(_, rest)| !rest.contains('/') && model(rest))
        .map(|(top, _)| top)
        .collect();
    for entry in entries {
        let parts: Vec<&str> = entry.rel.split('/').collect();
        let fits = match (entry.section, parts.as_slice()) {
            (Section::ScriptMods, [id, _, rest @ ..]) => {
                !id.starts_with('.') && matches!(rest, ["package.json"] | ["files", _, ..])
            }
            (Section::Mods, [file]) => {
                extension(file) == game::ZIP_EXTENSION && !file.starts_with(STAGING_PREFIX)
            }
            (Section::Mods, [top, ..]) => {
                let manifest = format!("{top}/{}", game::MANIFEST_FILE).to_lowercase();
                !top.starts_with(STAGING_PREFIX)
                    && names.contains(&format!("{:?}/{manifest}", Section::Mods))
            }
            (Section::Pilots, [file]) => model(file),
            (Section::Pilots, [top, ..]) => {
                !top.starts_with(STAGING_PREFIX) && pilot_folders.contains(top)
            }
            (Section::UserFiles, [_] | [_, _]) => {
                let (folder, name) = shelf_of(&entry.rel);
                let kind = dropbox::kind_of(Path::new(name));
                dropbox::library_shelves(no_game, no_game)
                    .find(|shelf| shelf.folder() == folder)
                    .zip(kind)
                    .is_some_and(|(shelf, kind)| shelf.accepts(kind))
            }
            (Section::EditBackups, _) => true,
            _ => false,
        };
        if !fits {
            return Err(refuse(text::import_unsafe(&entry.rel)));
        }
    }
    Ok(())
}

fn check_profile_names(path: &Path, profiles: &Profiles) -> Result<()> {
    let mut seen = HashSet::new();
    let fits = profiles.names().into_iter().all(|name| {
        !name.trim().is_empty()
            && name.chars().count() <= profiles::MAX_NAME
            && seen.insert(name.to_lowercase())
    });
    if fits {
        Ok(())
    } else {
        Err(damaged(path, "unusable profile names"))
    }
}

/// The folders an import writes into, as the settings have them now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    mods: PathBuf,
    script_mods: PathBuf,
    pilots: PathBuf,
    user_files: PathBuf,
    edit_backups: PathBuf,
    game_dir: Option<PathBuf>,
}

impl Destination {
    /// Refuses while the game runs, or when something an import changes could not be read.
    pub fn from_session(session: &Session) -> Result<Self> {
        if session.profiles.is_none()
            || session.added.is_none()
            || session.folders.is_none()
            || session.pilot_folders.is_none()
            || !session.config_read
        {
            return Err(refuse(text::import_unread()));
        }
        if session.game_running() {
            return Err(Error::GameRunning(text::import_running()));
        }
        let config = &session.config;
        let chosen = [
            &config.mods_source,
            &config.pilots_source,
            &config.user_dropbox_source,
        ];
        if let Some(away) = chosen.into_iter().flatten().find(|dir| !dir.is_dir()) {
            return Err(refuse(text::import_folder_away(&away.display())));
        }
        Ok(Self {
            mods: session.store.root().to_path_buf(),
            script_mods: session.paths.script_mods.clone(),
            pilots: config.pilots_dir(&session.paths),
            user_files: config.user_dropbox_dir(&session.paths),
            edit_backups: session.paths.edit_backups.clone(),
            game_dir: config.game_dir.clone(),
        })
    }

    fn root(&self, section: Section) -> &Path {
        match section {
            Section::Mods => &self.mods,
            Section::ScriptMods => &self.script_mods,
            Section::Pilots => &self.pilots,
            Section::UserFiles => &self.user_files,
            Section::EditBackups => &self.edit_backups,
        }
    }
}

/// `path`, or the nearest folder above it that is there.
fn existing(path: &Path) -> &Path {
    path.ancestors().find(|p| p.exists()).unwrap_or(path)
}

/// The bytes free on the drive that holds `path`, when that can be told.
pub fn free_space(path: &Path) -> Option<u64> {
    let full = fs::canonicalize(existing(path)).ok()?;
    let full = full.to_string_lossy().to_lowercase();
    let full = full.trim_start_matches(r"\\?\");
    sysinfo::Disks::new_with_refreshed_list()
        .ok()?
        .iter()
        .filter(|disk| full.starts_with(&disk.mount_point().to_string_lossy().to_lowercase()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

fn drive_of(path: &Path) -> String {
    match path.components().next() {
        Some(std::path::Component::Prefix(prefix)) => {
            prefix.as_os_str().to_string_lossy().into_owned()
        }
        _ => path.display().to_string(),
    }
}

/// Counts what will be skipped too, which is more than is needed and never less.
fn check_space(
    entries: &[Entry],
    to: &Destination,
    free: impl Fn(&Path) -> Option<u64>,
) -> Result<()> {
    let mut needed: Vec<(PathBuf, u64)> = Vec::new();
    let mut add = |folder: &Path, bytes: u64| {
        let folder = existing(folder);
        match needed
            .iter_mut()
            .find(|(known, _)| known == folder || link::same_volume(known, folder))
        {
            Some((_, total)) => *total = total.saturating_add(bytes),
            None => needed.push((folder.to_path_buf(), bytes)),
        }
    };
    for entry in entries {
        let root = to.root(entry.section);
        add(root, entry.size);
        if let Some(game) = &to.game_dir
            && match entry.section {
                Section::Mods | Section::UserFiles => {
                    LinkKind::into_dir(false, existing(root), existing(game)) == LinkKind::Copy
                }
                // Pilots are switched on by a junction, which takes no space.
                Section::Pilots => !link::holds_links(true, existing(game)),
                _ => false,
            }
        {
            add(game, entry.size);
        }
    }
    needed
        .into_iter()
        .try_for_each(|(folder, bytes)| check_free(&folder, bytes, &free))
}

/// Refuses when `folder`'s drive lacks room for `bytes` and a margin.
pub(crate) fn check_free(
    folder: &Path,
    bytes: u64,
    free: impl Fn(&Path) -> Option<u64>,
) -> Result<()> {
    let bytes = bytes.saturating_add(SPACE_MARGIN);
    match free(folder) {
        Some(free) if free < bytes => Err(refuse(text::import_no_space(
            &text::size(bytes),
            &drive_of(folder),
            &text::size(free),
        ))),
        _ => Ok(()),
    }
}

/// A folder inside a destination folder that an import unpacks into, so that putting it in place
/// is a rename. Dropping it deletes what is left in it.
pub(crate) struct Staging {
    /// Held while the import runs, so that a later one knows this folder is not left over.
    lock: Option<File>,
    folder: Option<tempfile::TempDir>,
    pub(crate) items: PathBuf,
    /// The destination folder, when this made it.
    made: Option<PathBuf>,
}

impl Staging {
    pub(crate) fn new(root: &Path) -> Result<Self> {
        let made = (!root.exists()).then(|| root.to_path_buf());
        fs::create_dir_all(root).map_err(Error::io(root))?;
        clear_leftovers(root);
        let folder = tempfile::Builder::new()
            .prefix(STAGING_PREFIX)
            .tempdir_in(root)
            .map_err(Error::io(root))?;
        let path = folder.path().join(STAGING_LOCK);
        let lock = link::create_new_file(&path)?;
        lock.lock().map_err(Error::io(&path))?;
        let items = link::ensure_dir(folder.path(), STAGING_ITEMS)?;
        Ok(Self {
            lock: Some(lock),
            folder: Some(folder),
            items,
            made,
        })
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        self.lock = None;
        self.folder = None;
        if let Some(root) = &self.made {
            // Fails, as it should, once something has been put in it.
            let _ = fs::remove_dir(root);
        }
    }
}

/// Deletes the staging folders of imports that were cut short.
fn clear_leftovers(root: &Path) {
    let Ok(listing) = fs::read_dir(root) else {
        return;
    };
    for entry in listing.flatten() {
        let path = entry.path();
        let ours = entry
            .file_name()
            .to_string_lossy()
            .starts_with(STAGING_PREFIX);
        if !ours || link::is_reparse_or_symlink(&path) || !path.is_dir() {
            continue;
        }
        let removed = match File::open(path.join(STAGING_LOCK)) {
            Ok(lock) => match lock.try_lock() {
                Ok(()) => {
                    drop(lock);
                    fs::remove_dir_all(&path)
                }
                Err(TryLockError::WouldBlock) => continue,
                Err(TryLockError::Error(e)) => Err(e),
            },
            Err(_) => fs::remove_dir(&path),
        };
        if let Err(e) = removed {
            log::warn!("import: could not remove {}: {e}", path.display());
        }
    }
}

/// An archive unpacked beside the folders it goes into.
pub struct Staged {
    archive: Archive,
    to: Destination,
    folders: Vec<(Section, Staging)>,
}

impl Staged {
    fn items(&self, section: Section) -> Option<&Path> {
        self.folders
            .iter()
            .find(|(s, _)| *s == section)
            .map(|(_, staging)| staging.items.as_path())
    }

    /// The id and version folder of each version of a mod with code.
    fn script_versions(&self) -> BTreeSet<(String, String)> {
        let entries = self.archive.entries.iter();
        entries
            .filter(|e| e.section == Section::ScriptMods)
            .filter_map(|e| {
                let mut parts = e.rel.split('/');
                Some((parts.next()?.to_owned(), parts.next()?.to_owned()))
            })
            .collect()
    }

    fn tops(&self, section: Section) -> BTreeSet<String> {
        self.archive
            .entries
            .iter()
            .filter(|e| e.section == section)
            .map(|e| e.top().to_owned())
            .collect()
    }
}

/// Unpacks the archive. `free` tells the bytes free on a folder's drive. `step` gets the section
/// and the bytes done and in all, and returns false to cancel, which gives `Ok(None)`. The
/// library is not changed.
pub fn stage(
    mut archive: Archive,
    to: &Destination,
    free: impl Fn(&Path) -> Option<u64>,
    mut step: impl FnMut(Section, u64, u64) -> bool,
) -> Result<Option<Staged>> {
    check_space(&archive.entries, to, free)?;
    let total = archive.entries.iter().map(|e| e.size).sum();
    let mut folders: Vec<(Section, Staging)> = Vec::new();
    let mut buffer = vec![0; CHUNK];
    let mut done = 0;
    for entry in &archive.entries {
        if !step(entry.section, done, total) {
            return Ok(None);
        }
        let at = match folders.iter().position(|(s, _)| *s == entry.section) {
            Some(at) => at,
            None => {
                folders.push((entry.section, Staging::new(to.root(entry.section))?));
                folders.len() - 1
            }
        };
        let items = &folders[at].1.items;
        let (parent, name) = shelf_of(&entry.rel);
        let parent = match parent {
            Some(parent) => link::ensure_dir(items, parent)?,
            None => items.clone(),
        };
        let out = link::child(&parent, name)?;
        let mut file = link::create_new_file(&out)?;
        let mut source = archive
            .zip
            .by_index(entry.index)
            .map_err(|e| damaged(&archive.path, e))?;
        let mut copied = 0;
        loop {
            let read = source
                .read(&mut buffer)
                .map_err(|e| damaged(&archive.path, e))?;
            if read == 0 {
                break;
            }
            copied += read as u64;
            if copied > entry.size {
                break;
            }
            file.write_all(&buffer[..read]).map_err(Error::io(&out))?;
            done += read as u64;
            if !step(entry.section, done, total) {
                return Ok(None);
            }
        }
        if copied != entry.size {
            return Err(damaged(&archive.path, format!("{}: wrong size", entry.rel)));
        }
    }
    let staged = Staged {
        archive,
        to: to.clone(),
        folders,
    };
    check_staged(&staged)?;
    Ok(Some(staged))
}

fn check_staged(staged: &Staged) -> Result<()> {
    let path = &staged.archive.path;
    if let Some(items) = staged.items(Section::Mods) {
        for top in staged.tops(Section::Mods) {
            store::read_manifest(&items.join(top)).map_err(|e| damaged(path, e))?;
        }
    }
    if let Some(items) = staged.items(Section::ScriptMods) {
        // This also marks each as not accepted, while it is still outside the library.
        for (id, release) in staged.script_versions() {
            let dir = items.join(&id).join(&release);
            if script_mod::take_in(&dir).is_none() {
                let why = format!("script_mods/{id}/{release} is not a mod the manager takes");
                return Err(damaged(path, why));
            }
        }
    }
    if let Some(items) = staged.items(Section::Pilots) {
        for top in staged.tops(Section::Pilots) {
            if !pilots::is_library_pilot(&items.join(&top)) {
                return Err(damaged(path, format!("{top} is not a pilot")));
            }
        }
    }
    Ok(())
}

/// Where the archive's profiles and ticks go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Merge,
    /// A new profile of this name takes the ticks of the archive's active one, and becomes
    /// active. No other profile and no setting changes.
    NewProfile(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Mod,
    Pilot,
    UserFile,
    Profile,
    CodeMod,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub mods: usize,
    pub script_mods: usize,
    pub pilots: usize,
    pub user_files: usize,
    pub profiles: usize,
    /// What was here already, and was left as it was.
    pub skipped: Vec<(Kind, String)>,
    /// Mods that gained a version, by name, with the version still in use.
    pub kept: Vec<(String, String)>,
    /// What was to be switched on and was not.
    pub not_on: Vec<String>,
}

/// The renames made so far, so that they can be undone.
#[derive(Default)]
struct Moves(Vec<(PathBuf, PathBuf)>);

impl Moves {
    /// The caller has seen that nothing is at `to`: a rename would replace a file there.
    fn put(&mut self, from: PathBuf, to: PathBuf) -> Result<()> {
        fs::rename(&from, &to).map_err(Error::io(&to))?;
        self.0.push((from, to));
        Ok(())
    }

    fn undo(&mut self) {
        for (from, to) in self.0.drain(..).rev() {
            if let Err(e) = fs::rename(&to, &from) {
                log::error!("import: could not take back {}: {e}", to.display());
            }
        }
    }
}

fn taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// The names in `dir`, which may not be there.
fn names_in(dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io(dir)(e)),
    };
    listing
        .map(|entry| {
            let entry = entry.map_err(Error::io(dir))?;
            Ok((
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            ))
        })
        .collect()
}

/// What the renames did, for the writes and switches that follow.
#[derive(Default)]
struct Placed {
    report: Report,
    /// Versions to keep in use, by mod id.
    pins: BTreeMap<String, String>,
    /// Ids that had no version installed before.
    new_ids: BTreeSet<String>,
    /// Versions of mods with code to keep in use, and the ids of those that were not here.
    script_pins: BTreeMap<String, String>,
    new_scripts: BTreeSet<String>,
    /// Pilot names and user file paths that were added, as the archive spells them.
    pilots: Vec<String>,
    files: Vec<String>,
}

fn place(staged: &Staged, session: &Session, adopting: bool, moves: &mut Moves) -> Result<Placed> {
    let mut placed = Placed::default();
    let before = session.store.scan()?;
    let installed = |id: &str| before.mods.iter().any(|m| m.manifest.id == id);
    let mut in_use = session.store.scan()?;
    in_use.choose(&session.config.mod_versions);

    // Before the mods, so that a crash never leaves a mod without its backups.
    if let Some(items) = staged.items(Section::EditBackups) {
        for id in staged.tops(Section::EditBackups) {
            let to = link::child(&staged.to.edit_backups, &id)?;
            if !installed(&id) && !taken(&to) {
                moves.put(items.join(&id), to)?;
            }
        }
    }

    if let Some(items) = staged.items(Section::Pilots) {
        let mut here = HashSet::new();
        for (name, path) in names_in(&staged.to.pilots)? {
            here.insert(if path.is_dir() {
                name.to_lowercase()
            } else {
                pilot_key(&name)
            });
        }
        if let Some(game) = &staged.to.game_dir {
            for (name, _) in names_in(&game::pilots_dir(game))? {
                here.insert(name.to_lowercase());
            }
        }
        let mut pilots = BTreeMap::<String, Vec<String>>::new();
        for top in staged.tops(Section::Pilots) {
            pilots.entry(pilot_key(&top)).or_default().push(top);
        }
        for (key, tops) in pilots {
            let first = &tops[0];
            let name = if items.join(first).is_dir() {
                first.clone()
            } else {
                Path::new(first)
                    .file_stem()
                    .map_or_else(|| first.clone(), |s| s.to_string_lossy().into_owned())
            };
            if here.contains(&key) || tops.iter().any(|t| taken(&staged.to.pilots.join(t))) {
                placed.report.skipped.push((Kind::Pilot, name));
                continue;
            }
            for top in &tops {
                let to = link::child(&staged.to.pilots, top)?;
                moves.put(items.join(top), to)?;
            }
            placed.report.pilots += 1;
            placed.pilots.push(name);
        }
    }

    if let Some(items) = staged.items(Section::UserFiles) {
        let mut in_game = HashSet::new();
        for shelf in session.shelves() {
            for file in shelf.list()? {
                let name = file.name.to_lowercase();
                in_game.insert(match shelf.folder() {
                    Some(folder) => format!("{folder}/{name}"),
                    None => name,
                });
            }
        }
        for entry in &staged.archive.entries {
            if entry.section != Section::UserFiles {
                continue;
            }
            let (folder, name) = shelf_of(&entry.rel);
            let mut dir = staged.to.user_files.clone();
            if let Some(folder) = folder {
                dir.push(folder);
                if link::is_reparse_or_symlink(&dir) {
                    return Err(link::unsafe_path(&staged.to.user_files, folder));
                }
                fs::create_dir_all(&dir).map_err(Error::io(&dir))?;
            }
            let to = link::child(&dir, name)?;
            if taken(&to) || in_game.contains(&entry.rel.to_lowercase()) {
                placed
                    .report
                    .skipped
                    .push((Kind::UserFile, entry.rel.clone()));
                continue;
            }
            moves.put(items.join(&entry.rel), to)?;
            placed.report.user_files += 1;
            placed.files.push(entry.rel.clone());
        }
    }

    if let Some(items) = staged.items(Section::Mods) {
        let mut added: Vec<StoreMod> = Vec::new();
        for top in staged.tops(Section::Mods) {
            let from = items.join(&top);
            let (manifest, kind) = store::read_manifest(&from)?;
            let (id, version) = (manifest.id.clone(), manifest.version.clone());
            if before.has(&id, &version)
                || added
                    .iter()
                    .any(|m| m.manifest.id == id && m.is_version(&version))
            {
                let label = format!("{} {version}", manifest.name);
                placed.report.skipped.push((Kind::Mod, label));
                continue;
            }
            let to = session.store.free_path(&top, kind, &version)?;
            moves.put(from, to.clone())?;
            placed.report.mods += 1;
            match in_use.mods.iter().find(|m| m.manifest.id == id) {
                Some(current) if !adopting => {
                    let current = &current.manifest;
                    if placed
                        .pins
                        .insert(id.clone(), current.version.clone())
                        .is_none()
                    {
                        let kept = (current.name.clone(), current.version.clone());
                        placed.report.kept.push(kept);
                    }
                }
                Some(_) => {}
                None => {
                    placed.new_ids.insert(id);
                }
            }
            added.push(StoreMod {
                manifest,
                kind,
                path: to,
            });
        }
    }

    if let Some(items) = staged.items(Section::ScriptMods) {
        let (here, _) = session.script_library().scan()?;
        let mut gained = BTreeSet::new();
        for (id, release) in staged.script_versions() {
            let known = here.iter().find(|m| m.id == id);
            let folder = staged.to.script_mods.join(&id);
            if known.is_some_and(|m| m.version(&release).is_some()) || taken(&folder.join(&release))
            {
                let label = format!("{id} {release}");
                placed.report.skipped.push((Kind::CodeMod, label));
                continue;
            }
            fs::create_dir_all(&staged.to.script_mods)
                .map_err(Error::io(&staged.to.script_mods))?;
            let folder = link::ensure_dir(&staged.to.script_mods, &id)?;
            let to = link::child(&folder, &release)?;
            moves.put(items.join(&id).join(&release), to)?;
            gained.insert(id.clone());
            match known {
                Some(m) => {
                    let used = m.in_use(&session.config.script_versions);
                    let release = used.record.release.clone();
                    placed.script_pins.insert(id, release);
                }
                None => {
                    placed.new_scripts.insert(id);
                }
            }
        }
        placed.report.script_mods = gained.len();
    }
    Ok(placed)
}

/// An install that nothing has been set up in takes the archive's profiles and settings whole.
fn is_untouched(session: &Session) -> bool {
    session.profiles.as_ref().is_some_and(|p| {
        p.names() == [profiles::DEFAULT_NAME] && p.enabled().is_empty() && p.scripts().is_empty()
    }) && session.config.mod_versions.is_empty()
}

fn merge_dates(into: &mut Added, from: &Added) {
    for (into, from) in [
        (&mut into.mods, &from.mods),
        (&mut into.pilots, &from.pilots),
        (&mut into.localizations, &from.localizations),
        (&mut into.music, &from.music),
        (&mut into.decals, &from.decals),
    ] {
        for (key, date) in from {
            into.entry(key.clone()).or_insert(*date);
        }
    }
}

/// Writes added.json, config.json and, last, profiles.json: until that one is written, a retry
/// after a crash still finds the install untouched.
fn save_state(session: &Locked) -> Result<()> {
    session.save_added()?;
    session.save_folders()?;
    session.save_pilot_folders()?;
    session.save_config()?;
    session.save_profiles()
}

/// Puts the staged files into the library, merges the profiles, settings and dates, and switches
/// on what was on. When this fails, the library and the settings are as they were.
pub fn commit(staged: Staged, target: Target, session: &mut Locked) -> Result<Report> {
    if Destination::from_session(session)? != staged.to {
        return Err(refuse(text::import_folders_changed()));
    }
    let untouched = is_untouched(session);
    let adopting = untouched && target == Target::Merge;
    let archive = &staged.archive;
    let mut profiles = session.profiles.clone().ok_or(Error::ProfilesUnread)?;
    let new_profile = match &target {
        Target::Merge => None,
        Target::NewProfile(name) => Some(profiles.check_name(name, None).map_err(refuse)?),
    };

    let mut moves = Moves::default();
    let mut placed = match place(&staged, session, adopting, &mut moves) {
        Ok(placed) => placed,
        Err(e) => {
            moves.undo();
            return Err(e);
        }
    };

    let ticked_before = profiles.enabled().clone();
    let report = &mut placed.report;
    match new_profile {
        Some(name) => {
            profiles.add(&name, archive.profiles.enabled().clone());
            profiles.select(&name);
            report.profiles = 1;
        }
        None if untouched => {
            report.profiles = archive
                .profiles
                .names()
                .into_iter()
                .filter(|name| profiles.ticks(name) != archive.profiles.ticks(name))
                .count();
            profiles = archive.profiles.clone();
        }
        None => {
            for name in archive.profiles.names() {
                if profiles.check_name(name, None).is_ok() {
                    let ticks = archive.profiles.ticks(name).cloned();
                    profiles.add(name, ticks.unwrap_or_default());
                    report.profiles += 1;
                } else {
                    report.skipped.push((Kind::Profile, name.to_owned()));
                }
            }
        }
    }
    let ticks_changed = *profiles.enabled() != ticked_before;

    let mut config = session.config.clone();
    for (id, version) in &archive.settings.mod_versions {
        if adopting || placed.new_ids.contains(id) {
            config.mod_versions.insert(id.clone(), version.clone());
        }
    }
    config.mod_versions.extend(placed.pins.clone());
    for (id, release) in &archive.settings.script_versions {
        if placed.new_scripts.contains(id) {
            config.script_versions.insert(id.clone(), release.clone());
        }
    }
    config.script_versions.extend(placed.script_pins.clone());
    if adopting {
        config.theme = archive.settings.theme;
        config.language = archive.settings.language;
        config.rpm = archive.settings.rpm;
        config.mod_editor = archive.settings.mod_editor;
    }
    let mut added = session.added.clone().unwrap_or_default();
    merge_dates(&mut added, &archive.added);
    let mut folders = session.folders.clone().unwrap_or_default();
    folders.merge(&archive.folders);
    let mut pilot_folders = session.pilot_folders.clone().unwrap_or_default();
    pilot_folders.merge(&archive.pilot_folders);

    let old_config = std::mem::replace(&mut session.config, config);
    let old_profiles = session.profiles.replace(profiles);
    let old_added = session.added.replace(added);
    let old_folders = session.folders.replace(folders);
    let old_pilot_folders = session.pilot_folders.replace(pilot_folders);
    if let Err(e) = save_state(session) {
        session.config = old_config;
        session.profiles = old_profiles;
        session.added = old_added;
        session.folders = old_folders;
        session.pilot_folders = old_pilot_folders;
        if let Err(left) = save_state(session) {
            log::error!("import: could not write the settings back: {left}");
        }
        moves.undo();
        return Err(e);
    }

    record_pilots_library(&staged, session);
    switch_on(&staged, session, untouched, ticks_changed, &mut placed);
    Ok(placed.report)
}

/// Records a pilots folder that this import made, so that deleting all data takes it too. A failed
/// write only means the folder is kept and named then.
fn record_pilots_library(staged: &Staged, session: &Session) {
    let made = staged
        .folders
        .iter()
        .find(|(section, _)| *section == Section::Pilots)
        .and_then(|(_, staging)| staging.made.as_deref());
    let Some(library) = made.filter(|dir| taken(dir)) else {
        return;
    };
    let in_game = session.config.game_dir.as_deref().map(game::pilots_dir);
    if let Err(e) = pilots::record_made(library, in_game.as_deref(), &session.paths.pilots_made) {
        log::warn!("import: {e}");
    }
}

/// Switches on the pilots and user files that were on where the export was made, and links the
/// ticked mods. What cannot be switched on is listed, and the import stands.
fn switch_on(
    staged: &Staged,
    session: &Locked,
    untouched: bool,
    ticks_changed: bool,
    placed: &mut Placed,
) {
    let on = &staged.archive.manifest.on;
    let not_on = &mut placed.report.not_on;
    // In an untouched install every listed item of the archive is switched on, so that a second
    // try after a crash finishes the job.
    let wanted = |name: &str, added: &[String], held: &dyn Fn(&str) -> bool| {
        added.iter().any(|a| a.eq_ignore_ascii_case(name)) || (untouched && held(name))
    };
    let archive_pilots: HashSet<String> = staged
        .tops(Section::Pilots)
        .iter()
        .map(|t| pilot_key(t))
        .collect();
    let pilot_held = |name: &str| archive_pilots.contains(&name.to_lowercase());
    for name in &on.pilots {
        if !wanted(name, &placed.pilots, &pilot_held) {
            continue;
        }
        let set = session.pilots().map(|pilots| pilots.set(name, true));
        match set {
            Some(Ok(())) => {}
            Some(Err(e)) => not_on.push(format!("{name}: {e}")),
            None => not_on.push(name.clone()),
        }
    }
    let file_held = |rel: &str| {
        staged
            .archive
            .entries
            .iter()
            .any(|e| e.section == Section::UserFiles && e.rel.eq_ignore_ascii_case(rel))
    };
    for rel in &on.files {
        if !wanted(rel, &placed.files, &file_held) {
            continue;
        }
        let (folder, name) = shelf_of(rel);
        let place = MusicPlace::ALL
            .into_iter()
            .find(|p| p.folder().is_some() && p.folder() == folder)
            .unwrap_or(MusicPlace::Anywhere);
        let kind = dropbox::kind_of(Path::new(name)).unwrap_or(FileKind::Translation);
        match session
            .shelf(kind, place)
            .map(|shelf| shelf.set(name, true))
        {
            Some(Ok(())) => {}
            Some(Err(e)) => not_on.push(format!("{rel}: {e}")),
            None => not_on.push(rel.clone()),
        }
    }
    if !ticks_changed {
        return;
    }
    let ticked = session.enabled();
    if session.config.game_dir.is_none() {
        not_on.extend(ticked.iter().cloned());
        return;
    }
    match session.scan().and_then(|scan| session.sync(&scan.mods)) {
        Ok(sync) => not_on.extend(
            sync.apply
                .refused
                .iter()
                .chain(&sync.apply.failed)
                .map(|(name, why)| format!("{name}: {why}")),
        ),
        Err(e) => not_on.push(e.to_string()),
    }
}

/// The first of `base`, `base 2`, `base 3` and so on that no profile has.
pub fn free_profile_name(profiles: &Profiles, base: &str) -> String {
    std::iter::once(base.to_owned())
        .chain((2..1000).map(|n| format!("{base} {n}")))
        .find(|name| profiles.check_name(name, None).is_ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use zip::write::{SimpleFileOptions, ZipWriter};

    use super::*;
    use crate::config::{AppPaths, Config, LanguageChoice, ThemeChoice};
    use crate::export::Source;
    use crate::store::testutil::make_zip;

    fn put(path: &Path, bytes: impl AsRef<[u8]>) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn mod_json(id: &str, version: &str) -> String {
        format!(r#"{{"id":"{id}","name":"{id}","version":"{version}"}}"#)
    }

    /// A manager folder with a game folder inside it.
    fn manager(dir: &Path) -> Session {
        put(&dir.join("game/NDIV.exe"), "not a program");
        fs::create_dir_all(dir.join("game/mods")).unwrap();
        put(
            &dir.join("config.json"),
            serde_json::json!({"version": 2, "game_dir": dir.join("game")}).to_string(),
        );
        open(dir)
    }

    fn open(dir: &Path) -> Session {
        let (session, errors) = Session::open(AppPaths::in_dir(dir), dir);
        assert!(errors.is_empty(), "{errors:?}");
        session
    }

    /// A library with one of everything, two profiles, settings, and things switched on.
    fn full(dir: &Path) -> Session {
        let mut session = manager(dir);
        put(&dir.join("store/alpha/mod.json"), mod_json("alpha", "1.0"));
        put(&dir.join("store/alpha/data/g.json"), "{}");
        make_zip(&dir.join("store/bravo.zip"), "bravo", &[]);
        put(&dir.join("custom_pilots/Ace/Ace.glb"), "glb");
        put(&dir.join("custom_pilots/Loose.glb"), "glb");
        put(&dir.join("user_dropbox/el.po"), "po");
        put(&dir.join("user_dropbox/menu/m.ogg"), "ogg");
        put(&dir.join("user_dropbox/decals/d.png"), "png");
        put(&dir.join("edit_backups/alpha/data/g.json.orig"), "old");
        put(&dir.join("edit_backups/alpha/data/g.json.tmp"), "half");
        let mut locked = session.lock().unwrap();
        locked.config.theme = ThemeChoice::Dark;
        locked.config.language = LanguageChoice::En;
        locked.config.rpm = true;
        let profiles = locked.profiles.as_mut().unwrap();
        profiles.set("alpha", true);
        profiles.create("Heavy").unwrap();
        profiles.set("bravo", true);
        let added = locked.added.as_mut().unwrap();
        added.mods.insert("alpha".into(), 1000);
        added.pilots.insert("ace".into(), 2000);
        locked.save_config().unwrap();
        locked.save_profiles().unwrap();
        locked.save_added().unwrap();
        locked.pilots().unwrap().set("Ace", true).unwrap();
        locked.dropbox().unwrap().set("el.po", true).unwrap();
        locked.decals().unwrap().set("d.png", true).unwrap();
        drop(locked);
        session
    }

    fn export_of(session: &Session, dest: &Path) {
        export::write(&Source::from_session(session).unwrap(), dest, |_, _, _| {
            true
        })
        .unwrap()
        .unwrap();
    }

    fn plenty(_: &Path) -> Option<u64> {
        Some(u64::MAX)
    }

    fn try_import(session: &mut Session, zip: &Path, target: Target) -> Result<Report> {
        let archive = inspect(zip)?;
        let to = Destination::from_session(session)?;
        let staged = stage(archive, &to, plenty, |_, _, _| true)?.unwrap();
        commit(staged, target, &mut session.lock()?)
    }

    fn import(session: &mut Session, zip: &Path, target: Target) -> Report {
        try_import(session, zip, target).unwrap()
    }

    /// Every file and folder under `dir` with its bytes, but not the manager's log and lock.
    fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                let name = name.replace('\\', "/");
                if name.ends_with(".lock") {
                    continue;
                }
                if link::is_reparse_or_symlink(&path) {
                    found.insert(name, b"link".to_vec());
                } else if path.is_dir() {
                    found.insert(format!("{name}/"), Vec::new());
                    walk(root, &path, found);
                } else {
                    found.insert(name, fs::read(&path).unwrap());
                }
            }
        }
        let mut found = BTreeMap::new();
        walk(dir, dir, &mut found);
        found
    }

    /// What is under the library folders.
    fn library(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut found = tree(dir);
        found.retain(|name, _| {
            ["store/", "custom_pilots/", "user_dropbox/", "edit_backups/"]
                .iter()
                .any(|own| name.starts_with(own))
        });
        found
    }

    #[cfg(windows)]
    #[test]
    fn an_empty_manager_gets_the_whole_library_and_what_was_on() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to, zip) = (
            tmp.path().join("from"),
            tmp.path().join("to"),
            tmp.path().join("a.zip"),
        );
        export_of(&full(&from), &zip);
        let mut session = manager(&to);

        let report = import(&mut session, &zip, Target::Merge);

        assert_eq!(
            (
                report.mods,
                report.pilots,
                report.user_files,
                report.profiles
            ),
            (2, 2, 3, 2),
            "{report:?}"
        );
        assert_eq!(report.skipped, []);
        assert_eq!(report.not_on, Vec::<String>::new());
        let mut wanted = library(&from);
        // What the mod editor left behind is not copied.
        wanted.remove("edit_backups/alpha/data/g.json.tmp");
        assert_eq!(library(&to), wanted);
        let session = open(&to);
        let profiles = session.profiles.as_ref().unwrap();
        assert_eq!(profiles.names(), ["Default", "Heavy"]);
        assert_eq!(profiles.active(), "Heavy");
        assert_eq!(session.config.theme, ThemeChoice::Dark);
        assert_eq!(session.config.language, LanguageChoice::En);
        assert!(session.config.rpm);
        let added = session.added.as_ref().unwrap();
        assert_eq!((added.mods["alpha"], added.pilots["ace"]), (1000, 2000));
        let game = to.join("game");
        assert!(game.join("mods/alpha/mod.json").is_file());
        assert!(game.join("mods/bravo.zip").is_file());
        assert!(game.join("custom_pilots/Ace/Ace.glb").is_file());
        assert!(!game.join("custom_pilots/Loose").exists());
        assert!(game.join("user-dropbox/el.po").is_file());
        assert!(game.join("decals/d.png").is_file());
        assert!(!game.join("user-dropbox/menu/m.ogg").exists());
    }

    #[test]
    fn moved_folders_are_the_ones_written() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to, zip) = (
            tmp.path().join("from"),
            tmp.path().join("to"),
            tmp.path().join("a.zip"),
        );
        put(&from.join("store/alpha/mod.json"), mod_json("alpha", "1.0"));
        put(&from.join("custom_pilots/Ace.glb"), "glb");
        put(&from.join("user_dropbox/el.po"), "po");
        export_of(&open(&from), &zip);
        let moved = tmp.path().join("moved");
        for folder in ["mods", "pilots", "files"] {
            fs::create_dir_all(moved.join(folder)).unwrap();
        }
        put(
            &to.join("config.json"),
            serde_json::json!({
                "version": 2,
                "mods_source": moved.join("mods"),
                "pilots_source": moved.join("pilots"),
                "user_dropbox_source": moved.join("files"),
            })
            .to_string(),
        );

        import(&mut open(&to), &zip, Target::Merge);

        let written = tree(&moved);
        assert_eq!(
            written.keys().collect::<Vec<_>>(),
            [
                "files/",
                "files/el.po",
                "mods/",
                "mods/alpha/",
                "mods/alpha/mod.json",
                "pilots/",
                "pilots/Ace.glb",
            ]
        );
        assert!(!to.join("store").exists());
    }

    #[test]
    fn what_is_here_already_is_kept_and_listed_and_a_second_import_does_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to, zip) = (
            tmp.path().join("from"),
            tmp.path().join("to"),
            tmp.path().join("a.zip"),
        );
        put(&from.join("store/alpha/mod.json"), mod_json("alpha", "2.0"));
        put(&from.join("store/same/mod.json"), mod_json("same", "1.0"));
        put(&from.join("store/fresh/mod.json"), mod_json("fresh", "1.0"));
        put(&from.join("custom_pilots/ace/ace.glb"), "theirs");
        put(&from.join("user_dropbox/EL.po"), "theirs");
        put(&from.join("edit_backups/same/data/g.json.orig"), "theirs");
        let mut other = open(&from);
        {
            let mut locked = other.lock().unwrap();
            let profiles = locked.profiles.as_mut().unwrap();
            profiles.set("fresh", true);
            profiles.create("Theirs").unwrap();
            locked.save_profiles().unwrap();
        }
        export_of(&other, &zip);

        put(&to.join("store/alpha/mod.json"), mod_json("alpha", "1.0"));
        put(&to.join("store/same/mod.json"), mod_json("same", "1"));
        put(&to.join("custom_pilots/Ace.glb"), "mine");
        put(&to.join("user_dropbox/el.po"), "mine");
        let mut session = open(&to);
        {
            let mut locked = session.lock().unwrap();
            locked.profiles.as_mut().unwrap().set("same", true);
            locked.save_profiles().unwrap();
        }
        let before = library(&to);

        let report = import(&mut session, &zip, Target::Merge);

        assert_eq!(
            report.skipped,
            [
                (Kind::Pilot, "ace".to_owned()),
                (Kind::UserFile, "EL.po".to_owned()),
                (Kind::Mod, "same 1.0".to_owned()),
                (Kind::Profile, "Default".to_owned()),
            ]
        );
        assert_eq!((report.mods, report.profiles), (2, 1));
        assert_eq!(report.kept, [("alpha".to_owned(), "1.0".to_owned())]);
        let after = library(&to);
        for (name, bytes) in &before {
            assert_eq!(after.get(name), Some(bytes), "{name}");
        }
        assert!(
            after.contains_key("store/alpha (2.0)/mod.json"),
            "{after:?}"
        );
        assert!(after.contains_key("store/fresh/mod.json"));
        assert!(!after.keys().any(|k| k.starts_with("edit_backups/same")));
        let session = &mut open(&to);
        assert_eq!(session.config.mod_versions["alpha"], "1.0");
        let profiles = session.profiles.clone().unwrap();
        assert_eq!(profiles.active(), "Default");
        assert_eq!(profiles.names(), ["Default", "Theirs"]);
        assert_eq!(profiles.enabled().iter().collect::<Vec<_>>(), ["same"]);

        let second = import(session, &zip, Target::Merge);

        assert_eq!(
            (
                second.mods,
                second.pilots,
                second.user_files,
                second.profiles
            ),
            (0, 0, 0, 0),
            "{second:?}"
        );
        assert_eq!(library(&to), after);
        assert_eq!(session.profiles.as_ref(), Some(&profiles));
    }

    #[test]
    fn a_new_profile_takes_the_ticks_and_leaves_the_others_and_the_settings() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, to, zip) = (
            tmp.path().join("from"),
            tmp.path().join("to"),
            tmp.path().join("a.zip"),
        );
        export_of(&full(&from), &zip);
        let mut session = manager(&to);
        let before = session.config.clone();

        let taken = try_import(&mut session, &zip, Target::NewProfile("default".into()));
        assert!(matches!(taken, Err(Error::Import(_))));
        assert_eq!(library(&to), BTreeMap::new());
        let report = import(&mut session, &zip, Target::NewProfile("Friends".into()));

        assert_eq!(report.profiles, 1);
        let session = open(&to);
        let profiles = session.profiles.as_ref().unwrap();
        assert_eq!(profiles.names(), ["Default", "Friends"]);
        assert_eq!(profiles.active(), "Friends");
        assert_eq!(
            profiles.enabled().iter().collect::<Vec<_>>(),
            ["alpha", "bravo"]
        );
        assert!(profiles.ticks("Default").unwrap().is_empty());
        assert_eq!(session.config.theme, before.theme);
        assert_eq!(session.config.rpm, before.rpm);
    }

    /// A zip with these entries after the four headers, with `header` in place of one of them.
    /// Adds a folder as a mod with code that loads `A/A.gd` and saves a file beside it.
    fn add_code_mod(dir: &Path, session: &mut Session, release: &str, of: Option<&str>) -> String {
        let package = dir.join(format!("dropped/A v{release}"));
        put(
            &package.join("override.cfg"),
            "[autoload]\nA=\"*res://A/A.gd\"\n",
        );
        put(&package.join("A/A.gd"), release);
        let library = session.script_library();
        let staged = script_mod::inspect(&package).ok().unwrap();
        let staged = staged.stage(&library, plenty, |_, _| true);
        let staged = staged.ok().unwrap().unwrap();
        let mut locked = session.lock().unwrap();
        let added = locked.add_script_mod(&staged, of, "2026-12-29");
        added.ok().unwrap().added.id
    }

    fn in_game(session: &mut Session) -> Vec<String> {
        session.lock().unwrap().sync_scripts().unwrap().in_game
    }

    #[test]
    fn a_mod_with_code_comes_over_off_and_waits_for_the_disclaimer() {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut source = manager(from.path());
        let id = add_code_mod(from.path(), &mut source, "1.0", None);
        source.lock().unwrap().set_script_mod(&id, true).unwrap();
        let version = from.path().join("script_mods").join(&id).join("1.0");
        put(&version.join("files/A/preset.json"), "saved by the mod");
        let zip = from.path().join("out.zip");
        export_of(&source, &zip);

        let mut session = manager(to.path());
        let report = import(&mut session, &zip, Target::Merge);
        assert_eq!(report.script_mods, 1);
        let there = to.path().join("script_mods").join(&id).join("1.0");
        assert_eq!(
            fs::read_to_string(there.join("files/A/preset.json")).unwrap(),
            "saved by the mod"
        );
        assert!(session.profiles.as_ref().unwrap().scripts().is_empty());

        // Turned on by any route, it stays out until the disclaimer is accepted.
        session.lock().unwrap().set_script_mod(&id, true).unwrap();
        assert!(in_game(&mut session).is_empty());
        assert!(!to.path().join("game/A").exists());
        session.lock().unwrap().accept_script_mod(&id).unwrap();
        assert_eq!(in_game(&mut session), std::slice::from_ref(&id));

        let again = import(&mut session, &zip, Target::Merge);
        assert_eq!(again.script_mods, 0);
        assert!(
            again
                .skipped
                .contains(&(Kind::CodeMod, format!("{id} 1.0")))
        );
        assert_eq!(in_game(&mut session), [id]);
    }

    #[test]
    fn an_import_that_holds_a_mod_which_replaces_the_loader_is_taken_in() {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut source = manager(from.path());
        let package = from.path().join("dropped/Loader v1.0");
        put(
            &package.join("override.cfg"),
            "[autoload]\nMods=\"*res://L/L.gd\"\n",
        );
        put(&package.join("L/L.gd"), "x");
        let library = source.script_library();
        let staged = script_mod::inspect(&package).ok().unwrap();
        let staged = staged.stage(&library, plenty, |_, _| true);
        let staged = staged.ok().unwrap().unwrap();
        let mut locked = source.lock().unwrap();
        locked
            .add_script_mod(&staged, None, "2026-12-29")
            .ok()
            .unwrap();
        drop(locked);
        let zip = from.path().join("out.zip");
        export_of(&source, &zip);

        let mut session = manager(to.path());
        assert_eq!(import(&mut session, &zip, Target::Merge).script_mods, 1);
    }

    #[test]
    fn an_imported_version_does_not_take_over_from_the_one_in_use() {
        let (from, to) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut source = manager(from.path());
        let id = add_code_mod(from.path(), &mut source, "2.0", None);
        let zip = from.path().join("out.zip");
        export_of(&source, &zip);

        let mut session = manager(to.path());
        assert_eq!(add_code_mod(to.path(), &mut session, "1.0", None), id);
        session.lock().unwrap().set_script_mod(&id, true).unwrap();
        session.config.script_versions.clear();
        session.lock().unwrap().save_config().unwrap();
        assert_eq!(import(&mut session, &zip, Target::Merge).script_mods, 1);

        assert_eq!(session.config.script_versions[&id], "1.0");
        assert_eq!(in_game(&mut session), [id]);
        let script = fs::read_to_string(to.path().join("game/A/A.gd")).unwrap();
        assert_eq!(script, "1.0");
    }

    #[test]
    fn a_mod_with_code_that_a_dropped_package_could_not_be_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let mut session = manager(t.path());
        let before = tree(t.path());
        let record = |setting: &str, file: &str| {
            serde_json::json!({
                "version": 1, "name": "A", "release": "1.0",
                "settings": [{"path": setting, "value": "\"res://A/A.gd\""}],
                "files": {file: "0"},
            })
            .to_string()
        };
        let zip = t.path().join("bad.zip");
        for body in [
            record("rendering/driver/threads/thread_model", "A/A.gd"),
            record("autoload/A\nB", "A/A.gd"),
            record("autoload/A", "evil.exe"),
            record("autoload/A", "custom_pilots/a.gd"),
        ] {
            hostile(
                &zip,
                None,
                &[
                    ("script_mods/a/1.0/package.json", &body),
                    ("script_mods/a/1.0/files/A/A.gd", "a"),
                ],
            );
            assert!(
                try_import(&mut session, &zip, Target::Merge).is_err(),
                "{body}"
            );
            assert!(!t.path().join("script_mods/a").exists());
        }
        let after = tree(t.path());
        assert_eq!(after.get("game/A/"), before.get("game/A/"));
    }

    fn hostile(dest: &Path, header: Option<(&str, &str)>, entries: &[(&str, &str)]) {
        let mut zip = ZipWriter::new(File::create(dest).unwrap());
        let stored =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let manifest = serde_json::to_string(&Manifest {
            version: 1,
            format: export::FORMAT.into(),
            ..Manifest::default()
        })
        .unwrap();
        let headers = [
            ("manifest.json", manifest.as_str()),
            (
                "settings.json",
                r#"{"theme":"dark","language":"en","rpm":true,"mod_editor":true,"mod_versions":{},
                    "script_hashes":{"C:/g":{"x":"y"}},"game_dir":"C:/elsewhere"}"#,
            ),
            (
                "profiles.json",
                r#"{"version":1,"active":"Default","profiles":{"Default":[]}}"#,
            ),
            ("added.json", r#"{"version":1}"#),
        ];
        for (name, mut body) in headers {
            if let Some((replaced, with)) = header
                && replaced == name
            {
                body = with;
            }
            zip.start_file(name, stored).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        // Only exports with folders have these.
        if let Some((name @ ("folders.json" | "pilot_folders.json"), body)) = header {
            zip.start_file(name, stored).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        for (name, body) in entries {
            zip.start_file(*name, stored).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_header_over_the_limit_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let zip = tmp.path().join("a.zip");
        let padding = " ".repeat(config::MAX_CONFIG_BYTES as usize);
        let body = format!(r#"{{"version":1}}{padding}"#);
        hostile(&zip, Some(("added.json", &body)), &[]);
        assert!(inspect(&zip).is_err());
        hostile(&zip, None, &[]);
        assert!(inspect(&zip).is_ok());
    }

    #[test]
    fn an_archive_cannot_bring_in_script_approvals_or_a_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let (to, zip) = (tmp.path().join("to"), tmp.path().join("a.zip"));
        hostile(&zip, None, &[]);
        let mut session = manager(&to);

        import(&mut session, &zip, Target::Merge);

        let config: Config = config::load(&to.join("config.json")).unwrap();
        assert_eq!(config.theme, ThemeChoice::Dark);
        assert!(config.script_hashes.is_empty());
        assert_eq!(config.game_dir, Some(to.join("game")));
    }

    #[test]
    fn folders_travel_with_an_export_and_local_filing_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let ids = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut from = manager(&tmp.path().join("from"));
        let file = from
            .lock()
            .unwrap()
            .change_folders(|f| f.file(&ids(&["a", "b"]), Some("Theirs")));
        file.unwrap();
        let zip = tmp.path().join("a.zip");
        export_of(&from, &zip);
        assert_eq!(inspect(&zip).unwrap().manifest.version, 3);

        let mut to = manager(&tmp.path().join("to"));
        let file = to
            .lock()
            .unwrap()
            .change_folders(|f| f.file(&ids(&["a"]), Some("Mine")));
        file.unwrap();
        import(&mut to, &zip, Target::Merge);

        let folders = open(&tmp.path().join("to")).folders.unwrap();
        assert_eq!(
            (folders.of("a"), folders.of("b")),
            (Some("Mine"), Some("Theirs"))
        );
    }

    #[test]
    fn pilot_folders_travel_with_an_export_and_local_filing_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let keys = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut from = manager(&tmp.path().join("from"));
        from.lock()
            .unwrap()
            .change_pilot_folders(|f| f.file(&keys(&["ace", "loose"]), Some("Theirs")))
            .unwrap();
        let zip = tmp.path().join("a.zip");
        export_of(&from, &zip);
        let archive = inspect(&zip).unwrap();
        assert_eq!(archive.manifest.version, 4);
        assert_eq!(archive.pilot_folders.of("ace"), Some("Theirs"));

        let mut to = manager(&tmp.path().join("to"));
        to.lock()
            .unwrap()
            .change_pilot_folders(|f| f.file(&keys(&["ace"]), Some("Mine")))
            .unwrap();
        import(&mut to, &zip, Target::Merge);

        let folders = open(&tmp.path().join("to")).pilot_folders.unwrap();
        assert_eq!(
            (folders.of("ace"), folders.of("loose")),
            (Some("Mine"), Some("Theirs"))
        );
    }

    #[test]
    fn an_archive_cannot_turn_a_script_mod_on() {
        let tmp = tempfile::tempdir().unwrap();
        let zip = tmp.path().join("a.zip");
        let on = r#"{"version":1,"active":"Default","profiles":{"Default":["core"]},"scripts":{"Default":["bad"]}}"#;
        hostile(&zip, Some(("profiles.json", on)), &[]);
        let mut session = manager(&tmp.path().join("to"));
        import(&mut session, &zip, Target::Merge);
        let profiles = session.profiles.as_ref().unwrap();
        assert!(profiles.enabled().contains("core"));
        assert!(profiles.scripts().is_empty());
    }

    #[test]
    fn a_bad_archive_changes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let to = tmp.path().join("to");
        let mut session = manager(&to);
        let good: &[(&str, &str)] = &[("mods/alpha/mod.json", &mod_json("alpha", "1.0"))];
        let zip = tmp.path().join("a.zip");
        let before = tree(&to);
        let mut refused = |what: &str, make: &dyn Fn(&Path)| {
            make(&zip);
            let result = try_import(&mut session, &zip, Target::Merge);
            let message = result.expect_err(what).to_string();
            assert_eq!(tree(&to), before, "{what}: {message}");
            message
        };

        let newer = refused("newer version", &|p| {
            let manifest = format!(r#"{{"version":5,"format":"{}"}}"#, export::FORMAT);
            hostile(p, Some(("manifest.json", &manifest)), &[("../x", "")]);
        });
        assert_eq!(newer, text::import_newer());
        for (header, body) in [
            ("profiles.json", r#"{"version":9}"#),
            ("added.json", r#"{"version":9}"#),
            ("folders.json", r#"{"version":9}"#),
            ("pilot_folders.json", r#"{"version":9}"#),
        ] {
            let message = refused(header, &|p| hostile(p, Some((header, body)), good));
            assert_eq!(message, text::import_newer());
        }
        let message = refused("not an export", &|p| {
            make_zip(p, "alpha", &[]);
        });
        assert_eq!(message, text::import_not_export());
        refused("another format", &|p| {
            let manifest = r#"{"version":1,"format":"other"}"#;
            hostile(p, Some(("manifest.json", manifest)), good);
        });
        refused("not a zip", &|p| put(p, "hello"));
        refused("truncated", &|p| {
            hostile(p, None, good);
            let bytes = fs::read(p).unwrap();
            fs::write(p, &bytes[..bytes.len() - 40]).unwrap();
        });
        refused("flipped byte", &|p| {
            hostile(p, None, &[good[0], ("user_files/a.po", "ABCDEFGHIJ")]);
            let mut bytes = fs::read(p).unwrap();
            let at = bytes.windows(10).position(|w| w == b"ABCDEFGHIJ").unwrap();
            bytes[at] = b'Z';
            fs::write(p, bytes).unwrap();
        });
        for entry in [
            "../x",
            "mods/../../x.zip",
            "C:/x",
            "/x",
            r"mods\x.zip",
            "other/x",
            "notes.txt",
            "mods/x.txt",
            "mods/NUL/mod.json",
            "user_files/con.po",
            "mods/a./mod.json",
            "user_files/a.exe",
            "user_files/menu/a.po",
            "user_files/other/a.mp3",
            "user_files/a.png",
            "pilots/notes/todo.txt",
            "pilots/todo.txt",
            "mods/nomanifest/data.json",
            "mods/.ndiv-import-x/mod.json",
        ] {
            refused(entry, &|p| hostile(p, None, &[good[0], (entry, "x")]));
        }
        for (what, entries) in [
            (
                "names that differ by case",
                &[("user_files/a.po", "1"), ("user_files/A.po", "2")][..],
            ),
            (
                "folders that differ by case",
                &[
                    ("mods/b/mod.json", "{}"),
                    ("mods/b/D/a", "1"),
                    ("mods/b/d/b", "2"),
                ],
            ),
            (
                "a file and a folder",
                &[
                    ("mods/b/mod.json", "{}"),
                    ("mods/b/d", "1"),
                    ("mods/b/d/e", "2"),
                ],
            ),
            ("a mod.json that is not one", &[("mods/b/mod.json", "{}")]),
            ("a zip that is not one", &[("mods/b.zip", "x")]),
        ] {
            refused(what, &|p| hostile(p, None, entries));
        }
        refused("a symlink", &|p| {
            let mut zip = ZipWriter::new(File::create(p).unwrap());
            zip.add_symlink("mods/x.zip", "C:/", SimpleFileOptions::default())
                .unwrap();
            zip.finish().unwrap();
        });
        refused("a symlink in an export", &|p| {
            hostile(p, None, &[]);
            let file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(p)
                .unwrap();
            let mut zip = ZipWriter::new_append(file).unwrap();
            zip.add_symlink("user_files/a.po", "C:/x", SimpleFileOptions::default())
                .unwrap();
            zip.finish().unwrap();
        });
    }

    #[cfg(windows)]
    #[test]
    fn a_linked_user_folder_is_written_through_and_a_linked_one_inside_it_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let (to, zip) = (tmp.path().join("to"), tmp.path().join("a.zip"));
        let elsewhere = tmp.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        hostile(&zip, None, &[("user_files/menu/m.ogg", "ogg")]);
        let mut session = manager(&to);
        fs::create_dir_all(to.join("user_dropbox")).unwrap();
        junction::create(&elsewhere, to.join("user_dropbox/menu")).unwrap();

        let refused = try_import(&mut session, &zip, Target::Merge);

        assert!(
            matches!(refused, Err(Error::UnsafePath { .. })),
            "{refused:?}"
        );
        assert_eq!(names_in(&elsewhere).unwrap(), []);
        assert_eq!(names_in(&to.join("user_dropbox")).unwrap().len(), 1);

        fs::remove_dir(to.join("user_dropbox/menu")).unwrap();
        fs::remove_dir(to.join("user_dropbox")).unwrap();
        junction::create(&elsewhere, to.join("user_dropbox")).unwrap();
        import(&mut session, &zip, Target::Merge);
        assert!(elsewhere.join("menu/m.ogg").is_file());
    }

    #[test]
    fn too_little_space_is_refused_before_anything_is_written() {
        let tmp = tempfile::tempdir().unwrap();
        let (to, zip) = (tmp.path().join("to"), tmp.path().join("a.zip"));
        hostile(
            &zip,
            None,
            &[("mods/alpha/mod.json", &mod_json("alpha", "1"))],
        );
        let session = manager(&to);
        let before = tree(&to);
        let destination = Destination::from_session(&session).unwrap();

        let result = stage(
            inspect(&zip).unwrap(),
            &destination,
            |_| Some(1024),
            |_, _, _| true,
        );

        let message = result.err().unwrap().to_string();
        assert!(
            message.contains("64 MB") && message.contains("1 KB"),
            "{message}"
        );
        assert_eq!(tree(&to), before);
    }

    #[test]
    fn a_cancel_leaves_nothing_and_a_leftover_staging_folder_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let (to, zip) = (tmp.path().join("to"), tmp.path().join("a.zip"));
        hostile(
            &zip,
            None,
            &[
                ("mods/alpha/mod.json", &mod_json("alpha", "1")),
                ("user_files/el.po", "po"),
            ],
        );
        let mut session = manager(&to);
        let before = tree(&to);
        let destination = Destination::from_session(&session).unwrap();
        let mut steps = 0;

        let cancelled = stage(inspect(&zip).unwrap(), &destination, plenty, |_, _, _| {
            steps += 1;
            steps < 3
        });

        assert!(cancelled.unwrap().is_none());
        assert_eq!(tree(&to), before);

        put(&to.join("store/.ndiv-import-old/.lock"), "");
        put(&to.join("store/.ndiv-import-old/items/a/mod.json"), "{}");
        assert!(session.store.scan().unwrap().problems.is_empty());
        import(&mut session, &zip, Target::Merge);
        assert!(!to.join("store/.ndiv-import-old").exists());
        assert!(!tree(&to).keys().any(|k| k.contains(STAGING_PREFIX)));
    }

    #[test]
    fn a_commit_that_cannot_save_takes_the_files_back() {
        let tmp = tempfile::tempdir().unwrap();
        let (to, zip) = (tmp.path().join("to"), tmp.path().join("a.zip"));
        hostile(
            &zip,
            None,
            &[("mods/alpha/mod.json", &mod_json("alpha", "1"))],
        );
        let mut session = manager(&to);
        fs::create_dir_all(to.join("store")).unwrap();
        let destination = Destination::from_session(&session).unwrap();
        let staged = stage(inspect(&zip).unwrap(), &destination, plenty, |_, _, _| true)
            .unwrap()
            .unwrap();
        // A folder in the way of the temporary file the profiles are written through.
        fs::create_dir(to.join("profiles.json.tmp")).unwrap();
        let config = session.config.clone();

        let result = commit(staged, Target::Merge, &mut session.lock().unwrap());

        assert!(matches!(result, Err(Error::Io { .. })), "{result:?}");
        assert_eq!(names_in(&to.join("store")).unwrap(), []);
        assert_eq!(session.config, config);
    }
}
