//! The research a mod's trees give, which `requires_tech` can name (`mods/MODDING_KIT/README.txt`,
//! "Research trees").

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use serde_json::{Map, Value};

use super::{Backup, Backups, Changes, Document, ItemRef, Kind, apply, items, read};
use crate::error::{Error, Result};
use crate::item_name;
use crate::link;
use crate::store::{ModKind, StoreMod};
use crate::text;

const TREES: &str = "data/research/";
const REQUIRES_TECH: &str = "requires_tech";
const TSF_MODELS: &str = "data/tsf_models.json";
/// The most characters the kit allows in an id.
const ID_CHARS: usize = 40;
/// The most characters the kit allows in a tree's, point's or node's name.
pub const RESEARCH_NAME_CHARS: usize = 32;
/// The most characters the kit allows in a tree's or node's description.
pub const RESEARCH_DESC_CHARS: usize = 240;
/// The most characters of a point's short name.
pub const SHORT_NAME_CHARS: usize = 4;
/// What a point holds at most when its file does not say.
pub const DEFAULT_CAP: u64 = 99_999;
/// The largest number a tree can hold.
pub const RESEARCH_MAX: u64 = 1_000_000;

/// The places of a payment: the kit pays 0.05 a kill.
pub const PAY_DECIMALS: u8 = 3;
/// A key of `earn` and the name it goes by.
type Paid = (&'static str, fn() -> &'static str);

/// How a sortie can end: the two the page shows at once, then the rest.
pub const EARN_OUTCOMES: [Paid; 4] = [
    ("victory", text::earn_victory),
    ("pyrrhic", text::earn_pyrrhic),
    ("withdrawn", text::earn_withdrawn),
    ("total_loss", text::earn_total_loss),
];
/// What a kill can be paid by.
pub const EARN_KILLS: [Paid; 8] = [
    ("tank", text::class_tank),
    ("warrior", text::class_soldier),
    ("grappler", text::class_grappler),
    ("destroyer", text::class_destroyer),
    ("laser", text::class_laser),
    ("fort", text::class_fort),
    ("heavy_laser", text::class_heavy_laser),
    ("blade", text::blade_kills),
];
/// The grades a sortie is paid by.
pub const GRADES: [&str; 5] = ["S", "A", "B", "C", "D"];
/// The missions the kit names as examples; a file may name others.
pub const MISSION_IDS: [&str; 5] = [
    "seawall",
    "line_cull",
    "incursion",
    "hunt_laser_horde",
    "hive_landing_horde",
];

/// A number of a tree as it is written: whole when it is, as the kit's example does.
pub fn research_number(value: f64) -> Value {
    if value.fract() == 0.0 && value >= 0.0 {
        Value::from(value as u64)
    } else {
        super::number(value, PAY_DECIMALS)
    }
}

/// What unlocks `lockable`, with the changes not yet saved.
pub fn locked_by<'a>(locks: &'a Locks, lockable: &'a Lockable) -> Option<&'a str> {
    match locks.get(&lockable.target) {
        Some(changed) => changed.as_deref(),
        None => lockable.tech.as_deref(),
    }
}

/// Notes what is to unlock `lockable`, or that nothing changes.
pub fn set_lock(locks: &mut Locks, lockable: &Lockable, tech: Option<String>) {
    if tech == lockable.tech {
        locks.remove(&lockable.target);
    } else {
        locks.insert(lockable.target.clone(), tech);
    }
}

/// The game's machines that research can lock, which is all but the F-4, newest first.
const STYLES: [&str; 13] = [
    "f15", "t94", "a10k", "j16", "f16", "s94", "a10", "k89", "t89", "t89n", "v1", "v2", "v3",
];
/// The game's names for machines that `item_name` has none for.
const STYLE_NAMES: &[(&str, &str)] = &[
    ("v1", "V1 (OLD)"),
    ("v2", "V2 (OLD)"),
    ("a10", "A-10 THUNDERBOLT II (OLD)"),
    ("j16", "J-16 (TEST)"),
    ("f16", "F-16 (TEST)"),
];
/// The AC Type 87 and the Type-92, which the game never locks.
const NEVER_LOCKED: [(Kind, &str); 2] = [(Kind::Gun, "type87v3"), (Kind::Shield, "t92")];

