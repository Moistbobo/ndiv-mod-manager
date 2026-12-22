//! Mods that need other mods: `requires` in mod.json, read by the game from 0.7.10.
//!
//! The game's rules (MODDING.txt, "What a mod is"): ticking a mod ticks what it needs, unticking
//! one unticks what needs it, and a mod whose need doesn't load is skipped, so two mods that need
//! each other never load.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::ModManifest;

/// Every installed mod that `ids` need, directly or through another mod. `ids` themselves are left
/// out.
pub fn needs_of(mods: &[&ModManifest], ids: &BTreeSet<String>) -> BTreeSet<String> {
    spread(ids, |id| {
        mods.iter()
            .filter(|m| m.id == id)
            .flat_map(|m| &m.requires)
            .filter(|need| mods.iter().any(|m| m.id == **need))
            .cloned()
            .collect()
    })
}

/// Every mod that needs one of `ids`, directly or through another mod. `ids` themselves are left
/// out.
pub fn dependents_of(mods: &[&ModManifest], ids: &BTreeSet<String>) -> BTreeSet<String> {
    spread(ids, |id| {
        mods.iter()
            .filter(|m| m.requires.iter().any(|need| need == id))
            .map(|m| m.id.clone())
            .collect()
    })
}

/// What is reached from `start` by following `next`, without `start`.
fn spread(start: &BTreeSet<String>, next: impl Fn(&str) -> Vec<String>) -> BTreeSet<String> {
    let mut reached = start.clone();
    let mut open: Vec<String> = start.iter().cloned().collect();
    while let Some(id) = open.pop() {
        for id in next(&id) {
            if reached.insert(id.clone()) {
                open.push(id);
            }
        }
    }
    &reached - start
}

/// The switched-on mods the game will skip, each with the needs that won't load. `in_game` are the
/// mods the player put in the game's folder by hand.
pub fn unmet(
    mods: &[&ModManifest],
    enabled: &BTreeSet<String>,
    in_game: &BTreeSet<String>,
) -> BTreeMap<String, Vec<String>> {
    let on: Vec<&ModManifest> = mods
        .iter()
        .copied()
        .filter(|m| enabled.contains(&m.id))
        .collect();
    let mut loads = in_game.clone();
    // Grows from the mods that need nothing, so a circle of needs is never reached.
    loop {
        let before = loads.len();
        for m in &on {
            if m.requires.iter().all(|need| loads.contains(need)) {
                loads.insert(m.id.clone());
            }
        }
        if loads.len() == before {
            break;
        }
    }
    on.iter()
        .filter(|m| !loads.contains(&m.id))
        .map(|m| {
            let needs = m.requires.iter().filter(|n| !loads.contains(*n));
            (m.id.clone(), needs.cloned().collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, requires: &str) -> ModManifest {
        let json = format!(r#"{{"id":"{id}","name":"{id}","version":"1","requires":{requires}}}"#);
        ModManifest::parse(json.as_bytes()).unwrap()
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn needs_and_dependents_follow_the_whole_chain() {
        let all = [
            m("core", "[]"),
            m("lib", r#"["core"]"#),
            m("gun", r#"["lib","gone"]"#),
        ];
        let all: Vec<&ModManifest> = all.iter().collect();
        assert_eq!(needs_of(&all, &set(&["gun"])), set(&["core", "lib"]));
        assert_eq!(needs_of(&all, &set(&["core"])), set(&[]));
        assert_eq!(dependents_of(&all, &set(&["core"])), set(&["gun", "lib"]));
        assert_eq!(dependents_of(&all, &set(&["gun"])), set(&[]));
    }

    #[test]
    fn a_mod_is_unmet_when_a_need_is_off_absent_or_will_not_load() {
        let all = [
            m("core", "[]"),
            m("lib", r#"["core"]"#),
            m("gun", r#"["lib"]"#),
        ];
        let all: Vec<&ModManifest> = all.iter().collect();
        let on = set(&["lib", "gun"]);
        let found = unmet(&all, &on, &set(&[]));
        assert_eq!(found["lib"], ["core"]);
        assert_eq!(found["gun"], ["lib"]);
        assert!(unmet(&all, &on, &set(&["core"])).is_empty());
        assert!(unmet(&all, &set(&["core", "lib", "gun"]), &set(&[])).is_empty());
        // A mod that is off is no problem.
        assert!(unmet(&all, &set(&[]), &set(&[])).is_empty());
    }

    #[test]
    fn mods_that_need_each_other_never_load_and_the_search_ends() {
        let all = [m("a", r#"["b"]"#), m("b", r#"["a"]"#)];
        let all: Vec<&ModManifest> = all.iter().collect();
        assert_eq!(needs_of(&all, &set(&["a"])), set(&["b"]));
        assert_eq!(unmet(&all, &set(&["a", "b"]), &set(&[])).len(), 2);
    }
}
