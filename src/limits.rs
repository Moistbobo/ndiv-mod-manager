//! The ranges and defaults of a mod's guns, shields and machines, read from the modding kit in the game
//! folder, so that the kit is the only place they are written down. The README (section 4d) gives
//! all of them; from 0.7.10, what `mod_reference.json` states replaces the README's.
//!
//! Up to 0.7.6 the README names the game's sounds itself. From 0.7.7 they are listed in
//! `reference/gun_sounds.txt` beside it, and section 4f says how large a sound may be.

use crate::bounded;
use crate::reference::MAX_REFERENCE_BYTES;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::Path;

use serde_json::Value;

use crate::equipment::{
    AIMING, ArmKey, CHOOSING, COCKPIT_OFFSET_RANGE, COCKPIT_VOICES, ClassValue, MODES,
    MOUNT_OFFSET_RANGE, MOUNT_ROT_RANGE, MUZZLE2, NOZZLE, NozzleSpec, STATS, STYLES, machine_specs,
};
use crate::game;
use crate::projectile;
use crate::reference::{KeyRef, Reference};

const GUN_FILE: &str = "data/equipment/guns/<id>.json";
const SHIELD_FILE: &str = "data/equipment/shields/<id>.json";
const RACK_FILE: &str = "data/equipment/racks/<id>.json";
const MACHINE_FILE: &str = "data/tsf_stats/<id>.json";
const CUSTOM_FILE: &str = "tsf/<id>/tsf.json";
const PROFILES_FILE: &str = "data/pylon_fcs.json";

/// One row of the kit's table of a gun's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StatLimit {
    pub min: f64,
    pub max: f64,
    /// The game's own value for a one-handed gun.
    pub one_hand: f64,
    /// And for a two-handed one.
    pub two_hand: f64,
}

impl StatLimit {
    pub fn default_for(&self, two_hand: bool) -> f64 {
        if two_hand {
            self.two_hand
        } else {
            self.one_hand
        }
    }
}

/// What `mod_reference.json` says of one key of a gun's "projectile" or "lock", of a rack or of a
/// machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileLimit {
    /// An end it leaves out is open.
    pub range: Option<RangeInclusive<f64>>,
    pub default: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    stats: BTreeMap<&'static str, StatLimit>,
    projectile: BTreeMap<&'static str, ProjectileLimit>,
    machine: BTreeMap<&'static str, ProjectileLimit>,
    /// Pellets times rate.
    pub projectiles_per_second: f64,
    pub plates: RangeInclusive<i64>,
    /// The charges of a shield whose file has no `plates`.
    pub plates_default: i64,
    pub block_lift: Option<RangeInclusive<f64>>,
    /// Where a point of a gun may be, on each axis.
    pub point: Option<RangeInclusive<f64>>,
    /// Where a rack's missiles may leave from, on each axis.
    pub muzzle: Option<RangeInclusive<f64>>,
    pub pylon_offset: Option<RangeInclusive<f64>>,
    pub pylon_rot: Option<RangeInclusive<f64>>,
    pub pylon_scale: Option<RangeInclusive<f64>>,
    pub mount_offset: Option<RangeInclusive<f64>>,
    pub mount_rot: Option<RangeInclusive<f64>>,
    nozzle: BTreeMap<&'static str, RangeInclusive<f64>>,
    arm: BTreeMap<&'static str, RangeInclusive<f64>>,
    /// By a number's key, or `score` or `range` for the BETA classes.
    fcs: BTreeMap<&'static str, RangeInclusive<f64>>,
    /// How far a custom TSF's cockpit block may move, on each axis.
    pub cockpit_offset: RangeInclusive<f64>,
    pub cockpit_voices: Vec<String>,
    /// The fire selector's positions.
    pub modes: Vec<String>,
    /// The game's own positions for a one-handed gun.
    pub default_modes: Vec<String>,
    pub styles: Vec<String>,
    pub name_chars: usize,
    pub scope_levels: usize,
    pub scope: RangeInclusive<f64>,
    /// The game's own sounds, by name.
    pub sounds: Vec<String>,
    pub sound_megabytes: u64,
}

impl Limits {
    /// The limits of the kit in `game_dir`; `None` when its README gives none.
    pub fn for_game(game_dir: &Path) -> Option<Self> {
        let mut limits = Self::load(&game::modding_kit_readme(game_dir))?;
        if let Some(reference) = Reference::load(&game::modding_kit_reference(game_dir)) {
            limits.apply(&reference);
        }
        Some(limits)
    }

