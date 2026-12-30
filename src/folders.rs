//! folders.json and pilot_folders.json: the folders the player sorts the mod and pilot lists into,
//! and the rules that sort mods by what they hold. Folders only arrange the list. They change
//! nothing about which mods or pilots load.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::config::Versioned;
use crate::equipment::{self, Kind};
use crate::profiles::MAX_NAME;
use crate::store::StoreMod;
use crate::text;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct Folders {
    version: u32,
    /// Every folder, empty ones too. No two differ only in case.
    names: BTreeSet<String>,
    /// The folder of each mod that is in one, by mod id.
    mods: BTreeMap<String, String>,
}

/// The file as written, before it is tidied.
#[derive(Deserialize)]
struct Stored {
    version: u32,
    #[serde(default)]
    names: BTreeSet<String>,
    #[serde(default)]
    mods: BTreeMap<String, String>,
}

impl From<Stored> for Folders {
    /// A file edited by hand may file a mod under a folder it does not list.
    fn from(s: Stored) -> Self {
        let mut folders = Folders {
            version: s.version,
            ..Folders::default()
        };
        for name in s.names {
            folders.create(&name);
        }
        for (id, name) in s.mods {
            let name = folders.create(&name);
            folders.mods.insert(id, name);
        }
        folders
    }
}

impl Default for Folders {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            names: BTreeSet::new(),
            mods: BTreeMap::new(),
        }
    }
}

impl Versioned for Folders {
    const VERSION: u32 = 1;
}

impl Folders {
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Every folder's name, ignoring case in the order.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// The folder that holds the mod.
    pub fn of(&self, id: &str) -> Option<&str> {
        self.mods.get(id).map(String::as_str)
    }

    /// The folder of this name, as it is spelled.
    fn find(&self, name: &str) -> Option<&String> {
        let lower = name.to_lowercase();
        self.names.iter().find(|n| n.to_lowercase() == lower)
    }

    /// The name as it would be saved, or why it can't be. `renaming` is a folder whose own name
    /// does not count as taken.
    pub fn check_name(&self, name: &str, renaming: Option<&str>) -> Result<String, &'static str> {
        let name = name.trim();
        if name.is_empty() {
            return Err(text::type_a_name());
        }
        if name.chars().count() > MAX_NAME {
            return Err(text::name_too_long());
        }
        match self.find(name) {
            Some(taken) if Some(taken.as_str()) != renaming => Err(text::folder_exists()),
            _ => Ok(name.to_owned()),
        }
    }

    /// Makes the folder, unless one of this name is there already. Returns its name.
    pub fn create(&mut self, name: &str) -> String {
        let name = name.trim();
        if let Some(there) = self.find(name) {
            return there.clone();
        }
        self.names.insert(name.to_owned());
        name.to_owned()
    }

    /// The caller has checked the new name with `check_name`. False when there is no such folder.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        if !self.names.remove(from) {
            return false;
        }
        let to = to.trim();
        self.names.insert(to.to_owned());
        for folder in self.mods.values_mut().filter(|f| *f == from) {
            *folder = to.to_owned();
        }
        true
    }

    /// Removes the folder. Its mods stay installed, in no folder.
    pub fn delete(&mut self, name: &str) {
        self.names.remove(name);
        self.mods.retain(|_, folder| folder != name);
    }

    /// Moves mods into the folder `to`, which is made if need be, or out of any folder.
    pub fn file<'a>(&mut self, ids: impl IntoIterator<Item = &'a String>, to: Option<&str>) {
        let to = to.map(|name| self.create(name));
        for id in ids {
            match &to {
                Some(folder) => self.mods.insert(id.clone(), folder.clone()),
                None => self.mods.remove(id),
            };
        }
    }

    /// Forgets a mod that no longer exists.
    pub fn forget(&mut self, id: &str) {
        self.mods.remove(id);
    }

    /// Takes on another install's folders. A mod that is in a folder here stays there.
    pub fn merge(&mut self, other: &Folders) {
        for name in &other.names {
            self.create(name);
        }
        for (id, name) in &other.mods {
            if !self.mods.contains_key(id) {
                let name = self.create(name);
                self.mods.insert(id.clone(), name);
            }
        }
    }

    /// Files each mod of a `plan` in its category's folder.
    pub fn apply(&mut self, plan: &BTreeMap<String, Category>) {
        for (id, category) in plan {
            if !self.mods.contains_key(id) {
                self.file([id], Some(category.folder_name()));
            }
        }
    }
}

