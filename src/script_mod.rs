//! Mods that load scripts through `override.cfg`, as a dropped zip or folder brings them.
//!
//! `inspect` reads a package and writes nothing. `Package::stage` unpacks it into a folder of its
//! own inside the library. `Library::add` renames that into place, so a version is there whole or
//! not at all.
//!
//! In the library a version is `<id>\<version>\`, with the package's files in `files` and what the
//! manager knows of them in `package.json`. The ordinary mods a package bundles are not kept there:
//! they go to the mods folder, like any other.

pub mod findings;
pub mod live;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use self::findings::Finding;
use crate::config::{self, Versioned};
use crate::error::{Error, short_name};
use crate::import::{self, Names, Staging};
use crate::override_cfg::OVERRIDE_FILE;
use crate::override_cfg::block::{self, ModSettings, Setting};
use crate::{archive, bounded, game, link, store, text, xinba};

const RECORD_FILE: &str = "package.json";
const FILES_DIR: &str = "files";
/// The files whose change makes the player accept a mod again.
const CODE: [&str; 12] = [
    "gd",
    "gdc",
    "gdshader",
    "gdextension",
    "tscn",
    "scn",
    "tres",
    "res",
    "dll",
    "exe",
    "pck",
    "zip",
];
/// In the staging folder: the version folder to put in place, and the bundled mods.
const STAGED_VERSION: &str = "version";
const STAGED_MODS: &str = "bundled";

/// How many folders that hold nothing but one folder may be around a package.
const MAX_WRAPPERS: usize = 2;
const MAX_OVERRIDE_BYTES: u64 = 1 << 20;
const MAX_TEXT_BYTES: u64 = 4 << 20;
/// How much of a package is read to look for settings, and again to follow its scripts.
const READ_BUDGET: u64 = 64 << 20;
const MAX_NAME: usize = 64;
const MAX_VERSION: usize = 32;
/// The autoload of Xinba's loader, which packages that are not versions of each other share.
const SHARED_LOADER: &str = "XinbaModules";

/// Folders of the game that hold what the player puts there. A package can't bring one.
const GAME_FOLDERS: [&str; 4] = [
    game::PILOTS_DIR,
    game::TRANSLATIONS_DIR,
    game::DECALS_DIR,
    "MISSION_KIT",
];
/// Never installed, wherever they are.
const BATCH_FILES: [&str; 2] = ["bat", "cmd"];
/// Never installed beside the game's executable.
const PROGRAM_FILES: [&str; 5] = ["exe", "dll", "pck", "ps1", "com"];
/// What the game can load from beside its executable. Other loose files are only kept.
const LOOSE_FILES: [&str; 7] = ["gd", "gdshader", "tscn", "tres", "res", "json", "cfg"];
const NOTES: [&str; 2] = ["txt", "md"];
/// Text files that can name other scripts.
const FOLLOWED: [&str; 3] = ["gd", "tscn", "tres"];

/// Why a package can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// It has no `override.cfg`, and none of its text files shows a line for one.
    NoScript,
    /// Its `override.cfg` sets nothing that the manager would use.
    NoSettings,
    Settings(block::Refusal),
    /// It holds a file the manager will not write.
    UnsafeName(String),
}

impl Refusal {
    /// Why the package was not added, naming what was dropped.
    pub fn message(&self, path: &Path) -> String {
        let name = short_name(path);
        match self {
            Self::NoScript => text::refused_no_script(&name),
            Self::NoSettings => text::refused_no_settings(&name),
            Self::Settings(block::Refusal::NotPlain { line }) => text::refused_line(&name, *line),
            Self::Settings(block::Refusal::SecondFile) => text::refused_second_file(&name),
            Self::UnsafeName(file) => text::refused_unsafe(&name, file),
        }
    }
}

#[derive(Debug)]
pub enum Problem {
    Refused(Refusal),
    Failed(Error),
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl From<Refusal> for Problem {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

type Result<T, E = Problem> = std::result::Result<T, E>;

/// What a package would add. Paths are `/`-separated and relative to the package's root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contents {
    pub name: String,
    /// From the file name. `None` when it has none.
    pub version: Option<String>,
    pub settings: Vec<Setting>,
    /// Paths of settings that are not used. See `ModSettings::left_out`.
    pub settings_left_out: Vec<String>,
    /// The text file that shows the settings, when the package has no `override.cfg`. The player
    /// has to confirm them.
    pub found_in: Option<String>,
    /// What goes beside the game's executable.
    pub linked: Linked,
    /// What is not installed.
    pub left_out: Vec<String>,
    /// The scripts that run, as far as they can be followed. A script that puts a path together
    /// while the game runs hides what it loads.
    pub scripts: Vec<String>,
    /// Scripts that are named but are not in the package.
    pub missing: Vec<String>,
    /// How many ordinary mods come with it.
    pub bundled: usize,
    /// What the files that would be installed reach for.
    pub findings: Vec<Finding>,
}

/// Entries in the root of a package that go beside the game's executable, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Linked {
    pub folders: BTreeSet<String>,
    pub files: BTreeSet<String>,
}

impl Linked {
    fn of<'a>(files: impl Iterator<Item = &'a str>) -> Self {
        let mut linked = Self::default();
        for file in files {
            match file.split_once('/') {
                Some((folder, _)) => {
                    linked.folders.insert(folder.to_owned());
                }
                None if has_extension(file, &LOOSE_FILES)
                    && !file.eq_ignore_ascii_case(OVERRIDE_FILE) =>
                {
                    linked.files.insert(file.to_owned());
                }
                None => {}
            }
        }
        linked
    }
}

struct Item {
    /// The whole `/`-separated path in the package.
    path: String,
    /// Its place in the zip. Unused for a folder.
    index: usize,
    size: u64,
}

enum Source {
    Zip(archive::FileZip),
    Folder,
}

/// A dropped zip or folder that has passed every check that needs no unpacking.
pub struct Package {
    source: Source,
    path: PathBuf,
    items: Vec<Item>,
    /// The start of every path in the package's root folder: empty, or ending in `/`.
    root: String,
    /// `None` when it only bundles ordinary mods.
    contents: Option<Contents>,
}

