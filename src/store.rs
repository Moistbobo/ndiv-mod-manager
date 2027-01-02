//! The mods folder: zips and folder mods under any name. The game only sees the link's name,
//! which is always `<id>.zip` or `<id>`.

use crate::text;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::archive;
use crate::bounded;
use crate::error::{Error, Result};
use crate::game;
use crate::import::STAGING_PREFIX;
use crate::kept::{self, Kept};
use crate::link::{self, LinkKind};
use crate::manifest::{MAX_MANIFEST_BYTES, ModManifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    Folder,
    Zip,
}

/// The manifest of each entry of the mods folder, by the zip or the folder's `mod.json`.
static MANIFESTS: Kept<ModManifest> = Kept::new();
/// The file list of each zip mod.
static ZIP_FILES: Kept<Vec<String>> = Kept::new();

/// Each file's size and modified time. A zip has one entry, the archive itself.
pub type Stamp = BTreeMap<String, (u64, SystemTime)>;

#[derive(Debug, Clone)]
pub struct StoreMod {
    pub manifest: ModManifest,
    pub kind: ModKind,
    pub path: PathBuf,
}

impl StoreMod {
    /// Whether this is that version of the mod, however it is written: `1` is `1.0`.
    pub fn is_version(&self, version: &str) -> bool {
        same_version(&self.manifest.version, version)
    }

    fn has_entry_name(&self) -> bool {
        self.path.file_name().and_then(|n| n.to_str()) == Some(&self.entry_name())
    }

    pub fn entry_name(&self) -> String {
        game::entry_name(&self.manifest.id, self.kind == ModKind::Zip)
    }

    pub fn is_dir(&self) -> bool {
        self.kind == ModKind::Folder
    }

    /// `None` when a file cannot be looked at, so nothing can be said to be unchanged.
    pub fn stamp(&self) -> Option<Stamp> {
        let of = |path: &Path| {
            let meta = fs::metadata(path).ok()?;
            Some((meta.len(), meta.modified().ok()?))
        };
        match self.kind {
            ModKind::Zip => {
                let stat = kept::stat(&self.path).ok()?;
                Some(Stamp::from([(String::new(), stat)]))
            }
            ModKind::Folder => self
                .list_files()
                .ok()?
                .into_iter()
                .map(|file| {
                    let stat = of(&self.path.join(&file))?;
                    Some((file, stat))
                })
                .collect(),
        }
    }

    /// Every file in the mod, as a `/`-separated path relative to the mod root.
    pub fn list_files(&self) -> Result<Vec<String>> {
        match self.kind {
            ModKind::Zip => {
                let stat = kept::stat(&self.path).map_err(Error::io(&self.path))?;
                ZIP_FILES.get(&self.path, stat, || zip_files(&self.path))
            }
            ModKind::Folder => {
                let mut out = Vec::new();
                walk(&self.path, "", &mut out)?;
                Ok(out)
            }
        }
    }
}

fn zip_files(path: &Path) -> Result<Vec<String>> {
    let mut zip = archive::open(path)?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|source| Error::Zip {
            path: path.to_path_buf(),
            source,
        })?;
        if !entry.is_file() {
            continue;
        }
        let Ok(name) = entry.name() else {
            continue;
        };
        if archive::is_safe_name(&name) {
            out.push(name.into_owned());
        }
    }
    Ok(out)
}

pub(crate) fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(Error::io(dir))? {
        let entry = entry.map_err(Error::io(dir))?;
        let path = entry.path();
        if link::is_reparse_or_symlink(&path) {
            continue;
        }
        let ty = entry.file_type().map_err(Error::io(&path))?;
        let rel = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if ty.is_dir() {
            walk(&path, &format!("{rel}/"), out)?;
        } else if ty.is_file() {
            out.push(rel);
        }
    }
    Ok(())
}

/// Whether `path` is a folder an import is unpacking into.
pub(crate) fn is_staging(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with(STAGING_PREFIX))
}

/// Reads and validates mod.json from a folder or a zip.
pub fn read_manifest(path: &Path) -> Result<(ModManifest, ModKind)> {
    read_listed(path, None)
}

