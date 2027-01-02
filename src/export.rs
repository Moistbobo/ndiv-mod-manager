//! Everything the manager holds for the player, in one zip.
//!
//! # Archive format, version 4
//!
//! Version 2 added the mods with code, version 3 the folders of the mod list, and version 4 the
//! folders of the pilot list. An export is written as the lowest version that holds it, so that
//! older releases read it where they can.
//!
//! ```text
//! manifest.json
//! settings.json        theme, language, rpm, mod_editor, mod_versions, script_versions
//! profiles.json        as the manager keeps it
//! added.json           as the manager keeps it
//! folders.json         as the manager keeps it; only when there are folders
//! pilot_folders.json   as the manager keeps it; only when there are pilot folders
//! mods/...             the mods folder: zips as files, folder mods as trees
//! script_mods/...      <id>/<version>/ package.json and files/, the mods with code
//! pilots/...           pilot folders and loose models
//! user_files/...       translations and music; menu/ base/ combat/ music; decals/ pictures
//! edit_backups/...     <mod id>/<path>.orig and .saved
//! ```
//!
//! - Entry names are relative and `/`-separated, and no absolute path appears in the archive.
//! - Which mods are on is in `profiles.json`. Which pilots and files are on is in `manifest.on`.
//! - `settings.json` is a list of allowed fields, never `Config` with fields removed, so a field
//!   added to `Config` stays out until it is added here.
//! - `counts` is for a summary only. A reader sizes what it unpacks from the zip's own entries.
//! - An archive can hold up to `MAX_ENTRIES` entries, more than a mod's zip may.
//! - Any change to layout or meaning bumps `Manifest::VERSION`.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

use crate::added::Added;
use crate::archive;
use crate::config::{self, LanguageChoice, ThemeChoice, Versioned};
use crate::deploy::Journal;
use crate::dropbox;
use crate::error::{Error, Result};
use crate::folders::Folders;
use crate::import::STAGING_PREFIX;
use crate::link;
use crate::pilots;
use crate::profiles::Profiles;
use crate::script_mod;
use crate::session::Session;
use crate::store;
use crate::text;

pub const FORMAT: &str = "ndiv-mod-manager-export";
pub const MAX_ENTRIES: usize = 200_000;
/// `manifest.json`, `settings.json`, `profiles.json`, `added.json`, `folders.json` and
/// `pilot_folders.json`.
const HEADER_ENTRIES: usize = 6;
const CHUNK: usize = 1024 * 1024;
/// Extensions whose bytes are already compressed.
const STORED: [&str; 7] = ["zip", "png", "jpg", "jpeg", "ogg", "mp3", "glb"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub format: String,
    pub app_version: String,
    /// Seconds since the Unix epoch.
    pub created: u64,
    pub counts: Counts,
    pub on: On,
}

impl Versioned for Manifest {
    const VERSION: u32 = 4;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub mods: usize,
    pub pilots: usize,
    pub user_files: usize,
    pub profiles: usize,
    #[serde(default)]
    pub script_mods: usize,
}

/// What is switched on in the game from the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct On {
    /// Pilot names.
    pub pilots: Vec<String>,
    /// Paths under `user_files/`, such as `el.po` or `menu/a.ogg`.
    pub files: Vec<String>,
}

/// What an export keeps of the settings, and all an import can change.
#[derive(Serialize, Deserialize)]
pub(crate) struct Settings {
    pub(crate) theme: ThemeChoice,
    pub(crate) language: LanguageChoice,
    pub(crate) rpm: bool,
    pub(crate) mod_editor: bool,
    pub(crate) mod_versions: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) script_versions: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Mods,
    ScriptMods,
    Pilots,
    UserFiles,
    EditBackups,
}

