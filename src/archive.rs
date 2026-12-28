//! Limits and path checks for the zip archives the manager reads.

use std::fs;
use std::io::{Read, Seek};
use std::path::{Component, Path};

use crate::error::{Error, Result};
use crate::text;

pub(crate) const MAX_ENTRIES: usize = 10_000;

/// A relative `/`-separated path that stays inside the mod's folder on every host.
pub(crate) fn is_safe_name(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(|c| matches!(c, '\0' | '\\' | ':'))
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

pub(crate) fn open(path: &Path) -> Result<zip::ZipArchive<fs::File>> {
    let file = fs::File::open(path).map_err(Error::io(path))?;
    open_reader(file, path)
}

pub(crate) fn open_reader<R: Read + Seek>(reader: R, path: &Path) -> Result<zip::ZipArchive<R>> {
    open_reader_within(reader, path, MAX_ENTRIES)
}

pub(crate) fn open_reader_within<R: Read + Seek>(
    reader: R,
    path: &Path,
    max_entries: usize,
) -> Result<zip::ZipArchive<R>> {
    let zip = zip::ZipArchive::new(reader).map_err(|source| Error::Zip {
        path: path.to_path_buf(),
        source,
    })?;
    if zip.len() > max_entries {
        return Err(Error::ZipLimit {
            path: path.to_path_buf(),
            reason: text::zip_too_many_entries(max_entries),
        });
    }
    Ok(zip)
}

pub(crate) fn megabytes(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

#[derive(Debug)]
pub(crate) enum ReadError {
    Io(std::io::Error),
    TooBig { max: u64 },
    NotAFile,
}

impl ReadError {
    pub(crate) fn into_error(self, path: &Path, entry: &str) -> Error {
        match self {
            Self::Io(source) => Error::Io {
                path: path.to_path_buf(),
                source,
            },
            Self::TooBig { max } => Error::ZipLimit {
                path: path.to_path_buf(),
                reason: text::zip_entry_too_big(entry, megabytes(max)),
            },
            Self::NotAFile => Error::ZipLimit {
                path: path.to_path_buf(),
                reason: text::zip_not_a_file(entry),
            },
        }
    }
}

pub(crate) fn read_entry<R: Read>(
    entry: &mut zip::read::ZipFile<'_, R>,
    max: u64,
) -> std::result::Result<Vec<u8>, ReadError> {
    if !entry.is_file() {
        return Err(ReadError::NotAFile);
    }
    let declared = entry.size();
    crate::bounded::read_entry(entry, declared, max).map_err(|source| {
        if crate::bounded::is_too_large(&source) {
            ReadError::TooBig { max }
        } else {
            ReadError::Io(source)
        }
    })
}

#[cfg(test)]
fn read_bounded<R: Read>(
    entry: &mut R,
    declared: u64,
    max: u64,
) -> std::result::Result<Vec<u8>, ReadError> {
    crate::bounded::read_entry(entry, declared, max).map_err(|source| {
        if crate::bounded::is_too_large(&source) {
            ReadError::TooBig { max }
        } else {
            ReadError::Io(source)
        }
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn safe_names_are_relative_and_have_no_traversal() {
        for name in [
            "mod.json",
            "data/equipment/guns/g.json",
            ".godot/uid_cache.bin",
            "a.b-c_d/e.txt",
        ] {
            assert!(is_safe_name(name), "{name}");
        }
        for name in [
            "", ".", "..", "a/../b", "../a", "a/./b", "/abs", "C:/x", "C:x", "a\\b", "a//b", "a/",
            "a\0b",
        ] {
            assert!(!is_safe_name(name), "{name:?}");
        }
    }

    #[test]
    fn bounded_read_rejects_declared_and_actual_oversize() {
        let mut declared = Cursor::new(b"1234".to_vec());
        assert!(matches!(
            read_bounded(&mut declared, 9, 8),
            Err(ReadError::TooBig { .. })
        ));
        let mut actual = Cursor::new(b"123456789".to_vec());
        assert!(matches!(
            read_bounded(&mut actual, 0, 8),
            Err(ReadError::TooBig { .. })
        ));
        let mut fits = Cursor::new(b"12345678".to_vec());
        assert_eq!(read_bounded(&mut fits, 8, 8).unwrap(), b"12345678");
    }
}
