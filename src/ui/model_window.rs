//! The mod editor's floating window with the selected weapon's model.

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui::{self, Align2, RichText, vec2};
use glam::Vec3;
use ndiv_mod_manager::body::{BodyFiles, F4_FILE};
use ndiv_mod_manager::equipment::{
    ArmKey, Document, ItemRef, Kind, MUZZLE2, NOZZLE, NozzleSpec, Side, nozzle_direction,
    nozzle_turn_axes,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::pylon::{KitFiles, Placement};
use ndiv_mod_manager::text;

use super::Action;
use super::editor::{self, Draft, EditorPane};
use super::gizmo::{Field, Gizmo, Handle, Number, Part};
use super::preview::{Arrow, Camera, Content, MountBase, Preview};
use super::theme::Palette;
use crate::App;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    /// The alternate fire point of the gun.
    Point,
    /// The gun on the back pylon.
    Pylon,
    /// A shoulder's rack mount on the F-4's body.
    Rack(Side),
    /// An extra arm's mount on the F-4's body.
    Arm(Side),
    /// A jump unit's exhaust on a custom TSF's model.
    Nozzle(Side),
}

const XYZ: [&str; 3] = ["x", "y", "z"];

fn numbers<const N: usize>(values: [f64; N], range: RangeInclusive<f64>) -> [Number; N] {
    values.map(|value| Number {
        value,
        range: range.clone(),
    })
}

fn handles<const N: usize>(
    axes: [Vec3; N],
    labels: [&'static str; N],
    numbers: [Number; N],
) -> [Handle; N] {
    std::array::from_fn(|i| Handle {
        axis: axes[i],
        label: labels[i],
        number: numbers[i].clone(),
    })
}

/// The number of a nozzle that `part` is.
fn nozzle_spec(part: Part) -> Option<&'static NozzleSpec> {
    let key = match part {
        Part::Move(i) => *XYZ.get(i)?,
        Part::Turn(i) => *["pitch", "yaw"].get(i)?,
        Part::Scale => "size",
    };
    NOZZLE.iter().find(|spec| spec.key == key)
}

fn nozzle_number(doc: &Document, limits: Option<&Limits>, side: Side, part: Part) -> Number {
    let spec = nozzle_spec(part).expect("a number of every nozzle");
    Number {
        value: doc.nozzle(side, spec).unwrap_or(spec.default),
        range: editor::nozzle_range(limits, spec),
    }
}

impl Tool {
    /// The numbers it changes, with places measured from `base`. `None` when the file has none.
    fn field(self, doc: &Document, limits: Option<&Limits>, base: Vec3) -> Option<Field> {
        let moves = |values, range| handles(Vec3::AXES, XYZ, numbers(values, range));
        let turns = |rot, range| {
            let placed = Placement {
                rot,
                ..Placement::default()
            };
            handles(placed.turn_axes(), XYZ, numbers(rot, range)).to_vec()
        };
        Some(match self {
            Self::Point => Field {
                base,
                moves: moves(doc.point(MUZZLE2)?, Limits::point_range(limits)),
                turns: Vec::new(),
                scale: None,
            },
            Self::Pylon => {
                let placed = doc.pylon_placement();
                Field {
                    base,
                    moves: moves(placed.offset, Limits::pylon_offset_range(limits)),
                    turns: turns(placed.rot, Limits::pylon_rot_range(limits)),
                    scale: Some(Number {
                        value: placed.scale,
                        range: Limits::pylon_scale_range(limits),
                    }),
                }
            }
            Self::Rack(side) => {
                let mount = doc.rack_mount(side)?;
                Field {
                    base,
                    moves: moves(mount.offset, editor::mount_offset_range(limits)),
                    turns: turns(mount.rot, editor::mount_rot_range(limits)),
                    scale: None,
                }
            }
            Self::Arm(side) => {
                let arm = doc.arm(side)?;
                Field {
                    base,
                    moves: moves(arm.offset, editor::arm_range(limits, ArmKey::Offset)),
                    turns: turns(arm.rot, editor::arm_range(limits, ArmKey::Rot)),
                    scale: None,
                }
            }
            Self::Nozzle(side) => {
                let number = |part| nozzle_number(doc, limits, side, part);
                // A nozzle's x counts outward on each side.
                let out = match side {
                    Side::Left => Vec3::NEG_X,
                    Side::Right => Vec3::X,
                };
                let yaw = number(Part::Turn(1));
                let axes = nozzle_turn_axes(doc.nozzle_base_direction(), yaw.value, side);
                let labels = [text::nozzle_pitch(), text::nozzle_yaw()];
                Field {
                    base,
                    moves: handles(
                        [out, Vec3::Y, Vec3::Z],
                        XYZ,
                        std::array::from_fn(|i| number(Part::Move(i))),
                    ),
                    turns: handles(axes, labels, [number(Part::Turn(0)), yaw]).to_vec(),
                    scale: Some(number(Part::Scale)),
                }
            }
        })
    }

