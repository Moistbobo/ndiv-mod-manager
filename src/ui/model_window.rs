//! The mod editor's floating window with the selected weapon's model.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Align2, RichText, vec2};
use ndiv_mod_manager::equipment::{ItemRef, Kind};
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::text;

use super::Action;
use super::editor::item_name;
use super::preview::{Camera, Preview};
use super::theme::Palette;
use crate::App;

/// What a model was looked up for. Finding one in a zip reads its file list, so it is done again
/// only when one of these changes.
#[derive(PartialEq)]
struct Wanted {
    item: ItemRef,
    model: String,
    /// The mod and when it was written.
    path: PathBuf,
    written: Option<SystemTime>,
    game_dir: Option<PathBuf>,
}

#[derive(Default)]
pub struct ModelWindow {
    pub open: bool,
    pub preview: Preview,
    found: Option<(Wanted, Option<Source>)>,
}

pub fn show(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    if !app.model_window.open {
        app.model_window.found = None;
        return;
    }
    let Some(item) = app.editor.selected.clone() else {
        return;
    };
    let Some(m) = app.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
        return;
    };
    let Some(open) = app.editor.get(&item) else {
        return;
    };
    let wanted = Wanted {
        item: item.clone(),
        model: open.doc.text("model").to_owned(),
        path: m.path.clone(),
        written: std::fs::metadata(&m.path).and_then(|d| d.modified()).ok(),
        game_dir: app.config.game_dir.clone(),
    };
    let window = &mut app.model_window;
    if window.found.as_ref().is_none_or(|(w, _)| *w != wanted) {
        if window.found.as_ref().is_none_or(|(w, _)| w.item != item) {
            window.preview.set_home(match item.kind {
                Kind::Gun => Camera::GUN,
                Kind::Shield => Camera::SHIELD,
            });
        }
        let source = app
            .editor
            .model_source(&wanted.item, &app.mods, wanted.game_dir.as_deref())
            .unwrap_or_else(|e| {
                log::warn!("editor: {e}");
                None
            });
        window.found = Some((wanted, source));
    }
    let source = window.found.as_ref().and_then(|(_, s)| s.clone());
    window.preview.sync(source, root.ctx());

    let title = item_name(app, &item).to_owned();
    let pal = Palette::of(root);
    let mut shown = true;
    egui::Window::new(title)
        // The title changes with the item, and the window has to stay where it was put.
        .id(egui::Id::unique("model_window"))
        .open(&mut shown)
        .collapsible(false)
        .default_size(vec2(520.0, 360.0))
        .min_size(vec2(280.0, 200.0))
        .pivot(Align2::RIGHT_BOTTOM)
        .default_pos(root.ctx().content_rect().right_bottom() - vec2(24.0, 84.0))
        .show(root.ctx(), |ui| {
            let hint = 18.0;
            let size = ui.available_size() - vec2(0.0, hint);
            app.model_window
                .preview
                .show(ui, size, text::no_weapon_model());
            let controls = RichText::new(text::preview_controls().trim_start())
                .size(11.0)
                .color(pal.faint);
            ui.add(egui::Label::new(controls).truncate());
        });
    if !shown {
        actions.push(Action::ShowModel(false));
    }
}
