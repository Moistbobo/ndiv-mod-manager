//! The Custom Pilots side panel: the selected pilot's portrait, model, background, and style.

use std::collections::BTreeMap;

use eframe::egui::{self, RichText, Stroke, vec2};
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::pilot_style::{self, Edits};
use ndiv_mod_manager::pilots::Pilot;
use ndiv_mod_manager::text;
use serde_json::{Map, Value};

use super::Action;
use super::pilot_style as style_section;
use super::portrait::{self, PortraitPreview};
use super::preview::Preview;
use super::theme::Palette;
use super::widgets::{self, section_header};
use crate::App;

struct Draft {
    /// The record on disk when the editing began.
    opened: Map<String, Value>,
    edits: Edits,
}

/// What the panel remembers between frames. Pilots are keyed by lower case name.
pub struct PilotPane {
    pub selected: Option<String>,
    /// Changes not yet saved. Kept while the user looks at other pilots.
    drafts: BTreeMap<String, Draft>,
    /// The selected pilot's record as it is on disk, or why it can't be read.
    record: Result<Map<String, Value>, String>,
    portrait: PortraitPreview,
    pub preview: Preview,
}

impl Default for PilotPane {
    fn default() -> Self {
        Self {
            selected: None,
            drafts: BTreeMap::new(),
            record: Ok(Map::new()),
            portrait: PortraitPreview::default(),
            preview: Preview::default(),
        }
    }
}

impl PilotPane {
    pub fn has_draft(&self, key: &str) -> bool {
        self.drafts.contains_key(key)
    }

    pub fn has_unsaved(&self) -> bool {
        !self.drafts.is_empty()
    }

    /// The record the edits began from, and the edits.
    pub fn draft(&self, key: &str) -> Option<(&Map<String, Value>, &Edits)> {
        self.drafts.get(key).map(|d| (&d.opened, &d.edits))
    }

    /// Takes the record now on disk as the one the draft was edited from, so that saving again
    /// writes over it.
    pub fn rebase_draft(&mut self, key: &str) {
        if let (Some(draft), Ok(on_disk)) = (self.drafts.get_mut(key), &self.record) {
            draft.opened.clone_from(on_disk);
        }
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
            self.portrait.clear();
            self.preview.sync(None, ctx);
            return;
        };
        self.record = pilot.record().map_err(|e| e.to_string());
        let key = pilot.name.to_lowercase();
        if let Ok(on_disk) = &self.record
            && let Some(draft) = self.drafts.get_mut(&key)
        {
            pilot_style::prune(&mut draft.edits, on_disk);
            if draft.edits.is_empty() {
                self.drafts.remove(&key);
            }
        }
        self.portrait.sync(&key, pilot, ctx);
        self.preview.sync(pilot.model().map(Source::File), ctx);
    }
}

const MIN_IMAGE_HEIGHT: f32 = 64.0;
const MIN_MODEL_HEIGHT: f32 = 150.0;
const MIN_TEXT_HEIGHT: f32 = 96.0;
const MAX_TEXT_HEIGHT: f32 = 180.0;
/// The fighting style section with Advanced closed.
const STYLE_HEIGHT: f32 = 204.0;
/// Everything in the pane except the portrait slot, the model, and the background text:
/// the portrait header (24), gaps above and below the portrait (18), the model hint (16),
/// the background header (24), the background and Save frames' margins and buttons (46),
/// and the fighting style section.
const PANE_OVERHEAD: f32 = 128.0 + STYLE_HEIGHT;

/// Heights in the side panel. The portrait shrinks before the model drops below its floor.
struct PaneLayout {
    /// Image height when the pilot has a portrait; unused for a message.
    portrait_h: f32,
    slot_h: f32,
    model_h: f32,
    text_h: f32,
}

impl PaneLayout {
    fn new(available: f32, has_image: bool) -> Self {
        let min_slot = if has_image {
            MIN_IMAGE_HEIGHT + 2.0 * portrait::SLOT_PAD
        } else {
            portrait::MESSAGE_SLOT
        };
        let minimum = min_slot + MIN_MODEL_HEIGHT + MIN_TEXT_HEIGHT + PANE_OVERHEAD;
        let height = available.max(minimum);
        let text_h = ((height - STYLE_HEIGHT) * 0.18).clamp(MIN_TEXT_HEIGHT, MAX_TEXT_HEIGHT);
        if has_image {
            let pair = (height - text_h - PANE_OVERHEAD - 2.0 * portrait::SLOT_PAD)
                .max(MIN_IMAGE_HEIGHT + MIN_MODEL_HEIGHT);
            let portrait_h =
                (pair - MIN_MODEL_HEIGHT).clamp(MIN_IMAGE_HEIGHT, portrait::DISPLAY_HEIGHT);
            let model_h = (pair - portrait_h).max(MIN_MODEL_HEIGHT);
            Self {
                portrait_h,
                slot_h: portrait_h + 2.0 * portrait::SLOT_PAD,
                model_h,
                text_h,
            }
        } else {
            let model_h =
                (height - text_h - PANE_OVERHEAD - portrait::MESSAGE_SLOT).max(MIN_MODEL_HEIGHT);
            Self {
                portrait_h: 0.0,
                slot_h: portrait::MESSAGE_SLOT,
                model_h,
                text_h,
            }
        }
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
            ui.label(RichText::new(text::click_pilot()).color(pal.dim));
        });
        return;
    };
    let key = pilot.name.to_lowercase();
    section_header(ui, &pilot.name.to_uppercase(), &pilot.format);

    let layout = PaneLayout::new(ui.available_height(), app.pane.portrait.has_image());
    egui::ScrollArea::vertical()
        .id_salt("pilot_pane")
        .auto_shrink(false)
        .show(ui, |ui| pane_content(app, ui, &key, &layout, actions));
}

