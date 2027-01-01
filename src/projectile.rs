//! A gun's "projectile" block: what it fires, and its tracer (`mods/MODDING_KIT/MODDING.txt`,
//! "A gun's projectile"). Keys the block has and the editor has no control for are kept as read.

use serde_json::Value;

use crate::equipment::{Document, Kind, insert_path, lookup, number, remove_path};
use crate::limits::Limits;
use crate::text;

const BLOCK: &str = "projectile";
/// No block: a key of the file itself.
const TOP: &str = "";
/// A launcher's seeker settings, a block at the top of its file.
const LOCK: &str = "lock";
const KIND: &[&str] = &[BLOCK, "kind"];
pub const TRACER_COLOR: &[&str] = &[BLOCK, "tracer", "color"];
/// The classes a seeker locks first, as a list.
pub const PRIORITY: &[&str] = &[LOCK, "priority"];
/// The classes in the order the game takes them when the file says nothing.
pub const TARGET_CLASSES: [&str; 6] = ["tsf", "destroyer", "grappler", "laser", "tank", "warrior"];

/// The top speeds and the missile's own speed, which the kit states only in prose. A
/// `mod_reference.json` maximum replaces `TOP_SPEED`.
pub const TOP_SPEED: f64 = 1600.0;
pub const MISSILE_TOP_SPEED: f64 = 600.0;
pub const MISSILE_SPEED: f64 = 250.0;

const COLOR_PLACES: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileKind {
    Round,
    Explosive,
    Beam,
    Missile,
}

impl ProjectileKind {
    pub const ALL: [Self; 4] = [Self::Round, Self::Explosive, Self::Beam, Self::Missile];

    /// The word the file holds.
    pub fn key(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Explosive => "explosive",
            Self::Beam => "beam",
            Self::Missile => "missile",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == word)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Round => text::kind_round(),
            Self::Explosive => text::kind_explosive(),
            Self::Beam => text::kind_beam(),
            Self::Missile => text::kind_missile(),
        }
    }
}

/// What a file with a "projectile" block is fired from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Launcher {
    #[default]
    Gun,
    Rack,
}

impl Launcher {
    /// What it fires when its file does not say.
    pub fn unset_kind(self) -> ProjectileKind {
        match self {
            Self::Gun => ProjectileKind::Round,
            Self::Rack => ProjectileKind::Missile,
        }
    }

    /// The kinds the game lets it fire.
    pub fn kinds(self) -> &'static [ProjectileKind] {
        match self {
            Self::Gun => &ProjectileKind::ALL,
            Self::Rack => &[ProjectileKind::Missile, ProjectileKind::Explosive],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// A number with this many decimal places; 0 is a whole number.
    Number(u8),
    /// A share from 0 to 1, shown as a percentage.
    Percent,
    Checkbox,
}

pub struct FieldSpec {
    /// The top-level block that holds it; empty for a key of the file itself.
    pub block: &'static str,
    /// The path under `block`, its parts joined by `.`.
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub control: Control,
    /// What follows a number that is shown as written.
    pub unit: &'static str,
    /// Where the slider ends when the kit states no range. It limits nothing that is typed.
    pub slider: (f64, f64),
    /// The kinds that use it.
    pub kinds: &'static [ProjectileKind],
}

impl FieldSpec {
    pub fn path(&self) -> Vec<&'static str> {
        std::iter::once(self.block)
            .filter(|block| !block.is_empty())
            .chain(self.key.split('.'))
            .collect()
    }
}

use ProjectileKind::{Beam, Explosive, Missile, Round};

const FLYING: &[ProjectileKind] = &[Round, Explosive, Missile];
const BURSTING: &[ProjectileKind] = &[Explosive, Missile];

macro_rules! fields {
    ($($block:ident $key:literal $label:ident $help:ident $control:expr, $unit:literal, $min:literal $max:literal, $kinds:expr;)*) => {
        &[$(FieldSpec {
            block: $block,
            key: $key,
            label: text::$label,
            help: text::$help,
            control: $control,
            unit: $unit,
            slider: ($min, $max),
            kinds: $kinds,
        }),*]
    };
}

