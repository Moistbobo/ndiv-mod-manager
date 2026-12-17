//! The guns and shields a mod carries: reading, changing and saving their item files
//! (`mods/MODDING_KIT/README.txt` section 4d). Only the keys the editor knows are ever changed,
//! so model points, heat glow and anything a game update adds survive a save.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::game;
use crate::sound;
use crate::store::{ModKind, StoreMod};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Gun,
    Shield,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Gun => "data/equipment/guns/",
            Kind::Shield => "data/equipment/shields/",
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
    /// The item's id in the game: its file name.
    pub fn id(&self) -> &str {
        let file = &self.rel[self.kind.folder().len()..];
        file.strip_suffix(".json").unwrap_or(file)
    }
}

/// The item files of a mod, guns first.
pub fn items(m: &StoreMod) -> Result<Vec<ItemRef>> {
    let mut found: Vec<ItemRef> = m
        .list_files()?
        .into_iter()
        .filter_map(|rel| {
            let kind = [Kind::Gun, Kind::Shield].into_iter().find(|k| {
                rel.strip_prefix(k.folder())
                    .is_some_and(|f| !f.contains('/') && f.ends_with(".json"))
            })?;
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
    pub label: &'static str,
    pub group: Group,
    pub min: f64,
    pub max: f64,
    /// The game's own value for a one-handed gun (the Type 87's).
    pub one_hand: f64,
    /// And for a two-handed one (the Type 87 Support's).
    pub two_hand: f64,
    /// Decimal places; 0 is a whole number.
    pub decimals: u8,
    pub help: &'static str,
}

impl StatSpec {
    pub fn default_for(&self, two_hand: bool) -> f64 {
        if two_hand {
            self.two_hand
        } else {
            self.one_hand
        }
    }
}

macro_rules! stats {
    ($($key:literal $label:literal $group:ident $min:literal..$max:literal
        $one:literal $two:literal $dec:literal $help:literal;)*) => {
        &[$(StatSpec {
            key: $key,
            label: $label,
            group: Group::$group,
            min: $min as f64,
            max: $max as f64,
            one_hand: $one as f64,
            two_hand: $two as f64,
            decimals: $dec,
            help: $help,
        }),*]
    };
}

/// Ranges and defaults as the modding kit of 0.7.6 lists them.
pub const STATS: &[StatSpec] = stats! {
    // Four places, so that a rate given in rounds a minute comes back as it was typed.
    "rate" "Fire rate" Firepower 0.5..40 18 18 4 "Rounds a second.";
    "dmg" "Damage" Firepower 0.1..20 1.5 2.5 2 "Damage of each projectile.";
    "pellets" "Pellets" Firepower 1..12 1 1 0
        "Projectiles in each shot, for a shotgun. A shot uses one round.";
    "spread" "Spread" Firepower 0..0.05 0.004 0.0025 4
        "The cone of a single round, in radians. Two hands: the cone on AUTO.";
    "speed" "Round speed" Firepower 200..1600 1100 1400 0
        "Metres a second. A round lasts 2.2 seconds, so a slow one doesn't go far.";
    "pen" "Penetration" Firepower 0..1 0 0 2
        "Above 0 the round goes through what it hits and on to the next, until it's spent.";
    "mag" "Magazine" Ammo 10..3000 2000 2000 0 "Rounds in a magazine.";
    "reload" "Reload time" Ammo 0.8..12 2.8 2.8 1 "Seconds to change a magazine.";
    "spares" "Spare magazines" Ammo 0..3 1 1 0
        "Spare magazines on each hip. One gun in hand uses both hips'.";
    "sway" "Sway" Handling 0..2 0 0 2 "Degrees the aim wanders.";
    "kick" "Kick" Handling 0..4 1 1 2
        "How hard it kicks the view and the arm. It doesn't move your aim.";
    "bloom_rounds" "Bloom rounds" Handling 1..200 24 30 0
        "Rounds of held fire until the cone is at its widest.";
    "bloom" "Bloom" Handling 1..10 4 2 1 "How wide that is: this many times the spread.";
};

/// "Pellets x rate can't be more than 40 a second for one gun."
pub const MAX_PROJECTILES_PER_SECOND: f64 = 40.0;
pub const MODES: [&str; 3] = ["AUTO", "SEMI", "BURST"];
pub const SCOPE_RANGE: std::ops::RangeInclusive<f64> = 2.0..=30.0;
pub const SCOPE_LEVELS: usize = 4;
pub const MAX_NAME: usize = 32;
pub const MAX_PLATES: i64 = 20;
/// The game's own sounds the kit names.
pub const BUILT_IN_SOUNDS: [&str; 5] = ["ac57", "ac120", "cannon", "ar_single", "mag_seat"];

/// A parsed item file.
#[derive(Debug, Clone, PartialEq)]
pub struct Document(Map<String, Value>);

impl Document {
    pub fn parse(bytes: &[u8]) -> std::result::Result<Self, String> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        match serde_json::from_slice(bytes) {
            Ok(Value::Object(map)) => Ok(Self(map)),
            Ok(_) => Err("the file is not a JSON object".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Tab-indented, like the game's own files.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let tabs = serde_json::ser::PrettyFormatter::with_indent(b"\t");
        let mut ser = serde_json::Serializer::with_formatter(&mut out, tabs);
        self.0
            .serialize(&mut ser)
            .expect("a JSON map always serialises");
        out.push(b'\n');
        out
    }

    pub fn text(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn set_text(&mut self, key: &str, text: &str) {
        self.0.insert(key.into(), text.into());
    }

    pub fn two_hand(&self) -> bool {
        self.0
            .get("points")
            .and_then(|p| p.get("two_hand"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// Writes `points.two_hand`. One hand is the game's default, so it is left out.
    pub fn set_two_hand(&mut self, two_hand: bool) {
        if two_hand != self.two_hand() {
            self.set_nested("points", "two_hand", two_hand.then_some(Value::Bool(true)));
        }
    }

    /// Whether the file says where the left hand and the shoulder butt go on a two-handed gun.
    pub fn places_second_hand(&self) -> bool {
        let points = self.0.get("points");
        ["two_support", "two_butt"]
            .iter()
            .all(|key| points.and_then(|p| p.get(key)).is_some())
    }

    /// `None` when the file leaves the stat to the game.
    pub fn stat(&self, key: &str) -> Option<f64> {
        self.0.get("stats")?.get(key)?.as_f64()
    }

    /// `None` removes the stat, so the game's own value applies.
    pub fn set_stat(&mut self, spec: &StatSpec, value: Option<f64>) {
        self.set_nested("stats", spec.key, value.map(|v| number(v, spec.decimals)));
    }

    /// The rate the game will use, after its ranges and the limit on projectiles a second.
    pub fn effective(&self, key: &str) -> f64 {
        let value = |key: &str| {
            let spec = STATS
                .iter()
                .find(|s| s.key == key)
                .expect("a key from the table");
            self.stat(key)
                .unwrap_or_else(|| spec.default_for(self.two_hand()))
                .clamp(spec.min, spec.max)
        };
        match key {
            "rate" => value("rate").min(MAX_PROJECTILES_PER_SECOND / value("pellets")),
            _ => value(key),
        }
    }

    /// The fire selector's positions, `None` for the game's default.
    pub fn modes(&self) -> Option<Vec<String>> {
        let list = self.0.get("modes")?.as_array()?;
        Some(
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
        )
    }

    pub fn default_modes(&self) -> &'static [&'static str] {
        if self.two_hand() { &MODES[..2] } else { &MODES }
    }

    pub fn set_modes(&mut self, modes: Option<Vec<String>>) {
        self.set("modes", modes.map(Value::from));
    }

    pub fn scope(&self) -> Option<Vec<f64>> {
        let list = self.0.get("scope")?.as_array()?;
        Some(list.iter().filter_map(Value::as_f64).collect())
    }

    pub fn set_scope(&mut self, levels: Option<Vec<f64>>) {
        let value = levels.map(|l| Value::Array(l.into_iter().map(|v| number(v, 1)).collect()));
        self.set("scope", value);
    }

    pub fn sound(&self, key: &str) -> Option<&str> {
        self.0.get("sounds")?.get(key)?.as_str()
    }

    /// An empty name removes the sound.
    pub fn set_sound(&mut self, key: &str, sound: &str) {
        let value = (!sound.is_empty()).then(|| Value::from(sound));
        self.set_nested("sounds", key, value);
    }

    pub fn integer(&self, key: &str) -> Option<i64> {
        let v = self.0.get(key)?;
        v.as_i64().or_else(|| v.as_f64().map(|f| f.round() as i64))
    }

    pub fn float(&self, key: &str) -> Option<f64> {
        self.0.get(key)?.as_f64()
    }

    pub fn set_integer(&mut self, key: &str, value: i64) {
        self.0.insert(key.into(), value.into());
    }

    pub fn set_float(&mut self, key: &str, value: f64) {
        self.0.insert(key.into(), number(value, 2));
    }

    fn set(&mut self, key: &str, value: Option<Value>) {
        match value {
            Some(v) => {
                self.0.insert(key.into(), v);
            }
            None => {
                self.0.shift_remove(key);
            }
        }
    }

    /// Sets `outer.key`, and drops `outer` once it is empty.
    fn set_nested(&mut self, outer: &str, key: &str, value: Option<Value>) {
        let mut inner = match self.0.get(outer) {
            Some(Value::Object(m)) => m.clone(),
            _ if value.is_none() => return,
            _ => Map::new(),
        };
        match value {
            Some(v) => {
                inner.insert(key.into(), v);
            }
            None => {
                inner.shift_remove(key);
            }
        }
        self.set(outer, (!inner.is_empty()).then_some(Value::Object(inner)));
    }
}

/// Rounded to `decimals`, and written as a whole number when there are none.
fn number(value: f64, decimals: u8) -> Value {
    let scale = 10f64.powi(decimals.into());
    let rounded = (value * scale).round() / scale;
    if decimals == 0 {
        Value::from(rounded as i64)
    } else {
        Value::from(rounded)
    }
}

/// The item file's bytes as they are in the mod now.
pub fn read(m: &StoreMod, rel: &str) -> Result<Vec<u8>> {
    match m.kind {
        ModKind::Folder => {
            let path = m.path.join(rel);
            fs::read(&path).map_err(Error::io(path))
        }
        ModKind::Zip => {
            let zip_err = |source| Error::Zip {
                path: m.path.clone(),
                source,
            };
            let mut zip = open_zip(&m.path)?;
            let mut entry = zip.by_name(rel).map_err(zip_err)?;
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(Error::io(&m.path))?;
            Ok(bytes)
        }
    }
}

fn open_zip(path: &Path) -> Result<zip::ZipArchive<fs::File>> {
    let file = fs::File::open(path).map_err(Error::io(path))?;
    zip::ZipArchive::new(file).map_err(|source| Error::Zip {
        path: path.to_path_buf(),
        source,
    })
}

/// Where the editor puts the sounds it adds. Everything under it is the editor's to remove.
fn sounds_folder(mod_id: &str) -> String {
    format!("assets/mods/{mod_id}/editor_sounds/")
}

/// The path in the mod for a picked sound: its own name, numbered if a different file has it.
/// `pending` holds the sounds picked for this item and not yet saved.
pub fn sound_path(
    m: &StoreMod,
    pending: &BTreeMap<String, Vec<u8>>,
    name: &str,
    bytes: &[u8],
) -> Result<String> {
    let folder = sounds_folder(&m.manifest.id);
    let in_mod: BTreeSet<String> = m.list_files()?.into_iter().collect();
    let mut n = 1;
    loop {
        let rel = format!("{folder}{}", sound::safe_name(name, n));
        let free = match pending.get(&rel) {
            Some(other) => other == bytes,
            None => !in_mod.contains(&rel) || read(m, &rel)? == bytes,
        };
        if free {
            return Ok(rel);
        }
        n += 1;
    }
}

/// Files to put into a mod and to take out of it.
#[derive(Debug, Default)]
struct Changes {
    put: BTreeMap<String, Vec<u8>>,
    remove: BTreeSet<String>,
}

/// What saving `new` as `item` does to the mod: the item file, the sounds it now names, and the
/// removal of sounds the editor added that no item names any more.
fn changes(
    m: &StoreMod,
    item: &ItemRef,
    new: &[u8],
    sounds: &BTreeMap<String, Vec<u8>>,
) -> Result<Changes> {
    let folder = sounds_folder(&m.manifest.id);
    let mut named = BTreeSet::new();
    // An item file that can't be read might name any of them, so then none is removed.
    let mut all_read = true;
    for other in items(m)? {
        let bytes = if other.rel == item.rel {
            new.to_vec()
        } else {
            read(m, &other.rel)?
        };
        match Document::parse(&bytes) {
            Ok(doc) => named.extend(
                ["fire", "reload"]
                    .into_iter()
                    .filter_map(|key| doc.sound(key)?.strip_prefix("res://"))
                    .map(str::to_owned),
            ),
            Err(_) => all_read = false,
        }
    }
    let mut changes = Changes::default();
    changes.put.insert(item.rel.clone(), new.to_vec());
    for (rel, bytes) in sounds {
        if named.contains(rel) {
            changes.put.insert(rel.clone(), bytes.clone());
        }
    }
    if all_read {
        changes.remove = m
            .list_files()?
            .into_iter()
            .filter(|f| f.starts_with(&folder) && !named.contains(f))
            .collect();
    }
    Ok(changes)
}

/// Writes a file, or a zip, beside `target` and renames it over, so a crash leaves one or the
/// other. The temporary name ends in neither .zip nor .json, so nothing takes it for a mod or an
/// item.
fn replace(target: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let mut tmp = target.to_path_buf().into_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = write(&tmp).and_then(|()| fs::rename(&tmp, target).map_err(Error::io(target)));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn apply(m: &StoreMod, changes: &Changes, item: &str) -> Result<()> {
    match m.kind {
        ModKind::Zip => replace(&m.path, |tmp| write_zip(&m.path, tmp, changes)),
        ModKind::Folder => {
            // The item file last, so that it never names a sound that isn't there yet.
            let mut puts: Vec<_> = changes.put.iter().collect();
            puts.sort_by_key(|(rel, _)| *rel == item);
            for (rel, bytes) in puts {
                let path = m.path.join(rel);
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir).map_err(Error::io(dir))?;
                }
                replace(&path, |tmp| fs::write(tmp, bytes).map_err(Error::io(tmp)))?;
            }
            for rel in &changes.remove {
                let path = m.path.join(rel);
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
    let mut old = open_zip(from)?;
    let mut new = zip::ZipWriter::new(fs::File::create(to).map_err(Error::io(to))?);
    let options = zip::write::SimpleFileOptions::default();
    let mut put: BTreeMap<&str, &Vec<u8>> = changes
        .put
        .iter()
        .map(|(rel, bytes)| (rel.as_str(), bytes))
        .collect();
    for i in 0..old.len() {
        let entry = old.by_index_raw(i).map_err(zip_err)?;
        let name = entry.name().map_err(zip_err)?.into_owned();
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

fn write_backup(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(Error::io(dir))?;
    }
    fs::write(path, bytes).map_err(Error::io(path))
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

    fn path(&self, item: &ItemRef, suffix: &str) -> PathBuf {
        self.root
            .join(&item.mod_id)
            .join(format!("{}.{suffix}", item.rel))
    }

    pub fn state(&self, item: &ItemRef, current: &[u8]) -> Backup {
        let original = fs::read(self.path(item, "orig"));
        let saved = fs::read(self.path(item, "saved"));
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
        write_backup(&self.path(item, suffix), bytes)
    }

    /// Writes `new` into the mod, if the file is still what the caller `opened`. `sounds` are
    /// files picked for it, by their path in the mod.
    pub fn save(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        opened: &[u8],
        new: &[u8],
        sounds: &BTreeMap<String, Vec<u8>>,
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
        apply(m, &changes(m, item, new, sounds)?, &item.rel)?;
        self.keep(item, "saved", new)
    }

    /// Writes the mod's author into its mod.json, keeping the first one found beside the other
    /// backups.
    pub fn set_author(&self, m: &StoreMod, author: &str) -> Result<()> {
        let rel = game::MANIFEST_FILE;
        let old = read(m, rel)?;
        let mut doc = Document::parse(&old)
            .map_err(|e| Error::Manifest(format!("{}: {e}", m.path.display())))?;
        doc.set_text("author", author);
        let original = self.root.join(&m.manifest.id).join(format!("{rel}.orig"));
        if !original.exists() {
            write_backup(&original, &old)?;
        }
        let mut changes = Changes::default();
        changes.put.insert(rel.into(), doc.to_bytes());
        apply(m, &changes, rel)
    }
}
