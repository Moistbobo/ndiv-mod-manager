//! The `items set` keys beyond stats and points: a gun's sounds, what it fires, how it locks on
//! and rides the pylon, and where the hangar puts a gun or shield. Each is named by its path in
//! the file, and an empty value leaves it to the game.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use clap::ValueEnum;
use ndiv_mod_manager::equipment::{self, Document, Kind, ModelSlot, PendingFiles};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{
    Control, FIELDS, FieldSpec, HANGAR_FIELDS, HANGAR_TABS, LOCK_FIELDS, MODEL_SCALE,
    MODEL_SCALE_RANGE, PRIORITY, ProjectileKind, TARGET_CLASSES, TRACER_COLOR, default_picker,
};
use ndiv_mod_manager::sound;
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::tscn::{self, Nose, Picked};
use serde_json::{Value, json};

use crate::Failure;
use crate::items::{SOUND_KEYS, number, numbers, within};

/// Which way the nose of a `.glb` or `.gltf` model points.
#[derive(Clone, Copy, ValueEnum)]
pub enum NoseArg {
    Forward,
    Back,
    Right,
    Left,
    Up,
    Down,
}

impl From<NoseArg> for Nose {
    fn from(nose: NoseArg) -> Self {
        match nose {
            NoseArg::Forward => Self::Forward,
            NoseArg::Back => Self::Back,
            NoseArg::Right => Self::Right,
            NoseArg::Left => Self::Left,
            NoseArg::Up => Self::Up,
            NoseArg::Down => Self::Down,
        }
    }
}

pub struct Settings<'a> {
    pub m: &'a StoreMod,
    pub kind: Kind,
    pub limits: Option<&'a Limits>,
    pub game_dir: Option<&'a Path>,
    /// Every id that `requires_tech` can name.
    pub research: BTreeSet<String>,
    pub nose: Option<Nose>,
    pub force: bool,
    /// The files the changes add to the mod.
    pub files: PendingFiles,
}

