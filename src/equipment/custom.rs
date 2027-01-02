//! A custom TSF's `tsf/<folder>/tsf.json` (`mods/MODDING_KIT/MODDING.txt`, "Custom TSFs"): where
//! its exhaust plumes sit, its cockpit settings, and the stat blocks it inherits.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use glam::{Quat, Vec3};
use serde_json::{Map, Value};

use super::{Document, POINT_DECIMALS, Side, lookup, point_value, read, short_number, three};
use crate::game;
use crate::store::StoreMod;
use crate::text;

pub const CUSTOM_BASES: [&str; 3] = ["f4", "f15", "t94"];
/// The first is the game's own when a file names none.
pub const COCKPIT_VOICES: [&str; 5] = ["japanese", "american", "russian", "german", "chinese"];
pub const COCKPIT_OFFSET_RANGE: RangeInclusive<f64> = -10.0..=10.0;

const STAT_BLOCKS: [&str; 3] = ["flight", "armour", "move"];
const NOZZLE_KEY: &str = "nozzle";
const COCKPIT: &str = "cockpit";
const COCKPIT_OFFSET: &str = "cockpit_offset";
const COCKPIT_VOICE: &str = "cockpit_voice";
const HIDE: &str = "hide";

/// The folder of `rel` when it is exactly `tsf/<folder>/tsf.json`.
pub fn custom_tsf(rel: &str) -> Option<&str> {
    let folder = rel.strip_prefix("tsf/")?.strip_suffix("/tsf.json")?;
    (!folder.is_empty() && !folder.contains('/')).then_some(folder)
}

/// The `res://` path of the model a custom TSF's "model" names. The game takes the file name
/// only, from beside the `tsf.json`.
pub fn custom_model_path(folder: &str, model: &str) -> String {
    let name = model.rsplit(['/', '\\']).next().unwrap_or_default();
    if name.is_empty() {
        format!("res://tsf/{folder}/{folder}.glb")
    } else {
        format!("res://tsf/{folder}/{name}")
    }
}

/// The built-in machine a custom TSF stands on. `None` for a word the game skips the machine for.
pub fn custom_base(doc: &Document) -> Option<&'static str> {
    let word = match doc.values.get("base") {
        None => CUSTOM_BASES[0],
        Some(base) => base.as_str()?,
    };
    CUSTOM_BASES.into_iter().find(|known| *known == word)
}

/// The stat blocks a custom TSF has where its `tsf.json` has none: the base machine's kit file,
/// with each block that the mod's own `data/tsf_stats/<folder>.json` has in its place.
pub fn inherited_stats(
    m: &StoreMod,
    folder: &str,
    base: Option<&str>,
    game_files: &BTreeMap<String, Arc<Map<String, Value>>>,
) -> Map<String, Value> {
    let kit = base.and_then(|base| game_files.get(&format!("data/tsf_stats/{base}.json")));
    let own = read(m, &format!("data/tsf_stats/{folder}.json"))
        .ok()
        .and_then(|bytes| Document::parse(&bytes).ok());
    STAT_BLOCKS
        .iter()
        .filter_map(|&block| {
            let found = own
                .as_ref()
                .and_then(|doc| doc.values.get(block))
                .filter(|block| block.is_object())
                .or_else(|| kit?.get(block))?;
            Some((block.to_owned(), found.clone()))
        })
        .collect()
}

/// Which way a unit's plume points, in the model's frame (+X right, +Z back). `base` is the right
/// unit's, which the left mirrors; up pitch and outward yaw are positive.
pub fn nozzle_direction(base: Vec3, pitch: f64, yaw: f64, side: Side) -> Vec3 {
    let base = unit_base(base, side);
    let tipped = Quat::from_axis_angle(tip_axis(base), (pitch as f32).to_radians()) * base;
    Quat::from_axis_angle(yaw_axis(side), (yaw as f32).to_radians()) * tipped
}

/// What raising the pitch and the yaw turns the plume of `nozzle_direction` about, by the
/// right-hand rule.
pub fn nozzle_turn_axes(base: Vec3, yaw: f64, side: Side) -> [Vec3; 2] {
    let out = yaw_axis(side);
    let turn = Quat::from_axis_angle(out, (yaw as f32).to_radians());
    [turn * tip_axis(unit_base(base, side)), out]
}