/// `read_manifest`, for a file whose metadata the folder listing gave.
fn read_listed(path: &Path, listed: Option<fs::Metadata>) -> Result<(ModManifest, ModKind)> {
    let not_a_mod = |reason: &str| Error::NotAMod {
        path: path.to_path_buf(),
        reason: reason.into(),
    };
    let meta = listed.or_else(|| fs::metadata(path).ok());
    if meta.as_ref().is_some_and(fs::Metadata::is_dir) {
        let file = path.join(game::MANIFEST_FILE);
        let Some(meta) = fs::metadata(&file).ok().filter(fs::Metadata::is_file) else {
            return Err(not_a_mod(text::no_mod_json_folder()));
        };
        let manifest = match kept::stat_of(&meta) {
            Ok(stat) => MANIFESTS.get(&file, stat, || folder_manifest(&file))?,
            Err(_) => folder_manifest(&file)?,
        };
        return Ok((manifest, ModKind::Folder));
    }
    let is_zip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
    let Some(meta) = meta.filter(|meta| meta.is_file() && is_zip) else {
        return Err(not_a_mod(text::expected_zip()));
    };
    let read = || {
        let file = fs::File::open(path).map_err(Error::io(path))?;
        manifest_from_zip(file, path)
    };
    let manifest = match kept::stat_of(&meta) {
        Ok(stat) => MANIFESTS.get(path, stat, read)?,
        Err(_) => read()?,
    };
    Ok((manifest, ModKind::Zip))
}

fn folder_manifest(file: &Path) -> Result<ModManifest> {
    let max_bytes = MAX_MANIFEST_BYTES as u64;
    let bytes = bounded::read_file(file, max_bytes).map_err(|source| {
        if bounded::is_too_large(&source) {
            Error::TooLarge {
                path: file.to_path_buf(),
                max_bytes,
            }
        } else {
            Error::Io {
                path: file.to_path_buf(),
                source,
            }
        }
    })?;
    ModManifest::parse(&bytes)
}

fn manifest_from_zip<R: Read + Seek>(reader: R, path: &Path) -> Result<ModManifest> {
    let max_bytes = MAX_MANIFEST_BYTES as u64;
    let mut zip = archive::open_reader(reader, path)?;
    let mut entry = zip
        .by_name(game::MANIFEST_FILE)
        .map_err(|_| Error::NotAMod {
            path: path.to_path_buf(),
            reason: text::no_mod_json_zip().into(),
        })?;
    let bytes = match archive::read_entry(&mut entry, max_bytes) {
        Ok(bytes) => bytes,
        Err(archive::ReadError::TooBig { .. }) => {
            return Err(Error::TooLarge {
                path: path.to_path_buf(),
                max_bytes,
            });
        }
        Err(archive::ReadError::NotAFile) => {
            return Err(Error::NotAMod {
                path: path.to_path_buf(),
                reason: text::no_mod_json_zip().into(),
            });
        }
        Err(archive::ReadError::Io(source)) => {
            return Err(Error::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ModManifest::parse(&bytes)
}

/// Reads and validates mod.json from zip bytes.
pub fn parse_zip_manifest(bytes: &[u8]) -> Result<ModManifest> {
    manifest_from_zip(Cursor::new(bytes), Path::new("<zip bytes>"))
}

/// `0.10.0` is newer than `0.9`, and `1` equals `1.0`. A part counts its leading digits.
pub(crate) fn version_key(version: &str) -> Vec<u64> {
    let mut parts: Vec<u64> = version
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect();
    while parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}

/// Whether two versions are the same, however they are written.
pub(crate) fn same_version(a: &str, b: &str) -> bool {
    version_key(a) == version_key(b)
}

pub struct Scan {
    /// One mod per id: the version in use, which is the highest until `choose` says otherwise.
    pub mods: Vec<StoreMod>,
    /// Every version of the mods that have more than one, highest first, by mod id.
    pub versions: BTreeMap<String, Vec<StoreMod>>,
    /// Entries in the store that could not be used, with the reason.
    pub problems: Vec<String>,
    /// The ids that more than one entry has.
    pub duplicates: BTreeSet<String>,
    /// Each zip's size and modified time, as the folder listing gave them.
    stats: HashMap<PathBuf, kept::Stat>,
}

impl Scan {
    /// For reading the mods just listed without looking at each zip again. See `kept::Seen`.
    pub fn seen(&mut self) -> kept::Seen {
        kept::Seen::new(std::mem::take(&mut self.stats))
    }

    /// Whether that version of the mod is in the mods folder, in use or not.
    pub fn has(&self, id: &str, version: &str) -> bool {
        self.mods
            .iter()
            .chain(self.versions.values().flatten())
            .any(|m| m.manifest.id == id && m.is_version(version))
    }

    /// Puts the chosen versions, by mod id, in use. A version that is not there changes nothing.
    pub fn choose(&mut self, chosen: &BTreeMap<String, String>) {
        for m in &mut self.mods {
            let id = &m.manifest.id;
            if let (Some(version), Some(installed)) = (chosen.get(id), self.versions.get(id))
                && let Some(pick) = installed.iter().find(|v| v.is_version(version))
            {
                *m = pick.clone();
            }
        }
    }
}

/// Every installed version of a mod, highest first, from the two lists of a `Scan`.
pub fn installed<'a>(
    mods: &'a [StoreMod],
    versions: &'a BTreeMap<String, Vec<StoreMod>>,
    id: &str,
) -> &'a [StoreMod] {
    if let Some(all) = versions.get(id) {
        return all;
    }
    let only = mods.iter().find(|m| m.manifest.id == id);
    only.map_or(&[], std::slice::from_ref)
}

/// The name of a mod in the mods folder or the game's, or the id of one in neither. A name that
/// two mods have is followed by the id.
pub fn mod_name<'a>(mods: &'a [StoreMod], by_hand: &'a [ModManifest], id: &'a str) -> Cow<'a, str> {
    let known = mods.iter().map(|m| &m.manifest).chain(by_hand);
    let Some(found) = known.clone().find(|m| m.id == id) else {
        return id.into();
    };
    let mut known = known;
    if known.any(|m| m.id != id && m.name == found.name) {
        format!("{} ({id})", found.name).into()
    } else {
        found.name.as_str().into()
    }
}

