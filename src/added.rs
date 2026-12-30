//! added.json: when the manager first saw each mod, pilot, translation and song.
//!
//! The date is kept rather than read from disk each time, because a rebuilt mod is a new file and
//! a pilot switched on moves into a new folder. A removed item keeps its date.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

use crate::config::Versioned;

/// Seconds since the Unix epoch, by mod id and by pilot name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Added {
    pub version: u32,
    pub mods: BTreeMap<String, u64>,
    /// Keyed by lower case name, like the pilot list: Windows folder names ignore case.
    pub pilots: BTreeMap<String, u64>,
    /// Keyed by lower case file name.
    pub localizations: BTreeMap<String, u64>,
    /// Keyed by lower case file name, like `localizations`.
    pub music: BTreeMap<String, u64>,
    /// Keyed by lower case file name, like `localizations`.
    pub decals: BTreeMap<String, u64>,
}

impl Default for Added {
    fn default() -> Self {
        Self {
            version: Added::VERSION,
            mods: BTreeMap::new(),
            pilots: BTreeMap::new(),
            localizations: BTreeMap::new(),
            music: BTreeMap::new(),
            decals: BTreeMap::new(),
        }
    }
}

impl Versioned for Added {
    const VERSION: u32 = 1;
}

/// Records `key` if it is new, dated by when the file or folder at `path` was created, or now if
/// that can't be read. Returns whether anything changed.
pub fn record(map: &mut BTreeMap<String, u64>, key: &str, path: &Path) -> bool {
    if map.contains_key(key) {
        return false;
    }
    let created = std::fs::metadata(path)
        .and_then(|m| m.created())
        .unwrap_or_else(|_| SystemTime::now());
    let secs = created
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    map.insert(key.to_string(), secs);
    true
}

/// `YYYY-MM-DD` in local time.
pub fn date(secs: u64) -> String {
    i64::try_from(secs)
        .ok()
        .and_then(|s| DateTime::from_timestamp(s, 0))
        .map(|t| t.with_timezone(&Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    #[test]
    fn the_first_date_survives_a_rebuilt_file_and_a_restart() {
        let t = tempfile::tempdir().unwrap();
        let file = t.path().join("a.zip");
        let saved = t.path().join("added.json");
        std::fs::write(&file, "one").unwrap();

        let mut added = Added::default();
        assert!(record(&mut added.mods, "a", &file));
        let first = added.mods["a"];
        assert!(first > 0);
        config::save(&saved, &added).unwrap();

        let mut added: Added = config::load(&saved).unwrap();
        added.mods.insert("a".into(), first - 1000);
        std::fs::remove_file(&file).unwrap();
        std::fs::write(&file, "two").unwrap();
        assert!(!record(&mut added.mods, "a", &file));
        assert_eq!(added.mods["a"], first - 1000);
    }

    #[test]
    fn dates_are_year_month_day() {
        // Noon UTC, so that no time zone moves it to another day.
        assert_eq!(date(1_800_014_400), "2027-01-15");
    }
}
