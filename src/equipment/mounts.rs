//! Which mods give a machine pauldron mounts (0.7.10), without which the hangar offers no rack
//! (`mods/MODDING_KIT/MODDING.txt`, "Pauldron racks").

use serde_json::Value;

use super::{Document, Kind, read};
use crate::patch;
use crate::store::StoreMod;

/// Whether a machine file, a patch of one or a custom machine's `tsf.json` in the mod declares a
/// mount on a shoulder. A file that can't be read declares none.
pub fn gives_rack_mounts(m: &StoreMod) -> bool {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    files
        .iter()
        .filter(|rel| is_machine(&m.manifest.id, rel))
        .any(|rel| {
            let file = read(m, rel)
                .ok()
                .and_then(|bytes| Document::parse(&bytes).ok());
            file.is_some_and(|doc| has_mount(&doc))
        })
}

fn is_machine(mod_id: &str, rel: &str) -> bool {
    let custom = rel
        .strip_prefix("tsf/")
        .and_then(|rest| rest.strip_suffix("/tsf.json"))
        .is_some_and(|folder| !folder.contains('/'));
    custom || Kind::of(patch::target(mod_id, rel).unwrap_or(rel)) == Some(Kind::Machine)
}

fn has_mount(doc: &Document) -> bool {
    let mounts = doc.values.get("pauldron_mounts").and_then(Value::as_array);
    mounts.into_iter().flatten().any(|mount| {
        let side = mount.get("side").and_then(Value::as_str);
        matches!(side, Some("left" | "right"))
    })
}