    /// Replaces each value that `reference` states; the rest stay.
    pub fn apply(&mut self, reference: &Reference) {
        for (key, stat) in &mut self.stats {
            let Some(said) = reference.key(GUN_FILE, &format!("stats.{key}")) else {
                continue;
            };
            let range = replaced(said, &(stat.min..=stat.max));
            (stat.min, stat.max) = range.into_inner();
            if let Some(default) = said.default.as_ref().and_then(Value::as_f64) {
                if stat.one_hand == stat.two_hand {
                    stat.two_hand = default;
                }
                stat.one_hand = default;
            }
        }
        let gun = projectile::FIELDS
            .iter()
            .chain(projectile::LOCK_FIELDS)
            .chain(projectile::HANGAR_FIELDS);
        let gun = gun.map(|spec| (spec, GUN_FILE));
        let rack = projectile::RACK_FIELDS.iter().map(|spec| (spec, RACK_FILE));
        for (spec, file) in gun.chain(rack) {
            if let Some(said) = reference.key(file, &spec.path().join(".")) {
                let limit = ProjectileLimit {
                    range: stated(said),
                    default: said.default.clone(),
                };
                self.projectile.insert(spec.key, limit);
            }
        }
        if let Some(said) = reference.key(RACK_FILE, "muzzle") {
            self.muzzle = stated(said).or(self.muzzle.take());
        }
        for spec in machine_specs() {
            if let Some(said) = reference.key(MACHINE_FILE, spec.key) {
                let limit = ProjectileLimit {
                    range: stated(said),
                    default: said.default.clone(),
                };
                self.machine.insert(spec.key, limit);
            }
        }
        for spec in NOZZLE {
            // Both units have the same limits.
            let key = format!("nozzle.<side>.{}", spec.key);
            if let Some(said) = reference.key(CUSTOM_FILE, &key) {
                let fallback = spec.range.0..=spec.range.1;
                self.nozzle.insert(spec.key, replaced(said, &fallback));
            }
        }
        for key in ArmKey::ALL {
            if let Some(said) = reference.key(MACHINE_FILE, &format!("aux_pylons[].{}", key.key()))
            {
                self.arm.insert(key.key(), replaced(said, &key.kit_range()));
            }
        }
        for spec in AIMING.iter().chain(&CHOOSING) {
            let key = format!("profiles.<id>.{}", spec.key);
            if let Some(said) = reference.key(PROFILES_FILE, &key) {
                let fallback = spec.range.0..=spec.range.1;
                self.fcs.insert(spec.key, replaced(said, &fallback));
            }
        }
        for value in ClassValue::ALL {
            let key = format!("profiles.<id>.{}.<kind>", value.key());
            if let Some(said) = reference.key(PROFILES_FILE, &key) {
                let (min, max) = value.kit_range();
                self.fcs.insert(value.key(), replaced(said, &(min..=max)));
            }
        }
        if let Some(said) = reference.key(CUSTOM_FILE, "cockpit_offset") {
            self.cockpit_offset = replaced(said, &self.cockpit_offset);
        }
        if let Some(said) = reference.key(CUSTOM_FILE, "cockpit_voice")
            && let Some(voices) = words(&said.choices)
        {
            self.cockpit_voices = voices;
        }
        if let Some(said) = reference.key(SHIELD_FILE, "plates") {
            let readme = *self.plates.start() as f64..=*self.plates.end() as f64;
            let (min, max) = replaced(said, &readme).into_inner();
            self.plates = min as i64..=max as i64;
            if let Some(default) = said.default.as_ref().and_then(Value::as_i64) {
                self.plates_default = default;
            }
        }
        if let Some(said) = reference.key(GUN_FILE, "scope") {
            self.scope = replaced(said, &self.scope);
        }
        if let Some(said) = reference.key(SHIELD_FILE, "block_lift") {
            self.block_lift = stated(said).or(self.block_lift.take());
        }
        if let Some(said) = reference.key(GUN_FILE, &format!("points.{MUZZLE2}")) {
            self.point = stated(said).or(self.point.take());
        }
        for (range, key) in [
            (&mut self.pylon_offset, "pylon.offset"),
            (&mut self.pylon_rot, "pylon.rot"),
            (&mut self.pylon_scale, "pylon.scale"),
        ] {
            if let Some(said) = reference.key(GUN_FILE, key) {
                *range = stated(said).or(range.take());
            }
        }
        for (range, key) in [
            (&mut self.mount_offset, "pauldron_mounts[].offset"),
            (&mut self.mount_rot, "pauldron_mounts[].rot"),
        ] {
            if let Some(said) = reference.key(MACHINE_FILE, key) {
                *range = stated(said).or(range.take());
            }
        }
        if let Some(said) = reference.key(GUN_FILE, "modes") {
            if let Some(modes) = words(&said.choices) {
                self.modes = modes;
            }
            let default = said.default.as_ref().and_then(Value::as_array);
            if let Some(modes) = default.and_then(|list| words(list)) {
                self.default_modes = modes;
            }
        }
        if let Some(styles) = reference
            .key(SHIELD_FILE, "style")
            .and_then(|said| words(&said.choices))
        {
            self.styles = styles;
        }
    }

