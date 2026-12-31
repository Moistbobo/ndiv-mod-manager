//! The handles of **Adjust in 3D**: arrows that move, rings that rotate and a square that scales.
//! Each handle changes one stored number.

use std::ops::RangeInclusive;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};
use glam::{Mat4, Quat, Vec3, Vec4};
use ndiv_mod_manager::text;

use super::theme::Palette;

/// Pixels the arrows and rings reach from the point.
const HANDLE_PX: f32 = 64.0;
/// How close the pointer must be to a handle to grab it.
const GRAB_PX: f32 = 9.0;
/// From the point to the square, on screen.
const SQUARE_AT: Vec2 = vec2(46.0, -46.0);
/// A ring turned further from the camera than this is dragged along its line on screen, as the
/// pointer's angle on it is too coarse. It is the ring's height over its width.
const EDGE_ON: f32 = 0.2;
const RING_POINTS: usize = 64;

const AXIS_COLORS: [Color32; 3] = [
    Color32::from_rgb(235, 76, 76),
    Color32::from_rgb(86, 200, 104),
    Color32::from_rgb(84, 142, 245),
];
const SQUARE_COLOR: Color32 = Color32::from_rgb(232, 234, 237);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Move,
    Rotate,
    Scale,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Move, Self::Rotate, Self::Scale];

    fn key(self) -> Key {
        match self {
            Self::Move => Key::W,
            Self::Rotate => Key::E,
            Self::Scale => Key::R,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Move => text::tool_move(),
            Self::Rotate => text::tool_rotate(),
            Self::Scale => text::tool_scale(),
        }
    }

    /// One sentence on how to use it.
    pub fn usage(self) -> &'static str {
        match self {
            Self::Move => text::tool_move_help(),
            Self::Rotate => text::tool_rotate_help(),
            Self::Scale => text::tool_scale_help(),
        }
    }

    /// The decimals its values keep, as in the number boxes.
    fn decimals(self) -> usize {
        match self {
            Self::Move | Self::Scale => 2,
            Self::Rotate => 1,
        }
    }
}

/// One stored number and what its number box allows.
#[derive(Debug, Clone, PartialEq)]
pub struct Number {
    pub value: f64,
    pub range: RangeInclusive<f64>,
}

impl Number {
    /// The value after a drag by `delta`. A drag back to the start gives the start exactly.
    fn moved(&self, delta: f64, decimals: usize) -> f64 {
        let scale = 10f64.powi(decimals as i32);
        if (delta * scale).round() == 0.0 {
            return self.value;
        }
        let rounded = ((self.value + delta) * scale).round() / scale;
        // Adding zero turns `-0.0` into `0.0`.
        rounded.clamp(*self.range.start(), *self.range.end()) + 0.0
    }
}

/// An arrow or a ring.
#[derive(Debug, Clone)]
pub struct Handle {
    /// The way the number grows: along it for an arrow, about it by the right-hand rule for a ring.
    pub axis: Vec3,
    pub label: &'static str,
    pub number: Number,
}

/// What the open field lets the handles change.
#[derive(Debug, Clone)]
pub struct Field {
    /// Where the numbers of `moves` are measured from.
    pub base: Vec3,
    pub moves: [Handle; 3],
    pub turns: Vec<Handle>,
    pub scale: Option<Number>,
}

/// Which number of a field, by its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Move(usize),
    Turn(usize),
    Scale,
}

impl Part {
    fn mode(self) -> Mode {
        match self {
            Self::Move(_) => Mode::Move,
            Self::Turn(_) => Mode::Rotate,
            Self::Scale => Mode::Scale,
        }
    }

    fn color(self) -> Color32 {
        match self {
            Self::Move(i) | Self::Turn(i) => AXIS_COLORS[i],
            Self::Scale => SQUARE_COLOR,
        }
    }
}

/// One frame of a drag. When `finished` is true the drag is over, and one undo step can be
/// recorded for all of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edit {
    pub part: Part,
    pub value: f64,
    pub finished: bool,
}

impl Field {
    pub fn origin(&self) -> Vec3 {
        let along = |h: &Handle| h.axis * h.number.value as f32;
        self.base + self.moves.iter().map(along).sum::<Vec3>()
    }

