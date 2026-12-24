//! The mod editor's floating window with the selected weapon's model.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Align2, RichText, vec2};
use ndiv_mod_manager::equipment::{ItemRef, Kind, MUZZLE2};
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::text;

use super::Action;
use super::editor::{self, Draft, EditorPane};
use super::preview::{Camera, Preview};
use super::theme::Palette;
use crate::App;

/// The points the 3D tool may move. Only the alternate fire point is exposed for now.
const EDITABLE_POINTS: &[&str] = &[MUZZLE2];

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
    /// The point key the 3D tool is moving, if it is on.
    tool: Option<&'static str>,
    /// The draft from before the current drag, so the whole drag is one undo step.
    drag_before: Option<(ItemRef, Draft)>,
}

impl ModelWindow {
    /// Opens the point tool for the same point the Alternate fire control edits.
    pub fn adjust_cannon(&mut self) {
        self.tool = EDITABLE_POINTS.first().copied();
    }

    pub fn stop_tool(&mut self) {
        self.tool = None;
    }

    /// Ends any drag in the preview and records its one undo step.
    pub fn finish_drag(&mut self, editor: &mut EditorPane) {
        self.preview.cancel_point_drag();
        if let Some((item, before)) = self.drag_before.take() {
            editor.record_change(&item, before);
        }
    }
}

pub fn show(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    if !app.model_window.open {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        app.model_window.found = None;
        return;
    }
    let Some(item) = app.editor.selected.clone() else {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        return;
    };
    let Some(m) = app.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
        return;
    };
    if app
        .model_window
        .found
        .as_ref()
        .is_some_and(|(w, _)| w.item != item)
    {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
    }
    let Some(open) = app.editor.get(&item) else {
        return;
    };
    let model_name = open.doc.text("model").to_owned();
    let tool_missing = app
        .model_window
        .tool
        .is_some_and(|key| open.doc.point(key).is_none());
    if tool_missing {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
    }
    let wanted = Wanted {
        item: item.clone(),
        model: model_name,
        path: m.path.clone(),
        written: std::fs::metadata(&m.path).and_then(|d| d.modified()).ok(),
        game_dir: app.session.config.game_dir.clone(),
    };
    let window = &mut app.model_window;
    if window.found.as_ref().is_none_or(|(w, _)| *w != wanted) {
        window.finish_drag(&mut app.editor);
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

    let title = editor::item_name(app, &item).to_owned();
    let pal = Palette::of(root);
    let mut shown = true;
    let window = &mut app.model_window;
    let editor_pane = &mut app.editor;
    egui::Window::new(title)
        // The title changes with the item, and the window has to stay where it was put.
        .id(egui::Id::unique("model_window"))
        .open(&mut shown)
        .collapsible(false)
        .default_size(vec2(640.0, 460.0))
        .min_size(vec2(280.0, 200.0))
        .pivot(Align2::RIGHT_BOTTOM)
        .default_pos(root.ctx().content_rect().right_bottom() - vec2(24.0, 84.0))
        .show(root.ctx(), |ui| {
            let tool = window.tool;
            let point = tool.and_then(|key| editor_pane.get(&item)?.doc.point(key));
            let hint = 18.0;
            let size = ui.available_size() - vec2(0.0, hint);
            let edit = window
                .preview
                .show_point_tool(ui, size, text::no_weapon_model(), point);
            if let Some(edit) = edit {
                if let Some(key) = tool
                    && let Some(open) = editor_pane.get(&item)
                    && open.doc.point(key) != Some(edit.point)
                {
                    if window.drag_before.is_none() {
                        window.drag_before = editor_pane
                            .draft(&item)
                            .map(|before| (item.clone(), before));
                    }
                    if let Some(open) = editor_pane.get_mut(&item) {
                        open.doc.set_point(key, Some(edit.point));
                    }
                }
                if edit.finished
                    && let Some((drag_item, before)) = window.drag_before.take()
                {
                    editor_pane.record_change(&drag_item, before);
                }
            }
            let controls = if tool.is_some() && point.is_some() {
                text::point_tool_controls()
            } else {
                text::preview_controls()
            };
            let controls = RichText::new(controls.trim_start())
                .size(11.0)
                .color(pal.faint);
            ui.add(egui::Label::new(controls).truncate());
        });
    if !shown {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        actions.push(Action::ShowModel(false));
    }
}
