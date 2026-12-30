//! The cards for how the hangar offers a gun, shield or rack, and the drag it adds in flight.

use std::collections::BTreeSet;

use eframe::egui::{self, RichText};
use ndiv_mod_manager::equipment::{Document, Kind};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{Control, HANGAR_FIELDS, HANGAR_TABS};
use ndiv_mod_manager::text;

use super::projectile::{flag_row, number_row};
use super::{Palette, note, one_of, row_end, row_label};

const PICKER: &str = "picker";
const REQUIRES_TECH: &str = "requires_tech";
/// The tallest the list of research gets before it scrolls.
const MENU_H: f32 = 320.0;

type Tab = (&'static str, fn() -> &'static str);

/// The tabs of the hangar's equipment picker, by the word a file names each with.
const TABS: [Tab; 5] = [
    (HANGAR_TABS[0], text::tab_one_handed),
    (HANGAR_TABS[1], text::tab_two_handed),
    (HANGAR_TABS[2], text::tab_blade),
    (HANGAR_TABS[3], text::tab_shield),
    (HANGAR_TABS[4], text::tab_other),
];

/// The tab the game picks for a file that names none.
fn default_picker(kind: Kind, two_hand: bool) -> &'static str {
    match kind {
        Kind::Gun if two_hand => "two_handed",
        Kind::Gun => "one_handed",
        Kind::Shield => "shield",
        _ => "other",
    }
}

fn tab_label(word: &str) -> &str {
    TABS.iter()
        .find(|(key, _)| *key == word)
        .map_or(word, |(_, label)| label())
}

/// `research` is every id that `requires_tech` can name.
pub(super) fn card(
    ui: &mut egui::Ui,
    doc: &mut Document,
    kind: Kind,
    limits: Option<&Limits>,
    game_version: Option<&str>,
    research: &BTreeSet<String>,
) {
    let pal = Palette::of(ui);
    if let Some(v) = game_version.filter(|v| game::is_older(v, game::HANGAR_SINCE)) {
        note(ui, &text::old_hangar(v, game::HANGAR_SINCE), pal.warn);
    }
    super::card(ui, text::hangar_card(), |ui| {
        picker_row(ui, doc, kind);
        research_row(ui, doc, research);
        for spec in HANGAR_FIELDS {
            if matches!(spec.control, Control::Checkbox) {
                flag_row(ui, doc, spec, limits);
            }
        }
    });
    missing_research(ui, doc, research);
    super::card(ui, text::drag_card(), |ui| {
        let counted = if kind == Kind::Rack {
            text::rack_drag_note()
        } else {
            text::drag_trial_note()
        };
        ui.label(RichText::new(counted).color(pal.warn));
        for spec in HANGAR_FIELDS {
            if let Control::Number(places) = spec.control {
                number_row(ui, doc, spec, 1.0, places, limits);
            }
        }
    });
}

fn picker_row(ui: &mut egui::Ui, doc: &mut Document, kind: Kind) {
    let path = [PICKER];
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::hangar_tab(), text::hangar_tab_help());
        let word = match doc.text(PICKER) {
            "" => default_picker(kind, doc.two_hand()),
            word => word,
        };
        let on = TABS.iter().position(|(key, _)| *key == word);
        if let Some(picked) = one_of(ui, on, TABS.iter().map(|(_, label)| label())) {
            doc.set_text(PICKER, TABS[picked].0);
            doc.drop_default(&path, |two_hand| default_picker(kind, two_hand));
        }
        let games = doc.game_value(&path).and_then(|v| v.as_str());
        let games = games.map(|word| tab_label(word).to_owned());
        if row_end(ui, doc, &path, games) {
            doc.reset(&path);
        }
    });
}

/// Warns of a lock that no mod's tree opens.
pub(super) fn missing_research(ui: &mut egui::Ui, doc: &Document, research: &BTreeSet<String>) {
    let wanted = doc.text(REQUIRES_TECH);
    if !wanted.is_empty() && !research.contains(wanted) {
        note(ui, &text::research_missing(wanted), Palette::of(ui).warn);
    }
}

