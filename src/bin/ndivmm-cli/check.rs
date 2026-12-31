//! What is wrong with one mod: every file it has, checked as far as the manager understands it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use ndiv_mod_manager::equipment::{
    self, Document, ItemRef, Kind, ModelSlot, Problem, Research, STATS,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::RACK_FIELDS;
use ndiv_mod_manager::requires;
use ndiv_mod_manager::session::Session;
use ndiv_mod_manager::store::StoreMod;
use serde_json::{Map, Value, json};

use crate::Output;
use crate::items::{self, SOUND_KEYS};
use crate::mods::{find, scan};

/// How much of one mod `check` looks at, so that a mod made to be slow cannot hang it.
const MAX_CHECKED_ITEMS: usize = 200;
const MAX_CHECKED_FILES: usize = 32;

struct Check<'a> {
    m: &'a StoreMod,
    mods: &'a [StoreMod],
    game_dir: Option<&'a Path>,
    limits: Option<Limits>,
    game_files: BTreeMap<String, Arc<Map<String, Value>>>,
    research: Research,
    problems: Vec<String>,
    /// Files only checked to be JSON, by what they are.
    json_only: BTreeMap<&'static str, Vec<String>>,
    /// Each file is looked for once, however many items name it: looking lists the whole mod.
    models: BTreeMap<String, bool>,
    sounds: BTreeMap<String, Option<String>>,
}

pub fn run(session: &Session, id: &str, warnings: &mut Vec<String>) -> Output {
    let mods = scan(session, warnings)?;
    let m = find(&mods, &[id.to_owned()])?[0];
    let limits = items::limits(session);
    if limits.is_none() {
        warnings.push("the modding kit could not be read, so ranges are not checked".into());
    }
    let game_dir = session.config.game_dir.as_deref();
    let trees: Vec<_> = mods.iter().flat_map(equipment::trees).collect();
    let mut check = Check {
        m,
        mods: &mods,
        game_dir,
        limits,
        game_files: game_dir.map(equipment::game_files).unwrap_or_default(),
        research: Research::of(&trees, None),
        problems: Vec::new(),
        json_only: BTreeMap::new(),
        models: BTreeMap::new(),
        sounds: BTreeMap::new(),
    };
    for need in &m.manifest.requires {
        if !mods.iter().any(|other| other.manifest.id == *need) {
            check
                .problems
                .push(format!("needs {need}, which is not in the mods folder"));
        }
    }
    let listed = equipment::items(m)?;
    if listed.len() > MAX_CHECKED_ITEMS {
        check.problems.push(format!(
            "{} items; only the first {MAX_CHECKED_ITEMS} are checked",
            listed.len()
        ));
    }
    for item in listed.iter().take(MAX_CHECKED_ITEMS) {
        check.item(item, warnings);
    }
    check.other_files(&listed, warnings)?;
    for (what, files) in &check.json_only {
        warnings.push(format!(
            "{what}: only checked to be JSON: {}",
            files.join(", ")
        ));
    }
    Ok(json!({ "mod": id, "problems": check.problems }))
}

