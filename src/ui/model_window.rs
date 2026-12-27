//! The mod editor's floating window with the selected weapon's model.

use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Align2, RichText, vec2};
use ndiv_mod_manager::body::{BodyFiles, F4_FILE};
use ndiv_mod_manager::equipment::{
    ArmKey, Document, ItemRef, Kind, MUZZLE2, NOZZLE, Side, nozzle_direction,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::pylon::KitFiles;
use ndiv_mod_manager::text;

use super::Action;
use super::editor::{self, Draft, EditorPane};
use super::preview::{BodyMount, Camera, Content, MountBase, Preview};
use super::theme::Palette;
use crate::App;

/// The points the 3D tool may move. Only the alternate fire point is exposed for now.
const EDITABLE_POINTS: &[&str] = &[MUZZLE2];

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    /// Moves a point of the gun.
    Point(&'static str),
    /// Moves the gun on the back pylon.
    Pylon,
    /// Moves a shoulder's rack mount on the F-4's body.
    Rack(Side),
    /// Moves an extra arm's mount on the F-4's body.
    Arm(Side),
    /// Moves a jump unit's exhaust on a custom TSF's model.
    Nozzle(Side),
}

/// The offset keys of a nozzle are the first of `NOZZLE`, in the order of the axes.
fn nozzle_offset(doc: &Document, side: Side) -> [f64; 3] {
    std::array::from_fn(|i| {
        let spec = &NOZZLE[i];
        doc.nozzle(side, spec).unwrap_or(spec.default)
    })
}

/// A nozzle's x counts outward on each side, so the left one's runs against the model's. The
/// same turns it back.
fn outward(side: Side, [x, y, z]: [f64; 3]) -> [f64; 3] {
    match side {
        // Subtracting from zero keeps a zero from turning into `-0.0`.
        Side::Left => [0.0 - x, y, z],
        Side::Right => [x, y, z],
    }
}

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
    /// The kit's pylon, while the gun is shown on it.
    pylon: Option<KitFiles>,
    /// The kit's F-4 body, and the side whose mount is moved on it.
    body: Option<(BodyFiles, Side)>,
    /// Whether the model is shown in plain grey, to place an exhaust on.
    reference: bool,
}

#[derive(Default)]
pub struct ModelWindow {
    pub open: bool,
    pub preview: Preview,
    found: Option<(Wanted, Option<Content>)>,
    tool: Option<Tool>,
    /// The draft from before the current drag, so the whole drag is one undo step.
    drag_before: Option<(ItemRef, Draft)>,
}

impl ModelWindow {
    /// Opens the point tool for the same point the Alternate fire control edits.
    pub fn adjust_cannon(&mut self) {
        self.tool = EDITABLE_POINTS.first().copied().map(Tool::Point);
    }

    pub fn adjust_pylon(&mut self) {
        self.tool = Some(Tool::Pylon);
    }

    pub fn adjust_rack(&mut self, side: Side) {
        self.tool = Some(Tool::Rack(side));
    }

    pub fn adjust_arm(&mut self, side: Side) {
        self.tool = Some(Tool::Arm(side));
    }