    /// `None` when the file isn't there or doesn't say all of it in the words known here.
    pub fn load(readme: &Path) -> Option<Self> {
        let read = |path: &Path| {
            let bytes = bounded::read_file(path, MAX_REFERENCE_BYTES).ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        };
        let gun_sounds = read(&readme.with_file_name("reference").join("gun_sounds.txt"));
        Self::parse(&read(readme)?, gun_sounds.as_deref())
    }

    pub fn parse(readme: &str, gun_sounds: Option<&str>) -> Option<Self> {
        let table = &readme[readme.find("A gun's numbers (\"stats\"). ")?..];
        let stats = STATS
            .iter()
            .map(|spec| Some((spec.key, row(table, spec.key)?)))
            .collect::<Option<_>>()?;
        let (low, high) = after(readme, "charges (")?.split_once('-')?;
        let (levels, scope) =
            before(readme, " zoom levels, ").zip(after(readme, " zoom levels, "))?;
        let (from, to) = scope.split_once(" to ")?;
        let sounds = match after(readme, "by name: ") {
            Some(list) => listed_names(list),
            None => file_names(gun_sounds?),
        };
        if sounds.is_empty() {
            return None;
        }
        let megabytes = after(readme, ".mp3, up to ").or_else(|| after(readme, ".mp3 up to "))?;
        Some(Self {
            stats,
            projectile: BTreeMap::new(),
            machine: BTreeMap::new(),
            projectiles_per_second: number(after(readme, "Pellets x rate can't be more than ")?)?,
            plates: number(low)?..=number(high)?,
            plates_default: 0,
            block_lift: None,
            point: None,
            muzzle: None,
            pylon_offset: None,
            pylon_rot: None,
            pylon_scale: None,
            mount_offset: None,
            mount_rot: None,
            nozzle: BTreeMap::new(),
            arm: BTreeMap::new(),
            fcs: BTreeMap::new(),
            cockpit_offset: COCKPIT_OFFSET_RANGE,
            cockpit_voices: COCKPIT_VOICES.map(str::to_owned).to_vec(),
            modes: MODES.map(str::to_owned).to_vec(),
            default_modes: MODES.map(str::to_owned).to_vec(),
            styles: STYLES.map(str::to_owned).to_vec(),
            name_chars: number(before(readme, " characters at most")?)?,
            scope_levels: number(levels.rsplit(" to ").next()?)?,
            scope: number(from)?..=number(to)?,
            sounds,
            sound_megabytes: number(megabytes)?,
        })
    }

    /// The range and defaults of a gun's stat. Every key of `STATS` has one.
    pub fn stat(&self, key: &str) -> StatLimit {
        self.stats[key]
    }

    /// `None` without a `mod_reference.json` that has the key.
    pub fn projectile(&self, key: &str) -> Option<&ProjectileLimit> {
        self.projectile.get(key)
    }

    /// The range of a key of `NOZZLE`, if the kit's reference has it.
    pub fn nozzle(&self, key: &str) -> Option<&RangeInclusive<f64>> {
        self.nozzle.get(key)
    }

    /// The range of an arm's number, if the kit's reference has it.
    pub fn arm(&self, key: ArmKey) -> Option<&RangeInclusive<f64>> {
        self.arm.get(key.key())
    }

    /// The voices a cockpit can speak with.
    pub fn cockpit_voices(limits: Option<&Self>) -> Vec<String> {
        limits.map_or_else(
            || COCKPIT_VOICES.map(str::to_owned).to_vec(),
            |l| l.cockpit_voices.clone(),
        )
    }

    /// The range of a number of an aim profile, or of `score` or `range`, if the kit's reference
    /// has it.
    pub fn fcs(&self, key: &str) -> Option<&RangeInclusive<f64>> {
        self.fcs.get(key)
    }

