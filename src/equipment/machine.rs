//! A machine's `data/tsf_stats/<id>.json` (0.7.10): its armour, movement and AIR DRAG trial drag.
//! The ranges and standard values are the kit's, see `limits`.

use serde_json::Value;

use super::{Document, lookup, number};
use crate::limits::Limits;
use crate::text;

/// One number of a machine's file.
#[derive(Debug, Clone, Copy)]
pub struct MachineSpec {
    /// The block and the name in it, as in `armour.torso`.
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub decimals: u8,
}

impl MachineSpec {
    pub fn path(&self) -> [&'static str; 2] {
        let (block, name) = self.key.split_once('.').expect("a machine key has a block");
        [block, name]
    }
}

/// The same part on the left and on the right.
#[derive(Debug, Clone, Copy)]
pub struct SidePair {
    pub label: fn() -> &'static str,
    /// Left, then right.
    pub sides: [MachineSpec; 2],
}

const fn spec(key: &'static str, label: fn() -> &'static str, decimals: u8) -> MachineSpec {
    MachineSpec {
        key,
        label,
        decimals,
    }
}

pub const ARMOUR: [MachineSpec; 3] = [
    spec("armour.torso", text::armour_torso, 1),
    spec("armour.head", text::armour_head, 1),
    spec("armour.back", text::armour_back, 1),
];

pub const ARMOUR_PAIRS: [SidePair; 4] = [
    SidePair {
        label: text::armour_arms,
        sides: [
            spec("armour.l_arm", text::armour_l_arm, 1),
            spec("armour.r_arm", text::armour_r_arm, 1),
        ],
    },
    SidePair {
        label: text::armour_legs,
        sides: [
            spec("armour.l_leg", text::armour_l_leg, 1),
            spec("armour.r_leg", text::armour_r_leg, 1),
        ],
    },
    SidePair {
        label: text::armour_jumps,
        sides: [
            spec("armour.l_jump", text::armour_l_jump, 1),
            spec("armour.r_jump", text::armour_r_jump, 1),
        ],
    },
    SidePair {
        label: text::armour_pintles,
        sides: [
            spec("armour.l_pintle", text::armour_l_pintle, 1),
            spec("armour.r_pintle", text::armour_r_pintle, 1),
        ],
    },
];

/// A group's title and its numbers.
type MoveGroup = (fn() -> &'static str, &'static [MachineSpec]);

/// The movement multipliers, in the groups the page shows.
pub const MOVEMENT: [MoveGroup; 5] = [
    (
        text::move_on_foot,
        &[
            spec("move.walk_speed", text::walk_speed, 2),
            spec("move.run_speed", text::run_speed, 2),
            spec("move.ground_accel", text::ground_accel, 2),
            spec("move.turn", text::turn, 2),
            spec("move.jump", text::jump, 2),
            spec("move.hop", text::hop, 2),
        ],
    ),
    (
        text::move_skim,
        &[
            spec("move.skim_speed", text::skim_speed, 2),
            spec("move.skim_accel", text::skim_accel, 2),
        ],
    ),
    (
        text::move_jump_mode,
        &[
            spec("move.hover_speed", text::hover_speed, 2),
            spec("move.hover_top", text::hover_top, 2),
            spec("move.hover_accel", text::hover_accel, 2),
            spec("move.hover_boost", text::hover_boost, 2),
            spec("move.hover_brake", text::hover_brake, 2),
            spec("move.climb", text::climb, 2),
            spec("move.jink", text::jink, 2),
        ],
    ),
    (
        text::move_noe,
        &[
            spec("move.noe_speed", text::noe_speed, 2),
            spec("move.noe_accel", text::noe_accel, 2),
            spec("move.noe_turn", text::noe_turn, 2),
            spec("move.noe_carve", text::noe_carve, 2),
            spec("move.noe_strafe", text::noe_strafe, 2),
            spec("move.noe_brake", text::noe_brake, 2),
            spec("move.roll_rate", text::roll_rate, 2),
        ],
    ),
    (
        text::move_dash_heat,
        &[
            spec("move.dash", text::dash, 2),
            spec("move.dash_heat", text::dash_heat, 2),
            spec("move.burn", text::burn, 2),
            spec("move.heat", text::heat, 2),
            spec("move.cool", text::cool, 2),
        ],
    ),
];

