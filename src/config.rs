//! config.json and the shared load/save path for every versioned JSON file.
//! Everything lives next to the exe so the whole setup moves as one folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bounded;
use crate::error::{Error, Result};
use crate::override_cfg::OffLines;
use crate::text::Lang;

/// The largest config-family JSON file the manager reads.
pub const MAX_CONFIG_BYTES: u64 = 16 * 1024 * 1024;

/// A JSON file with a `"version"` field. Bump `VERSION` and extend `migrate` to change a format.
pub trait Versioned: Serialize + DeserializeOwned + Default {
    const VERSION: u32;

    /// Upgrades a document from version `from` to `from + 1`.
    fn migrate(from: u32, value: Value) -> Result<Value> {
        let _ = from;
        Ok(value)
    }
}

/// A missing file gives the default; an unknown future version is an error, never a guess.
pub fn load<T: Versioned>(path: &Path) -> Result<T> {
    let bytes = match bounded::read_file(path, MAX_CONFIG_BYTES) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) if bounded::is_too_large(&e) => {
            return Err(Error::TooLarge {
                path: path.to_path_buf(),
                max_bytes: MAX_CONFIG_BYTES,
            });
        }
        Err(source) => {
            return Err(Error::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let mut value: Value = serde_json::from_slice(&bytes).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    let found = value
        .get("version")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::BadVersion {
            file: path.to_path_buf(),
        })?;
    if found > u64::from(T::VERSION) {
        return Err(Error::FutureVersion {
            file: path.to_path_buf(),
            found,
            supported: T::VERSION,
        });
    }
    for from in (found as u32)..T::VERSION {
        value = T::migrate(from, value)?;
        value["version"] = Value::from(from + 1);
    }
    serde_json::from_value(value).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes through a temporary file so a crash never leaves a half-written file.
pub fn save<T: Versioned>(path: &Path, value: &T) -> Result<()> {
    let json = serde_json::to_vec_pretty(value).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(Error::io(&tmp))?;
    fs::rename(&tmp, path).map_err(Error::io(path))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub game_dir: Option<PathBuf>,
    /// The game folder the pilot and user file links were made in. While it differs from
    /// `game_dir`, those links still have to be restored into the new folder.
    pub linked_game_dir: Option<PathBuf>,
    /// The game folder whose compatibility mode notice has been read.
    pub compat_notice_for: Option<PathBuf>,
    /// Folder the mods are read from (`<id>.zip` or `<id>/`). Unset means `AppPaths::store`.
    /// Added after config.json version 1 shipped: an older file without it loads as `None`
    /// through `#[serde(default)]`, which is the previous behaviour, so no version bump.
    pub mods_source: Option<PathBuf>,
    /// Folder the custom pilots are read from. Unset means `AppPaths::pilots`.
    pub pilots_source: Option<PathBuf>,
    /// Folder the `.po` translations and music are read from. Unset means `AppPaths::user_dropbox`.
    /// It became the one folder for both in version 2; version 1 called it `localizations_source`.
    pub user_dropbox_source: Option<PathBuf>,
    /// The ticked mods from before there were profiles. Read once, to make the first profile.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub enabled: BTreeSet<String>,
    /// The version the player chose, by mod id. A mod that is not here uses its highest version.
    /// Added like `mods_source`: a file without it loads as empty.
    pub mod_versions: BTreeMap<String, String>,
    /// The version of each script mod the player chose, by id. Works like `mod_versions`.
    pub script_versions: BTreeMap<String, String>,
    /// Hash of each `override.cfg` entry's scripts as last allowed, by game folder, then entry name.
    pub script_hashes: BTreeMap<PathBuf, BTreeMap<String, String>>,
    /// The `override.cfg` lines that are switched off, by game folder. See `override_cfg`.
    pub scripts_off: BTreeMap<PathBuf, OffLines>,
    /// Window theme. Added like `mods_source`: a file without it loads as `System`.
    pub theme: ThemeChoice,
    /// The mod editor shows and takes fire rates in rounds a minute, not a second.
    pub rpm: bool,
    /// The Mod Editor is hidden until the player unlocks it from the version text in the settings.
    pub mod_editor: bool,
    /// What the window is written in.
    pub language: LanguageChoice,
    /// The answer to whether crash reports and usage statistics are shared. `None`: not asked yet.
    pub telemetry: Option<Sharing>,
}

/// Off has no id, so that turning it off forgets the old one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sharing {
    Off,
    /// A random id, which stands for this copy of the manager and nothing else.
    On {
        id: String,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LanguageChoice {
    /// Follow the operating system.
    #[default]
    System,
    En,
    ZhHans,
    ZhHant,
    Ja,
    Ko,
    Es,
    Ru,
    PtBr,
    El,
    De,
    Fr,
    FrCa,
    Pl,
    Uk,
}

impl LanguageChoice {
    pub fn lang(self) -> Lang {
        match self {
            Self::System => Lang::from_locale(&sys_locale::get_locale().unwrap_or_default()),
            Self::En => Lang::En,
            Self::ZhHans => Lang::ZhHans,
            Self::ZhHant => Lang::ZhHant,
            Self::Ja => Lang::Ja,
            Self::Ko => Lang::Ko,
            Self::Es => Lang::Es,
            Self::Ru => Lang::Ru,
            Self::PtBr => Lang::PtBr,
            Self::El => Lang::El,
            Self::De => Lang::De,
            Self::Fr => Lang::Fr,
            Self::FrCa => Lang::FrCa,
            Self::Pl => Lang::Pl,
            Self::Uk => Lang::Uk,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: Config::VERSION,
            game_dir: None,
            linked_game_dir: None,
            compat_notice_for: None,
            mods_source: None,
            pilots_source: None,
            user_dropbox_source: None,
            enabled: BTreeSet::new(),
            mod_versions: BTreeMap::new(),
            script_versions: BTreeMap::new(),
            script_hashes: BTreeMap::new(),
            scripts_off: BTreeMap::new(),
            theme: ThemeChoice::System,
            rpm: false,
            mod_editor: false,
            language: LanguageChoice::System,
            telemetry: None,
        }
    }
}

impl Versioned for Config {
    const VERSION: u32 = 2;

    /// Version 1 had `localizations_source`, the translations folder alone. It becomes the User
    /// Dropbox folder: a folder already chosen stays the one in use.
    fn migrate(from: u32, mut value: Value) -> Result<Value> {
        if from < 2
            && let Some(old) = value
                .as_object_mut()
                .and_then(|object| object.remove("localizations_source"))
            && !old.is_null()
        {
            value["user_dropbox_source"] = old;
        }
        Ok(value)
    }
}

impl Config {
    /// The folder mods are read from and dropped mods are copied into.
    pub fn store_dir(&self, paths: &AppPaths) -> PathBuf {
        self.mods_source
            .clone()
            .unwrap_or_else(|| paths.store.clone())
    }

    /// The User Dropbox folder: translations and music, read from here and dropped files copied here.
    pub fn user_dropbox_dir(&self, paths: &AppPaths) -> PathBuf {
        self.user_dropbox_source
            .clone()
            .unwrap_or_else(|| paths.user_dropbox.clone())
    }

    pub fn pilots_dir(&self, paths: &AppPaths) -> PathBuf {
        self.pilots_source
            .clone()
            .unwrap_or_else(|| paths.pilots.clone())
    }
}

/// Beside the journals. `custom_pilots` is also a folder of the game, so only one that this file
/// names is known to be the manager's.
pub(crate) const PILOTS_MADE: &str = "pilots_made.txt";

/// Where everything lives, all beside the exe.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config: PathBuf,
    pub profiles: PathBuf,
    pub added: PathBuf,
    pub folders: PathBuf,
    pub pilot_folders: PathBuf,
    pub journal: PathBuf,
    pub store: PathBuf,
    pub pilots: PathBuf,
    pub pilot_journal: PathBuf,
    /// Names the pilots folder the manager made itself. See `PILOTS_MADE`.
    pub pilots_made: PathBuf,
    /// The User Dropbox folder: translations and music.
    pub user_dropbox: PathBuf,
    /// The journal for links in the game's `user-dropbox/`. The file name is the one translations
    /// used before music joined them; it holds both kinds now.
    pub dropbox_journal: PathBuf,
    /// What the mod editor keeps to restore an item file.
    pub edit_backups: PathBuf,
    /// The library of script mods. See `script_mod`.
    pub script_mods: PathBuf,
    /// The journal for the folders and files of script mods beside the game's executable.
    pub script_journal: PathBuf,
    /// What the manager put in `override.cfg`. See `script_mod::live::Blocks`.
    pub script_blocks: PathBuf,
    /// The folder of the player's manual overrides, one file for each game folder.
    pub overrides: PathBuf,
    pub log: PathBuf,
}

impl AppPaths {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            config: dir.join("config.json"),
            profiles: dir.join("profiles.json"),
            added: dir.join("added.json"),
            folders: dir.join("folders.json"),
            pilot_folders: dir.join("pilot_folders.json"),
            journal: dir.join("deployed.json"),
            store: dir.join("store"),
            pilots: dir.join("custom_pilots"),
            pilot_journal: dir.join("deployed_pilots.json"),
            pilots_made: dir.join(PILOTS_MADE),
            user_dropbox: dir.join("user_dropbox"),
            dropbox_journal: dir.join("deployed_localizations.json"),
            script_mods: dir.join("script_mods"),
            script_journal: dir.join("deployed_scripts.json"),
            script_blocks: dir.join("script_blocks.json"),
            overrides: dir.join("overrides"),
            log: dir.join("ndiv_mod_manager.log"),
            edit_backups: dir.join("edit_backups"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_missing_file() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        assert_eq!(load::<Config>(&p).unwrap(), Config::default());
        let mut c = Config::default();
        c.enabled.insert("mk57".into());
        save(&p, &c).unwrap();
        assert_eq!(load::<Config>(&p).unwrap(), c);
        assert!(fs::read_to_string(&p).unwrap().contains("\"version\": 2"));
    }

    #[test]
    fn version_one_localizations_folder_becomes_the_user_dropbox_folder() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(
            &p,
            r#"{"version": 1, "enabled": [], "localizations_source": "D:\\translations"}"#,
        )
        .unwrap();
        let c = load::<Config>(&p).unwrap();
        assert_eq!(
            c.user_dropbox_source,
            Some(PathBuf::from(r"D:\translations"))
        );
        assert_eq!(
            c.user_dropbox_dir(&AppPaths::in_dir(t.path())),
            PathBuf::from(r"D:\translations")
        );

        fs::write(
            &p,
            r#"{"version": 1, "enabled": [], "localizations_source": null}"#,
        )
        .unwrap();
        let c = load::<Config>(&p).unwrap();
        assert_eq!(c.user_dropbox_source, None);
        assert_eq!(
            c.user_dropbox_dir(&AppPaths::in_dir(t.path())),
            t.path().join("user_dropbox")
        );

        let mut c = load::<Config>(&p).unwrap();
        c.user_dropbox_source = Some(PathBuf::from(r"E:\music and more"));
        save(&p, &c).unwrap();
        let written = fs::read_to_string(&p).unwrap();
        assert!(written.contains("\"user_dropbox_source\""));
        assert!(!written.contains("localizations_source"));
        assert_eq!(load::<Config>(&p).unwrap(), c);
    }

    #[test]
    fn mods_source_is_optional_and_defaults_to_the_store() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(&p, r#"{"version": 1, "enabled": ["a"]}"#).unwrap();
        let mut c = load::<Config>(&p).unwrap();
        let paths = AppPaths::in_dir(t.path());
        assert_eq!(c.mods_source, None);
        assert_eq!(c.store_dir(&paths), paths.store);
        c.mods_source = Some(PathBuf::from("elsewhere"));
        save(&p, &c).unwrap();
        assert_eq!(
            load::<Config>(&p).unwrap().store_dir(&paths),
            PathBuf::from("elsewhere")
        );
    }

    #[test]
    fn theme_defaults_to_system_and_roundtrips() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(&p, r#"{"version": 1, "enabled": []}"#).unwrap();
        let mut c = load::<Config>(&p).unwrap();
        assert_eq!(c.theme, ThemeChoice::System);
        c.theme = ThemeChoice::Light;
        save(&p, &c).unwrap();
        assert!(
            fs::read_to_string(&p)
                .unwrap()
                .contains("\"theme\": \"light\"")
        );
        assert_eq!(load::<Config>(&p).unwrap().theme, ThemeChoice::Light);
    }

    #[test]
    fn script_hashes_load_over_the_old_notice_key_and_roundtrip() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(
            &p,
            r#"{"version": 2, "external_install_acknowledged_for": "D:/Games/ndiv"}"#,
        )
        .unwrap();
        let mut c = load::<Config>(&p).unwrap();
        assert!(c.script_hashes.is_empty());
        let hashes = BTreeMap::from([("Name".to_owned(), "abc".to_owned())]);
        c.script_hashes
            .insert(PathBuf::from(r"D:\Games\ndiv"), hashes);
        save(&p, &c).unwrap();
        assert_eq!(load::<Config>(&p).unwrap().script_hashes, c.script_hashes);
    }

    #[test]
    fn rejects_future_version() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(&p, r#"{"version": 99, "enabled": []}"#).unwrap();
        assert!(matches!(
            load::<Config>(&p),
            Err(Error::FutureVersion {
                found: 99,
                supported: 2,
                ..
            })
        ));
    }

    #[test]
    fn truncated_oversized_and_deeply_nested_configs_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");

        fs::write(&p, r#"{"version":1,"enabled":["#).unwrap();
        assert!(matches!(load::<Config>(&p), Err(Error::Json { .. })));

        let deep = format!(
            r#"{{"version":1,"x":{}{}}}"#,
            "[".repeat(1000),
            "]".repeat(1000)
        );
        fs::write(&p, deep).unwrap();
        assert!(matches!(load::<Config>(&p), Err(Error::Json { .. })));

        let big = fs::File::create(&p).unwrap();
        big.set_len(MAX_CONFIG_BYTES + 1).unwrap();
        drop(big);
        assert!(matches!(
            load::<Config>(&p),
            Err(Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_CONFIG_BYTES
        ));
    }

    #[test]
    fn rejects_missing_version_and_tolerates_unknown_fields() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("config.json");
        fs::write(&p, "{}").unwrap();
        assert!(matches!(load::<Config>(&p), Err(Error::BadVersion { .. })));
        fs::write(&p, r#"{"version":1,"enabled":["x"],"extra":1}"#).unwrap();
        assert_eq!(load::<Config>(&p).unwrap().enabled.len(), 1);
    }
}