pub const FIELDS: &[FieldSpec] = fields! {
    BLOCK "speed" shot_speed shot_speed_help Control::Number(0), "", 30.0 1600.0, FLYING;
    BLOCK "gravity" shot_gravity shot_gravity_help Control::Number(2), "", 0.0 3.0, FLYING;
    BLOCK "pierce" shot_pierce shot_pierce_help Control::Number(0), "", 0.0 20.0, &ProjectileKind::ALL;
    BLOCK "radius" burst_radius burst_radius_help Control::Number(1), "", 1.0 60.0, BURSTING;
    BLOCK "damage" burst_damage burst_damage_help Control::Number(1), "", 0.0 500.0, BURSTING;
    BLOCK "falloff" burst_falloff burst_falloff_help Control::Percent, "", 0.0 1.0, BURSTING;
    BLOCK "range" beam_range beam_range_help Control::Number(0), "", 50.0 1600.0, &[Beam];
    BLOCK "width" beam_width beam_width_help Control::Number(2), "", 0.1 6.0, &[Beam];
    BLOCK "accel" missile_accel missile_accel_help Control::Number(0), "", 10.0 1000.0, &[Missile];
    BLOCK "launch_speed" missile_launch_speed missile_launch_speed_help Control::Number(0), "", 10.0 200.0, &[Missile];
    BLOCK "turn" missile_turn missile_turn_help Control::Number(0), "", 10.0 720.0, &[Missile];
    BLOCK "fuel" missile_fuel missile_fuel_help Control::Number(1), "", 0.5 20.0, &[Missile];
    BLOCK "arm" missile_arm missile_arm_help Control::Number(0), "", 0.0 500.0, &[Missile];
    BLOCK "smoke" missile_smoke missile_smoke_help Control::Checkbox, "", 0.0 1.0, &[Missile];
    BLOCK "tracer.width" tracer_width tracer_width_help Control::Number(2), "", 0.2 5.0, &ProjectileKind::ALL;
    BLOCK "tracer.length" tracer_length tracer_length_help Control::Number(2), "", 0.2 10.0, &ProjectileKind::ALL;
};

/// The sizes a projectile's model can be drawn at.
pub const MODEL_SCALE_RANGE: std::ops::RangeInclusive<f64> = 0.05..=10.0;

/// How large a projectile's model is drawn. Its row is beside the model's, so it is not in
/// `FIELDS`.
pub const MODEL_SCALE: &[FieldSpec] = fields! {
    BLOCK "model_scale" model_scale_label model_scale_help Control::Number(2), "", 0.05 10.0, FLYING;
};

/// A missile launcher's seeker, in the order the card shows it. The kit's ranges for a rack are the
/// same as for a gun.
pub const LOCK_FIELDS: &[FieldSpec] = fields! {
    LOCK "time_s" lock_time lock_time_help Control::Number(2), " s", 0.05 5.0, &[Missile];
    BLOCK "lock_range" lock_range lock_range_help Control::Number(0), " m", 100.0 3000.0, &[Missile];
    BLOCK "lock_cone" lock_cone lock_cone_help Control::Number(1), "°", 1.0 45.0, &[Missile];
    LOCK "max_locks" max_locks max_locks_help Control::Number(0), "", 0.0 12.0, &[Missile];
    LOCK "per_target" locks_per_target locks_per_target_help Control::Number(0), "", 1.0 12.0, &[Missile];
    LOCK "drop_s" lock_drop lock_drop_help Control::Number(2), " s", 0.0 3.0, &[Missile];
    LOCK "tones" lock_tones lock_tones_help Control::Checkbox, "", 0.0 1.0, &[Missile];
};

/// A pauldron rack's own numbers, which are keys of the file itself.
pub const RACK_FIELDS: &[FieldSpec] = fields! {
    TOP "missiles" rack_missiles rack_missiles_help Control::Number(0), "", 1.0 24.0, &ProjectileKind::ALL;
    TOP "salvo" rack_salvo rack_salvo_help Control::Number(0), "", 1.0 24.0, &ProjectileKind::ALL;
    TOP "salvo_gap" rack_salvo_gap rack_salvo_gap_help Control::Number(2), " s", 0.05 2.0, &ProjectileKind::ALL;
};

