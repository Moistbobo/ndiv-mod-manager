//! The card for how a missile launcher locks on.

use eframe::egui::{self, Align, Layout, RichText};
use ndiv_mod_manager::equipment::Document;
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{Control, LOCK_FIELDS, Launcher, PRIORITY, TARGET_CLASSES};
use ndiv_mod_manager::text;
use serde_json::Value;

use super::projectile::{flag_row, number_row};
use super::{Palette, note, row_end, row_label, shown_value};

/// Shown for a missile launcher only, which the caller decides.
pub(super) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    game_version: Option<&str>,
) {
    let pal = Palette::of(ui);
    if let Some(v) = game_version.filter(|v| game::is_older(v, game::LOCK_SINCE)) {
        note(ui, &text::old_lock_on(v, game::LOCK_SINCE), pal.warn);
    }
    for spec in LOCK_FIELDS {
        match spec.control {
            Control::Checkbox => flag_row(ui, doc, spec, limits),
            Control::Number(places) => number_row(ui, doc, spec, 1.0, places, limits),
            Control::Percent => number_row(ui, doc, spec, 100.0, 0, limits),
        }
        if spec.key == "max_locks" {
            let hint = match doc.launcher() {
                Launcher::Rack => text::max_locks_rack(),
                Launcher::Gun => text::max_locks_gun(),
            };
            ui.label(RichText::new(hint).color(pal.faint).size(12.0));
        }
    }
    target_rows(ui, doc);
}

fn target_rows(ui: &mut egui::Ui, doc: &mut Document) {
    let pal = Palette::of(ui);
    ui.horizontal(|ui| {
        row_label(ui, text::target_order(), text::target_order_help());
        let games = doc.game_value(PRIORITY).and_then(shown_value);
        if row_end(ui, doc, PRIORITY, games) {
            doc.reset(PRIORITY);
        }
    });
    let order = doc.target_order();
    let mut moved = None;
    for (at, class) in order.iter().enumerate() {
        ui.push_id(at, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{}.", at + 1)).color(pal.faint));
                let (name, color) = match class_name(class) {
                    Some(name) => (name.to_owned(), pal.text),
                    None => {
                        let word = class.as_str().map_or_else(|| class.to_string(), Into::into);
                        (text::unknown_target_class(&word), pal.warn)
                    }
                };
                ui.label(RichText::new(name).color(color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if arrow(ui, at + 1 < order.len(), "▼", text::move_down(), at) {
                        moved = Some((at, at + 1));
                    }
                    if arrow(ui, at > 0, "▲", text::move_up(), at) {
                        moved = Some((at, at - 1));
                    }
                });
            });
        });
    }
    if let Some((from, to)) = moved {
        doc.move_target(from, to);
    }
}

/// A button whose name for a screen reader says what it does and to which place.
fn arrow(ui: &mut egui::Ui, enabled: bool, icon: &str, does: &str, at: usize) -> bool {
    let response = ui.add_enabled(enabled, egui::Button::new(icon).small());
    let name = format!("{does} {}", at + 1);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name.as_str()));
    response.on_hover_text(does).clicked()
}

fn class_name(class: &Value) -> Option<&'static str> {
    let names = [
        text::class_tsf(),
        text::class_destroyer(),
        text::class_grappler(),
        text::class_laser(),
        text::class_tank(),
        text::class_soldier(),
    ];
    let word = class.as_str()?;
    let at = TARGET_CLASSES.iter().position(|known| *known == word)?;
    Some(names[at])
}

#[cfg(test)]
mod tests {
    use super::super::test_page::Page;
    use super::super::{Firing, firing_cards, projectile};
    use super::*;

    /// The gun page's left column.
    fn page(json: &str, old_game: Option<&'static str>) -> Page {
        let doc = Document::parse(json.as_bytes()).unwrap();
        Page::new(doc, move |ui, doc| {
            let firing = Firing {
                rpm: false,
                limits: None,
                game_version: old_game,
            };
            let turns = Default::default();
            let mut models = projectile::Models {
                saved: &doc.clone(),
                turns: &turns,
                actions: &mut Vec::new(),
            };
            firing_cards(ui, doc, firing, &mut models);
        })
    }

    const MISSILE: &str = r#"{"projectile":{"kind":"missile"}}"#;

    #[test]
    fn only_a_missile_gun_has_the_card() {
        assert!(!page("{}", None).shows(text::lock_card()));
        assert!(page(MISSILE, None).shows(text::lock_card()));
    }

    #[test]
    fn an_arrow_moves_a_class_down_the_order() {
        let mut page = page(MISSILE, None);
        page.click(&format!("{} 1", text::move_down()));
        assert_eq!(page.doc.target_order()[..2], ["destroyer", "tsf"]);
    }

    #[test]
    fn an_old_game_is_named() {
        let note = text::old_lock_on("0.7.9", game::LOCK_SINCE);
        assert!(page(MISSILE, Some("0.7.9")).shows(&note));
        assert!(!page(MISSILE, None).shows(&note));
    }
}
