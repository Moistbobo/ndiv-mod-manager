//! Which enabled mods replace the same game file. In the game the mod lower in the MODS list
//! wins the whole file (README section 1), so every clash is worth showing. Patch files change only
//! the keys they name, so two of them clash over keys. Where one mod needs the other, the game
//! always loads the needed one first, so nothing is left to the list and there is no clash.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::equipment;
use crate::error::Result;
use crate::game::{self, Switches};
use crate::item_name;
use crate::manifest::ModManifest;
use crate::options;
use crate::patch::{self, Change, KeyPath, Patch};
use crate::replacement;
use crate::requires;
use crate::store::StoreMod;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Two mods replace the same game file (data/..., assets/...).
    GameFile,
    /// Same Godot import-cache file in both; normally the same import, shown for completeness.
    ImportCache,
    /// Two mods' patches of the same game file set the same key.
    Patch,
}

/// A key that more than one mod's patch sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyClash {
    pub key: String,
    /// The name of the list entry the key is in, such as a hat's.
    pub entry: Option<String>,
    /// What each mod does to it, by mod id.
    pub changes: Vec<(String, Change)>,
}

/// What becomes of a mod's side of a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The game uses it.
    Used,
    Overwritten,
    /// Mods that load later change parts of it.
    PartlyOverwritten,
}

/// The mods of a conflict in the order they load, each with what becomes of it. `changes` are what
/// they do to a key, or `None` for the whole file. Without `outcome`, and in the order given, when
/// one of them is not in `load_order`.
pub fn outcomes<'a>(
    changes: impl IntoIterator<Item = (&'a str, Option<&'a Change>)>,
    load_order: &[String],
) -> Vec<(&'a str, Option<&'a Change>, Option<Outcome>)> {
    let mut sides = Vec::new();
    let mut known = true;
    for (id, change) in changes {
        let at = load_order.iter().position(|o| o == id);
        known &= at.is_some();
        sides.push((at, id, change));
    }
    if !known {
        return sides
            .into_iter()
            .map(|(_, id, change)| (id, change, None))
            .collect();
    }
    sides.sort_by_key(|(at, ..)| *at);
    let last = sides.len().saturating_sub(1);
    (0..sides.len())
        .map(|i| {
            let (_, id, change) = sides[i];
            let only_parts = sides[i + 1..]
                .iter()
                .all(|(_, _, later)| matches!(later, Some(Change::Part(_))));
            let outcome = match (i == last, only_parts) {
                (true, _) => Outcome::Used,
                (_, true) => Outcome::PartlyOverwritten,
                _ => Outcome::Overwritten,
            };
            (id, change, Some(outcome))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    /// What the file is called in the game; `None` until `name_items`, or when that is not known.
    pub name: Option<String>,
    pub kind: ConflictKind,
    pub mod_ids: Vec<String>,
    /// The mods that clash with each other. With three or more mods, not every one clashes with
    /// every other.
    pub pairs: BTreeSet<(String, String)>,
    /// The keys of a `Patch` conflict; empty for the others, which are over the whole file.
    pub keys: Vec<KeyClash>,
}

/// The path a mod's file replaces in the game. A Godot export of a picture or sound replaces the
/// same one as a plain file does.
fn replaced_path(file: &str) -> &str {
    file.strip_suffix(".import")
        .filter(|path| replacement::media(path).is_some())
        .unwrap_or(file)
}

/// `mods` is (mod id, file list). Pure; the caller lists files.
pub fn find_conflicts(mods: &[(String, Vec<String>)]) -> Vec<Conflict> {
    let mut by_path: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, files) in mods {
        for f in files {
            if !game::is_conflict_ignored(f) {
                let ids = by_path.entry(replaced_path(f)).or_default();
                if ids.last() != Some(&id.as_str()) {
                    ids.push(id);
                }
            }
        }
    }
    by_path
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(path, ids)| Conflict {
            path: path.to_string(),
            name: None,
            kind: if game::is_import_cache(path) {
                ConflictKind::ImportCache
            } else {
                ConflictKind::GameFile
            },
            pairs: ids
                .iter()
                .enumerate()
                .flat_map(|(i, a)| ids[i + 1..].iter().map(|b| (a.to_string(), b.to_string())))
                .collect(),
            mod_ids: ids.into_iter().map(str::to_string).collect(),
            keys: Vec::new(),
        })
        .collect()
}

