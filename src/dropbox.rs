//! The User Dropbox: the manager's copies of every file the game accepts in `user-dropbox/`.
//!
//! Translations (`.po`) are listed by the game under SETTINGS > GAMEPLAY > LANGUAGE; music
//! (`.mp3`, `.ogg`, `.wav`) is played under MY MUSIC (game version 0.7.6 and newer). Both live in
//! one library folder, the User Dropbox folder, and are listed here in one place. One switched on
//! is a hard link from `user-dropbox/` to the file in the library, or a copy when the game is on
//! another drive, made and removed by `Deployment` like a zipped mod. Anything else in the game's
//! folder, such as its own `README.txt`, is never touched.
//!
//! The library has the game's music folders (`game::MusicPlace`): `menu/` in the library is linked
//! into `user-dropbox/menu/`. Each folder is a `Dropbox` of its own, with its own journal.
//!
//! Decals (`.png`, `.jpg`) work the same way, with `decals/` in the library linked into the game's
//! own `decals/` folder, not into `user-dropbox/`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use zip::result::ZipError;

use crate::archive::{self, ReadError};
use crate::config;
use crate::deploy::{Deployment, DesiredLink, Journal, JournalEntry, SyncReport};
use crate::error::{Error, Result};
use crate::game::{self, MusicPlace};
use crate::import;
use crate::link::{self, LinkKind};
use crate::override_cfg::OVERRIDE_FILE;
use crate::sound;
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Translation,
    Music,
    Decal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// Only in the library.
    Off,
    /// The game has our link or copy to the library file.
    Linked,
    /// The game has a file we did not put there.
    InGame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserFile {
    /// File name, which is how the game and the journal refer to it.
    pub name: String,
    pub kind: FileKind,
    /// The folder it is in. A translation is always in `Anywhere`.
    pub place: MusicPlace,
    /// The `Language` header for a translation; format and size for music, such as `WAV · 35.6 MB`.
    pub detail: String,
    pub state: FileState,
    /// The library file, or the game's own file when `InGame`.
    pub path: PathBuf,
}

impl UserFile {
    /// What tells this file from every other: its lower case name, after its folder if it is in
    /// one. A file name has no `/`, so the two can't be confused.
    pub fn key(&self) -> String {
        let name = self.name.to_lowercase();
        match self.place.folder() {
            Some(folder) => format!("{folder}/{name}"),
            None => name,
        }
    }
}

/// Where a dropped file goes: over the library's file of that name, or else `Anywhere`.
pub fn place_for_drop(listed: &[UserFile], file: &Path) -> MusicPlace {
    let name = file_name(file).to_lowercase();
    listed
        .iter()
        .find(|f| f.state != FileState::InGame && f.name.to_lowercase() == name)
        .map_or(MusicPlace::Anywhere, |f| f.place)
}

/// A file copied into the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedFile {
    pub name: String,
    pub kind: FileKind,
    /// A file of that name was already in the library and has been replaced.
    pub existed: bool,
    /// The replaced file was linked into the game by the manager.
    pub was_on: bool,
}

/// The library's folder for decals.
const DECALS_LIBRARY: &str = "decals";

/// What `Dropbox::add_for_drop` did with a dropped file, or left for the caller to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddOutcome {
    /// A new translation, stored in the library and left unticked.
    TranslationAdded(AddedFile),
    /// A replaced translation. `relinked` is false while the game was running.
    TranslationUpdated { file: AddedFile, relinked: bool },
    /// A new song or decal, switched on in the game straight away.
    AddedAndOn(AddedFile),
    /// A new song or decal to switch on once the game closes.
    AddedWaiting(AddedFile),
    /// A replaced file that was on, relinked to the new one straight away.
    UpdatedRelinked(AddedFile),
    /// A replaced file that was on, to relink to the new one once the game closes.
    UpdatedWaiting(AddedFile),
    /// A replaced file that had been left off: still unticked, not switched on again.
    UpdatedOff(AddedFile),
}

pub struct Dropbox {
    place: MusicPlace,
    /// Holds decals and nothing else; every other `Dropbox` holds none.
    decals: bool,
    library: PathBuf,
    /// The game's `user-dropbox/`, or its `decals/`.
    in_game: PathBuf,
    journal: PathBuf,
}

/// Each folder of the library at `library`, with its journal, for reading them when there may be
/// no game folder. `journal` is the one `Dropbox::new` takes. Only the library side may be used.
pub(crate) fn library_shelves(library: &Path, journal: &Path) -> impl Iterator<Item = Dropbox> {
    let no_game = Path::new("");
    MusicPlace::ALL
        .into_iter()
        .map(move |place| Dropbox::new(library, no_game, journal).at(place))
        .chain([Dropbox::decals(library, no_game, journal)])
}

