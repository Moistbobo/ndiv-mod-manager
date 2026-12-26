//! The page of a patch of `data/pilot_ranks.json`: a tab for each class, with its flying,
//! shooting and sword values.

use eframe::egui::{self, RichText};
use ndiv_mod_manager::equipment::{Document, PILOT_CLASSES, known_value};
use ndiv_mod_manager::pilot_style::{AiSpec, SKILL, SWORD};
use ndiv_mod_manager::text;
use serde_json::{Map, Value};

use super::card;
use crate::ui::pilot_style::{Offer, spec_row};
use crate::ui::theme::Palette;

/// `kit` is the kit's `pilot_ranks.json`, when there is one.
pub(super) fn cards(ui: &mut egui::Ui, doc: &mut Document, kit: Option<&Map<String, Value>>) {
    let id = ui.make_persistent_id("pilot_class");
    let mut class: &'static str = ui.data(|d| d.get_temp(id)).unwrap_or("VETERAN");
    ui.horizontal(|ui| {
        for tab in PILOT_CLASSES {
            if ui.selectable_label(class == tab, tab).clicked() {
                class = tab;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, class));
    // A number half typed on one tab must not land in the next one's class.
    ui.push_id(class, |ui| {
        card(ui, text::flying_and_shooting(), |ui| {
            rows(ui, doc, kit, class, &SKILL);
        });
        card(ui, text::sword_values(), |ui| {
            if class == "ACE" {
                let faint = Palette::of(ui).faint;
                let note = RichText::new(text::ace_style_note())
                    .size(12.0)
                    .color(faint);
                ui.label(note);
            }
            rows(ui, doc, kit, class, &SWORD);
        });
    });
}

fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    kit: Option<&Map<String, Value>>,
    class: &str,
    specs: &[AiSpec],
) {
    for spec in specs {
        ui.push_id(spec.key, |ui| {
            let set = doc.class_value(class, spec.key);
            let offer = Offer {
                unset: text::set_value,
                can_reset: set.is_some(),
                reset_hover: None,
            };
            let current = set.cloned().or_else(|| known_value(kit, class, spec.key));
            if let Some(change) = spec_row(ui, spec, current.as_ref(), offer) {
                doc.set_class_value(class, spec.key, change);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_page::Page;
    use super::*;
    use serde_json::json;

    fn page(patch: Value) -> Page {
        let doc = Document::parse(patch.to_string().as_bytes()).unwrap();
        Page::new(doc, |ui, doc| cards(ui, doc, None))
    }

    fn texts(page: &mut Page) -> Vec<String> {
        page.frame(vec![]);
        page.frame(vec![]).into_iter().map(|(w, _)| w).collect()
    }

    fn saved(page: &Page) -> Value {
        serde_json::from_slice(&page.doc.to_bytes()).unwrap()
    }

    #[test]
    fn every_tab_has_every_value_and_drawing_changes_nothing() {
        let before = json!({"classes": {"__merge_by_id": [
            {"id": "ACE", "skill": {"react": 50, "hd": "high"}, "melee": {"tempo": [30, 0]}},
        ]}});
        let mut page = page(before.clone());
        for class in PILOT_CLASSES {
            page.click(class);
            let shown = texts(&mut page);
            for spec in SKILL.iter().chain(&SWORD) {
                let help = (spec.help)();
                assert!(shown.iter().any(|w| w == help), "{class} {}", spec.key);
            }
            for banned in ["game's value", "game default"] {
                assert!(!shown.iter().any(|w| w.contains(banned)), "{class}");
            }
            assert_eq!(
                shown.iter().any(|w| w == text::ace_style_note()),
                class == "ACE"
            );
        }
        assert_eq!(saved(&page), before);
    }

    #[test]
    fn set_writes_the_class_of_the_tab_only() {
        let mut page = page(json!({}));
        page.click("ROOKIE");
        assert!(!page.shows(text::reset()));
        page.click(text::set_value());
        assert_eq!(
            saved(&page),
            json!({"classes": {"__merge_by_id": [{"id": "ROOKIE", "skill": {"react": 1.0}}]}})
        );
        page.click(text::reset());
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn veteran_opens_first_and_shows_its_known_sword_numbers() {
        let mut page = page(json!({}));
        assert!(page.chosen().contains(&"VETERAN".to_owned()));
        let shown = texts(&mut page);
        assert!(shown.iter().any(|w| w == "0.26"), "{shown:?}");
        assert!(!page.shows(text::reset()));
    }

    fn find(page: &mut Page, words: &str) -> egui::Pos2 {
        page.frame(vec![]);
        let found = page.frame(vec![]);
        found.iter().find(|(w, _)| w == words).expect(words).1
    }

    fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn a_drag_on_a_known_number_carries_on_once_reset_appears() {
        let mut page = page(json!({}));
        let at = find(&mut page, "0.26");
        page.frame(vec![egui::Event::PointerMoved(at), button(at, true)]);
        let seen: Vec<f64> = (1..=3)
            .filter_map(|step| {
                let to = at + egui::vec2(20.0 * step as f32, 0.0);
                page.frame(vec![egui::Event::PointerMoved(to)]);
                page.doc.class_value("VETERAN", "melee.read")?.as_f64()
            })
            .collect();
        assert!(seen.len() == 3 && seen[0] < seen[2], "{seen:?}");
    }

    #[test]
    fn a_number_typed_over_a_known_one_stays_after_enter() {
        let mut page = page(json!({}));
        page.click("0.26");
        page.frame(vec![]);
        page.frame(vec![egui::Event::Text("0.3".into())]);
        for pressed in [true, false] {
            page.frame(vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        page.frame(vec![]);
        assert_eq!(
            page.doc.class_value("VETERAN", "melee.read"),
            Some(&json!(0.3))
        );
    }
}