/// Where a file of a package goes.
#[derive(Debug, PartialEq, Eq)]
enum Place<'a> {
    Files,
    Bundled,
    /// Nowhere, with the name to give for it.
    LeftOut(&'a str),
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Folders in the root of a package that are ordinary mods, in lower case.
fn mod_folders<'a>(files: impl Iterator<Item = &'a str>) -> HashSet<String> {
    files
        .filter_map(|file| file.split_once('/'))
        .filter(|(_, rest)| rest.eq_ignore_ascii_case(game::MANIFEST_FILE))
        .map(|(folder, _)| folder.to_lowercase())
        .collect()
}

fn place<'a>(file: &'a str, mod_folders: &HashSet<String>) -> Place<'a> {
    if has_extension(file, &BATCH_FILES) {
        return Place::LeftOut(file);
    }
    match file.split_once('/') {
        Some((top, _)) if GAME_FOLDERS.iter().any(|f| top.eq_ignore_ascii_case(f)) => {
            Place::LeftOut(top)
        }
        Some((top, _))
            if top.eq_ignore_ascii_case(game::MODS_DIR)
                || mod_folders.contains(&top.to_lowercase()) =>
        {
            Place::Bundled
        }
        None if has_extension(file, &PROGRAM_FILES) => Place::LeftOut(file),
        None if has_extension(file, &[game::ZIP_EXTENSION]) => Place::Bundled,
        _ => Place::Files,
    }
}

/// The ordinary mod a bundled file belongs to: a zip, or a folder with a `mod.json`.
fn bundled_name(file: &str, mod_folders: &HashSet<String>) -> Option<String> {
    let mut parts = file.split('/');
    let mut top = parts.next()?;
    let mut inside = parts.next();
    if top.eq_ignore_ascii_case(game::MODS_DIR) && !mod_folders.contains(&top.to_lowercase()) {
        top = inside?;
        inside = parts.next();
    }
    let is_mod = inside.is_some() || has_extension(top, &[game::ZIP_EXTENSION]);
    is_mod.then(|| top.to_lowercase())
}

/// Whether a file of a package ends up where the game can load it: in one of its folders, or
/// loose beside the executable.
fn installed(file: &str, mod_folders: &HashSet<String>) -> bool {
    place(file, mod_folders) == Place::Files
        && (file.contains('/') || has_extension(file, &LOOSE_FILES))
}

/// Reads a package's list of files and its settings, and refuses what can't be used. Writes
/// nothing.
pub fn inspect(path: &Path) -> Result<Package> {
    let (source, items) = if path.is_dir() {
        (Source::Folder, folder_items(path)?)
    } else {
        let mut zip = archive::open(path)?;
        let items = zip_items(&mut zip, path)?;
        (Source::Zip(zip), items)
    };
    let mut package = Package {
        source,
        path: path.to_path_buf(),
        items,
        root: String::new(),
        contents: None,
    };
    package.read()?;
    Ok(package)
}

/// Whether the window takes this dropped path as a mod with code: a package, which it asks about
/// or unpacks, or the reason it refuses it. `None` leaves the path to be added as an ordinary mod
/// or folder of mods.
pub fn claim(path: &Path) -> Option<std::result::Result<Package, Refusal>> {
    let zip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
    if !(zip || path.is_dir()) || store::read_manifest(path).is_ok() {
        return None;
    }
    match inspect(path) {
        // A folder of ordinary mods goes the usual way.
        Ok(package) if package.contents().is_none() && !zip => None,
        Ok(package) => Some(Ok(package)),
        // What the usual way says about these is as good, or it can still use them.
        Err(Problem::Refused(Refusal::NoScript | Refusal::UnsafeName(_)))
        | Err(Problem::Failed(_)) => None,
        // An `override.cfg` that sets nothing is no reason to leave a folder's mods out.
        Err(Problem::Refused(Refusal::NoSettings)) if !zip => None,
        Err(Problem::Refused(refusal)) => Some(Err(refusal)),
    }
}

fn zip_items(zip: &mut archive::FileZip, path: &Path) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut names = Names::default();
    for index in 0..zip.len() {
        let failed = |source| Error::Zip {
            path: path.to_path_buf(),
            source,
        };
        let entry = zip.by_index_raw(index).map_err(failed)?;
        // Some Windows tools write `\` between folders, which the format does not allow.
        let name = entry.name().map_err(failed)?.replace('\\', "/");
        let folder = name.ends_with('/');
        let usable = import::is_writable_name(name.strip_suffix('/').unwrap_or(&name))
            && import::is_plain_entry(&entry)
            && (folder || names.add_file(&name));
        if !usable {
            return Err(Refusal::UnsafeName(name).into());
        }
        if !folder {
            items.push(Item {
                path: name,
                index,
                size: entry.size(),
            });
        }
    }
    Ok(items)
}

fn folder_items(root: &Path) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new())];
    let mut seen = 0;
    while let Some((folder, prefix)) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(Error::io(&folder))? {
            let entry = entry.map_err(Error::io(&folder))?;
            let at = entry.path();
            seen += 1;
            if seen > archive::MAX_ENTRIES {
                return Err(Error::ZipLimit {
                    path: root.to_path_buf(),
                    reason: text::zip_too_many_entries(archive::MAX_ENTRIES),
                }
                .into());
            }
            let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
            // A link could lead anywhere on the disk.
            if link::is_reparse_or_symlink(&at) || !import::is_writable_name(&path) {
                return Err(Refusal::UnsafeName(path).into());
            }
            let meta = entry.metadata().map_err(Error::io(&at))?;
            if meta.is_dir() {
                folders.push((at, format!("{path}/")));
            } else {
                items.push(Item {
                    path,
                    index: 0,
                    size: meta.len(),
                });
            }
        }
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(items)
}

