//! How a store item appears in the game's mods folder. Everything the manager does to
//! mods/ goes through `create`, `verify` and `remove`, so switching strategy (for example to
//! copies everywhere) is a change here and in `LinkKind::choose`.

use crate::text;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::import::STAGING_PREFIX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    /// Directory junction, for folder mods.
    Junction,
    /// Hard link, for zip mods on the same volume as the store.
    Hardlink,
    /// Plain copy, when the game is on another volume than the store, or on one without links.
    Copy,
}

impl LinkKind {
    /// How `src` gets into the folder `dir`.
    pub fn into_dir(is_dir: bool, src: &Path, dir: &Path) -> Self {
        Self::choose(is_dir, same_volume(src, dir) && holds_links(is_dir, dir))
    }

    fn choose(is_dir: bool, can_link: bool) -> Self {
        match (is_dir, can_link) {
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

/// Whether the file system of `dir` has junctions (`is_dir`) or hard links. exFAT and FAT32 have
/// neither. A volume that can't be asked is taken to have them, so that making the link says why.
#[cfg(windows)]
pub fn holds_links(is_dir: bool, dir: &Path) -> bool {
    use windows_sys::Win32::System::SystemServices::{
        FILE_SUPPORTS_HARD_LINKS, FILE_SUPPORTS_REPARSE_POINTS,
    };
    let needed = if is_dir {
        FILE_SUPPORTS_REPARSE_POINTS
    } else {
        FILE_SUPPORTS_HARD_LINKS
    };
    volume_flags(dir).map_or(true, |flags| flags & needed != 0)
}

#[cfg(not(windows))]
pub fn holds_links(_: bool, _: &Path) -> bool {
    true
}

/// Whether `dir` is on a drive where mods and pilots are copied for want of links.
pub fn lacks_links(dir: &Path) -> bool {
    !holds_links(true, dir) || !holds_links(false, dir)
}

#[cfg(windows)]
fn volume_flags(dir: &Path) -> std::io::Result<u32> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::ptr::null_mut;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, GetVolumeInformationByHandleW,
    };
    // A folder opens only with the backup flag.
    let folder = fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir)?;
    let mut flags = 0;
    // SAFETY: the handle is open for the whole call, `flags` is a valid place for a u32, and every
    // other output is null with a length of zero, which the function allows.
    let ok = unsafe {
        GetVolumeInformationByHandleW(
            folder.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(flags)
}

/// The `junction` crate writes and deletes a junction through a handle that shares nothing, so it
/// is refused while anything else, such as a listing on another thread, has the folder open. That
/// lasts a moment, so wait it out.
#[cfg(windows)]
fn while_shared(mut op: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;
    let mut tries = 0;
    loop {
        let result = op();
        let busy =
            matches!(&result, Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32));
        if !busy || tries == 100 {
            return result;
        }
        tries += 1;
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[cfg(windows)]
fn junction_create(src: &Path, dst: &Path) -> std::io::Result<()> {
    while_shared(|| {
        junction::create(src, dst).inspect_err(|e| {
            // The crate makes the folder first. One that was there already is not ours.
            if e.kind() != std::io::ErrorKind::AlreadyExists {
                let _ = fs::remove_dir(dst);
            }
        })
    })
}

#[cfg(not(windows))]
fn junction_create(_: &Path, _: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "junctions are only supported on Windows",
    ))
}

/// The `junction` crate reads a junction through a handle that shares nothing, so whatever else
/// reads it at that moment is refused and takes it for a junction that is not ours. The readers
/// here ask for no access, which takes no part in sharing.
#[cfg(windows)]
pub(crate) fn junction_target(path: &Path) -> std::io::Result<std::path::PathBuf> {
    if !is_mount_point(path)? {
        return Err(std::io::Error::other("not a junction"));
    }
    fs::read_link(path)
}

/// Whether `path` itself is a junction, as opposed to a symlink or anything else.
#[cfg(windows)]
fn is_mount_point(path: &Path) -> std::io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FileAttributeTagInfo, GetFileInformationByHandleEx,
    };
    use windows_sys::Win32::System::SystemServices::IO_REPARSE_TAG_MOUNT_POINT;

    let file = fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: the handle is open, and `info` is the struct this class fills, of the size given.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            size_of_val(&info) as u32,
        )
    };
    if read == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        && info.ReparseTag == IO_REPARSE_TAG_MOUNT_POINT)
}

