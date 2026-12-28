use std::path::PathBuf;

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
}

impl Error {
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }
}
