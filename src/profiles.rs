//! profiles.json: named sets of ticked mods, one of which is always active.

use crate::text;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::{self, Versioned};
use crate::error::{Error, Result};

/// The profile the manager starts with.
pub const DEFAULT_NAME: &str = "Default";
/// Longest name, in characters: it has to fit the drop-down.
pub const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Stored")]
pub struct Profiles {
    version: u32,
    /// Always a key of `profiles`.
    active: String,
    profiles: BTreeMap<String, BTreeSet<String>>,
    /// The script mods that are on, by profile, in order of priority: the last wins a clash.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    scripts: BTreeMap<String, Vec<String>>,
}

/// The file as written, before it is checked.
#[derive(Deserialize)]
struct Stored {
    version: u32,
    active: String,
    profiles: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    scripts: BTreeMap<String, Vec<String>>,
}

impl TryFrom<Stored> for Profiles {
    type Error = String;

    /// A missing active profile is an error: picking another would unlink its mods.
    fn try_from(s: Stored) -> std::result::Result<Self, String> {
        if !s.profiles.contains_key(&s.active) {
            return Err(text::active_profile_missing(&s.active));
        }
        Ok(Self {
            version: s.version,
            active: s.active,
            profiles: s.profiles,
            scripts: s.scripts,
        })
    }
}

impl Default for Profiles {
    fn default() -> Self {
        Self::starting_with(BTreeSet::new())
    }
}

impl Versioned for Profiles {
    const VERSION: u32 = 1;
}

impl Profiles {
    fn starting_with(ticked: BTreeSet<String>) -> Self {
        Self {
            version: Self::VERSION,
            active: DEFAULT_NAME.into(),
            profiles: BTreeMap::from([(DEFAULT_NAME.into(), ticked)]),
            scripts: BTreeMap::new(),
        }
    }

