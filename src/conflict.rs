//! Which enabled mods replace the same game file. In the game the mod lower in the MODS list
//! wins the whole file (README section 1), so every clash is worth showing. Patch files change only
//! the keys they name, so two of them clash over keys. Where one mod needs the other, the game
//! always loads the needed one first, so nothing is left to the list and there is no clash.

use std::collections::{BTreeMap, BTreeSet};

use crate::equipment;
use crate::error::Result;
use crate::game;
use crate::manifest::ModManifest;
use crate::patch::{self, Change, KeyPath, Patch};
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
    pub kind: ConflictKind,
    pub mod_ids: Vec<String>,
    /// The keys of a `Patch` conflict; empty for the others, which are over the whole file.
    pub keys: Vec<KeyClash>,
}

/// `mods` is (mod id, file list). Pure; the caller lists files.
pub fn find_conflicts(mods: &[(String, Vec<String>)]) -> Vec<Conflict> {
    let mut by_path: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, files) in mods {
        for f in files {
            if !game::is_conflict_ignored(f) {
                by_path.entry(f).or_default().push(id);
            }
        }
    }
    by_path
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(path, ids)| Conflict {
            path: path.to_string(),
            kind: if game::is_import_cache(path) {
                ConflictKind::ImportCache
            } else {
                ConflictKind::GameFile
            },
            mod_ids: ids.into_iter().map(str::to_string).collect(),
            keys: Vec::new(),
        })
        .collect()
}

pub fn analyze(mods: &[&StoreMod]) -> Result<Vec<Conflict>> {
    let listed = mods
        .iter()
        .map(|m| Ok((m.manifest.id.clone(), m.list_files()?)))
        .collect::<Result<Vec<_>>>()?;
    let manifests: Vec<&ModManifest> = mods.iter().map(|m| &m.manifest).collect();
    let needs: BTreeMap<&str, BTreeSet<String>> = manifests
        .iter()
        .map(|m| {
            let id = BTreeSet::from([m.id.clone()]);
            (m.id.as_str(), requires::needs_of(&manifests, &id))
        })
        .collect();
    let ordered = |a: &str, b: &str| needs[a].contains(b) || needs[b].contains(a);

    let mut found = find_conflicts(&listed);
    found.retain(|c| {
        let ids = &c.mod_ids;
        ids.iter()
            .enumerate()
            .any(|(i, a)| ids[i + 1..].iter().any(|b| !ordered(a, b)))
    });
    found.extend(patch_conflicts(mods, &listed, ordered));
    Ok(found)
}

/// The files that more than one mod patches, where the patches clash.
fn patch_conflicts(
    mods: &[&StoreMod],
    listed: &[(String, Vec<String>)],
    ordered: impl Fn(&str, &str) -> bool,
) -> Vec<Conflict> {
    let mut by_target: BTreeMap<&str, Vec<(&StoreMod, &str)>> = BTreeMap::new();
    for (m, (id, files)) in mods.iter().zip(listed) {
        for file in files {
            if let Some(target) = patch::target(id, file) {
                by_target.entry(target).or_default().push((m, file));
            }
        }
    }
    let mut found = Vec::new();
    for (target, files) in by_target.into_iter().filter(|(_, files)| files.len() > 1) {
        let patches: Vec<(&str, Patch)> = files
            .into_iter()
            .filter_map(|(m, file)| Some((m.manifest.id.as_str(), read_patch(m, file)?)))
            .collect();
        let mut keys: BTreeMap<KeyPath, BTreeSet<&str>> = BTreeMap::new();
        for (i, (a, ours)) in patches.iter().enumerate() {
            for (b, theirs) in &patches[i + 1..] {
                if !ordered(a, b) {
                    for key in ours.clashes(theirs) {
                        keys.entry(key).or_default().extend([*a, *b]);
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
            kind: ConflictKind::Patch,
            mod_ids: clashing.iter().map(|id| id.to_string()).collect(),
            keys: keys
                .iter()
                .map(|(key, by)| KeyClash {
                    key: patch::shown(key),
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
        let found = analyze(&refs).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "data/same.json");
    }

    /// `(id, more of mod.json, files)`.
    type FolderMod<'a> = (&'a str, &'a str, &'a [(&'a str, &'a str)]);

    fn analyzed(mods: &[FolderMod]) -> Vec<Conflict> {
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
        analyze(&scan.mods.iter().collect::<Vec<_>>()).unwrap()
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
