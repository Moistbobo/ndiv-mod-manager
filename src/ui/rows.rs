//! The mod list's rows: folders, then the mods in none. Mods go by name, with a collection's
//! members under it.

use std::collections::{BTreeMap, BTreeSet};

use ndiv_mod_manager::collection::{self, Ticks};
use ndiv_mod_manager::folders::Folders;
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::store::StoreMod;

pub enum Row<'a> {
    Folder(Folder<'a>),
    Mod(Line<'a>),
}

/// A folder's own row.
pub struct Folder<'a> {
    pub name: &'a str,
    pub open: bool,
    pub ticks: Ticks,
    /// Mods ticked, and mods in all, members of collections included.
    pub on: usize,
    pub total: usize,
    /// The mods filed here, without the members their collections bring.
    pub ids: Vec<&'a str>,
    pub members: Vec<&'a str>,
}

pub struct Line<'a> {
    pub m: &'a StoreMod,
    pub kind: Kind<'a>,
    /// Whether the row is inside a folder.
    pub filed: bool,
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
        /// The members a selected row takes with it: all of them, or none while it is open with
        /// some hidden, so that nothing unseen is acted on.
        stands_for: Vec<&'a str>,
        /// The entry itself does not pass, and is here only to head the members that do. Select
        /// All passes it by.
        heading: bool,
    },
    Member,
}

/// What the player has set about the list.
pub struct View<'a, 'u, M, A> {
    pub collections: &'a BTreeMap<String, BTreeSet<String>>,
    /// The collections shown open.
    pub unfolded: &'u BTreeSet<String>,
    pub folders: Option<&'a Folders>,
    pub unfolded_folders: &'u BTreeSet<String>,
    pub enabled: &'a BTreeSet<String>,
    /// The filter box, and whether anything is typed in it.
    pub matches: M,
    pub filtering: bool,
    /// The switch above the list.
    pub admits: A,
}

/// The rows to show, top to bottom. A collection whose own entry does not match, but a member
/// does, is open for as long, and so is a folder with a match while the filter box is in use. A
/// collection is in the folder of its entry.
pub fn rows<'a, M, A>(mods: &'a [StoreMod], view: View<'a, '_, M, A>) -> Vec<Row<'a>>
where
    M: Fn(&ModManifest) -> bool,
    A: Fn(bool) -> bool,
{
    let mut sorted: Vec<&StoreMod> = mods.iter().collect();
    sorted.sort_by_cached_key(|m| m.manifest.name.to_lowercase());
    let member_ids: BTreeSet<&String> = view.collections.values().flatten().collect();
    let top: Vec<&StoreMod> = sorted
        .iter()
        .copied()
        .filter(|m| !member_ids.contains(&m.manifest.id))
        .collect();
    let folder_of = |m: &StoreMod| view.folders.and_then(|f| f.of(&m.manifest.id));
    let names = view.folders.map(Folders::names).unwrap_or_default();
    let everything = (view.admits)(true) && (view.admits)(false);
    // Numbers count all top-level rows, which the filter and the folding do not change.
    let mut number = 0;
    let mut rows = Vec::new();
    for name in names.into_iter().map(Some).chain([None]) {
        let mut inside = Vec::new();
        let mut ids = Vec::new();
        let mut members = Vec::new();
        for &m in top.iter().filter(|m| folder_of(m) == name) {
            number += 1;
            let id = m.manifest.id.as_str();
            ids.push(id);
            members.extend(
                view.collections
                    .get(id)
                    .into_iter()
                    .flatten()
                    .map(String::as_str),
            );
            lines(&sorted, &view, m, number, name.is_some(), &mut inside);
        }
        let Some(name) = name else {
            rows.extend(inside.into_iter().map(Row::Mod));
            continue;
        };
        // An empty folder is there to be filled.
        let empty = ids.is_empty() && !view.filtering && everything;
        if inside.is_empty() && !empty {
            continue;
        }
        let total = ids.len() + members.len();
        let on = ids
            .iter()
            .chain(&members)
            .filter(|id| view.enabled.contains(**id))
            .count();
        let ticks = match on {
            0 => Ticks::Off,
            on if on == total => Ticks::On,
            _ => Ticks::Partly,
        };
        let open = view.unfolded_folders.contains(name) || view.filtering;
        rows.push(Row::Folder(Folder {
            name,
            open,
            ticks,
            on,
            total,
            ids,
            members,
        }));
        if open {
            rows.extend(inside.into_iter().map(Row::Mod));
        }
    }
    rows
}

/// Adds the rows of one top-level mod, if it is shown at all.
fn lines<'a, M, A>(
    sorted: &[&'a StoreMod],
    view: &View<'a, '_, M, A>,
    m: &'a StoreMod,
    number: usize,
    filed: bool,
    lines: &mut Vec<Line<'a>>,
) where
    M: Fn(&ModManifest) -> bool,
    A: Fn(bool) -> bool,
{
    let id = &m.manifest.id;
    let passes = |m: &StoreMod| (view.admits)(view.enabled.contains(&m.manifest.id));
    let Some(ids) = view.collections.get(id) else {
        if (view.matches)(&m.manifest) && passes(m) {
            let kind = Kind::Plain { number };
            lines.push(Line { m, kind, filed });
        }
        return;
    };
    let members: Vec<&StoreMod> = sorted
        .iter()
        .copied()
        .filter(|m| ids.contains(&m.manifest.id))
        .collect();
    let entry_matches = (view.matches)(&m.manifest);
    let found: Vec<&StoreMod> = members
        .iter()
        .copied()
        .filter(|member| entry_matches || (view.matches)(&member.manifest))
        .collect();
    let shown: Vec<&StoreMod> = found.iter().copied().filter(|m| passes(m)).collect();
    let entry_passes = entry_matches && passes(m);
    if !entry_passes && shown.is_empty() {
        return;
    }
    let open = view.unfolded.contains(id) || (!entry_matches && !found.is_empty());
    let all: Vec<&str> = members.iter().map(|m| m.manifest.id.as_str()).collect();
    let some_hidden = open && shown.len() < members.len();
    let folded = if open { Vec::new() } else { all.clone() };
    let stands_for = if some_hidden { Vec::new() } else { all };
    let kind = Kind::Collection {
        number,
        ticks: collection::ticks(id, ids, view.enabled),
        on: ids.intersection(view.enabled).count(),
        total: ids.len(),
        open,
        folded,
        stands_for,
        heading: some_hidden && !entry_passes,
    };
    lines.push(Line { m, kind, filed });
    if open {
        lines.extend(shown.into_iter().map(|m| Line {
            m,
            kind: Kind::Member,
            filed,
        }));
    }
}