    /// Loads the file. Without one, writes a first profile holding `ticked`, which is what
    /// config.json kept before there were profiles.
    pub fn open(path: &Path, ticked: &BTreeSet<String>) -> Result<Self> {
        if path.try_exists().map_err(Error::io(path))? {
            return config::load(path);
        }
        let first = Self::starting_with(ticked.clone());
        config::save(path, &first)?;
        Ok(first)
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    /// Every profile's name, ignoring case in the order.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.profiles.keys().map(String::as_str).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// The mods ticked in the profile `name`; `None` when there is no such profile.
    pub fn ticks(&self, name: &str) -> Option<&BTreeSet<String>> {
        self.profiles.get(name)
    }

    /// Adds a profile with these ticks, without making it active. The caller has checked the
    /// name with `check_name`.
    pub(crate) fn add(&mut self, name: &str, ticked: BTreeSet<String>) {
        self.profiles.insert(name.into(), ticked);
    }

    /// The mods ticked in the active profile.
    pub fn enabled(&self) -> &BTreeSet<String> {
        &self.profiles[&self.active]
    }

    fn enabled_mut(&mut self) -> &mut BTreeSet<String> {
        self.profiles.entry(self.active.clone()).or_default()
    }

    pub fn set(&mut self, id: &str, on: bool) {
        if on {
            self.enabled_mut().insert(id.into());
        } else {
            self.enabled_mut().remove(id);
        }
    }

    /// The script mods that are on in the active profile. The last wins a clash.
    pub fn scripts(&self) -> &[String] {
        self.scripts.get(&self.active).map_or(&[], Vec::as_slice)
    }

    /// Turns a script mod on, as the last one, or off. One that is on already keeps its place.
    pub fn set_script(&mut self, id: &str, on: bool) {
        let scripts = self.scripts.entry(self.active.clone()).or_default();
        if !on {
            scripts.retain(|s| s != id);
        } else if !scripts.iter().any(|s| s == id) {
            scripts.push(id.into());
        }
        self.scripts.retain(|_, scripts| !scripts.is_empty());
    }

    /// Moves a script mod up or down in the active profile, by trading places with the nearest one
    /// that is `loaded`. Does nothing when there is none on that side.
    pub fn move_script(&mut self, id: &str, up: bool, loaded: &BTreeSet<String>) {
        let Some(scripts) = self.scripts.get_mut(&self.active) else {
            return;
        };
        let Some(from) = scripts.iter().position(|s| s == id) else {
            return;
        };
        let to = if up {
            (0..from).rfind(|at| loaded.contains(&scripts[*at]))
        } else {
            (from + 1..scripts.len()).find(|at| loaded.contains(&scripts[*at]))
        };
        if let Some(to) = to {
            scripts.swap(from, to);
        }
    }

    /// Moves a script mod to where `onto` is in the active profile. Those between shift one
    /// place toward where it was.
    pub fn move_script_to(&mut self, id: &str, onto: &str) {
        let Some(scripts) = self.scripts.get_mut(&self.active) else {
            return;
        };
        let at = |id: &str| scripts.iter().position(|s| s == id);
        if let (Some(from), Some(to)) = (at(id), at(onto)) {
            let moved = scripts.remove(from);
            scripts.insert(to, moved);
        }
    }

    /// Ticks these mods in every profile that has the script mod on.
    pub(crate) fn tick_where_script_on(&mut self, script: &str, ids: &BTreeSet<String>) {
        for (profile, scripts) in &self.scripts {
            if let Some(ticked) = self.profiles.get_mut(profile)
                && scripts.iter().any(|s| s == script)
            {
                ticked.extend(ids.iter().cloned());
            }
        }
    }

    /// Turns off a script mod that no longer exists, in every profile.
    pub fn forget_script(&mut self, id: &str) {
        for scripts in self.scripts.values_mut() {
            scripts.retain(|s| s != id);
        }
        self.scripts.retain(|_, scripts| !scripts.is_empty());
    }

    /// The same profiles with no script mod on. An export does not carry script mods, and one
    /// from elsewhere must not turn one on.
    pub(crate) fn without_scripts(mut self) -> Self {
        self.scripts.clear();
        self
    }

    /// Unticks a mod that no longer exists, in every profile.
    pub fn forget_mod(&mut self, id: &str) {
        for ticked in self.profiles.values_mut() {
            ticked.remove(id);
        }
    }

    /// False when there is no such profile.
    pub fn select(&mut self, name: &str) -> bool {
        let found = self.profiles.contains_key(name);
        if found {
            self.active = name.into();
        }
        found
    }

    /// The name as it would be saved, or why it can't be. `renaming` is a profile whose own name
    /// does not count as taken.
    pub fn check_name(
        &self,
        name: &str,
        renaming: Option<&str>,
    ) -> std::result::Result<String, &'static str> {
        let name = name.trim();
        if name.is_empty() {
            return Err(text::type_a_name());
        }
        if name.chars().count() > MAX_NAME {
            return Err(text::name_too_long());
        }
        let lower = name.to_lowercase();
        let taken = self
            .profiles
            .keys()
            .any(|n| Some(n.as_str()) != renaming && n.to_lowercase() == lower);
        if taken {
            return Err(text::name_taken());
        }
        Ok(name.into())
    }