/// Every node and unlock id of the mod's own trees and of its patch of the game's. A file that
/// can't be read gives none.
pub fn research_unlocks(m: &StoreMod) -> Vec<String> {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    let patch = format!("patches/{}/{TREES}base.json", m.manifest.id);
    files
        .iter()
        .filter(|rel| is_tree(rel) || **rel == patch)
        .filter_map(|rel| parse(&read(m, rel).ok()?))
        .flat_map(|tree| ids(&tree))
        .collect()
}

fn is_tree(rel: &str) -> bool {
    rel.strip_prefix(TREES)
        .is_some_and(|file| file.ends_with(".json") && !file.contains('/'))
}

fn parse(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    serde_json::from_slice(bytes).ok()
}

fn ids(tree: &Value) -> Vec<String> {
    let nodes = tree.get("nodes");
    let nodes = nodes.and_then(|n| n.get("__merge_by_id").unwrap_or(n).as_array());
    nodes
        .into_iter()
        .flatten()
        .flat_map(|node| {
            let unlocks = match node.get("unlocks") {
                Some(Value::Array(list)) => list.iter().collect(),
                Some(one) => vec![one],
                None => Vec::new(),
            };
            node.get("id").into_iter().chain(unlocks)
        })
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// Where `requires_tech` is written: a file of the mod and the keys down to the value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockTarget {
    pub rel: String,
    pub key: Vec<String>,
}

impl LockTarget {
    fn file(rel: impl Into<String>) -> Self {
        Self {
            rel: rel.into(),
            key: vec![REQUIRES_TECH.into()],
        }
    }
}

/// Something a mod can lock behind research.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lockable {
    pub target: LockTarget,
    pub name: String,
    /// What the file on disk says unlocks it.
    pub tech: Option<String>,
}

/// Changes to what unlocks things, not yet saved. `None` unlocks.
pub type Locks = BTreeMap<LockTarget, Option<String>>;

fn json_at(m: &StoreMod, rel: &str) -> Option<Value> {
    parse(&read(m, rel).ok()?)
}

fn text_at<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str().filter(|s| !s.is_empty())
}

/// The mod's guns, shields and racks, its own machines, and the game's machines. `names` are the
/// names the editor shows for items.
pub fn lockables(m: &StoreMod, names: &BTreeMap<ItemRef, String>) -> Result<Vec<Lockable>> {
    let files = m.list_files()?;
    let mut found = Vec::new();
    for item in items(m)? {
        let locked = matches!(item.kind, Kind::Gun | Kind::Shield | Kind::Rack)
            && !NEVER_LOCKED.contains(&(item.kind, item.id()));
        if !locked {
            continue;
        }
        let file = json_at(m, &item.rel);
        let tech = file.as_ref().and_then(|v| text_at(v, REQUIRES_TECH));
        let name = names.get(&item).filter(|n| !n.is_empty());
        found.push(Lockable {
            name: name.map_or_else(|| item.id().to_owned(), Clone::clone),
            tech: tech.map(str::to_owned),
            target: LockTarget::file(item.rel),
        });
    }
    for rel in &files {
        let folder = rel
            .strip_prefix("tsf/")
            .and_then(|r| r.strip_suffix("/tsf.json"))
            .filter(|id| !id.contains('/'));
        let (Some(id), Some(file)) = (folder, json_at(m, rel)) else {
            continue;
        };
        // The game never locks a machine whose folder is not named as its id.
        if text_at(&file, "id").is_some_and(|own| own != id) {
            continue;
        }
        found.push(Lockable {
            name: text_at(&file, "name").unwrap_or(id).to_owned(),
            tech: text_at(&file, REQUIRES_TECH).map(str::to_owned),
            target: LockTarget::file(rel.clone()),
        });
    }
    let patch = format!("patches/{}/{TSF_MODELS}", m.manifest.id);
    let own_whole = !files.contains(&patch) && files.iter().any(|f| f == TSF_MODELS);
    let rel = if own_whole { TSF_MODELS } else { &patch };
    let models = json_at(m, rel);
    for style in STYLES {
        let name = item_name::machine_name(&format!("data/tsf_stats/{style}.json"))
            .or_else(|| {
                let named = STYLE_NAMES.iter().find(|(id, _)| *id == style);
                named.map(|(_, name)| *name)
            })
            .map_or_else(|| text::unnamed_machine(style), str::to_owned);
        let tech = models.as_ref().and_then(|v| v.get(REQUIRES_TECH));
        found.push(Lockable {
            name,
            tech: tech.and_then(|t| text_at(t, style)).map(str::to_owned),
            target: LockTarget {
                rel: rel.to_owned(),
                key: vec![REQUIRES_TECH.into(), style.into()],
            },
        });
    }
    Ok(found)
}