/// The word a file names each tab of the hangar's equipment picker by, in the tabs' order.
pub const HANGAR_TABS: [&str; 5] = ["one_handed", "two_handed", "blade", "shield", "other"];

/// The tab the game picks for a file that names none.
pub fn default_picker(kind: Kind, two_hand: bool) -> &'static str {
    match kind {
        Kind::Gun if two_hand => "two_handed",
        Kind::Gun => "one_handed",
        Kind::Shield => "shield",
        _ => "other",
    }
}

/// What a gun's, shield's or rack's file says of its place in the hangar, in keys of its own.
pub const HANGAR_FIELDS: &[FieldSpec] = fields! {
    TOP "drag" hangar_drag hangar_drag_help Control::Number(2), "", 0.0 0.3, &ProjectileKind::ALL;
    TOP "issued" hangar_issued hangar_issued_help Control::Checkbox, "", 0.0 1.0, &ProjectileKind::ALL;
};

impl Document {
    /// What the gun or rack fires; a file that does not say fires its launcher's usual kind.
    /// `None` for a block, or for a kind the editor does not know or the launcher can't fire.
    pub fn projectile_kind(&self) -> Option<ProjectileKind> {
        let launcher = self.launcher();
        let Some(block) = self.values.get(BLOCK) else {
            return Some(launcher.unset_kind());
        };
        match block.as_object()?.get("kind") {
            None => Some(launcher.unset_kind()),
            Some(kind) => {
                ProjectileKind::parse(kind.as_str()?).filter(|kind| launcher.kinds().contains(kind))
            }
        }
    }

    /// The file's own word for a kind the editor does not know.
    pub fn projectile_kind_word(&self) -> String {
        let block = self.values.get(BLOCK);
        let said = block.and_then(|b| b.get("kind")).or(block);
        match said {
            Some(Value::String(word)) => word.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        }
    }

    /// Settings of other kinds leave what a save writes, and come back if their kind does.
    pub fn set_projectile_kind(&mut self, kind: ProjectileKind) {
        if self.projectile_kind().is_none() && !self.values[BLOCK].is_object() {
            self.saved_mut().shift_remove(BLOCK);
        }
        let games = self.game_value(KIND).and_then(Value::as_str);
        let unset = self.launcher().unset_kind();
        let word = (kind != unset || games == Some(unset.key())).then(|| kind.key().into());
        self.set(KIND, word);
        self.set_other_kinds_aside();
    }

    /// Takes the kind out, so that the game's applies.
    pub fn reset_projectile_kind(&mut self) {
        self.reset(KIND);
        self.set_other_kinds_aside();
    }

    fn set_other_kinds_aside(&mut self) {
        let Some(kind) = self.projectile_kind() else {
            return;
        };
        let fields = FIELDS.iter().chain(LOCK_FIELDS);
        let settings = fields
            .map(|spec| (spec.path(), spec.kinds))
            .chain([(PRIORITY.to_vec(), [Missile].as_slice())]);
        for (path, kinds) in settings {
            let key = path.join(".");
            if kinds.contains(&kind) {
                if let Some(value) = self.aside.shift_remove(&key) {
                    insert_path(self.saved_mut(), &path, value);
                }
            } else if let Some(value) = lookup(self.saved_mut(), &path).cloned() {
                remove_path(self.saved_mut(), &path);
                self.aside.insert(key, value);
            }
        }
        self.lay();
    }

    pub fn field_number(&self, spec: &FieldSpec) -> Option<f64> {
        lookup(&self.values, &spec.path())?.as_f64()
    }

    /// The file's target order, with the classes it leaves out after those it names, as the game
    /// reads it. Entries the editor does not know keep their place.
    pub fn target_order(&self) -> Vec<Value> {
        let mut order = lookup(&self.values, PRIORITY)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for class in TARGET_CLASSES {
            if !order.iter().any(|named| named.as_str() == Some(class)) {
                order.push(class.into());
            }
        }
        order
    }