    /// The orange arrow of the place that `field` describes.
    fn arrow(self, doc: &Document) -> Option<Arrow> {
        let ahead = |rot| {
            let placed = Placement {
                rot,
                ..Placement::default()
            };
            placed.matrix().transform_vector3(Vec3::NEG_Z)
        };
        let (direction, label) = match self {
            Self::Point => (Vec3::NEG_Z, text::alternate_fire()),
            Self::Pylon => return None,
            Self::Rack(side) => (ahead(doc.rack_mount(side)?.rot), text::mount_fire()),
            Self::Arm(side) => (ahead(doc.arm(side)?.rot), text::arm_fire()),
            Self::Nozzle(side) => {
                let value = |part| nozzle_number(doc, None, side, part).value;
                let base = doc.nozzle_base_direction();
                let (pitch, yaw) = (value(Part::Turn(0)), value(Part::Turn(1)));
                return Some(Arrow {
                    direction: nozzle_direction(base, pitch, yaw, side),
                    label: text::nozzle_flame(),
                    length: value(Part::Scale) as f32,
                });
            }
        };
        Some(Arrow {
            direction,
            label,
            length: 1.0,
        })
    }

    fn write(self, doc: &mut Document, part: Part, value: f64) {
        let with = |mut values: [f64; 3], i: usize| {
            values[i] = value;
            values
        };
        match (self, part) {
            (Self::Point, Part::Move(i)) => {
                let point = doc.point(MUZZLE2).map(|point| with(point, i));
                doc.set_point(MUZZLE2, point);
            }
            (Self::Pylon, Part::Move(i)) => {
                doc.set_pylon_offset(with(doc.pylon_placement().offset, i));
            }
            (Self::Pylon, Part::Turn(i)) => doc.set_pylon_rot(with(doc.pylon_placement().rot, i)),
            (Self::Pylon, Part::Scale) => doc.set_pylon_scale(value),
            (Self::Rack(side), Part::Move(i)) => {
                if let Some(mount) = doc.rack_mount(side) {
                    doc.set_rack_offset(side, with(mount.offset, i));
                }
            }
            (Self::Rack(side), Part::Turn(i)) => {
                if let Some(mount) = doc.rack_mount(side) {
                    doc.set_rack_rot(side, with(mount.rot, i));
                }
            }
            (Self::Arm(side), Part::Move(i)) => {
                if let Some(arm) = doc.arm(side) {
                    doc.set_arm_offset(side, with(arm.offset, i));
                }
            }
            (Self::Arm(side), Part::Turn(i)) => {
                if let Some(arm) = doc.arm(side) {
                    doc.set_arm_rot(side, with(arm.rot, i));
                }
            }
            (Self::Nozzle(side), part) => {
                if let Some(spec) = nozzle_spec(part) {
                    doc.set_nozzle(side, spec, value);
                }
            }
            // `field` offers none of these.
            (Self::Point, Part::Turn(_) | Part::Scale)
            | (Self::Rack(_) | Self::Arm(_), Part::Scale) => {}
        }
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
        self.tool = Some(Tool::Point);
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
        self.preview.gizmo = Gizmo::default();
    }

