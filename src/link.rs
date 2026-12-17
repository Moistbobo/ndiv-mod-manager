//! How a store item appears in the game's mods folder. Everything the manager does to
//! mods/ goes through `create`, `verify` and `remove`, so switching strategy (for example to
//! copies everywhere) is a change here and in `LinkKind::choose`.

use crate::text;
use std::fs;
use std::io::Read;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    /// Directory junction, for folder mods.
    Junction,
    /// Hard link, for zip mods on the same volume as the store.
    Hardlink,
    /// Plain copy, when store and game are on different volumes.
    Copy,
}

impl LinkKind {
    pub fn choose(is_dir: bool, same_volume: bool) -> Self {
        match (is_dir, same_volume) {
            (true, true) => LinkKind::Junction,
            (false, true) => LinkKind::Hardlink,
            (_, false) => LinkKind::Copy,
        }
    }

    fn name(self) -> &'static str {
        match self {
            LinkKind::Junction => "junction",
            LinkKind::Hardlink => "hardlink",
            LinkKind::Copy => "copy",
        }
    }
}

pub fn same_volume(a: &Path, b: &Path) -> bool {
    fn prefix(p: &Path) -> Option<String> {
        let p = fs::canonicalize(p).ok()?;
        match p.components().next()? {
            Component::Prefix(pre) => Some(pre.as_os_str().to_string_lossy().to_lowercase()),
            _ => None,
        }
    }
    match (prefix(a), prefix(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// `dst` must not exist.
pub fn create(kind: LinkKind, src: &Path, dst: &Path) -> Result<()> {
    match kind {
        LinkKind::Junction => {
            if !src.is_dir() {
                return Err(Error::Link {
                    kind: kind.name(),
                    reason: text::link_source_not_folder().into(),
                });
            }
            junction::create(src, dst).map_err(Error::io(dst))
        }
        LinkKind::Hardlink => {
            if !src.is_file() {
                return Err(Error::Link {
                    kind: kind.name(),
                    reason: text::link_source_not_file().into(),
                });
            }
            fs::hard_link(src, dst).map_err(Error::io(dst))
        }
        LinkKind::Copy => {
            if src.is_dir() {
                copy_dir(src, dst)
            } else {
                fs::copy(src, dst).map(|_| ()).map_err(Error::io(dst))
            }
        }
    }
}

/// What a mods/ entry (or a store item) is, in a form that can be written to the journal and
/// compared later. The journal records the identity of what was deployed, so ownership is
/// judged against that and not against the store, which may have changed since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Identity {
    /// Normalised target folder of the junction.
    Junction { target: String },
    /// NTFS volume serial number and file index: the same pair means the same file.
    Hardlink { volume: u64, index: u64 },
    /// Total size and a SHA-256 over the relative names and contents of everything inside.
    Copy { size: u64, sha256: String },
}

/// Identity of `path` as a `kind` entry. For a junction, `path` is the link (its target) or a
/// plain folder (itself), so the identity of a source folder equals that of a junction to it.
pub fn identity(kind: LinkKind, path: &Path) -> Result<Identity> {
    match kind {
        LinkKind::Junction => {
            // Not `junction::exists`: it follows the link, so says no once the target is gone.
            let target = match junction::get_target(path) {
                Ok(target) => target,
                Err(_) if path.is_dir() && !is_reparse_or_symlink(path) => path.to_path_buf(),
                Err(_) => return Err(not_found(path, text::link_not_junction())),
            };
            Ok(Identity::Junction {
                target: normalize(&target),
            })
        }
        LinkKind::Hardlink => {
            if !path.is_file() || is_reparse_or_symlink(path) {
                return Err(not_found(path, text::link_not_plain_file()));
            }
            let file = fs::File::open(path).map_err(Error::io(path))?;
            let info = winapi_util::file::information(&file).map_err(Error::io(path))?;
            Ok(Identity::Hardlink {
                volume: info.volume_serial_number(),
                index: info.file_index(),
            })
        }
        LinkKind::Copy => {
            if is_reparse_or_symlink(path) {
                return Err(not_found(path, text::link_not_copy()));
            }
            let mut hasher = Sha256::new();
            let size = hash_tree(path, "", &mut hasher).map_err(Error::io(path))?;
            Ok(Identity::Copy {
                size,
                sha256: hasher
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
            })
        }
    }
}

fn not_found(path: &Path, what: &str) -> Error {
    Error::io(path)(std::io::Error::new(std::io::ErrorKind::NotFound, what))
}

/// Does `dst` still match what was deployed? False when it is missing or anything else.
pub fn verify(kind: LinkKind, recorded: &Identity, dst: &Path) -> bool {
    identity(kind, dst).is_ok_and(|now| &now == recorded)
}

/// Removes only what `verify` confirms is ours; the store's contents are never touched.
pub fn remove(kind: LinkKind, recorded: &Identity, dst: &Path) -> Result<()> {
    if !verify(kind, recorded, dst) {
        return Err(Error::NotOurs {
            path: dst.to_path_buf(),
        });
    }
    match kind {
        LinkKind::Junction => {
            // Deletes the reparse point only; the empty directory it leaves is then removed.
            junction::delete(dst).map_err(Error::io(dst))?;
            fs::remove_dir(dst).map_err(Error::io(dst))
        }
        LinkKind::Hardlink => fs::remove_file(dst).map_err(Error::io(dst)),
        LinkKind::Copy => {
            if dst.is_dir() {
                fs::remove_dir_all(dst).map_err(Error::io(dst))
            } else {
                fs::remove_file(dst).map_err(Error::io(dst))
            }
        }
    }
}
/// Deletes a file or a folder tree for good. A junction is only unlinked, at the top or anywhere
/// inside: what it points to is never touched.
pub(crate) fn delete_path(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(Error::io(path))?;
    if junction::exists(path).unwrap_or(false) {
        junction::delete(path).map_err(Error::io(path))?;
        return fs::remove_dir(path).map_err(Error::io(path));
    }
    if meta.is_dir() {
        fs::remove_dir_all(path).map_err(Error::io(path))
    } else {
        fs::remove_file(path).map_err(Error::io(path))
    }
}

pub(crate) fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).map_err(Error::io(dst))?;
    for entry in fs::read_dir(src).map_err(Error::io(src))? {
        let entry = entry.map_err(Error::io(src))?;
        let ty = entry.file_type().map_err(Error::io(entry.path()))?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), &to).map_err(Error::io(&to))?;
        }
    }
    Ok(())
}