/// What an export reads, taken from a locked session. It owns everything, so the export needs no
/// lock while it copies.
pub struct Source {
    mods: PathBuf,
    script_mods: PathBuf,
    pilots: PathBuf,
    user_files: PathBuf,
    edit_backups: PathBuf,
    /// The journal of the user files, which names the others.
    dropbox_journal: PathBuf,
    /// The manager's own data files, which an export must not be written over.
    data_files: Vec<PathBuf>,
    settings: Settings,
    profiles: Profiles,
    added: Added,
    folders: Folders,
    pilot_folders: Folders,
    on: On,
}

impl Source {
    /// Refuses when something the export should hold could not be read, rather than leave it out.
    pub fn from_session(session: &Session) -> Result<Self> {
        let (Some(profiles), Some(added), Some(folders), Some(pilot_folders), true) = (
            &session.profiles,
            &session.added,
            &session.folders,
            &session.pilot_folders,
            session.config_read,
        ) else {
            return Err(Error::Export(text::export_unread().into()));
        };
        let config = &session.config;
        let paths = &session.paths;
        let chosen = [
            &config.mods_source,
            &config.pilots_source,
            &config.user_dropbox_source,
        ];
        if let Some(away) = chosen.into_iter().flatten().find(|dir| !dir.is_dir()) {
            return Err(Error::Export(text::export_folder_away(&away.display())));
        }
        let pilots = config.pilots_dir(paths);
        let user_files = config.user_dropbox_dir(paths);
        let mut data_files = vec![
            paths.config.clone(),
            paths.profiles.clone(),
            paths.added.clone(),
            paths.folders.clone(),
            paths.pilot_folders.clone(),
            paths.journal.clone(),
            paths.pilot_journal.clone(),
            paths.script_journal.clone(),
            paths.script_blocks.clone(),
            paths.overrides.clone(),
            paths.log.clone(),
        ];
        // What the game wrote into a folder that mods share goes back to the library first.
        if !session.game_running() {
            script_mod::live::collect(&paths.script_mods)?;
            if let Some(pilots) = session.pilots() {
                pilots.take_back()?;
            }
        }
        let on = On {
            pilots: on_in(&paths.pilot_journal, &pilots)?,
            files: {
                let mut files = Vec::new();
                for shelf in dropbox::library_shelves(&user_files, &paths.dropbox_journal) {
                    data_files.push(shelf.journal_path().to_path_buf());
                    for name in on_in(shelf.journal_path(), shelf.library())? {
                        files.push(match shelf.folder() {
                            Some(folder) => format!("{folder}/{name}"),
                            None => name,
                        });
                    }
                }
                files
            },
        };
        Ok(Self {
            mods: session.store.root().to_path_buf(),
            script_mods: paths.script_mods.clone(),
            pilots,
            user_files,
            edit_backups: paths.edit_backups.clone(),
            dropbox_journal: paths.dropbox_journal.clone(),
            data_files,
            settings: Settings {
                theme: config.theme,
                language: config.language,
                rpm: config.rpm,
                mod_editor: config.mod_editor,
                mod_versions: config.mod_versions.clone(),
                script_versions: config.script_versions.clone(),
            },
            profiles: profiles.clone().without_scripts(),
            added: added.clone(),
            folders: folders.clone(),
            pilot_folders: pilot_folders.clone(),
            on,
        })
    }
}

/// The names a journal has linked from inside `library`.
fn on_in(journal: &Path, library: &Path) -> Result<Vec<String>> {
    let journal: Journal = config::load(journal)?;
    Ok(journal
        .entries
        .into_iter()
        .filter(|(_, entry)| link::is_under(library, &entry.src))
        .map(|(name, _)| name)
        .collect())
}

struct Item {
    from: PathBuf,
    /// The entry's name in the archive.
    name: String,
    section: Section,
}

#[derive(Default)]
struct Contents {
    files: Vec<Item>,
    bytes: u64,
    /// What is in the library folders and is not exported, by its name in the archive.
    left_out: Vec<String>,
    counts: Counts,
}

