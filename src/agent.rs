//! Whether `ndivmm-cli` may be used on a manager folder, and on which game folder. The player
//! switches it on in the window. It is kept in their registry and not in config.json, because the
//! command line is told which folder's config to read, so a folder could allow itself.
//!
//! It records consent. It cannot stop a program that may already write the registry or the game
//! folder.

use std::io;
use std::path::Path;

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
pub(crate) fn folder_key(path: &Path) -> String {
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}

pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    folder_key(a) == folder_key(b)
}

impl Access {
    /// A key of its own, which tests use to leave the player's alone.
    pub fn at(key: impl Into<String>) -> Self {
        Self { key: key.into() }
    }

    fn game_of(&self, app_dir: &Path) -> Option<String> {
        registry::get(&self.key, &folder_key(app_dir))
    }

    /// Whether anything is allowed for this manager folder.
    pub fn knows(&self, app_dir: &Path) -> bool {
        self.game_of(app_dir).is_some()
    }

    /// Whether the manager in `app_dir` may be driven against `game_dir`.
    pub fn allows(&self, app_dir: &Path, game_dir: Option<&Path>) -> bool {
        game_dir.is_some_and(|dir| self.game_of(app_dir) == Some(folder_key(dir)))
    }

    pub fn allow(&self, app_dir: &Path, game_dir: &Path) -> io::Result<()> {
        registry::set(&self.key, &folder_key(app_dir), &folder_key(game_dir))
    }

    pub fn revoke(&self, app_dir: &Path) -> io::Result<()> {
        registry::delete(&self.key, &folder_key(app_dir))
    }
}

/// Values of one key under the current user.
#[cfg(windows)]
mod registry {
    use std::io;

    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

    fn user() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    pub fn get(key: &str, name: &str) -> Option<String> {
        user().open_subkey(key).and_then(|k| k.get_value(name)).ok()
    }

    pub fn set(key: &str, name: &str, value: &str) -> io::Result<()> {
        let (key, _) = user().create_subkey(key)?;
        key.set_value(name, &value)
    }

    /// A value that is not there is already gone.
    pub fn delete(key: &str, name: &str) -> io::Result<()> {
        let done = user()
            .open_subkey_with_flags(key, KEY_SET_VALUE)
            .and_then(|k| k.delete_value(name));
        match done {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done,
        }
    }
}

/// There is no registry to keep a permission in, so nothing is ever allowed.
#[cfg(not(windows))]
mod registry {
    use std::io;

    pub fn get(_key: &str, _name: &str) -> Option<String> {
        None
    }

    pub fn set(_key: &str, _name: &str, _value: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn delete(_key: &str, _name: &str) -> io::Result<()> {
        Ok(())
    }
}