pub(super) fn research_row(ui: &mut egui::Ui, doc: &mut Document, research: &BTreeSet<String>) {
    let path = [REQUIRES_TECH];
    ui.horizontal(|ui| {
        row_label(ui, text::unlocked_by(), text::unlocked_by_help());
        let wanted = doc.text(REQUIRES_TECH).to_owned();
        let shown = if wanted.is_empty() {
            text::unlock_nothing()
        } else {
            &wanted
        };
        ui.menu_button(shown, |ui| {
            egui::ScrollArea::vertical()
                .max_height(MENU_H)
                .show(ui, |ui| {
                    if ui.button(text::unlock_nothing()).clicked() {
                        if doc.game_value(&path).is_some() {
                            doc.set_text(REQUIRES_TECH, "");
                        } else {
                            doc.reset(&path);
                        }
                        ui.close();
                    }
                    for id in research {
                        if ui.button(id).clicked() {
                            doc.set_text(REQUIRES_TECH, id);
                            ui.close();
                        }
                    }
                });
        });
        let games = doc.game_value(&path).and_then(|v| v.as_str());
        let games = games.filter(|v| !v.is_empty()).map(str::to_owned);
        if row_end(ui, doc, &path, games) {
            doc.reset(&path);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::test_page::Page;
    use super::*;

    fn page(kind: Kind, json: &str, old_game: Option<&'static str>) -> Page {
        let doc = Document::parse(json.as_bytes()).unwrap();
        let research = BTreeSet::from(["ex_carbine".to_owned()]);
        Page::new(doc, move |ui, doc| {
            card(ui, doc, kind, None, old_game, &research)
        })
    }

    fn saved(page: &Page) -> serde_json::Value {
        serde_json::from_slice(&page.doc.to_bytes()).unwrap()
    }

    /// The highlighted tabs. A ticked checkbox counts as chosen too, so only tabs are kept.
    fn highlighted(page: &mut Page) -> Vec<String> {
        let mut chosen = page.chosen();
        chosen.retain(|words| TABS.iter().any(|(_, label)| words == label()));
        chosen
    }

    #[test]
    fn a_file_that_names_no_tab_shows_the_games_pick() {
        for (kind, json, tab) in [
            (Kind::Gun, "{}", text::tab_one_handed()),
            (
                Kind::Gun,
                r#"{"points":{"two_hand":true}}"#,
                text::tab_two_handed(),
            ),
            (Kind::Shield, "{}", text::tab_shield()),
            (Kind::Rack, "{}", text::tab_other()),
        ] {
            let mut page = page(kind, json, None);
            assert_eq!(highlighted(&mut page), [tab], "{kind:?} {json}");
        }
    }

    #[test]
    fn picking_a_tab_writes_it() {
        let mut page = page(Kind::Gun, "{}", None);
        page.click(text::tab_blade());
        assert_eq!(saved(&page)["picker"], "blade");
    }

    #[test]
    fn an_unknown_tab_is_kept_and_highlights_nothing() {
        let mut page = page(Kind::Gun, r#"{"picker":"future"}"#, None);
        assert!(highlighted(&mut page).is_empty());
        page.click(text::unlock_nothing());
        page.click("ex_carbine");
        assert_eq!(saved(&page)["requires_tech"], "ex_carbine");
        assert_eq!(saved(&page)["picker"], "future");
    }

    #[test]
    fn research_no_mod_has_is_warned_about() {
        let locked = |id| {
            let json = format!(r#"{{"requires_tech":"{id}"}}"#);
            page(Kind::Gun, &json, None).shows(&text::research_missing(id))
        };
        assert!(locked("ex_missing"));
        assert!(!locked("ex_carbine"));
    }

    #[test]
    fn research_is_picked_from_the_list() {
        let mut page = page(Kind::Shield, "{}", None);
        page.click(text::unlock_nothing());
        page.click("ex_carbine");
        assert_eq!(saved(&page)["requires_tech"], "ex_carbine");
        page.click("ex_carbine");
        page.click(text::unlock_nothing());
        assert!(saved(&page).get("requires_tech").is_none());
    }

    #[test]
    fn drag_says_when_the_game_counts_it() {
        assert!(page(Kind::Gun, "{}", None).shows(text::drag_trial_note()));
        assert!(page(Kind::Rack, "{}", None).shows(text::rack_drag_note()));
    }

    #[test]
    fn an_old_game_is_named() {
        let old = text::old_hangar("0.7.9", game::HANGAR_SINCE);
        assert!(page(Kind::Gun, "{}", Some("0.7.9")).shows(&old));
        let new = text::old_hangar("0.7.10", game::HANGAR_SINCE);
        assert!(!page(Kind::Gun, "{}", Some("0.7.10")).shows(&new));
    }
}
