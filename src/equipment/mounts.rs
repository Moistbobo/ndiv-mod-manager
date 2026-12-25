//! Which mods give a machine pauldron mounts (0.7.10), without which the hangar offers no rack
//! (`mods/MODDING_KIT/MODDING.txt`, "Pauldron racks").

use std::ops::RangeInclusive;

use serde_json::{Value, json};

use super::{Document, Kind, number, read, three};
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

    fn word(self) -> &'static str {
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
        let entry = self.mounts().iter().find(|entry| is_on(entry, side))?;
        let read = |key| entry.get(key).and_then(three).unwrap_or_default();
        Some(RackMount {
            offset: read("offset"),
            rot: read("rot"),
        })
    }

    /// Whether the game leaves out the first mount of `side`.
    pub fn rack_mount_dropped(&self, side: Side) -> bool {
        let entry = self.mounts().iter().find(|entry| is_on(entry, side));
        entry.is_some_and(|entry| !is_read(entry))
    }

    /// On adds a mount at the pauldron's pivot; off removes every mount of that side.
    pub fn set_rack_mount_on(&mut self, side: Side, on: bool) {
        let mut mounts = self.mounts().to_vec();
        if !on {
            mounts.retain(|entry| !is_on(entry, side));
        } else if !mounts.iter().any(|entry| is_on(entry, side)) {
            mounts.push(json!({"side": side.word(), "offset": [0, 0, 0], "rot": [0, 0, 0]}));
        }
        self.set_mounts(mounts);
    }

    pub fn set_rack_offset(&mut self, side: Side, offset: [f64; 3]) {
        self.set_mount_entry(side, "offset", offset, 2);
    }

    pub fn set_rack_rot(&mut self, side: Side, rot: [f64; 3]) {
        self.set_mount_entry(side, "rot", rot, 1);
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

    fn mounts(&self) -> &[Value] {
        let mounts = self.values.get(PAULDRON_MOUNTS).and_then(Value::as_array);
        mounts.map_or(&[], Vec::as_slice)
    }

    fn set_mount_entry(&mut self, side: Side, key: &str, values: [f64; 3], decimals: u8) {
        let mut mounts = self.mounts().to_vec();
        let entry = mounts.iter_mut().find(|entry| is_on(entry, side));
        let Some(entry) = entry.and_then(Value::as_object_mut) else {
            return;
        };
        let values = values.map(|v| number(v, decimals)).to_vec();
        entry.insert(key.to_owned(), Value::Array(values));
        self.set_mounts(mounts);
    }

    fn set_mounts(&mut self, mounts: Vec<Value>) {
        let value = (!mounts.is_empty()).then(|| Value::Array(mounts));
        self.set(&[PAULDRON_MOUNTS], value);
    }
}

fn is_on(entry: &Value, side: Side) -> bool {
    entry.get("side").and_then(Value::as_str) == Some(side.word())
}

/// Whether the game reads the mount's numbers: each is left out or three in range.
fn is_read(entry: &Value) -> bool {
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
    let custom = rel
        .strip_prefix("tsf/")
        .and_then(|rest| rest.strip_suffix("/tsf.json"))
        .is_some_and(|folder| !folder.contains('/'));
    custom || Kind::of(patch::target(mod_id, rel).unwrap_or(rel)) == Some(Kind::Machine)
}

fn has_mount(doc: &Document) -> bool {
    doc.mounts()
        .iter()
        .any(|mount| Side::ALL.iter().any(|&side| is_on(mount, side)) && is_read(mount))
}
