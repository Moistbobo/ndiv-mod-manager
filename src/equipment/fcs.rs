//! Aim profiles for pylon guns, `data/pylon_fcs.json` (0.7.10): how well PINTLE AUTO and an extra
//! arm on AUTO pick and follow targets (`mods/MODDING_KIT/MODDING.txt`, "Pylon FCS profiles").

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use super::{Document, read, short_number};
use crate::patch;
use crate::store::StoreMod;
use crate::text;

pub const FCS_FILE: &str = "data/pylon_fcs.json";
/// The game's own profile. Every other one takes its value for what it leaves out.
pub const STANDARD_PROFILE: &str = "standard";
pub const PROFILE_ID_CHARS: usize = 40;
const PROFILES: &str = "profiles";

/// One number of a profile.
#[derive(Debug)]
pub struct FcsSpec {
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub decimals: u8,
    /// Written after the number.
    pub unit: &'static str,
    pub default: f64,
    /// Used where the kit's reference states none.
    pub range: (f64, f64),
}

macro_rules! specs {
    ($($key:literal $label:ident $help:ident $dec:literal $unit:literal $default:literal $min:literal $max:literal;)*) => {
        [$(FcsSpec {
            key: $key,
            label: text::$label,
            help: text::$help,
            decimals: $dec,
            unit: $unit,
            default: $default,
            range: ($min, $max),
        }),*]
    };
}

/// How the gun finds and follows a target.
pub const AIMING: [FcsSpec; 8] = specs! {
    "scan_s" fcs_scan fcs_scan_help 2 " s" 0.25 0.1 2.0;
    "los_tries" fcs_los fcs_los_help 0 "" 6.0 1.0 12.0;
    "slew_deg_s" fcs_slew fcs_slew_help 0 "°/s" 120.0 20.0 300.0;
    "fire_deg" fcs_fire fcs_fire_help 1 "°" 8.0 0.5 30.0;
    "settle_s" fcs_settle fcs_settle_help 2 " s" 0.0 0.0 3.0;
    "spread" fcs_spread fcs_spread_help 4 "" 0.004 0.001 0.05;
    "grace_s" fcs_grace fcs_grace_help 2 " s" 0.6 0.0 5.0;
    "keep" fcs_keep fcs_keep_help 2 "×" 1.5 1.0 5.0;
};

/// Which target it takes.
pub const CHOOSING: [FcsSpec; 8] = specs! {
    "split" fcs_split fcs_split_help 2 "" 0.5 0.0 1.0;
    "flank_deg" fcs_flank fcs_flank_help 0 "°" 60.0 0.0 180.0;
    "close_m" fcs_close fcs_close_help 0 " m" 200.0 0.0 1000.0;
    "close_bonus" fcs_close_bonus fcs_close_bonus_help 0 "" 30.0 0.0 500.0;
    "charge_bonus" fcs_charge fcs_charge_help 0 "" 100.0 0.0 500.0;
    "ahead" fcs_ahead fcs_ahead_help 2 "" 0.5 0.0 1.0;
    "ahead_from_kmh" fcs_ahead_from fcs_ahead_from_help 0 " km/h" 72.0 0.0 1000.0;
    "ahead_full_kmh" fcs_ahead_full fcs_ahead_full_help 0 " km/h" 360.0 1.0 1000.0;
};

/// A BETA class with the standard profile's numbers for it.
#[derive(Debug)]
pub struct ClassSpec {
    pub class: &'static str,
    pub label: fn() -> &'static str,
    pub score: f64,
    pub range: f64,
}

pub const CLASSES: [ClassSpec; 9] = [
    ClassSpec {
        class: "laser",
        label: text::class_laser,
        score: 100.0,
        range: 1500.0,
    },
    ClassSpec {
        class: "heavy_laser",
        label: text::class_heavy_laser,
        score: 95.0,
        range: 1200.0,
    },
    ClassSpec {
        class: "reaver",
        label: text::class_reaver,
        score: 80.0,
        range: 700.0,
    },
    ClassSpec {
        class: "grappler",
        label: text::class_grappler,
        score: 60.0,
        range: 700.0,
    },
    ClassSpec {
        class: "big",
        label: text::class_big,
        score: 45.0,
        range: 700.0,
    },
    ClassSpec {
        class: "fort",
        label: text::class_fort,
        score: 40.0,
        range: 600.0,
    },
    ClassSpec {
        class: "tank",
        label: text::class_tank,
        score: 30.0,
        range: 600.0,
    },
    ClassSpec {
        class: "destroyer",
        label: text::class_destroyer,
        score: 20.0,
        range: 700.0,
    },
    ClassSpec {
        class: "warrior",
        label: text::class_soldier,
        score: 8.0,
        range: 300.0,
    },
];

