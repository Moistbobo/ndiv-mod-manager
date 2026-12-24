//! Whether `ndiv-cli` may be used on a manager folder, and on which game folder. The player
//! switches it on in the window. It is kept in their registry and not in config.json, because the
//! command line is told which folder's config to read, so a folder could allow itself.
//!
//! It records consent. It cannot stop a program that may already write the registry or the game
//! folder.

use std::io;
use std::path::Path;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

const KEY: &str = r"Software\NDIVModManager\AgentAccess";

/// The registry key, under the current user, that holds one value per allowed manager folder.
#[derive(Debug, Clone)]
pub struct Access {
    key: String,
}

impl Default for Access {
    fn default() -> Self {
        Self::at(KEY)
    }
}

/// A folder as it is compared: resolved, and without regard to case.
fn folder(path: &Path) -> String {
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}

pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    folder(a) == folder(b)
}

impl Access {
    /// A key of its own, which tests use to leave the player's alone.
    pub fn at(key: impl Into<String>) -> Self {
        Self { key: key.into() }
    }

    fn game_of(&self, app_dir: &Path) -> Option<String> {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(&self.key)
            .and_then(|key| key.get_value(folder(app_dir)))
            .ok()
    }

    /// Whether anything is allowed for this manager folder.
    pub fn knows(&self, app_dir: &Path) -> bool {
        self.game_of(app_dir).is_some()
    }

    /// Whether the manager in `app_dir` may be driven against `game_dir`.
    pub fn allows(&self, app_dir: &Path, game_dir: Option<&Path>) -> bool {
        game_dir.is_some_and(|dir| self.game_of(app_dir) == Some(folder(dir)))
    }

    pub fn allow(&self, app_dir: &Path, game_dir: &Path) -> io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&self.key)?;
        key.set_value(folder(app_dir), &folder(game_dir))
    }

    pub fn revoke(&self, app_dir: &Path) -> io::Result<()> {
        let done = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(&self.key, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(folder(app_dir)));
        match done {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}
