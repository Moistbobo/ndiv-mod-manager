//! A folder that is not a mod but holds mods, such as an extracted package: what dropping it on the
//! window would add.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result, short_name};
use crate::manifest::ModManifest;
use crate::store::{self, Store};

/// Where a package keeps its mods, besides its root.
const MODS_DIR: &str = "mods";
/// What the manager never installs, but a package may need: these, or any `.gd` file in the root.
const OVERRIDE_FILE: &str = "override.cfg";
const SCRIPTS_DIR: &str = "scripts";
const SCRIPT_EXTENSION: &str = "gd";

#[derive(Debug, Default)]
pub struct Package {
    /// The mods that are not in the mods folder yet, as paths inside the package.
    pub new: Vec<PathBuf>,
    /// How many of its mods are there already.
    pub installed: usize,
    /// Entries that look like mods but cannot be read, and why.
    pub unreadable: Vec<(PathBuf, Error)>,
    pub has_scripts: bool,
}

/// `Ok(None)` when the folder holds no mod and no unreadable one.
pub fn read(store: &Store, dir: &Path) -> Result<Option<Package>> {
    let scan = store.scan()?;
    let mut entries = entries(dir)?;
    let has_scripts = entries.iter().any(|path| is_script_part(path));
    let mods = dir.join(MODS_DIR);
    if mods.is_dir() {
        entries.extend(self::entries(&mods)?);
    }
    let mut package = Package {
        has_scripts,
        ..Package::default()
    };
    let mut seen: Vec<ModManifest> = Vec::new();
    for path in entries {
        match store::read_manifest(&path) {
            Ok((manifest, _)) => {
                let twice = seen.iter().any(|m| {
                    m.id == manifest.id && store::same_version(&m.version, &manifest.version)
                });
                if twice || scan.has(&manifest.id, &manifest.version) {
                    package.installed += 1;
                } else {
                    package.new.push(path);
                    seen.push(manifest);
                }
            }
            Err(Error::NotAMod { .. }) => {}
            Err(e) => {
                log::warn!("package: {}: {e}", path.display());
                package.unreadable.push((path, e));
            }
        }
    }
    let holds_a_mod =
        !package.new.is_empty() || package.installed > 0 || !package.unreadable.is_empty();
    Ok(holds_a_mod.then_some(package))
}

impl Package {
    pub fn unreadable_names(&self) -> Vec<String> {
        self.unreadable
            .iter()
            .map(|(path, _)| short_name(path).into_owned())
            .collect()
    }
}

/// The direct entries of `dir`, by path.
fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(dir)
        .map_err(Error::io(dir))?
        .map(|entry| entry.map(|e| e.path()).map_err(Error::io(dir)))
        .collect::<Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}

fn is_script_part(path: &Path) -> bool {
    let named = |name: &str| {
        path.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    if path.is_dir() {
        return named(SCRIPTS_DIR);
    }
    named(OVERRIDE_FILE)
        || path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(SCRIPT_EXTENSION))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn write_mod(folder: &Path, id: &str, version: &str) {
        let json = format!(r#"{{"id":"{id}","name":"{id}","version":"{version}"}}"#);
        write(&folder.join("mod.json"), &json);
    }

    #[test]
    fn mods_are_found_in_the_folder_and_in_its_mods_folder() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        write_mod(&store.root().join("old"), "old", "1.0");
        write_mod(&store.root().join("grown"), "grown", "1");
        let dir = t.path().join("package");
        write_mod(&dir.join("entry"), "entry", "1");
        write_mod(&dir.join("mods/old"), "old", "1");
        write_mod(&dir.join("mods/grown"), "grown", "2");
        write_mod(&dir.join("mods/again"), "entry", "1.0");
        write_mod(&dir.join("mods/deeper/no"), "no", "1");
        write(&dir.join("readme.txt"), "hello");
        write(&dir.join("mods/broken.zip"), "not a zip");
        write(&dir.join("mods/bad/mod.json"), "{");

        let found = read(&store, &dir).unwrap().unwrap();
        assert_eq!(found.new, [dir.join("entry"), dir.join("mods/grown")]);
        assert_eq!(found.installed, 2);
        assert_eq!(found.unreadable_names(), ["bad", "broken.zip"]);
        assert!(!found.has_scripts);
    }

    #[test]
    fn scripts_are_noticed_only_in_the_root() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::new(t.path().join("store"));
        for (n, part, want) in [
            (1, "Override.CFG", true),
            (2, "Scripts/a.txt", true),
            (3, "boot.GD", true),
            (4, "mods/a/scripts/a.gd", false),
            (5, "scripts.txt", false),
        ] {
            let dir = t.path().join(n.to_string());
            write_mod(&dir.join("mods/a"), "a", "1");
            write(&dir.join(part), "x");
            let found = read(&store, &dir).unwrap().unwrap();
            assert_eq!(found.has_scripts, want, "{part}");
        }
    }

    #[test]
    fn a_folder_without_mods_is_no_package() {
        let t = tempfile::tempdir().unwrap();
        write(&t.path().join("package/scripts/a.gd"), "x");
        write(&t.path().join("package/notes.zip.txt"), "x");
        let store = Store::new(t.path().join("store"));
        assert!(read(&store, &t.path().join("package")).unwrap().is_none());
    }
}
