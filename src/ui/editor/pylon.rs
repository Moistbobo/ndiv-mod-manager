//! The gun page's card for riding a back pylon.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::Document;
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;

use super::{POINT_W, card, game_shown, note, row_end, row_label};
use crate::ui::Action;
use crate::ui::theme::Palette;

pub(in crate::ui) fn offset_range(limits: Option<&Limits>) -> RangeInclusive<f64> {
    limits
        .and_then(|l| l.pylon_offset.clone())
        .unwrap_or(-50.0..=50.0)
}

/// What the 3D view needs before it can show the gun on the pylon.
#[derive(Clone, Copy)]
pub(super) struct Adjust {
    pub has_model: bool,
    pub has_kit: bool,
}

/// `old_game` is the game's version when it is too old to read the block.
pub(super) fn show(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    old_game: Option<&str>,
    can_adjust: Adjust,
    actions: &mut Vec<Action>,
) {
    card(ui, text::pylon_card(), |ui| {
        if let Some(version) = old_game {
            let words = text::pylon_old_game(version, game::PYLON_SINCE);
            note(ui, &words, Palette::of(ui).warn);
        }
        ui.horizontal_wrapped(|ui| {
            let mut on = doc.pylon_on();
            if ui
                .checkbox(&mut on, text::pylon_switch())
                .on_hover_text(text::pylon_switch_help())
                .changed()
            {
                doc.set_pylon(on);
            }
            if row_end(ui, doc, &["pylon"], None) {
                doc.reset(&["pylon"]);
            }
        });
        if !doc.pylon_on() {
            return;
        }
        let placement = doc.pylon_placement();
        let range = offset_range(limits);
        let labels = (text::pylon_offset(), text::pylon_offset_help());
        if let Some(offset) = three(ui, doc, "offset", labels, placement.offset, range, 2) {
            doc.set_pylon_offset(offset);
        }
        let range = limits
            .and_then(|l| l.pylon_rot.clone())
            .unwrap_or(-360.0..=360.0);
        let labels = (text::pylon_rot(), text::pylon_rot_help());
        if let Some(rot) = three(ui, doc, "rot", labels, placement.rot, range, 1) {
            doc.set_pylon_rot(rot);
        }
        let range = limits
            .and_then(|l| l.pylon_scale.clone())
            .unwrap_or(0.1..=5.0);
        scale(ui, doc, placement.scale, range);
        adjust_button(ui, can_adjust, actions);
    });
}

/// A row of x, y and z. Returns them when one was changed.
fn three(
    ui: &mut egui::Ui,
    doc: &mut Document,
    key: &str,
    (label, help): (&str, &str),
    mut values: [f64; 3],
    range: RangeInclusive<f64>,
    decimals: usize,
) -> Option<[f64; 3]> {
    ui.horizontal_wrapped(|ui| {
        row_label(ui, label, help);
        let mut changed = false;
        for (value, axis) in values.iter_mut().zip(["x ", "y ", "z "]) {
            let drag = number_box(value, range.clone(), decimals).prefix(axis);
            changed |= add_box(ui, drag, help);
        }
        reset_end(ui, doc, key);
        changed.then_some(values)
    })
    .inner
}

fn scale(ui: &mut egui::Ui, doc: &mut Document, mut value: f64, range: RangeInclusive<f64>) {
    ui.horizontal_wrapped(|ui| {
        let help = text::pylon_scale_help();
        row_label(ui, text::pylon_scale(), help);
        if add_box(ui, number_box(&mut value, range, 2).suffix("×"), help) {
            doc.set_pylon_scale(value);
        }
        reset_end(ui, doc, "scale");
    });
}

fn number_box(value: &mut f64, range: RangeInclusive<f64>, decimals: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .range(range)
        .clamp_existing_to_range(false)
        .max_decimals(decimals)
        .speed(if decimals == 1 { 0.5 } else { 0.02 })
}

fn add_box(ui: &mut egui::Ui, drag: egui::DragValue, help: &str) -> bool {
    let size = vec2(POINT_W, ui.spacing().interact_size.y);
    ui.add_sized(size, drag).on_hover_text(help).changed()
}

fn reset_end(ui: &mut egui::Ui, doc: &mut Document, key: &str) {
    let path = ["pylon", key];
    if row_end(ui, doc, &path, game_shown(doc, &path)) {
        doc.reset(&path);
    }
}

fn adjust_button(ui: &mut egui::Ui, can: Adjust, actions: &mut Vec<Action>) {
    let why_not = if can.has_model {
        text::pylon_needs_kit()
    } else {
        text::no_model_file()
    };
    let button = egui::Button::new(text::adjust_in_3d());
    let response = ui
        .add_enabled(can.has_model && can.has_kit, button)
        .on_hover_text(text::pylon_adjust_help())
        .on_disabled_hover_text(RichText::new(why_not));
    if response.clicked() {
        actions.push(Action::AdjustPylon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Page {
        ctx: egui::Context,
        doc: Document,
        old_game: Option<&'static str>,
        can_adjust: Adjust,
        actions: Vec<Action>,
    }

    impl Page {
        fn new(old_game: Option<&'static str>, has_model: bool, has_kit: bool) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Self {
                ctx,
                doc: Document::parse(b"{}").unwrap(),
                old_game,
                can_adjust: Adjust { has_model, has_kit },
                actions: Vec::new(),
            }
        }

        /// Draws one frame and returns where each piece of text is.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = self.ctx.run_ui(input, |ui| {
                show(
                    ui,
                    &mut self.doc,
                    None,
                    self.old_game,
                    self.can_adjust,
                    &mut self.actions,
                );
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

    #[test]
    fn the_switch_adds_and_removes_the_block() {
        let mut page = Page::new(None, true, true);
        assert!(!page.shows(text::adjust_in_3d()));
        page.click(text::pylon_switch());
        assert!(page.doc.pylon_on());
        assert!(page.shows(text::adjust_in_3d()));
        page.click(text::pylon_switch());
        assert_eq!(page.doc, Document::parse(b"{}").unwrap());
    }

    #[test]
    fn an_old_game_is_named() {
        let note = text::pylon_old_game("0.7.9", game::PYLON_SINCE);
        assert!(Page::new(Some("0.7.9"), true, true).shows(&note));
        assert!(!Page::new(None, true, true).shows(&note));
    }

    #[test]
    fn adjusting_in_3d_needs_a_model_and_the_kits_pylon() {
        for (has_model, has_kit, opens) in [
            (true, true, true),
            (false, true, false),
            (true, false, false),
        ] {
            let mut page = Page::new(None, has_model, has_kit);
            page.doc.set_pylon(true);
            page.click(text::adjust_in_3d());
            assert_eq!(
                matches!(page.actions.as_slice(), [Action::AdjustPylon]),
                opens,
                "model {has_model}, kit {has_kit}"
            );
        }
    }
}