impl Settings<'_> {
    /// Makes the change if `key` is one of these settings for this kind of item.
    pub fn change(&mut self, doc: &mut Document, key: &str, value: &str) -> Result<bool, Failure> {
        let gun = self.kind == Kind::Gun;
        // A pauldron rack fires and locks on as a gun does.
        let fires = gun || self.kind == Kind::Rack;
        let set = (!value.is_empty()).then_some(value);
        match key {
            "picker" => self.picker(doc, set)?,
            "requires_tech" => self.requires_tech(doc, set)?,
            "projectile.kind" if fires => projectile_kind(doc, set)?,
            "projectile.tracer.color" if fires => tracer_color(doc, set)?,
            "projectile.model" if fires => self.model(doc, ModelSlot::Projectile, set)?,
            "model" if self.kind == Kind::Rack => self.model(doc, ModelSlot::Rack, set)?,
            "lock.priority" if fires => priority(doc, set)?,
            "pylon" if gun => match set {
                Some(on) => {
                    let on = flag(key, on)?;
                    // A patch writes only a change, and this fills in the whole block.
                    if !doc.is_patch() || on != doc.pylon_on() {
                        doc.set_pylon(on);
                    }
                }
                None => doc.reset(&["pylon"]),
            },
            "pylon.offset" | "pylon.rot" | "pylon.scale" if gun => self.pylon(doc, key, set)?,
            // A rack has no sounds in the window.
            _ if key.starts_with("sound.") && self.kind != Kind::Rack => {
                self.sound(doc, &key["sound.".len()..], set)?
            }
            _ => {
                let fired = FIELDS.iter().chain(MODEL_SCALE).chain(LOCK_FIELDS);
                let found = fired
                    .filter(|_| fires)
                    .chain(HANGAR_FIELDS)
                    .find(|spec| spec.path().join(".") == key);
                let Some(spec) = found else {
                    return Ok(false);
                };
                self.field(doc, spec, key, set)?;
            }
        }
        Ok(true)
    }

    fn field(
        &self,
        doc: &mut Document,
        spec: &FieldSpec,
        key: &str,
        set: Option<&str>,
    ) -> Result<(), Failure> {
        // A key of the file itself is read whatever the item fires, and a patch may set one that
        // the game's gun does not use.
        if !spec.block.is_empty() && (set.is_some() || !doc.is_patch()) {
            fired_by(doc, key, spec.kinds)?;
        }
        let Some(value) = set else {
            doc.reset(&spec.path());
            return Ok(());
        };
        let limit = self.limits.and_then(|l| l.projectile(spec.key));
        let default = limit.and_then(|l| l.default.as_ref());
        if spec.control == Control::Checkbox {
            doc.set_field_flag(spec, flag(key, value)?);
            let default = default.and_then(Value::as_bool).unwrap_or(true);
            doc.drop_default(&spec.path(), |_| default);
            return Ok(());
        }
        let value = number(value)?;
        let (min, max) = field_range(doc, spec, self.limits);
        if max < f64::MAX {
            within(key, value, min, max, self.force)?;
        } else if value < min && !self.force {
            return Err(Failure::new(format!(
                "{key} must be at least {min}, not {value}; --force writes it anyway"
            )));
        }
        doc.set_field_number(spec, value, self.limits);
        let default = default.and_then(Value::as_f64);
        if let Some(default) = default.or((spec.key == "model_scale").then_some(1.0)) {
            doc.drop_default(&spec.path(), |_| default);
        }
        Ok(())
    }

    fn picker(&self, doc: &mut Document, set: Option<&str>) -> Result<(), Failure> {
        let Some(tab) = set else {
            doc.reset(&["picker"]);
            return Ok(());
        };
        if !HANGAR_TABS.contains(&tab) && !self.force {
            return Err(Failure::new(format!("picker is one of {HANGAR_TABS:?}")));
        }
        doc.set_text("picker", tab);
        doc.drop_default(&["picker"], |two_hand| default_picker(self.kind, two_hand));
        Ok(())
    }

    fn requires_tech(&self, doc: &mut Document, set: Option<&str>) -> Result<(), Failure> {
        let Some(id) = set else {
            doc.reset(&["requires_tech"]);
            return Ok(());
        };
        if !self.research.contains(id) && !self.force {
            return Err(Failure::with(
                format!("no research tree has {id:?}; --force writes it anyway"),
                "research",
                json!(self.research),
            ));
        }
        doc.set_text("requires_tech", id);
        Ok(())
    }

    fn pylon(&self, doc: &mut Document, key: &str, set: Option<&str>) -> Result<(), Failure> {
        let path: Vec<&str> = key.split('.').collect();
        let Some(value) = set else {
            doc.reset(&path);
            return Ok(());
        };
        if !doc.pylon_on() {
            return Err(Failure::new(format!("set pylon=true before {key}")));
        }
        let range = match key {
            "pylon.offset" => Limits::pylon_offset_range(self.limits),
            "pylon.rot" => Limits::pylon_rot_range(self.limits),
            _ => Limits::pylon_scale_range(self.limits),
        };
        let values = numbers(value)?;
        for value in &values {
            within(key, *value, *range.start(), *range.end(), self.force)?;
        }
        match (key, values.as_slice()) {
            ("pylon.scale", [scale]) => doc.set_pylon_scale(*scale),
            ("pylon.offset", &[x, y, z]) => doc.set_pylon_offset([x, y, z]),
            ("pylon.rot", &[x, y, z]) => doc.set_pylon_rot([x, y, z]),
            ("pylon.scale", _) => return Err(Failure::new("pylon.scale is one number")),
            _ => return Err(Failure::new(format!("{key} is x,y,z"))),
        }
        Ok(())
    }

    /// A game sound's name, a sound the mod already has, or a file to check and copy in as the
    /// window does.
    fn sound(&mut self, doc: &mut Document, key: &str, set: Option<&str>) -> Result<(), Failure> {
        let known = SOUND_KEYS.contains(&key);
        if !known && !self.force {
            return Err(Failure::new(format!("a sound is one of {SOUND_KEYS:?}")));
        }
        // The game does not read any other key, so there is nothing to check its value against.
        let Some(value) = set.filter(|_| known) else {
            match set {
                // In a patch this takes the change out; an empty sound would take out the game's.
                None => doc.reset(&["sounds", key]),
                Some(value) => doc.set_sound(key, value),
            }
            return Ok(());
        };
        let max_megabytes = self.limits.map(|l| l.sound_megabytes);
        if value.starts_with("res://") {
            let found =
                equipment::sound_bytes(self.m, value, &self.files, self.game_dir, max_megabytes);
            let wrong = match found {
                Ok(Some(_)) => None,
                Ok(None) => Some(format!("{value} is not in the mod or the modding kit")),
                Err(e) => Some(e.to_string()),
            };
            if let Some(wrong) = wrong.filter(|_| !self.force) {
                return Err(Failure::new(format!("{wrong}; --force writes it anyway")));
            }
            doc.set_sound(key, value);
            return Ok(());
        }
        let path = Path::new(value);
        let is_file = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| sound::EXTENSIONS.iter().any(|s| e.eq_ignore_ascii_case(s)));
        if !is_file {
            if let Some(l) = self.limits
                && !l.sounds.iter().any(|s| s == value)
                && !self.force
            {
                return Err(Failure::with(
                    format!(
                        "{value:?} is not a game sound or a .ogg, .wav or .mp3 file; \
                         --force writes it anyway"
                    ),
                    "sounds",
                    json!(l.sounds),
                ));
            }
            doc.set_sound(key, value);
            return Ok(());
        }
        let name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let picked = sound::load(path, max_megabytes)
            .map_err(|why| Failure::new(format!("{name}: {why}")))?;
        let rel = equipment::sound_path(self.m, &self.files, &name, &picked.bytes)?;
        doc.set_sound(key, &format!("res://{rel}"));
        self.files.insert(rel, Arc::new(picked.bytes));
        Ok(())
    }

    /// Converts the picked model and holds it for the save, as the window does.
    fn model(
        &mut self,
        doc: &mut Document,
        slot: ModelSlot,
        set: Option<&str>,
    ) -> Result<(), Failure> {
        let Some(path) = set else {
            // The window's reset goes back to the saved model, which this file still has.
            if slot == ModelSlot::Rack {
                return Err(Failure::new("a rack needs a model"));
            }
            doc.reset_model(slot);
            return Ok(());
        };
        if slot == ModelSlot::Projectile {
            fired_by(doc, "projectile.model", MODEL_SCALE[0].kinds)?;
        }
        let path = Path::new(path);
        let name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let refused = |why: String| Failure::new(format!("{name}: {why}"));
        let bytes = match tscn::load(path).map_err(refused)? {
            Picked::Scene(_) if self.nose.is_some() => {
                return Err(Failure::new("--nose turns a .glb or .gltf, not a .tscn"));
            }
            Picked::Scene(bytes) => bytes,
            Picked::Model(model) => {
                let nose = self.nose.unwrap_or_default();
                let scene = tscn::write(&model, nose, slot.layout()).map_err(refused)?;
                scene.into_bytes()
            }
        };
        if let Some(old) = doc.model(slot).and_then(|m| m.strip_prefix("res://")) {
            self.files.remove(old);
        }
        let rel = equipment::model_path(self.m, &self.files, &name, &bytes)?;
        doc.set_model(slot, &format!("res://{rel}"));
        self.files.insert(rel, Arc::new(bytes));
        Ok(())
    }
}

