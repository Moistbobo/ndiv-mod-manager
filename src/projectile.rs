//! A gun's "projectile" block: what it fires, and its tracer (`mods/MODDING_KIT/MODDING.txt`,
//! "A gun's projectile"). Keys the block has and the editor has no control for are kept as read.

use serde_json::Value;

use crate::equipment::{Document, insert_path, lookup, number};
use crate::limits::Limits;
use crate::text;

const BLOCK: &str = "projectile";
const KIND: &[&str] = &[BLOCK, "kind"];
pub const TRACER_COLOR: &[&str] = &[BLOCK, "tracer", "color"];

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// A number with this many decimal places; 0 is a whole number.
    Number(u8),
    /// A share from 0 to 1, shown as a percentage.
    Percent,
    Checkbox,
}

pub struct FieldSpec {
    /// The path under "projectile", its parts joined by `.`.
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub control: Control,
    /// Where the slider ends when the kit states no range. It limits nothing that is typed.
    pub slider: (f64, f64),
    /// The kinds that use it.
    pub kinds: &'static [ProjectileKind],
}

impl FieldSpec {
    pub fn path(&self) -> Vec<&'static str> {
        std::iter::once(BLOCK).chain(self.key.split('.')).collect()
    }
}

use ProjectileKind::{Beam, Explosive, Missile, Round};

const FLYING: &[ProjectileKind] = &[Round, Explosive, Missile];
const BURSTING: &[ProjectileKind] = &[Explosive, Missile];

macro_rules! fields {
    ($($key:literal $label:ident $help:ident $control:expr, $min:literal $max:literal, $kinds:expr;)*) => {
        &[$(FieldSpec {
            key: $key,
            label: text::$label,
            help: text::$help,
            control: $control,
            slider: ($min, $max),
            kinds: $kinds,
        }),*]
    };
}

pub const FIELDS: &[FieldSpec] = fields! {
    "speed" shot_speed shot_speed_help Control::Number(0), 30.0 1600.0, FLYING;
    "gravity" shot_gravity shot_gravity_help Control::Number(2), 0.0 3.0, FLYING;
    "pierce" shot_pierce shot_pierce_help Control::Number(0), 0.0 20.0, &ProjectileKind::ALL;
    "radius" burst_radius burst_radius_help Control::Number(1), 1.0 60.0, BURSTING;
    "damage" burst_damage burst_damage_help Control::Number(1), 0.0 500.0, BURSTING;
    "falloff" burst_falloff burst_falloff_help Control::Percent, 0.0 1.0, BURSTING;
    "range" beam_range beam_range_help Control::Number(0), 50.0 1600.0, &[Beam];
    "width" beam_width beam_width_help Control::Number(2), 0.1 6.0, &[Beam];
    "accel" missile_accel missile_accel_help Control::Number(0), 10.0 1000.0, &[Missile];
    "launch_speed" missile_launch_speed missile_launch_speed_help Control::Number(0), 10.0 200.0, &[Missile];
    "turn" missile_turn missile_turn_help Control::Number(0), 10.0 720.0, &[Missile];
    "fuel" missile_fuel missile_fuel_help Control::Number(1), 0.5 20.0, &[Missile];
    "arm" missile_arm missile_arm_help Control::Number(0), 0.0 500.0, &[Missile];
    "smoke" missile_smoke missile_smoke_help Control::Checkbox, 0.0 1.0, &[Missile];
    "tracer.width" tracer_width tracer_width_help Control::Number(2), 0.2 5.0, &ProjectileKind::ALL;
    "tracer.length" tracer_length tracer_length_help Control::Number(2), 0.2 10.0, &ProjectileKind::ALL;
};

impl Document {
    /// What the gun fires; a file that does not say fires rounds. `None` for a block or a kind
    /// the editor does not know.
    pub fn projectile_kind(&self) -> Option<ProjectileKind> {
        let Some(block) = self.values.get(BLOCK) else {
            return Some(Round);
        };
        match block.as_object()?.get("kind") {
            None => Some(Round),
            Some(kind) => ProjectileKind::parse(kind.as_str()?),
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
        let word = (kind != Round || games == Some(Round.key())).then(|| kind.key().into());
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
        for spec in FIELDS {
            if spec.kinds.contains(&kind) {
                if let Some(value) = self.aside.shift_remove(spec.key) {
                    insert_path(self.saved_mut(), &spec.path(), value);
                }
            } else if let Some(Value::Object(block)) = self.saved_mut().get_mut(BLOCK)
                && let Some(value) = block.shift_remove(spec.key)
            {
                self.aside.insert(spec.key.into(), value);
            }
        }
        let saved = self.saved_mut();
        if saved
            .get(BLOCK)
            .and_then(Value::as_object)
            .is_some_and(|block| block.is_empty())
        {
            saved.shift_remove(BLOCK);
        }
        self.lay();
    }

    pub fn projectile_number(&self, spec: &FieldSpec) -> Option<f64> {
        lookup(&self.values, &spec.path())?.as_f64()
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
    pub fn set_projectile_number(&mut self, spec: &FieldSpec, value: f64, limits: Option<&Limits>) {
        let value = match spec.key {
            "speed" => value.min(self.projectile_top_speed(limits)),
            _ => value,
        };
        let places = match spec.control {
            Control::Number(places) => places,
            Control::Percent | Control::Checkbox => 4,
        };
        self.set(&spec.path(), Some(number(value, places)));
    }

    pub fn projectile_flag(&self, spec: &FieldSpec) -> Option<bool> {
        lookup(&self.values, &spec.path())?.as_bool()
    }

    pub fn set_projectile_flag(&mut self, spec: &FieldSpec, on: bool) {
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
