use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::text;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{}", text::err_json(.path.display().to_string(), .source.to_string()))]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{}", text::err_zip(.path.display().to_string(), .source.to_string()))]
    Zip {
        path: PathBuf,
        source: zip::result::ZipError,
    },
    #[error("{}", text::err_not_a_mod(.path.display().to_string(), .reason.to_string()))]
    NotAMod { path: PathBuf, reason: String },
    #[error("{}", text::err_zip_limit(.path.display().to_string(), .reason.to_string()))]
    ZipLimit { path: PathBuf, reason: String },
    #[error("{}", text::err_unsafe_path(.path.display().to_string(), .name.to_string()))]
    UnsafePath { path: PathBuf, name: String },
    #[error("{}", text::err_manifest(.0.to_string()))]
    Manifest(String),
    /// A mod.json that is not the JSON a manifest has to be, with the parser's words.
    #[error("{}", text::err_manifest(.0.to_string()))]
    ManifestSyntax(String),
    #[error("{}", text::err_future_version(
        .file.display().to_string(),
        .found.to_string(),
        .supported.to_string()
    ))]
    FutureVersion {
        file: PathBuf,
        found: u64,
        supported: u32,
    },
    #[error("{}", text::err_bad_version(.file.display().to_string()))]
    BadVersion { file: PathBuf },
    #[error("{}", text::err_already_stored(.id.to_string(), .version.to_string()))]
    AlreadyInStore { id: String, version: String },
    #[error("{}", text::err_not_ours(.path.display().to_string()))]
    NotOurs { path: PathBuf },
    #[error("{}", text::err_link(.kind.to_string(), .reason.to_string()))]
    Link { kind: &'static str, reason: String },
    #[error("{}", text::err_watch(.path.display().to_string(), .reason.to_string()))]
    Watch { path: PathBuf, reason: String },
    #[error("{0}")]
    Pilot(String),
    #[error("{0}")]
    UserFile(String),
    #[error("{}", text::err_changed_on_disk(.path.display().to_string(), .file.to_string()))]
    ChangedOnDisk { path: PathBuf, file: String },
    #[error("{}", text::err_too_large(.path.display().to_string(), .max_bytes.to_string()))]
    TooLarge { path: PathBuf, max_bytes: u64 },
    #[error("{}", text::override_changed())]
    OverrideChanged,
    #[error("{}", text::override_read_only())]
    OverrideReadOnly,
    #[error("{}", text::game_not_found())]
    GameNotFound,
    /// Refused because the game is running; the message says what to close it for.
    #[error("{0}")]
    GameRunning(&'static str),
    #[error("{}", text::profiles_not_read())]
    ProfilesUnread,
    /// Another window or command held the lock for too long.
    #[error("{}", text::manager_busy())]
    Busy,
    /// Only the command line meets this, and it speaks English.
    #[error(
        "agent access is off for this manager folder and game folder; only the player may switch it on, in the window's Settings; agents must never do it themselves"
    )]
    AgentAccessOff,
    #[error("{0}")]
    Export(String),
    #[error("{0}")]
    Import(String),
    #[error("{}", text::code_mods_need_ntfs())]
    ScriptModsUnsupported,
}

impl Error {
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }

    /// What the window says about a file it could not add: `name` first, then what is wrong in
    /// plain words. The full path and the technical cause stay in `Display`.
    pub fn not_added(&self, name: &str) -> String {
        let why = match self {
            // Whole sentences that already name the file.
            Self::UserFile(message) | Self::Pilot(message) => return message.clone(),
            Self::NotAMod { reason, .. } => text::add_not_a_mod(reason),
            Self::Zip {
                source: zip::result::ZipError::UnsupportedArchive(_),
                ..
            } => text::add_zip_unsupported().into(),
            Self::Zip { .. } => text::add_zip_damaged().into(),
            Self::ZipLimit { reason, .. } => text::add_zip_unusable(reason),
            Self::ManifestSyntax(_) => text::add_manifest_damaged().into(),
            Self::Manifest(reason) => text::add_manifest_unusable(reason),
            Self::AlreadyInStore { version, .. } => text::add_already_stored(version),
            Self::Io { source, .. } => match source.kind() {
                std::io::ErrorKind::PermissionDenied => text::add_denied(),
                std::io::ErrorKind::StorageFull => text::add_disk_full(),
                _ => text::add_copy_failed(),
            }
            .into(),
            Self::TooLarge { max_bytes, .. } => text::add_too_large(max_bytes / 1024),
            Self::UnsafePath { name: inside, .. } => text::add_unsafe_name(inside),
            _ => self.to_string(),
        };
        text::not_added(name, &why)
    }
}

/// The last part of `path`, or all of it when it has none.
pub fn short_name(path: &Path) -> Cow<'_, str> {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::store::Store;

    #[test]
    fn a_file_that_cannot_be_added_is_named_first_and_explained_plainly() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        let folder = t.path().join("half");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("mod.json"), "{").unwrap();
        for (name, bytes) in [("broken.zip", "not a zip"), ("notes.txt", "hello")] {
            fs::write(t.path().join(name), bytes).unwrap();
        }

        for (name, why) in [
            ("broken.zip", text::add_zip_damaged().to_owned()),
            ("notes.txt", text::add_not_a_mod(text::expected_zip())),
            ("half", text::add_manifest_damaged().to_owned()),
        ] {
            let error = store.add(&t.path().join(name)).err().unwrap();
            assert_eq!(error.not_added(name), text::not_added(name, &why));
        }
    }
}