/// The two numbers a profile has for each class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassValue {
    Score,
    Range,
}

impl ClassValue {
    pub const ALL: [ClassValue; 2] = [ClassValue::Score, ClassValue::Range];

    pub fn key(self) -> &'static str {
        match self {
            ClassValue::Score => "score",
            ClassValue::Range => "range",
        }
    }

    /// The kit's range, used where its reference states none.
    pub fn kit_range(self) -> (f64, f64) {
        match self {
            ClassValue::Score => (0.0, 1000.0),
            ClassValue::Range => (0.0, 3000.0),
        }
    }
}

/// Why a name can't be a new profile's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdProblem {
    Empty,
    TooLong,
    /// The game reads it as a note.
    Note,
    Taken,
}

fn is_note(id: &str) -> bool {
    id == "about" || id.starts_with('_')
}

impl Document {
    /// The file's own profiles, without the standard one and the notes.
    pub fn profile_ids(&self) -> Vec<String> {
        let profiles = self.values.get(PROFILES).and_then(Value::as_object);
        profiles
            .into_iter()
            .flat_map(Map::iter)
            .filter(|(id, profile)| {
                profile.is_object() && !is_note(id) && id.as_str() != STANDARD_PROFILE
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn add_profile(&mut self, id: &str) -> Result<(), IdProblem> {
        if id.is_empty() {
            return Err(IdProblem::Empty);
        }
        if id.chars().count() > PROFILE_ID_CHARS {
            return Err(IdProblem::TooLong);
        }
        if is_note(id) {
            return Err(IdProblem::Note);
        }
        let taken = self.values.get(PROFILES).and_then(|p| p.get(id)).is_some();
        if taken || id == STANDARD_PROFILE {
            return Err(IdProblem::Taken);
        }
        self.set(&[PROFILES, id], Some(Value::Object(Map::new())));
        Ok(())
    }

    pub fn remove_profile(&mut self, id: &str) {
        self.set(&[PROFILES, id], None);
    }

    /// Whether the file has a value of its own at `path` in the profile.
    pub fn profile_is_set(&self, id: &str, path: &[&str]) -> bool {
        self.is_set(&profile_path(id, path))
    }

    /// What the game uses at `path`: the profile's value, else the standard profile's in this
    /// file, else the game's own. `None` is never, as a class that isn't fired on.
    pub fn profile_value(&self, id: &str, path: &[&str]) -> Option<f64> {
        let at = |id| super::lookup(&self.values, &profile_path(id, path));
        match at(id).or_else(|| at(STANDARD_PROFILE)) {
            Some(Value::Null) => None,
            found => found.and_then(Value::as_f64).or_else(|| game_default(path)),
        }
    }

    pub fn set_profile_value(&mut self, id: &str, path: &[&str], value: f64, decimals: u8) {
        let value = short_number(value, decimals);
        self.set(&profile_path(id, path), Some(value));
    }

    pub fn reset_profile_value(&mut self, id: &str, path: &[&str]) {
        let added = id != STANDARD_PROFILE && self.profile_ids().iter().any(|own| own == id);
        self.reset(&profile_path(id, path));
        // Taking out its last key takes out the profile too.
        if added && !self.profile_ids().iter().any(|own| own == id) {
            self.set(&[PROFILES, id], Some(Value::Object(Map::new())));
        }
    }
}

fn profile_path<'a>(id: &'a str, path: &[&'a str]) -> Vec<&'a str> {
    [PROFILES, id]
        .into_iter()
        .chain(path.iter().copied())
        .collect()
}

fn game_default(path: &[&str]) -> Option<f64> {
    match path {
        [key] => AIMING
            .iter()
            .chain(&CHOOSING)
            .find(|spec| spec.key == *key)
            .map(|spec| spec.default),
        [value, class] => {
            let class = CLASSES.iter().find(|spec| spec.class == *class)?;
            Some(if *value == ClassValue::Score.key() {
                class.score
            } else {
                class.range
            })
        }
        _ => None,
    }
}

/// The profiles the mod's `data/pylon_fcs.json` or its patch of it adds. A file that can't be
/// read adds none.
pub fn fcs_profiles(m: &StoreMod) -> BTreeSet<String> {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    files
        .iter()
        .filter(|rel| patch::target(&m.manifest.id, rel).unwrap_or(rel) == FCS_FILE)
        .filter_map(|rel| Document::parse(&read(m, rel).ok()?).ok())
        .flat_map(|doc| doc.profile_ids())
        .collect()
}