    /// Adds a profile with the active one's ticks, and makes it active.
    pub fn create(&mut self, name: &str) -> std::result::Result<(), &'static str> {
        let name = self.check_name(name, None)?;
        let ticked = self.enabled().clone();
        self.profiles.insert(name.clone(), ticked);
        if let Some(scripts) = self.scripts.get(&self.active).cloned() {
            self.scripts.insert(name.clone(), scripts);
        }
        self.active = name;
        Ok(())
    }

    /// Renames the active profile.
    pub fn rename(&mut self, name: &str) -> std::result::Result<(), &'static str> {
        let name = self.check_name(name, Some(&self.active))?;
        let ticked = self.profiles.remove(&self.active).unwrap_or_default();
        self.profiles.insert(name.clone(), ticked);
        if let Some(scripts) = self.scripts.remove(&self.active) {
            self.scripts.insert(name.clone(), scripts);
        }
        self.active = name;
        Ok(())
    }

    /// Renames the profile `from`, leaving the active one as it was unless it is that one.
    /// `false` when there is no such profile. A refused name changes nothing.
    pub fn rename_named(
        &mut self,
        from: &str,
        to: &str,
    ) -> std::result::Result<bool, &'static str> {
        let was = self.active.clone();
        if !self.select(from) {
            return Ok(false);
        }
        let renamed = self.rename(to);
        if renamed.is_err() || was != from {
            self.active = was;
        }
        renamed.map(|()| true)
    }

    /// Deletes the profile `name`, leaving the active one as it was unless it is that one.
    /// `false` when there is no such profile or it is the last.
    pub fn delete_named(&mut self, name: &str) -> bool {
        if !self.profiles.contains_key(name) || !self.can_delete() {
            return false;
        }
        if self.active == name {
            return self.delete_active();
        }
        self.scripts.remove(name);
        self.profiles.remove(name).is_some()
    }

    pub fn can_delete(&self) -> bool {
        self.profiles.len() > 1
    }

    /// Deletes the active profile and selects the first one left. The last one stays.
    pub fn delete_active(&mut self) -> bool {
        if !self.can_delete() {
            return false;
        }
        self.profiles.remove(&self.active);
        self.scripts.remove(&self.active);
        let next = self.names()[0].to_owned();
        self.active = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn changing_another_profile_leaves_the_active_one() {
        let mut p = Profiles::default();
        p.create("B").unwrap();
        p.create("C").unwrap();
        assert!(p.select("B"));
        assert!(p.rename_named("C", "B").is_err());
        assert_eq!(p.active(), "B", "a refused name changes nothing");
        assert_eq!(p.rename_named("C", "D"), Ok(true));
        assert_eq!(p.active(), "B");
        assert!(p.delete_named("D"));
        assert_eq!(p.active(), "B");
        assert!(p.delete_named("B"));
        assert_eq!(p.active(), DEFAULT_NAME);
        assert!(!p.delete_named(DEFAULT_NAME), "the last one stays");
    }

    #[test]
    fn the_first_profile_takes_the_old_ticks_and_only_once() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("profiles.json");
        let first = Profiles::open(&p, &ids(&["mk57"])).unwrap();
        assert_eq!(first.active(), DEFAULT_NAME);
        assert_eq!(first.enabled(), &ids(&["mk57"]));
        assert_eq!(Profiles::open(&p, &ids(&["other"])).unwrap(), first);
    }

    #[test]
    fn each_profile_keeps_its_own_ticks() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("profiles.json");
        let mut p = Profiles::open(&path, &ids(&["a"])).unwrap();
        p.create(" Heavy ").unwrap();
        assert_eq!((p.active(), p.enabled()), ("Heavy", &ids(&["a"])));
        p.set("b", true);
        p.set("a", false);
        assert!(p.select(DEFAULT_NAME));
        assert_eq!(p.enabled(), &ids(&["a"]));
        assert!(!p.select("nothing"));
        assert!(p.select("Heavy"));
        config::save(&path, &p).unwrap();
        let back = Profiles::open(&path, &ids(&[])).unwrap();
        assert_eq!((back.active(), back.enabled()), ("Heavy", &ids(&["b"])));
    }

    #[test]
    fn a_script_moves_past_those_that_are_not_loaded() {
        let mut p = Profiles::default();
        for id in ["a", "gone", "b", "new", "c"] {
            p.set_script(id, true);
        }
        let loaded = ids(&["a", "b", "c"]);
        p.move_script("a", false, &loaded);
        assert_eq!(p.scripts(), ["b", "gone", "a", "new", "c"]);
        p.move_script("c", true, &loaded);
        assert_eq!(p.scripts(), ["b", "gone", "c", "new", "a"]);

        let ends = p.clone();
        p.move_script("b", true, &loaded);
        p.move_script("a", false, &loaded);
        p.move_script("off", true, &loaded);
        assert_eq!(p, ends);
    }

    #[test]
    fn names_are_trimmed_and_unique_ignoring_case() {
        let mut p = Profiles::default();
        p.create("Heavy").unwrap();
        assert!(p.create("  ").is_err());
        assert!(p.create("heavy").is_err());
        assert!(p.create(&"x".repeat(MAX_NAME + 1)).is_err());
        assert!(p.rename("default").is_err());
        p.rename("HEAVY").unwrap();
        assert_eq!(p.names(), ["Default", "HEAVY"]);
    }

    #[test]
    fn deleting_leaves_at_least_one_and_a_deleted_mod_leaves_them_all() {
        let mut p = Profiles::default();
        p.set("a", true);
        p.create("Two").unwrap();
        p.forget_mod("a");
        assert!(p.enabled().is_empty());
        assert!(p.delete_active());
        assert_eq!(p.active(), DEFAULT_NAME);
        assert!(p.enabled().is_empty());
        assert!(!p.delete_active());
        assert_eq!(p.names(), [DEFAULT_NAME]);
    }

    #[test]
    fn a_file_whose_active_profile_is_gone_is_an_error_and_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("profiles.json");
        let text = r#"{"version":1,"active":"gone","profiles":{"a":["x"]}}"#;
        std::fs::write(&p, text).unwrap();
        assert!(Profiles::open(&p, &ids(&[])).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), text);
    }
}