    pub fn modes(&self) -> impl Iterator<Item = Mode> {
        Mode::ALL.into_iter().filter(|mode| match mode {
            Mode::Move => true,
            Mode::Rotate => !self.turns.is_empty(),
            Mode::Scale => self.scale.is_some(),
        })
    }

    pub fn number(&self, part: Part) -> Option<&Number> {
        match part {
            Part::Move(i) => self.moves.get(i).map(|h| &h.number),
            Part::Turn(i) => self.turns.get(i).map(|h| &h.number),
            Part::Scale => self.scale.as_ref(),
        }
    }

    /// This field as `edit` leaves it.
    pub fn with(&self, edit: Edit) -> Self {
        let mut field = self.clone();
        let number = match edit.part {
            Part::Move(i) => field.moves.get_mut(i).map(|h| &mut h.number),
            Part::Turn(i) => field.turns.get_mut(i).map(|h| &mut h.number),
            Part::Scale => field.scale.as_mut(),
        };
        if let Some(number) = number {
            number.value = edit.value;
        }
        field
    }

    /// The value of `part` as its number box writes it.
    fn words(&self, part: Part) -> Option<String> {
        let value = self.number(part)?.value;
        let decimals = part.mode().decimals();
        Some(match part {
            Part::Move(i) => format!("{} {value:.decimals$}", self.moves[i].label),
            Part::Turn(i) => format!("{} {value:.decimals$}°", self.turns[i].label),
            Part::Scale => format!("{value:.decimals$}×"),
        })
    }
}

/// The camera and where on screen it draws.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub view_proj: Mat4,
    /// The camera's rotation.
    pub turn: Quat,
    pub rect: Rect,
}

impl View {
    /// A world point in egui's screen coordinates, if it is in front of the camera.
    pub fn project(&self, point: Vec3) -> Option<Pos2> {
        let clip = self.view_proj * point.extend(1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if !ndc.is_finite() {
            return None;
        }
        Some(pos2(
            self.rect.left() + (ndc.x * 0.5 + 0.5) * self.rect.width(),
            self.rect.top() + (0.5 - ndc.y * 0.5) * self.rect.height(),
        ))
    }

    /// The world ray through a screen position.
    fn ray(&self, pos: Pos2) -> Option<(Vec3, Vec3)> {
        let inv = self.view_proj.inverse();
        let x = ((pos.x - self.rect.left()) / self.rect.width()) * 2.0 - 1.0;
        let y = 1.0 - ((pos.y - self.rect.top()) / self.rect.height()) * 2.0;
        let near = inv * Vec4::new(x, y, 0.0, 1.0);
        let far = inv * Vec4::new(x, y, 1.0, 1.0);
        if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
            return None;
        }
        let near = near.truncate() / near.w;
        let far = far.truncate() / far.w;
        let dir = (far - near).normalize_or_zero();
        (dir.length_squared() > 0.5).then_some((near, dir))
    }

    /// The world length that is `HANDLE_PX` long on screen at `point`.
    fn reach(&self, point: Vec3) -> Option<f32> {
        let side = self.project(point + self.turn * Vec3::X)?;
        let pixels_per_metre = self.project(point)?.distance(side);
        (pixels_per_metre.is_finite() && pixels_per_metre >= 1e-4)
            .then_some(HANDLE_PX / pixels_per_metre)
    }
}

/// The plane through an arrow that faces the camera.
fn drag_plane(ray_dir: Vec3, axis: Vec3) -> Option<Vec3> {
    let normal = ray_dir - axis * ray_dir.dot(axis);
    let length = normal.length();
    (length > 0.08).then(|| normal / length)
}

fn plane_hit(origin: Vec3, dir: Vec3, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let denom = dir.dot(normal);
    (denom.abs() > 1e-5).then(|| origin + dir * ((point - origin).dot(normal) / denom))
}

fn distance_to_segment(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= 1e-6 {
        return point.distance(a);
    }
    let t = ((point - a).dot(ab) / len2).clamp(0.0, 1.0);
    point.distance(a + ab * t)
}

/// Two directions across `axis`, the second a quarter turn on from the first.
fn across(axis: Vec3) -> (Vec3, Vec3) {
    let first = axis.any_orthonormal_vector();
    (first, axis.cross(first))
}