    /// Swaps two places of `target_order` and writes the whole list.
    pub fn move_target(&mut self, from: usize, to: usize) {
        let mut order = self.target_order();
        order.swap(from, to);
        self.set(PRIORITY, Some(order.into()));
        self.drop_default(PRIORITY, |_| TARGET_CLASSES.to_vec());
    }

    /// What the game will use for a number under "projectile": the file's or the kit's default,
    /// held to the kit's range. `None` when neither states one.
    pub fn projectile_effective(&self, key: &str, limits: &Limits) -> Option<f64> {
        let limit = limits.projectile(key);
        let asked = lookup(&self.values, &[BLOCK, key])
            .and_then(Value::as_f64)
            .or_else(|| limit?.default.as_ref()?.as_f64())?;
        Some(match limit.and_then(|l| l.range.as_ref()) {
            Some(range) => asked.clamp(*range.start(), *range.end()),
            None => asked,
        })
    }

    /// How fast the current kind flies: the block's own speed, or else a missile's usual one or
    /// the gun's. A beam arrives at once, so it counts as the top speed.
    pub fn projectile_speed(&self, limits: &Limits) -> Option<f64> {
        let top = self.projectile_top_speed(Some(limits));
        let own = lookup(&self.values, &[BLOCK, "speed"]).and_then(Value::as_f64);
        let speed = match self.projectile_kind()? {
            Beam => top,
            Missile => own.unwrap_or(MISSILE_SPEED),
            Round | Explosive => own.or_else(|| self.effective("speed", Some(limits)))?,
        };
        Some(speed.min(top))
    }

    /// The fastest the current kind flies.
    pub fn projectile_top_speed(&self, limits: Option<&Limits>) -> f64 {
        let top = limits
            .and_then(|l| l.projectile("speed")?.range.as_ref())
            .map(|range| *range.end())
            .filter(|max| *max < f64::MAX)
            .unwrap_or(TOP_SPEED);
        match self.projectile_kind() {
            Some(Missile) => top.min(MISSILE_TOP_SPEED),
            _ => top,
        }
    }

    /// A speed is held to the kind's top speed; other numbers are written as given.
    pub fn set_field_number(&mut self, spec: &FieldSpec, value: f64, limits: Option<&Limits>) {
        let value = match spec.key {
            "speed" => value.min(self.projectile_top_speed(limits)),
            "model_scale" => value.clamp(*MODEL_SCALE_RANGE.start(), *MODEL_SCALE_RANGE.end()),
            _ => value,
        };
        let places = match spec.control {
            Control::Number(places) => places,
            Control::Percent | Control::Checkbox => 4,
        };
        self.set(&spec.path(), Some(number(value, places)));
    }

    pub fn field_flag(&self, spec: &FieldSpec) -> Option<bool> {
        lookup(&self.values, &spec.path())?.as_bool()
    }

    pub fn set_field_flag(&mut self, spec: &FieldSpec, on: bool) {
        self.set(&spec.path(), Some(on.into()));
    }

    /// The tracer's colour as the picker takes it; `None` when unset or not a colour.
    pub fn tracer_color(&self) -> Option<[u8; 3]> {
        let byte = |share: f64| (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        match lookup(&self.values, TRACER_COLOR)? {
            Value::Array(list) if matches!(list.len(), 3 | 4) => Some([
                byte(list[0].as_f64()?),
                byte(list[1].as_f64()?),
                byte(list[2].as_f64()?),
            ]),
            Value::String(hex) => {
                let digits = hex.strip_prefix('#')?;
                if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let part = |from| u8::from_str_radix(&digits[from..from + 2], 16).ok();
                Some([part(0)?, part(2)?, part(4)?])
            }
            _ => None,
        }
    }

    /// Written as an array, keeping the alpha of a colour that had one.
    pub fn set_tracer_color(&mut self, color: [u8; 3]) {
        let alpha = lookup(&self.values, TRACER_COLOR)
            .and_then(Value::as_array)
            .and_then(|list| list.get(3))
            .cloned();
        let shares = color.map(|c| number(f64::from(c) / 255.0, COLOR_PLACES));
        let list = shares.into_iter().chain(alpha).collect();
        self.set(TRACER_COLOR, Some(Value::Array(list)));
    }
}
