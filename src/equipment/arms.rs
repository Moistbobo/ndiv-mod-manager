//! A machine's extra pylon arms (`aux_pylons`) and the aim profile of its own pylons
//! (`pylon_fcs`), from 0.7.10 (`mods/MODDING_KIT/MODDING.txt`, "Extra pylon arms and pylon FCS").
//! Only the keys named here are changed, so an arm's `model` survives.

use std::ops::RangeInclusive;

use serde_json::{Value, json};

use super::mounts::is_read;
use super::{Document, STANDARD_PROFILE, Side, changed_numbers, short_number, three};

pub const AUX_PYLONS: &str = "aux_pylons";
pub const PYLON_FCS: &str = "pylon_fcs";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Torso,
    Hips,
}

impl Part {
    pub const ALL: [Part; 2] = [Part::Torso, Part::Hips];

    /// The word a file names the part by.
    pub fn word(self) -> &'static str {
        match self {
            Part::Torso => "torso",
            Part::Hips => "hips",
        }
    }
}

/// A number of an arm, or a group of numbers that share a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmKey {
    Offset,
    Rot,
    Reach,
    Stow,
    Yaw,
    Pitch,
}

impl ArmKey {
    pub const ALL: [ArmKey; 6] = [
        ArmKey::Offset,
        ArmKey::Rot,
        ArmKey::Reach,
        ArmKey::Stow,
        ArmKey::Yaw,
        ArmKey::Pitch,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ArmKey::Offset => "offset",
            ArmKey::Rot => "rot",
            ArmKey::Reach => "reach",
            ArmKey::Stow => "stow_deg",
            ArmKey::Yaw => "yaw",
            ArmKey::Pitch => "pitch",
        }
    }

    /// The kit's range, used where its reference states none.
    pub fn kit_range(self) -> RangeInclusive<f64> {
        match self {
            ArmKey::Offset => -10.0..=10.0,
            ArmKey::Rot => -360.0..=360.0,
            ArmKey::Reach => 0.5..=8.0,
            ArmKey::Stow => 0.0..=180.0,
            ArmKey::Yaw => -180.0..=180.0,
            ArmKey::Pitch => -90.0..=90.0,
        }
    }
}

pub const ARM_REACH: f64 = 2.5;
pub const ARM_STOW: f64 = 150.0;
pub const ARM_YAW: [f64; 2] = [-150.0, 150.0];
pub const ARM_PITCH: [f64; 2] = [-20.0, 70.0];

/// One arm as the editor shows it, with the defaults filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmMount {
    pub part: Part,
    pub offset: [f64; 3],
    pub rot: [f64; 3],
    pub reach: f64,
    pub stow_deg: f64,
    pub yaw: [f64; 2],
    pub pitch: [f64; 2],
    pub fcs: String,
}

/// The aim profile of a machine's two shoulder pylons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineFcs {
    Both(String),
    /// Left, then right.
    Split([String; 2]),
}

impl Document {
    /// The first arm of `side`, which is the one the game reads.
    pub fn arm(&self, side: Side) -> Option<ArmMount> {
        let entry = self.entry(AUX_PYLONS, side)?;
        let number = |key: ArmKey| entry.get(key.key()).and_then(Value::as_f64);
        let triple = |key: ArmKey| entry.get(key.key()).and_then(three);
        let pair = |key: ArmKey| match entry.get(key.key())?.as_array()?.as_slice() {
            [low, high] => Some([low.as_f64()?, high.as_f64()?]),
            _ => None,
        };
        let hips = entry.get("part").and_then(Value::as_str) == Some(Part::Hips.word());
        Some(ArmMount {
            part: if hips { Part::Hips } else { Part::Torso },
            offset: triple(ArmKey::Offset).unwrap_or_default(),
            rot: triple(ArmKey::Rot).unwrap_or_default(),
            reach: number(ArmKey::Reach).unwrap_or(ARM_REACH),
            stow_deg: number(ArmKey::Stow).unwrap_or(ARM_STOW),
            yaw: pair(ArmKey::Yaw).unwrap_or(ARM_YAW),
            pitch: pair(ArmKey::Pitch).unwrap_or(ARM_PITCH),
            fcs: entry
                .get("fcs")
                .and_then(Value::as_str)
                .unwrap_or(STANDARD_PROFILE)
                .to_owned(),
        })
    }