/// The pointer's angle on the ring about `axis`, growing the way the ring's number does. It is
/// read off the ellipse on screen, so it has a value wherever the pointer goes.
fn ring_angle(view: View, at: Vec3, axis: Vec3, pos: Pos2) -> Option<f32> {
    let reach = view.reach(at)?;
    let half = |dir: Vec3| {
        let (from, to) = (at - dir * reach, at + dir * reach);
        Some((view.project(to)? - view.project(from)?) / 2.0)
    };
    let (first, second) = across(axis);
    let (first, second) = (half(first)?, half(second)?);
    let from_center = pos - view.project(at)?;
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    let area = cross(first, second);
    (area.abs() > 1e-3).then(|| {
        let x = cross(from_center, second) / area;
        let y = cross(first, from_center) / area;
        y.atan2(x)
    })
}

/// The way on screen, and how far in pixels, that one radian carries the part of a ring under
/// `pos`. Only for a ring seen nearly edge-on, where that is close to a line.
fn edge_pull(view: View, at: Vec3, axis: Vec3, pos: Pos2) -> Option<Vec2> {
    // Where the far half is drawn over the near one, the near one is meant.
    const FAR_PX: f32 = 4.0;
    let reach = view.reach(at)?;
    let (_, ahead) = view.ray(view.project(at)?)?;
    let near = (axis * ahead.dot(axis) - ahead).normalize_or_zero();
    let along = axis.cross(near);
    let pull = view.project(at + along * reach)? - view.project(at)?;
    let points = ring_points(view, at, axis)?;
    let distance = |near_half: bool| {
        points
            .iter()
            .filter(|(dir, _)| (dir.dot(near) >= 0.0) == near_half)
            .map(|(_, p)| p.distance(pos))
            .fold(f32::INFINITY, f32::min)
    };
    let far = distance(false) + FAR_PX < distance(true);
    (pull.length_sq() > 1.0).then_some(if far { -pull } else { pull })
}

/// Points around a ring: the direction from its middle, and where that is on screen.
fn ring_points(view: View, at: Vec3, axis: Vec3) -> Option<Vec<(Vec3, Pos2)>> {
    let reach = view.reach(at)?;
    let (first, second) = across(axis);
    (0..=RING_POINTS)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / RING_POINTS as f32;
            let dir = first * angle.cos() + second * angle.sin();
            Some((dir, view.project(at + dir * reach)?))
        })
        .collect()
}

/// How a drag turns the pointer into a change of its number.
enum Grip {
    Arrow {
        start: Vec3,
        axis: Vec3,
        /// Of the plane through the arrow that faced the camera when the drag began.
        normal: Vec3,
        /// Where along the arrow the pointer met that plane then.
        start_s: f32,
    },
    Ring {
        at: Vec3,
        axis: Vec3,
        /// The pointer's angle in the frame before, in radians.
        last: f32,
        turned: f32,
    },
    /// See `edge_pull`.
    EdgeOnRing {
        pull: Vec2,
    },
    Square,
}

struct Drag {
    part: Part,
    grip: Grip,
    pressed: Pos2,
    start: Number,
    value: f64,
}

impl Drag {
    fn begin(view: View, field: &Field, part: Part, pos: Pos2) -> Option<Self> {
        let at = field.origin();
        let grip = match part {
            Part::Move(i) => {
                let axis = field.moves.get(i)?.axis;
                let (origin, dir) = view.ray(pos)?;
                let normal = drag_plane(dir, axis)?;
                let hit = plane_hit(origin, dir, at, normal)?;
                Grip::Arrow {
                    start: at,
                    axis,
                    normal,
                    start_s: (hit - at).dot(axis),
                }
            }
            Part::Turn(i) => {
                let axis = field.turns.get(i)?.axis;
                let (_, ahead) = view.ray(view.project(at)?)?;
                if ahead.dot(axis).abs() < EDGE_ON {
                    let pull = edge_pull(view, at, axis, pos)?;
                    Grip::EdgeOnRing { pull }
                } else {
                    Grip::Ring {
                        at,
                        axis,
                        last: ring_angle(view, at, axis, pos)?,
                        turned: 0.0,
                    }
                }
            }
            Part::Scale => Grip::Square,
        };
        let start = field.number(part)?.clone();
        Some(Self {
            part,
            grip,
            pressed: pos,
            value: start.value,
            start,
        })
    }

