//! Which enabled mods replace the same game file. In the game the mod lower in the MODS list
//! wins the whole file (README section 1), so every clash is worth showing.

use std::collections::BTreeMap;

use crate::error::Result;
use crate::game;
use crate::store::StoreMod;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Two mods replace the same game file (data/..., assets/...).
    GameFile,
    /// Same Godot import-cache file in both; normally the same import, shown for completeness.
    ImportCache,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub kind: ConflictKind,
    pub mod_ids: Vec<String>,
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
        })
        .collect()
}

pub fn analyze(mods: &[&StoreMod]) -> Result<Vec<Conflict>> {
    let listed = mods
        .iter()
        .map(|m| Ok((m.manifest.id.clone(), m.list_files()?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(find_conflicts(&listed))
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
