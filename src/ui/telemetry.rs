//! The question whether crash reports and usage statistics may be sent, and its setting.

use eframe::egui::{self, Align, Layout, RichText, vec2};
use ndiv_mod_manager::config::Sharing;
use ndiv_mod_manager::text;

use super::Action;
use super::export::modal_frame;
use super::theme::Palette;
use crate::App;

/// Asked until it is answered: Escape and a click outside are no answer. Neither button stands
/// out, so that the choice is the player's.
pub fn dialog(root: &egui::Ui, actions: &mut Vec<Action>) {
    egui::Modal::new(egui::Id::unique("telemetry"))
        .frame(modal_frame(root))
        .show(root.ctx(), |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(text::telemetry_q()).size(17.0).strong());
            ui.label(text::telemetry_sent());
            ui.label(text::telemetry_never());
            ui.label(RichText::new(text::telemetry_later()).color(Palette::of(ui).dim));
            ui.add_space(4.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (label, on) in [
                    (text::telemetry_share(), true),
                    (text::telemetry_decline(), false),
                ] {
                    let button = egui::Button::new(label).min_size(vec2(110.0, 28.0));
                    if ui.add(button).clicked() {
                        actions.push(Action::SetTelemetry(on));
                    }
                }
            });
        });
}

pub fn setting(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let mut on = matches!(app.session.config.telemetry, Some(Sharing::On { .. }));
    if ui.checkbox(&mut on, text::telemetry_setting()).changed() {
        actions.push(Action::SetTelemetry(on));
    }
    for note in [text::telemetry_sent(), text::telemetry_never()] {
        ui.label(RichText::new(note).color(Palette::of(ui).dim).size(12.0));
    }
}
