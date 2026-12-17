use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: invalid JSON: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{path}: not a readable zip: {source}")]
    Zip {
        path: PathBuf,
        source: zip::result::ZipError,
    },
    #[error("{path}: not a mod ({reason})")]
    NotAMod { path: PathBuf, reason: String },
    #[error("invalid mod.json: {0}")]
    Manifest(String),
    #[error(
        "{file} was written by a newer version of this tool (file version {found}, this tool understands up to {supported})"
    )]
    FutureVersion {
        file: PathBuf,
        found: u64,
        supported: u32,
    },
    #[error("{file}: missing or invalid \"version\" field")]
    BadVersion { file: PathBuf },
    #[error("a mod with id \"{0}\" is already in the store")]
    AlreadyInStore(String),
    #[error("{path} is not ours (it does not match the store), so it was left alone")]
    NotOurs { path: PathBuf },
    #[error("link {kind} is not valid for this mod: {reason}")]
    Link { kind: &'static str, reason: String },
    #[error("{path}: cannot watch for changes: {reason}")]
    Watch { path: PathBuf, reason: String },
    #[error("{0}")]
    Pilot(String),
    #[error("{path}: {file} changed since it was opened, so it was not saved")]
    ChangedOnDisk { path: PathBuf, file: String },
    #[error("NDIV game folder not found")]
    GameNotFound,
}

impl Error {
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }
}