fn refuse(message: impl Into<String>) -> Error {
    Error::UserFile(message.into())
}

/// What kind of file `path` is by its extension, if the game accepts it in `user-dropbox/`.
pub fn kind_of(path: &Path) -> Option<FileKind> {
    let ext = path.extension()?;
    if ext.eq_ignore_ascii_case(game::TRANSLATION_EXTENSION) {
        Some(FileKind::Translation)
    } else if sound::EXTENSIONS
        .iter()
        .any(|music| ext.eq_ignore_ascii_case(music))
    {
        Some(FileKind::Music)
    } else if game::DECAL_EXTENSIONS
        .iter()
        .any(|picture| ext.eq_ignore_ascii_case(picture))
    {
        Some(FileKind::Decal)
    } else {
        None
    }
}

/// Whether `path` has an extension the game accepts in `user-dropbox/` or `decals/`.
pub fn is_user_file(path: &Path) -> bool {
    kind_of(path).is_some()
}

/// How much the translations in one zip may unpack to.
const MAX_ZIPPED_TRANSLATIONS: u64 = 100 * 1024 * 1024;

/// The translations of a dropped zip, unpacked into a temporary folder that goes when this does.
#[derive(Debug)]
pub struct ZippedTranslations {
    files: Vec<PathBuf>,
    _folder: tempfile::TempDir,
}

impl ZippedTranslations {
    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }
}

/// Unpacks the translations of a dropped zip, whatever folders they are in. `None` leaves the path
/// to be added as anything else would be: it is no readable zip, holds no translation, or is a mod,
/// a mod with code or an export.
pub fn unpack_translations(path: &Path) -> Result<Option<ZippedTranslations>> {
    unpack_translations_within(path, MAX_ZIPPED_TRANSLATIONS)
}

fn unpack_translations_within(path: &Path, max: u64) -> Result<Option<ZippedTranslations>> {
    let is_zip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
    if !is_zip {
        return Ok(None);
    }
    let Ok(mut zip) = archive::open(path) else {
        return Ok(None);
    };
    let entries = zipped_translations(&zip).unwrap_or_default();
    if entries.is_empty() || import::may_be_export(&mut zip, path) {
        return Ok(None);
    }

    let limit = |reason| Error::ZipLimit {
        path: path.to_path_buf(),
        reason,
    };
    let folder = tempfile::tempdir().map_err(Error::io(std::env::temp_dir()))?;
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut left = max;
    for (index, entry_name) in entries {
        if !import::is_writable_name(&entry_name) {
            return Err(Error::UnsafePath {
                path: path.to_path_buf(),
                name: entry_name,
            });
        }
        let name = entry_name.rsplit('/').next().unwrap_or_default();
        if !seen.insert(name.to_lowercase()) {
            return Err(limit(text::zip_same_translation(name)));
        }
        let mut entry = zip.by_index(index).map_err(|source| Error::Zip {
            path: path.to_path_buf(),
            source,
        })?;
        if entry.size() > left {
            return Err(limit(text::zip_translations_too_big(archive::megabytes(
                max,
            ))));
        }
        let bytes = archive::read_entry(&mut entry, left)
            .map_err(|error| unreadable_entry(path, &entry_name, error))?;
        left -= bytes.len() as u64;
        let file = folder.path().join(name);
        link::write_new_file(&file, &bytes)?;
        files.push(file);
    }
    Ok(Some(ZippedTranslations {
        files,
        _folder: folder,
    }))
}

/// The index and `/`-separated name of each `.po` in a zip, or `None` if it also holds something
/// that makes it a mod.
fn zipped_translations(zip: &archive::FileZip) -> Option<Vec<(usize, String)>> {
    let mut found = Vec::new();
    for index in 0..zip.len() {
        // Some Windows tools write `\` between folders, which the format does not allow.
        let name = zip.name_for_index(index)?.ok()?.replace('\\', "/");
        // Others start every name with `./`.
        let name = name.strip_prefix("./").unwrap_or(&name).to_owned();
        // macOS adds a `._el.po` in `__MACOSX/` for every `el.po`.
        if name.ends_with('/') || name.starts_with("__MACOSX/") {
            continue;
        }
        let file = name.rsplit('/').next().unwrap_or_default().to_lowercase();
        if file == game::MANIFEST_FILE || file == OVERRIDE_FILE || file.ends_with(".gd") {
            return None;
        }
        if kind_from_name(&file) == Some(FileKind::Translation) {
            found.push((index, name));
        }
    }
    Some(found)
}