/// A string, or a list of them, as the kit reads `requires` and `unlocks`.
pub fn id_list(value: Option<&Value>) -> Vec<String> {
    let listed = match value {
        Some(Value::Array(list)) => list.iter().collect(),
        Some(one) => vec![one],
        None => Vec::new(),
    };
    listed
        .into_iter()
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}

/// The lists and nested keys of a tree file.
impl Document {
    pub fn entries(&self, list: &str) -> &[Value] {
        let list = self.values.get(list).and_then(Value::as_array);
        list.map_or(&[], Vec::as_slice)
    }

    pub fn entry_mut(&mut self, list: &str, at: usize) -> Option<&mut Map<String, Value>> {
        self.values
            .get_mut(list)?
            .as_array_mut()?
            .get_mut(at)?
            .as_object_mut()
    }

    pub fn push_entry(&mut self, list: &str, entry: Map<String, Value>) {
        let value = self.values.entry(list).or_insert(Value::Null);
        match value {
            Value::Array(entries) => entries.push(entry.into()),
            _ => *value = Value::Array(vec![entry.into()]),
        }
    }

    pub fn remove_entry(&mut self, list: &str, at: usize) {
        if let Some(entries) = self.values.get_mut(list).and_then(Value::as_array_mut)
            && at < entries.len()
        {
            entries.remove(at);
        }
    }

    /// Sets a key of an entry, or with `None` removes it.
    pub fn set_record(&mut self, list: &str, at: usize, key: &str, value: Option<Value>) {
        if let Some(entry) = self.entry_mut(list, at) {
            match value {
                Some(value) => entry.insert(key.into(), value),
                None => entry.shift_remove(key),
            };
        }
    }

    fn entry_id(&self, list: &str, at: usize) -> String {
        let entry = self.entries(list).get(at);
        let id = entry.and_then(|e| e.get("id")).and_then(Value::as_str);
        id.unwrap_or("").to_owned()
    }

    /// Removes the points at `at` of `currencies`, and what a sortie pays of them.
    pub fn remove_points(&mut self, at: usize) {
        let id = self.entry_id("currencies", at);
        self.remove_entry("currencies", at);
        self.set_value(&["earn", &id], None);
    }

    /// An empty list of needs is left out.
    pub fn set_node_requires(&mut self, at: usize, requires: Vec<String>) {
        let value = (!requires.is_empty()).then(|| requires.into());
        self.set_record("nodes", at, "requires", value);
    }

    /// Removes the node, takes it out of what the file's other nodes need, and unlocks what only
    /// it opened.
    pub fn remove_node(&mut self, at: usize, lockables: &[Lockable], locks: &mut Locks) {
        let id = self.entry_id("nodes", at);
        let mut opened = id_list(self.entries("nodes").get(at).and_then(|n| n.get("unlocks")));
        self.remove_entry("nodes", at);
        let kept: Vec<String> = self
            .entries("nodes")
            .iter()
            .flat_map(|node| id_list(node.get("unlocks")))
            .collect();
        opened.retain(|o| !kept.contains(o));
        opened.push(id.clone());
        for lockable in lockables {
            if locked_by(locks, lockable).is_some_and(|t| opened.iter().any(|o| o == t)) {
                set_lock(locks, lockable, None);
            }
        }
        for at in 0..self.entries("nodes").len() {
            let mut requires = id_list(self.entries("nodes")[at].get("requires"));
            if requires.contains(&id) {
                requires.retain(|r| *r != id);
                self.set_node_requires(at, requires);
            }
        }
    }

    pub fn value_at(&self, path: &[&str]) -> Option<&Value> {
        super::lookup(&self.values, path)
    }

    pub fn set_value(&mut self, path: &[&str], value: Option<Value>) {
        self.set(path, value);
    }
}

/// One tree file of a mod, or a mod's patch of the game's.
#[derive(Debug, Clone)]
pub struct Tree {
    pub mod_id: String,
    pub rel: String,
    values: Value,
}