/// Where one mod's files go in the game, each with the files in the mod it comes from.
type Put = BTreeMap<String, Vec<String>>;

pub fn analyze(mods: &[&StoreMod], switches: &Switches) -> Result<Vec<Conflict>> {
    let put = mods
        .iter()
        .map(|m| options::put_files(m, switches))
        .collect::<Result<Vec<Put>>>()?;
    let listed: Vec<(String, Vec<String>)> = mods
        .iter()
        .zip(&put)
        .map(|(m, put)| (m.manifest.id.clone(), put.keys().cloned().collect()))
        .collect();
    let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
    // Only for the mods that need others: each look goes through every mod.
    let needs: BTreeMap<&str, BTreeSet<String>> = manifests
        .iter()
        .filter(|m| !m.requires.is_empty())
        .map(|m| {
            let id = BTreeSet::from([m.id.clone()]);
            (m.id.as_str(), requires::needs_of(&manifests, &id))
        })
        .collect();
    let on_top = |a: &str, b: &str| needs.get(a).is_some_and(|needed| needed.contains(b));
    let ordered = |a: &str, b: &str| on_top(a, b) || on_top(b, a);

    let mut found = find_conflicts(&listed);
    found.retain_mut(|c| {
        c.pairs.retain(|(a, b)| !ordered(a, b));
        !c.pairs.is_empty()
    });
    found.extend(patch_conflicts(mods, &put, ordered));
    Ok(found)
}

/// Fills in the name of each conflict's file.
pub fn name_items(conflicts: &mut [Conflict], mods: &[&StoreMod], game_dir: Option<&Path>) {
    let paths: Vec<&str> = conflicts.iter().map(|c| c.path.as_str()).collect();
    let names = item_name::names(&paths, mods, game_dir);
    for (c, name) in conflicts.iter_mut().zip(names) {
        c.name = name;
    }
}

/// Each mod that clashes with another, with the mods it clashes with.
pub fn rivals<'a>(
    conflicts: impl IntoIterator<Item = &'a Conflict>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut rivals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (a, b) in conflicts.into_iter().flat_map(|c| &c.pairs) {
        rivals.entry(a.clone()).or_default().insert(b.clone());
        rivals.entry(b.clone()).or_default().insert(a.clone());
    }
    rivals
}

/// The files that more than one mod patches, where the patches clash.
fn patch_conflicts(
    mods: &[&StoreMod],
    put: &[Put],
    ordered: impl Fn(&str, &str) -> bool,
) -> Vec<Conflict> {
    let mut by_target: BTreeMap<&str, Vec<(&StoreMod, &[String])>> = BTreeMap::new();
    for (m, put) in mods.iter().zip(put) {
        for (path, sources) in put {
            if let Some(target) = patch::target(&m.manifest.id, path) {
                by_target.entry(target).or_default().push((m, sources));
            }
        }
    }
    let mut found = Vec::new();
    for (target, files) in by_target.into_iter().filter(|(_, files)| files.len() > 1) {
        let patches: Vec<(&str, Patch)> = files
            .into_iter()
            .filter_map(|(m, sources)| {
                let read = sources.iter().filter_map(|file| read_patch(m, file));
                let laid = read.reduce(|mut patch, later| {
                    patch.lay(later);
                    patch
                })?;
                Some((m.manifest.id.as_str(), laid))
            })
            .collect();
        let mut keys: BTreeMap<KeyPath, BTreeSet<&str>> = BTreeMap::new();
        let mut pairs = BTreeSet::new();
        for (i, (a, ours)) in patches.iter().enumerate() {
            for (b, theirs) in &patches[i + 1..] {
                if !ordered(a, b) {
                    for key in ours.clashes(theirs) {
                        keys.entry(key).or_default().extend([*a, *b]);
                        pairs.insert((a.to_string(), b.to_string()));
                    }
                }
            }
        }
        if keys.is_empty() {
            continue;
        }
        let clashing: BTreeSet<&str> = keys.values().flatten().copied().collect();
        found.push(Conflict {
            path: target.to_owned(),
            name: None,
            kind: ConflictKind::Patch,
            mod_ids: clashing.iter().map(|id| id.to_string()).collect(),
            pairs,
            keys: keys
                .iter()
                .map(|(key, by)| KeyClash {
                    key: patch::shown(key),
                    entry: patches
                        .iter()
                        .find_map(|(_, p)| p.record_name(key))
                        .map(str::to_owned),
                    changes: patches
                        .iter()
                        .filter(|(id, _)| by.contains(id))
                        .filter_map(|(id, p)| Some((id.to_string(), p.change_at(key)?)))
                        .collect(),
                })
                .collect(),
        });
    }
    found
}