/// The folders that can be a package's root: the top, and inside it while there is nothing beside
/// one folder.
fn roots(items: &[Item]) -> Vec<String> {
    let mut roots = vec![String::new()];
    while roots.len() <= MAX_WRAPPERS {
        let root = roots.last().expect("it starts with one");
        let mut tops = items
            .iter()
            .map(|item| item.path[root.len()..].split_once('/').map(|(top, _)| top));
        let Some(Some(only)) = tops.next() else {
            break;
        };
        if !tops.all(|top| top == Some(only)) {
            break;
        }
        let inside = format!("{root}{only}/");
        roots.push(inside);
    }
    roots
}

impl Package {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// `None` when the package only bundles ordinary mods.
    pub fn contents(&self) -> Option<&Contents> {
        self.contents.as_ref()
    }

    fn files(&self) -> impl Iterator<Item = (&Item, &str)> {
        let start = self.root.len();
        self.items
            .iter()
            .filter(|item| item.path.starts_with(&self.root))
            .map(move |item| (item, &item.path[start..]))
    }

    fn mod_folders(&self) -> HashSet<String> {
        mod_folders(self.files().map(|(_, file)| file))
    }

    /// The files that go in the library, each with its place in `items`, by lower case path.
    fn kept(&self) -> HashMap<String, (usize, String)> {
        let mods = self.mod_folders();
        let start = self.root.len();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.path.starts_with(&self.root))
            .map(|(at, item)| (at, &item.path[start..]))
            .filter(|(_, file)| place(file, &mods) == Place::Files)
            .map(|(at, file)| (file.to_lowercase(), (at, file.to_owned())))
            .collect()
    }

    /// `None` when it is larger than `max`.
    fn bytes(&mut self, at: usize, max: u64) -> Result<Option<Vec<u8>>> {
        let item = &self.items[at];
        let read = match &mut self.source {
            Source::Zip(zip) => {
                let entry = zip.by_index(item.index).map_err(|source| Error::Zip {
                    path: self.path.clone(),
                    source,
                })?;
                bounded::read_entry(entry, item.size, max)
            }
            Source::Folder => bounded::read_file(&self.path.join(&item.path), max),
        };
        match read {
            Ok(bytes) => Ok(Some(bytes)),
            Err(_) if item.size > max => Ok(None),
            Err(e) => Err(Error::io(&self.path)(e).into()),
        }
    }

    /// Finds the root and the settings, and with them what the package would add.
    fn read(&mut self) -> Result<()> {
        let roots = roots(&self.items);
        let settings_file = roots.iter().find_map(|root| {
            let file = |item: &Item| {
                item.path
                    .strip_prefix(root.as_str())
                    .is_some_and(|file| file.eq_ignore_ascii_case(OVERRIDE_FILE))
            };
            Some((root.clone(), self.items.iter().position(file)?))
        });
        let (read, found_in) = match settings_file {
            Some((root, at)) => {
                self.root = root;
                let bytes = self.bytes(at, MAX_OVERRIDE_BYTES)?.ok_or(Error::TooLarge {
                    path: self.path.join(OVERRIDE_FILE),
                    max_bytes: MAX_OVERRIDE_BYTES,
                })?;
                (read_settings(&bytes)?, None)
            }
            None => match self.settings_in_notes(&roots)? {
                Some((read, file)) => (read, Some(file)),
                None => {
                    return if self.only_bundles_mods(&roots) {
                        Ok(())
                    } else {
                        Err(Refusal::NoScript.into())
                    };
                }
            },
        };
        if read.settings.is_empty() {
            return Err(Refusal::NoSettings.into());
        }
        let (scripts, missing) = self.follow(&read.settings)?;
        let mods = self.mod_folders();
        let mut left_out = BTreeSet::new();
        let mut files = Vec::new();
        let mut bundled = BTreeSet::new();
        for (_, file) in self.files() {
            match place(file, &mods) {
                Place::Files => files.push(file),
                Place::LeftOut(name) => {
                    left_out.insert(name.to_owned());
                }
                Place::Bundled => bundled.extend(bundled_name(file, &mods)),
            }
        }
        let (name, version) = name_and_version(&self.path);
        self.contents = Some(Contents {
            name,
            version,
            settings: read.settings,
            settings_left_out: read.left_out,
            found_in,
            linked: Linked::of(files.into_iter()),
            left_out: left_out.into_iter().collect(),
            scripts,
            missing,
            bundled: bundled.len(),
            findings: self.search(),
        });
        Ok(())
    }

    /// Searches the files that would be installed for what they reach for.
    fn search(&mut self) -> Vec<Finding> {
        let mods = self.mod_folders();
        let start = self.root.len();
        let files = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.path.starts_with(&self.root))
            .filter(|(_, item)| installed(&item.path[start..], &mods))
            .map(|(at, item)| findings::File {
                at,
                path: item.path[start..].to_owned(),
                size: item.size,
            })
            .collect();
        findings::scan(self, files)
    }

    /// Looks in the package's text files for lines like `Name="res://folder/script.gd"` that name
    /// a script in the package. They also tell which folder is the root, which this sets.
    fn settings_in_notes(&mut self, roots: &[String]) -> Result<Option<(ModSettings, String)>> {
        let mut budget = READ_BUDGET;
        for root in roots {
            self.root.clone_from(root);
            let kept = self.kept();
            let mut notes: Vec<&(usize, String)> = kept
                .values()
                .filter(|(_, file)| has_extension(file, &NOTES))
                .collect();
            // The ones in the root first, then by name.
            notes.sort_by_key(|(_, file)| (file.matches('/').count(), file.clone()));
            for (at, file) in notes {
                let size = self.items[*at].size;
                if size > MAX_TEXT_BYTES || size > budget {
                    continue;
                }
                budget -= size;
                let Some(bytes) = self.bytes(*at, MAX_TEXT_BYTES)? else {
                    continue;
                };
                let mut shown = String::new();
                for (name, target) in autoload_lines(&String::from_utf8_lossy(&bytes)) {
                    let script = target.trim_start_matches('*');
                    let script = script.strip_prefix("res://").unwrap_or(script);
                    if kept.contains_key(&script.to_lowercase()) {
                        shown.push_str(&format!("{name}=\"{target}\"\n"));
                    }
                }
                if !shown.is_empty() {
                    let read = read_settings(format!("[autoload]\n{shown}").as_bytes())?;
                    return Ok(Some((read, file.clone())));
                }
            }
        }
        self.root.clear();
        Ok(None)
    }

    /// Whether the package is for the mods list alone. Sets the root if so.
    fn only_bundles_mods(&mut self, roots: &[String]) -> bool {
        for root in roots {
            self.root.clone_from(root);
            let mods = self.mod_folders();
            let places = |wanted: fn(&Place, &str) -> bool| {
                self.files()
                    .any(|(_, file)| wanted(&place(file, &mods), file))
            };
            if places(|place, _| *place == Place::Bundled) {
                return !places(|place, file| {
                    *place == Place::Files && has_extension(file, &["gd"])
                });
            }
        }
        false
    }

    /// Follows the autoloads to the scripts they name: those that are in the package, and those
    /// that should be and are not.
    fn follow(&mut self, settings: &[Setting]) -> Result<(Vec<String>, Vec<String>)> {
        let kept = self.kept();
        let folders: HashSet<&str> = kept
            .keys()
            .filter_map(|file| Some(file.split_once('/')?.0))
            .collect();
        let mut missing = BTreeSet::new();
        let mut found = BTreeSet::new();
        let mut next = VecDeque::new();
        for setting in settings {
            let Some(target) = autoload_target(setting) else {
                continue;
            };
            match target.strip_prefix("res://").map(str::to_lowercase) {
                Some(script) if kept.contains_key(&script) => next.push_back(script),
                _ => {
                    missing.insert(target.to_owned());
                }
            }
        }
        let mut budget = READ_BUDGET;
        while let Some(script) = next.pop_front() {
            let (at, file) = &kept[&script];
            if !found.insert(file.clone()) {
                continue;
            }
            let size = self.items[*at].size;
            if !has_extension(file, &FOLLOWED) || size > MAX_TEXT_BYTES || size > budget {
                continue;
            }
            budget -= size;
            let Some(bytes) = self.bytes(*at, MAX_TEXT_BYTES)? else {
                continue;
            };
            for named in named_scripts(&String::from_utf8_lossy(&bytes)) {
                let path = match named.strip_prefix("res://") {
                    Some(path) => Some(path.to_owned()),
                    None => beside(file, named),
                };
                let Some(path) = path else { continue };
                let lower = path.to_lowercase();
                if kept.contains_key(&lower) {
                    next.push_back(lower);
                } else if named.starts_with("res://")
                    && lower
                        .split_once('/')
                        .is_some_and(|(folder, _)| folders.contains(folder))
                {
                    missing.insert(named.to_owned());
                }
            }
        }
        Ok((found.into_iter().collect(), missing.into_iter().collect()))
    }

    /// Unpacks into a folder inside the library. `free` tells the bytes free on a folder's drive.
    /// `step` gets the bytes done and in all, and returns false to cancel, which gives `Ok(None)`.
    /// The package itself is left as it was.
    pub fn stage(
        mut self,
        library: &Library,
        free: impl Fn(&Path) -> Option<u64>,
        mut step: impl FnMut(u64, u64) -> bool,
    ) -> Result<Option<Staged>> {
        let mods = self.mod_folders();
        let start = self.root.len();
        let wanted: Vec<(usize, bool)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.path.starts_with(&self.root))
            .filter_map(|(at, item)| match place(&item.path[start..], &mods) {
                Place::Files if self.contents.is_some() => Some((at, false)),
                Place::Bundled => Some((at, true)),
                _ => None,
            })
            .collect();
        let total = wanted.iter().fold(0, |sum: u64, (at, _)| {
            sum.saturating_add(self.items[*at].size)
        });
        import::check_free(&library.root, total, free)?;

        let staging = Staging::new(&library.root)?;
        let bundled_dir = link::ensure_dir(&staging.items, STAGED_MODS)?;
        let files_dir = link::ensure_dir(&staging.items, &format!("{STAGED_VERSION}/{FILES_DIR}"))?;
        let mut files = BTreeMap::new();
        let mut done = 0;
        for (at, is_bundled) in wanted {
            let item = &self.items[at];
            let file = &item.path[start..];
            let into = if is_bundled { &bundled_dir } else { &files_dir };
            let mut copied = 0;
            let hash = {
                let mut step = |bytes: u64| {
                    copied += bytes;
                    step(done + copied, total)
                };
                match &mut self.source {
                    Source::Zip(zip) => {
                        let entry = zip.by_index(item.index).map_err(|source| Error::Zip {
                            path: self.path.clone(),
                            source,
                        })?;
                        copy(entry, item.size, into, file, &self.path, &mut step)?
                    }
                    Source::Folder => {
                        let from = self.path.join(&item.path);
                        let source = File::open(&from).map_err(Error::io(&from))?;
                        copy(source, item.size, into, file, &from, &mut step)?
                    }
                }
            };
            let Some(hash) = hash else {
                return Ok(None);
            };
            done += copied;
            if !is_bundled {
                files.insert(file.to_owned(), hash);
            }
        }
        let bundled = bundled_mods(&bundled_dir)?;
        Ok(Some(Staged {
            record: self.contents.map(|contents| Record {
                version: Record::VERSION,
                name: contents.name,
                release: contents.version.unwrap_or_default(),
                source: short_name(&self.path).into_owned(),
                settings: contents.settings,
                bundled,
                files,
                accepted: None,
                unaccepted: false,
            }),
            bundled_dir,
            staging,
        }))
    }
}