/// Every tree file of the mod that can be read.
pub fn trees(m: &StoreMod) -> Vec<Tree> {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    let patch = format!("patches/{}/{TREES}base.json", m.manifest.id);
    files
        .into_iter()
        .filter(|rel| is_tree(rel) || *rel == patch)
        .filter_map(|rel| {
            Some(Tree {
                mod_id: m.manifest.id.clone(),
                values: json_at(m, &rel)?,
                rel,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    name: String,
    mod_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Node {
    named: Named,
    requires: Vec<String>,
    unlocks: Vec<String>,
}

/// The points and nodes of every installed mod's trees together, as the game reads them.
#[derive(Debug, Default)]
pub struct Research {
    points: BTreeMap<String, Named>,
    nodes: BTreeMap<String, Node>,
    /// Ids a new one must not repeat: players' research and the files that name it go by id.
    taken: BTreeSet<String>,
}

/// A mistake in a tree, or something its players need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    UnknownPoints { node: String, points: String },
    MissingNode { node: String, wanted: String },
    Loop(Vec<String>),
    OtherModsPoints { points: String, mod_id: String },
}

impl Research {
    /// `draft` is the open tree file, by mod id and path, which stands for the one on disk.
    pub fn of(trees: &[Tree], draft: Option<(&str, &str, &Document)>) -> Self {
        let draft = draft.map(|(mod_id, rel, doc)| Tree {
            mod_id: mod_id.to_owned(),
            rel: rel.to_owned(),
            values: Value::Object(doc.values.clone()),
        });
        // The file on disk too, so that what the draft deletes is not handed out again.
        let taken = trees
            .iter()
            .chain(&draft)
            .flat_map(|t| mentioned(&t.values))
            .collect();
        let mut read: Vec<&Tree> = trees
            .iter()
            .filter(|t| {
                draft
                    .as_ref()
                    .is_none_or(|d| (&d.mod_id, &d.rel) != (&t.mod_id, &t.rel))
            })
            .chain(&draft)
            .collect();
        // The game reads files by name, and a later one wins.
        read.sort_by_key(|t| (t.rel.rsplit('/').next(), &t.mod_id));
        let mut research = Self {
            taken,
            ..Self::default()
        };
        for tree in read {
            let named = |entry: &Value, id: &str| Named {
                // The game shows the id in capitals for what has no name.
                name: text_at(entry, "name").map_or_else(|| id.to_uppercase(), str::to_owned),
                mod_id: tree.mod_id.clone(),
            };
            for points in listed(&tree.values, "currencies") {
                if let Some(id) = text_at(points, "id") {
                    research.points.insert(id.to_owned(), named(points, id));
                }
            }
            for node in listed(&tree.values, "nodes") {
                if let Some(id) = text_at(node, "id") {
                    let entry = Node {
                        named: named(node, id),
                        requires: id_list(node.get("requires")),
                        unlocks: id_list(node.get("unlocks")),
                    };
                    research.nodes.insert(id.to_owned(), entry);
                }
            }
        }
        research
    }

    /// Every points id with its name and the mod that declares it.
    pub fn points(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.points
            .iter()
            .map(|(id, p)| (id.as_str(), p.name.as_str(), p.mod_id.as_str()))
    }

    /// Every node id with its name.
    pub fn nodes(&self) -> impl Iterator<Item = (&str, &str)> {
        self.nodes
            .iter()
            .map(|(id, n)| (id.as_str(), n.named.name.as_str()))
    }

    /// The points' name, else their id.
    pub fn points_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.points.get(id).map_or(id, |p| &p.name)
    }

    pub fn points_mod(&self, id: &str) -> Option<&str> {
        self.points.get(id).map(|p| p.mod_id.as_str())
    }

    /// The node's name, else its id.
    pub fn node_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.nodes.get(id).map_or(id, |n| &n.named.name)
    }

    /// The node that unlocks what names `id`: its name and its mod.
    pub fn holder(&self, id: &str) -> Option<(&str, &str)> {
        let by_unlock = || {
            self.nodes
                .values()
                .find(|n| n.unlocks.iter().any(|u| u == id))
        };
        let node = self.nodes.get(id).or_else(by_unlock)?;
        Some((&node.named.name, &node.named.mod_id))
    }

    /// Keeps [`Self::fresh_id`] off `ids`, which files outside the trees name.
    pub fn reserve<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        self.taken.extend(ids.into_iter().map(str::to_owned));
    }

    /// An id nothing names yet, `<mod id>_<word><n>`.
    pub fn fresh_id(&self, mod_id: &str, word: &str) -> String {
        (1..)
            .map(|n| {
                let tail = format!("_{word}{n}");
                let head: String = id_of(mod_id).chars().take(ID_CHARS - tail.len()).collect();
                head + &tail
            })
            .find(|id| !self.taken.contains(id))
            .expect("there are more numbers than ids in use")
    }

    fn reached(&self, from: &str) -> BTreeSet<&str> {
        let mut reached = BTreeSet::new();
        let mut open = vec![from];
        while let Some(id) = open.pop() {
            for need in self.nodes.get(id).into_iter().flat_map(|n| &n.requires) {
                if self.nodes.contains_key(need) && reached.insert(need.as_str()) {
                    open.push(need);
                }
            }
        }
        reached
    }

    /// What is wrong with the nodes of the open tree file, and whose points it needs.
    pub fn problems(&self, mod_id: &str, draft: &Document) -> Vec<Problem> {
        let mut found = Vec::new();
        let mut add = |problem| {
            if !found.contains(&problem) {
                found.push(problem);
            }
        };
        for node in draft.entries("nodes") {
            let Some(id) = text_at(node, "id") else {
                continue;
            };
            let costs = node.get("cost").and_then(Value::as_object);
            for points in costs.into_iter().flat_map(Map::keys) {
                match self.points.get(points) {
                    None => add(Problem::UnknownPoints {
                        node: id.to_owned(),
                        points: points.clone(),
                    }),
                    Some(p) if p.mod_id != mod_id => add(Problem::OtherModsPoints {
                        points: points.clone(),
                        mod_id: p.mod_id.clone(),
                    }),
                    Some(_) => {}
                }
            }
            for wanted in id_list(node.get("requires")) {
                if !self.nodes.contains_key(&wanted) {
                    add(Problem::MissingNode {
                        node: id.to_owned(),
                        wanted,
                    });
                }
            }
            let reached = self.reached(id);
            if reached.contains(id) {
                let ring = reached
                    .into_iter()
                    .filter(|other| self.reached(other).contains(id));
                add(Problem::Loop(ring.map(str::to_owned).collect()));
            }
        }
        found
    }
}

/// A tree's list, plain or as a patch merges it.
fn listed<'a>(tree: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    let list = tree.get(key);
    let list = list.and_then(|l| l.get("__merge_by_id").unwrap_or(l).as_array());
    list.into_iter().flatten()
}