impl Contents {
    fn leave_out(&mut self, name: String) {
        log::warn!("export: left out {name}");
        self.left_out.push(name);
    }

    fn add(&mut self, from: PathBuf, name: String, section: Section) -> Result<()> {
        if !archive::is_safe_name(&name) {
            self.leave_out(name);
            return Ok(());
        }
        let len = fs::metadata(&from).map_err(Error::io(&from))?.len();
        self.bytes += len;
        self.files.push(Item {
            from,
            name,
            section,
        });
        Ok(())
    }

    /// The path and archive name of each entry of `dir`, which may not exist. A name that is not
    /// Unicode is left out.
    fn entries(&mut self, dir: &Path, prefix: &str) -> Result<Vec<(PathBuf, String)>> {
        let listing = match fs::read_dir(dir) {
            Ok(listing) => listing,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Error::io(dir)(e)),
        };
        let mut found = Vec::new();
        for entry in listing {
            let entry = entry.map_err(Error::io(dir))?;
            let file_name = entry.file_name();
            if file_name.to_string_lossy().starts_with(STAGING_PREFIX) {
                continue;
            }
            match entry.file_name().to_str() {
                Some(name) => found.push((entry.path(), format!("{prefix}/{name}"))),
                None => self.leave_out(format!("{prefix}/{}", entry.file_name().to_string_lossy())),
            }
        }
        found.sort();
        Ok(found)
    }

    /// Every file under `dir`. Links are not followed.
    fn walk(&mut self, dir: &Path, prefix: &str, section: Section) -> Result<()> {
        for (path, name) in self.entries(dir, prefix)? {
            let kind = fs::symlink_metadata(&path)
                .map_err(Error::io(&path))?
                .file_type();
            if kind.is_dir() {
                self.walk(&path, &name, section)?;
            } else if kind.is_file() {
                self.add(path, name, section)?;
            } else {
                self.leave_out(name);
            }
        }
        Ok(())
    }

    fn mods(&mut self, root: &Path) -> Result<()> {
        for (path, name) in self.entries(root, "mods")? {
            if let Err(e) = store::read_manifest(&path) {
                log::warn!("export: {e}");
                self.leave_out(name);
                continue;
            }
            self.counts.mods += 1;
            if path.is_dir() {
                self.walk(&path, &name, Section::Mods)?;
            } else {
                self.add(path, name, Section::Mods)?;
            }
        }
        Ok(())
    }

    /// Each version's `package.json` and files. The folders that mods share in the game are
    /// built again from these.
    fn script_mods(&mut self, root: &Path) -> Result<()> {
        let (mods, problems) = script_mod::Library::new(root).scan()?;
        if let Some(problem) = problems.into_iter().next() {
            return Err(Error::Export(problem));
        }
        for m in mods {
            self.counts.script_mods += 1;
            for version in &m.versions {
                let Some(folder) = version.dir().file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let name = format!("script_mods/{}/{folder}", m.id);
                let record = version.dir().join("package.json");
                self.add(record, format!("{name}/package.json"), Section::ScriptMods)?;
                let files = version.files_dir();
                self.walk(&files, &format!("{name}/files"), Section::ScriptMods)?;
            }
        }
        Ok(())
    }

    fn pilots(&mut self, root: &Path) -> Result<()> {
        for (path, name) in self.entries(root, "pilots")? {
            if !pilots::is_library_pilot(&path) {
                self.leave_out(name);
                continue;
            }
            self.counts.pilots += 1;
            if path.is_dir() {
                self.walk(&path, &name, Section::Pilots)?;
            } else {
                self.add(path, name, Section::Pilots)?;
            }
        }
        Ok(())
    }

    fn user_files(&mut self, root: &Path, journal: &Path) -> Result<()> {
        let mut folders = vec![(root.to_path_buf(), "user_files".to_owned())];
        let mut taken = HashSet::new();
        for shelf in dropbox::library_shelves(root, journal) {
            let library = shelf.library();
            let prefix = match shelf.folder() {
                Some(folder) => {
                    // A link is not followed, and is reported with what else is left in `root`.
                    let real = fs::symlink_metadata(library).is_ok_and(|m| m.is_dir());
                    if !real {
                        continue;
                    }
                    let prefix = format!("user_files/{folder}");
                    taken.insert(prefix.clone());
                    folders.push((library.to_path_buf(), prefix.clone()));
                    prefix
                }
                None => "user_files".to_owned(),
            };
            for path in shelf.library_files()? {
                let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let name = format!("{prefix}/{file}");
                taken.insert(name.to_lowercase());
                self.counts.user_files += 1;
                self.add(path, name, Section::UserFiles)?;
            }
        }
        for (dir, prefix) in folders {
            for (_, name) in self.entries(&dir, &prefix)? {
                if !taken.contains(&name.to_lowercase()) {
                    self.leave_out(name);
                }
            }
        }
        Ok(())
    }
}