/// Says what is wrong with an entry whose stated size is within the limit it was read with.
fn unreadable_entry(path: &Path, entry: &str, error: ReadError) -> Error {
    let source = match error {
        // A wrong checksum, or more bytes than the zip states: `read_entry` takes both for this.
        ReadError::TooBig { .. } => ZipError::InvalidArchive("the contents do not match".into()),
        ReadError::Io(source) => match source.kind() {
            io::ErrorKind::Unsupported => ZipError::UnsupportedArchive("compression method"),
            io::ErrorKind::InvalidInput | io::ErrorKind::UnexpectedEof => ZipError::Io(source),
            _ => return Error::io(path)(source),
        },
        ReadError::NotAFile => return error.into_error(path, entry),
    };
    Error::Zip {
        path: path.to_path_buf(),
        source,
    }
}

/// The accepted files directly in `dir`, or none when it doesn't exist yet.
fn accepted_files(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let path = entry.map_err(Error::io(dir))?.path();
        if path.is_file() && is_user_file(&path) {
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

/// `WAV · 35.6 MB`, or `PNG · 12 KB` for under 0.1 MB: the extension in capitals and the file size, read from the directory entry.
fn size_detail(path: &Path) -> String {
    let format = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_uppercase())
        .unwrap_or_default();
    let bytes = fs::metadata(path).map(|m| m.len()).unwrap_or(0) as f64;
    let megabytes = bytes / (1024.0 * 1024.0);
    if megabytes < 0.1 {
        format!("{format} · {:.0} KB", (bytes / 1024.0).ceil())
    } else {
        format!("{format} · {megabytes:.1} MB")
    }
}

fn detail_of(path: &Path, kind: FileKind) -> String {
    match kind {
        FileKind::Translation => language_of(path),
        FileKind::Music | FileKind::Decal => size_detail(path),
    }
}

/// Whether the file's header is that of the picture its extension says. The game loads by
/// extension, so a JPEG named `.png` would not show.
fn check_decal(path: &Path) -> std::result::Result<(), String> {
    let by_name = image::ImageFormat::from_path(path).ok();
    let read = image::ImageReader::open(path).and_then(|r| r.with_guessed_format());
    let ok = read.is_ok_and(|r| r.format() == by_name && r.into_dimensions().is_ok());
    let extension = path.extension().unwrap_or_default().to_string_lossy();
    if ok {
        Ok(())
    } else {
        Err(text::not_that_picture(&extension.to_ascii_lowercase()))
    }
}

fn kind_from_name(name: &str) -> Option<FileKind> {
    kind_of(Path::new(name))
}

/// Compared a buffer at a time: a music file in the library may be large.
fn same_contents(a: &Path, b: &Path) -> Result<bool> {
    let open = |path: &Path| fs::File::open(path).map_err(Error::io(path));
    let (left, right) = (open(a)?, open(b)?);
    let length = |file: &fs::File, path| file.metadata().map(|m| m.len()).map_err(Error::io(path));
    if length(&left, a)? != length(&right, b)? {
        return Ok(false);
    }
    let (mut left, mut right) = (BufReader::new(left), BufReader::new(right));
    loop {
        let x = left.fill_buf().map_err(Error::io(a))?;
        let y = right.fill_buf().map_err(Error::io(b))?;
        let shared = x.len().min(y.len());
        if shared == 0 {
            return Ok(x.len() == y.len());
        }
        if x[..shared] != y[..shared] {
            return Ok(false);
        }
        left.consume(shared);
        right.consume(shared);
    }
}

impl Dropbox {
    pub fn new(library: impl Into<PathBuf>, game_dir: &Path, journal: impl Into<PathBuf>) -> Self {
        Self {
            place: MusicPlace::Anywhere,
            decals: false,
            library: library.into(),
            in_game: game::translations_dir(game_dir),
            journal: journal.into(),
        }
    }

    /// The decals of the same library: its `decals/`, linked into the game's `decals/`.
    /// `library` and `journal` are the ones `new` takes.
    pub fn decals(library: &Path, game_dir: &Path, journal: &Path) -> Self {
        Self {
            place: MusicPlace::Anywhere,
            decals: true,
            library: library.join(DECALS_LIBRARY),
            in_game: game_dir.join(game::DECALS_DIR),
            journal: journal.with_file_name("deployed_decals.json"),
        }
    }

    pub(crate) fn accepts(&self, kind: FileKind) -> bool {
        match kind {
            FileKind::Translation => !self.decals && self.place == MusicPlace::Anywhere,
            FileKind::Music => !self.decals,
            FileKind::Decal => self.decals,
        }
    }

    /// This dropbox, which must be the `Anywhere` one, narrowed to the folder of `place`.
    pub fn at(self, place: MusicPlace) -> Self {
        let Some(folder) = place.folder() else {
            return self;
        };
        Self {
            place,
            decals: false,
            library: self.library.join(folder),
            in_game: self.in_game.join(folder),
            journal: self
                .journal
                .with_file_name(format!("deployed_music_{folder}.json")),
        }
    }

    /// Refuses to change anything through a music folder that is a link to somewhere else.
    fn check_folders(&self) -> Result<()> {
        // The game's `decals/` is left alone here, as `user-dropbox/` itself is.
        let (folder, checked) = match self.place.folder() {
            Some(folder) => (folder, vec![&self.library, &self.in_game]),
            None if self.decals => (DECALS_LIBRARY, vec![&self.library]),
            None => return Ok(()),
        };
        match checked
            .into_iter()
            .find(|dir| link::is_reparse_or_symlink(dir))
        {
            Some(dir) => Err(link::unsafe_path(dir.parent().unwrap_or(dir), folder)),
            None => Ok(()),
        }
    }

    /// The files directly in `dir` that this `Dropbox` holds.
    fn accepted_in(&self, dir: &Path) -> Result<Vec<PathBuf>> {
        let mut files = accepted_files(dir)?;
        files.retain(|f| kind_of(f).is_some_and(|kind| self.accepts(kind)));
        Ok(files)
    }

    pub fn deployment(&self) -> Deployment {
        Deployment::new(&self.in_game, &self.journal)
    }

    /// The library folder the manager keeps its copies in.
    pub fn library(&self) -> &Path {
        &self.library
    }

    /// The files of the library folder that this `Dropbox` holds.
    pub(crate) fn library_files(&self) -> Result<Vec<PathBuf>> {
        self.accepted_in(&self.library)
    }

    pub(crate) fn journal_path(&self) -> &Path {
        &self.journal
    }

    /// The folder of the User Dropbox folder that this one's library is, unless it is the folder
    /// itself.
    pub(crate) fn folder(&self) -> Option<&'static str> {
        if self.decals {
            Some(DECALS_LIBRARY)
        } else {
            self.place.folder()
        }
    }

    /// Whether the game's `name` is the link or copy the journal says we made, from the library.
    fn is_ours(&self, journal: &Journal, name: &str) -> bool {
        let Ok(dst) = link::child(&self.in_game, name) else {
            return false;
        };
        journal.entries.get(name).is_some_and(|e| {
            link::is_under(&self.library, &e.src)
                && e.identity
                    .as_ref()
                    .is_some_and(|id| link::verify(e.kind, id, &dst))
        })
    }

    /// Every accepted file in the game or the library, by file name.
    pub fn list(&self) -> Result<Vec<UserFile>> {
        let journal = self.deployment().load_journal()?;
        // Keyed by lower case name: Windows file names are case-insensitive.
        let mut found = BTreeMap::<String, UserFile>::new();
        let mut add = |name: String, state, path: PathBuf| {
            if let Some(kind) = kind_from_name(&name) {
                let detail = detail_of(&path, kind);
                found
                    .entry(name.to_lowercase())
                    .or_insert_with(|| UserFile {
                        name,
                        kind,
                        place: self.place,
                        detail,
                        state,
                        path,
                    });
            }
        };
        for path in self.accepted_in(&self.in_game)? {
            let name = file_name(&path);
            match journal.entries.get(&name) {
                // Without the library file, the game's is the only one left.
                Some(entry) if entry.src.is_file() && self.is_ours(&journal, &name) => {
                    add(name, FileState::Linked, entry.src.clone());
                }
                _ => add(name, FileState::InGame, path),
            }
        }
        for path in self.accepted_in(&self.library)? {
            add(file_name(&path), FileState::Off, path);
        }
        Ok(found.into_values().collect())
    }

    /// Switches a file on or off in the game. The game must not be running.
    pub fn set(&self, name: &str, on: bool) -> Result<()> {
        self.check_folders()?;
        let library = link::child(&self.library, name)?;
        if on {
            if link::is_reparse_or_symlink(&library) {
                return Err(link::unsafe_path(&self.library, name));
            }
            if !library.is_file() {
                // Already in the game, and not from here.
                return Ok(());
            }
            return self.link(name, true);
        }
        let journal = self.deployment().load_journal()?;
        if library.is_file() && self.is_ours(&journal, name) {
            return self.link(name, false);
        }
        self.move_to_library(name)
    }

    /// Copies a file into the library. A file of the same name is replaced, which is how a newer
    /// translation or song is installed. Music is checked first, the way the game would take it.
    pub fn add(&self, file: &Path) -> Result<AddedFile> {
        self.check_folders()?;
        if !file.is_file() {
            return Err(refuse(text::not_a_user_file(&file.display())));
        }
        let Some(kind) = kind_of(file).filter(|&kind| self.accepts(kind)) else {
            return Err(refuse(text::not_a_user_file(&file.display())));
        };
        let name = file_name(file);
        if kind == FileKind::Music
            && let Err(why) = sound::check_music(file, game::MUSIC_MAX_MEGABYTES)
        {
            return Err(refuse(text::sound_refused(&name, &why)));
        }
        if kind == FileKind::Decal
            && let Err(why) = check_decal(file)
        {
            return Err(refuse(text::sound_refused(&name, &why)));
        }
        let dst = link::child(&self.library, &name)?;
        if link::is_reparse_or_symlink(&dst) {
            return Err(link::unsafe_path(&self.library, &name));
        }
        let existed = dst.is_file();
        let was_on = existed && self.is_linked(&name)?;
        if existed && same_contents(file, &dst)? {
            return Ok(AddedFile {
                name,
                kind,
                existed,
                was_on,
            });
        }
        fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
        // Through a rename, so the game's hard link keeps the old file until it is relinked.
        let mut tmp_os = dst.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp = PathBuf::from(tmp_os);
        link::clear_tmp(&tmp)?;
        link::create(LinkKind::Copy, file, &tmp)?;
        if link::is_reparse_or_symlink(&dst) {
            let _ = fs::remove_file(&tmp);
            return Err(link::unsafe_path(&self.library, &name));
        }
        if let Err(e) = fs::rename(&tmp, &dst) {
            let _ = fs::remove_file(&tmp);
            return Err(Error::io(&dst)(e));
        }
        Ok(AddedFile {
            name,
            kind,
            existed,
            was_on,
        })
    }

    /// Adds a dropped file and applies the User files rules: translations wait unticked, a new
    /// song is switched on (now, or once the game closes when `game_running`), and a replaced
    /// song is relinked only if it was on. The caller switches on a `MusicSwitchOnLater` file
    /// once the game has closed.
    pub fn add_for_drop(&self, file: &Path, game_running: bool) -> Result<AddOutcome> {
        let added = self.add(file)?;
        match added.kind {
            FileKind::Translation if !added.existed => Ok(AddOutcome::TranslationAdded(added)),
            FileKind::Translation => {
                let relinked = if game_running {
                    false
                } else {
                    self.sync()?;
                    true
                };
                Ok(AddOutcome::TranslationUpdated {
                    file: added,
                    relinked,
                })
            }
            FileKind::Music | FileKind::Decal if added.existed && !added.was_on => {
                Ok(AddOutcome::UpdatedOff(added))
            }
            FileKind::Music | FileKind::Decal if added.existed && game_running => {
                Ok(AddOutcome::UpdatedWaiting(added))
            }
            FileKind::Music | FileKind::Decal if added.existed => {
                self.sync()?;
                Ok(AddOutcome::UpdatedRelinked(added))
            }
            FileKind::Music | FileKind::Decal if game_running => {
                Ok(AddOutcome::AddedWaiting(added))
            }
            FileKind::Music | FileKind::Decal => {
                self.set(&added.name, true)?;
                Ok(AddOutcome::AddedAndOn(added))
            }
        }
    }

    /// Whether the journal says the game's `name` is our current link to the library file.
    fn is_linked(&self, name: &str) -> Result<bool> {
        let library = link::child(&self.library, name)?;
        let journal = self.deployment().load_journal()?;
        let linked = self.is_ours(&journal, name)
            && journal.entries.get(name).is_some_and(|e| e.src == library);
        Ok(linked)
    }

    /// Relinks what is switched on, after a library file changed.
    pub fn sync(&self) -> Result<()> {
        self.apply(None)
    }

    /// What `delete` removes: the library file, and the game's file when it isn't our link to it.
    pub fn files(&self, name: &str) -> Result<Vec<PathBuf>> {
        let library = link::child(&self.library, name)?;
        let game = link::child(&self.in_game, name)?;
        let journal = self.deployment().load_journal()?;
        let linked = library.is_file() && self.is_ours(&journal, name);
        Ok([
            (library.is_file(), library),
            (game.is_file() && !linked, game),
        ]
        .into_iter()
        .filter_map(|(there, path)| there.then_some(path))
        .collect())
    }

    /// Takes a file out of the game and deletes it for good. The game must not be running.
    pub fn delete(&self, name: &str) -> Result<()> {
        self.check_folders()?;
        let game = link::child(&self.in_game, name)?;
        let files = self.files(name)?;
        let dep = self.deployment();
        if self.is_ours(&dep.load_journal()?, name) && !files.contains(&game) {
            let report = dep.unlink(&BTreeSet::from([name.to_owned()]))?;
            if let Some((n, why)) = report.refused.iter().chain(&report.failed).next() {
                return Err(refuse(format!("{n}: {why}")));
            }
        }
        files.iter().try_for_each(|p| link::delete_path(p))
    }

    /// Moves a song to another folder, in the library and, if it is on, in the game. The game must
    /// not be running.
    pub fn move_song(&self, name: &str, to: &Self) -> Result<()> {
        if self.place == to.place {
            return Ok(());
        }
        self.check_folders()?;
        to.check_folders()?;
        let src = link::child(&self.library, name)?;
        let dst = link::child(&to.library, name)?;
        if link::is_reparse_or_symlink(&src) {
            return Err(link::unsafe_path(&self.library, name));
        }
        let taken = |path: &Path| fs::symlink_metadata(path).is_ok();
        if taken(&dst) || taken(&link::child(&to.in_game, name)?) {
            return Err(refuse(text::song_already_there(name)));
        }
        let on = link::child(&self.in_game, name)?.is_file();
        if on {
            // Leaves a song that was only in the game in the library.
            self.set(name, false)?;
        }
        let moved = fs::create_dir_all(&to.library).and_then(|()| fs::rename(&src, &dst));
        if let Err(e) = moved {
            if on {
                self.set(name, true)?;
            }
            return Err(Error::io(&dst)(e));
        }
        if on { to.set(name, true) } else { Ok(()) }
    }

    fn link(&self, name: &str, on: bool) -> Result<()> {
        self.apply(Some((name, on)))
    }

    fn trusted(&self, e: &JournalEntry) -> bool {
        link::is_under(&self.library, &e.src) && !link::is_reparse_or_symlink(&e.src)
    }

    fn desired(&self, name: &str, src: PathBuf) -> DesiredLink {
        DesiredLink {
            name: name.to_owned(),
            kind: LinkKind::choose(false, link::same_volume(&src, &self.in_game)),
            src,
        }
    }

    /// Makes every link or copy the journal records that this game folder lacks. A file of the
    /// same name already there is kept, reported as refused and dropped from the journal. The
    /// game must not be running.
    pub fn restore(&self) -> Result<SyncReport> {
        self.check_folders()?;
        let dep = self.deployment();
        let journal = dep.load_journal()?;
        if journal.entries.is_empty() {
            return Ok(SyncReport::default());
        }
        // First, because a folder that isn't there looks like one on another drive.
        fs::create_dir_all(&self.in_game).map_err(Error::io(&self.in_game))?;
        let desired: Vec<DesiredLink> = journal
            .entries
            .iter()
            .filter(|(_, e)| e.src.is_file() && self.trusted(e))
            .map(|(n, e)| self.desired(n, e.src.clone()))
            .collect();
        let missing = journal
            .entries
            .iter()
            .filter(|(_, e)| !e.src.is_file() || !self.trusted(e))
            .map(|(n, _)| game::entry_id(n).to_owned())
            .collect();
        dep.sync_keeping_unreachable(&desired, &missing)
    }

    /// Brings the game's folder to the files already linked, plus or minus `change`.
    fn apply(&self, change: Option<(&str, bool)>) -> Result<()> {
        // First, because a folder that isn't there looks like one on another drive.
        fs::create_dir_all(&self.in_game).map_err(Error::io(&self.in_game))?;
        let dep = self.deployment();
        let journal = dep.load_journal()?;
        let changed = change.map(|(name, _)| name);
        let mut desired: Vec<DesiredLink> = journal
            .entries
            .iter()
            .filter(|(n, e)| Some(n.as_str()) != changed && e.src.is_file() && self.trusted(e))
            .filter(|(n, _)| self.is_ours(&journal, n))
            .map(|(n, e)| self.desired(n, e.src.clone()))
            .collect();
        if let Some((name, true)) = change {
            let src = link::child(&self.library, name)?;
            let _ = link::child(&self.in_game, name)?;
            desired.push(self.desired(name, src));
        }
        // A link whose library file is gone, or whose journal source is outside the library, is
        // left where it is.
        let orphaned: BTreeSet<String> = journal
            .entries
            .iter()
            .filter(|(n, e)| Some(n.as_str()) != changed && (!e.src.is_file() || !self.trusted(e)))
            .map(|(n, _)| game::entry_id(n).to_owned())
            .collect();
        let report = dep.sync_keeping_unreachable(&desired, &orphaned)?;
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
        let src = link::child(&self.in_game, name)?;
        if link::is_reparse_or_symlink(&src) {
            return Err(link::unsafe_path(&self.in_game, name));
        }
        if !src.is_file() {
            return Ok(());
        }
        let dst = link::child(&self.library, name)?;
        if link::is_reparse_or_symlink(&dst) {
            return Err(link::unsafe_path(&self.library, name));
        }
        if dst.is_file() {
            if !same_contents(&src, &dst)? {
                return Err(refuse(text::file_in_both(name)));
            }
        } else {
            fs::create_dir_all(&self.library).map_err(Error::io(&self.library))?;
            link::create(LinkKind::Copy, &src, &dst)?;
        }
        fs::remove_file(&src).map_err(Error::io(&src))
    }
}

