//! The Custom Pilots side panel: the selected pilot's model, and the background in its record.

use std::collections::BTreeMap;

use eframe::egui::{self, RichText, Stroke, vec2};
use ndiv_mod_manager::pilots::Pilot;

use super::Action;
use super::preview::Preview;
use super::theme::Palette;
use super::widgets::{self, section_header};
use crate::App;

/// What the panel remembers between frames. Pilots are keyed by lower case name.
pub struct PilotPane {
    pub selected: Option<String>,
    /// Edited text not yet saved. Kept while the user looks at other pilots.
    drafts: BTreeMap<String, String>,
    /// The selected pilot's background as it is on disk, or why it can't be read.
    record: Result<String, String>,
    pub preview: Preview,
}

impl Default for PilotPane {
    fn default() -> Self {
        Self {
            selected: None,
            drafts: BTreeMap::new(),
            record: Ok(String::new()),
            preview: Preview::default(),
        }
    }
}

impl PilotPane {
    pub fn has_draft(&self, key: &str) -> bool {
        self.drafts.contains_key(key)
    }

    pub fn draft(&self, key: &str) -> Option<&str> {
        self.drafts.get(key).map(String::as_str)
    }

    pub fn discard_draft(&mut self, key: &str) {
        self.drafts.remove(key);
    }

    pub fn select(&mut self, key: String) {
        if self.selected.as_ref() != Some(&key) {
            self.selected = Some(key);
            self.preview.reset_camera();
        }
    }

    /// Reads the selected pilot again, after the list was read.
    pub fn sync(&mut self, pilots: &[Pilot], ctx: &egui::Context) {
        let pilot = self
            .selected
            .as_ref()
            .and_then(|key| pilots.iter().find(|p| p.name.to_lowercase() == *key));
        let Some(pilot) = pilot else {
            self.selected = None;
            self.preview.sync(None, ctx);
            return;
        };
        self.record = pilot.background().map_err(|e| e.to_string());
        let key = pilot.name.to_lowercase();
        if let Ok(on_disk) = &self.record
            && self.drafts.get(&key) == Some(on_disk)
        {
            self.drafts.remove(&key);
        }
        self.preview.sync(pilot.model(), ctx);
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    let r = ui.max_rect();
    ui.painter()
        .vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, pal.line));

    let pilot = app.pane.selected.as_ref().and_then(|key| {
        app.pilot_list
            .iter()
            .find(|p| p.name.to_lowercase() == *key)
    });
    let Some(pilot) = pilot else {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Click a pilot to preview it.").color(pal.dim));
        });
        return;
    };
    let key = pilot.name.to_lowercase();
    section_header(ui, &pilot.name.to_uppercase(), &pilot.format);

    // The text box keeps a steady share of the height, and the model gets the rest.
    let text_height = (ui.available_height() * 0.34).clamp(110.0, 300.0);
    let below = text_height + 100.0;
    let size = vec2(
        ui.available_width(),
        (ui.available_height() - below).max(120.0),
    );
    app.pane.preview.show(ui, size);
    ui.add(
        egui::Label::new(
            RichText::new(
                "  Drag to rotate · scroll to zoom · right-drag to move · double-click to reset",
            )
            .size(11.0)
            .color(pal.faint),
        )
        .truncate(),
    );

    section_header(ui, "BACKGROUND", "pilot.json");
    let on_disk = match &app.pane.record {
        Ok(text) => text.clone(),
        Err(e) => {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.label(RichText::new(e).color(pal.danger));
                    ui.label(
                        RichText::new("Fix the file by hand. The manager won't write over it.")
                            .color(pal.dim),
                    );
                });
            return;
        }
    };
    let mut text = app.pane.draft(&key).unwrap_or(&on_disk).to_owned();
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let changed = egui::ScrollArea::vertical()
                .id_salt(("background", &key))
                .max_height(text_height)
                .min_scrolled_height(text_height)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_sized(
                        vec2(ui.available_width(), text_height),
                        egui::TextEdit::multiline(&mut text)
                            .id_salt(("background_text", &key))
                            .hint_text(
                                "Who this pilot is and how they talk, for the game's AI chat.",
                            )
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                })
                .inner;
            if changed {
                if text == on_disk {
                    app.pane.drafts.remove(&key);
                } else {
                    app.pane.drafts.insert(key.clone(), text.clone());
                }
            }
            let dirty = app.pane.has_draft(&key);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::primary_button(ui, "Save", dirty && !app.running)
                    .on_hover_text("Write this text into the pilot's pilot.json")
                    .clicked()
                {
                    actions.push(Action::SaveBackground);
                }
                if ui
                    .add_enabled(dirty, egui::Button::new("Revert"))
                    .on_hover_text("Go back to the saved text")
                    .clicked()
                {
                    actions.push(Action::RevertBackground);
                }
                if app.running {
                    ui.label(RichText::new("Close the game to save.").color(pal.warn));
                } else if dirty {
                    ui.label(RichText::new("Not saved yet.").color(pal.warn));
                }
            });
        });
}
