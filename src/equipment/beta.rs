//! The BETA classes' numbers, `data/beta_kinds.json` (MODDING.txt "BETA classes"), which the
//! editor changes with a patch. A class has a setting when the kit's copy of the file gives it a
//! number.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use super::{Document, lookup, number};
use crate::reference::Reference;
use crate::text;

pub const BETA_FILE: &str = "data/beta_kinds.json";

/// A key of the file and the name it goes by.
pub type Named = (&'static str, fn() -> &'static str);

/// Each class by its key in `kinds`, with its name, in the order of the tabs.
pub const BETA_KINDS: [Named; 7] = [
    ("tank", text::class_tank),
    ("warrior", text::class_soldier),
    ("grappler", text::class_grappler),
    ("destroyer", text::class_destroyer),
    ("laser", text::class_laser),
    ("fort", text::class_fort),
    ("heavy_laser", text::class_heavy_laser),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BetaCard {
    Body,
    Attack,
    Armour,
}

/// How a number of the file is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BetaUnit {
    Plain,
    Speed,
    TurnRate,
    Seconds,
    /// A multiple, written before the number.
    Times,
    /// A share that the file holds as a fraction.
    Percent,
}

impl BetaUnit {
    /// What one of the file's units is in the shown one.
    pub fn scale(self) -> f64 {
        match self {
            BetaUnit::Percent => 100.0,
            _ => 1.0,
        }
    }
}

/// One setting of a class. `path` is its place under `kinds.<class>`.
pub struct BetaSpec {
    pub path: &'static [&'static str],
    pub card: BetaCard,
    pub unit: BetaUnit,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
}

macro_rules! specs {
    ($($card:ident $unit:ident [$($key:literal),+] $label:ident $help:ident;)*) => {
        &[$(BetaSpec {
            path: &[$($key),+],
            card: BetaCard::$card,
            unit: BetaUnit::$unit,
            label: text::$label,
            help: text::$help,
        }),*]
    };
}

pub const BETA_SPECS: &[BetaSpec] = specs![
    Body Plain ["hp"] beta_hp beta_hp_help;
    Body Speed ["speed"] beta_speed beta_speed_help;
    Body Times ["size"] beta_size beta_size_help;
    Body TurnRate ["turn"] beta_turn beta_turn_help;
    Body TurnRate ["turn_slow"] beta_turn_slow beta_turn_slow_help;
    Body Plain ["accel"] beta_accel beta_accel_help;
    Body Plain ["accel_top"] beta_accel_top beta_accel_top_help;
    Body Plain ["brake"] beta_brake beta_brake_help;
    Attack Seconds ["attack", "wind_min"] beta_wind_min beta_wind_help;
    Attack Seconds ["attack", "wind_max"] beta_wind_max beta_wind_help;
    Attack Seconds ["attack", "leap_cd_min"] beta_leap_cd_min beta_leap_cd_help;
    Attack Seconds ["attack", "leap_cd_max"] beta_leap_cd_max beta_leap_cd_help;
    Attack Plain ["attack", "ram_dmg"] beta_ram_dmg beta_ram_dmg_help;
    Attack Plain ["attack", "ram_dmg_v"] beta_ram_dmg_v beta_ram_dmg_v_help;
    Attack Plain ["attack", "bite"] beta_bite beta_bite_help;
    Attack Plain ["attack", "slam_torso"] beta_slam_torso beta_damage_help;
    Attack Plain ["attack", "slam_down_torso"] beta_slam_down_torso beta_damage_help;
    Attack Plain ["attack", "slam_leg"] beta_slam_leg beta_damage_help;
    Attack Plain ["attack", "slam_pintle"] beta_slam_pintle beta_damage_help;
    Attack Plain ["attack", "swipe_arm"] beta_swipe_arm beta_damage_help;
    Attack Plain ["attack", "swipe_torso"] beta_swipe_torso beta_damage_help;
    Attack Plain ["attack", "swipe_head"] beta_swipe_head beta_damage_help;
    Attack Plain ["attack", "swipe_pintle"] beta_swipe_pintle beta_damage_help;
    Attack Plain ["attack", "pounce_pin"] beta_pounce_pin beta_pounce_pin_help;
    Attack Plain ["attack", "ally_slam"] beta_ally_slam beta_ally_help;
    Attack Plain ["attack", "ally_swipe"] beta_ally_swipe beta_ally_help;
    Attack Speed ["attack", "trample_v"] beta_trample_v beta_trample_v_help;
    Attack Plain ["attack", "slam"] beta_cord_slam beta_cord_slam_help;
    Armour Plain ["armour", "soak"] beta_soak beta_soak_help;
    Armour Percent ["armour", "soak_floor"] beta_soak_floor beta_soak_floor_help;
    Armour Plain ["armour", "slug_cost"] beta_slug_cost beta_slug_cost_help;
    Armour Plain ["armour", "ap_cost"] beta_ap_cost beta_ap_cost_help;
    Armour Plain ["armour", "claw_hp"] beta_claw_hp beta_claw_hp_help;
    Armour Percent ["armour", "crest_slug_square"] beta_crest_square beta_crest_square_help;
    Armour Times ["armour", "side_back_ttk"] beta_side_back beta_side_back_help;
    Armour Plain ["armour", "knee_hp"] beta_knee_hp beta_knee_hp_help;
    Armour Percent ["armour", "hide_k"] beta_hide_k beta_hide_k_help;
    Armour Percent ["armour", "leg_k"] beta_leg_k beta_leg_k_help;
    Armour Times ["armour", "eye_k"] beta_eye_k beta_eye_k_help;
    Armour Plain ["armour", "heavy_dmg"] beta_heavy_dmg beta_heavy_dmg_help;
];