    pub fn adjust_nozzle(&mut self, side: Side) {
        self.tool = Some(Tool::Nozzle(side));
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
    let joints = matches!(app.model_window.tool, Some(Tool::Nozzle(_)))
        .then(|| app.editor.nozzle_joints(&item, &app.mods))
        .flatten();
    let Some(open) = app.editor.get(&item) else {
        return;
    };
    let model_name = open.doc.text("model").to_owned();
    let kit = app
        .session
        .config
        .game_dir
        .as_deref()
        .and_then(KitFiles::find);
    let body_kit = app
        .session
        .config
        .game_dir
        .as_deref()
        .and_then(BodyFiles::find);
    let tool_missing = app.model_window.tool.is_some_and(|tool| match tool {
        Tool::Point(key) => open.doc.point(key).is_none(),
        Tool::Pylon => !open.doc.pylon_on() || kit.is_none(),
        Tool::Rack(side) => {
            !item.target().eq_ignore_ascii_case(F4_FILE)
                || open.doc.rack_mount(side).is_none()
                || body_kit.is_none()
        }
        Tool::Arm(side) => {
            !item.target().eq_ignore_ascii_case(F4_FILE)
                || open.doc.arm(side).is_none()
                || body_kit.is_none()
        }
        Tool::Nozzle(_) => joints.is_none(),
    });
    if tool_missing {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        // Only a custom machine has a model of its own to go back to.
        if item.kind == Kind::Machine && item.custom_tsf().is_none() {
            actions.push(Action::ShowModel(false));
        }
    }
    let body = match app.model_window.tool {
        Some(Tool::Rack(side) | Tool::Arm(side)) => body_kit.map(|files| (files, side)),
        _ => None,
    };
    let wanted = Wanted {
        item: item.clone(),
        model: model_name,
        path: m.path.clone(),
        written: std::fs::metadata(&m.path).and_then(|d| d.modified()).ok(),
        game_dir: app.session.config.game_dir.clone(),
        pylon: kit.filter(|_| app.model_window.tool == Some(Tool::Pylon)),
        body,
        reference: matches!(app.model_window.tool, Some(Tool::Nozzle(_))),
    };
    let window = &mut app.model_window;
    if window.found.as_ref().is_none_or(|(w, _)| *w != wanted) {
        window.finish_drag(&mut app.editor);
        let view = |w: &Wanted| (w.body.as_ref().map(|(_, side)| *side), w.reference);
        if window
            .found
            .as_ref()
            .is_none_or(|(w, _)| w.item != item || view(w) != view(&wanted))
        {
            window.preview.set_home(match (view(&wanted), item.kind) {
                ((Some(side), _), _) => Camera::shoulder(side),
                ((None, true), _) => Camera::BACK,
                // A machine faces the way a shield does.
                ((None, false), Kind::Shield | Kind::Machine) => Camera::SHIELD,
                ((None, false), _) => Camera::GUN,
            });
        }
        let source = app
            .editor
            .model_source(&wanted.item, &app.mods, wanted.game_dir.as_deref())
            .unwrap_or_else(|e| {
                log::warn!("editor: {e}");
                None
            });
        let content = match &wanted.body {
            Some((files, _)) => Some(Content::Body(files.clone())),
            None if wanted.reference => source.map(Content::Reference),
            None => source.map(|source| match wanted.pylon.clone() {
                Some(kit) => Content::Mounted(source, kit),
                None => Content::Model(source),
            }),
        };
        window.found = Some((wanted, content));
    }
    let content = window.found.as_ref().and_then(|(_, c)| c.clone());
    window.preview.sync_content(content, root.ctx());

    let title = editor::item_name(app, &item).to_owned();
    let pal = Palette::of(root);
    let mut shown = true;
    let offset_range = Limits::pylon_offset_range(app.limits.as_ref());
    let mount_range = editor::mount_offset_range(app.limits.as_ref());
    let arm_range = editor::arm_range(app.limits.as_ref(), ArmKey::Offset);
    let nozzle_ranges: [(f64, f64); 3] = std::array::from_fn(|i| {
        let spec = &NOZZLE[i];
        let stated = app.limits.as_ref().and_then(|l| l.nozzle(spec.key));
        stated.map_or(spec.range, |r| (*r.start(), *r.end()))
    });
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
            let doc = editor_pane.get(&item).map(|open| &open.doc);
            let approximate = matches!(
                tool,
                Some(Tool::Pylon | Tool::Rack(_) | Tool::Arm(_) | Tool::Nozzle(_))
            );
            let lines = if approximate { 2.0 } else { 1.0 };
            let size = ui.available_size() - vec2(0.0, 18.0 * lines);
            let missing = text::no_weapon_model();
            let (edit, has_point) = match (tool, doc) {
                (Some(Tool::Pylon), Some(doc)) => {
                    let placement = doc.pylon_placement();
                    let edit = window.preview.show_pylon_tool(ui, size, missing, placement);
                    (edit, true)
                }
                (Some(Tool::Rack(side)), Some(doc)) => {
                    let mount = doc.rack_mount(side).unwrap_or_default();
                    let mount = BodyMount {
                        base: MountBase::Shoulder(side),
                        offset: mount.offset,
                        rot: mount.rot,
                        arrow: text::mount_fire(),
                    };
                    let edit = window.preview.show_mount_tool(ui, size, missing, mount);
                    (edit, true)
                }
                (Some(Tool::Arm(side)), Some(doc)) if let Some(arm) = doc.arm(side) => {
                    let mount = BodyMount {
                        base: MountBase::Part(arm.part),
                        offset: arm.offset,
                        rot: arm.rot,
                        arrow: text::arm_fire(),
                    };
                    let edit = window.preview.show_mount_tool(ui, size, missing, mount);
                    (edit, true)
                }
                (Some(Tool::Nozzle(side)), Some(doc)) if let Some([left, right]) = joints => {
                    let joint = match side {
                        Side::Left => left,
                        Side::Right => right,
                    };
                    let angle = |key| {
                        let spec = NOZZLE.iter().find(|spec| spec.key == key);
                        spec.and_then(|spec| doc.nozzle(side, spec)).unwrap_or(0.0)
                    };
                    let flame = nozzle_direction(
                        doc.nozzle_base_direction(),
                        angle("pitch"),
                        angle("yaw"),
                        side,
                    );
                    let offset = outward(side, nozzle_offset(doc, side));
                    let edit = window
                        .preview
                        .show_nozzle_tool(ui, size, missing, offset, joint, flame);
                    (edit, true)
                }
                _ => {
                    let point = match (tool, doc) {
                        (Some(Tool::Point(key)), Some(doc)) => doc.point(key),
                        _ => None,
                    };
                    let edit = window.preview.show_point_tool(ui, size, missing, point);
                    (edit, point.is_some())
                }
            };
            if let Some(edit) = edit {
                let moved = tool.zip(editor_pane.get(&item)).and_then(|(tool, open)| {
                    let (now, to) = match tool {
                        Tool::Point(key) => (open.doc.point(key), edit.point),
                        Tool::Pylon => (
                            Some(open.doc.pylon_placement().offset),
                            edit.point
                                .map(|v| v.clamp(*offset_range.start(), *offset_range.end())),
                        ),
                        Tool::Rack(side) => {
                            let now = open.doc.rack_mount(side).map(|mount| mount.offset);
                            let held = edit
                                .point
                                .map(|v| v.clamp(*mount_range.start(), *mount_range.end()));
                            (now, held)
                        }
                        Tool::Arm(side) => {
                            let now = open.doc.arm(side).map(|arm| arm.offset);
                            let held = edit
                                .point
                                .map(|v| v.clamp(*arm_range.start(), *arm_range.end()));
                            (now, held)
                        }
                        Tool::Nozzle(side) => {
                            let now = nozzle_offset(&open.doc, side);
                            let to = outward(side, edit.point);
                            // The drag rounds all three, which is no move of the other two.
                            let held = std::array::from_fn(|i| {
                                let (min, max) = nozzle_ranges[i];
                                if (to[i] - now[i]).abs() > 0.0051 {
                                    to[i].clamp(min, max)
                                } else {
                                    now[i]
                                }
                            });
                            (Some(now), held)
                        }
                    };
                    (now != Some(to)).then_some((tool, to))
                });
                if let Some((tool, to)) = moved {
                    if window.drag_before.is_none() {
                        window.drag_before = editor_pane
                            .draft(&item)
                            .map(|before| (item.clone(), before));
                    }
                    if let Some(open) = editor_pane.get_mut(&item) {
                        match tool {
                            Tool::Point(key) => open.doc.set_point(key, Some(to)),
                            Tool::Pylon => open.doc.set_pylon_offset(to),
                            Tool::Rack(side) => open.doc.set_rack_offset(side, to),
                            Tool::Arm(side) => open.doc.set_arm_offset(side, to),
                            Tool::Nozzle(side) => {
                                let now = nozzle_offset(&open.doc, side);
                                for (i, spec) in NOZZLE.iter().take(to.len()).enumerate() {
                                    if to[i] != now[i] {
                                        open.doc.set_nozzle(side, spec, to[i]);
                                    }
                                }
                            }
                        }
                    }
                    ui.ctx().request_repaint();
                }
                if edit.finished
                    && let Some((drag_item, before)) = window.drag_before.take()
                {
                    editor_pane.record_change(&drag_item, before);
                }
            }
            let controls = match tool {
                Some(Tool::Pylon) => text::pylon_tool_controls(),
                Some(Tool::Point(_) | Tool::Rack(_) | Tool::Arm(_)) if has_point => {
                    text::point_tool_controls()
                }
                Some(Tool::Nozzle(_)) => text::nozzle_tool_controls(),
                _ => text::preview_controls(),
            };
            let line = |ui: &mut egui::Ui, words: &str, color| {
                let words = RichText::new(words.trim_start()).size(11.0).color(color);
                ui.add(egui::Label::new(words).truncate());
            };
            if approximate {
                line(ui, text::pylon_approximate(), pal.warn);
            }
            line(ui, controls, pal.faint);
        });
    if !shown {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        actions.push(Action::ShowModel(false));
    }
}