    fn follow(&mut self, view: View, pos: Pos2) {
        let delta = match &mut self.grip {
            Grip::Arrow {
                start,
                axis,
                normal,
                start_s,
            } => {
                let hit = view
                    .ray(pos)
                    .and_then(|(origin, dir)| plane_hit(origin, dir, *start, *normal));
                let Some(hit) = hit else { return };
                f64::from((hit - *start).dot(*axis) - *start_s)
            }
            Grip::Ring {
                at,
                axis,
                last,
                turned,
            } => {
                use std::f32::consts::{PI, TAU};
                let Some(angle) = ring_angle(view, *at, *axis, pos) else {
                    return;
                };
                // The short way round, so that a drag can pass a whole turn.
                *turned += (angle - *last + PI).rem_euclid(TAU) - PI;
                *last = angle;
                f64::from(turned.to_degrees())
            }
            Grip::EdgeOnRing { pull } => {
                let radians = (pos - self.pressed).dot(*pull) / pull.length_sq();
                f64::from(radians.to_degrees())
            }
            Grip::Square => {
                // From a size the range allows, as a multiple of zero never grows.
                let (min, max) = (*self.start.range.start(), *self.start.range.end());
                let from = self.start.value.clamp(min, max);
                let more = (pos - self.pressed).dot(SQUARE_AT) / SQUARE_AT.length_sq();
                if more == 0.0 {
                    0.0
                } else {
                    from * f64::from((1.0 + more).max(0.0)) - self.start.value
                }
            }
        };
        self.value = self.start.moved(delta, self.part.mode().decimals());
    }

    /// How far out the square is, over where it rests.
    fn stretch(&self) -> f32 {
        let start = self.start.value;
        if start > 0.0 {
            (self.value / start) as f32
        } else {
            1.0
        }
    }
}

/// The active tool and the drag in progress.
#[derive(Default)]
pub struct Gizmo {
    mode: Mode,
    drag: Option<Drag>,
}

impl Gizmo {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Drops an unfinished drag, as when the tool closes.
    pub fn cancel(&mut self) {
        self.drag = None;
    }