impl findings::Files for Package {
    fn open(&mut self, at: usize, with: &mut dyn FnMut(&mut dyn Read)) -> io::Result<()> {
        let item = &self.items[at];
        match &mut self.source {
            Source::Zip(zip) => with(&mut zip.by_index(item.index)?),
            Source::Folder => with(&mut File::open(self.path.join(&item.path))?),
        }
        Ok(())
    }
}

/// The files of a version in the library, to search.
struct Stored(Vec<PathBuf>);

impl findings::Files for Stored {
    fn open(&mut self, at: usize, with: &mut dyn FnMut(&mut dyn Read)) -> io::Result<()> {
        with(&mut File::open(&self.0[at])?);
        Ok(())
    }
}

/// Writes a new file `rel` under `into` and gives its hash, or `None` when `step` cancels.
fn copy(
    source: impl Read,
    size: u64,
    into: &Path,
    rel: &str,
    from: &Path,
    step: &mut dyn FnMut(u64) -> bool,
) -> Result<Option<String>> {
    let (parent, name) = match rel.rsplit_once('/') {
        Some((parent, name)) => (link::ensure_dir(into, parent)?, name),
        None => (into.to_path_buf(), rel),
    };
    let out = link::child(&parent, name)?;
    let mut file = link::create_new_file(&out)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; import::CHUNK];
    let mut copied = 0;
    // One byte more than it says it has, to notice when that is wrong.
    let mut source = source.take(size.saturating_add(1));
    loop {
        let read = source.read(&mut buffer).map_err(Error::io(from))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read]).map_err(Error::io(&out))?;
        hash.update(&buffer[..read]);
        copied += read as u64;
        if !step(read as u64) {
            return Ok(None);
        }
    }
    if copied != size {
        let wrong = io::Error::new(io::ErrorKind::InvalidData, format!("{rel}: wrong size"));
        return Err(Error::io(from)(wrong).into());
    }
    Ok(Some(hex(&hash.finalize())))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The id and version of each ordinary mod in `dir` and its `mods` folder. What can't be read is