/// The range the window holds a number of `spec` in; `f64::MAX` where it has no top.
pub fn field_range(doc: &Document, spec: &FieldSpec, limits: Option<&Limits>) -> (f64, f64) {
    let stated = limits.and_then(|l| l.projectile(spec.key));
    let stated = stated.and_then(|l| l.range.as_ref());
    let min = stated.map(|r| *r.start()).filter(|min| *min > f64::MIN);
    let max = stated.map(|r| *r.end()).filter(|max| *max < f64::MAX);
    match spec.key {
        "model_scale" => (*MODEL_SCALE_RANGE.start(), *MODEL_SCALE_RANGE.end()),
        "speed" => (min.unwrap_or(0.0), doc.projectile_top_speed(limits)),
        _ => (min.unwrap_or(0.0), max.unwrap_or(f64::MAX)),
    }
}

fn flag(key: &str, value: &str) -> Result<bool, Failure> {
    value
        .parse()
        .map_err(|_| Failure::new(format!("{key} is true or false")))
}

/// Refuses a setting that what the gun fires does not use.
fn fired_by(doc: &Document, key: &str, kinds: &[ProjectileKind]) -> Result<(), Failure> {
    if doc
        .projectile_kind()
        .is_some_and(|kind| kinds.contains(&kind))
    {
        return Ok(());
    }
    let kinds: Vec<&str> = kinds.iter().map(|k| k.key()).collect();
    Err(Failure::new(format!(
        "{key} is for a projectile.kind of {}",
        kinds.join(", ")
    )))
}