#[cfg(not(windows))]
pub(crate) fn junction_target(_: &Path) -> std::io::Result<std::path::PathBuf> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "junctions are only supported on Windows",
    ))
}

#[cfg(windows)]
fn junction_delete(path: &Path) -> std::io::Result<()> {
    while_shared(|| junction::delete(path))
}

#[cfg(not(windows))]
fn junction_delete(_: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "junctions are only supported on Windows",
    ))
}

#[cfg(windows)]
pub(crate) fn junction_exists(path: &Path) -> bool {
    // False for a junction whose target is gone.
    path.exists() && is_mount_point(path).unwrap_or(false)
}

#[cfg(not(windows))]
pub(crate) fn junction_exists(_: &Path) -> bool {
    false
}

#[cfg(windows)]
fn hardlink_identity(file: &fs::File) -> std::io::Result<(u64, u64)> {
    let info = winapi_util::file::information(file)?;
    Ok((info.volume_serial_number(), info.file_index()))
}

#[cfg(not(windows))]
fn hardlink_identity(_: &fs::File) -> std::io::Result<(u64, u64)> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "hardlink identity is only supported on Windows",
    ))
}

pub(crate) fn unsafe_path(root: &Path, name: &str) -> Error {
    Error::UnsafePath {
        path: root.to_path_buf(),
        name: name.to_string(),
    }
}

/// True only for a single normal path component: no separators, drive prefixes, NUL, or Windows
/// aliases, and exactly one `Component::Normal` equal to `name`.
pub(crate) fn is_plain_name(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', ':', '\0'])
        || name.ends_with('.')
        || name.ends_with(' ')
    {
        return false;
    }
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(part)) if part.to_str() == Some(name))
        && components.next().is_none()
}

/// True for a `/`-separated relative path inside a root: no drive prefixes, backslashes, empty
/// segments, `.` or `..`, and only `Component::Normal` parts on the host.
pub(crate) fn is_safe_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.contains(['\\', ':', '\0']) {
        return false;
    }
    rel.split('/')
        .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

pub(crate) fn child(root: &Path, name: &str) -> Result<PathBuf> {
    if !is_plain_name(name) {
        return Err(unsafe_path(root, name));
    }
    Ok(root.join(name))
}

/// Whether the normalized, canonicalized `path` is `root` or a descendant, on a separator
/// boundary so `C:\lib2` is not under `C:\lib`.
pub(crate) fn is_under(root: &Path, path: &Path) -> bool {
    let root = normalize(root);
    let path = normalize(path);
    let root = root.trim_end_matches(['\\', '/']);
    if path == root {
        return true;
    }
    path.strip_prefix(root)
        .is_some_and(|rest| rest.starts_with('\\') || rest.starts_with('/'))
}

/// Joins a validated relative path under `root`, refusing reparse points on any existing prefix
/// (including the target) and any alias that canonicalizes outside the root.
pub(crate) fn confined_rel(root: &Path, rel: &str) -> Result<PathBuf> {
    if !is_safe_rel(rel) {
        return Err(unsafe_path(root, rel));
    }
    if is_reparse_or_symlink(root) {
        return Err(unsafe_path(root, rel));
    }
    let mut path = root.to_path_buf();
    for part in rel.split('/') {
        path.push(part);
        if is_reparse_or_symlink(&path) {
            return Err(unsafe_path(root, rel));
        }
    }
    if !is_under(root, &path) {
        return Err(unsafe_path(root, rel));
    }
    Ok(path)
}

/// Creates each missing directory component under `root` one at a time, refusing any existing
/// reparse point and requiring every existing component to be a directory.
pub(crate) fn ensure_dir(root: &Path, rel: &str) -> Result<PathBuf> {
    if !is_safe_rel(rel) {
        return Err(unsafe_path(root, rel));
    }
    if is_reparse_or_symlink(root) {
        return Err(unsafe_path(root, rel));
    }
    match fs::symlink_metadata(root) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            return Err(Error::io(root)(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "not a directory",
            )));
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(root).map_err(Error::io(root))?;
        }
        Err(e) => return Err(Error::io(root)(e)),
    }
    let mut path = root.to_path_buf();
    for part in rel.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || is_junction_meta(&meta) {
                    return Err(unsafe_path(root, rel));
                }
                if !meta.is_dir() {
                    return Err(Error::io(&path)(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        "not a directory",
                    )));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&path).map_err(Error::io(&path))?;
            }
            Err(e) => return Err(Error::io(&path)(e)),
        }
    }
    Ok(path)
}

