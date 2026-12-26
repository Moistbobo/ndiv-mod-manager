//! The mod list's rows: mods by name, with a collection's members under it.

use std::collections::{BTreeMap, BTreeSet};

use ndiv_mod_manager::collection::{self, Ticks};
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::store::StoreMod;

pub struct Line<'a> {
    pub m: &'a StoreMod,
    pub kind: Kind<'a>,
}

pub enum Kind<'a> {
    /// A mod that is in no collection, with its number among the top-level rows.
    Plain {
        number: usize,
    },
    Collection {
        number: usize,
        ticks: Ticks,
        /// Members ticked, and members in all.
        on: usize,
        total: usize,
        open: bool,
        /// The members' ids while it is folded.
        folded: Vec<&'a str>,
    },
    Member,
}

/// The rows to show, top to bottom. `matches` is the filter box, `admits` the switch above the
/// list. A collection whose own entry does not match, but a member does, is open for as long.
pub fn lines<'a>(
    mods: &'a [StoreMod],
    collections: &'a BTreeMap<String, BTreeSet<String>>,
    unfolded: &BTreeSet<String>,
    enabled: &BTreeSet<String>,
    matches: impl Fn(&ModManifest) -> bool,
    admits: impl Fn(bool) -> bool,
) -> Vec<Line<'a>> {
    let mut sorted: Vec<&StoreMod> = mods.iter().collect();
    sorted.sort_by_key(|m| m.manifest.name.to_lowercase());
    let member_ids: BTreeSet<&String> = collections.values().flatten().collect();
    let passes = |m: &StoreMod| admits(enabled.contains(&m.manifest.id));
    let top = sorted
        .iter()
        .filter(|m| !member_ids.contains(&m.manifest.id));
    let mut lines = Vec::new();
    // Numbers count all top-level rows, which the filter does not change.
    for (number, &m) in (1..).zip(top) {
        let id = &m.manifest.id;
        let Some(ids) = collections.get(id) else {
            if matches(&m.manifest) && passes(m) {
                let kind = Kind::Plain { number };
                lines.push(Line { m, kind });
            }
            continue;
        };
        let members: Vec<&StoreMod> = sorted
            .iter()
            .copied()
            .filter(|m| ids.contains(&m.manifest.id))
            .collect();
        let entry_matches = matches(&m.manifest);
        let found: Vec<&StoreMod> = members
            .iter()
            .copied()
            .filter(|member| entry_matches || matches(&member.manifest))
            .collect();
        let shown: Vec<&StoreMod> = found.iter().copied().filter(|m| passes(m)).collect();
        if !(entry_matches && passes(m)) && shown.is_empty() {
            continue;
        }
        let open = unfolded.contains(id) || (!entry_matches && !found.is_empty());
        let folded = if open {
            Vec::new()
        } else {
            members.iter().map(|m| m.manifest.id.as_str()).collect()
        };
        let kind = Kind::Collection {
            number,
            ticks: collection::ticks(id, ids, enabled),
            on: ids.intersection(enabled).count(),
            total: ids.len(),
            open,
            folded,
        };
        lines.push(Line { m, kind });
        if open {
            lines.extend(shown.into_iter().map(|m| Line {
                m,
                kind: Kind::Member,
            }));
        }
    }
    lines
}