/// A patch that can't be read is one the game skips, so it clashes with nothing.
fn read_patch(m: &StoreMod, file: &str) -> Option<Patch> {
    let patch = match equipment::read(m, file) {
        Ok(bytes) => Patch::parse(&bytes),
        Err(e) => {
            log::warn!("{}: {file}: {e}", m.manifest.id);
            return None;
        }
    };
    if patch.is_none() {
        log::warn!("{}: {file}: not a patch the game can use", m.manifest.id);
    }
    patch
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Store, testutil::make_zip};

    fn files(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reports_game_files_and_skips_ignored() {
        let common = ["mod.json", "project.binary", ".godot/uid_cache.bin"];
        let a = [&common[..], &["data/x.json", "assets/a.glb"]].concat();
        let b = [&common[..], &["data/x.json", "assets/b.glb"]].concat();
        let found = find_conflicts(&[("a".into(), files(&a)), ("b".into(), files(&b))]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "data/x.json");
        assert_eq!(found[0].kind, ConflictKind::GameFile);
        assert_eq!(found[0].mod_ids, ["a", "b"]);
    }

    #[test]
    fn a_plain_file_clashes_with_a_godot_export_of_the_same_path() {
        let found = find_conflicts(&[
            ("a".into(), files(&["assets/x.png"])),
            ("b".into(), files(&["assets/x.png.import"])),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "assets/x.png");
        assert_eq!(found[0].mod_ids, ["a", "b"]);
    }

    #[test]
    fn a_mod_with_a_file_and_its_export_counts_once() {
        let both = files(&["assets/x.png", "assets/x.png.import", "m.glb.import"]);
        assert!(find_conflicts(&[("a".into(), both.clone())]).is_empty());
        let found = find_conflicts(&[
            ("a".into(), both),
            ("b".into(), files(&["assets/x.png", "m.glb.import"])),
        ]);
        let paths: Vec<_> = found
            .iter()
            .map(|c| (c.path.as_str(), c.mod_ids.len()))
            .collect();
        assert_eq!(paths, [("assets/x.png", 2), ("m.glb.import", 2)]);
    }

    #[test]
    fn import_cache_clash_is_labelled() {
        let f = files(&[".godot/imported/h.scn"]);
        let found = find_conflicts(&[("a".into(), f.clone()), ("b".into(), f)]);
        assert_eq!(found[0].kind, ConflictKind::ImportCache);
    }

    #[test]
    fn analyzes_real_store_mods() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        for (id, extra) in [("a", "data/same.json"), ("b", "data/same.json")] {
            let z = t.path().join(format!("{id}.zip"));
            make_zip(&z, id, &[extra]);
            store.add(&z).unwrap();
        }
        let scan = store.scan().unwrap();
        let refs: Vec<_> = scan.mods.iter().collect();
        let found = analyze(&refs, &Switches::new()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "data/same.json");
    }

    /// `(id, more of mod.json, files)`.
    type FolderMod<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    fn analyzed(mods: &[FolderMod]) -> Vec<Conflict> {
        switched(&[], mods)
    }

    fn switched(saved: &[(&str, bool)], mods: &[FolderMod]) -> Vec<Conflict> {
        let t = tempfile::tempdir().unwrap();
        for (id, more, files) in mods {
            let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"{more}}}"#);
            for (path, text) in files.iter().chain(&[("mod.json", manifest.as_str())]) {
                let path = t.path().join(id).join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }
        let scan = Store::new(t.path()).scan().unwrap();
        assert_eq!(scan.mods.len(), mods.len());
        let switches = saved.iter().map(|(k, on)| (k.to_string(), *on)).collect();
        analyze(&scan.mods.iter().collect::<Vec<_>>(), &switches).unwrap()
    }

    #[test]
    fn patches_of_one_file_conflict_over_the_keys_they_share() {
        let found = analyzed(&[
            (
                "a",
                "",
                &[("patches/a/data/x.json", r#"{"dmg":1,"rate":5}"#)],
            ),
            (
                "b",
                "",
                &[("patches/b/data/x.json", r#"{"dmg":2,"mag":9}"#)],
            ),
            ("c", "", &[("patches/c/data/x.json", r#"{"mag":8}"#)]),
            ("d", "", &[("patches/d/data/x.json", r#"{"spread":1}"#)]),
            // A whole file is patched whatever the order.
            ("e", "", &[("data/x.json", r#"{"dmg":7}"#)]),
            // The game skips this one.
            ("f", "", &[("patches/f/data/x.json", "not json")]),
        ]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path, "data/x.json");
        assert_eq!(found[0].kind, ConflictKind::Patch);
        assert_eq!(found[0].mod_ids, ["a", "b", "c"]);
        let keys: Vec<_> = found[0]
            .keys
            .iter()
            .map(|k| (k.key.as_str(), k.changes.clone()))
            .collect();
        let set = |id: &str, value: &str| (id.to_owned(), Change::Set(value.into()));
        assert_eq!(
            keys,
            [
                ("dmg", vec![set("a", "1"), set("b", "2")]),
                ("mag", vec![set("b", "9"), set("c", "8")]),
            ]
        );
    }

    #[test]
    fn a_clash_in_a_list_entry_has_the_entrys_name() {
        let hat = |price: u32, name: &str| {
            format!(r#"{{"items":{{"__merge_by_id":[{{"id":"hat","price":{price}{name}}}]}}}}"#)
        };
        let (a, b) = (hat(90, ""), hat(60, r#","name":"Range Hat""#));
        let found = analyzed(&[
            ("a", "", &[("patches/a/data/w.json", a.as_str())]),
            ("b", "", &[("patches/b/data/w.json", b.as_str())]),
        ]);
        assert_eq!(found[0].keys.len(), 1);
        assert_eq!(found[0].keys[0].key, "items[hat].price");
        assert_eq!(found[0].keys[0].entry.as_deref(), Some("Range Hat"));
    }

    #[test]
    fn a_mods_rivals_are_only_the_mods_it_clashes_with() {
        let found = analyzed(&[
            ("a", "", &[("patches/a/data/x.json", r#"{"dmg":1}"#)]),
            (
                "b",
                "",
                &[("patches/b/data/x.json", r#"{"dmg":2,"mag":9}"#)],
            ),
            ("c", "", &[("patches/c/data/x.json", r#"{"mag":8}"#)]),
            // The same whole file in three mods, where e needs d.
            ("d", "", &[("data/y.json", "{}")]),
            ("e", r#","requires":["d"]"#, &[("data/y.json", "{}")]),
            ("f", "", &[("data/y.json", "{}")]),
        ]);
        let rivals: Vec<(String, String)> = rivals(&found)
            .into_iter()
            .map(|(id, with)| (id, with.into_iter().collect::<Vec<_>>().join(",")))
            .collect();
        let want = [
            ("a", "b"),
            ("b", "a,c"),
            ("c", "b"),
            ("d", "f"),
            ("e", "f"),
            ("f", "d,e"),
        ];
        assert_eq!(rivals, want.map(|(id, with)| (id.into(), with.into())));
    }

    #[test]
    fn the_mod_that_loads_last_is_used_and_the_others_are_overwritten() {
        use Outcome::{Overwritten, PartlyOverwritten, Used};
        let order = ["b", "c", "a"].map(String::from);
        let set = Change::Set("1".into());
        let part = Change::Part("x = 1".into());
        let found = |changes: &[(&'static str, Option<&Change>)], order: &[String]| {
            outcomes(changes.iter().copied(), order)
                .into_iter()
                .map(|(id, _, outcome)| (id.to_owned(), outcome))
                .collect::<Vec<_>>()
        };
        let row = |id: &str, outcome| (id.to_owned(), outcome);
        assert_eq!(
            found(&[("a", Some(&set)), ("b", Some(&set))], &order),
            [row("b", Some(Overwritten)), row("a", Some(Used))]
        );
        // Whole files.
        assert_eq!(
            found(&[("a", None), ("b", None)], &order),
            [row("b", Some(Overwritten)), row("a", Some(Used))]
        );
        assert_eq!(
            found(
                &[("a", Some(&part)), ("c", Some(&set)), ("b", Some(&set))],
                &order
            ),
            [
                row("b", Some(Overwritten)),
                row("c", Some(PartlyOverwritten)),
                row("a", Some(Used))
            ]
        );
        // No guess about a mod the game hasn't listed yet.
        assert_eq!(
            found(&[("new", Some(&set)), ("b", Some(&set))], &order),
            [row("new", None), row("b", None)]
        );
    }

    #[test]
    fn a_mod_does_not_conflict_with_one_it_needs() {
        let whole = ("data/y.json", "{}");
        let needs = r#","requires":["core"]"#;
        let core: FolderMod = (
            "core",
            "",
            &[whole, ("patches/core/data/x.json", r#"{"a":1}"#)],
        );
        let addon: &[_] = &[whole, ("patches/addon/data/x.json", r#"{"a":2}"#)];
        assert!(analyzed(&[core, ("addon", needs, addon)]).is_empty());
        assert_eq!(analyzed(&[core, ("addon", "", addon)]).len(), 2);
    }

    const SWITCH: &str = r#","settings":[{"id":"s"}]"#;

    #[test]
    fn a_switched_on_options_file_conflicts_and_a_switched_off_one_does_not() {
        let file: &[_] = &[("options/s/data/y.json", "{}")];
        let mods = [("a", SWITCH, file), ("b", SWITCH, file)];
        assert!(analyzed(&mods).is_empty());
        let found = switched(&[("a/s", true), ("b/s", true)], &mods);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].path, "data/y.json");
        assert_eq!(found[0].mod_ids, ["a", "b"]);
    }

    #[test]
    fn an_options_patch_clashes_with_another_mods_but_not_with_its_own_mods() {
        let a: &[_] = &[
            ("patches/a/data/x.json", r#"{"dmg":1,"rate":5}"#),
            ("options/s/patches/a/data/x.json", r#"{"dmg":2}"#),
        ];
        let b: &[_] = &[("options/s/patches/b/data/x.json", r#"{"dmg":3}"#)];
        let on = [("a/s", true), ("b/s", true)];
        assert!(switched(&on, &[("a", SWITCH, a)]).is_empty());
        let found = switched(&on, &[("a", SWITCH, a), ("b", SWITCH, b)]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, ConflictKind::Patch);
        let set = |id: &str, value: &str| (id.to_owned(), Change::Set(value.into()));
        assert_eq!(found[0].keys[0].changes, [set("a", "2"), set("b", "3")]);
    }

    #[test]
    #[ignore = "reads the real zips in the game's mods folder named by NDIV_MODS_DIR (read-only)"]
    fn real_mods_have_no_ignored_clashes() {
        let dir = std::env::var_os("NDIV_MODS_DIR").expect("set NDIV_MODS_DIR to <game>\\mods");
        let dir = std::path::Path::new(&dir);
        let mut listed = Vec::new();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if let Ok((manifest, kind)) = crate::store::read_manifest(&p) {
                let m = StoreMod {
                    manifest,
                    kind,
                    path: p,
                };
                listed.push((m.manifest.id.clone(), m.list_files().unwrap()));
            }
        }
        assert!(listed.len() >= 2, "expected the real mods");
        for c in find_conflicts(&listed) {
            assert!(!game::is_conflict_ignored(&c.path), "{}", c.path);
            println!("{:?} {} {:?}", c.kind, c.path, c.mod_ids);
        }
    }
}