pub fn mod_names(
    mods: &[StoreMod],
    by_hand: &[ModManifest],
    ids: impl IntoIterator<Item = impl AsRef<str>>,
) -> String {
    let names: Vec<String> = ids
        .into_iter()
        .map(|id| mod_name(mods, by_hand, id.as_ref()).into_owned())
        .collect();
    names.join(", ")
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn scan(&self) -> Result<Scan> {
        let mut scan = Scan {
            mods: Vec::new(),
            versions: BTreeMap::new(),
            problems: Vec::new(),
            duplicates: BTreeSet::new(),
            stats: HashMap::new(),
        };
        if !self.root.is_dir() {
            return Ok(scan);
        }
        for entry in fs::read_dir(&self.root).map_err(Error::io(&self.root))? {
            let entry = entry.map_err(Error::io(&self.root))?;
            let path = entry.path();
            if is_staging(&path) {
                continue;
            }
            // Comes with the listing on Windows. A link's own would not be its target's.
            let listed = entry
                .metadata()
                .ok()
                .filter(|meta| meta.is_file() && !link::is_link_meta(meta));
            if let Some(stat) = listed.as_ref().and_then(|meta| kept::stat_of(meta).ok()) {
                scan.stats.insert(path.clone(), stat);
            }
            match read_listed(&path, listed) {
                Ok((manifest, kind)) => {
                    let m = StoreMod {
                        manifest,
                        kind,
                        path: path.clone(),
                    };
                    scan.mods.push(m);
                }
                Err(e) => scan.problems.push(e.to_string()),
            }
        }
        // Highest version first. Of two entries with one version, the one named after the id wins,
        // then the first by path.
        scan.mods.sort_by_cached_key(|m| {
            (
                m.manifest.id.clone(),
                Reverse(version_key(&m.manifest.version)),
                !m.has_entry_name(),
                m.path.clone(),
            )
        });
        let problems = &mut scan.problems;
        let duplicates = &mut scan.duplicates;
        scan.mods.dedup_by(|extra, kept| {
            let same =
                extra.manifest.id == kept.manifest.id && kept.is_version(&extra.manifest.version);
            if same {
                problems.push(text::same_id(&extra.path.display(), &kept.path.display()));
                duplicates.insert(kept.manifest.id.clone());
            }
            same
        });
        for versions in scan.mods.chunk_by(|a, b| a.manifest.id == b.manifest.id) {
            if let [first, _, ..] = versions {
                scan.versions
                    .insert(first.manifest.id.clone(), versions.to_vec());
            }
        }
        // One mod per id, or both would be linked.
        scan.mods.dedup_by(|a, b| a.manifest.id == b.manifest.id);
        Ok(scan)
    }

    /// Deletes the mod's own file or folder from the store, for good.
    pub fn delete(&self, m: &StoreMod) -> Result<()> {
        let name = m.path.file_name().and_then(|n| n.to_str());
        if m.path.parent() != Some(self.root.as_path()) || !name.is_some_and(link::is_plain_name) {
            return Err(Error::NotAMod {
                path: m.path.clone(),
                reason: text::not_in_the_mods_folder().into(),
            });
        }
        link::delete_path(&m.path)
    }

    /// The id a new mod called `name` gets, if it is free among `mods` and in the folder.
    pub fn new_id(&self, name: &str, mods: &[StoreMod]) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::UserFile(text::type_a_name().into()));
        }
        let taken = |id: &str| {
            mods.iter().any(|m| m.manifest.id == id)
                || [id.to_owned(), game::entry_name(id, true)]
                    .iter()
                    .any(|entry| fs::symlink_metadata(self.root.join(entry)).is_ok())
        };
        let id: String = name
            .to_lowercase()
            .chars()
            .map(|c| match c {
                'a'..='z' | '0'..='9' | '-' | '_' => c,
                _ => '_',
            })
            .collect();
        let id = id.trim_matches('_');
        if id.is_empty() {
            let numbered = (2..).map(|n| format!("mod_{n}"));
            let mut ids = std::iter::once("mod".to_owned()).chain(numbered);
            return Ok(ids.find(|id| !taken(id)).expect("the numbers do not end"));
        }
        if game::is_reserved_entry(id) {
            return Err(Error::UserFile(text::id_reserved(id)));
        }
        if taken(id) {
            let held = mods.iter().find(|m| m.manifest.id == id);
            return Err(Error::AlreadyInStore {
                id: id.to_owned(),
                version: held.map_or_else(String::new, |m| m.manifest.version.clone()),
            });
        }
        Ok(id.to_owned())
    }

    /// Makes a folder mod that holds only its mod.json.
    pub fn create(&self, name: &str) -> Result<StoreMod> {
        let id = self.new_id(name, &self.scan()?.mods)?;
        // Only the parts of a version that are given have to match the game's, so "0.7" loads on
        // every 0.7 release.
        let manifest = serde_json::json!({
            "id": id,
            "name": name.trim(),
            "version": "1.0",
            "author": "",
            "description": "",
            "game_version": "0.7",
        });
        let bytes = serde_json::to_vec_pretty(&manifest).expect("a JSON map always serialises");
        let path = link::child(&self.root, &id)?;
        fs::create_dir_all(&self.root).map_err(Error::io(&self.root))?;
        fs::create_dir(&path).map_err(Error::io(&path))?;
        link::write_new_file(&path.join(game::MANIFEST_FILE), &bytes)?;
        Ok(StoreMod {
            manifest: ModManifest::parse(&bytes)?,
            kind: ModKind::Folder,
            path,
        })
    }

    /// Validates `src` (a .zip or a folder with mod.json) and copies it into the store under its
    /// own name, or with its version in the name when that is taken. Refuses a version of a mod
    /// that is already there.
    pub fn add(&self, src: &Path) -> Result<StoreMod> {
        self.add_all(&[src])?.remove(0)
    }

    /// `add` for several sources, reading the store once. There is one result for each source, in
    /// order.
    pub fn add_all(&self, sources: &[impl AsRef<Path>]) -> Result<Vec<Result<StoreMod>>> {
        let scan = self.scan()?;
        let mut added: Vec<ModManifest> = Vec::new();
        let results = sources.iter().map(|src| {
            let m = self.copy_in(src.as_ref(), |id, version| {
                let just_added = |m: &ModManifest| m.id == id && same_version(&m.version, version);
                scan.has(id, version) || added.iter().any(just_added)
            })?;
            added.push(m.manifest.clone());
            Ok(m)
        });
        Ok(results.collect())
    }

    fn copy_in(&self, src: &Path, stored: impl Fn(&str, &str) -> bool) -> Result<StoreMod> {
        let (manifest, kind) = read_manifest(src)?;
        if stored(&manifest.id, &manifest.version) {
            return Err(Error::AlreadyInStore {
                id: manifest.id,
                version: manifest.version,
            });
        }
        // A source such as `..` has no name of its own.
        let name = src.file_name().map_or_else(
            || game::entry_name(&manifest.id, kind == ModKind::Zip),
            |n| n.to_string_lossy().into_owned(),
        );
        let path = self.free_path(&name, kind, &manifest.version)?;
        fs::create_dir_all(&self.root).map_err(Error::io(&self.root))?;
        if let Err(e) = link::create(LinkKind::Copy, src, &path) {
            // Half a mod would be listed as installed.
            if fs::symlink_metadata(&path).is_ok()
                && let Err(left) = link::delete_path(&path)
            {
                log::warn!("could not remove a partial copy: {left}");
            }
            return Err(e);
        }
        Ok(StoreMod {
            path,
            manifest,
            kind,
        })
    }

    /// Where a new mod called `name` goes: `name`, else `name (0.2.0)`, else `name (0.2.0) (2)`
    /// and up.
    pub(crate) fn free_path(&self, name: &str, kind: ModKind, version: &str) -> Result<PathBuf> {
        let taken = |path: &PathBuf| fs::symlink_metadata(path).is_ok();
        let path = link::child(&self.root, name)?;
        if !taken(&path) {
            return Ok(path);
        }
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, _)) if kind == ModKind::Zip => (stem, format!(".{}", game::ZIP_EXTENSION)),
            _ => (name, String::new()),
        };
        // The characters Windows does not allow in a file name.
        let version = version.replace(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c), "_");
        let mut path = link::child(&self.root, &format!("{stem} ({version}){extension}"))?;
        let mut n = 2;
        while taken(&path) {
            path = link::child(&self.root, &format!("{stem} ({version}) ({n}){extension}"))?;
            n += 1;
        }
        Ok(path)
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::io::Write;
    use std::path::Path;

    /// A zip shaped like a Godot export: mod.json plus the caches every export carries.
    pub fn make_zip(path: &Path, id: &str, files: &[&str]) {
        let f = std::fs::File::create(path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1.0"}}"#);
        let mut all: Vec<(&str, String)> = vec![
            ("mod.json", manifest),
            ("project.binary", "p".into()),
            (".godot/global_script_class_cache.cfg", "c".into()),
            (".godot/uid_cache.bin", "u".into()),
        ];
        all.extend(files.iter().map(|f| (*f, format!("{id}:{f}"))));
        for (name, body) in all {
            z.start_file(name, opts).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::testutil::make_zip;
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_copy_that_fails_part_way_leaves_nothing_behind() {
        use std::os::windows::fs::OpenOptionsExt;

        let t = tempfile::tempdir().unwrap();
        let folder = t.path().join("half");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("mod.json"),
            r#"{"id":"half","name":"H","version":"1"}"#,
        )
        .unwrap();
        fs::write(folder.join("zz.bin"), "locked").unwrap();
        // Shared with nobody, so the copy cannot read it.
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(folder.join("zz.bin"))
            .unwrap();

        let store = Store::new(t.path().join("store"));
        assert!(matches!(store.add(&folder), Err(Error::Io { .. })));
        assert_eq!(fs::read_dir(store.root()).unwrap().count(), 0);
        drop(held);
        store.add(&folder).unwrap();
    }

    #[test]
    fn add_zip_and_folder_then_scan() {
        let t = tempfile::tempdir().unwrap();
        let z = t.path().join("whatever.zip");
        make_zip(&z, "alpha", &["data/a.json"]);
        let folder = t.path().join("src_beta");
        fs::create_dir_all(folder.join("data")).unwrap();
        fs::write(
            folder.join("mod.json"),
            r#"{"id":"beta","name":"B","version":"2"}"#,
        )
        .unwrap();
        fs::write(folder.join("data/b.json"), "{}").unwrap();

        let store = Store::new(t.path().join("store"));
        let a = store.add(&z).unwrap();
        let b = store.add(&folder).unwrap();
        assert_eq!(a.path, t.path().join("store").join("whatever.zip"));
        assert_eq!(b.path, t.path().join("store").join("src_beta"));
        assert_eq!(a.entry_name(), "alpha.zip");
        assert_eq!(b.entry_name(), "beta");
        assert!(matches!(store.add(&z), Err(Error::AlreadyInStore { .. })));

        let scan = store.scan().unwrap();
        assert_eq!(scan.mods.len(), 2);
        assert!(scan.problems.is_empty());
        assert!(
            scan.mods[0]
                .list_files()
                .unwrap()
                .contains(&"data/a.json".to_string())
        );
        assert_eq!(
            scan.mods[1].list_files().unwrap(),
            vec!["data/b.json".to_string(), "mod.json".to_string()]
        );
    }

    #[test]
    fn oversized_or_truncated_manifests_are_refused_without_panicking() {
        let t = tempfile::tempdir().unwrap();
        let big = vec![b' '; MAX_MANIFEST_BYTES + 1];

        let folder = t.path().join("bigfolder");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("mod.json"), &big).unwrap();
        assert!(matches!(
            read_manifest(&folder),
            Err(Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_MANIFEST_BYTES as u64
        ));

        let cut = t.path().join("cut");
        fs::create_dir_all(&cut).unwrap();
        fs::write(cut.join("mod.json"), br#"{"id":"a","name":"A""#).unwrap();
        assert!(matches!(read_manifest(&cut), Err(Error::ManifestSyntax(_))));

        let write_zip = |path: &Path, body: &[u8]| {
            let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
            z.start_file("mod.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut z, body).unwrap();
            z.finish().unwrap();
        };
        let big_zip = t.path().join("big.zip");
        write_zip(&big_zip, &big);
        assert!(matches!(
            read_manifest(&big_zip),
            Err(Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_MANIFEST_BYTES as u64
        ));
        let cut_zip = t.path().join("cut.zip");
        write_zip(&cut_zip, br#"{"id":"#);

        let scan = Store::new(t.path()).scan().unwrap();
        assert!(scan.mods.is_empty());
        assert_eq!(scan.problems.len(), 4);
    }

    #[test]
    fn rejects_non_mods() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        let empty = t.path().join("empty");
        fs::create_dir(&empty).unwrap();
        assert!(matches!(store.add(&empty), Err(Error::NotAMod { .. })));
        let txt = t.path().join("a.txt");
        fs::write(&txt, "x").unwrap();
        assert!(matches!(store.add(&txt), Err(Error::NotAMod { .. })));
        let badzip = t.path().join("bad.zip");
        fs::write(&badzip, "not a zip").unwrap();
        assert!(matches!(store.add(&badzip), Err(Error::Zip { .. })));
    }

    #[test]
    fn a_folder_mod_may_have_any_name_but_an_id_is_listed_once() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("store");
        for dir in ["mk57 test", "mk57 old"] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(
                root.join(dir).join("mod.json"),
                r#"{"id":"mk57","name":"M","version":"1"}"#,
            )
            .unwrap();
        }
        let store = Store::new(&root);
        let scan = store.scan().unwrap();
        assert_eq!(scan.mods.len(), 1);
        assert_eq!(scan.mods[0].path, root.join("mk57 old"));
        assert_eq!(scan.mods[0].entry_name(), "mk57");
        assert_eq!(scan.problems.len(), 1);

        let zip = t.path().join("mk57.zip");
        make_zip(&zip, "mk57", &[]);
        assert!(matches!(store.add(&zip), Err(Error::AlreadyInStore { .. })));

        fs::copy(&zip, root.join("mk57.zip")).unwrap();
        let scan = store.scan().unwrap();
        assert_eq!(scan.mods[0].path, root.join("mk57.zip"));
        assert_eq!(scan.problems.len(), 2);
    }

    #[test]
    fn a_zip_may_have_any_name_and_is_linked_as_its_id() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("store");
        fs::create_dir(&root).unwrap();
        make_zip(&root.join("right-0.5.0.zip"), "right", &[]);
        let scan = Store::new(&root).scan().unwrap();
        assert!(scan.problems.is_empty());
        assert_eq!(scan.mods[0].path, root.join("right-0.5.0.zip"));
        assert_eq!(scan.mods[0].entry_name(), "right.zip");
    }

    #[test]
    fn parse_zip_manifest_reads_manifest_bytes() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("m.zip");
        make_zip(&path, "alpha", &["data/a.json"]);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(parse_zip_manifest(&bytes).unwrap().id, "alpha");

        assert!(matches!(
            parse_zip_manifest(b"not a zip"),
            Err(Error::Zip { .. })
        ));
        assert!(matches!(
            parse_zip_manifest(&bytes[..bytes.len() / 2]),
            Err(Error::Zip { .. })
        ));
        let mut empty = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut empty);
            z.start_file("other.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"{}").unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(
            parse_zip_manifest(empty.get_ref()),
            Err(Error::NotAMod { .. })
        ));

        let mut not_file = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut not_file);
            z.add_directory("mod.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(
            parse_zip_manifest(not_file.get_ref()),
            Err(Error::NotAMod { .. })
        ));

        let mut oversized = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut oversized);
            z.start_file("mod.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(&vec![b' '; MAX_MANIFEST_BYTES + 1]).unwrap();
            z.finish().unwrap();
        }
        assert!(matches!(
            parse_zip_manifest(oversized.get_ref()),
            Err(Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_MANIFEST_BYTES as u64
        ));
    }

    fn folder_mod(root: &Path, dir: &str, version: &str) {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(
            root.join(dir).join("mod.json"),
            format!(r#"{{"id":"mk57","name":"M","version":"{version}"}}"#),
        )
        .unwrap();
    }

    fn versions(scan: &Scan) -> Vec<&str> {
        let versions = scan.versions.get("mk57").into_iter().flatten();
        versions.map(|m| m.manifest.version.as_str()).collect()
    }

    #[test]
    fn every_version_of_a_mod_is_kept_and_the_highest_is_used() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("store");
        folder_mod(&root, "mk57", "0.9.0");
        folder_mod(&root, "a", "0.5");
        folder_mod(&root, "b", "0.10.0");
        make_zip(&root.join("c.zip"), "mk57", &[]);
        make_zip(&root.join("other.zip"), "other", &[]);
        let mut scan = Store::new(&root).scan().unwrap();
        assert!(scan.problems.is_empty(), "{:?}", scan.problems);
        assert_eq!(scan.mods.len(), 2);
        assert_eq!(scan.mods[0].path, root.join("c.zip"));
        assert_eq!(versions(&scan), ["1.0", "0.10.0", "0.9.0", "0.5"]);
        assert!(!scan.versions.contains_key("other"));

        let choose = |scan: &mut Scan, version: &str| {
            scan.choose(&BTreeMap::from([("mk57".into(), version.into())]));
            scan.mods[0].path.clone()
        };
        assert_eq!(choose(&mut scan, "0.10"), root.join("b"));
        assert_eq!(versions(&scan), ["1.0", "0.10.0", "0.9.0", "0.5"]);
        let mut scan = Store::new(&root).scan().unwrap();
        assert_eq!(choose(&mut scan, "0.7"), root.join("c.zip"), "not there");
    }

    #[test]
    fn a_new_version_is_added_beside_the_others_and_overwrites_nothing() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        let new = |dir: &str, version: &str| {
            folder_mod(&t.path().join(dir), "gun.v1", version);
            store.add(&t.path().join(dir).join("gun.v1"))
        };
        let name = |added: Result<StoreMod>| {
            let path = added.unwrap().path;
            path.file_name().unwrap().to_str().unwrap().to_owned()
        };
        assert_eq!(name(new("1", "0.1.0")), "gun.v1");
        assert_eq!(name(new("2", "0.2.0")), "gun.v1 (0.2.0)");
        assert_eq!(name(new("3", r#"3<>:\"/\\|?*"#)), "gun.v1 (3_________)");
        fs::create_dir(store.root().join("gun.v1 (0.4)")).unwrap();
        assert_eq!(name(new("4", "0.4")), "gun.v1 (0.4) (2)");
        for (dir, version) in [("5", "0.1"), ("6", "0.2.0.0")] {
            assert!(matches!(
                new(dir, version),
                Err(Error::AlreadyInStore { .. })
            ));
        }
        let first = read_manifest(&store.root().join("gun.v1")).unwrap().0;
        assert_eq!(first.version, "0.1.0");

        // A name taken by another mod, in a zip.
        for (dir, id) in [("a", "alpha"), ("b", "beta")] {
            fs::create_dir(t.path().join(dir)).unwrap();
            make_zip(&t.path().join(dir).join("my.mod.zip"), id, &[]);
        }
        let zip = |dir: &str| store.add(&t.path().join(dir).join("my.mod.zip"));
        assert_eq!(name(zip("a")), "my.mod.zip");
        assert_eq!(name(zip("b")), "my.mod (1.0).zip");
        assert!(matches!(zip("a"), Err(Error::AlreadyInStore { .. })));
    }

    #[test]
    fn two_entries_with_one_version_are_listed_once_and_reported() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("store");
        folder_mod(&root, "a", "1");
        folder_mod(&root, "mk57", "1.0");
        folder_mod(&root, "old", "0.9");
        let scan = Store::new(&root).scan().unwrap();
        assert_eq!(scan.mods[0].path, root.join("mk57"));
        assert_eq!(versions(&scan), ["1.0", "0.9"]);
        assert_eq!(scan.problems.len(), 1);
    }
}