/// left for `package::read` to report.
fn bundled_mods(dir: &Path) -> Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    for folder in [dir.to_path_buf(), dir.join(game::MODS_DIR)] {
        if !folder.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&folder).map_err(Error::io(&folder))? {
            let path = entry.map_err(Error::io(&folder))?.path();
            if let Ok((manifest, _)) = store::read_manifest(&path) {
                found.insert(manifest.id, manifest.version);
            }
        }
    }
    Ok(found)
}

fn read_settings(bytes: &[u8]) -> Result<ModSettings> {
    block::read_mod(bytes).map_err(|refusal| Refusal::Settings(refusal).into())
}

fn autoload_name(setting: &Setting) -> Option<&str> {
    let (section, name) = setting.path.split_once('/')?;
    // Anything after a `.` is a feature the setting is for, such as `.windows`.
    let name = name.split('.').next().unwrap_or(name);
    matches!(section, "autoload" | "autoload_prepend").then_some(name)
}

/// The parts of the game that these settings replace, named as the game names them.
pub fn replaced_parts(settings: &[Setting]) -> Vec<&'static str> {
    let names: Vec<&str> = settings.iter().filter_map(autoload_name).collect();
    let mut parts = block::GAME_AUTOLOADS.to_vec();
    parts.retain(|part| names.iter().any(|name| name.eq_ignore_ascii_case(part)));
    parts
}

/// The script an autoload loads. A `*` in front only makes it reachable by name.
fn autoload_target(setting: &Setting) -> Option<&str> {
    autoload_name(setting)?;
    let text = setting.value.strip_prefix('"')?.strip_suffix('"')?.trim();
    let target = text.strip_prefix('*').unwrap_or(text).trim();
    (!target.is_empty()).then_some(target)
}

/// Every `Name="res://….gd"` in a text, wherever it stands in its line.
fn autoload_lines(text: &str) -> Vec<(&str, &str)> {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for line in text.lines() {
        for (at, _) in line.match_indices('=') {
            let before = line[..at].trim_end();
            let start = before.trim_end_matches(is_name).len();
            let name = &before[start..];
            // A line of a script is not one for `override.cfg`.
            let declares = before[..start]
                .split_whitespace()
                .next_back()
                .is_some_and(|word| matches!(word, "const" | "var"));
            let target = line[at + 1..]
                .trim_start()
                .strip_prefix('"')
                .and_then(|rest| rest.split_once('"'))
                .map(|(target, _)| target)
                .filter(|t| t.trim_start_matches('*').starts_with("res://"))
                .filter(|t| has_extension(t, &["gd"]));
            if let Some(target) = target
                && !name.is_empty()
                && !declares
                && !found.contains(&(name, target))
            {
                found.push((name, target));
            }
        }
    }
    found
}

/// The scripts and scenes a script or scene names in quotes, as it spells them.
fn named_scripts(text: &str) -> BTreeSet<&str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| line.split(['"', '\'']).skip(1).step_by(2))
        .filter(|name| has_extension(name, &FOLLOWED))
        // A pattern to fill in is not a path.
        .filter(|name| !name.contains(['%', '{', '*']))
        .collect()
}

/// `named` as a path from the folder of `file`.
fn beside(file: &str, named: &str) -> Option<String> {
    if named.contains(':') || named.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in named.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Splits a file name such as `Tech_Tree_v4.1.8_Full.zip` into `Tech_Tree_Full` and `4.1.8`.
fn name_and_version(path: &Path) -> (String, Option<String>) {
    let file = short_name(path);
    let stem = if path.is_dir() || !has_extension(&file, &[game::ZIP_EXTENSION]) {
        &*file
    } else {
        &file[..file.len() - game::ZIP_EXTENSION.len() - 1]
    };
    let stem = without_copy_number(stem.trim());
    let is_part = |b: &u8| b.is_ascii_digit() || *b == b'.';
    let bytes = stem.as_bytes();
    let mut best: Option<(bool, usize, usize)> = None;
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            at += 1;
            continue;
        }
        let len = bytes[at..].iter().take_while(|b| is_part(b)).count();
        let end = at + stem[at..at + len].trim_end_matches('.').len();
        let marked = at > 0
            && bytes[at - 1].eq_ignore_ascii_case(&b'v')
            && !(at > 1 && bytes[at - 2].is_ascii_alphabetic());
        let start = if marked { at - 1 } else { at };
        let apart = start == 0 || !bytes[start - 1].is_ascii_alphabetic();
        let looks = marked || (apart && stem[at..end].contains('.'));
        // The last one, as the game's version tends to come first. One with a `v` beats the rest.
        if looks && end - at <= MAX_VERSION && best.is_none_or(|(was, ..)| marked || !was) {
            best = Some((marked, start, end));
        }
        at += len;
    }
    let Some((marked, start, end)) = best else {
        return (shortened(stem), None);
    };
    let version = stem[start + usize::from(marked)..end]
        .split('.')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    let is_gap = |c: char| matches!(c, ' ' | '_' | '-' | '.');
    let before = stem[..start].trim_end_matches(is_gap);
    let after = stem[end..].trim_end_matches(is_gap);
    let name = if before.is_empty() {
        after.trim_start_matches(is_gap).to_owned()
    } else {
        format!("{before}{after}")
    };
    let name = if name.is_empty() { stem } else { &name };
    (shortened(name), Some(version))
}