pub const DRAG: [MachineSpec; 2] = [
    spec("flight.drag_fwd", text::drag_fwd, 2),
    spec("flight.drag_side", text::drag_side, 2),
];

/// Every number of a machine's file that the editor changes.
pub fn machine_specs() -> impl Iterator<Item = &'static MachineSpec> {
    ARMOUR
        .iter()
        .chain(ARMOUR_PAIRS.iter().flat_map(|pair| &pair.sides))
        .chain(MOVEMENT.iter().flat_map(|(_, specs)| specs.iter()))
        .chain(&DRAG)
}

impl Document {
    /// `None` when neither the file nor the game's file under it has the number.
    pub fn machine(&self, spec: &MachineSpec) -> Option<f64> {
        lookup(&self.values, &spec.path())?.as_f64()
    }

    /// Writes one value to every one of `specs`. A patch leaves out the standard value of a
    /// key that the game's file does not have.
    pub fn set_machine(&mut self, specs: &[MachineSpec], value: f64, limits: Option<&Limits>) {
        for spec in specs {
            self.copy_inherited_block(spec.path()[0]);
            let rounded = number(value, spec.decimals);
            let whole = rounded.as_f64().filter(|v| v.fract() == 0.0);
            let written = whole.map_or(rounded, |v| Value::from(v as i64));
            self.set(&spec.path(), Some(written));
            if let Some(standard) = standard(spec, limits) {
                self.drop_default(&spec.path(), |_| standard);
            }
        }
    }

    pub fn reset_machine(&mut self, specs: &[MachineSpec]) {
        for spec in specs {
            self.reset(&spec.path());
        }
    }

    /// What applies while the file has no number here: a custom TSF's inherited one while its
    /// whole block is absent, else the standard.
    pub fn machine_fallback(&self, spec: &MachineSpec, limits: Option<&Limits>) -> Option<f64> {
        self.inherited_machine(spec)
            .or_else(|| standard(spec, limits))
    }

    /// `None` unless the file leaves the spec's whole block to what it inherits.
    pub fn inherited_machine(&self, spec: &MachineSpec) -> Option<f64> {
        let [block, name] = spec.path();
        if self.values.contains_key(block) {
            return None;
        }
        lookup(self.inherited.as_deref()?, &[block, name])?.as_f64()
    }

    /// The game reads a block the file has on the standard, not on what it would inherit, so the
    /// inherited numbers go in with the first one written.
    fn copy_inherited_block(&mut self, block: &str) {
        if self.values.contains_key(block) {
            return;
        }
        if let Some(inherited) = self.inherited.as_ref().and_then(|i| i.get(block)) {
            self.values.insert(block.to_owned(), inherited.clone());
        }
    }

    /// The number the game uses for a part, apart from its range.
    fn used_machine(&self, spec: &MachineSpec, limits: Option<&Limits>) -> Option<f64> {
        self.machine(spec)
            .or_else(|| self.machine_fallback(spec, limits))
    }

    /// Whether every left part has the armour of its right one, counting the standard for a
    /// part that no file sets.
    pub fn armour_sides_match(&self, limits: Option<&Limits>) -> bool {
        ARMOUR_PAIRS.iter().all(|pair| {
            self.used_machine(&pair.sides[0], limits) == self.used_machine(&pair.sides[1], limits)
        })
    }

    /// Gives every right part the armour of its left one.
    pub fn copy_armour_to_right(&mut self, limits: Option<&Limits>) {
        for pair in &ARMOUR_PAIRS {
            let [left, right] = &pair.sides;
            match self.machine(left) {
                Some(value) => self.set_machine(std::slice::from_ref(right), value, limits),
                None => {
                    self.reset(&right.path());
                    // Two inherited sides can differ, which no reset changes.
                    let used = self.used_machine(left, limits);
                    if let Some(value) = used.filter(|_| used != self.used_machine(right, limits)) {
                        self.set_machine(std::slice::from_ref(right), value, limits);
                    }
                }
            }
        }
    }
}

fn standard(spec: &MachineSpec, limits: Option<&Limits>) -> Option<f64> {
    limits?.machine(spec.key)?.default.as_ref()?.as_f64()
}
