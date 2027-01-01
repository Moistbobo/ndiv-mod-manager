//! Which mods give a machine pauldron mounts (0.7.10), without which the hangar offers no rack
//! (`mods/MODDING_KIT/MODDING.txt`, "Pauldron racks").

use std::ops::RangeInclusive;

use serde_json::{Value, json};

use super::{Document, Kind, changed_numbers, custom_tsf, number, read, three};
use crate::patch;
use crate::store::StoreMod;

pub const PAULDRON_MOUNTS: &str = "pauldron_mounts";
/// The game drops a mount with a number outside these.
pub const MOUNT_OFFSET_RANGE: RangeInclusive<f64> = -10.0..=10.0;
pub const MOUNT_ROT_RANGE: RangeInclusive<f64> = -360.0..=360.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    pub fn other(self) -> Self {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    /// The word a file names the side by.
    pub fn word(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }
}

/// Where a rack hangs from a shoulder: metres from the pauldron's pivot, and degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RackMount {
    pub offset: [f64; 3],
    pub rot: [f64; 3],
}

impl RackMount {
    /// The same mount on the other side of the machine's middle.
    pub fn mirrored(self) -> Self {
        let [x, y, z] = self.offset;
        let [pitch, yaw, roll] = self.rot;
        // Subtracting from zero keeps a zero from turning into `-0.0`.
        Self {
            offset: [0.0 - x, y, z],
            rot: [pitch, 0.0 - yaw, 0.0 - roll],
        }
    }
}

impl Document {
    /// The first mount of `side`. A number that is missing or not the right shape reads as 0.
    pub fn rack_mount(&self, side: Side) -> Option<RackMount> {
        let entry = self.entry(PAULDRON_MOUNTS, side)?;
        let read = |key| entry.get(key).and_then(three).unwrap_or_default();
        Some(RackMount {
            offset: read("offset"),
            rot: read("rot"),
        })
    }

    /// Whether the game leaves out the first mount of `side`.
    pub fn rack_mount_dropped(&self, side: Side) -> bool {
        self.entry(PAULDRON_MOUNTS, side)
            .is_some_and(|entry| !is_read(entry))
    }

    /// On adds a mount at the pauldron's pivot; off removes every mount of that side.
    pub fn set_rack_mount_on(&mut self, side: Side, on: bool) {
        let new = json!({"side": side.word(), "offset": [0, 0, 0], "rot": [0, 0, 0]});
        self.set_side_on(PAULDRON_MOUNTS, side, on, new);
    }

    pub fn set_rack_offset(&mut self, side: Side, offset: [f64; 3]) {
        self.set_rack_numbers(side, "offset", offset, 2);
    }

    pub fn set_rack_rot(&mut self, side: Side, rot: [f64; 3]) {
        self.set_rack_numbers(side, "rot", rot, 1);
    }

    /// Gives the other side the mirror of `from`'s mount, adding one if it has none.
    pub fn mirror_rack_mount(&mut self, from: Side) {
        let Some(mount) = self.rack_mount(from) else {
            return;
        };
        let mirrored = mount.mirrored();
        let to = from.other();
        self.set_rack_mount_on(to, true);
        self.set_rack_offset(to, mirrored.offset);
        self.set_rack_rot(to, mirrored.rot);
    }

    fn set_rack_numbers(&mut self, side: Side, key: &str, values: [f64; 3], decimals: u8) {
        let stored = self.entry(PAULDRON_MOUNTS, side).and_then(|e| e.get(key));
        let values = changed_numbers(&values, stored, |v| number(v, decimals));
        self.set_entry(PAULDRON_MOUNTS, side, key, Some(values));
    }

    /// What the first entry of `side` in the list at `key` says at `field`.
    pub fn side_value(&self, key: &str, side: Side, field: &str) -> Option<&Value> {
        self.entry(key, side)?.get(field)
    }

    /// The list at `key` of entries that each name a side.
    fn sided(&self, key: &str) -> &[Value] {
        let list = self.values.get(key).and_then(Value::as_array);
        list.map_or(&[], Vec::as_slice)
    }

    /// The first entry of `side`, which is the one the game reads.
    pub(super) fn entry(&self, key: &str, side: Side) -> Option<&Value> {
        self.sided(key).iter().find(|entry| is_on(entry, side))
    }

    /// On adds `new` unless the side has an entry; off removes every entry of the side.
    pub(super) fn set_side_on(&mut self, key: &str, side: Side, on: bool, new: Value) {
        let mut entries = self.sided(key).to_vec();
        if !on {
            entries.retain(|entry| !is_on(entry, side));
        } else if !entries.iter().any(|entry| is_on(entry, side)) {
            entries.push(new);
        }
        self.set_entries(key, entries);
    }

    /// Writes or, with `None`, removes a field of the side's entry.
    pub(super) fn set_entry(&mut self, key: &str, side: Side, field: &str, value: Option<Value>) {
        let mut entries = self.sided(key).to_vec();
        let entry = entries.iter_mut().find(|entry| is_on(entry, side));
        let Some(entry) = entry.and_then(Value::as_object_mut) else {
            return;
        };
        match value {
            Some(value) => {
                entry.insert(field.to_owned(), value);
            }
            None => {
                entry.shift_remove(field);
            }
        }
        self.set_entries(key, entries);
    }

    /// An empty list is left out.
    fn set_entries(&mut self, key: &str, entries: Vec<Value>) {
        let value = (!entries.is_empty()).then(|| Value::Array(entries));
        self.set(&[key], value);
    }
}

fn is_on(entry: &Value, side: Side) -> bool {
    entry.get("side").and_then(Value::as_str) == Some(side.word())
}

/// Whether the game reads an entry's place: `offset` and `rot` are each left out or three in range.
/// Rack mounts and extra arms share the rule.
pub(super) fn is_read(entry: &Value) -> bool {
    let fits = |key, range: RangeInclusive<f64>| match entry.get(key) {
        None => true,
        Some(value) => three(value).is_some_and(|v| v.iter().all(|v| range.contains(v))),
    };
    fits("offset", MOUNT_OFFSET_RANGE) && fits("rot", MOUNT_ROT_RANGE)
}

/// Whether a machine file, a patch of one or a custom machine's `tsf.json` in the mod declares a
/// mount on a shoulder. A file that can't be read declares none.
pub fn gives_rack_mounts(m: &StoreMod) -> bool {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    files
        .iter()
        .filter(|rel| is_machine(&m.manifest.id, rel))
        .any(|rel| {
            let file = read(m, rel)
                .ok()
                .and_then(|bytes| Document::parse(&bytes).ok());
            file.is_some_and(|doc| has_mount(&doc))
        })
}

fn is_machine(mod_id: &str, rel: &str) -> bool {
    custom_tsf(rel).is_some()
        || Kind::of(patch::target(mod_id, rel).unwrap_or(rel)) == Some(Kind::Machine)
}

fn has_mount(doc: &Document) -> bool {
    doc.sided(PAULDRON_MOUNTS)
        .iter()
        .any(|mount| Side::ALL.iter().any(|&side| is_on(mount, side)) && is_read(mount))
}