/// `path` without the leading `prefix`, comparing names case-insensitively the way Windows does.
fn strip_prefix_ci(path: &Path, prefix: &Path) -> Option<PathBuf> {
    let path: Vec<_> = path.components().collect();
    let prefix: Vec<_> = prefix.components().collect();
    if prefix.len() > path.len() {
        return None;
    }
    let same = prefix.iter().zip(&path).all(|(a, b)| {
        a.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
    });
    same.then(|| path[prefix.len()..].iter().collect())
}

/// First start after the separate folders became one: renames the old default `localizations\`
/// library folder to `user_dropbox\` and points the journal's sources at the new place. Does
/// nothing when the old folder is not there or the new one already exists.
pub fn carry_over_library(old: &Path, new: &Path, journal_path: &Path) -> Result<bool> {
    if !old.is_dir() || new.exists() {
        return Ok(false);
    }
    fs::rename(old, new).map_err(Error::io(new))?;
    let mut journal: Journal = config::load(journal_path)?;
    let mut changed = false;
    for entry in journal.entries.values_mut() {
        if let Some(rest) = strip_prefix_ci(&entry.src, old) {
            entry.src = new.join(rest);
            changed = true;
        }
    }
    if changed {
        config::save(journal_path, &journal)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::unstable::write::FileOptionsExt;
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::config::AppPaths;
    use crate::export;
    use crate::session::Session;

    const EL: (&str, &[u8]) = ("el.po", b"greek");

    fn stored() -> SimpleFileOptions {
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)
    }

    fn zip_with(dir: &Path, options: SimpleFileOptions, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join("pack.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    fn zip_of(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
        zip_with(dir, SimpleFileOptions::default(), files)
    }

    /// What the window says about a zip that is refused.
    fn refusal(result: Result<Option<ZippedTranslations>>) -> String {
        result.unwrap_err().not_added("pack.zip")
    }

    fn says(why: &str) -> String {
        text::not_added("pack.zip", why)
    }

    /// Overwrites `bytes` at `offset` from where `marker` starts.
    fn patch(path: &Path, marker: &[u8], offset: usize, bytes: &[u8]) {
        let mut zip = fs::read(path).unwrap();
        let at = zip.windows(marker.len()).position(|w| w == marker);
        let at = at.unwrap() + offset;
        zip[at..at + bytes.len()].copy_from_slice(bytes);
        fs::write(path, zip).unwrap();
    }

    #[test]
    fn the_translations_in_a_zip_are_unpacked_whatever_folder_they_are_in() {
        let t = tempfile::tempdir().unwrap();
        let path = zip_of(
            t.path(),
            &[
                ("README.txt", b"read me"),
                EL,
                ("Pack/fr/fr.PO", b"french"),
                ("Pack\\de\\de.po", b"german"),
                ("./ja/ja.po", b"japanese"),
                ("Pack/what?.txt", b"no name for Windows"),
                ("__MACOSX/Pack/fr/._fr.PO", b"resource fork"),
            ],
        );
        let unpacked = unpack_translations(&path).unwrap().unwrap();
        let found: BTreeMap<String, Vec<u8>> = unpacked
            .files()
            .iter()
            .map(|file| (file_name(file), fs::read(file).unwrap()))
            .collect();
        let wanted = [
            ("de.po", "german"),
            ("el.po", "greek"),
            ("fr.PO", "french"),
            ("ja.po", "japanese"),
        ];
        assert_eq!(
            found,
            wanted.map(|(name, text)| (name.into(), text.into())).into()
        );
    }

    #[test]
    fn a_zip_that_is_not_just_translations_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        for files in [
            &[("README.txt", b"no translation".as_slice())][..],
            &[EL, ("mod.json", b"{}")],
            &[EL, ("Pack/Deep/Mod.JSON", b"{}")],
            &[EL, ("Pack\\Override.cfg", b"")],
            &[EL, ("Cam/Boot.GD", b"")],
            &[EL, ("a/EL.po", b""), ("mod.json", b"{}")],
        ] {
            let path = zip_of(t.path(), files);
            assert!(unpack_translations(&path).unwrap().is_none(), "{files:?}");
        }

        let zip = zip_of(t.path(), &[EL]);
        let other = t.path().join("pack.cbz");
        fs::copy(&zip, &other).unwrap();
        assert!(unpack_translations(&other).unwrap().is_none());
        fs::write(&zip, "not a zip").unwrap();
        assert!(unpack_translations(&zip).unwrap().is_none());
    }

    #[test]
    fn an_export_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        let library = t.path().join("user_dropbox");
        fs::create_dir_all(&library).unwrap();
        fs::write(library.join(EL.0), EL.1).unwrap();
        let (session, errors) = Session::open(AppPaths::in_dir(t.path()), t.path());
        assert!(errors.is_empty(), "{errors:?}");
        let path = t.path().join("backup.zip");
        let source = export::Source::from_session(&session).unwrap();
        export::write(&source, &path, |_, _, _| true).unwrap();

        let zip = archive::open(&path).unwrap();
        assert!(zip.index_for_name("user_files/el.po").is_some());
        assert!(unpack_translations(&path).unwrap().is_none());

        let other = [EL, ("manifest.json", br#"{"format":"another program"}"#)];
        let path = zip_of(t.path(), &other);
        assert!(unpack_translations(&path).unwrap().is_some());
    }

    #[test]
    fn two_translations_of_one_name_refuse_the_zip() {
        let t = tempfile::tempdir().unwrap();
        let path = zip_of(t.path(), &[("old/el.po", b"1"), ("new/EL.po", b"2")]);
        let why = text::add_zip_unusable(&text::zip_same_translation("EL.po"));
        assert_eq!(refusal(unpack_translations(&path)), says(&why));
    }

    #[test]
    fn a_translation_with_an_unsafe_name_refuses_the_zip() {
        let t = tempfile::tempdir().unwrap();
        for name in ["../fr.po", "C:/fr.po", "Pack/con.po", "fr?.po"] {
            let path = zip_of(t.path(), &[EL, (name, b"french")]);
            let why = text::add_unsafe_name(name);
            assert_eq!(refusal(unpack_translations(&path)), says(&why));
        }
    }

    #[test]
    fn the_translations_in_a_zip_share_one_limit() {
        const MAX: u64 = 1024 * 1024;
        let t = tempfile::tempdir().unwrap();
        let half = vec![b' '; MAX as usize / 2];
        let path = zip_of(t.path(), &[("el.po", &half), ("fr.po", &half)]);
        let fits = unpack_translations_within(&path, MAX).unwrap().unwrap();
        assert_eq!(fits.files().len(), 2);

        let path = zip_of(
            t.path(),
            &[("el.po", &half), ("fr.po", &half), ("de.po", b" ")],
        );
        let why = text::add_zip_unusable(&text::zip_translations_too_big(1));
        assert_eq!(refusal(unpack_translations_within(&path, MAX)), says(&why));
    }

    #[test]
    fn a_translation_that_cannot_be_unpacked_refuses_the_zip_with_the_reason() {
        const CENTRAL_HEADER: &[u8] = b"PK\x01\x02";
        const METHOD_AT: usize = 10;
        const UNPACKED_SIZE_AT: usize = 24;
        const LZMA: [u8; 2] = [14, 0];
        const NO_SUCH_DEFLATE_BLOCK: u8 = 0xff;
        let t = tempfile::tempdir().unwrap();

        let locked = stored().with_deprecated_encryption(b"secret").unwrap();
        let path = zip_with(t.path(), locked, &[EL]);
        let unsupported = says(text::add_zip_unsupported());
        assert_eq!(refusal(unpack_translations(&path)), unsupported);

        let path = zip_of(t.path(), &[EL]);
        patch(&path, CENTRAL_HEADER, METHOD_AT, &LZMA);
        assert_eq!(refusal(unpack_translations(&path)), unsupported);

        let damaged = says(text::add_zip_damaged());
        let path = zip_with(t.path(), stored(), &[EL]);
        patch(&path, EL.1, 0, b"G");
        assert_eq!(refusal(unpack_translations(&path)), damaged);

        let path = zip_of(t.path(), &[EL]);
        patch(&path, CENTRAL_HEADER, UNPACKED_SIZE_AT, &[1]);
        assert_eq!(refusal(unpack_translations(&path)), damaged);

        let path = zip_of(t.path(), &[EL]);
        patch(&path, EL.0.as_bytes(), EL.0.len(), &[NO_SUCH_DEFLATE_BLOCK]);
        assert_eq!(refusal(unpack_translations(&path)), damaged);
    }
}