fn keys(value: Option<&Value>) -> impl Iterator<Item = String> {
    let object = value.and_then(Value::as_object);
    object.into_iter().flat_map(Map::keys).cloned()
}

/// Every points and node id the tree declares or refers to.
fn mentioned(tree: &Value) -> Vec<String> {
    let id = |entry: &Value| text_at(entry, "id").map(str::to_owned);
    let mut found: Vec<String> = listed(tree, "currencies").filter_map(id).collect();
    found.extend(keys(tree.get("earn")));
    for node in listed(tree, "nodes") {
        found.extend(id(node));
        found.extend(keys(node.get("cost")));
        found.extend(id_list(node.get("requires")));
        found.extend(id_list(node.get("unlocks")));
    }
    found
}

/// `name` with only the characters an id can hold.
fn id_of(name: &str) -> String {
    name.to_ascii_lowercase()
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '-' | '_' => c,
            _ => '_',
        })
        .take(ID_CHARS)
        .collect()
}

/// Adds an empty tree to the mod, at `data/research/<mod id>.json`. A file that is there is kept.
pub fn add_tree(m: &StoreMod) -> Result<ItemRef> {
    let id = id_of(&m.manifest.id);
    let rel = format!("{TREES}{id}.json");
    let item = |rel: String| ItemRef {
        mod_id: m.manifest.id.clone(),
        kind: Kind::Research,
        rel,
    };
    let there = m
        .list_files()?
        .into_iter()
        .find(|file| file.eq_ignore_ascii_case(&rel));
    if let Some(there) = there {
        return Ok(item(there));
    }
    let name: String = m.manifest.name.chars().take(RESEARCH_NAME_CHARS).collect();
    let mut tree = Document::parse(b"{}").map_err(Error::Manifest)?;
    tree.set_value(&["tree"], Some(id.into()));
    tree.set_value(&["name"], Some(name.into()));
    tree.set_value(&["currencies"], Some(Value::Array(Vec::new())));
    tree.set_value(&["earn"], Some(Value::Object(Map::new())));
    tree.set_value(&["nodes"], Some(Value::Array(Vec::new())));
    let mut changes = Changes::default();
    changes.put.insert(rel.clone(), tree.to_bytes());
    apply(m, &changes, &rel)?;
    Ok(item(rel))
}

