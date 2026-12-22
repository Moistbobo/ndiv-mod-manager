//! Reading files whose size a mod supplies. Every read stops one byte past its limit, so a file
//! that grows while it is read cannot get past it either.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

pub fn read_file(path: &Path, max_bytes: u64) -> io::Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > max_bytes {
        return Err(too_large());
    }
    read_limited(file, max_bytes)
}

/// `declared_size` comes from the archive header, which a hostile archive can lie about: the
/// read itself stops at the limit.
pub fn read_entry(reader: impl Read, declared_size: u64, max_bytes: u64) -> io::Result<Vec<u8>> {
    if declared_size > max_bytes {
        return Err(too_large());
    }
    read_limited(reader, max_bytes)
}

pub fn is_too_large(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::InvalidData
}

fn too_large() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "input is larger than the limit")
}

fn read_limited(reader: impl Read, max_bytes: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(too_large());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor};

    use super::*;

    #[test]
    fn a_file_at_the_limit_is_read_and_one_byte_more_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("input");
        fs::write(&path, vec![b'x'; 16]).unwrap();
        assert_eq!(read_file(&path, 16).unwrap().len(), 16);
        assert!(is_too_large(&read_file(&path, 15).unwrap_err()));
        assert_eq!(read_file(&path, 32).unwrap().len(), 16);
    }

    #[test]
    fn an_entry_at_the_limit_is_read_and_one_byte_more_is_refused() {
        assert_eq!(
            read_entry(Cursor::new(b"abcd"), 4, 4).unwrap().as_slice(),
            b"abcd"
        );
        assert!(is_too_large(
            &read_entry(Cursor::new(b"abcd"), 5, 4).unwrap_err()
        ));
        assert!(is_too_large(
            &read_entry(Cursor::new(b"abcde"), 4, 4).unwrap_err()
        ));
    }

    #[test]
    fn a_reader_that_lies_about_its_size_is_still_bounded() {
        struct Liar {
            left: usize,
        }

        impl Read for Liar {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = buf.len().min(self.left);
                buf[..n].fill(b'x');
                self.left -= n;
                Ok(n)
            }
        }

        assert!(is_too_large(
            &read_entry(Liar { left: 100 }, 1, 8).unwrap_err()
        ));
        assert_eq!(read_entry(Liar { left: 8 }, 1, 8).unwrap().len(), 8);
    }

    #[test]
    fn io_errors_are_not_mistaken_for_oversized_input() {
        let err = io::Error::new(io::ErrorKind::NotFound, "missing");
        assert!(!is_too_large(&err));
    }
}