/// Where auto categorize puts a mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Guns,
    Shields,
    Racks,
    Machines,
    Fcs,
    Beta,
    Pilots,
    Strain,
    Research,
    /// Items of more than one type.
    Mixed,
    /// A collection, which is never split.
    Packages,
    /// No item the manager can tell the type of, such as textures or sounds.
    Other,
}

impl Category {
    /// By the types of a mod's items. A research tree only counts on its own, because a mod
    /// brings one to unlock its other items.
    pub fn of(kinds: impl IntoIterator<Item = Kind>) -> Category {
        let mut kinds: BTreeSet<Kind> = kinds.into_iter().collect();
        kinds.remove(&Kind::Other);
        if kinds.len() > 1 {
            kinds.remove(&Kind::Research);
        }
        let mut kinds = kinds.into_iter();
        match (kinds.next(), kinds.next()) {
            (Some(_), Some(_)) => Category::Mixed,
            (Some(Kind::Gun), None) => Category::Guns,
            (Some(Kind::Shield), None) => Category::Shields,
            (Some(Kind::Rack), None) => Category::Racks,
            (Some(Kind::Machine), None) => Category::Machines,
            (Some(Kind::Fcs), None) => Category::Fcs,
            (Some(Kind::Beta), None) => Category::Beta,
            (Some(Kind::Pilots), None) => Category::Pilots,
            (Some(Kind::Strain), None) => Category::Strain,
            (Some(Kind::Research), None) => Category::Research,
            (Some(Kind::Other) | None, _) => Category::Other,
        }
    }

    pub fn folder_name(self) -> &'static str {
        match self {
            Category::Guns => text::folder_guns(),
            Category::Shields => text::folder_shields(),
            Category::Racks => text::folder_racks(),
            Category::Machines => text::folder_machines(),
            Category::Fcs => text::folder_fcs(),
            Category::Beta => text::folder_beta(),
            Category::Pilots => text::folder_pilots(),
            Category::Strain => text::folder_strain(),
            Category::Research => text::folder_research(),
            Category::Mixed => text::folder_mixed(),
            Category::Packages => text::folder_packages(),
            Category::Other => text::folder_other(),
        }
    }
}

