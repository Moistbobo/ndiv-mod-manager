//! A gun's `pylon` block (0.7.10), which lets it ride a back pylon in the AC Type 87-P's place.

use serde_json::Value;

use super::{Document, changed_numbers, number};
use crate::pylon::Placement;

impl Document {
    /// The game ignores a block whose `ok` is not `true`.
    pub fn pylon_on(&self) -> bool {
        self.pylon_entry("ok").and_then(Value::as_bool) == Some(true)
    }

    /// On keeps what the block already places and fills in the rest; off removes the whole block.
    pub fn set_pylon(&mut self, on: bool) {
        if !on {
            return self.set(&["pylon"], None);
        }
        self.set(&["pylon", "ok"], Some(true.into()));
        let start = Placement::default();
        if self.pylon_entry("offset").is_none() {
            self.set_pylon_offset(start.offset);
        }
        if self.pylon_entry("rot").is_none() {
            self.set_pylon_rot(start.rot);
        }
        if self.pylon_entry("scale").is_none() {
            self.set_pylon_scale(start.scale);
        }
    }

    /// A value that is missing or not the right shape reads as the game's default.
    pub fn pylon_placement(&self) -> Placement {
        let three = |key| match self.pylon_entry(key)?.as_array()?.as_slice() {
            [x, y, z] => Some([x.as_f64()?, y.as_f64()?, z.as_f64()?]),
            _ => None,
        };
        let start = Placement::default();
        Placement {
            offset: three("offset").unwrap_or(start.offset),
            rot: three("rot").unwrap_or(start.rot),
            scale: self
                .pylon_entry("scale")
                .and_then(Value::as_f64)
                .unwrap_or(start.scale),
        }
    }

    pub fn set_pylon_offset(&mut self, offset: [f64; 3]) {
        self.set_pylon_numbers("offset", offset, 2);
    }

    pub fn set_pylon_rot(&mut self, rot: [f64; 3]) {
        self.set_pylon_numbers("rot", rot, 1);
    }

    pub fn set_pylon_scale(&mut self, scale: f64) {
        self.set(&["pylon", "scale"], Some(number(scale, 2)));
    }

    fn set_pylon_numbers(&mut self, key: &str, values: [f64; 3], decimals: u8) {
        let value = changed_numbers(&values, self.pylon_entry(key), |v| number(v, decimals));
        self.set(&["pylon", key], Some(value));
    }

    fn pylon_entry(&self, key: &str) -> Option<&Value> {
        self.values.get("pylon")?.get(key)
    }
}