fn is_reparse_or_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p)
        .map(|m| m.file_type().is_symlink() || is_junction_meta(&m))
        .unwrap_or(false)
}

#[cfg(windows)]
fn is_junction_meta(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_junction_meta(_: &fs::Metadata) -> bool {
    false
}

fn normalize(p: &Path) -> String {
    let p = canonical_existing(p).unwrap_or_else(|| p.to_path_buf());
    let s = p.to_string_lossy().to_lowercase();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Canonicalizes the longest prefix of `p` that exists and puts the rest back. A junction whose
/// target folder was renamed must normalize the same as it did when the journal recorded it.
fn canonical_existing(p: &Path) -> Option<std::path::PathBuf> {
    let mut tail = Vec::new();
    let mut head = p;
    loop {
        if let Ok(mut full) = fs::canonicalize(head) {
            for part in tail.iter().rev() {
                full.push(part);
            }
            return Some(full);
        }
        tail.push(head.file_name()?.to_os_string());
        head = head.parent()?;
    }
}

/// Feeds `path` (a file, or a folder walked in name order) into `hasher`; returns the bytes read.
fn hash_tree(path: &Path, rel: &str, hasher: &mut Sha256) -> std::io::Result<u64> {
    if fs::metadata(path)?.is_file() {
        let mut file = fs::File::open(path)?;
        let len = file.metadata()?.len();
        hasher.update(format!("f:{rel}:{len}\n"));
        let mut buf = vec![0u8; 64 * 1024];
        let mut total = 0;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                return Ok(total);
            }
            hasher.update(&buf[..n]);
            total += n as u64;
        }
    }
    let mut names: Vec<_> = fs::read_dir(path)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<std::io::Result<_>>()?;
    names.sort();
    hasher.update(format!("d:{rel}:{}\n", names.len()));
    let mut total = 0;
    for n in names {
        let child = format!("{rel}/{}", n.to_string_lossy());
        total += hash_tree(&path.join(&n), &child, hasher)?;
    }
    Ok(total)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn store_dir(root: &Path) -> PathBuf {
        let s = root.join("store/m1");
        fs::create_dir_all(s.join("data")).unwrap();
        fs::write(s.join("mod.json"), "{}").unwrap();
        fs::write(s.join("data/a.json"), "a").unwrap();
        s
    }

    #[test]
    fn junction_roundtrip_leaves_store_intact() {
        let t = tempfile::tempdir().unwrap();
        let src = store_dir(t.path());
        let dst = t.path().join("mods_m1");
        let id = identity(LinkKind::Junction, &src).unwrap();
        create(LinkKind::Junction, &src, &dst).unwrap();
        assert!(verify(LinkKind::Junction, &id, &dst));
        assert!(dst.join("data/a.json").is_file());
        remove(LinkKind::Junction, &id, &dst).unwrap();
        assert!(!dst.exists());
        assert!(src.join("data/a.json").is_file());
        assert!(src.join("mod.json").is_file());
    }

    #[test]
    fn junction_to_other_target_is_not_ours() {
        let t = tempfile::tempdir().unwrap();
        let src = store_dir(t.path());
        let other = t.path().join("other");
        fs::create_dir(&other).unwrap();
        let dst = t.path().join("j");
        create(LinkKind::Junction, &other, &dst).unwrap();
        let id = identity(LinkKind::Junction, &src).unwrap();
        assert!(!verify(LinkKind::Junction, &id, &dst));
        assert!(matches!(
            remove(LinkKind::Junction, &id, &dst),
            Err(Error::NotOurs { .. })
        ));
        assert!(dst.exists());
    }

    #[test]
    fn a_junction_stays_ours_after_its_target_folder_is_renamed() {
        let t = tempfile::tempdir().unwrap();
        let src = store_dir(t.path());
        let dst = t.path().join("j");
        create(LinkKind::Junction, &src, &dst).unwrap();
        let id = identity(LinkKind::Junction, &dst).unwrap();
        fs::rename(&src, t.path().join("renamed")).unwrap();
        // The link now points at nothing, yet it is still the one we made.
        assert!(verify(LinkKind::Junction, &id, &dst));
        assert!(!verify(LinkKind::Junction, &id, &t.path().join("other")));
    }

    #[test]
    fn hardlink_and_copy_verify_and_remove() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"zipbytes").unwrap();
        for (kind, name) in [(LinkKind::Hardlink, "h.zip"), (LinkKind::Copy, "c.zip")] {
            let dst = t.path().join(name);
            let id = identity(kind, &src).unwrap();
            create(kind, &src, &dst).unwrap();
            assert!(verify(kind, &id, &dst));
            remove(kind, &id, &dst).unwrap();
            assert!(!dst.exists());
            assert!(src.is_file());
        }
    }

    #[test]
    fn hardlink_still_ours_after_the_source_is_replaced() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"old").unwrap();
        let dst = t.path().join("h.zip");
        let recorded = identity(LinkKind::Hardlink, &src).unwrap();
        create(LinkKind::Hardlink, &src, &dst).unwrap();

        fs::remove_file(&src).unwrap();
        fs::write(&src, b"new").unwrap();
        assert!(verify(LinkKind::Hardlink, &recorded, &dst));
        assert_ne!(identity(LinkKind::Hardlink, &src).unwrap(), recorded);
    }

    #[test]
    fn copy_that_differs_is_not_removed() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"original").unwrap();
        let dst = t.path().join("c.zip");
        fs::write(&dst, b"someone else").unwrap();
        let id = identity(LinkKind::Copy, &src).unwrap();
        assert!(!verify(LinkKind::Copy, &id, &dst));
        assert!(remove(LinkKind::Copy, &id, &dst).is_err());
        assert!(dst.is_file());
    }

    #[test]
    fn copy_fingerprint_detects_a_change() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"aaaa").unwrap();
        let before = identity(LinkKind::Copy, &src).unwrap();
        assert_eq!(before, identity(LinkKind::Copy, &src).unwrap());
        // Same size, different content: only the hash can tell.
        fs::write(&src, b"aaab").unwrap();
        let after = identity(LinkKind::Copy, &src).unwrap();
        assert_ne!(before, after);
        let (Identity::Copy { size: a, .. }, Identity::Copy { size: b, .. }) = (&before, &after)
        else {
            panic!("not copy identities");
        };
        assert_eq!(a, b);
    }

    #[test]
    fn copy_of_folder() {
        let t = tempfile::tempdir().unwrap();
        let src = store_dir(t.path());
        let dst = t.path().join("copy");
        let id = identity(LinkKind::Copy, &src).unwrap();
        create(LinkKind::Copy, &src, &dst).unwrap();
        assert!(verify(LinkKind::Copy, &id, &dst));
        fs::write(dst.join("extra"), "x").unwrap();
        assert!(!verify(LinkKind::Copy, &id, &dst));
    }

    #[test]
    fn same_volume_and_choice() {
        let t = tempfile::tempdir().unwrap();
        assert!(same_volume(t.path(), t.path()));
        assert_eq!(LinkKind::choose(true, true), LinkKind::Junction);
        assert_eq!(LinkKind::choose(false, true), LinkKind::Hardlink);
        assert_eq!(LinkKind::choose(true, false), LinkKind::Copy);
    }
}
