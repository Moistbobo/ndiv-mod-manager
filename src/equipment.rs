//! The files of a mod that the editor lists: guns, shields, racks, machines, BETA numbers and
//! patches, and reading, changing and saving them (`mods/MODDING_KIT/README.txt` section 4d). Only
//! the keys the editor knows are ever changed, so model points, heat glow and anything a game
//! update adds survive a save.

mod arms;
mod beta;
mod custom;
mod fcs;
mod form;
mod machine;
mod mounts;
mod pilot_ranks;
mod pylon;
mod research;
mod strain;

pub use arms::{
    ARM_PITCH, ARM_REACH, ARM_STOW, ARM_YAW, AUX_PYLONS, ArmKey, ArmMount, MachineFcs, PYLON_FCS,
    Part,
};
pub use beta::{
    BETA_FILE, BETA_KINDS, BETA_PARTS, BETA_ROUNDS, BETA_SPECS, BetaCard, BetaRanges, BetaSpec,
    BetaUnit, beta_ranges,
};
pub use custom::{
    COCKPIT_OFFSET_RANGE, COCKPIT_VOICES, CUSTOM_BASES, NOZZLE, NozzleSpec, custom_base,
    custom_model_path, custom_tsf, inherited_stats, nozzle_direction, nozzle_turn_axes,
};
pub use fcs::{
    AIMING, CHOOSING, CLASSES, ClassSpec, ClassValue, FCS_FILE, FcsSpec, IdProblem,
    PROFILE_ID_CHARS, STANDARD_PROFILE, fcs_profiles,
};
pub use form::{has_form, inherited_blocks, may_have_form};
pub use machine::{ARMOUR, ARMOUR_PAIRS, DRAG, MOVEMENT, MachineSpec, SidePair, machine_specs};
pub use mounts::{
    MOUNT_OFFSET_RANGE, MOUNT_ROT_RANGE, PAULDRON_MOUNTS, RackMount, Side, gives_rack_mounts,
};
pub use pilot_ranks::{PILOT_CLASSES, PILOT_RANKS_FILE, known_value};
pub use research::{
    DEFAULT_CAP, EARN_KILLS, EARN_OUTCOMES, GRADES, LockTarget, Lockable, Locks, MISSION_IDS,
    PAY_DECIMALS, Problem, RESEARCH_DESC_CHARS, RESEARCH_MAX, RESEARCH_NAME_CHARS, Research,
    SHORT_NAME_CHARS, Tree, add_tree, id_list, lockables, locked_by, research_number,
    research_unlocks, set_lock, trees,
};
pub use strain::{
    BarSpec, KitMove, KitNumber, SERVO_STRAIN_FILE, STRAIN_BAR, STRAIN_JOINTS, StrainKit,
    strain_number,
};

use crate::text;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::archive;
use crate::bounded;
use crate::error::{Error, Result};
use crate::game;
use crate::limits::Limits;
use crate::link;
use crate::manifest::{ManifestEdit, ModManifest};
use crate::model::Source;
use crate::patch;
use crate::projectile::{Launcher, MODEL_SCALE};
use crate::replacement;
use crate::sound;
use crate::store::{ModKind, StoreMod};
use crate::tscn;

/// Sound and model files picked for an item and not yet saved, by their path in the mod. The bytes are
/// shared so that undo snapshots of a draft stay cheap.
pub type PendingFiles = BTreeMap<String, Arc<Vec<u8>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A research tree of the mod's own.
    Research,
    Gun,
    Shield,
    Rack,
    Machine,
    /// Aim profiles for pylon guns.
    Fcs,
    Beta,
    Pilots,
    Strain,
    /// A patch of a file that is none of the above.
    Other,
}

impl Kind {
    /// The kind of a game data path, `data/...`.
    fn of(target: &str) -> Option<Kind> {
        if target == BETA_FILE {
            return Some(Kind::Beta);
        }
        if target == PILOT_RANKS_FILE {
            return Some(Kind::Pilots);
        }
        if target == SERVO_STRAIN_FILE {
            return Some(Kind::Strain);
        }
        if target == FCS_FILE {
            return Some(Kind::Fcs);
        }
        let (folder, file) = target.rsplit_once('/')?;
        if !file.ends_with(".json") {
            return None;
        }
        match folder {
            "data/equipment/guns" => Some(Kind::Gun),
            "data/equipment/shields" => Some(Kind::Shield),
            "data/equipment/racks" => Some(Kind::Rack),
            "data/tsf_stats" => Some(Kind::Machine),
            "data/research" => Some(Kind::Research),
            _ => None,
        }
    }
}

/// One item file in one mod.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemRef {
    pub mod_id: String,
    pub kind: Kind,
    /// `/`-separated path inside the mod.
    pub rel: String,
}

impl ItemRef {
    pub fn is_patch(&self) -> bool {
        patch::target(&self.mod_id, &self.rel).is_some()
    }

    /// The game file this one is or patches: `data/...`.
    pub fn target(&self) -> &str {
        patch::target(&self.mod_id, &self.rel).unwrap_or(&self.rel)
    }

    /// The folder of a custom TSF's `tsf.json`; `None` for any other file.
    pub fn custom_tsf(&self) -> Option<&str> {
        custom_tsf(&self.rel)
    }

    /// Whether it is of a kind that names a model of its own.
    pub fn may_have_model(&self) -> bool {
        matches!(self.kind, Kind::Gun | Kind::Shield | Kind::Rack) || self.custom_tsf().is_some()
    }

    /// The item's id in the game: its file name, or a custom TSF's folder.
    pub fn id(&self) -> &str {
        if let Some(folder) = self.custom_tsf() {
            return folder;
        }
        let target = self.target();
        let file = target.rsplit_once('/').map_or(target, |(_, file)| file);
        file.strip_suffix(".json").unwrap_or(file)
    }
}

/// The files of a mod that the editor lists, in the order of `Kind`.
pub fn items(m: &StoreMod) -> Result<Vec<ItemRef>> {
    let mut found: Vec<ItemRef> = m
        .list_files()?
        .into_iter()
        .filter(|rel| link::is_safe_rel(rel))
        .filter_map(|rel| {
            let kind = match patch::target(&m.manifest.id, &rel) {
                // A patch of the game's tree has no form of its own.
                Some(target) => Kind::of(target)
                    .filter(|kind| *kind != Kind::Research)
                    .unwrap_or(Kind::Other),
                None if custom_tsf(&rel).is_some() => Kind::Machine,
                None => Kind::of(&rel)?,
            };
            Some(ItemRef {
                mod_id: m.manifest.id.clone(),
                kind,
                rel,
            })
        })
        .collect();
    found.sort();
    Ok(found)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Firepower,
    Ammo,
    Handling,
}

/// One entry of a gun's "stats".
#[derive(Debug)]
pub struct StatSpec {
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub group: Group,
    /// Decimal places; 0 is a whole number.
    pub decimals: u8,
    pub help: fn() -> &'static str,
    /// Where the slider ends when the kit can't be read. It limits nothing that is typed.
    pub slider: (f64, f64),
}

macro_rules! stats {
    ($($key:literal $label:ident $help:ident $group:ident $dec:literal $min:literal $max:literal;)*) => {
        &[$(StatSpec {
            key: $key,
            label: text::$label,
            group: Group::$group,
            decimals: $dec,
            help: text::$help,
            slider: ($min, $max),
        }),*]
    };
}