pub(crate) fn create_new_file(path: &Path) -> Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(Error::io(path))
}

/// Fails atomically if a file, link, or directory already exists at `path`.
pub(crate) fn write_new_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = create_new_file(path)?;
    file.write_all(bytes).map_err(Error::io(path))
}

/// Rejects a reparse point at `path`; removes a stale plain file left there so an atomic
/// `create_new` can take its place.
pub(crate) fn clear_tmp(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() || is_junction_meta(&meta) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Err(unsafe_path(path.parent().unwrap_or(path), &name))
        }
        Ok(_) => fs::remove_file(path).map_err(Error::io(path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io(path)(e)),
    }
}

/// How far the copies of one change are, in bytes, for a window to read while they are made.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
}

/// Bytes in the file or folder at `path`, without following links.
pub(crate) fn tree_size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !is_junction_meta(&meta) => {
            let entries = fs::read_dir(path).into_iter().flatten().flatten();
            entries.map(|e| tree_size(&e.path())).sum()
        }
        Ok(meta) if meta.is_file() => meta.len(),
        _ => 0,
    }
}

/// Adds what is read through it to a count.
struct Counted<'a, R>(R, &'a AtomicU64);

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.0.read(buf)?;
        self.1.fetch_add(read as u64, Ordering::Relaxed);
        Ok(read)
    }
}

fn copy_file_counted(src: &Path, dst: &Path, done: &AtomicU64) -> Result<()> {
    let from = fs::File::open(src).map_err(Error::io(src))?;
    let mut to = create_new_file(dst)?;
    std::io::copy(&mut Counted(from, done), &mut to).map_err(Error::io(dst))?;
    Ok(())
}

/// Where a copy for `dst` is made, and where one goes to be removed. Only a whole copy is ever at
/// `dst`. The game and the manager's lists pass over the name.
fn part_of(dst: &Path) -> PathBuf {
    let name = dst.file_name().unwrap_or_default().to_string_lossy();
    dst.with_file_name(format!("{STAGING_PREFIX}{name}.part"))
}

/// Removes what a copy or a removal for `dst` left when it was stopped.
pub(crate) fn clear_part(dst: &Path) -> Result<()> {
    let part = part_of(dst);
    match fs::symlink_metadata(&part) {
        Ok(_) => delete_path(&part),
        Err(_) => Ok(()),
    }
}

/// A rename that waits out a scanner that has a file in the folder open for a moment.
fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        let result = fs::rename(from, to);
        let busy = matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied);
        if !busy || tries == 50 {
            return result;
        }
        tries += 1;
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// `dst` must not exist; an existing file, folder, link, or junction at `dst` is refused.
pub fn create(kind: LinkKind, src: &Path, dst: &Path) -> Result<()> {
    create_counted(kind, src, dst, &AtomicU64::new(0))
}