/// One file of a save: its bytes before, `None` for a new file, and after.
struct Rewrite {
    rel: String,
    old: Option<Vec<u8>>,
    new: Vec<u8>,
}

impl Backups {
    /// Writes the tree file `new` and what `locks` changes in other files, all or none. Nothing
    /// is written if the tree is no longer what the caller `opened` or a file can't be read.
    pub fn save_tree(
        &self,
        m: &StoreMod,
        item: &ItemRef,
        opened: &[u8],
        new: &[u8],
        locks: &Locks,
    ) -> Result<()> {
        if read(m, &item.rel)? != opened {
            return Err(Error::ChangedOnDisk {
                path: m.path.clone(),
                file: item.rel.clone(),
            });
        }
        let files = m.list_files()?;
        let mut docs: BTreeMap<&str, (Option<Vec<u8>>, Document)> = BTreeMap::new();
        for (target, tech) in locks {
            let rel = target.rel.as_str();
            if !docs.contains_key(rel) {
                let old = files
                    .iter()
                    .any(|f| f == rel)
                    .then(|| read(m, rel))
                    .transpose()?;
                // Only the lock on a built-in machine may need a new file.
                if old.is_none() && !rel.ends_with(TSF_MODELS) {
                    return Err(Error::ChangedOnDisk {
                        path: m.path.clone(),
                        file: rel.to_owned(),
                    });
                }
                let doc = Document::parse(old.as_deref().unwrap_or(b"{}"))
                    .map_err(|e| Error::Manifest(format!("{rel}: {e}")))?;
                docs.insert(rel, (old, doc));
            }
            let (_, doc) = docs.get_mut(rel).expect("inserted above");
            let key: Vec<&str> = target.key.iter().map(String::as_str).collect();
            doc.set_value(&key, tech.clone().map(Value::from));
        }
        let mut writes: Vec<Rewrite> = docs
            .into_iter()
            .filter(|(_, (old, doc))| old.is_some() || !doc.values.is_empty())
            .map(|(rel, (old, doc))| Rewrite {
                rel: rel.to_owned(),
                old,
                new: doc.to_bytes(),
            })
            .collect();
        // Saving an unchanged tree would still lay it out again.
        if Document::parse(opened).ok() != Document::parse(new).ok() {
            writes.push(Rewrite {
                rel: item.rel.clone(),
                old: Some(opened.to_vec()),
                new: new.to_vec(),
            });
        }
        let file = |rel: &str| ItemRef {
            rel: rel.to_owned(),
            ..item.clone()
        };
        let mut changes = Changes::default();
        for Rewrite { rel, old, new } in &writes {
            if let Some(old) = old
                && !matches!(self.state(&file(rel), old), Backup::Edited { .. })
            {
                self.keep(&file(rel), "orig", old)?;
            }
            changes.put.insert(rel.clone(), new.clone());
        }
        if let Err(e) = apply(m, &changes, &item.rel) {
            // A zip is written whole, so only a folder can be left half done.
            if m.kind == ModKind::Folder {
                put_back(m, &writes);
            }
            return Err(e);
        }
        for Rewrite { rel, new, .. } in &writes {
            self.keep(&file(rel), "saved", new)?;
        }
        Ok(())
    }
}

/// Returns each file of a failed write to its old bytes, and removes the ones that are new.
fn put_back(m: &StoreMod, writes: &[Rewrite]) {
    for Rewrite { rel, old, .. } in writes {
        if read(m, rel).ok().as_ref() == old.as_ref() {
            continue;
        }
        let result = match old {
            Some(old) => {
                let mut changes = Changes::default();
                changes.put.insert(rel.clone(), old.clone());
                apply(m, &changes, rel)
            }
            None => link::confined_rel(&m.path, rel)
                .and_then(|path| fs::remove_file(&path).map_err(Error::io(path))),
        };
        if let Err(e) = result {
            log::warn!("editor: could not put {rel} back: {e}");
        }
    }
}

#[cfg(all(test, windows))]
mod tests;