fn pane_content(
    app: &mut App,
    ui: &mut egui::Ui,
    key: &str,
    layout: &PaneLayout,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    section_header(ui, text::profile_image(), "portrait.png");
    ui.add_space(8.0);
    portrait::show(
        ui,
        app.pane.portrait.state(),
        layout.portrait_h,
        layout.slot_h,
    );
    ui.add_space(10.0);

    app.pane.preview.show(
        ui,
        vec2(ui.available_width(), layout.model_h),
        text::no_model_file(),
    );
    ui.add(
        egui::Label::new(
            RichText::new(text::preview_controls())
                .size(11.0)
                .color(pal.faint),
        )
        .truncate(),
    );
    ui.add_space(8.0);

    section_header(ui, text::background(), "pilot.json");
    let record = match &app.pane.record {
        Ok(record) => record,
        Err(e) => {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.label(RichText::new(e).color(pal.danger));
                    ui.label(RichText::new(text::fix_by_hand()).color(pal.dim));
                });
            return;
        }
    };
    let mut draft = app.pane.drafts.remove(key).unwrap_or_else(|| Draft {
        opened: record.clone(),
        edits: Edits::default(),
    });
    background_box(ui, key, record, &mut draft.edits, layout.text_h);
    style_section::show(ui, record, &mut draft.edits, app.game_version.as_deref());
    pilot_style::prune(&mut draft.edits, record);
    let dirty = !draft.edits.is_empty();
    if dirty {
        app.pane.drafts.insert(key.to_owned(), draft);
    }
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if widgets::primary_button(ui, text::save(), dirty && !app.running)
                    .on_hover_text(text::save_pilot_hover())
                    .clicked()
                {
                    actions.push(Action::SavePilot);
                }
                if ui
                    .add_enabled(dirty, egui::Button::new(text::revert()))
                    .on_hover_text(text::revert_hover())
                    .clicked()
                {
                    actions.push(Action::RevertPilot);
                }
                if app.running {
                    ui.label(RichText::new(text::close_game_to_save()).color(pal.warn));
                } else if dirty {
                    ui.label(RichText::new(text::not_saved_yet()).color(pal.warn));
                }
            });
        });
}

fn background_box(
    ui: &mut egui::Ui,
    key: &str,
    record: &Map<String, Value>,
    edits: &mut Edits,
    height: f32,
) {
    let mut text = pilot_style::value(record, edits, "background")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let changed = egui::ScrollArea::vertical()
                .id_salt(("background", key))
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_sized(
                        vec2(ui.available_width(), height),
                        egui::TextEdit::multiline(&mut text)
                            .id_salt(("background_text", key))
                            .hint_text(text::background_hint())
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                })
                .inner;
            if changed {
                edits.insert("background", Some(text.as_str().into()));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(layout: &PaneLayout) -> f32 {
        layout.slot_h + layout.model_h + layout.text_h + PANE_OVERHEAD
    }

    #[test]
    fn the_portrait_reaches_its_half_size_before_the_model_grows() {
        let layout = PaneLayout::new(900.0, true);
        assert_eq!(layout.portrait_h, portrait::DISPLAY_HEIGHT);
        assert_eq!(layout.portrait_h, 125.0);
        assert_eq!(total(&layout), 900.0);
        assert!(layout.model_h > MIN_MODEL_HEIGHT);
    }

    #[test]
    fn the_portrait_shrinks_first_and_stops_at_the_floors() {
        let compact = PaneLayout::new(500.0 + STYLE_HEIGHT, true);
        assert!(compact.portrait_h < portrait::DISPLAY_HEIGHT);
        assert!(compact.portrait_h >= MIN_IMAGE_HEIGHT);
        assert_eq!(compact.model_h, MIN_MODEL_HEIGHT);
        assert_eq!(total(&compact), 500.0 + STYLE_HEIGHT);

        let short = PaneLayout::new(300.0, true);
        assert_eq!(short.portrait_h, MIN_IMAGE_HEIGHT);
        assert_eq!(short.slot_h, MIN_IMAGE_HEIGHT + 2.0 * portrait::SLOT_PAD);
        assert_eq!(short.model_h, MIN_MODEL_HEIGHT);
        assert_eq!(short.text_h, MIN_TEXT_HEIGHT);
        assert_eq!(total(&short), 454.0 + STYLE_HEIGHT);
    }

    #[test]
    fn a_missing_portrait_gives_its_extra_room_to_the_model() {
        let with_image = PaneLayout::new(500.0 + STYLE_HEIGHT, true);
        let without = PaneLayout::new(500.0 + STYLE_HEIGHT, false);
        assert_eq!(without.slot_h, portrait::MESSAGE_SLOT);
        assert_eq!(total(&without), 500.0 + STYLE_HEIGHT);
        assert!(without.model_h > with_image.model_h);

        let short = PaneLayout::new(300.0, false);
        assert_eq!(short.model_h, MIN_MODEL_HEIGHT);
        assert_eq!(short.text_h, MIN_TEXT_HEIGHT);
        assert_eq!(total(&short), 466.0 + STYLE_HEIGHT);
    }
}
