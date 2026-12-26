//! The mods folder: zips and folder mods under any name. The game only sees the link's name,
//! which is always `<id>.zip` or `<id>`.

use crate::text;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use crate::archive;
use crate::bounded;
use crate::error::{Error, Result};
use crate::game;
use crate::link::{self, LinkKind};
use crate::manifest::{MAX_MANIFEST_BYTES, ModManifest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    Folder,
    Zip,
}

#[derive(Debug, Clone)]
pub struct StoreMod {
    pub manifest: ModManifest,
    pub kind: ModKind,
    pub path: PathBuf,
}

impl StoreMod {
    fn has_entry_name(&self) -> bool {
        self.path.file_name().and_then(|n| n.to_str()) == Some(&self.entry_name())
    }

    pub fn entry_name(&self) -> String {
        game::entry_name(&self.manifest.id, self.kind == ModKind::Zip)
    }

    pub fn is_dir(&self) -> bool {
        self.kind == ModKind::Folder
    }

    /// Every file in the mod, as a `/`-separated path relative to the mod root.
    pub fn list_files(&self) -> Result<Vec<String>> {
        match self.kind {
            ModKind::Zip => {
                let mut zip = archive::open(&self.path)?;
                let mut out = Vec::new();
                for i in 0..zip.len() {
                    let entry = zip.by_index_raw(i).map_err(|source| Error::Zip {
                        path: self.path.clone(),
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
            ModKind::Folder => {
                let mut out = Vec::new();
                walk(&self.path, "", &mut out)?;
                Ok(out)
            }
        }
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<()> {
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

/// Reads and validates mod.json from a folder or a zip.
pub fn read_manifest(path: &Path) -> Result<(ModManifest, ModKind)> {
    let not_a_mod = |reason: &str| Error::NotAMod {
        path: path.to_path_buf(),
        reason: reason.into(),
    };
    let max_bytes = MAX_MANIFEST_BYTES as u64;
    if path.is_dir() {
        let file = path.join(game::MANIFEST_FILE);
        if !file.is_file() {
            return Err(not_a_mod(text::no_mod_json_folder()));
        }
        let bytes = bounded::read_file(&file, max_bytes).map_err(|source| {
            if bounded::is_too_large(&source) {
                Error::TooLarge {
                    path: file.clone(),
                    max_bytes,
                }
            } else {
                Error::Io {
                    path: file.clone(),
                    source,
                }
            }
        })?;
        return Ok((ModManifest::parse(&bytes)?, ModKind::Folder));
    }
    let is_zip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
    if !path.is_file() || !is_zip {
        return Err(not_a_mod(text::expected_zip()));
    }
    let file = fs::File::open(path).map_err(Error::io(path))?;
    Ok((manifest_from_zip(file, path)?, ModKind::Zip))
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
fn version_key(version: &str) -> Vec<u64> {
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

pub struct Scan {
    pub mods: Vec<StoreMod>,
    /// Entries in the store that could not be used, with the reason.
    pub problems: Vec<String>,
    /// The ids that more than one entry has.
    pub duplicates: BTreeSet<String>,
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
            problems: Vec::new(),
            duplicates: BTreeSet::new(),
        };
        if !self.root.is_dir() {
            return Ok(scan);
        }
        for entry in fs::read_dir(&self.root).map_err(Error::io(&self.root))? {
            let path = entry.map_err(Error::io(&self.root))?.path();
            match read_manifest(&path) {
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
        // One mod per id, or both would be linked. The highest version wins, then the entry
        // named after the id, then the first by path.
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
            let same = extra.manifest.id == kept.manifest.id;
            if same {
                problems.push(text::same_id(&extra.path.display(), &kept.path.display()));
                duplicates.insert(kept.manifest.id.clone());
            }
            same
        });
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
            return Err(Error::AlreadyInStore(id.to_owned()));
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
    /// own name.
    pub fn add(&self, src: &Path) -> Result<StoreMod> {
        let (manifest, kind) = read_manifest(src)?;
        // A source such as `..` has no name of its own.
        let name = src.file_name().map_or_else(
            || game::entry_name(&manifest.id, kind == ModKind::Zip),
            |n| n.to_string_lossy().into_owned(),
        );
        let path = link::child(&self.root, &name)?;
        let m = StoreMod {
            path,
            manifest,
            kind,
        };
        let listed = self.scan()?.mods;
        if fs::symlink_metadata(&m.path).is_ok()
            || listed.iter().any(|x| x.manifest.id == m.manifest.id)
        {
            return Err(Error::AlreadyInStore(m.manifest.id));
        }
        fs::create_dir_all(&self.root).map_err(Error::io(&self.root))?;
        link::create(LinkKind::Copy, src, &m.path)?;
        Ok(m)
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
        assert!(matches!(store.add(&z), Err(Error::AlreadyInStore(_))));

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
        assert!(matches!(read_manifest(&cut), Err(Error::Manifest(_))));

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
        assert!(matches!(store.add(&zip), Err(Error::AlreadyInStore(_))));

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

    #[test]
    fn the_highest_version_of_a_mod_is_the_one_listed() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("store");
        for (dir, version) in [("mk57", "0.9.0"), ("a", "0.5"), ("b", "0.10.0")] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(
                root.join(dir).join("mod.json"),
                format!(r#"{{"id":"mk57","name":"M","version":"{version}"}}"#),
            )
            .unwrap();
        }
        let scan = Store::new(&root).scan().unwrap();
        assert_eq!(scan.mods.len(), 1);
        assert_eq!(scan.mods[0].path, root.join("b"));
        assert_eq!(scan.problems.len(), 2);
    }
}