/// Only what the manager recognizes: a chosen folder can be anything, such as a Desktop.
fn collect(source: &Source) -> Result<Contents> {
    let mut contents = Contents::default();
    contents.mods(&source.mods)?;
    contents.script_mods(&source.script_mods)?;
    contents.pilots(&source.pilots)?;
    contents.user_files(&source.user_files, &source.dropbox_journal)?;
    contents.walk(&source.edit_backups, "edit_backups", Section::EditBackups)?;
    contents.counts.profiles = source.profiles.names().len();
    Ok(contents)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub path: PathBuf,
    pub size: u64,
    pub left_out: Vec<String>,
}

/// Writes the export to `dest`, which is only replaced once the whole archive is on disk.
/// `step` gets the section and the bytes done and in all, and returns false to cancel, which
/// gives `Ok(None)`.
pub fn write(
    source: &Source,
    dest: &Path,
    mut step: impl FnMut(Section, u64, u64) -> bool,
) -> Result<Option<Report>> {
    let contents = collect(source)?;
    refuse_destination(source, &contents, dest)?;
    if contents.files.len() > MAX_ENTRIES - HEADER_ENTRIES {
        return Err(Error::Export(text::export_too_many(MAX_ENTRIES)));
    }
    let folder = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temp = tempfile::Builder::new()
        .prefix(".ndiv-export-")
        .suffix(".part")
        .tempfile_in(folder)
        .map_err(Error::io(folder))?;
    let zip_error = |source| Error::Zip {
        path: dest.to_path_buf(),
        source,
    };
    let mut zip = ZipWriter::new(temp.as_file());
    write_headers(&mut zip, source, &contents, dest)?;

    let mut buffer = vec![0; CHUNK];
    let mut done = 0;
    let mut section = Section::Mods;
    for item in &contents.files {
        section = item.section;
        if !step(section, done, contents.bytes) {
            return Ok(None);
        }
        let changed = || Error::Export(text::export_file_changed(&item.from.display()));
        let mut file = File::open(&item.from).map_err(Error::io(&item.from))?;
        let before = file.metadata().map_err(Error::io(&item.from))?;
        zip.start_file(&item.name, options(&item.name).large_file(true))
            .map_err(zip_error)?;
        let mut copied = 0;
        loop {
            let read = file.read(&mut buffer).map_err(Error::io(&item.from))?;
            if read == 0 {
                break;
            }
            zip.write_all(&buffer[..read]).map_err(Error::io(dest))?;
            copied += read as u64;
            done += read as u64;
            if !step(section, done.min(contents.bytes), contents.bytes) {
                return Ok(None);
            }
        }
        let after = fs::metadata(&item.from).map_err(Error::io(&item.from))?;
        if copied != before.len()
            || after.len() != before.len()
            || after.modified().ok() != before.modified().ok()
        {
            return Err(changed());
        }
    }
    zip.finish().map_err(zip_error)?;
    temp.as_file().sync_all().map_err(Error::io(dest))?;
    if !step(section, contents.bytes, contents.bytes) {
        return Ok(None);
    }
    temp.persist(dest).map_err(|e| Error::io(dest)(e.error))?;
    Ok(Some(Report {
        path: dest.to_path_buf(),
        size: fs::metadata(dest).map_err(Error::io(dest))?.len(),
        left_out: contents.left_out,
    }))
}