fn projectile_kind(doc: &mut Document, set: Option<&str>) -> Result<(), Failure> {
    let Some(word) = set else {
        doc.reset_projectile_kind();
        return Ok(());
    };
    let kinds = doc.launcher().kinds();
    let kind = ProjectileKind::parse(word).filter(|kind| kinds.contains(kind));
    let kind = kind.ok_or_else(|| {
        let kinds: Vec<&str> = kinds.iter().map(|k| k.key()).collect();
        Failure::new(format!("projectile.kind is one of {kinds:?}"))
    })?;
    doc.set_projectile_kind(kind);
    Ok(())
}

fn tracer_color(doc: &mut Document, set: Option<&str>) -> Result<(), Failure> {
    let Some(value) = set else {
        doc.reset(TRACER_COLOR);
        return Ok(());
    };
    let color = match value.strip_prefix('#') {
        Some(hex) if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
            let part = |from| u8::from_str_radix(&hex[from..from + 2], 16).ok();
            part(0)
                .zip(part(2))
                .zip(part(4))
                .map(|((r, g), b)| [r, g, b])
        }
        Some(_) => None,
        None => {
            let parts: Option<Vec<u8>> = value.split(',').map(|p| p.trim().parse().ok()).collect();
            parts.and_then(|p| <[u8; 3]>::try_from(p).ok())
        }
    };
    let color = color.ok_or_else(|| {
        Failure::new("projectile.tracer.color is #rrggbb or r,g,b, each 0 to 255")
    })?;
    doc.set_tracer_color(color);
    Ok(())
}

/// The classes named go first, and the rest follow in the file's order.
fn priority(doc: &mut Document, set: Option<&str>) -> Result<(), Failure> {
    let Some(value) = set else {
        doc.reset(PRIORITY);
        return Ok(());
    };
    fired_by(doc, "lock.priority", &[ProjectileKind::Missile])?;
    let mut order = Vec::new();
    for class in value.split(',').map(str::trim) {
        if !TARGET_CLASSES.contains(&class) || order.contains(&json!(class)) {
            return Err(Failure::new(format!(
                "lock.priority lists each of {TARGET_CLASSES:?} at most once"
            )));
        }
        order.push(json!(class));
    }
    for class in doc.target_order() {
        if !order.contains(&class) {
            order.push(class);
        }
    }
    doc.set_value(PRIORITY, Some(order.into()));
    doc.drop_default(PRIORITY, |_| TARGET_CLASSES.to_vec());
    Ok(())
}
