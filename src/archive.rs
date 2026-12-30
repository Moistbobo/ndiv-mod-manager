//! Limits and path checks for the zip archives the manager reads.

use std::fs;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path};

use crate::error::{Error, Result};
use crate::text;

pub(crate) const MAX_ENTRIES: usize = 10_000;

/// The zip crate makes room for every entry a footer lists, and reads them all, before it can be
/// asked how many there are. This watches the footers it reads, and fails once one lists more than
/// `max`.
struct FooterCheck<R> {
    inner: R,
    max: u64,
    over: bool,
}

impl<R: Read> Read for FooterCheck<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if !self.over {
            let read = self.inner.read(buffer)?;
            self.over = listed_entries(&buffer[..read]).is_some_and(|count| count > self.max);
            if !self.over {
                return Ok(read);
            }
        }
        Err(io::Error::other("too many zip entries"))
    }
}

impl<R: Seek> Seek for FooterCheck<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.inner.seek(to)
    }
}

/// How many entries the zip footer or zip64 footer at the start of `bytes` lists.
fn listed_entries(bytes: &[u8]) -> Option<u64> {
    let number = |at: usize, len: usize| {
        let digits = bytes.get(at..at + len)?;
        Some(digits.iter().rev().fold(0, |n, &d| n << 8 | u64::from(d)))
    };
    match bytes.get(..4)? {
        // 0xffff means the count is in the zip64 footer.
        b"PK\x05\x06" => Some(number(8, 2)?.max(number(10, 2)?)).filter(|&n| n != 0xffff),
        b"PK\x06\x06" => Some(number(24, 8)?.max(number(32, 8)?)),
        _ => None,
    }
}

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

/// A zip open on a file. Unbuffered, reading a zip's list of entries asks Windows for each field.
pub(crate) type FileZip = zip::ZipArchive<BufReader<fs::File>>;

pub(crate) fn open(path: &Path) -> Result<FileZip> {
    let file = fs::File::open(path).map_err(Error::io(path))?;
    open_reader(BufReader::new(file), path)
}

pub(crate) fn open_reader<R: Read + Seek>(reader: R, path: &Path) -> Result<zip::ZipArchive<R>> {
    open_reader_within(reader, path, MAX_ENTRIES)
}

pub(crate) fn open_reader_within<R: Read + Seek>(
    mut reader: R,
    path: &Path,
    max_entries: usize,
) -> Result<zip::ZipArchive<R>> {
    let too_many = || Error::ZipLimit {
        path: path.to_path_buf(),
        reason: text::zip_too_many_entries(max_entries),
    };
    let mut check = FooterCheck {
        inner: &mut reader,
        max: max_entries as u64,
        over: false,
    };
    // Only to see the footers. Any other fault in the zip is reported by the open below.
    drop(zip::ZipArchive::new(&mut check));
    if check.over {
        return Err(too_many());
    }
    let zip = zip::ZipArchive::new(reader).map_err(|source| Error::Zip {
        path: path.to_path_buf(),
        source,
    })?;
    if zip.len() > max_entries {
        return Err(too_many());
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
    fn a_zip_holds_exactly_as_many_entries_as_the_limit() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for i in 0..40 {
            writer.start_file(format!("{i}"), options).unwrap();
        }
        let plain = writer.finish().unwrap().into_inner();
        // Data before the zip moves every header from where the footer puts it.
        let mut prefixed = b"stub".to_vec();
        prefixed.extend_from_slice(&plain);
        for bytes in [plain, prefixed] {
            let open = |max| open_reader_within(Cursor::new(&bytes), Path::new("a.zip"), max);
            assert_eq!(open(40).unwrap().len(), 40);
            assert!(matches!(open(39), Err(Error::ZipLimit { .. })));
            assert!(matches!(open(2), Err(Error::ZipLimit { .. })));
        }
    }

    /// A zip64 footer that lists `count` entries, with no list before it.
    fn footer(count: u64) -> Vec<u8> {
        let mut bytes = b"PK\x06\x06".to_vec();
        bytes.extend(44u64.to_le_bytes());
        bytes.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes.extend(count.to_le_bytes());
        bytes.extend(count.to_le_bytes());
        bytes.extend([0; 16]);
        bytes.extend(b"PK\x06\x07");
        bytes.extend([0; 12]);
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(b"PK\x05\x06\0\0\0\0");
        bytes.extend([0xff; 12]);
        bytes.extend([0, 0]);
        bytes
    }

    #[test]
    fn a_zip64_footer_past_the_limit_is_refused_from_the_footer_alone() {
        let open = |count| {
            open_reader_within(Cursor::new(footer(count)), Path::new("a.zip"), 200_000).map(drop)
        };
        assert!(matches!(open(200_001), Err(Error::ZipLimit { .. })));
        assert!(matches!(open(200_000), Err(Error::Zip { .. })));
    }

    #[test]
    fn an_old_footer_that_defers_to_the_zip64_footer_is_not_read_as_a_count() {
        let open = open_reader_within(Cursor::new(footer(3)), Path::new("a.zip"), MAX_ENTRIES);
        assert!(matches!(open.map(drop), Err(Error::Zip { .. })));
    }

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
