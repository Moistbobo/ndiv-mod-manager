//! The research a mod's trees give, which `requires_tech` can name (`mods/MODDING_KIT/README.txt`,
//! "Research trees").

use serde_json::Value;

use super::read;
use crate::store::StoreMod;

const TREES: &str = "data/research/";

/// Every node and unlock id of the mod's own trees and of its patch of the game's. A file that
/// can't be read gives none.
pub fn research_unlocks(m: &StoreMod) -> Vec<String> {
    let files = m.list_files().unwrap_or_else(|e| {
        log::warn!("editor: {e}");
        Vec::new()
    });
    let patch = format!("patches/{}/{TREES}base.json", m.manifest.id);
    files
        .iter()
        .filter(|rel| is_tree(rel) || **rel == patch)
        .filter_map(|rel| parse(&read(m, rel).ok()?))
        .flat_map(|tree| ids(&tree))
        .collect()
}

fn is_tree(rel: &str) -> bool {
    rel.strip_prefix(TREES)
        .is_some_and(|file| file.ends_with(".json") && !file.contains('/'))
}

fn parse(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    serde_json::from_slice(bytes).ok()
}

fn ids(tree: &Value) -> Vec<String> {
    let nodes = tree.get("nodes");
    let nodes = nodes.and_then(|n| n.get("__merge_by_id").unwrap_or(n).as_array());
    nodes
        .into_iter()
        .flatten()
        .flat_map(|node| {
            let unlocks = match node.get("unlocks") {
                Some(Value::Array(list)) => list.iter().collect(),
                Some(one) => vec![one],
                None => Vec::new(),
            };
            node.get("id").into_iter().chain(unlocks)
        })
        .filter_map(|id| id.as_str().map(str::to_owned))
        .collect()
}
