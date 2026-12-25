//! The card for how a missile launcher locks on.

use eframe::egui::{self, Align, Layout, RichText};
use ndiv_mod_manager::equipment::{Document, Kind};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{Control, LOCK_FIELDS, PRIORITY, TARGET_CLASSES};
use ndiv_mod_manager::text;
use serde_json::Value;

use super::projectile::{flag_row, number_row};
use super::{Palette, note, row_end, row_label, shown_value};

/// Shown for a missile launcher only, which the caller decides: a rack and a gun say it
/// differently.
pub(super) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    launcher: Kind,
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
            let hint = match launcher {
                Kind::Rack => text::max_locks_rack(),
                _ => text::max_locks_gun(),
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
    use super::super::{Firing, firing_cards};
    use super::*;

    /// The gun page's left column, with each piece of text and where it is.
    struct Page {
        ctx: egui::Context,
        doc: Document,
        old_game: Option<&'static str>,
    }

    impl Page {
        fn new(json: &str, old_game: Option<&'static str>) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Self {
                ctx,
                doc: Document::parse(json.as_bytes()).unwrap(),
                old_game,
            }
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(700.0, 3000.0),
                )),
                ..Default::default()
            };
            let mut out = self.ctx.run_ui(input, |ui| {
                let firing = Firing {
                    rpm: false,
                    limits: None,
                    game_version: self.old_game,
                };
                firing_cards(ui, &mut self.doc, firing, &mut Vec::new());
            });
            out.textures_delta.clear();
            let update = out.platform_output.accesskit_update.unwrap();
            update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    let words = node.label().or_else(|| node.value())?;
                    let at = node.bounds()?;
                    let middle =
                        egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                    Some((words.to_owned(), middle))
                })
                .collect()
        }

        fn shows(&mut self, words: &str) -> bool {
            self.frame(vec![]).iter().any(|(w, _)| w == words)
        }

        fn click(&mut self, words: &str) {
            self.frame(vec![]);
            let found = self.frame(vec![]);
            let (_, pos) = found.iter().find(|(w, _)| w == words).expect(words);
            let button = |pressed| egui::Event::PointerButton {
                pos: *pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(*pos), button(true)]);
            self.frame(vec![button(false)]);
        }
    }

    const MISSILE: &str = r#"{"projectile":{"kind":"missile"}}"#;

    #[test]
    fn only_a_missile_gun_has_the_card() {
        assert!(!Page::new("{}", None).shows(text::lock_card()));
        assert!(Page::new(MISSILE, None).shows(text::lock_card()));
    }

    #[test]
    fn an_arrow_moves_a_class_down_the_order() {
        let mut page = Page::new(MISSILE, None);
        page.click(&format!("{} 1", text::move_down()));
        assert_eq!(page.doc.target_order()[..2], ["destroyer", "tsf"]);
    }

    #[test]
    fn an_old_game_is_named() {
        let note = text::old_lock_on("0.7.9", game::LOCK_SINCE);
        assert!(Page::new(MISSILE, Some("0.7.9")).shows(&note));
        assert!(!Page::new(MISSILE, None).shows(&note));
    }
}