/// The stats the editor shows. Their ranges and defaults are in `Limits`.
pub const STATS: &[StatSpec] = stats! {
    // Four places, so that a rate given in rounds a minute comes back as it was typed.
    "rate" stat_rate stat_rate_help Firepower 4 0.5 40.0;
    "dmg" stat_damage stat_damage_help Firepower 2 0.1 50.0;
    "pellets" stat_pellets stat_pellets_help Firepower 0 1.0 18.0;
    "spread" stat_spread stat_spread_help Firepower 4 0.0 0.05;
    "speed" stat_speed stat_speed_help Firepower 0 200.0 1600.0;
    "pen" stat_penetration stat_penetration_help Firepower 2 0.0 1.0;
    "mag" stat_magazine stat_magazine_help Ammo 0 10.0 5000.0;
    "reload" stat_reload stat_reload_help Ammo 1 0.8 18.0;
    "spares" stat_spares stat_spares_help Ammo 0 0.0 3.0;
    "sway" stat_sway stat_sway_help Handling 2 0.0 3.0;
    "kick" stat_kick stat_kick_help Handling 2 0.0 6.0;
    "bloom_rounds" stat_bloom_rounds stat_bloom_rounds_help Handling 0 1.0 300.0;
    "bloom" stat_bloom stat_bloom_help Handling 1 1.0 15.0;
};

/// The hold points of a two-handed gun, as the kit words them (section 4d), with the example
/// values it gives, which a point starts from when it is first set.
pub struct PointSpec {
    pub key: &'static str,
    pub label: fn() -> &'static str,
    pub help: fn() -> &'static str,
    pub start: [f64; 3],
}

/// The most characters the kit allows in a calibre.
pub const CALIBRE_CHARS: usize = 8;

/// Places of a point's numbers: the kit writes them to one or two.
pub const POINT_DECIMALS: u8 = 2;

/// In the order the game uses them: `two_palm` is read before `two_support`.
pub const HOLD_POINTS: &[PointSpec] = &[
    PointSpec {
        key: "two_palm",
        label: text::point_two_palm,
        help: text::point_two_palm_help,
        start: [0.0, -0.3, -3.3],
    },
    PointSpec {
        key: "two_support",
        label: text::point_two_support,
        help: text::point_two_support_help,
        start: [-0.8, -0.4, -3.0],
    },
    PointSpec {
        key: "two_butt",
        label: text::point_two_butt,
        help: text::point_two_butt_help,
        start: [0.0, 0.62, 6.2],
    },
];

pub const MODES: [&str; 3] = ["AUTO", "SEMI", "BURST"];
/// A shield's styles.
pub const STYLES: [&str; 2] = ["plates", "edged"];

/// Where the game fires alternate fire from. Present only when the gun has it.
pub const MUZZLE2: &str = "muzzle2";
/// Where a newly enabled alternate fire point starts when the gun has no `muzzle` to copy.
pub const MUZZLE2_FALLBACK: [f64; 3] = [0.0, 1.0, -4.0];

/// The models an item file can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelSlot {
    /// What is drawn for each shot of a gun or a rack.
    Projectile,
    /// The rack itself.
    Rack,
}

impl ModelSlot {
    pub const ALL: [Self; 2] = [Self::Projectile, Self::Rack];

    pub fn path(self) -> &'static [&'static str] {
        match self {
            Self::Projectile => &["projectile", "model"],
            Self::Rack => &["model"],
        }
    }

    pub fn layout(self) -> tscn::Layout {
        match self {
            Self::Projectile => tscn::Layout::Single,
            Self::Rack => tscn::Layout::Rack,
        }
    }
}

/// The largest item file the editor reads.
pub const MAX_ITEM_BYTES: u64 = 1024 * 1024;

/// A parsed item file, or a game file with a patch on it. A key is named by its path, such as
/// `["stats", "dmg"]`.
#[derive(Debug, Clone)]
pub struct Document {
    /// What is read: the file, or the game's file with the patch on it.
    pub(crate) values: Map<String, Value>,
    /// `None` for a whole file.
    patched: Option<Patched>,
    /// Projectile and lock settings the picked kind does not use, by their dotted path. A save
    /// leaves them out; they come back if their kind is picked again.
    pub(crate) aside: Map<String, Value>,
    launcher: Launcher,
    /// The stat blocks a custom TSF takes where its `tsf.json` has none. Never saved.
    inherited: Option<Arc<Map<String, Value>>>,
}

/// Equal when a save would write the same, so what is set aside does not count.
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.values == other.values && self.patched == other.patched
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Patched {
    /// The kit's copy of the game's file.
    game: Arc<Map<String, Value>>,
    /// What a save writes. Keys the editor does not know stay as they were read.
    patch: Map<String, Value>,
}

impl Document {
    pub fn parse(bytes: &[u8]) -> std::result::Result<Self, String> {
        Ok(Self {
            values: Self::object(bytes)?,
            patched: None,
            aside: Map::new(),
            launcher: Launcher::Gun,
            inherited: None,
        })
    }

    /// A pauldron rack's file, which fires a missile when it does not say.
    pub fn parse_rack(bytes: &[u8]) -> std::result::Result<Self, String> {
        Ok(Self {
            launcher: Launcher::Rack,
            ..Self::parse(bytes)?
        })
    }

    pub fn launcher(&self) -> Launcher {
        self.launcher
    }

    /// The patch in `bytes` on the game's file. A patch that merges records by id is read as a
    /// plain file instead, as the editor cannot change one.
    pub fn patched(
        game: Arc<Map<String, Value>>,
        bytes: &[u8],
    ) -> std::result::Result<Self, String> {
        let patch = Self::object(bytes)?;
        if patch::merges_by_id(&patch) {
            return Self::parse(bytes);
        }
        let mut doc = Self {
            values: Map::new(),
            patched: Some(Patched { game, patch }),
            aside: Map::new(),
            launcher: Launcher::Gun,
            inherited: None,
        };
        doc.lay();
        Ok(doc)
    }