fn unit_base(right: Vec3, side: Side) -> Vec3 {
    let x = match side {
        Side::Left => -right.x,
        Side::Right => right.x,
    };
    Vec3::new(x, right.y, right.z).normalize_or(Vec3::Z)
}

/// The axis that tips the plume up.
fn tip_axis(base: Vec3) -> Vec3 {
    let flat = Vec3::new(base.x, 0.0, base.z).normalize_or(Vec3::Z);
    flat.cross(Vec3::Y)
}

/// The axis that turns the plume outward.
fn yaw_axis(side: Side) -> Vec3 {
    match side {
        Side::Left => Vec3::NEG_Y,
        Side::Right => Vec3::Y,
    }
}

/// One number of a unit under "nozzle".
#[derive(Debug)]
pub struct NozzleSpec {
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub decimals: u8,
    pub default: f64,
    /// Used where the kit's reference states none.
    pub range: (f64, f64),
    pub unit: &'static str,
    /// The first game version that reads it.
    pub since: &'static str,
}

macro_rules! nozzle {
    ($($key:literal $label:ident $help:ident $dec:literal $default:literal $min:literal $max:literal $unit:literal $since:ident;)*) => {
        &[$(NozzleSpec {
            key: $key,
            label: text::$label,
            help: text::$help,
            decimals: $dec,
            default: $default,
            range: ($min, $max),
            unit: $unit,
            since: game::$since,
        }),*]
    };
}

pub const NOZZLE: &[NozzleSpec] = nozzle! {
    "x" nozzle_x nozzle_x_help 2 0.0 -3.0 3.0 " m" NOZZLE_SINCE;
    "y" nozzle_y nozzle_y_help 2 0.0 -3.0 3.0 " m" NOZZLE_SINCE;
    "z" nozzle_z nozzle_z_help 2 0.0 -3.0 3.0 " m" NOZZLE_SINCE;
    "pitch" nozzle_pitch nozzle_pitch_help 1 0.0 -60.0 60.0 "°" NOZZLE_SINCE;
    "yaw" nozzle_yaw nozzle_yaw_help 1 0.0 -60.0 60.0 "°" NOZZLE_SINCE;
    "size" nozzle_size nozzle_size_help 2 1.0 0.4 2.5 "×" NOZZLE_SINCE;
    "roll" nozzle_roll nozzle_roll_help 1 0.0 -90.0 90.0 "°" NOZZLE_SHAPE_SINCE;
    "width" nozzle_width nozzle_width_help 2 1.0 0.2 4.0 "×" NOZZLE_SHAPE_SINCE;
    "thickness" nozzle_thickness nozzle_thickness_help 2 1.0 0.2 4.0 "×" NOZZLE_SHAPE_SINCE;
};

fn unit_key(side: Side) -> &'static str {
    match side {
        Side::Left => "l",
        Side::Right => "r",
    }
}

/// Written into a unit that would else be empty, which the game reads as the other's mirror.
fn keep_unit(unit: &mut Map<String, Value>) {
    if unit.is_empty() {
        unit.insert("x".to_owned(), 0.into());
    }
}

impl Document {
    /// The stat blocks a custom TSF inherits.
    pub fn inherit(&mut self, blocks: Option<Arc<Map<String, Value>>>) {
        self.inherited = blocks;
    }

    pub fn inherited(&self) -> Option<&Arc<Map<String, Value>>> {
        self.inherited.as_ref()
    }

    fn unit(&self, side: Side) -> Option<&Map<String, Value>> {
        let unit = lookup(&self.values, &[NOZZLE_KEY, unit_key(side)])?;
        unit.as_object().filter(|unit| !unit.is_empty())
    }

    /// Whether one unit's numbers, mirrored, are the other's too.
    pub fn nozzle_mirrored(&self) -> bool {
        !Side::ALL.iter().all(|&side| self.unit(side).is_some())
    }