    /// Where a point of a gun may be, on each axis.
    pub fn point_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits.and_then(|l| l.point.clone()).unwrap_or(-50.0..=50.0)
    }

    /// Where a gun may sit on the pylon, on each axis.
    pub fn pylon_offset_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.pylon_offset.clone())
            .unwrap_or(-50.0..=50.0)
    }

    /// How a gun may be turned on the pylon, in degrees.
    pub fn pylon_rot_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.pylon_rot.clone())
            .unwrap_or(-360.0..=360.0)
    }

    /// How large a gun may be drawn on the pylon.
    pub fn pylon_scale_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.pylon_scale.clone())
            .unwrap_or(0.1..=5.0)
    }

    /// Where a rack's missiles can leave from, on each axis.
    pub fn muzzle_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.muzzle.clone())
            .unwrap_or(-50.0..=50.0)
    }

    /// Where a rack mount can be from the pauldron's pivot, on each axis.
    pub fn mount_offset_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.mount_offset.clone())
            .unwrap_or(MOUNT_OFFSET_RANGE)
    }

    /// How a rack mount can be turned, in degrees.
    pub fn mount_rot_range(limits: Option<&Self>) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.mount_rot.clone())
            .unwrap_or(MOUNT_ROT_RANGE)
    }

    /// The range of an arm's number.
    pub fn arm_range(limits: Option<&Self>, key: ArmKey) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.arm(key).cloned())
            .unwrap_or_else(|| key.kit_range())
    }

    /// The range of a number of an exhaust's unit.
    pub fn nozzle_range(limits: Option<&Self>, spec: &NozzleSpec) -> RangeInclusive<f64> {
        limits
            .and_then(|l| l.nozzle(spec.key))
            .cloned()
            .unwrap_or(spec.range.0..=spec.range.1)
    }

    /// The range of a number of an aim profile, or of `score` or `range`, given the kit's.
    pub fn fcs_range(limits: Option<&Self>, key: &str, kit: (f64, f64)) -> RangeInclusive<f64> {
        let stated = limits.and_then(|l| l.fcs(key).cloned());
        stated.unwrap_or(kit.0..=kit.1)
    }

    /// The range of a machine's number; `None` without one with both ends.
    pub fn machine_range(limits: Option<&Self>, key: &str) -> Option<RangeInclusive<f64>> {
        limits
            .and_then(|l| l.machine(key)?.range.clone())
            .filter(|r| *r.start() > f64::MIN && *r.end() < f64::MAX)
    }

    /// `None` without a `mod_reference.json` that has the key, such as `armour.torso`.
    pub fn machine(&self, key: &str) -> Option<&ProjectileLimit> {
        self.machine.get(key)
    }
}

/// `current` with the ends that `said` states, or as it was if those would cross: clamping to a
/// crossed range panics.
fn replaced(said: &KeyRef, current: &RangeInclusive<f64>) -> RangeInclusive<f64> {
    let min = said.min.unwrap_or(*current.start());
    let max = said.max.unwrap_or(*current.end());
    if min <= max {
        min..=max
    } else {
        current.clone()
    }
}

/// The range `said` states by itself; an end it leaves out is open.
fn stated(said: &KeyRef) -> Option<RangeInclusive<f64>> {
    if said.min.is_none() && said.max.is_none() {
        return None;
    }
    let min = said.min.unwrap_or(f64::MIN);
    let max = said.max.unwrap_or(f64::MAX);
    (min <= max).then_some(min..=max)
}

/// `None` unless `list` is one or more words.
fn words(list: &[Value]) -> Option<Vec<String>> {
    let words: Option<Vec<String>> = list.iter().map(|v| v.as_str().map(str::to_owned)).collect();
    words.filter(|w| !w.is_empty())
}

/// `key  min - max  one hand  two hands`, the first such line.
fn row(table: &str, key: &str) -> Option<StatLimit> {
    table.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        if words.next()? != key {
            return None;
        }
        let min = words.next()?.parse().ok()?;
        if words.next()? != "-" {
            return None;
        }
        let max = words.next()?.parse().ok()?;
        let one_hand = words.next()?.parse().ok()?;
        let two_hand = words.next()?.parse().ok()?;
        (min <= max).then_some(StatLimit {
            min,
            max,
            one_hand,
            two_hand,
        })
    })
}

/// The names in a `bang, boom ...` list.
fn listed_names(list: &str) -> Vec<String> {
    let list = list.split("...").next().unwrap_or(list);
    list.split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The names of the sound files that start a line of `gun_sounds.txt`, once each and without the
/// number and the ending: `ac57_1.wav` is `ac57`.
fn file_names(gun_sounds: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in gun_sounds.lines() {
        let Some((stem, ending)) = line
            .split_whitespace()
            .next()
            .and_then(|file| file.rsplit_once('.'))
        else {
            continue;
        };
        if !matches!(ending, "wav" | "ogg" | "mp3") {
            continue;
        }
        let name = match stem.rsplit_once('_') {
            Some((name, n)) if n.parse::<u32>().is_ok() => name,
            _ => stem,
        };
        if !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// The rest of the line that follows `words`.
fn after<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.split_once(words)?.1.lines().next()
}

/// The start of the line that leads up to `words`.
fn before<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.split_once(words)?.0.lines().next_back()
}

/// The number `text` starts with, or else the one it ends with.
fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    let digit = |c: char| c.is_ascii_digit() || c == '.';
    let text = text.trim();
    let start: String = text.chars().take_while(|c| digit(*c)).collect();
    let found = if start.is_empty() {
        let from = text.trim_end_matches(digit).len();
        text[from..].to_owned()
    } else {
        start
    };
    found.trim_end_matches('.').parse().ok()
}
