//! Which item files the editor has a form for, and what a custom TSF's page takes from
//! its base. The window and `ndivmm-cli` share these rules, so that both change the same files in
//! the same way.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Map, Value};

use super::{Document, ItemRef, Kind, custom_base, inherited_stats};
use crate::store::StoreMod;

/// The game's files as the modding kit has them, as `game_files` reads them.
type GameFiles = BTreeMap<String, Arc<Map<String, Value>>>;

/// Whether the item's page has a form. A patch has one only when it was read on the game's file,
/// as without that the form would show defaults where the patched item has its own values. The
/// pilot classes are the exception: their page shows no value it does not know.
pub fn has_form(item: &ItemRef, doc: &Document) -> bool {
    match item.kind {
        Kind::Research | Kind::Gun | Kind::Shield | Kind::Rack | Kind::Machine | Kind::Fcs => {
            item.is_patch() == doc.is_patch()
        }
        Kind::Pilots => item.is_patch() && doc.edits_classes(),
        Kind::Strain => item.is_patch() && doc.edits_strain(),
        // What a key left out of a whole file means is not documented.
        Kind::Beta => item.is_patch() && doc.is_patch(),
        Kind::Other => false,
    }
}

/// The stat blocks a custom TSF's page takes where its file has none; `None` for any other item.
pub fn inherited_blocks(
    m: &StoreMod,
    item: &ItemRef,
    doc: &Document,
    game_files: &GameFiles,
) -> Option<Arc<Map<String, Value>>> {
    let folder = item.custom_tsf()?;
    let base = custom_base(doc);
    Some(Arc::new(inherited_stats(m, folder, base, game_files)))
}

/// Whether a file of this kind and sort can have a form. `has_form` also needs it read.
pub fn may_have_form(item: &ItemRef) -> bool {
    match item.kind {
        Kind::Gun | Kind::Shield | Kind::Machine | Kind::Fcs => true,
        Kind::Research | Kind::Rack => !item.is_patch(),
        Kind::Beta | Kind::Pilots | Kind::Strain => item.is_patch(),
        Kind::Other => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse_item;
    use super::*;

    fn item(kind: Kind, rel: &str) -> ItemRef {
        ItemRef {
            mod_id: "m".into(),
            kind,
            rel: rel.into(),
        }
    }

    #[test]
    fn a_patch_has_a_form_only_on_the_games_file() {
        let patch = item(Kind::Machine, "patches/m/data/tsf_stats/f4.json");
        let game = GameFiles::from([("data/tsf_stats/f4.json".into(), Arc::new(Map::new()))]);
        let read = |files| parse_item(&patch, b"{}", files).unwrap();
        assert!(has_form(&patch, &read(&game)));
        assert!(!has_form(&patch, &read(&GameFiles::new())));

        let rack = item(Kind::Rack, "patches/m/data/equipment/racks/pod.json");
        assert!(!may_have_form(&rack));
        let whole = item(Kind::Beta, "data/beta_kinds.json");
        assert!(!may_have_form(&whole));
        assert!(!has_form(&whole, &Document::parse(b"{}").unwrap()));
    }
}