/// What a mod is called whatever its version: the name of its package without version numbers, a
/// leading `NDIV_<game>` or `DIV_<game>`, and a trailing `Full`, `Update` or `R<n>`.
fn title(name: &str) -> String {
    let number = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
    let is_version = |word: &str| {
        let parts = word.strip_prefix('v');
        let dotted = word.contains('.') || parts.is_some();
        dotted && parts.unwrap_or(word).split('.').all(number)
    };
    let lower = name.to_lowercase();
    let mut words: Vec<&str> = lower
        .split([' ', '_', '-'])
        .filter(|word| !word.is_empty() && !is_version(word))
        .collect();
    if matches!(words.first(), Some(&("ndiv" | "div"))) {
        words.remove(0);
        if words.first().is_some_and(|word| number(word)) {
            words.remove(0);
        }
    }
    let is_ending = |word: &str| {
        matches!(word, "full" | "update") || word.strip_prefix('r').is_some_and(number)
    };
    while words.last().is_some_and(|word| is_ending(word)) {
        words.pop();
    }
    words.join(" ")
}

/// Whether two package names are of the same mod. A name that is all version has no title.
pub fn same_title(a: &str, b: &str) -> bool {
    let titled = title(a);
    a == b || !titled.is_empty() && titled == title(b)
}

/// Takes off the ` (1)` a browser adds to a second download.
fn without_copy_number(stem: &str) -> &str {
    stem.strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(stem, |(rest, _)| rest)
}

fn shortened(name: &str) -> String {
    name.chars().take(MAX_NAME).collect()
}

/// `package.json` of one version of a script mod.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// Of this file's format.
    pub version: u32,
    pub name: String,
    /// The version of the mod, such as `4.1.8`.
    pub release: String,
    /// The name of the zip or folder it came from.
    pub source: String,
    pub settings: Vec<Setting>,
    /// The ordinary mods that came with it: id to version.
    pub bundled: BTreeMap<String, String>,
    /// Every file it came with, and its hash.
    pub files: BTreeMap<String, String>,
    /// Hash of its scripts as the player last accepted them, after they had changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
    /// It came in an import, and the player has not accepted the disclaimer for it. It is kept
    /// out of the game until then.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unaccepted: bool,
}

impl Versioned for Record {
    const VERSION: u32 = 1;
}

/// A package unpacked inside the library, but not yet part of it. Dropping it deletes it.
pub struct Staged {
    record: Option<Record>,
    bundled_dir: PathBuf,
    staging: Staging,
}

impl Staged {
    /// The folder to hand to `package::read`, for the ordinary mods that came along.
    /// Whether it is more than ordinary mods.
    pub fn has_code(&self) -> bool {
        self.record.is_some()
    }

    pub fn bundled_dir(&self) -> &Path {
        &self.bundled_dir
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub record: Record,
    path: PathBuf,
}

impl Version {
    /// The folder with the package's files.
    pub fn files_dir(&self) -> PathBuf {
        self.path.join(FILES_DIR)
    }

    /// The folder of this version, which holds `package.json` and the files.
    pub fn dir(&self) -> &Path {
        &self.path
    }

    /// The files that the mod or the player put there since, `/`-separated.
    pub fn added_files(&self) -> Result<Vec<String>, Error> {
        let mut files = Vec::new();
        let dir = self.files_dir();
        if dir.is_dir() {
            store::walk(&dir, "", &mut files)?;
        }
        let came: HashSet<String> = self.record.files.keys().map(|f| f.to_lowercase()).collect();
        files.retain(|file| !came.contains(&file.to_lowercase()));
        Ok(files)
    }

    /// What the files it has now reach for, those added since among them.
    pub fn findings(&self) -> Result<Vec<Finding>, Error> {
        let mut files = Vec::new();
        let dir = self.files_dir();
        if dir.is_dir() {
            store::walk(&dir, "", &mut files)?;
        }
        Ok(self.search(files))
    }

    /// For each of `findings`, from another package, whether it is new beside the files this
    /// version came with. None is marked when this version has changed since the player accepted
    /// it, or was never accepted, as there is nothing to compare with.
    pub fn new_findings(&self, findings: &[Finding]) -> Vec<bool> {
        if self.record.unaccepted || self.changed() {
            return vec![false; findings.len()];
        }
        let came = self.search(self.record.files.keys().cloned().collect());
        findings::new_since(findings, &came)
    }

    fn search(&self, files: Vec<String>) -> Vec<Finding> {
        let mut paths = Vec::new();
        let no_folders = HashSet::new();
        let files = files
            .into_iter()
            .filter(|file| installed(file, &no_folders))
            .map(|file| {
                let path = self.files_dir().join(&file);
                let size = fs::metadata(&path).map_or(0, |meta| meta.len());
                paths.push(path);
                findings::File {
                    at: paths.len() - 1,
                    path: file,
                    size,
                }
            })
            .collect();
        findings::scan(&mut Stored(paths), files)
    }

    /// Whether its scripts differ from those the player accepted: the ones it came with, until
    /// `accept` says otherwise.
    pub fn changed(&self) -> bool {
        match &self.record.accepted {
            Some(accepted) => *accepted != self.fingerprint(),
            None => self
                .code_files()
                .any(|(file, hash)| self.hash_of(file) != *hash),
        }
    }

