//! What was read from a file, kept until its size or modified time changes, so that a large
//! library is not read again on every refresh.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use crate::error::Result;

pub(crate) struct Kept<T>(Mutex<Option<HashMap<PathBuf, (Stat, T)>>>);

/// A file's size and modified time.
pub(crate) type Stat = (u64, SystemTime);

thread_local! {
    static SEEN: RefCell<HashMap<PathBuf, Stat>> = RefCell::default();
}

/// While this lasts, this thread takes the files a scan has just listed to be as the listing
/// said, and does not look at each of them again.
#[must_use]
pub struct Seen(());

impl Seen {
    pub(crate) fn new(stats: HashMap<PathBuf, Stat>) -> Self {
        SEEN.set(stats);
        Self(())
    }
}

impl Drop for Seen {
    fn drop(&mut self) {
        SEEN.set(HashMap::new());
    }
}

pub(crate) fn stat_of(meta: &Metadata) -> io::Result<Stat> {
    Ok((meta.len(), meta.modified()?))
}

/// The size and modified time of the file at `path`.
pub(crate) fn stat(path: &Path) -> io::Result<Stat> {
    match SEEN.with_borrow(|seen| seen.get(path).copied()) {
        Some(stat) => Ok(stat),
        None => stat_of(&fs::metadata(path)?),
    }
}

impl<T: Clone> Kept<T> {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    /// What `read` gave for `path` while the file had the size and modified time of `stat`,
    /// else what it gives now. An error is not kept.
    pub(crate) fn get(
        &self,
        path: &Path,
        stat: Stat,
        read: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        // The lock is not held over `read`, so another thread may read the same file.
        let lock = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((kept, value)) = lock().as_ref().and_then(|all| all.get(path))
            && *kept == stat
        {
            return Ok(value.clone());
        }
        let value = read()?;
        lock()
            .get_or_insert_default()
            .insert(path.to_path_buf(), (stat, value.clone()));
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_read_again_only_after_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a");
        let kept = Kept::<String>::new();
        let read = || {
            let now = stat(&file).unwrap();
            kept.get(&file, now, || Ok(fs::read_to_string(&file).unwrap()))
                .unwrap()
        };
        fs::write(&file, "one").unwrap();
        assert_eq!(read(), "one");
        let again = kept.get(&file, stat(&file).unwrap(), || panic!("read again"));
        assert_eq!(again.unwrap(), "one");
        fs::write(&file, "another").unwrap();
        assert_eq!(read(), "another");
    }

    #[test]
    fn a_listed_file_is_looked_at_again_once_the_scan_is_over() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a");
        fs::write(&file, "one").unwrap();
        let listed = stat(&file).unwrap();
        let seen = Seen::new(HashMap::from([(file.clone(), listed)]));
        fs::write(&file, "another").unwrap();
        assert_eq!(stat(&file).unwrap(), listed);
        drop(seen);
        assert_ne!(stat(&file).unwrap(), listed);
    }
}