    fn object(bytes: &[u8]) -> std::result::Result<Map<String, Value>, String> {
        if bytes.len() as u64 > MAX_ITEM_BYTES {
            return Err(text::file_too_large(MAX_ITEM_BYTES));
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        match serde_json::from_slice(bytes) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err(text::not_json_object().into()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Tab-indented, like the game's own files.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let tabs = serde_json::ser::PrettyFormatter::with_indent(b"\t");
        let mut ser = serde_json::Serializer::with_formatter(&mut out, tabs);
        self.patched
            .as_ref()
            .map_or(&self.values, |p| &p.patch)
            .serialize(&mut ser)
            .expect("a JSON map always serialises");
        out.push(b'\n');
        out
    }

    /// Whether this is a patch on a game file.
    pub fn is_patch(&self) -> bool {
        self.patched.is_some()
    }

    /// The game's file that the patch is on.
    pub fn game(&self) -> Option<&Arc<Map<String, Value>>> {
        self.patched.as_ref().map(|p| &p.game)
    }

    /// Whether this is a patch with no keys.
    pub fn changes_nothing(&self) -> bool {
        self.patched.as_ref().is_some_and(|p| p.patch.is_empty())
    }

    /// Whether the file, or the patch, has the key.
    pub fn is_set(&self, path: &[&str]) -> bool {
        match &self.patched {
            // A patch that replaces or removes an outer key changes all that was in it.
            Some(p) => replaced_above(&p.patch, path).is_some() || lookup(&p.patch, path).is_some(),
            None => lookup(&self.values, path).is_some(),
        }
    }

    /// What the game's file says at the key; `None` for a whole file.
    pub fn game_value(&self, path: &[&str]) -> Option<&Value> {
        lookup(&self.patched.as_ref()?.game, path)
    }

    /// Takes the key out, so that the game's value applies.
    pub fn reset(&mut self, path: &[&str]) {
        match &mut self.patched {
            Some(p) => {
                unpatch(&mut p.patch, path);
                self.lay();
            }
            None => {
                remove_path(&mut self.values, path);
            }
        }
    }

    /// For a key the game's file leaves out: takes it from the patch when it is set to the
    /// default that the game then uses. `default_for` is asked for one hand and for two, and a
    /// value stays unless both match, so that changing hands does not change it.
    pub fn drop_default<V: Into<Value>>(&mut self, path: &[&str], default_for: impl Fn(bool) -> V) {
        let Some(p) = &self.patched else {
            return;
        };
        if lookup(&p.game, path).is_none()
            && lookup(&p.patch, path).is_some_and(|set| {
                [false, true]
                    .into_iter()
                    .all(|two_hand| patch::same(set, &default_for(two_hand).into()))
            })
        {
            self.reset(path);
        }
    }

    pub fn text(&self, key: &str) -> &str {
        self.values.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn set_text(&mut self, key: &str, text: &str) {
        let empty = text.is_empty() && self.is_patch() && self.game_value(&[key]).is_none();
        self.set(&[key], (!empty).then(|| text.into()));
    }

    pub fn two_hand(&self) -> bool {
        self.values
            .get("points")
            .and_then(|p| p.get("two_hand"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// The point a freshly enabled alternate fire starts from: the main muzzle when the
    /// gun has one, so it fires from the barrel area until it is moved to the second barrel.
    pub fn default_muzzle2(&self) -> [f64; 3] {
        self.point("muzzle").unwrap_or(MUZZLE2_FALLBACK)
    }

    /// Whether it has a second barrel, which gives it alternate fire.
    pub fn has_cannon(&self) -> bool {
        self.values
            .get("points")
            .and_then(|p| p.get(MUZZLE2))
            .is_some()
    }

    /// Writes `points.two_hand`. One hand is the game's default, so it is left out.
    pub fn set_two_hand(&mut self, two_hand: bool) {
        const PATH: &[&str] = &["points", "two_hand"];
        if two_hand == self.two_hand() {
            return;
        }
        if !self.is_patch() {
            return self.set(PATH, two_hand.then_some(Value::Bool(true)));
        }
        let games = self.game_value(PATH).and_then(Value::as_bool);
        if two_hand == games.unwrap_or(false) {
            self.reset(PATH);
        } else {
            self.set(PATH, Some(Value::Bool(two_hand)));
        }
    }

    /// The calibre the LORE HUD shows (0.7.8): a number such as 57, or up to eight characters.
    pub fn calibre(&self) -> Option<String> {
        match self.values.get("calibre")? {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// Whole digits are written as a number, as the kit does; anything else as text. Empty
    /// removes it, so the HUD shows 36mm.
    pub fn set_calibre(&mut self, calibre: &str) {
        let calibre: String = calibre.trim().chars().take(CALIBRE_CHARS).collect();
        let value = if calibre.is_empty() {
            None
        } else if calibre.chars().all(|c| c.is_ascii_digit()) {
            calibre.parse::<u64>().ok().map(Value::from)
        } else {
            Some(Value::from(calibre))
        };
        self.set(&["calibre"], value);
    }

    /// A three-number entry of `points`; `None` when the file leaves it to the game.
    pub fn point(&self, key: &str) -> Option<[f64; 3]> {
        three(self.values.get("points")?.get(key)?)
    }

    /// `None` removes the entry, so the game's own hold applies.
    pub fn set_point(&mut self, key: &str, point: Option<[f64; 3]>) {
        self.set(&["points", key], point.map(point_value));
    }

    /// Where a rack's missiles leave; `None` when the file leaves it to the game.
    pub fn muzzle(&self) -> Option<[f64; 3]> {
        three(self.values.get("muzzle")?)
    }

    pub fn set_muzzle(&mut self, muzzle: Option<[f64; 3]>) {
        self.set(&["muzzle"], muzzle.map(point_value));
    }

    /// Whether the file says where the left hand and the shoulder butt go on a two-handed gun.
    /// The left hand is placed by `two_support` or, from 0.7.8, `two_palm`.
    pub fn places_second_hand(&self) -> bool {
        let has = |key| self.values.get("points").and_then(|p| p.get(key)).is_some();
        (has("two_support") || has("two_palm")) && has("two_butt")
    }

    /// `None` when the file leaves the stat to the game.
    pub fn stat(&self, key: &str) -> Option<f64> {
        self.values.get("stats")?.get(key)?.as_f64()
    }

    /// `None` removes the stat, so the game's own value applies.
    pub fn set_stat(&mut self, spec: &StatSpec, value: Option<f64>) {
        self.set(
            &["stats", spec.key],
            value.map(|v| number(v, spec.decimals)),
        );
    }

    /// What the game will use: the file's number or its default, after the range and, for the
    /// rate, the limit on projectiles a second. `None` when only the game knows.
    pub fn effective(&self, key: &str, limits: Option<&Limits>) -> Option<f64> {
        let value = |key: &str| {
            let Some(limit) = limits.map(|l| l.stat(key)) else {
                return self.stat(key);
            };
            let asked = self.stat(key);
            let asked = asked.unwrap_or_else(|| limit.default_for(self.two_hand()));
            Some(asked.clamp(limit.min, limit.max))
        };
        match (key, limits) {
            ("rate", Some(l)) => {
                Some(value("rate")?.min(l.projectiles_per_second / value("pellets")?))
            }
            _ => value(key),
        }
    }

    /// The fire selector's positions, `None` for the game's default.
    pub fn modes(&self) -> Option<Vec<String>> {
        let list = self.values.get("modes")?.as_array()?;
        Some(
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
        )
    }

    /// The positions of a file that names none.
    pub fn default_modes(&self, limits: Option<&Limits>) -> Vec<String> {
        Self::default_modes_for(self.two_hand(), limits)
    }

    pub fn default_modes_for(two_hand: bool, limits: Option<&Limits>) -> Vec<String> {
        let own = |modes: &[&str]| modes.iter().map(|m| (*m).to_owned()).collect();
        match limits {
            _ if two_hand => own(&MODES[..2]),
            Some(l) => l.default_modes.clone(),
            None => own(&MODES),
        }
    }

    pub fn set_modes(&mut self, modes: Option<Vec<String>>) {
        self.set(&["modes"], modes.map(Value::from));
    }

    pub fn scope(&self) -> Option<Vec<f64>> {
        let list = self.values.get("scope")?.as_array()?;
        Some(list.iter().filter_map(Value::as_f64).collect())
    }

    pub fn set_scope(&mut self, levels: Option<Vec<f64>>) {
        let value = levels.map(|l| Value::Array(l.into_iter().map(|v| number(v, 1)).collect()));
        self.set(&["scope"], value);
    }

    /// Every sound the file names, as `(key, sound)`.
    pub fn sounds(&self) -> impl Iterator<Item = (&str, &str)> {
        let sounds = self.values.get("sounds").and_then(Value::as_object);
        sounds
            .into_iter()
            .flatten()
            .filter_map(|(key, sound)| Some((key.as_str(), sound.as_str()?)))
    }

    pub fn model(&self, slot: ModelSlot) -> Option<&str> {
        lookup(&self.values, slot.path())?.as_str()
    }

    pub fn set_model(&mut self, slot: ModelSlot, model: &str) {
        self.set(slot.path(), Some(model.into()));
    }

    /// Takes a model out. A projectile's size goes with its model.
    pub fn reset_model(&mut self, slot: ModelSlot) {
        self.reset(slot.path());
        if slot == ModelSlot::Projectile {
            self.reset(&MODEL_SCALE[0].path());
        }
    }

    pub fn sound(&self, key: &str) -> Option<&str> {
        self.values.get("sounds")?.get(key)?.as_str()
    }

    /// An empty name removes the sound.
    pub fn set_sound(&mut self, key: &str, sound: &str) {
        let value = (!sound.is_empty()).then(|| Value::from(sound));
        self.set(&["sounds", key], value);
    }

    pub fn integer(&self, key: &str) -> Option<i64> {
        let v = self.values.get(key)?;
        v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))
    }

    pub fn float(&self, key: &str) -> Option<f64> {
        self.values.get(key)?.as_f64()
    }

    pub fn set_integer(&mut self, key: &str, value: i64) {
        self.set(&[key], Some(value.into()));
    }

    pub fn set_float(&mut self, key: &str, value: f64) {
        self.set(&[key], Some(number(value, 2)));
    }

    /// Writes a value, or with `None` removes it. In a patch, the game's own value is left out,
    /// and removing what the game's file has takes a `null`.
    pub(crate) fn set(&mut self, path: &[&str], value: Option<Value>) {
        let Some(p) = &mut self.patched else {
            match value {
                Some(value) => insert_path(&mut self.values, path, value),
                None => {
                    remove_path(&mut self.values, path);
                }
            }
            return;
        };
        let games = lookup(&p.game, path);
        match value {
            Some(value) if games.is_some_and(|g| patch::same(g, &value)) => {
                unpatch(&mut p.patch, path)
            }
            Some(value) => insert_path(&mut p.patch, path, value),
            None if games.is_some() => insert_path(&mut p.patch, path, Value::Null),
            None => unpatch(&mut p.patch, path),
        }
        self.lay();
    }

    /// What a save writes: the file, or the patch. A change to a patch needs `lay` after it.
    pub(crate) fn saved_mut(&mut self) -> &mut Map<String, Value> {
        match &mut self.patched {
            Some(p) => &mut p.patch,
            None => &mut self.values,
        }
    }

    /// Reads the patch on the game's file again, after a change to it.
    pub(crate) fn lay(&mut self) {
        if let Some(p) = &self.patched {
            self.values = (*p.game).clone();
            patch::merge(&mut self.values, &p.patch);
        }
    }
}

/// Rounded to `decimals`, and written without a fraction when it has none.
fn short_number(value: f64, decimals: u8) -> Value {
    let rounded = number(value, decimals);
    let whole = rounded.as_f64().filter(|v| v.fract() == 0.0);
    whole.map_or(rounded, |v| Value::from(v as i64))
}

/// `values` as `write` puts each, but one equal to the number stored in its place stays as the
/// file has it.
fn changed_numbers(values: &[f64], stored: Option<&Value>, write: impl Fn(f64) -> Value) -> Value {
    let stored = stored
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let kept = |i: usize, v: f64| stored.get(i).filter(|old| old.as_f64() == Some(v)).cloned();
    let values = values.iter().enumerate();
    Value::Array(
        values
            .map(|(i, &v)| kept(i, v).unwrap_or_else(|| write(v)))
            .collect(),
    )
}

/// Three numbers, as a point is written.
fn three(value: &Value) -> Option<[f64; 3]> {
    match value.as_array()?.as_slice() {
        [x, y, z] => Some([x.as_f64()?, y.as_f64()?, z.as_f64()?]),
        _ => None,
    }
}

fn point_value(point: [f64; 3]) -> Value {
    Value::Array(point.iter().map(|v| number(*v, POINT_DECIMALS)).collect())
}

pub(crate) fn lookup<'a>(map: &'a Map<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    rest.iter()
        .try_fold(map.get(*first)?, |value, key| value.get(key))
}

pub(crate) fn insert_path(map: &mut Map<String, Value>, path: &[&str], value: Value) {
    match path {
        [] => unreachable!("a key path has a key"),
        [key] => {
            map.insert((*key).into(), value);
        }
        [outer, rest @ ..] => {
            let entry = map.entry(*outer).or_insert(Value::Null);
            if !entry.is_object() {
                *entry = Value::Object(Map::new());
            }
            if let Value::Object(inner) = entry {
                insert_path(inner, rest, value);
            }
        }
    }
}

/// How many keys of `path` lead to an outer key that holds something other than an object.
fn replaced_above(map: &Map<String, Value>, path: &[&str]) -> Option<usize> {
    (1..path.len()).find(|&len| lookup(map, &path[..len]).is_some_and(|v| !v.is_object()))
}

/// Takes a key out of a patch. An outer key that replaces or removes the game's goes as a whole.
fn unpatch(patch: &mut Map<String, Value>, path: &[&str]) {
    let len = replaced_above(patch, path).unwrap_or(path.len());
    remove_path(patch, &path[..len]);
}

/// Removes at a path, and drops each outer key that this empties. Returns whether it was there.
pub(crate) fn remove_path(map: &mut Map<String, Value>, path: &[&str]) -> bool {
    match path {
        [] => false,
        [key] => map.shift_remove(*key).is_some(),
        [outer, rest @ ..] => {
            let Some(Value::Object(inner)) = map.get_mut(*outer) else {
                return false;
            };
            let removed = remove_path(inner, rest);
            if removed && inner.is_empty() {
                map.shift_remove(*outer);
            }
            removed
        }
    }
}

/// Rounded to `decimals`, and written as a whole number when there are none.
pub fn number(value: f64, decimals: u8) -> Value {
    let scale = 10f64.powi(decimals.into());
    let rounded = (value * scale).round() / scale;
    if decimals == 0 {
        Value::from(rounded as i64)
    } else {
        Value::from(rounded)
    }
}

/// The game's gun, shield, machine, pilot class and BETA class files, as the modding kit has them,
/// by their path `data/...`. The kit leaves some of the game's files out; the editor has no values
/// to show for those, except the s94, which gets an empty one.
pub fn game_files(game_dir: &Path) -> BTreeMap<String, Arc<Map<String, Value>>> {
    let kit = game::modding_kit_files(game_dir);
    let mut found = BTreeMap::new();
    let read = |path: &Path| {
        let bytes = bounded::read_file(path, MAX_ITEM_BYTES).ok()?;
        Some(Arc::new(Document::parse(&bytes).ok()?.values))
    };
    for single in [PILOT_RANKS_FILE, BETA_FILE] {
        if let Some(file) = read(&kit.join(single)) {
            found.insert(single.to_owned(), file);
        }
    }
    for folder in [
        "data/equipment/guns",
        "data/equipment/shields",
        "data/tsf_stats",
    ] {
        let Ok(entries) = fs::read_dir(kit.join(folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !link::is_plain_name(&name) || !name.ends_with(".json") {
                continue;
            }
            if let Some(file) = read(&entry.path()) {
                found.insert(format!("{folder}/{name}"), file);
            }
        }
    }
    // MODDING.txt: the game ships s94.json and pylon_fcs.json, so they can be patched, but the
    // kit has no copy of either.
    if found.keys().any(|path| path.starts_with("data/tsf_stats/")) {
        for unshipped in ["data/tsf_stats/s94.json", FCS_FILE] {
            found.entry(unshipped.to_owned()).or_default();
        }
    }
    found
}

/// The game file a patch is on, for a kind that has a patch form, when `game_files` has it.
pub fn game_file<'a>(
    item: &ItemRef,
    game_files: &'a BTreeMap<String, Arc<Map<String, Value>>>,
) -> Option<&'a Arc<Map<String, Value>>> {
    let formed = matches!(
        item.kind,
        Kind::Gun | Kind::Shield | Kind::Machine | Kind::Fcs | Kind::Beta
    );
    (item.is_patch() && formed).then(|| game_files.get(item.target()))?
}

/// The item's file, on the game's file when it is a patch of one of `game_files`.
pub fn parse_item(
    item: &ItemRef,
    bytes: &[u8],
    game_files: &BTreeMap<String, Arc<Map<String, Value>>>,
) -> std::result::Result<Document, String> {
    match game_file(item, game_files) {
        Some(game) => Document::patched(game.clone(), bytes),
        None if item.kind == Kind::Rack => Document::parse_rack(bytes),
        None => Document::parse(bytes),
    }
}

/// The game files a new patch can be of, given the kit's copies in `game_files`. The pilot
/// classes and the servo strain need no copy.
pub fn patch_targets(game_files: &BTreeMap<String, Arc<Map<String, Value>>>) -> BTreeSet<String> {
    let mut targets: BTreeSet<String> = game_files.keys().cloned().collect();
    targets.extend([PILOT_RANKS_FILE, SERVO_STRAIN_FILE].map(str::to_owned));
    // The game ships it, so it can be patched without a copy in the kit.
    if !game_files.is_empty() {
        targets.insert(FCS_FILE.to_owned());
    }
    targets
}

/// Adds an empty patch of the game file `target` to the mod. A patch that is there is kept.
pub fn add_patch(m: &StoreMod, target: &str) -> Result<ItemRef> {
    let rel = format!("patches/{}/{target}", m.manifest.id);
    if !link::is_safe_rel(&rel) || patch::target(&m.manifest.id, &rel).is_none() {
        return Err(link::unsafe_path(&m.path, &rel));
    }
    let item = |rel: String| ItemRef {
        mod_id: m.manifest.id.clone(),
        kind: Kind::of(target).unwrap_or(Kind::Other),
        rel,
    };
    // Windows takes two cases of a name for one file.
    if let Some(there) = m
        .list_files()?
        .into_iter()
        .find(|file| file.eq_ignore_ascii_case(&rel))
    {
        return Ok(item(there));
    }
    let empty = Document::parse(b"{}").map_err(Error::Manifest)?;
    let mut changes = Changes::default();
    changes.put.insert(rel.clone(), empty.to_bytes());
    apply(m, &changes, &rel)?;
    Ok(item(rel))
}

/// Whether the editor can take the file out of its mod: what Add… makes. A mod's whole item files
/// are its own content.
pub fn removable(item: &ItemRef) -> bool {
    item.is_patch() || item.kind == Kind::Research
}

/// Takes a patch or a research tree out of a mod. A tree that items still unlock from stays.
pub fn remove_item(m: &StoreMod, item: &ItemRef) -> Result<()> {
    if !removable(item) {
        return Err(link::unsafe_path(&m.path, &item.rel));
    }
    if item.target().starts_with("data/research/") {
        let tree = Document::parse(&read(m, &item.rel)?).ok();
        let nodes: BTreeSet<&str> = tree
            .iter()
            .flat_map(|tree| tree.entries("nodes"))
            .filter_map(|node| node.get("id")?.as_str())
            .collect();
        let locked = lockables(m, &BTreeMap::new())?
            .into_iter()
            .filter(|l| l.tech.as_deref().is_some_and(|tech| nodes.contains(tech)))
            .count();
        if locked > 0 {
            return Err(Error::UserFile(text::tree_still_unlocks(locked)));
        }
    }
    let mut changes = Changes::default();
    changes.remove.insert(item.rel.clone());
    apply(m, &changes, &item.rel)
}

/// The bytes of a picture or sound that replaces one of the game's.
pub fn read_media(m: &StoreMod, rel: &str) -> Result<Vec<u8>> {
    if !link::is_safe_rel(rel) {
        return Err(link::unsafe_path(&m.path, rel));
    }
    let max_bytes = replacement::MAX_FILE_BYTES;
    read_bounded(m, rel, max_bytes, |path| Error::TooLarge {
        path: path.to_path_buf(),
        max_bytes,
    })
}

/// The mod's files that replace one of `media`, the paths the game lets a mod replace.
pub fn replaced_files(m: &StoreMod, media: &BTreeSet<String>) -> Result<Vec<String>> {
    let mut found = m.list_files()?;
    found.retain(|file| media.contains(file));
    found.sort();
    Ok(found)
}

/// Puts a plain file into the mod at the game path `rel` it replaces. The first file it
/// overwrites there is kept in the backups.
pub fn replace_file(m: &StoreMod, rel: &str, bytes: Vec<u8>, backups: &Backups) -> Result<()> {
    if !link::is_safe_rel(rel) {
        return Err(link::unsafe_path(&m.path, rel));
    }
    let files = m.list_files()?;
    let export = format!("{rel}.import");
    if files.iter().any(|f| f.eq_ignore_ascii_case(&export)) {
        return Err(Error::UserFile(text::replacement_has_export(rel)));
    }
    if let Some(there) = files.iter().find(|f| f.eq_ignore_ascii_case(rel)) {
        let original = backups.path_for(&m.manifest.id, rel, "orig")?;
        if !original.exists() {
            backups.write_backup(&m.manifest.id, rel, "orig", &read_media(m, there)?)?;
        }
    }
    let mut changes = Changes::default();
    changes.put.insert(rel.into(), bytes);
    apply(m, &changes, rel)
}

/// The item file's bytes as they are in the mod now.
pub fn read(m: &StoreMod, rel: &str) -> Result<Vec<u8>> {
    if !link::is_safe_rel(rel) {
        return Err(link::unsafe_path(&m.path, rel));
    }
    read_bounded(m, rel, MAX_ITEM_BYTES, |path| Error::TooLarge {
        path: path.to_path_buf(),
        max_bytes: MAX_ITEM_BYTES,
    })
}

/// Reads `rel` from a folder or a zip, stopping at `max_bytes`. `too_large` names the error.
fn read_bounded(
    m: &StoreMod,
    rel: &str,
    max_bytes: u64,
    too_large: impl Fn(&Path) -> Error,
) -> Result<Vec<u8>> {
    match m.kind {
        ModKind::Folder => {
            let path = link::confined_rel(&m.path, rel)?;
            bounded::read_file(&path, max_bytes).map_err(|source| {
                if bounded::is_too_large(&source) {
                    too_large(&path)
                } else {
                    Error::Io { path, source }
                }
            })
        }
        ModKind::Zip => {
            let zip_err = |source| Error::Zip {
                path: m.path.clone(),
                source,
            };
            let mut zip = archive::open(&m.path)?;
            let mut entry = zip.by_name(rel).map_err(zip_err)?;
            archive::read_entry(&mut entry, max_bytes).map_err(|error| match error {
                archive::ReadError::TooBig { .. } => too_large(&m.path),
                archive::ReadError::NotAFile => Error::ZipLimit {
                    path: m.path.clone(),
                    reason: text::zip_not_a_file(rel),
                },
                archive::ReadError::Io(source) => Error::Io {
                    path: m.path.clone(),
                    source,
                },
            })
        }
    }
}

/// The path a `res://` name stands for. The name comes from a mod, so one that would lead out of
/// its folder is refused.
fn mod_path(name: &str) -> Option<&str> {
    let rel = name.strip_prefix("res://")?;
    link::is_safe_rel(rel).then_some(rel)
}

/// How many bytes `rel` takes in the mod, from the folder metadata or the zip header.
fn size_in_mod(m: &StoreMod, rel: &str) -> Result<u64> {
    match m.kind {
        ModKind::Folder => {
            let path = link::confined_rel(&m.path, rel)?;
            fs::metadata(&path)
                .map(|meta| meta.len())
                .map_err(Error::io(path))
        }
        ModKind::Zip => {
            let zip_err = |source| Error::Zip {
                path: m.path.clone(),
                source,
            };
            let mut zip = archive::open(&m.path)?;
            let entry = zip.by_name(rel).map_err(zip_err)?;
            Ok(entry.size())
        }
    }
}

/// The bytes of the sound file an item names: one picked and not yet saved, else the mod's, else
/// one in the modding kit. `None` for the game's own sounds, which only the game can read.
pub fn sound_bytes(
    m: &StoreMod,
    sound: &str,
    pending: &PendingFiles,
    game_dir: Option<&Path>,
    max_megabytes: Option<u64>,
) -> Result<Option<Vec<u8>>> {
    let Some(rel) = mod_path(sound) else {
        return Ok(None);
    };
    let limit = sound::max_bytes(max_megabytes);
    if let Some(bytes) = pending.get(rel) {
        if bytes.len() as u64 > limit {
            return Err(Error::UserFile(sound::too_big_message(
                bytes.len() as u64,
                max_megabytes,
            )));
        }
        return Ok(Some(bytes.as_ref().clone()));
    }
    if m.list_files()?.iter().any(|f| f == rel) {
        let size = size_in_mod(m, rel)?;
        if size > limit {
            return Err(Error::UserFile(sound::too_big_message(size, max_megabytes)));
        }
        return read_bounded(m, rel, limit, |_| {
            Error::UserFile(sound::too_big_message(
                limit.saturating_add(1),
                max_megabytes,
            ))
        })
        .map(Some);
    }
    let Some(games) = game_dir.map(|d| game::modding_kit_files(d).join(rel)) else {
        return Ok(None);
    };
    if !games.is_file() {
        return Ok(None);
    }
    let max = replacement::MAX_FILE_BYTES;
    bounded::read_file(&games, max).map(Some).map_err(|e| {
        if !bounded::is_too_large(&e) {
            return Error::io(games.clone())(e);
        }
        let size = fs::metadata(&games).map_or(max.saturating_add(1), |m| m.len());
        Error::UserFile(sound::too_big_message(size, Some(max / (1024 * 1024))))
    })
}

/// The `.glb` an item's "model" names: the mod's own, else the game's copy in the modding kit.
/// A mod that ships only Godot's imported copy of its own gives that. `None` when there is none.
pub fn model_source(m: &StoreMod, model: &str, game_dir: Option<&Path>) -> Result<Option<Source>> {
    let Some(rel) = mod_path(model) else {
        return Ok(None);
    };
    let own = match m.kind {
        ModKind::Folder => link::confined_rel(&m.path, rel)
            .ok()
            .filter(|p| p.is_file())
            .map(Source::File),
        ModKind::Zip => m
            .list_files()?
            .iter()
            .any(|f| f == rel)
            .then(|| Source::Zipped {
                zip: m.path.clone(),
                entry: rel.to_owned(),
            }),
    };
    let own = match own {
        Some(source) => Some(source),
        None => imported_source(m, rel)?,
    };
    Ok(own.or_else(|| {
        let games = game::modding_kit_files(game_dir?).join(rel);
        games.is_file().then_some(Source::File(games))
    }))
}

/// A rack whose model is a Godot scene, which the preview can't read.
pub fn has_scene_model(item: &ItemRef, doc: &Document) -> bool {
    item.kind == Kind::Rack && !doc.text("model").to_ascii_lowercase().ends_with(".glb")
}

/// The model that an item which `may_have_model` names in `doc`. `None` for a patch that was not
/// read on the game's file, or when neither the mod nor the modding kit has the `.glb`.
pub fn item_model(
    m: &StoreMod,
    item: &ItemRef,
    doc: &Document,
    game_dir: Option<&Path>,
) -> Result<Option<Source>> {
    if item.is_patch() != doc.is_patch() || has_scene_model(item, doc) {
        return Ok(None);
    }
    let model = doc.text("model");
    match item.custom_tsf() {
        // The game reads it from beside the tsf.json, never from its own files.
        Some(folder) => model_source(m, &custom_model_path(folder, model), None),
        None => model_source(m, model, game_dir),
    }
}

/// The mod's `.import` file for a model says where Godot put it.
fn imported_source(m: &StoreMod, rel: &str) -> Result<Option<Source>> {
    let import = format!("{rel}.import");
    let file = match m.kind {
        ModKind::Folder => link::confined_rel(&m.path, &import)
            .ok()
            .filter(|p| p.is_file()),
        ModKind::Zip => m.list_files()?.contains(&import).then(|| m.path.clone()),
    };
    Ok(file.map(|file| Source::Imported {
        file,
        root: m.path.clone(),
        model: rel.to_owned(),
    }))
}

/// The folders for what the editor adds. Everything under them is the editor's to remove.
const SOUNDS_FOLDER: &str = "editor_sounds";
const MODELS_FOLDER: &str = "editor_models";

fn editor_folder(mod_id: &str, folder: &str) -> String {
    format!("assets/mods/{mod_id}/{folder}/")
}

/// The path in the mod for a picked file: its own name, numbered if a different file has it.
/// `pending` holds the files picked for this item and not yet saved.
fn picked_path(
    m: &StoreMod,
    pending: &PendingFiles,
    folder: &str,
    name: &str,
    bytes: &[u8],
) -> Result<String> {
    let folder = editor_folder(&m.manifest.id, folder);
    let in_mod: BTreeSet<String> = m.list_files()?.into_iter().collect();
    let mut n = 1;
    loop {
        let rel = format!("{folder}{}", sound::safe_name(name, n));
        let free = match pending.get(&rel) {
            Some(other) => other.as_slice() == bytes,
            None => {
                !in_mod.contains(&rel)
                    || size_in_mod(m, &rel)? == bytes.len() as u64
                        && read_bounded(m, &rel, bytes.len() as u64, |path| Error::TooLarge {
                            path: path.to_path_buf(),
                            max_bytes: bytes.len() as u64,
                        })? == bytes
            }
        };
        if free {
            return Ok(rel);
        }
        n += 1;
    }
}

pub fn sound_path(
    m: &StoreMod,
    pending: &PendingFiles,
    name: &str,
    bytes: &[u8],
) -> Result<String> {
    picked_path(m, pending, SOUNDS_FOLDER, name, bytes)
}

/// Where a scene made from the picked file `name` goes.
pub fn model_path(
    m: &StoreMod,
    pending: &PendingFiles,
    name: &str,
    bytes: &[u8],
) -> Result<String> {
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    picked_path(m, pending, MODELS_FOLDER, &format!("{stem}.tscn"), bytes)
}

/// Files to put into a mod and to take out of it.
#[derive(Debug, Default)]
struct Changes {
    put: BTreeMap<String, Vec<u8>>,
    remove: BTreeSet<String>,
}

/// Every `res://` file an item file names in its mod, under whatever key, so that one named by
/// hand is not removed either. `None` when it can't be read.
fn named_files(bytes: &[u8]) -> Option<Vec<String>> {
    fn collect(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(name) => out.extend(mod_path(name).map(str::to_owned)),
            Value::Array(list) => list.iter().for_each(|value| collect(value, out)),
            Value::Object(map) => map.values().for_each(|value| collect(value, out)),
            _ => {}
        }
    }
    let doc = Document::parse(bytes).ok()?;
    let mut out = Vec::new();
    doc.values
        .values()
        .for_each(|value| collect(value, &mut out));
    Some(out)
}

/// What saving `new` as `item` does to the mod: the item file, the files it now names, and the
/// removal of files the editor added that no item names any more. `originals` are the item files
/// a restore can bring back, so their files stay too.
fn changes(
    m: &StoreMod,
    item: &ItemRef,
    new: &[u8],
    files: &PendingFiles,
    originals: &[Vec<u8>],
) -> Result<Changes> {
    let folders =
        [SOUNDS_FOLDER, MODELS_FOLDER].map(|folder| editor_folder(&m.manifest.id, folder));
    let mut named = BTreeSet::new();
    // An item file that can't be read might name any of them, so then none is removed.
    let mut all_read = true;
    for other in items(m)? {
        let bytes = if other.rel == item.rel {
            new.to_vec()
        } else {
            read(m, &other.rel)?
        };
        match named_files(&bytes) {
            Some(files) => named.extend(files),
            None => all_read = false,
        }
    }
    named.extend(originals.iter().filter_map(|o| named_files(o)).flatten());
    let mut changes = Changes::default();
    changes.put.insert(item.rel.clone(), new.to_vec());
    for (rel, bytes) in files {
        if named.contains(rel) && link::is_safe_rel(rel) {
            changes.put.insert(rel.clone(), bytes.as_ref().clone());
        }
    }
    if all_read {
        changes.remove = m
            .list_files()?
            .into_iter()
            .filter(|f| folders.iter().any(|d| f.starts_with(d)) && !named.contains(f))
            .collect();
    }
    Ok(changes)
}

/// Writes a file, or a zip, beside `target` and renames it over, so a crash leaves one or the
/// other. The temporary name ends in neither .zip nor .json, so nothing takes it for a mod or an
/// item.
fn replace(target: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    if link::is_reparse_or_symlink(target) {
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return Err(link::unsafe_path(target.parent().unwrap_or(target), &name));
    }
    let mut tmp = target.to_path_buf().into_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    link::clear_tmp(&tmp)?;
    let result = write(&tmp).and_then(|()| fs::rename(&tmp, target).map_err(Error::io(target)));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn parent_rel(rel: &str) -> Option<&str> {
    rel.rsplit_once('/').map(|(dir, _)| dir)
}

fn apply(m: &StoreMod, changes: &Changes, item: &str) -> Result<()> {
    for rel in changes
        .put
        .keys()
        .map(String::as_str)
        .chain(changes.remove.iter().map(String::as_str))
        .chain(std::iter::once(item))
    {
        if !link::is_safe_rel(rel) {
            return Err(link::unsafe_path(&m.path, rel));
        }
    }
    match m.kind {
        ModKind::Zip => {
            if link::is_reparse_or_symlink(&m.path) {
                return Err(link::unsafe_path(&m.path, &m.manifest.id));
            }
            replace(&m.path, |tmp| write_zip(&m.path, tmp, changes))
        }
        ModKind::Folder => {
            // The item file last, so that it never names a sound that isn't there yet.
            let mut puts: Vec<_> = changes.put.iter().collect();
            puts.sort_by_key(|(rel, _)| *rel == item);
            for (rel, bytes) in puts {
                if let Some(dir) = parent_rel(rel) {
                    link::ensure_dir(&m.path, dir)?;
                }
                let path = link::confined_rel(&m.path, rel)?;
                replace(&path, |tmp| link::write_new_file(tmp, bytes))?;
            }
            for rel in &changes.remove {
                let path = link::confined_rel(&m.path, rel)?;
                fs::remove_file(&path).map_err(Error::io(path))?;
            }
            Ok(())
        }
    }
}

/// A copy of the zip at `from` with the changes made. Other entries are copied still compressed.
fn write_zip(from: &Path, to: &Path, changes: &Changes) -> Result<()> {
    let zip_err = |source| Error::Zip {
        path: from.to_path_buf(),
        source,
    };
    let mut old = archive::open(from)?;
    let mut new = zip::ZipWriter::new(link::create_new_file(to)?);
    let options = zip::write::SimpleFileOptions::default();
    let mut put: BTreeMap<&str, &Vec<u8>> = changes
        .put
        .iter()
        .map(|(rel, bytes)| (rel.as_str(), bytes))
        .collect();
    for i in 0..old.len() {
        let entry = old.by_index_raw(i).map_err(zip_err)?;
        let Ok(name) = entry.name() else {
            continue;
        };
        let name = name.into_owned();
        if !entry.is_file() || !archive::is_safe_name(&name) {
            continue;
        }
        if changes.remove.contains(&name) {
            continue;
        }
        match put.remove(name.as_str()) {
            Some(bytes) => {
                new.start_file(name, options).map_err(zip_err)?;
                new.write_all(bytes).map_err(Error::io(to))?;
            }
            None => new.raw_copy_file(entry).map_err(zip_err)?,
        }
    }
    for (rel, bytes) in put {
        new.start_file(rel, options).map_err(zip_err)?;
        new.write_all(bytes).map_err(Error::io(to))?;
    }
    let file = new.finish().map_err(zip_err)?;
    file.sync_all().map_err(Error::io(to))
}

/// What the backups say about an item file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backup {
    /// Never saved by the editor, or the file is as it was before.
    Untouched,
    /// The file is the editor's last save, and this is what it replaced.
    Edited { original: Vec<u8> },
    /// The mod was rebuilt or updated after the editor's last save.
    Overwritten,
}

/// Originals and last saves, under `<root>/<mod id>/<path in the mod>`.
#[derive(Debug, Clone)]
pub struct Backups {
    root: PathBuf,
}

impl Backups {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, item: &ItemRef, suffix: &str) -> Result<PathBuf> {
        self.path_for(&item.mod_id, &item.rel, suffix)
    }

    fn path_for(&self, mod_id: &str, rel: &str, suffix: &str) -> Result<PathBuf> {
        if !link::is_plain_name(mod_id) {
            return Err(link::unsafe_path(&self.root, mod_id));
        }
        if !link::is_safe_rel(rel) {
            return Err(link::unsafe_path(&self.root, rel));
        }
        let full = format!("{mod_id}/{rel}.{suffix}");
        link::confined_rel(&self.root, &full)
    }

    fn write_backup(&self, mod_id: &str, rel: &str, suffix: &str, bytes: &[u8]) -> Result<()> {
        let full = format!("{mod_id}/{rel}.{suffix}");
        if let Some(dir) = parent_rel(&full) {
            link::ensure_dir(&self.root, dir)?;
        }
        let path = link::confined_rel(&self.root, &full)?;
        let path = path.as_path();
        replace(path, |tmp| link::write_new_file(tmp, bytes))
    }

    pub fn state(&self, item: &ItemRef, current: &[u8]) -> Backup {
        let Ok(original) = self.path(item, "orig") else {
            return Backup::Untouched;
        };
        let Ok(saved) = self.path(item, "saved") else {
            return Backup::Untouched;
        };
        // An import brings backups from outside, so one may be of any size.
        let original = bounded::read_file(&original, MAX_ITEM_BYTES);
        let saved = bounded::read_file(&saved, MAX_ITEM_BYTES);
        match (original, saved) {
            (Ok(original), Ok(saved)) if current == saved && current != original => {
                Backup::Edited { original }
            }
            (Ok(original), Ok(saved)) if current != saved && current != original => {
                Backup::Overwritten
            }
            _ => Backup::Untouched,
        }
    }

    fn keep(&self, item: &ItemRef, suffix: &str, bytes: &[u8]) -> Result<()> {
        let _ = self.path(item, suffix)?;
        self.write_backup(&item.mod_id, &item.rel, suffix, bytes)
    }

    /// Writes `new` into the mod, if the file is still what the caller `opened`. `sounds` are
    /// files picked for it, by their path in the mod.
    pub fn save(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        opened: &[u8],
        new: &[u8],
        sounds: &PendingFiles,
    ) -> Result<()> {
        if read(m, &item.rel)? != opened {
            return Err(Error::ChangedOnDisk {
                path: m.path.clone(),
                file: item.rel.clone(),
            });
        }
        if !matches!(self.state(item, opened), Backup::Edited { .. }) {
            self.keep(item, "orig", opened)?;
        }
        let originals: Vec<Vec<u8>> = items(m)?
            .iter()
            .filter_map(|i| self.path(i, "orig").ok())
            .filter_map(|p| bounded::read_file(&p, MAX_ITEM_BYTES).ok())
            .collect();
        apply(m, &changes(m, item, new, sounds, &originals)?, &item.rel)?;
        self.keep(item, "saved", new)
    }

    /// Makes the file as it is now the one a restore returns to, by dropping what was kept of
    /// the earlier one. The next save keeps it.
    pub fn make_default(&self, item: &ItemRef) -> Result<()> {
        for suffix in ["orig", "saved"] {
            let path = self.path(item, suffix)?;
            match fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(Error::io(path)(e));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Writes the edit into the mod's mod.json, keeping the first one found beside the other
    /// backups. Leaves the file alone when it already says that.
    pub fn set_manifest(&self, m: &StoreMod, edit: &ManifestEdit) -> Result<()> {
        let rel = game::MANIFEST_FILE;
        let old = read(m, rel)?;
        let mut doc = Document::parse(&old)
            .map_err(|e| Error::Manifest(format!("{}: {e}", m.path.display())))?;
        let mut changed = false;
        if let Some(author) = edit.author.as_deref().map(str::trim)
            && doc.text("author") != author
        {
            doc.set_text("author", author);
            changed = true;
        }
        if let Some(requires) = &edit.requires
            && ModManifest::parse(&old)?.requires != *requires
        {
            let listed = (!requires.is_empty()).then(|| requires.clone().into());
            doc.set(&["requires"], listed);
            changed = true;
        }
        if !changed {
            return Ok(());
        }
        let original = self.path_for(&m.manifest.id, rel, "orig")?;
        if !original.exists() {
            self.write_backup(&m.manifest.id, rel, "orig", &old)?;
        }
        let mut changes = Changes::default();
        changes.put.insert(rel.into(), doc.to_bytes());
        apply(m, &changes, rel)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::store::Store;

    fn folder_mod(root: &Path) -> StoreMod {
        let path = root.join("mods/m");
        fs::create_dir_all(path.join("data/equipment/guns")).unwrap();
        fs::write(
            path.join("mod.json"),
            r#"{"id":"m","name":"m","version":"1"}"#,
        )
        .unwrap();
        fs::write(path.join("data/equipment/guns/g.json"), b"{}").unwrap();
        Store::new(root.join("mods"))
            .scan()
            .unwrap()
            .mods
            .into_iter()
            .next()
            .unwrap()
    }

    #[test]
    fn apply_refuses_writes_and_deletes_through_a_junction() {
        let t = tempfile::tempdir().unwrap();
        let m = folder_mod(t.path());
        let outside = t.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("g.json"), "outside marker").unwrap();
        let guns = m.path.join("data/equipment/guns");
        fs::remove_dir_all(&guns).unwrap();
        junction::create(&outside, &guns).unwrap();
        let mut put = BTreeMap::new();
        put.insert(
            "data/equipment/guns/g.json".to_string(),
            b"changed".to_vec(),
        );
        let changes = Changes {
            put,
            remove: BTreeSet::new(),
        };
        let err = apply(&m, &changes, "data/equipment/guns/g.json").unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
        assert_eq!(
            fs::read_to_string(outside.join("g.json")).unwrap(),
            "outside marker"
        );

        let m2 = folder_mod(&t.path().join("second"));
        let outside_sounds = t.path().join("outside_sounds");
        fs::create_dir_all(&outside_sounds).unwrap();
        fs::write(outside_sounds.join("x.wav"), "outside sound").unwrap();
        let sounds = m2.path.join("assets/mods/m/editor_sounds");
        fs::create_dir_all(sounds.parent().unwrap()).unwrap();
        junction::create(&outside_sounds, &sounds).unwrap();
        let mut remove = BTreeSet::new();
        remove.insert("assets/mods/m/editor_sounds/x.wav".to_string());
        let changes = Changes {
            put: BTreeMap::new(),
            remove,
        };
        let err = apply(&m2, &changes, "data/equipment/guns/g.json").unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
        assert_eq!(
            fs::read_to_string(outside_sounds.join("x.wav")).unwrap(),
            "outside sound"
        );
    }
}