    /// Records the scripts as they are now as accepted. The caller holds the session lock.
    pub fn accept(&mut self) -> Result<(), Error> {
        self.record.accepted = Some(self.fingerprint());
        self.record.unaccepted = false;
        config::save(&self.path.join(RECORD_FILE), &self.record)
    }

    fn code_files(&self) -> impl Iterator<Item = (&String, &String)> {
        let files = self.record.files.iter();
        files.filter(|(file, _)| has_extension(file, &CODE))
    }

    /// Empty for a file that can't be read, which no file's hash is.
    fn hash_of(&self, file: &str) -> String {
        let hashed = || -> io::Result<String> {
            let mut source = File::open(self.files_dir().join(file))?;
            let mut hash = Sha256::new();
            let mut buffer = vec![0; import::CHUNK];
            loop {
                let read = source.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                hash.update(&buffer[..read]);
            }
            Ok(hex(&hash.finalize()))
        };
        hashed().unwrap_or_default()
    }

    fn fingerprint(&self) -> String {
        let mut all = Sha256::new();
        for (file, _) in self.code_files() {
            all.update(format!("{file}\0{}\n", self.hash_of(file)));
        }
        hex(&all.finalize())
    }

    /// Whether loading it starts Xinba's own scripts.
    pub fn starts_xinba(&self) -> bool {
        let targets = self.record.settings.iter().filter_map(autoload_target);
        xinba::starts_scripts(targets, |file| {
            let mut files = self.record.files.keys();
            files.any(|f| f.eq_ignore_ascii_case(file))
        })
    }

    pub fn linked(&self) -> Linked {
        Linked::of(self.record.files.keys().map(String::as_str))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptMod {
    pub id: String,
    /// Highest first. Never empty.
    pub versions: Vec<Version>,
}

impl ScriptMod {
    pub fn version(&self, release: &str) -> Option<&Version> {
        let mut versions = self.versions.iter();
        versions.find(|v| store::same_version(&v.record.release, release))
    }

    /// The version in use: the chosen one, or else the highest. `chosen` is by mod id.
    pub fn in_use(&self, chosen: &BTreeMap<String, String>) -> &Version {
        let chosen = chosen
            .get(&self.id)
            .and_then(|release| self.version(release));
        chosen.unwrap_or(&self.versions[0])
    }

    /// How much a package looks like another version of this mod, or `None` when it does not.
    /// These mods carry no id, so this goes by what they put in the game: the same autoload name,
    /// or half of the package's folders. A greater value is a better match.
    fn likeness(&self, contents: &Contents) -> Option<(Strength, bool, usize)> {
        // A part of the game is no mod's own name: two that replace it are two mods.
        let names = |settings: &[Setting]| -> HashSet<String> {
            let names = settings.iter().filter_map(autoload_name);
            let own = names.filter(|name| !block::replaces_game(name));
            own.map(str::to_owned).collect()
        };
        let folders = |linked: &Linked| -> HashSet<String> {
            linked.folders.iter().map(|f| f.to_lowercase()).collect()
        };
        let new_names = names(&contents.settings);
        let new_folders = folders(&contents.linked);
        let like = |version: &Version| {
            let shared = folders(&version.linked())
                .intersection(&new_folders)
                .count();
            let old_names = names(&version.record.settings);
            let mut shared_names = old_names.intersection(&new_names).peekable();
            let half = shared > 0 && shared * 2 >= new_folders.len();
            if !half && shared_names.peek().is_none() {
                return None;
            }
            let titled = same_title(&version.record.name, &contents.name);
            let own_name = shared_names.any(|name| !name.eq_ignore_ascii_case(SHARED_LOADER));
            let strength = if shared > 0 || titled || own_name {
                Strength::Strong
            } else {
                Strength::LoaderOnly
            };
            Some((strength, titled, shared))
        };
        self.versions.iter().filter_map(like).max()
    }
}

/// How sure it is that a package is another version of an installed mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strength {
    /// All they share is Xinba's loader, and their titles differ.
    LoaderOnly,
    /// They share folders, a title or an autoload of their own.
    Strong,
}

/// The installed mod that a package may be another version of.
#[derive(Debug, Clone, Copy)]
pub struct Match<'a> {
    pub installed: &'a ScriptMod,
    pub strength: Strength,
}

/// The folder that keeps the script mods.
pub struct Library {
    root: PathBuf,
}

impl Library {
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Every script mod by id, and what could not be read.
    pub fn scan(&self) -> Result<(Vec<ScriptMod>, Vec<String>), Error> {
        let mut mods = Vec::new();
        let mut problems = Vec::new();
        // An id never starts with a dot. The folder of merged folders does.
        let ids = folders_in(&self.root)?.into_iter();
        for (id, folder) in ids.filter(|(id, _)| !id.starts_with('.')) {
            let mut versions = Vec::new();
            for (_, path) in folders_in(&folder)? {
                let file = path.join(RECORD_FILE);
                let missing = || io::Error::from(io::ErrorKind::NotFound);
                let read = if file.is_file() {
                    config::load::<Record>(&file)
                } else {
                    Err(Error::io(&file)(missing()))
                };
                match read {
                    Ok(record) => versions.push(Version { record, path }),
                    Err(e) => problems.push(e.to_string()),
                }
            }
            versions.sort_by_cached_key(|v| {
                (
                    Reverse(store::version_key(&v.record.release)),
                    v.path.clone(),
                )
            });
            if !versions.is_empty() {
                mods.push(ScriptMod { id, versions });
            }
        }
        Ok((mods, problems))
    }