/// The armour zones by their key under `armour`, each with a share for light and heavy rounds.
pub const BETA_PARTS: [Named; 6] = [
    ("crest", text::beta_crest),
    ("front", text::beta_front),
    ("flank", text::beta_flank),
    ("back", text::beta_back),
    ("legs", text::beta_legs),
    ("belly", text::beta_belly),
];

/// The two shares of a zone, by their key.
pub const BETA_ROUNDS: [Named; 2] = [
    ("rifle", text::beta_light_rounds),
    ("heavy", text::beta_heavy_rounds),
];

/// The range the game keeps each number in, by its dotted key such as `kinds.tank.hp`.
pub type BetaRanges = BTreeMap<String, RangeInclusive<f64>>;

pub fn beta_ranges(reference: &Reference) -> BetaRanges {
    let specs = BETA_SPECS.iter().map(|spec| spec.path.join("."));
    let parts = BETA_PARTS.iter().flat_map(|(part, _)| {
        BETA_ROUNDS
            .iter()
            .map(move |(round, _)| format!("armour.{part}.{round}"))
    });
    let tails: Vec<String> = specs.chain(parts).collect();
    BETA_KINDS
        .iter()
        .flat_map(|(kind, _)| tails.iter().map(move |tail| format!("kinds.{kind}.{tail}")))
        .filter_map(|key| {
            let found = reference.key(BETA_FILE, &key)?;
            let range = found.min?..=found.max?;
            Some((key, range))
        })
        .collect()
}

impl Document {
    /// Whether a class has the setting at `path`: the page shows it only when the game's file
    /// gives it a number.
    pub fn beta_has(&self, path: &[&str]) -> bool {
        self.game_value(path).is_some_and(|v| v.is_number())
    }

    /// The number the game uses at `path`: the patch's, or the game's where the patch has none or
    /// something that is not a number, which the game leaves out.
    pub fn beta_value(&self, path: &[&str]) -> Option<f64> {
        lookup(&self.values, path)
            .and_then(serde_json::Value::as_f64)
            .or_else(|| self.game_value(path)?.as_f64())
    }

    /// Writes a number in the file's unit. The game's own number leaves the patch.
    pub fn set_beta(&mut self, path: &[&str], value: f64) {
        self.set(path, Some(number(value, 4)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn leaves(value: &Value, at: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    at.push(key.clone());
                    leaves(value, at, found);
                    at.pop();
                }
            }
            Value::Number(_) => found.push(at.clone()),
            _ => {}
        }
    }

    #[test]
    fn the_fixtures_numbers_are_exactly_the_rows_and_cells() {
        let kit: Value = serde_json::from_str(include_str!("beta_kit.json")).unwrap();
        let mut found = Vec::new();
        leaves(&kit["kinds"], &mut Vec::new(), &mut found);
        for spec in BETA_SPECS {
            let used = found.iter().any(|path| spec.path == &path[1..]);
            assert!(used, "{:?}", spec.path);
        }
        for (part, _) in BETA_PARTS {
            for (round, _) in BETA_ROUNDS {
                let used = found
                    .iter()
                    .any(|path| path[1..] == ["armour", part, round]);
                assert!(used, "{part} {round}");
            }
        }
        for path in found {
            let tail: Vec<&str> = path[1..].iter().map(String::as_str).collect();
            let row = BETA_SPECS.iter().any(|spec| spec.path == tail);
            let cell = matches!(tail.as_slice(), ["armour", part, round]
                if BETA_PARTS.iter().any(|p| p.0 == *part) && BETA_ROUNDS.iter().any(|r| r.0 == *round));
            assert!(row || cell, "{path:?}");
            assert!(BETA_KINDS.iter().any(|(kind, _)| *kind == path[0]));
        }
    }

    #[test]
    fn ranges_come_from_the_reference() {
        let reference = Reference::parse(
            json!({"format": 1, "files": [{"path": BETA_FILE, "title": "BETA", "keys": [
                {"key": "kinds.tank.hp", "min": 0.5, "max": 5000},
                {"key": "kinds.tank.armour.front.rifle", "min": 0, "max": 4},
                {"key": "kinds.tank.speed", "min": 1},
            ]}]})
            .to_string()
            .as_bytes(),
        )
        .unwrap();
        let ranges = beta_ranges(&reference);
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges["kinds.tank.hp"], 0.5..=5000.0);
        assert_eq!(ranges["kinds.tank.armour.front.rifle"], 0.0..=4.0);
    }
}