impl Check<'_> {
    fn item(&mut self, item: &ItemRef, warnings: &mut Vec<String>) {
        let rel = &item.rel;
        let bytes = match equipment::read(self.m, rel) {
            Ok(bytes) => bytes,
            Err(e) => return self.problems.push(e.to_string()),
        };
        let parsed = if item.kind == Kind::Rack && !item.is_patch() {
            Document::parse_rack(&bytes)
        } else {
            Document::parse(&bytes)
        };
        let doc = match parsed {
            Ok(doc) => doc,
            Err(e) => return self.problems.push(format!("{rel}: {e}")),
        };
        match (item.kind, item.is_patch()) {
            (Kind::Gun | Kind::Shield, false) => self.gun_or_shield(item, &doc, warnings),
            (Kind::Gun | Kind::Shield, true) => {
                let Some(game) = self.game_files.get(item.target()) else {
                    return self.only_json("patch of a file the modding kit has no copy of", rel);
                };
                match Document::patched(game.clone(), &bytes) {
                    Ok(doc) => self.gun_or_shield(item, &doc, warnings),
                    Err(e) => self.problems.push(format!("{rel}: {e}")),
                }
            }
            (Kind::Rack, false) => self.rack(rel, &doc, warnings),
            (Kind::Research, false) => self.tree(rel, &doc),
            (Kind::Machine, false) => match item.custom_tsf() {
                Some(folder) => self.custom_tsf(rel, folder, &doc),
                None => self.only_json("machine", rel),
            },
            (_, true) => self.only_json("patch", rel),
            (Kind::Fcs, false) => self.only_json("aim profiles", rel),
            (Kind::Beta, false) => self.only_json("BETA classes", rel),
            (Kind::Pilots, false) => self.only_json("pilot classes", rel),
            (Kind::Strain, false) => self.only_json("servo strain", rel),
            (Kind::Other, false) => self.only_json("other", rel),
        }
    }

    fn only_json(&mut self, what: &'static str, rel: &str) {
        self.json_only.entry(what).or_default().push(rel.to_owned());
    }

    /// A patch is checked only for what it sets.
    fn gun_or_shield(&mut self, item: &ItemRef, doc: &Document, warnings: &mut Vec<String>) {
        let rel = &item.rel;
        if !doc.is_patch() && doc.text("name").trim().is_empty() {
            self.problems.push(format!("{rel}: no name"));
        }
        if let Some(l) = &self.limits {
            if item.kind == Kind::Gun {
                for spec in STATS {
                    let range = l.stat(spec.key);
                    if doc.is_set(&["stats", spec.key])
                        && let Some(value) = doc.stat(spec.key)
                        && !(range.min..=range.max).contains(&value)
                    {
                        self.problems.push(format!(
                            "{rel}: {} is {value}, outside {} to {}",
                            spec.key, range.min, range.max
                        ));
                    }
                }
            } else if doc.is_set(&["plates"])
                && let Some(plates) = doc.integer("plates")
                && !l.plates.contains(&plates)
            {
                self.problems.push(format!(
                    "{rel}: plates is {plates}, outside {} to {}",
                    l.plates.start(),
                    l.plates.end()
                ));
            }
        }
        if doc.is_set(&["model"]) {
            self.model(rel, doc.text("model"), warnings);
        }
        if doc.is_set(&["projectile"]) {
            self.projectile(rel, doc, warnings);
        }
        let unknown = doc
            .sounds()
            .filter(|(key, _)| !SOUND_KEYS.contains(key) && doc.is_set(&["sounds", key]))
            .count();
        if unknown > 0 {
            self.problems.push(format!(
                "{rel}: {unknown} sounds are not {SOUND_KEYS:?}, so the game does not read them"
            ));
        }
        for key in SOUND_KEYS {
            if doc.is_set(&["sounds", key])
                && let Some(sound) = doc.sound(key)
            {
                self.sound(rel, key, sound);
            }
        }
    }

    fn rack(&mut self, rel: &str, doc: &Document, warnings: &mut Vec<String>) {
        self.model(
            rel,
            doc.model(ModelSlot::Rack).unwrap_or_default(),
            warnings,
        );
        self.projectile(rel, doc, warnings);
        for spec in RACK_FIELDS {
            let range = self.limits.as_ref().and_then(|l| l.projectile(spec.key));
            if let Some(range) = range.and_then(|l| l.range.as_ref())
                && let Some(value) = doc.field_number(spec)
                && !range.contains(&value)
            {
                self.problems.push(format!(
                    "{rel}: {} is {value}, outside {} to {}",
                    spec.key,
                    range.start(),
                    range.end()
                ));
            }
        }
    }

    fn projectile(&mut self, rel: &str, doc: &Document, warnings: &mut Vec<String>) {
        if doc.projectile_kind().is_none() {
            let word = doc.projectile_kind_word();
            self.problems.push(format!(
                "{rel}: it cannot fire a projectile of kind {word:?}"
            ));
        }
        let model = doc.model(ModelSlot::Projectile).unwrap_or_default();
        self.model(rel, model, warnings);
    }

    /// A file of the mod's own that is not there is broken. Another may be in the game's pack.
    fn model(&mut self, rel: &str, model: &str, warnings: &mut Vec<String>) {
        if model.is_empty() {
            return;
        }
        if !self.models.contains_key(model) && self.models.len() < MAX_CHECKED_FILES {
            let found = equipment::model_source(self.m, model, self.game_dir);
            let found = found.is_ok_and(|source| source.is_some());
            self.models.insert(model.to_owned(), found);
        }
        if self.models.get(model) != Some(&false) {
            return;
        }
        if model.starts_with(&format!("res://assets/mods/{}/", self.m.manifest.id)) {
            self.problems
                .push(format!("{rel}: {model} is not in the mod"));
        } else {
            warnings.push(format!(
                "{rel}: no {model} to preview, in the mod or the modding kit"
            ));
        }
    }

    fn sound(&mut self, rel: &str, key: &str, sound: &str) {
        let limits = self.limits.as_ref();
        if !sound.starts_with("res://") {
            if let Some(l) = limits
                && !l.sounds.iter().any(|s| s == sound)
            {
                self.problems
                    .push(format!("{rel}: sound {key} is {sound:?}, not a game sound"));
            }
            return;
        }
        if !self.sounds.contains_key(sound) {
            if self.sounds.len() >= MAX_CHECKED_FILES {
                return;
            }
            let max = limits.map(|l| l.sound_megabytes);
            let found =
                equipment::sound_bytes(self.m, sound, &Default::default(), self.game_dir, max);
            let wrong = match found {
                Ok(Some(_)) => None,
                Ok(None) => Some(format!("is missing: {sound}")),
                Err(e) => Some(e.to_string()),
            };
            self.sounds.insert(sound.to_owned(), wrong);
        }
        if let Some(Some(wrong)) = self.sounds.get(sound) {
            self.problems.push(format!("{rel}: sound {key} {wrong}"));
        }
    }

    fn tree(&mut self, rel: &str, doc: &Document) {
        let id = &self.m.manifest.id;
        let manifests: Vec<_> = self.mods.iter().map(|m| &m.manifest).collect();
        let listed: BTreeSet<String> = self.m.manifest.requires.iter().cloned().collect();
        let needed = requires::needs_of(&manifests, &listed);
        for problem in self.research.problems(id, doc) {
            let line = match problem {
                Problem::UnknownPoints { node, points } => {
                    format!("{node} costs {points}, which no tree declares")
                }
                Problem::MissingNode { node, wanted } => {
                    format!("{node} requires {wanted}, which no tree has")
                }
                Problem::Loop(nodes) => {
                    format!("these nodes need each other: {}", nodes.join(", "))
                }
                Problem::OtherModsPoints { points, mod_id } => {
                    if listed.contains(&mod_id) || needed.contains(&mod_id) {
                        continue;
                    }
                    format!("costs {points}, the points of {mod_id}, which this mod does not need")
                }
            };
            self.problems.push(format!("{rel}: {line}"));
        }
    }

    fn custom_tsf(&mut self, rel: &str, folder: &str, doc: &Document) {
        if equipment::custom_base(doc).is_none() {
            self.problems.push(format!(
                "{rel}: base is not one of {:?}, so the game skips the machine",
                equipment::CUSTOM_BASES
            ));
        }
        // The game reads it from beside the tsf.json, never from its own files.
        let model = equipment::custom_model_path(folder, doc.text("model"));
        let found = equipment::model_source(self.m, &model, None);
        if !found.is_ok_and(|source| source.is_some()) {
            self.problems
                .push(format!("{rel}: {model} is not in the mod"));
        }
    }

    /// The files the editor does not list.
    fn other_files(
        &mut self,
        listed: &[ItemRef],
        warnings: &mut Vec<String>,
    ) -> ndiv_mod_manager::Result<()> {
        let listed: BTreeSet<&str> = listed.iter().map(|i| i.rel.as_str()).collect();
        let mut unchecked: BTreeMap<String, usize> = BTreeMap::new();
        let mut json_files = 0;
        for rel in self.m.list_files()? {
            if rel == game::MANIFEST_FILE || listed.contains(rel.as_str()) {
                continue;
            }
            let lower = rel.to_ascii_lowercase();
            let data = lower.starts_with("data/") || lower.starts_with("patches/");
            if !(data && lower.ends_with(".json")) {
                let extension = Path::new(&lower).extension();
                let extension = extension.map_or_else(
                    || "without an extension".to_owned(),
                    |e| format!(".{}", e.to_string_lossy()),
                );
                *unchecked.entry(extension).or_default() += 1;
                continue;
            }
            json_files += 1;
            if json_files > MAX_CHECKED_ITEMS {
                continue;
            }
            let bytes = match equipment::read(self.m, &rel) {
                Ok(bytes) => bytes,
                Err(e) => {
                    self.problems.push(e.to_string());
                    continue;
                }
            };
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
            match serde_json::from_slice::<Value>(bytes) {
                Ok(_) => self.only_json("other data", &rel),
                Err(e) => self.problems.push(format!("{rel}: {e}")),
            }
        }
        if json_files > MAX_CHECKED_ITEMS {
            warnings.push(format!(
                "{json_files} other data files; only the first {MAX_CHECKED_ITEMS} are read"
            ));
        }
        if !unchecked.is_empty() {
            let counts: Vec<String> = unchecked
                .iter()
                .map(|(extension, n)| format!("{n} {extension}"))
                .collect();
            warnings.push(format!("files not checked: {}", counts.join(", ")));
        }
        Ok(())
    }
}