    /// Whether the game leaves out the arm of `side`.
    pub fn arm_dropped(&self, side: Side) -> bool {
        self.entry(AUX_PYLONS, side)
            .is_some_and(|entry| !is_read(entry))
    }

    /// Whether the arm of `side` has a value of its own for `key`.
    pub fn arm_has(&self, side: Side, key: ArmKey) -> bool {
        self.entry(AUX_PYLONS, side)
            .is_some_and(|entry| entry.get(key.key()).is_some())
    }

    /// On adds an arm at its part's origin; off removes every arm of that side.
    pub fn set_arm_on(&mut self, side: Side, on: bool) {
        let new = json!({"side": side.word(), "offset": [0, 0, 0]});
        self.set_side_on(AUX_PYLONS, side, on, new);
    }

    pub fn set_arm_part(&mut self, side: Side, part: Part) {
        self.set_entry(AUX_PYLONS, side, "part", Some(part.word().into()));
    }

    pub fn set_arm_fcs(&mut self, side: Side, id: &str) {
        self.set_entry(AUX_PYLONS, side, "fcs", Some(id.into()));
    }

    pub fn set_arm_offset(&mut self, side: Side, offset: [f64; 3]) {
        self.set_arm_numbers(side, ArmKey::Offset, &offset, 2);
    }

    pub fn set_arm_rot(&mut self, side: Side, rot: [f64; 3]) {
        self.set_arm_numbers(side, ArmKey::Rot, &rot, 1);
    }

    pub fn set_arm_yaw(&mut self, side: Side, yaw: [f64; 2]) {
        self.set_arm_numbers(side, ArmKey::Yaw, &yaw, 1);
    }

    pub fn set_arm_pitch(&mut self, side: Side, pitch: [f64; 2]) {
        self.set_arm_numbers(side, ArmKey::Pitch, &pitch, 1);
    }

    pub fn set_arm_reach(&mut self, side: Side, reach: f64) {
        let value = short_number(reach, 2);
        self.set_entry(AUX_PYLONS, side, ArmKey::Reach.key(), Some(value));
    }

    pub fn set_arm_stow(&mut self, side: Side, degrees: f64) {
        let value = short_number(degrees, 1);
        self.set_entry(AUX_PYLONS, side, ArmKey::Stow.key(), Some(value));
    }

    /// Takes the key out of the arm, so that the game's default applies.
    pub fn reset_arm(&mut self, side: Side, key: ArmKey) {
        self.set_entry(AUX_PYLONS, side, key.key(), None);
    }

    fn set_arm_numbers(&mut self, side: Side, key: ArmKey, values: &[f64], decimals: u8) {
        let stored = self.entry(AUX_PYLONS, side).and_then(|e| e.get(key.key()));
        let values = changed_numbers(values, stored, |v| short_number(v, decimals));
        self.set_entry(AUX_PYLONS, side, key.key(), Some(values));
    }

    /// Anything but one id or a pair of them reads as the standard profile.
    pub fn machine_fcs(&self) -> MachineFcs {
        match self.values.get(PYLON_FCS) {
            Some(Value::String(id)) => MachineFcs::Both(id.clone()),
            Some(Value::Array(ids)) => match ids.as_slice() {
                [Value::String(left), Value::String(right)] => {
                    MachineFcs::Split([left.clone(), right.clone()])
                }
                _ => MachineFcs::Both(STANDARD_PROFILE.to_owned()),
            },
            _ => MachineFcs::Both(STANDARD_PROFILE.to_owned()),
        }
    }

    /// The standard profile on both pylons is what a machine without the key has, so it goes.
    pub fn set_machine_fcs(&mut self, fcs: MachineFcs) {
        let value = match fcs {
            MachineFcs::Both(id) => (id != STANDARD_PROFILE).then(|| Value::from(id)),
            MachineFcs::Split(ids) => ids
                .iter()
                .any(|id| id != STANDARD_PROFILE)
                .then(|| Value::from(ids.to_vec())),
        };
        self.set(&[PYLON_FCS], value);
    }
}