    /// The unit whose numbers `side` uses, and that an edit of `side` changes.
    fn nozzle_source(&self, side: Side) -> Side {
        if !self.nozzle_mirrored() {
            side
        } else if self.unit(Side::Right).is_none() && self.unit(Side::Left).is_some() {
            Side::Left
        } else {
            Side::Right
        }
    }

    /// `None` when the file leaves it to the game.
    pub fn nozzle(&self, side: Side, spec: &NozzleSpec) -> Option<f64> {
        self.unit(self.nozzle_source(side))?.get(spec.key)?.as_f64()
    }

    pub fn set_nozzle(&mut self, side: Side, spec: &NozzleSpec, value: f64) {
        let unit = unit_key(self.nozzle_source(side));
        let written = short_number(value, spec.decimals);
        self.set(&[NOZZLE_KEY, unit, spec.key], Some(written));
    }

    pub fn reset_nozzle(&mut self, side: Side, spec: &NozzleSpec) {
        let mirrored = self.nozzle_mirrored();
        let unit = unit_key(self.nozzle_source(side));
        self.set(&[NOZZLE_KEY, unit, spec.key], None);
        if !mirrored && lookup(&self.values, &[NOZZLE_KEY, unit]).is_none() {
            self.set(&[NOZZLE_KEY, unit, "x"], Some(0.into()));
        }
    }

    /// Whether Reset would change anything: a lone zero that keeps a unit apart counts as unset.
    pub fn nozzle_is_set(&self, side: Side, spec: &NozzleSpec) -> bool {
        let Some(unit) = self.unit(self.nozzle_source(side)) else {
            return false;
        };
        let holds_the_unit = !self.nozzle_mirrored()
            && unit.len() == 1
            && spec.key == "x"
            && unit.get("x").and_then(Value::as_f64) == Some(0.0);
        unit.contains_key(spec.key) && !holds_the_unit
    }

    /// On keeps `side`'s unit and removes the other. Off gives each unit the numbers shown.
    pub fn set_nozzle_mirrored(&mut self, side: Side, mirrored: bool) {
        if mirrored == self.nozzle_mirrored() {
            return;
        }
        if mirrored {
            self.set(&[NOZZLE_KEY, unit_key(side.other())], None);
            return;
        }
        let mut shown = self
            .unit(self.nozzle_source(side))
            .cloned()
            .unwrap_or_default();
        keep_unit(&mut shown);
        for side in Side::ALL {
            if self.unit(side).is_none() {
                let unit = Value::Object(shown.clone());
                self.set(&[NOZZLE_KEY, unit_key(side)], Some(unit));
            }
        }
    }

    /// The unrotated plume direction of the right unit, `rig.nozzle_dir`.
    pub fn nozzle_base_direction(&self) -> Vec3 {
        lookup(&self.values, &["rig", "nozzle_dir"])
            .and_then(three)
            .map_or(Vec3::Z, |[x, y, z]| Vec3::new(x as f32, y as f32, z as f32))
    }

    pub fn cockpit_hidden(&self) -> bool {
        self.text(COCKPIT) == HIDE
    }

    pub fn set_cockpit_hidden(&mut self, hidden: bool) {
        self.set(&[COCKPIT], hidden.then(|| HIDE.into()));
    }

    pub fn cockpit_offset(&self) -> Option<[f64; 3]> {
        three(self.values.get(COCKPIT_OFFSET)?)
    }

    /// No move at all is left out.
    pub fn set_cockpit_offset(&mut self, offset: [f64; 3]) {
        let scale = 10f64.powi(POINT_DECIMALS.into());
        let moved = offset.iter().any(|v| (v * scale).round() != 0.0);
        self.set(&[COCKPIT_OFFSET], moved.then(|| point_value(offset)));
    }

    pub fn cockpit_voice(&self) -> &str {
        match self.text(COCKPIT_VOICE) {
            "" => COCKPIT_VOICES[0],
            voice => voice,
        }
    }

    pub fn set_cockpit_voice(&mut self, voice: &str) {
        let value = (voice != COCKPIT_VOICES[0]).then(|| voice.into());
        self.set(&[COCKPIT_VOICE], value);
    }
}