/// `create`, adding the bytes of a copy to `done` as they are read.
pub(crate) fn create_counted(
    kind: LinkKind,
    src: &Path,
    dst: &Path,
    done: &AtomicU64,
) -> Result<()> {
    if fs::symlink_metadata(dst).is_ok() {
        return Err(Error::io(dst)(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "destination exists",
        )));
    }
    match kind {
        LinkKind::Junction => {
            if !src.is_dir() {
                return Err(Error::Link {
                    kind: kind.name(),
                    reason: text::link_source_not_folder().into(),
                });
            }
            junction_create(src, dst).map_err(Error::io(dst))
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
            clear_part(dst)?;
            let part = part_of(dst);
            let copied = if src.is_dir() {
                copy_dir_counted(src, &part, done)
            } else {
                copy_file_counted(src, &part, done)
            };
            let placed = copied.and_then(|()| rename_patiently(&part, dst).map_err(Error::io(dst)));
            if placed.is_err()
                && let Err(e) = clear_part(dst)
            {
                log::warn!("copy: {e}");
            }
            placed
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
            // Not `junction_exists`: the helper follows the link, so says no once the target is gone.
            let target = match junction_target(path) {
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
            let (volume, index) = hardlink_identity(&file).map_err(Error::io(path))?;
            Ok(Identity::Hardlink { volume, index })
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
    let not_ours = || Error::NotOurs {
        path: dst.to_path_buf(),
    };
    if !verify(kind, recorded, dst) {
        return Err(not_ours());
    }
    let meta = fs::symlink_metadata(dst).map_err(Error::io(dst))?;
    match kind {
        LinkKind::Junction => {
            if !meta.file_type().is_symlink() && !is_junction_meta(&meta) {
                return Err(not_ours());
            }
            if !verify(kind, recorded, dst) {
                return Err(not_ours());
            }
            // Deletes the reparse point only; the empty directory it leaves is then removed.
            junction_delete(dst).map_err(Error::io(dst))?;
            fs::remove_dir(dst).map_err(Error::io(dst))
        }
        LinkKind::Hardlink => {
            if meta.file_type().is_symlink() || is_junction_meta(&meta) || !meta.is_file() {
                return Err(not_ours());
            }
            fs::remove_file(dst).map_err(Error::io(dst))
        }
        LinkKind::Copy => {
            if meta.file_type().is_symlink() || is_junction_meta(&meta) {
                return Err(not_ours());
            }
            if meta.is_dir() {
                check_deletable(dst)?;
                // Out of the way in one step, so that a stop leaves no half of it at `dst`.
                clear_part(dst)?;
                rename_patiently(dst, &part_of(dst)).map_err(Error::io(dst))?;
                if let Err(e) = clear_part(dst) {
                    log::warn!("remove: {e}");
                }
                Ok(())
            } else if meta.is_file() {
                fs::remove_file(dst).map_err(Error::io(dst))
            } else {
                Err(not_ours())
            }
        }
    }
}
/// Fails while anything in the tree is held in a way that would stop its removal, because a folder
/// copy that is only half removed no longer matches its record.
#[cfg(windows)]
fn check_deletable(path: &Path) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    fs::OpenOptions::new()
        .access_mode(DELETE)
        .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
        .open(path)
        .map_err(Error::io(path))?;
    if fs::symlink_metadata(path)
        .map_err(Error::io(path))?
        .is_dir()
        && !is_reparse_or_symlink(path)
    {
        for entry in fs::read_dir(path).map_err(Error::io(path))? {
            check_deletable(&entry.map_err(Error::io(path))?.path())?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn check_deletable(_: &Path) -> Result<()> {
    Ok(())
}

/// Deletes a file or a folder tree for good. A junction is only unlinked, at the top or anywhere
/// inside: what it points to is never touched.
pub(crate) fn delete_path(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(Error::io(path))?;
    if junction_exists(path) {
        junction_delete(path).map_err(Error::io(path))?;
        return fs::remove_dir(path).map_err(Error::io(path));
    }
    if meta.is_dir() {
        fs::remove_dir_all(path).map_err(Error::io(path))
    } else {
        fs::remove_file(path).map_err(Error::io(path))
    }
}

pub(crate) fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    copy_dir_counted(src, dst, &AtomicU64::new(0))
}

fn copy_dir_counted(src: &Path, dst: &Path, done: &AtomicU64) -> Result<()> {
    fs::create_dir(dst).map_err(Error::io(dst))?;
    for entry in fs::read_dir(src).map_err(Error::io(src))? {
        let entry = entry.map_err(Error::io(src))?;
        let from = entry.path();
        if is_reparse_or_symlink(&from) {
            continue;
        }
        let ty = entry.file_type().map_err(Error::io(&from))?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_counted(&from, &to, done)?;
        } else if ty.is_file() {
            copy_file_counted(&from, &to, done)?;
        }
    }
    Ok(())
}

pub(crate) fn is_reparse_or_symlink(p: &Path) -> bool {
    fs::symlink_metadata(p)
        .map(|m| is_link_meta(&m))
        .unwrap_or(false)
}

/// `is_reparse_or_symlink`, for metadata that does not follow links.
pub(crate) fn is_link_meta(m: &fs::Metadata) -> bool {
    m.file_type().is_symlink() || is_junction_meta(m)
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

    /// A target too long for a junction fails after the folder for it has been made.
    #[cfg(windows)]
    #[test]
    fn a_junction_that_cannot_be_made_leaves_no_folder_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let dst = tmp.path().join("linked");
        let target = PathBuf::from(format!(r"C:\{}", r"a\".repeat(9000)));

        assert!(junction_create(&target, &dst).is_err());
        assert!(!dst.exists());
    }

    /// The delete is refused for as long as something else has the junction open.
    #[cfg(windows)]
    #[test]
    fn a_junction_that_is_being_read_is_removed_once_it_is_let_go() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };

        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        let dst = tmp.path().join("linked");
        fs::create_dir(&src).unwrap();
        junction_create(&src, &dst).unwrap();
        let reader = fs::OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&dst)
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(20));
            drop(reader);
        });

        junction_delete(&dst).unwrap();
        release.join().unwrap();
    }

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

    /// A file that can't be read stops the copy partway.
    #[cfg(windows)]
    #[test]
    fn a_folder_copy_that_fails_leaves_nothing_behind() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("src");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("a"), "first").unwrap();
        fs::write(src.join("b"), "held").unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(src.join("b"))
            .unwrap();
        let dst = t.path().join("dst");

        assert!(create(LinkKind::Copy, &src, &dst).is_err());
        assert!(!dst.exists() && !part_of(&dst).exists());

        drop(held);
        // What a crash leaves is no obstacle, and is gone afterwards.
        fs::create_dir(part_of(&dst)).unwrap();
        fs::write(part_of(&dst).join("half"), "x").unwrap();
        let done = AtomicU64::new(0);
        create_counted(LinkKind::Copy, &src, &dst, &done).unwrap();
        assert!(!part_of(&dst).exists() && !dst.join("half").exists());
        assert_eq!(done.load(Ordering::Relaxed), tree_size(&src));
    }

    #[test]
    fn same_volume_and_choice() {
        let t = tempfile::tempdir().unwrap();
        assert!(same_volume(t.path(), t.path()));
        assert_eq!(LinkKind::choose(true, true), LinkKind::Junction);
        assert_eq!(LinkKind::choose(false, true), LinkKind::Hardlink);
        assert_eq!(LinkKind::choose(true, false), LinkKind::Copy);
        assert_eq!(LinkKind::choose(false, false), LinkKind::Copy);
        #[cfg(windows)]
        {
            // The temporary folder is on NTFS, which has both kinds of link.
            let flags = volume_flags(t.path()).unwrap();
            assert_ne!(flags, 0);
            assert!(holds_links(true, t.path()) && holds_links(false, t.path()));
        }
    }

    #[cfg(unix)]
    fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(src, dst)
    }

    #[cfg(windows)]
    fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(src, dst)
    }

    #[test]
    fn create_refuses_an_existing_destination() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"src").unwrap();
        let dst = t.path().join("existing.zip");
        fs::write(&dst, b"keep").unwrap();
        for kind in [LinkKind::Hardlink, LinkKind::Copy] {
            assert!(create(kind, &src, &dst).is_err());
            assert_eq!(fs::read(&dst).unwrap(), b"keep");
        }
        let dir_src = store_dir(t.path());
        let existing_dir = t.path().join("existing_dir");
        fs::create_dir(&existing_dir).unwrap();
        assert!(create(LinkKind::Copy, &dir_src, &existing_dir).is_err());
        assert!(existing_dir.is_dir());
        let j_dst = t.path().join("j_existing");
        create(LinkKind::Junction, &dir_src, &j_dst).unwrap();
        assert!(create(LinkKind::Junction, &dir_src, &j_dst).is_err());
        let copied = t.path().join("copied.zip");
        create(LinkKind::Copy, &src, &copied).unwrap();
        assert!(create(LinkKind::Copy, &src, &copied).is_err());
        assert_eq!(fs::read(&copied).unwrap(), b"src");
    }

    #[cfg(windows)]
    #[test]
    fn copy_dir_skips_links_inside_the_source() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("src");
        fs::create_dir_all(src.join("data")).unwrap();
        fs::write(src.join("mod.json"), "{}").unwrap();
        fs::write(src.join("data/a.json"), "a").unwrap();
        let outside = t.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.json"), "secret").unwrap();
        junction::create(&outside, src.join("data/outside")).unwrap();
        let dst = t.path().join("dst");
        copy_dir(&src, &dst).unwrap();
        assert!(dst.join("mod.json").is_file());
        assert!(!dst.join("data/outside").exists());
        assert!(outside.join("secret.json").is_file());
    }

    #[test]
    fn remove_refuses_a_destination_swapped_for_a_link() {
        let t = tempfile::tempdir().unwrap();
        let src = t.path().join("m.zip");
        fs::write(&src, b"zipbytes").unwrap();
        let dst = t.path().join("c.zip");
        let id = identity(LinkKind::Copy, &src).unwrap();
        create(LinkKind::Copy, &src, &dst).unwrap();
        let outside = t.path().join("outside.zip");
        fs::write(&outside, b"zipbytes").unwrap();
        fs::remove_file(&dst).unwrap();
        symlink_file(&outside, &dst).unwrap();
        assert!(matches!(
            remove(LinkKind::Copy, &id, &dst),
            Err(Error::NotOurs { .. })
        ));
        assert!(outside.is_file());
    }
}