/// What auto categorize would do: the mods that are in no folder, each with its category. A
/// collection goes by its own entry, and takes its members with it. A mod whose files can't be
/// read is left out.
pub fn plan(
    mods: &[StoreMod],
    collections: &BTreeMap<String, BTreeSet<String>>,
    folders: &Folders,
) -> BTreeMap<String, Category> {
    let members: BTreeSet<&String> = collections.values().flatten().collect();
    let mut plan = BTreeMap::new();
    for m in mods {
        let id = &m.manifest.id;
        if members.contains(id) || folders.of(id).is_some() {
            continue;
        }
        if let Some(members) = collections.get(id) {
            plan.insert(id.clone(), Category::Packages);
            plan.extend(members.iter().map(|m| (m.clone(), Category::Packages)));
            continue;
        }
        match equipment::items(m) {
            Ok(items) => {
                let category = Category::of(items.into_iter().map(|item| item.kind));
                plan.insert(id.clone(), category);
            }
            Err(e) => log::warn!("categorize: {id}: {e}"),
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::fs;
    use std::path::Path;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    fn put(root: &Path, id: &str, files: &[&str]) {
        let dir = root.join(id);
        fs::create_dir_all(&dir).unwrap();
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#);
        fs::write(dir.join("mod.json"), manifest).unwrap();
        for file in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "{}").unwrap();
        }
    }

    #[test]
    fn a_mod_is_in_one_folder_and_names_ignore_case() {
        let mut folders = Folders::default();
        folders.file(&ids(&["a", "b"]), Some("Guns"));
        folders.file(&ids(&["b"]), Some("Big ones"));
        assert_eq!(
            (folders.of("a"), folders.of("b")),
            (Some("Guns"), Some("Big ones"))
        );
        assert_eq!(folders.create(" GUNS "), "Guns");
        assert_eq!(folders.names(), ["Big ones", "Guns"]);
        assert!(folders.check_name("guns", None).is_err());
        assert_eq!(folders.check_name("guns", Some("Guns")), Ok("guns".into()));
        assert!(folders.rename("Guns", "guns"));
        assert_eq!(folders.of("a"), Some("guns"));
        folders.delete("guns");
        assert_eq!((folders.of("a"), folders.of("b")), (None, Some("Big ones")));
        folders.file(&ids(&["b"]), None);
        assert_eq!(folders.of("b"), None);
        assert_eq!(folders.names(), ["Big ones"]);
    }

    #[test]
    fn a_file_edited_by_hand_is_tidied() {
        let folders: Folders =
            serde_json::from_str(r#"{"version":1,"names":["Guns"],"mods":{"a":"guns","b":"New"}}"#)
                .unwrap();
        assert_eq!(folders.names(), ["Guns", "New"]);
        assert_eq!(folders.of("a"), Some("Guns"));
    }

    #[test]
    fn merging_keeps_where_a_mod_already_is() {
        let mut here = Folders::default();
        here.file(&ids(&["a"]), Some("Mine"));
        let mut there = Folders::default();
        there.file(&ids(&["a", "b"]), Some("Theirs"));
        here.merge(&there);
        assert_eq!((here.of("a"), here.of("b")), (Some("Mine"), Some("Theirs")));
    }

    #[test]
    fn categories_go_by_the_types_of_the_items() {
        use Kind::*;
        for (kinds, expected) in [
            (vec![Gun, Gun], Category::Guns),
            (vec![Gun, Research], Category::Guns),
            (vec![Research], Category::Research),
            (vec![Machine, Other], Category::Machines),
            (vec![Gun, Machine], Category::Mixed),
            (vec![Other], Category::Other),
            (vec![], Category::Other),
        ] {
            assert_eq!(Category::of(kinds.clone()), expected, "{kinds:?}");
        }
    }

    #[test]
    fn a_plan_files_unfiled_mods_and_keeps_a_collection_whole() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), "gun", &["data/equipment/guns/x.json"]);
        put(tmp.path(), "machine", &["data/tsf_stats/x.json"]);
        put(
            tmp.path(),
            "both",
            &["data/equipment/guns/y.json", "data/tsf_stats/y.json"],
        );
        put(tmp.path(), "skin", &["textures/a.png"]);
        put(tmp.path(), "mine", &["data/equipment/guns/z.json"]);
        put(tmp.path(), "pack", &[]);
        put(tmp.path(), "part", &["data/equipment/guns/p.json"]);
        let mods = Store::new(tmp.path().to_path_buf()).scan().unwrap().mods;
        let collections =
            BTreeMap::from([("pack".to_string(), BTreeSet::from(["part".to_string()]))]);
        let mut folders = Folders::default();
        folders.file(&ids(&["mine"]), Some("Mine"));

        let plan = plan(&mods, &collections, &folders);

        let planned: Vec<(&str, Category)> = plan.iter().map(|(id, c)| (id.as_str(), *c)).collect();
        assert_eq!(
            planned,
            [
                ("both", Category::Mixed),
                ("gun", Category::Guns),
                ("machine", Category::Machines),
                ("pack", Category::Packages),
                ("part", Category::Packages),
                ("skin", Category::Other),
            ]
        );
        folders.apply(&plan);
        assert_eq!(folders.of("gun"), Some("Guns"));
        assert_eq!(folders.of("mine"), Some("Mine"));
    }
}
