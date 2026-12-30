//! A package of many mods, shown and ticked as one: a mod that needs two or more mods by its own
//! author. There is one level only.

use std::collections::{BTreeMap, BTreeSet};

use crate::manifest::ModManifest;
use crate::requires::{dependents_of, needs_of};

/// Collection id -> ids of the members that fold under it (never empty).
pub fn collections(mods: &[&ModManifest]) -> BTreeMap<String, BTreeSet<String>> {
    let author = |m: &ModManifest| m.author.trim().to_lowercase();
    let mut claims: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for c in mods {
        let own = author(c);
        if own.is_empty() {
            continue;
        }
        let claimed: BTreeSet<&str> = mods
            .iter()
            .filter(|m| m.id != c.id && c.requires.contains(&m.id) && author(m) == own)
            .map(|m| m.id.as_str())
            .collect();
        if claimed.len() >= 2 {
            claims.insert(&c.id, claimed);
        }
    }
    let nested: BTreeSet<&str> = claims.values().flatten().copied().collect();
    claims.retain(|id, _| !nested.contains(id));
    let mut times: BTreeMap<&str, usize> = BTreeMap::new();
    for id in claims.values().flatten() {
        *times.entry(id).or_default() += 1;
    }
    claims
        .into_iter()
        .filter_map(|(id, claimed)| {
            let members: BTreeSet<String> = claimed
                .into_iter()
                .filter(|member| times[member] == 1)
                .map(str::to_owned)
                .collect();
            (!members.is_empty()).then(|| (id.to_owned(), members))
        })
        .collect()
}

/// How much of a collection is ticked, counting its own entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticks {
    On,
    Partly,
    Off,
}

pub fn ticks(id: &str, members: &BTreeSet<String>, enabled: &BTreeSet<String>) -> Ticks {
    let entry = usize::from(enabled.contains(id));
    match entry + members.intersection(enabled).count() {
        0 => Ticks::Off,
        on if on > members.len() => Ticks::On,
        _ => Ticks::Partly,
    }
}

/// What one unticking turns off. `members` are implied by a collection row; `asked` were named.
/// A member that a ticked mod outside the collection needs stays on.
pub fn untick(
    mods: &[&ModManifest],
    enabled: &BTreeSet<String>,
    asked: &BTreeSet<String>,
    members: &BTreeSet<String>,
) -> BTreeSet<String> {
    let certain = asked | &dependents_of(mods, asked);
    let keepers = &(enabled - &certain) - members;
    let kept = &needs_of(mods, &keepers) & members;
    let off = asked | &(members - &kept);
    &off | &dependents_of(mods, &off)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: &str, author: &str, requires: &[&str]) -> ModManifest {
        ModManifest {
            id: id.into(),
            name: id.into(),
            version: "1".into(),
            author: author.into(),
            description: String::new(),
            game_version: String::new(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
            settings: Vec::new(),
        }
    }

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    /// Each collection with its members.
    fn found(mods: &[ModManifest]) -> Vec<(String, Vec<String>)> {
        let mods: Vec<&ModManifest> = mods.iter().collect();
        collections(&mods)
            .into_iter()
            .map(|(id, members)| (id, members.into_iter().collect()))
            .collect()
    }

    fn one(id: &str, members: &[&str]) -> (String, Vec<String>) {
        (id.into(), members.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn a_mod_that_needs_two_of_its_authors_mods_is_a_collection() {
        let mods = [
            m("all", "Ann", &["a", "b", "lib", "gone"]),
            m("a", " ann ", &[]),
            m("b", "ANN", &[]),
            m("lib", "Bo", &[]),
            m("only_one", "Ann", &["a", "lib"]),
        ];
        assert_eq!(found(&mods), [one("all", &["a", "b"])]);
    }

    #[test]
    fn needs_by_other_authors_and_blank_authors_fold_nothing() {
        let patch = [
            m("patch", "Cy", &["a", "b"]),
            m("a", "Ann", &[]),
            m("b", "Bo", &[]),
        ];
        assert!(found(&patch).is_empty());
        let blank = [
            m("all", " ", &["a", "b"]),
            m("a", " ", &[]),
            m("b", "", &[]),
        ];
        assert!(found(&blank).is_empty());
    }

    #[test]
    fn a_member_of_two_collections_stays_top_level() {
        let mods = [
            m("x", "Ann", &["a", "shared"]),
            m("y", "Ann", &["b", "shared"]),
            m("a", "Ann", &[]),
            m("b", "Ann", &[]),
            m("shared", "Ann", &[]),
        ];
        assert_eq!(found(&mods), [one("x", &["a"]), one("y", &["b"])]);
    }

    #[test]
    fn there_is_one_level_and_the_outer_collection_wins() {
        let mods = [
            m("outer", "Ann", &["inner", "c"]),
            m("inner", "Ann", &["a", "b"]),
            m("a", "Ann", &[]),
            m("b", "Ann", &[]),
            m("c", "Ann", &[]),
        ];
        assert_eq!(found(&mods), [one("outer", &["c", "inner"])]);
        let circle = [
            m("x", "Ann", &["y", "a"]),
            m("y", "Ann", &["x", "a"]),
            m("a", "Ann", &[]),
        ];
        assert!(found(&circle).is_empty());
    }

    #[test]
    fn a_collection_is_on_partly_on_or_off() {
        let members = set(&["a", "b"]);
        for (enabled, want) in [
            (&["all", "a", "b"][..], Ticks::On),
            (&["a", "b"], Ticks::Partly),
            (&["all"], Ticks::Partly),
            (&["other"], Ticks::Off),
        ] {
            assert_eq!(ticks("all", &members, &set(enabled)), want, "{enabled:?}");
        }
    }

    #[test]
    fn unticking_keeps_what_an_outside_ticked_mod_needs() {
        let mods = [
            m("all", "Ann", &["a", "b", "c"]),
            m("a", "Ann", &["core"]),
            m("b", "Ann", &[]),
            m("c", "Ann", &[]),
            m("core", "Ann", &[]),
            m("outside", "Bo", &["a"]),
            m("addon", "Bo", &["all", "c"]),
        ];
        let mods: Vec<&ModManifest> = mods.iter().collect();
        let members = set(&["a", "b", "c", "core"]);
        let enabled = set(&["all", "a", "b", "c", "core", "outside", "addon"]);
        assert_eq!(
            untick(&mods, &enabled, &set(&["all"]), &members),
            set(&["all", "addon", "b", "c"]),
            "`outside` needs `a`, which needs `core`; `addon` goes with the entry"
        );
        assert_eq!(
            untick(&mods, &enabled, &set(&["a"]), &set(&[])),
            set(&["a", "all", "addon", "outside"]),
            "a named mod takes what needs it"
        );
    }
}
