//! What a game file is called for people: `AMWS-21` for `data/equipment/guns/amws21.json`. The names
//! come from the modding kit and from the mods, because the game's own files are packed.

use std::path::Path;

use serde_json::Value;

use crate::bounded;
use crate::equipment;
use crate::game;
use crate::link;
use crate::reference::Reference;
use crate::store::StoreMod;

/// The machines whose `data/tsf_stats/<id>.json` has no name in it, as the game's text (`ndiv.pot` in
/// the kit) writes them.
const MACHINES: &[(&str, &str)] = &[
    ("data/tsf_stats/a10k.json", "A-10 THUNDERBOLT II"),
    ("data/tsf_stats/f15.json", "TYPE-89 / F-15J KAGEROU"),
    ("data/tsf_stats/f4.json", "TYPE-77 / F-4J GEKISHIN"),
    ("data/tsf_stats/t94.json", "TYPE-94 SHIRANUI"),
];

/// The name of a machine the game ships, when its file is `path`.
pub fn machine_name(path: &str) -> Option<&'static str> {
    let machine = MACHINES.iter().find(|(file, _)| *file == path);
    machine.map(|(_, name)| *name)
}

/// The name of each of `paths`, in the same order; `None` for one that has no known name. The
/// game's own name comes first, then the name in a mod's version of the file, then the title in
/// the kit's reference.
pub fn names(paths: &[&str], mods: &[&StoreMod], game_dir: Option<&Path>) -> Vec<Option<String>> {
    let mut found: Vec<Option<String>> = paths
        .iter()
        .map(|path| {
            machine_name(path)
                .map(str::to_owned)
                .or_else(|| from_kit(path, game_dir))
                .or_else(|| from_mods(path, mods))
        })
        .collect();
    if found.iter().any(Option::is_none)
        && let Some(reference) =
            game_dir.and_then(|dir| Reference::load(&game::modding_kit_reference(dir)))
    {
        for (name, path) in found.iter_mut().zip(paths).filter(|(n, _)| n.is_none()) {
            *name = reference.title(path).map(|title| short(title).to_owned());
        }
    }
    found
}

/// The title without the explanation in brackets after it.
fn short(title: &str) -> &str {
    title.split(" (").next().unwrap_or(title)
}

fn from_kit(path: &str, game_dir: Option<&Path>) -> Option<String> {
    if !path.ends_with(".json") || !link::is_safe_rel(path) {
        return None;
    }
    let file = game::modding_kit_files(game_dir?).join(path);
    name_in(&bounded::read_file(&file, equipment::MAX_ITEM_BYTES).ok()?)
}

fn from_mods(path: &str, mods: &[&StoreMod]) -> Option<String> {
    if !path.starts_with("data/") || !path.ends_with(".json") {
        return None;
    }
    mods.iter()
        .find_map(|m| name_in(&equipment::read(m, path).ok()?))
}

fn name_in(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let file: Value = serde_json::from_slice(bytes).ok()?;
    let name = file.get("name")?.as_str()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_file_is_named_by_the_game_then_a_mod_then_the_reference() {
        let t = tempfile::tempdir().unwrap();
        let game_dir = t.path().join("game");
        let kit = game::modding_kit_files(&game_dir);
        write(&kit.join("data/gun.json"), r#"{"name":"AMWS-21"}"#);
        write(
            &game::modding_kit_reference(&game_dir),
            r#"{"format":1,"files":[{"path":"data/wardrobe.json","title":"Wardrobe (clothing)","top":"object"}]}"#,
        );
        let store = t.path().join("store");
        write(
            &store.join("a/mod.json"),
            r#"{"id":"a","name":"A","version":"1"}"#,
        );
        write(&store.join("a/data/gun.json"), r#"{"name":"Renamed"}"#);
        write(&store.join("a/data/new.json"), r#"{"name":"New Gun"}"#);
        let scan = Store::new(store).scan().unwrap();
        let mods: Vec<&StoreMod> = scan.mods.iter().collect();

        let paths = [
            "data/gun.json",
            "data/new.json",
            "data/wardrobe.json",
            "assets/a.glb",
        ];
        let some = |name: &str| Some(name.to_owned());
        assert_eq!(
            names(&paths, &mods, Some(&game_dir)),
            [some("AMWS-21"), some("New Gun"), some("Wardrobe"), None]
        );
        assert_eq!(
            names(&paths, &mods, None),
            [some("Renamed"), some("New Gun"), None, None]
        );
        assert_eq!(
            names(&["data/tsf_stats/f4.json"], &[], None),
            [some("TYPE-77 / F-4J GEKISHIN")]
        );
    }

    #[test]
    fn a_kit_file_past_the_item_limit_gives_no_name() {
        let t = tempfile::tempdir().unwrap();
        let padding = " ".repeat(equipment::MAX_ITEM_BYTES as usize);
        write(
            &game::modding_kit_files(t.path()).join("data/gun.json"),
            &format!(r#"{{"name":"AMWS-21"}}{padding}"#),
        );
        assert_eq!(names(&["data/gun.json"], &[], Some(t.path())), [None]);
    }
}