    /// Puts an unpacked package in the library: as another version of the mod with the id `of`,
    /// or as a new mod. `today`, as `YYYY-MM-DD`, is the version of a package whose file name has
    /// none. Refuses a version that is there already. The bundled mods stay in the staging folder.
    /// Gives the mod and the version it was stored as. The caller holds the session lock.
    pub fn add(
        &self,
        staged: &Staged,
        of: Option<&str>,
        today: &str,
    ) -> Result<(ScriptMod, String)> {
        let Some(mut record) = staged.record.clone() else {
            return Err(Refusal::NoScript.into());
        };
        let mods = self.scan()?.0;
        let known = of.and_then(|id| mods.iter().find(|m| m.id == id));
        let versions = known.map_or(&[][..], |m| &m.versions);
        let find = |release: &str| {
            versions
                .iter()
                .find(|v| store::same_version(&v.record.release, release))
        };
        let there = if record.release.is_empty() {
            versions.iter().find(|v| v.record.files == record.files)
        } else {
            find(&record.release)
        };
        if let Some(there) = there {
            return Err(Error::AlreadyInStore {
                id: there.record.name.clone(),
                version: there.record.release.clone(),
            }
            .into());
        }
        if record.release.is_empty() {
            let date = today.replace('-', ".");
            let numbered = (2..).map(|n| format!("{date}.{n}"));
            record.release = std::iter::once(date.clone())
                .chain(numbered)
                .find(|release| find(release).is_none())
                .expect("the numbers do not end");
        }
        let id = known.map_or_else(|| self.new_id(&record.name), |m| m.id.clone());

        let from = staged.staging.items.join(STAGED_VERSION);
        config::save(&from.join(RECORD_FILE), &record)?;
        let folder = link::ensure_dir(&self.root, &id)?;
        let to = link::child(&folder, &record.release)?;
        if fs::symlink_metadata(&to).is_ok() {
            return Err(Error::NotOurs { path: to }.into());
        }
        if let Err(e) = fs::rename(&from, &to) {
            // Fails, as it should, when the mod has other versions.
            let _ = fs::remove_dir(&folder);
            return Err(Error::io(&to)(e).into());
        }
        let mods = self.scan()?.0;
        mods.into_iter()
            .find(|m| m.id == id)
            .map(|m| (m, record.release))
            .ok_or_else(|| Error::NotOurs { path: to }.into())
    }

    /// Deletes one version, with all that was put in its folder since. Links to it must be gone.
    pub fn delete(&self, id: &str, version: &Version) -> Result<(), Error> {
        let folder = link::child(&self.root, id)?;
        if version.path.parent() != Some(folder.as_path()) {
            return Err(Error::NotOurs {
                path: version.path.clone(),
            });
        }
        link::delete_path(&version.path)?;
        // Fails, as it should, when the mod has other versions.
        let _ = fs::remove_dir(&folder);
        Ok(())
    }

    fn new_id(&self, name: &str) -> String {
        let words: Vec<String> = name
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_ascii_lowercase)
            .collect();
        let id = words.join("_");
        let usable = import::is_writable_name(&id);
        let id = if usable { id } else { format!("mod_{id}") };
        let id = id.trim_end_matches('_');
        let numbered = (2..).map(|n| format!("{id}_{n}"));
        std::iter::once(id.to_owned())
            .chain(numbered)
            .find(|id| fs::symlink_metadata(self.root.join(id)).is_err())
            .expect("the numbers do not end")
    }
}

/// Takes in a version that an import unpacked: refuses a `package.json` that names a setting or
/// a file a dropped package could not, and marks it as not accepted. `None` when refused.
pub(crate) fn take_in(dir: &Path) -> Option<Record> {
    let file = dir.join(RECORD_FILE);
    if !file.is_file() {
        return None;
    }
    let mut record: Record = config::load(&file).ok()?;
    let no_folders = HashSet::new();
    let files_fit = record
        .files
        .keys()
        .all(|file| import::is_writable_name(file) && place(file, &no_folders) == Place::Files);
    let named =
        !record.name.trim().is_empty() && dir.file_name().is_some_and(|n| *n == *record.release);
    if !files_fit || !named || !settings_fit(&record.settings) {
        return None;
    }
    record.accepted = None;
    record.unaccepted = true;
    config::save(&file, &record).ok()?;
    Some(record)
}

/// Whether an `override.cfg` with these settings would be read as these settings.
fn settings_fit(settings: &[Setting]) -> bool {
    let lines: Option<String> = settings
        .iter()
        .map(|s| {
            let (section, key) = s.path.split_once('/')?;
            let one_line = !s.path.contains(['\n', '\r']) && !s.value.contains(['\n', '\r']);
            one_line.then(|| format!("[{section}]\n{key}={}\n", s.value))
        })
        .collect();
    let read = lines.and_then(|text| read_settings(text.as_bytes()).ok());
    !settings.is_empty() && read.is_some_and(|read| read.settings == settings)
}

/// The installed mod that a package is most likely another version of. The first of equals wins.
pub fn updated_by<'a>(mods: &'a [ScriptMod], contents: &Contents) -> Option<Match<'a>> {
    mods.iter()
        .rev()
        .filter_map(|installed| Some((installed.likeness(contents)?, installed)))
        .max_by_key(|(likeness, _)| *likeness)
        .map(|((strength, ..), installed)| Match {
            installed,
            strength,
        })
}

/// The names of the mods in `others` that bring one of the package's folders or files, or set one
/// of its settings to another value. Whether their files differ is only known once unpacked.
pub fn may_clash(contents: &Contents, others: &[live::Active]) -> Vec<String> {
    let lower = |linked: &Linked| -> HashSet<String> {
        let names = linked.folders.iter().chain(&linked.files);
        names.map(|name| name.to_lowercase()).collect()
    };
    let new = lower(&contents.linked);
    others
        .iter()
        .filter(|other| {
            let settings = [&other.version.record.settings[..], &contents.settings[..]];
            !lower(&other.version.linked()).is_disjoint(&new)
                || !block::combine(&settings).1.is_empty()
        })
        .map(|other| other.version.record.name.clone())
        .collect()
}

/// The folders in `dir`, which may not be there, by name. Links are passed over, and so are the
/// folders packages are unpacked into.
fn folders_in(dir: &Path) -> Result<Vec<(String, PathBuf)>, Error> {
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io(dir)(e)),
    };
    let mut folders = Vec::new();
    for entry in listing {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        if path.is_dir() && !link::is_reparse_or_symlink(&path) && !store::is_staging(&path) {
            folders.push((entry.file_name().to_string_lossy().into_owned(), path));
        }
    }
    folders.sort();
    Ok(folders)
}

#[cfg(test)]
mod tests;