    /// Ends any drag in the preview and records its one undo step.
    pub fn finish_drag(&mut self, editor: &mut EditorPane) {
        self.preview.gizmo.cancel();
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
        Tool::Point => open.doc.point(MUZZLE2).is_none(),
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
    let window = &mut app.model_window;
    let editor_pane = &mut app.editor;
    let limits = app.limits.as_ref();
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
            let open = tool.zip(doc).and_then(|(tool, doc)| {
                let base = match tool {
                    Tool::Point => Vec3::ZERO,
                    Tool::Pylon => {
                        window.preview.place(doc.pylon_placement());
                        Vec3::ZERO
                    }
                    Tool::Rack(side) => window.preview.mount_base(MountBase::Shoulder(side))?,
                    Tool::Arm(side) => {
                        let part = doc.arm(side)?.part;
                        window.preview.mount_base(MountBase::Part(part))?
                    }
                    Tool::Nozzle(side) => {
                        joints?[match side {
                            Side::Left => 0,
                            Side::Right => 1,
                        }]
                    }
                };
                Some((tool, tool.field(doc, limits, base)?, tool.arrow(doc)))
            });
            let shown = open.as_ref().map(|(_, field, arrow)| (field, *arrow));
            let edit = window.preview.show_field(ui, size, missing, shown);
            if let Some(((tool, field, _), edit)) = open.as_ref().zip(edit) {
                if field
                    .number(edit.part)
                    .is_some_and(|n| n.value != edit.value)
                {
                    if window.drag_before.is_none() {
                        window.drag_before = editor_pane
                            .draft(&item)
                            .map(|before| (item.clone(), before));
                    }
                    if let Some(open) = editor_pane.get_mut(&item) {
                        tool.write(&mut open.doc, edit.part, edit.value);
                    }
                    ui.ctx().request_repaint();
                }
                if edit.finished
                    && let Some((drag_item, before)) = window.drag_before.take()
                {
                    editor_pane.record_change(&drag_item, before);
                }
            }
            let controls = if tool.is_some() {
                let usage = window.preview.gizmo.mode().usage();
                let usage = usage.trim_end_matches(['.', '。']);
                format!("{usage} · {}", text::tool_view_controls())
            } else {
                text::preview_controls().to_owned()
            };
            let line = |ui: &mut egui::Ui, words: &str, color| {
                let words = RichText::new(words.trim_start()).size(11.0).color(color);
                ui.add(egui::Label::new(words).truncate());
            };
            if approximate {
                line(ui, text::pylon_approximate(), pal.warn);
            }
            line(ui, &controls, pal.faint);
        });
    if !shown {
        app.model_window.finish_drag(&mut app.editor);
        app.model_window.stop_tool();
        actions.push(Action::ShowModel(false));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::ui::gizmo::{Edit, Mode};

    const TOOLS: [Tool; 8] = [
        Tool::Point,
        Tool::Pylon,
        Tool::Rack(Side::Left),
        Tool::Rack(Side::Right),
        Tool::Arm(Side::Left),
        Tool::Arm(Side::Right),
        Tool::Nozzle(Side::Left),
        Tool::Nozzle(Side::Right),
    ];

    /// Every place the tools change, with angles that keep more decimals than the boxes do.
    fn file() -> Value {
        let mounts = json!([
            {"side": "left", "offset": [-1.0, 2.0, 3.0], "rot": [10.25, 20.25, 30.25]},
            {"side": "right", "offset": [1.0, 2.0, 3.0], "rot": [10.25, 20.25, 30.25]},
        ]);
        json!({
            "points": {"muzzle2": [0.5, 1.0, -4.0]},
            "pylon": {"ok": true, "offset": [1.0, 2.0, 3.0], "rot": [10.25, 20.25, 30.25],
                      "scale": 1.5},
            "pauldron_mounts": mounts,
            "aux_pylons": mounts,
            "nozzle": {
                "l": {"x": 0.5, "y": 0.1, "z": 0.2, "pitch": 10.25, "yaw": 20.25, "size": 1.5},
                "r": {"x": 0.5, "y": 0.1, "z": 0.2, "pitch": 10.25, "yaw": 20.25, "size": 1.5}
            }
        })
    }

    fn parse(file: &Value) -> Document {
        Document::parse(file.to_string().as_bytes()).unwrap()
    }

    /// The path and the value of every number in `value`.
    fn leaves(value: &Value, path: String, found: &mut Vec<(String, f64)>) {
        match value {
            Value::Array(list) => {
                for (i, v) in list.iter().enumerate() {
                    leaves(v, format!("{path}/{i}"), found);
                }
            }
            Value::Object(map) => {
                for (key, v) in map {
                    leaves(v, format!("{path}/{key}"), found);
                }
            }
            _ => found.extend(value.as_f64().map(|v| (path, v))),
        }
    }

    fn parts(field: &Field) -> Vec<Part> {
        let moves = (0..field.moves.len()).map(Part::Move);
        let turns = (0..field.turns.len()).map(Part::Turn);
        moves
            .chain(turns)
            .chain(field.scale.is_some().then_some(Part::Scale))
            .collect()
    }

    #[test]
    fn each_field_offers_only_the_tools_it_has_numbers_for() {
        let doc = parse(&file());
        for tool in TOOLS {
            let field = tool.field(&doc, None, Vec3::ZERO).unwrap();
            let modes: Vec<Mode> = field.modes().collect();
            let (expected, rings): (&[Mode], usize) = match tool {
                Tool::Point => (&[Mode::Move], 0),
                Tool::Pylon => (&[Mode::Move, Mode::Rotate, Mode::Scale], 3),
                Tool::Rack(_) | Tool::Arm(_) => (&[Mode::Move, Mode::Rotate], 3),
                Tool::Nozzle(_) => (&[Mode::Move, Mode::Rotate, Mode::Scale], 2),
            };
            assert_eq!(modes, expected);
            assert_eq!(field.turns.len(), rings);
        }
        let empty = parse(&json!({}));
        assert!(Tool::Point.field(&empty, None, Vec3::ZERO).is_none());
        assert!(
            Tool::Rack(Side::Left)
                .field(&empty, None, Vec3::ZERO)
                .is_none()
        );
    }

    #[test]
    fn each_handle_writes_one_number_and_reads_it_back() {
        let file = file();
        let mut before = Vec::new();
        leaves(&file, String::new(), &mut before);
        for tool in TOOLS {
            for part in parts(&tool.field(&parse(&file), None, Vec3::ZERO).unwrap()) {
                let mut doc = parse(&file);
                tool.write(&mut doc, part, 0.7);
                let field = tool.field(&doc, None, Vec3::ZERO).unwrap();
                assert_eq!(field.number(part).unwrap().value, 0.7);
                let mut after = Vec::new();
                let saved = serde_json::from_slice(&doc.to_bytes()).unwrap();
                leaves(&saved, String::new(), &mut after);
                let changed = before.iter().zip(&after).filter(|(a, b)| a != b);
                assert_eq!(changed.count(), 1, "{part:?}: {saved}");
            }
        }
    }

    #[test]
    fn a_nozzle_arrow_and_ring_go_the_way_its_number_grows() {
        let file = file();
        for side in Side::ALL {
            let tool = Tool::Nozzle(side);
            let doc = parse(&file);
            let field = tool.field(&doc, None, Vec3::ZERO).unwrap();
            let out = field.moves[0].axis;
            assert_eq!(out.x > 0.0, side == Side::Right);
            for (i, handle) in field.turns.iter().enumerate() {
                let by = 5.0;
                let mut turned = parse(&file);
                tool.write(&mut turned, Part::Turn(i), handle.number.value + by);
                let flame = |doc| tool.arrow(doc).unwrap().direction;
                let about = glam::Quat::from_axis_angle(handle.axis, (by as f32).to_radians());
                let expected = about * flame(&doc);
                // The file keeps one decimal, of which half can be lost.
                assert!(flame(&turned).distance(expected) < 2e-3, "{side:?} {i}");
            }
        }
    }

    #[test]
    fn the_flame_gets_longer_with_its_size() {
        let mut doc = parse(&file());
        let tool = Tool::Nozzle(Side::Right);
        tool.write(&mut doc, Part::Scale, 2.25);
        assert_eq!(tool.arrow(&doc).unwrap().length, 2.25);
    }

    #[test]
    fn a_field_with_an_edit_shows_it_before_the_file_does() {
        let field = Tool::Nozzle(Side::Left)
            .field(&parse(&file()), None, Vec3::Y)
            .unwrap();
        let edit = Edit {
            part: Part::Move(0),
            value: 2.0,
            finished: false,
        };
        let expected = Vec3::new(-2.0, 1.1, 0.2);
        assert!(field.with(edit).origin().distance(expected) < 1e-5);
    }
}