    /// Follows the tool keys when `keys` is true, and leaves a tool that `field` lacks.
    pub fn choose(&mut self, ctx: &egui::Context, field: &Field, keys: bool) {
        if keys && self.drag.is_none() {
            let pressed = ctx.input(|i| {
                i.events.iter().rev().find_map(|event| match event {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers: m,
                        ..
                    } if !(m.ctrl || m.alt || m.command || m.mac_cmd) => {
                        field.modes().find(|mode| mode.key() == *key)
                    }
                    _ => None,
                })
            });
            self.mode = pressed.unwrap_or(self.mode);
        }
        if !field.modes().any(|mode| mode == self.mode) {
            self.mode = Mode::Move;
        }
    }

    /// The lines on screen of each handle of the active tool.
    fn handles(&self, view: View, field: &Field) -> Vec<(Part, Vec<Pos2>)> {
        let at = field.origin();
        let (Some(middle), Some(reach)) = (view.project(at), view.reach(at)) else {
            return Vec::new();
        };
        match self.mode {
            Mode::Move => {
                let tip = |h: &Handle| view.project(at + h.axis * reach).unwrap_or(middle);
                let moves = field.moves.iter().enumerate();
                moves
                    .map(|(i, h)| (Part::Move(i), vec![middle, tip(h)]))
                    .collect()
            }
            Mode::Rotate => {
                let turns = field.turns.iter().enumerate();
                turns
                    .filter_map(|(i, h)| {
                        let points = ring_points(view, at, h.axis)?;
                        Some((Part::Turn(i), points.into_iter().map(|(_, p)| p).collect()))
                    })
                    .collect()
            }
            Mode::Scale => {
                let stretch = self.drag.as_ref().map_or(1.0, Drag::stretch);
                vec![(Part::Scale, vec![middle, middle + SQUARE_AT * stretch])]
            }
        }
    }

    /// The handle under `pos`.
    pub fn hit(&self, view: View, field: &Field, pos: Pos2) -> Option<Part> {
        self.handles(view, field)
            .into_iter()
            .map(|(part, line)| {
                let segments = line.windows(2);
                let distance = segments.map(|s| distance_to_segment(pos, s[0], s[1]));
                (part, distance.fold(f32::INFINITY, f32::min))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, distance)| *distance <= GRAB_PX)
            .map(|(part, _)| part)
    }

    /// Starts a drag if there is a handle under `pos`.
    pub fn press(&mut self, view: View, field: &Field, pos: Pos2) {
        self.drag = self
            .hit(view, field, pos)
            .and_then(|part| Drag::begin(view, field, part, pos));
    }

    /// Moves the drag in progress to `pos`, and ends it when `finished`.
    pub fn follow(&mut self, view: View, pos: Option<Pos2>, finished: bool) -> Option<Edit> {
        let drag = self.drag.as_mut()?;
        if let Some(pos) = pos {
            drag.follow(view, pos);
        }
        let edit = Edit {
            part: drag.part,
            value: drag.value,
            finished,
        };
        if finished {
            self.drag = None;
        }
        Some(edit)
    }

    /// The buttons that switch tools, in the view's corner. None for a field with one tool.
    pub fn buttons(&mut self, ui: &mut egui::Ui, view: Rect, field: &Field) {
        let modes: Vec<Mode> = field.modes().collect();
        if modes.len() < 2 {
            return;
        }
        let pal = Palette::of(ui);
        let corner = egui::UiBuilder::new().max_rect(view.shrink(8.0));
        let mut corner = ui.new_child(corner);
        egui::Frame::new()
            .fill(pal.panel)
            .stroke(Stroke::new(1.0, pal.line))
            .corner_radius(CornerRadius::same(3))
            .show(&mut corner, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.horizontal_wrapped(|ui| {
                    for mode in modes {
                        let key = mode.key().name();
                        let button = egui::Button::selectable(self.mode == mode, mode.name())
                            .shortcut_text(key);
                        let help = format!("{} ({key})\n{}", mode.name(), mode.usage());
                        if ui.add(button).on_hover_text(help).clicked() {
                            self.mode = mode;
                        }
                    }
                });
            });
    }

    pub fn draw(&self, painter: &Painter, view: View, field: &Field, hovered: Option<Part>) {
        let held = self.drag.as_ref().map(|d| d.part);
        let Some(middle) = view.project(field.origin()) else {
            return;
        };
        for (part, line) in self.handles(view, field) {
            let lit_up = held.or(hovered) == Some(part);
            let color = if lit_up {
                lit(part.color())
            } else if held.is_some() {
                part.color().gamma_multiply(0.35)
            } else {
                part.color()
            };
            let stroke = Stroke::new(if lit_up { 4.0 } else { 2.6 }, color);
            match (part, line.as_slice()) {
                (Part::Move(_), &[from, tip]) => draw_arrow(painter, from, tip, stroke),
                (Part::Scale, &[from, end]) => {
                    painter.line_segment([from, end], stroke);
                    let square = Rect::from_center_size(end, Vec2::splat(12.0));
                    painter.rect_filled(square, 0.0, color);
                }
                _ => {
                    painter.add(Shape::line(line, stroke));
                }
            }
        }
        painter.circle_filled(middle, 4.2, Color32::WHITE);
        painter.circle_stroke(
            middle,
            4.2,
            Stroke::new(1.4, Color32::from_black_alpha(190)),
        );
    }

    /// The value being dragged, beside the handles.
    pub fn draw_value(&self, ui: &egui::Ui, view: View, field: &Field) {
        let words = self.drag.as_ref().and_then(|d| field.words(d.part));
        let (Some(words), Some(middle)) = (words, view.project(field.origin())) else {
            return;
        };
        let pal = Palette::of(ui);
        let galley = ui
            .painter()
            .layout_no_wrap(words, FontId::proportional(12.0), pal.text);
        let size = galley.size() + vec2(14.0, 6.0);
        let inside = Rect::from_min_max(view.rect.min, (view.rect.max - size).max(view.rect.min));
        let corner = inside.clamp(middle + vec2(76.0, 26.0));
        let panel = Rect::from_min_size(corner, size);
        let line = Stroke::new(1.0, pal.line);
        ui.painter()
            .rect(panel, 3.0, pal.panel, line, StrokeKind::Inside);
        let at = Align2::CENTER_CENTER.align_size_within_rect(galley.size(), panel);
        ui.painter().galley(at.min, galley, pal.text);
    }
}