fn options(name: &str) -> SimpleFileOptions {
    let stored = Path::new(name)
        .extension()
        .is_some_and(|e| STORED.iter().any(|s| e.eq_ignore_ascii_case(s)));
    SimpleFileOptions::default().compression_method(if stored {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    })
}

/// Writing over a file the export reads, or into a folder it reads, could destroy a source.
fn refuse_destination(source: &Source, contents: &Contents, dest: &Path) -> Result<()> {
    let folders = [
        &source.mods,
        &source.script_mods,
        &source.pilots,
        &source.user_files,
        &source.edit_backups,
    ];
    let read = dest
        .exists()
        .then(|| contents.files.iter().map(|i| &i.from));
    if folders
        .into_iter()
        .chain(&source.data_files)
        .chain(read.into_iter().flatten())
        .any(|own| link::is_under(own, dest))
    {
        return Err(Error::Export(text::export_over_own(&dest.display())));
    }
    Ok(())
}

fn write_headers<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    source: &Source,
    contents: &Contents,
    dest: &Path,
) -> Result<()> {
    let manifest = Manifest {
        // Releases from before mods with code read version 1, from before mod folders, 2, and
        // from before pilot folders, 3.
        version: if !source.pilot_folders.is_empty() {
            Manifest::VERSION
        } else if !source.folders.is_empty() {
            3
        } else if contents.counts.script_mods > 0 {
            2
        } else {
            1
        },
        format: FORMAT.into(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        created: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        counts: contents.counts,
        on: source.on.clone(),
    };
    let json = |value: serde_json::Result<Vec<u8>>| {
        value.map_err(|source| Error::Json {
            path: dest.to_path_buf(),
            source,
        })
    };
    let mut headers = vec![
        ("manifest.json", json(serde_json::to_vec_pretty(&manifest))?),
        (
            "settings.json",
            json(serde_json::to_vec_pretty(&source.settings))?,
        ),
        (
            "profiles.json",
            json(serde_json::to_vec_pretty(&source.profiles))?,
        ),
        (
            "added.json",
            json(serde_json::to_vec_pretty(&source.added))?,
        ),
    ];
    if !source.folders.is_empty() {
        let bytes = json(serde_json::to_vec_pretty(&source.folders))?;
        headers.push(("folders.json", bytes));
    }
    if !source.pilot_folders.is_empty() {
        let bytes = json(serde_json::to_vec_pretty(&source.pilot_folders))?;
        headers.push(("pilot_folders.json", bytes));
    }
    for (name, bytes) in headers {
        zip.start_file(name, options(name))
            .map_err(|source| Error::Zip {
                path: dest.to_path_buf(),
                source,
            })?;
        zip.write_all(&bytes).map_err(Error::io(dest))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::config::AppPaths;
    use crate::store::testutil::make_zip;

    fn put(path: &Path, bytes: impl AsRef<[u8]>) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn manifest_of(id: &str) -> String {
        format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#)
    }

    fn journal(path: &Path, linked: &[(&str, PathBuf)]) {
        let entries: serde_json::Map<String, serde_json::Value> = linked
            .iter()
            .map(|(name, src)| {
                let entry = serde_json::json!({"kind": "copy", "src": src, "state": "done"});
                ((*name).to_owned(), entry)
            })
            .collect();
        put(
            path,
            serde_json::json!({"version": 2, "entries": entries}).to_string(),
        );
    }

    fn session(dir: &Path) -> Session {
        let (session, errors) = Session::open(AppPaths::in_dir(dir), dir);
        assert!(errors.is_empty(), "{errors:?}");
        session
    }

    fn source(dir: &Path) -> Source {
        Source::from_session(&session(dir)).unwrap()
    }

    fn export(dir: &Path, dest: &Path) -> Report {
        write(&source(dir), dest, |_, _, _| true).unwrap().unwrap()
    }

    fn read(zip: &Path, name: &str) -> Vec<u8> {
        let mut zip = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        let mut bytes = Vec::new();
        zip.by_name(name).unwrap().read_to_end(&mut bytes).unwrap();
        bytes
    }

    fn entry_names(zip: &Path) -> BTreeSet<String> {
        let zip = zip::ZipArchive::new(File::open(zip).unwrap()).unwrap();
        zip.file_names().map(|n| n.unwrap().into_owned()).collect()
    }

    fn names(zip: &Path) -> Vec<String> {
        entry_names(zip).into_iter().collect()
    }

    fn listing(dir: &Path) -> BTreeSet<PathBuf> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }

    fn library(dir: &Path) -> Vec<(&'static str, Vec<u8>)> {
        let files: Vec<(&str, &str, Vec<u8>)> = vec![
            (
                "store/alpha/mod.json",
                "mods/alpha/mod.json",
                manifest_of("alpha").into(),
            ),
            (
                "store/alpha/data/g.json",
                "mods/alpha/data/g.json",
                "{}".into(),
            ),
            (
                "custom_pilots/Ace/Ace.glb",
                "pilots/Ace/Ace.glb",
                "glb".into(),
            ),
            (
                "custom_pilots/Ace/pilot.json",
                "pilots/Ace/pilot.json",
                "{}".into(),
            ),
            ("custom_pilots/Loose.glb", "pilots/Loose.glb", "glb".into()),
            ("user_dropbox/el.po", "user_files/el.po", "po".into()),
            ("user_dropbox/a.mp3", "user_files/a.mp3", "mp3".into()),
            (
                "user_dropbox/menu/m.ogg",
                "user_files/menu/m.ogg",
                "ogg".into(),
            ),
            (
                "user_dropbox/base/b.wav",
                "user_files/base/b.wav",
                "wav".into(),
            ),
            (
                "user_dropbox/combat/c.mp3",
                "user_files/combat/c.mp3",
                "mp3".into(),
            ),
            (
                "user_dropbox/decals/d.png",
                "user_files/decals/d.png",
                "png".into(),
            ),
            (
                "edit_backups/alpha/data/g.json.orig",
                "edit_backups/alpha/data/g.json.orig",
                "old".into(),
            ),
        ];
        files
            .into_iter()
            .map(|(on_disk, name, bytes)| {
                put(&dir.join(on_disk), &bytes);
                (name, bytes)
            })
            .collect()
    }

    #[test]
    fn every_kind_of_data_is_in_the_archive_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut expected = library(dir);
        let zipped = dir.join("store/bravo.zip");
        make_zip(&zipped, "bravo", &[]);
        expected.push(("mods/bravo.zip", fs::read(&zipped).unwrap()));
        put(
            &dir.join("config.json"),
            serde_json::json!({
                "version": 2,
                "theme": "dark",
                "rpm": true,
                "game_dir": dir.join("game"),
                "script_hashes": {"x": {"y": "z"}},
                "telemetry": {"on": {"id": "an-install-id"}},
            })
            .to_string(),
        );
        put(&dir.join("deployed.json"), r#"{"version":2,"entries":{}}"#);
        put(&dir.join("ndiv_mod_manager.log"), "log");
        let dest = dir.join("out.zip");

        let report = export(dir, &dest);

        let mut wanted: BTreeSet<String> = expected.iter().map(|(n, _)| (*n).to_owned()).collect();
        wanted.extend(
            [
                "manifest.json",
                "settings.json",
                "profiles.json",
                "added.json",
            ]
            .map(str::to_owned),
        );
        assert_eq!(entry_names(&dest), wanted);
        for (name, bytes) in &expected {
            assert_eq!(&read(&dest, name), bytes, "{name}");
        }
        assert!(report.left_out.is_empty(), "{:?}", report.left_out);
        assert_eq!(report.size, fs::metadata(&dest).unwrap().len());
        let folder = dir.file_name().unwrap().to_str().unwrap();
        for name in wanted.iter().filter(|n| n.ends_with(".json")) {
            let text = String::from_utf8(read(&dest, name)).unwrap();
            for needle in [
                folder,
                "script_hashes",
                "game_dir",
                "_source",
                "telemetry",
                "an-install-id",
            ] {
                assert!(!text.contains(needle), "{name} holds {needle}: {text}");
            }
        }
        let settings: serde_json::Value =
            serde_json::from_slice(&read(&dest, "settings.json")).unwrap();
        assert_eq!(settings["theme"], "dark");
        assert_eq!(settings["rpm"], true);
        let manifest: Manifest = serde_json::from_slice(&read(&dest, "manifest.json")).unwrap();
        assert_eq!(manifest.format, FORMAT);
        assert_eq!(
            manifest.counts,
            Counts {
                mods: 2,
                pilots: 2,
                user_files: 6,
                profiles: 1,
                script_mods: 0
            }
        );
    }

    #[test]
    fn moved_folders_are_read_from_their_new_place() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("manager");
        let moved = tmp.path().join("moved");
        put(&moved.join("mods/alpha/mod.json"), manifest_of("alpha"));
        put(&moved.join("pilots/Ace.glb"), "glb");
        put(&moved.join("files/el.po"), "po");
        put(&dir.join("store/old/mod.json"), manifest_of("old"));
        put(
            &dir.join("config.json"),
            serde_json::json!({
                "version": 2,
                "mods_source": moved.join("mods"),
                "pilots_source": moved.join("pilots"),
                "user_dropbox_source": moved.join("files"),
            })
            .to_string(),
        );
        let dest = tmp.path().join("out.zip");

        export(&dir, &dest);

        assert_eq!(
            names(&dest),
            [
                "added.json",
                "manifest.json",
                "mods/alpha/mod.json",
                "pilots/Ace.glb",
                "profiles.json",
                "settings.json",
                "user_files/el.po",
            ]
        );
    }

    #[test]
    fn a_chosen_folder_that_cannot_be_reached_refuses_the_export() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        put(
            &dir.join("config.json"),
            serde_json::json!({"version": 2, "mods_source": dir.join("unplugged")}).to_string(),
        );
        let refused = Source::from_session(&session(dir));
        assert!(matches!(refused, Err(Error::Export(_))));
    }

    #[test]
    fn what_the_journals_have_on_is_recorded() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        library(dir);
        let files = dir.join("user_dropbox");
        journal(
            &dir.join("deployed_pilots.json"),
            &[
                ("Ace", dir.join("custom_pilots/Ace")),
                ("Elsewhere", dir.join("other/Elsewhere")),
            ],
        );
        journal(
            &dir.join("deployed_localizations.json"),
            &[("el.po", files.join("el.po"))],
        );
        journal(
            &dir.join("deployed_music_menu.json"),
            &[("m.ogg", files.join("menu/m.ogg"))],
        );
        journal(
            &dir.join("deployed_decals.json"),
            &[("d.png", files.join("decals/d.png"))],
        );
        let dest = dir.join("out.zip");

        export(dir, &dest);

        let manifest: Manifest = serde_json::from_slice(&read(&dest, "manifest.json")).unwrap();
        assert_eq!(manifest.on.pilots, ["Ace"]);
        assert_eq!(manifest.on.files, ["el.po", "menu/m.ogg", "decals/d.png"]);
    }

    #[cfg(windows)]
    #[test]
    fn unrecognized_files_and_nested_links_are_left_out_and_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        put(&dir.join("store/alpha/mod.json"), manifest_of("alpha"));
        put(&dir.join("store/holiday.doc"), "private");
        put(&dir.join("custom_pilots/notes/todo.txt"), "private");
        put(&dir.join("user_dropbox/taxes.pdf"), "private");
        put(&dir.join("user_dropbox/menu/readme.txt"), "private");
        put(&dir.join("user_dropbox/other/a.mp3"), "mp3");
        put(&dir.join("private/secret.txt"), "private");
        junction::create(dir.join("private"), dir.join("store/alpha/linked")).unwrap();
        junction::create(dir.join("private"), dir.join("user_dropbox/base")).unwrap();
        let dest = dir.join("out.zip");

        let report = export(dir, &dest);

        assert_eq!(
            names(&dest),
            [
                "added.json",
                "manifest.json",
                "mods/alpha/mod.json",
                "profiles.json",
                "settings.json",
            ]
        );
        let mut left_out = report.left_out;
        left_out.sort();
        assert_eq!(
            left_out,
            [
                "mods/alpha/linked",
                "mods/holiday.doc",
                "pilots/notes",
                "user_files/base",
                "user_files/menu/readme.txt",
                "user_files/other",
                "user_files/taxes.pdf",
            ]
        );
    }

    #[test]
    fn a_cancelled_export_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        library(dir);
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        let source = source(dir);
        let mut steps = 0;

        let report = write(&source, &out.join("a.zip"), |_, _, _| {
            steps += 1;
            steps < 5
        })
        .unwrap();

        assert_eq!(report, None);
        assert_eq!(listing(&out), BTreeSet::new());
    }

    #[test]
    fn a_failed_export_leaves_the_old_file_as_it_was() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        library(dir);
        let out = dir.join("out");
        let dest = out.join("a.zip");
        put(&dest, "the old export");
        let source = source(dir);
        let gone = dir.join("edit_backups/alpha/data/g.json.orig");

        let failed = write(&source, &dest, |_, _, _| {
            let _ = fs::remove_file(&gone);
            true
        });

        let message = failed.unwrap_err().to_string();
        assert!(message.contains("g.json.orig"), "{message}");
        assert_eq!(listing(&out), BTreeSet::from([dest.clone()]));
        assert_eq!(fs::read(&dest).unwrap(), b"the old export");
    }

    #[test]
    fn a_file_that_changes_while_it_is_read_fails_the_export() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        put(&dir.join("user_dropbox/a.mp3"), vec![0; CHUNK * 2]);
        let out = dir.join("out");
        fs::create_dir(&out).unwrap();
        let source = source(dir);
        let song = dir.join("user_dropbox/a.mp3");

        let failed = write(&source, &out.join("a.zip"), |_, done, _| {
            if done == CHUNK as u64 {
                let mut file = fs::OpenOptions::new().append(true).open(&song).unwrap();
                file.write_all(b"more").unwrap();
            }
            true
        });

        let message = failed.unwrap_err().to_string();
        assert!(message.contains("a.mp3"), "{message}");
        assert_eq!(listing(&out), BTreeSet::new());
    }

    #[test]
    fn the_export_is_not_written_over_the_managers_own_data() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        library(dir);
        let source = source(dir);
        for own in [
            "store/backup.zip",
            "custom_pilots/Ace/backup.zip",
            "user_dropbox/a.mp3",
            "edit_backups/backup.zip",
            "PROFILES.json",
            "deployed_music_menu.json",
        ] {
            let refused = write(&source, &dir.join(own), |_, _, _| true);
            assert!(matches!(refused, Err(Error::Export(_))), "{own}");
        }
        assert_eq!(fs::read(dir.join("user_dropbox/a.mp3")).unwrap(), b"mp3");
    }
}
