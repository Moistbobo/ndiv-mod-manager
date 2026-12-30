//! A mod's own switches (game 0.8.0). `options/<setting id>/` holds files laid out like the mod,
//! which go in only while that switch is on.

use std::collections::BTreeMap;

use crate::error::Result;
use crate::game::{self, Switches};
use crate::manifest::ModManifest;
use crate::patch;
use crate::store::StoreMod;

const DIR: &str = "options/";

/// The ids of the settings that are on, in mod.json order.
pub fn switched_on(manifest: &ModManifest, switches: &Switches) -> Vec<String> {
    manifest
        .settings
        .iter()
        .filter(|s| {
            let saved = switches.get(&format!("{}/{}", manifest.id, s.id));
            *saved.unwrap_or(&s.default)
        })
        .map(|s| s.id.clone())
        .collect()
}

/// The files a mod puts in the game: path in the game -> paths in the mod, in the order laid on.
/// Only a patch has two (the mod's own, then a setting's).
pub fn put_files(m: &StoreMod, switches: &Switches) -> Result<BTreeMap<String, Vec<String>>> {
    let listed = m.list_files()?;
    let mut put: BTreeMap<String, Vec<String>> = listed
        .iter()
        .filter(|file| !file.starts_with(DIR))
        .map(|file| (file.clone(), vec![file.clone()]))
        .collect();
    let mut chosen = BTreeMap::new();
    for id in switched_on(&m.manifest, switches) {
        let at = format!("{DIR}{id}/");
        for file in &listed {
            if let Some(path) = file.strip_prefix(&at) {
                chosen.insert(path, file);
            }
        }
    }
    // The game then turns every one of the mod's settings off.
    if chosen.keys().any(|path| game::is_refused_path(path)) {
        return Ok(put);
    }
    for (path, file) in chosen.into_iter().filter(|(path, _)| path.contains('/')) {
        let sources = put.entry(path.to_owned()).or_default();
        if patch::target(&m.manifest.id, path).is_none() {
            sources.clear();
        }
        sources.push(file.clone());
    }
    Ok(put)
}