fn lit(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array().map(|c| c.saturating_add(75));
    Color32::from_rgb(r, g, b)
}

fn draw_arrow(painter: &Painter, from: Pos2, tip: Pos2, stroke: Stroke) {
    let delta = tip - from;
    let length = delta.length();
    if length < 0.75 {
        return;
    }
    let dir = delta / length;
    let head = (length * 0.55).clamp(4.0, 11.0);
    let base = tip - dir * head;
    let perp = vec2(-dir.y, dir.x) * (head * 0.42);
    painter.line_segment([from, base], stroke);
    painter.add(Shape::convex_polygon(
        vec![tip, base + perp, base - perp],
        stroke.color,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj, view};
    use ndiv_mod_manager::render::FOV_Y;

    /// The camera at `eye`, looking at the origin.
    pub fn view_from(eye: Vec3) -> View {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let look = view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
        View {
            view_proj: proj::directx::perspective(FOV_Y, rect.aspect_ratio(), 0.1, 100.0) * look,
            turn: Quat::from_mat4(&look).inverse(),
            rect,
        }
    }

    fn number(value: f64, end: f64) -> Number {
        Number {
            value,
            range: -end..=end,
        }
    }

    fn field() -> Field {
        let handle = |axis, label, number| Handle {
            axis,
            label,
            number,
        };
        Field {
            base: Vec3::ZERO,
            moves: [
                handle(Vec3::X, "x", number(0.0, 10.0)),
                handle(Vec3::Y, "y", number(0.0, 10.0)),
                handle(Vec3::Z, "z", number(0.0, 10.0)),
            ],
            turns: vec![
                handle(Vec3::X, "x", number(0.0, 360.0)),
                handle(Vec3::Y, "y", number(0.0, 360.0)),
                handle(Vec3::Z, "z", number(12.34, 360.0)),
            ],
            scale: Some(Number {
                value: 1.0,
                range: 0.1..=5.0,
            }),
        }
    }

    fn gizmo(mode: Mode) -> Gizmo {
        Gizmo { mode, drag: None }
    }

    /// Presses at the first of `path`, passes the others and lets go at the last.
    fn drag(mode: Mode, view: View, field: &Field, path: &[Pos2]) -> Edit {
        let mut gizmo = gizmo(mode);
        gizmo.press(view, field, path[0]);
        for pos in path {
            let edit = gizmo.follow(view, Some(*pos), false).expect("a handle");
            assert!(!edit.finished);
        }
        let edit = gizmo.follow(view, path.last().copied(), true).unwrap();
        assert!(edit.finished && !gizmo.dragging());
        edit
    }

    /// Points on screen around `middle`, from one angle to another, counterclockwise.
    fn arc(middle: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
        (0..=40)
            .map(|i| (from + (to - from) * i as f32 / 40.0).to_radians())
            .map(|a| middle + vec2(a.cos(), -a.sin()) * radius)
            .collect()
    }

    const MIDDLE: Pos2 = pos2(400.0, 300.0);

    #[test]
    fn a_point_projects_through_the_camera_and_back_to_its_ray() {
        let view = view_from(Vec3::Z * 10.0);
        let center = view.project(Vec3::ZERO).unwrap();
        assert!(center.distance(MIDDLE) < 0.01, "{center:?}");
        let right = view.project(Vec3::X).unwrap();
        assert!(right.x > center.x && (right.y - center.y).abs() < 0.01);
        assert_eq!(view.project(Vec3::new(0.0, 0.0, 20.0)), None);
        let (origin, dir) = view.ray(center).unwrap();
        assert!(dir.z < -0.9, "{dir:?}");
        let hit = plane_hit(origin, dir, Vec3::ZERO, Vec3::Z).unwrap();
        assert!(hit.length() < 1e-3, "{hit:?}");
    }

    #[test]
    fn an_arrow_follows_the_pointer_within_its_range() {
        let view = view_from(Vec3::Z * 10.0);
        let field = field();
        let from = MIDDLE + vec2(40.0, 0.0);
        let metre = view.project(Vec3::X).unwrap() - MIDDLE;
        let edit = drag(
            Mode::Move,
            view,
            &field,
            &[from, from + metre * 2.0 + vec2(0.0, 30.0)],
        );
        assert_eq!(edit.part, Part::Move(0));
        assert!((edit.value - 2.0).abs() < 0.02, "{edit:?}");
        assert!((field.with(edit).origin() - Vec3::X * 2.0).length() < 0.02);
        let edit = drag(Mode::Move, view, &field, &[from, from + metre * 20.0]);
        assert_eq!(edit.value, 10.0);
        // An axis pointing straight at the camera has no usable drag plane.
        assert_eq!(drag_plane(Vec3::X, Vec3::X), None);
    }

    #[test]
    fn handles_stay_screen_sized_and_the_nearest_is_picked() {
        for distance in [10.0, 30.0] {
            let (view, field) = (view_from(Vec3::Z * distance), field());
            let hit = |mode, x, y| gizmo(mode).hit(view, &field, pos2(x, y));
            assert_eq!(hit(Mode::Move, 450.0, 301.0), Some(Part::Move(0)));
            assert_eq!(hit(Mode::Move, 401.0, 250.0), Some(Part::Move(1)));
            assert_eq!(hit(Mode::Move, 700.0, 100.0), None);
            assert_eq!(hit(Mode::Rotate, 446.0, 254.0), Some(Part::Turn(2)));
            // The other two are seen edge-on, as a cross.
            assert_eq!(hit(Mode::Rotate, 401.0, 270.0), Some(Part::Turn(0)));
            assert_eq!(hit(Mode::Rotate, 430.0, 301.0), Some(Part::Turn(1)));
            assert_eq!(hit(Mode::Scale, 446.0, 254.0), Some(Part::Scale));
        }
    }

    #[test]
    fn a_ring_turns_with_the_pointer_and_past_half_a_turn() {
        let field = field();
        // About +Z, seen from the front and from behind.
        for (eye, sign) in [(10.0, 1.0), (-10.0, -1.0)] {
            let view = view_from(Vec3::Z * eye);
            let path = arc(MIDDLE, 64.0, 45.0, 75.0);
            let edit = drag(Mode::Rotate, view, &field, &path);
            assert_eq!(edit.part, Part::Turn(2));
            let by = edit.value - 12.34;
            assert!((by - 30.0 * sign).abs() < 0.2, "{edit:?}");
            let path = arc(MIDDLE, 64.0, 45.0, 315.0);
            let by = drag(Mode::Rotate, view, &field, &path).value - 12.34;
            assert!((by - 270.0 * sign).abs() < 0.2, "{by}");
        }
    }

    #[test]
    fn a_ring_seen_at_an_angle_follows_the_same_world_turn() {
        let field = field();
        let view = view_from(Vec3::new(6.0, 5.0, 8.0));
        let reach = view.reach(Vec3::ZERO).unwrap();
        for (i, handle) in field.turns.iter().enumerate() {
            let (first, second) = across(handle.axis);
            let path: Vec<Pos2> = (0..=20)
                .map(|step| (20.0 + 2.0 * step as f32).to_radians())
                .map(|a| (first * a.cos() + second * a.sin()) * reach)
                .map(|point| view.project(point).unwrap())
                .collect();
            let mut gizmo = gizmo(Mode::Rotate);
            gizmo.drag = Drag::begin(view, &field, Part::Turn(i), path[0]);
            for pos in &path {
                gizmo.follow(view, Some(*pos), false);
            }
            let edit = gizmo.follow(view, None, true).unwrap();
            let by = edit.value - handle.number.value;
            assert!((by - 40.0).abs() < 1.5, "{i}: {by}");
        }
    }

    #[test]
    fn a_ring_seen_edge_on_follows_the_pointer_without_a_jump() {
        // About +Y, level with the camera: its near half goes right as the number grows.
        for height in [0.0, 0.3, -0.3] {
            let view = view_from(Vec3::new(0.0, height, 10.0));
            let near = view
                .project(Vec3::Z * view.reach(Vec3::ZERO).unwrap())
                .unwrap();
            let mut gizmo = gizmo(Mode::Rotate);
            gizmo.drag = Drag::begin(view, &field(), Part::Turn(1), near);
            let mut last = 0.0;
            for x in 0..=64 {
                let wobble = if x % 2 == 0 { 3.0 } else { -3.0 };
                let pos = near + vec2(x as f32, wobble);
                let value = gizmo.follow(view, Some(pos), false).unwrap().value;
                assert!((value - last).abs() < 2.0, "{height}: {last} to {value}");
                last = value;
            }
            assert!((last - 57.3).abs() < 3.0, "{height}: {last}");
        }
    }

    #[test]
    fn the_square_scales_evenly_within_its_range() {
        let (view, field) = (view_from(Vec3::Z * 10.0), field());
        let from = MIDDLE + SQUARE_AT;
        let to = |k: f32| drag(Mode::Scale, view, &field, &[from, MIDDLE + SQUARE_AT * k]).value;
        assert_eq!(to(2.0), 2.0);
        assert_eq!(to(0.5), 0.5);
        assert_eq!(to(-3.0), 0.1);
        assert_eq!(to(9.0), 5.0);
        let mut zero = field.clone();
        zero.scale.as_mut().unwrap().value = 0.0;
        let path = [from, MIDDLE + SQUARE_AT * 3.0];
        assert_eq!(drag(Mode::Scale, view, &zero, &path).value, 0.3);
    }

    #[test]
    fn a_click_or_a_drag_back_to_the_start_keeps_the_stored_number() {
        let mut field = field();
        field.moves[0].number.value = 0.126;
        field.scale.as_mut().unwrap().value = 9.0;
        let view = view_from(Vec3::Z * 10.0);
        for (mode, start, stored) in [
            (Mode::Move, vec2(50.0, 0.0), 0.126),
            (Mode::Rotate, SQUARE_AT, 12.34),
            (Mode::Scale, SQUARE_AT, 9.0),
        ] {
            let from = view.project(field.origin()).unwrap() + start;
            for path in [vec![from], vec![from, from + vec2(9.0, 5.0), from]] {
                assert_eq!(drag(mode, view, &field, &path).value, stored, "{mode:?}");
            }
        }
    }

    /// The tool that is active after `key`, which starts at Move.
    fn after_key(field: &Field, key: Key, modifiers: egui::Modifiers, keys: bool) -> Mode {
        let ctx = egui::Context::default();
        let mut gizmo = Gizmo::default();
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| gizmo.choose(ui.ctx(), field, keys));
        output.textures_delta.clear();
        gizmo.mode
    }

    #[test]
    fn keys_pick_only_the_tools_a_field_has() {
        use egui::Modifiers;
        let all = field();
        let mount = Field {
            scale: None,
            ..all.clone()
        };
        let point = Field {
            turns: Vec::new(),
            ..mount.clone()
        };
        for (field, e, r) in [
            (&all, Mode::Rotate, Mode::Scale),
            (&mount, Mode::Rotate, Mode::Move),
            (&point, Mode::Move, Mode::Move),
        ] {
            assert_eq!(after_key(field, Key::E, Modifiers::NONE, true), e);
            assert_eq!(after_key(field, Key::R, Modifiers::NONE, true), r);
        }
        for held in [Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND] {
            assert_eq!(after_key(&all, Key::E, held, true), Mode::Move);
        }
        assert_eq!(after_key(&all, Key::E, Modifiers::NONE, false), Mode::Move);
    }

    #[test]
    fn a_field_without_the_active_tool_goes_back_to_move() {
        let ctx = egui::Context::default();
        let mut gizmo = gizmo(Mode::Scale);
        gizmo.choose(&ctx, &field(), false);
        assert_eq!(gizmo.mode, Mode::Scale);
        let mount = Field {
            scale: None,
            ..field()
        };
        gizmo.choose(&ctx, &mount, false);
        assert_eq!(gizmo.mode, Mode::Move);
    }
}
