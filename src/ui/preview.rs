//! The 3D view of a pilot's model. It loads the file off the UI thread, then draws it with eframe's
//! own wgpu device into a texture that egui shows as an image. It redraws only when the view changes.

use ndiv_mod_manager::text;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::SystemTime;

use eframe::egui::{
    self, Color32, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2, vec2,
};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::camera::rh::{proj, view};
use glam::{Mat4, Quat, Vec3, Vec4};
use ndiv_mod_manager::body::{Body, BodyFiles};
use ndiv_mod_manager::equipment::{Part, Side};
use ndiv_mod_manager::model::{self, Model, Source, Texture};
use ndiv_mod_manager::pylon::{KitFiles, Mounted, Placement};

use super::theme::Palette;

/// egui samples this format as it is, so the shader writes sRGB values itself.
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
pub(super) const FOV_Y: f32 = 0.52;
/// Position, normal, texture coordinate, color.
const VERTEX_FLOATS: usize = 12;

const SHADER: &str = r#"
struct View { view_proj: mat4x4<f32>, light: vec4<f32> };
struct Material { cutoff: vec4<f32> };
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var base: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(1) @binding(2) var<uniform> material: Material;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

@vertex
fn vs(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
      @location(2) uv: vec2<f32>, @location(3) color: vec4<f32>) -> Out {
    return Out(view.view_proj * vec4<f32>(position, 1.0), normal, uv, color);
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let surface = textureSample(base, base_sampler, in.uv) * in.color;
    if surface.a < material.cutoff.x {
        discard;
    }
    // Either face may be the outer one, so light both.
    let lit = 0.45 + 0.6 * abs(dot(normalize(in.normal), view.light.xyz));
    let linear = clamp(surface.rgb * lit, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return vec4<f32>(select(high, low, linear < vec3<f32>(0.0031308)), 1.0);
}
"#;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    yaw: f32,
    pitch: f32,
    /// Times the distance that fits the whole model.
    zoom: f32,
    /// Offset of the point looked at, along the screen's right and up.
    pan: Vec2,
}

impl Camera {
    /// A gun's barrel runs along -Z, so this looks at its side, a little from the front.
    pub const GUN: Self = Self {
        yaw: 1.9,
        pitch: 0.2,
        zoom: 1.0,
        pan: Vec2::ZERO,
    };
    pub const SHIELD: Self = Self {
        yaw: 2.6,
        pitch: 0.1,
        zoom: 1.0,
        pan: Vec2::ZERO,
    };

    /// A machine faces -Z, so this looks at its back, where the exhausts are, a little from the
    /// right.
    pub const BACK: Self = Self {
        yaw: 0.6,
        pitch: 0.15,
        zoom: 0.85,
        pan: Vec2::ZERO,
    };

    /// A machine faces -Z, so this looks at one shoulder, a little from the side, and frames the
    /// upper body.
    pub fn shoulder(side: Side) -> Self {
        let yaw = match side {
            Side::Left => -2.6,
            Side::Right => 2.6,
        };
        Self {
            yaw,
            pitch: 0.2,
            zoom: 0.6,
            pan: vec2(0.0, 4.0),
        }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.05,
            zoom: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

/// One frame of the point tool's drag. The caller writes `point` into the draft; when `finished`
/// is true the drag is over and one undo step can be recorded for the whole gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointEdit {
    pub point: [f64; 3],
    pub finished: bool,
}

/// What a mount on the F-4's body hangs from.
#[derive(Clone, Copy)]
pub enum MountBase {
    Shoulder(Side),
    Part(Part),
}

#[derive(Clone, Copy)]
pub struct BodyMount {
    pub base: MountBase,
    pub offset: [f64; 3],
    pub rot: [f64; 3],
    /// What the arrow along the mount's -Z is called.
    pub arrow: &'static str,
}

/// Where the drag arrows go: `point`, measured from `base`.
#[derive(Clone, Copy)]
struct Handle {
    point: [f64; 3],
    base: Vec3,
}

impl Handle {
    /// A point of the model's own frame.
    fn own(point: [f64; 3]) -> Self {
        Self {
            point,
            base: Vec3::ZERO,
        }
    }

    fn world(self) -> [f64; 3] {
        std::array::from_fn(|i| self.point[i] + f64::from(self.base[i]))
    }
}

/// An arrow from the drag arrows that shows which way shots fly.
#[derive(Clone, Copy)]
struct Arrow {
    direction: Vec3,
    label: &'static str,
}

struct GizmoDrag {
    axis: usize,
    base: Vec3,
    start: [f64; 3],
    /// Plane through the axis that faces the camera when the drag starts.
    normal: Vec3,
    /// Where the pointer ray met that plane along the axis at the start.
    start_s: f32,
    /// The point at the latest drag frame, already rounded to the file's precision.
    current: [f64; 3],
}

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// Pixels the axis arrows reach from the point.
const HANDLE_PX: f32 = 64.0;
/// How close the pointer must be to an axis to grab it.
const GRAB_PX: f32 = 9.0;
const AXIS_COLORS: [Color32; 3] = [
    Color32::from_rgb(235, 76, 76),
    Color32::from_rgb(86, 200, 104),
    Color32::from_rgb(84, 142, 245),
];
/// The arrow showing where shots fly.
const FIRE_COLOR: Color32 = Color32::from_rgb(255, 178, 66);
const FIRE_PX: f32 = 128.0;

struct Gizmo {
    origin: Pos2,
    tips: [Pos2; 3],
}

/// What the view is asked to show.
#[derive(Clone, PartialEq)]
pub enum Content {
    Model(Source),
    /// A gun on the back pylon.
    Mounted(Source, KitFiles),
    /// The F-4's body.
    Body(BodyFiles),
    /// A model in plain grey, to place things against.
    Reference(Source),
}

fn grey(mut model: Model) -> Model {
    model.textures.clear();
    for part in &mut model.parts {
        part.texture = None;
        part.cutoff = 0.0;
    }
    for vertex in &mut model.vertices {
        vertex.color = [0.35, 0.35, 0.35, 1.0];
    }
    model
}

impl Content {
    /// The file whose writing time says the view is out of date.
    fn file(&self) -> &std::path::Path {
        match self {
            Self::Model(source) | Self::Mounted(source, _) | Self::Reference(source) => {
                source.file()
            }
            Self::Body(files) => &files.torso,
        }
    }

    fn load(&self) -> Result<Loaded, String> {
        match self {
            Self::Model(source) => model::load(source).map(Loaded::Model),
            Self::Mounted(gun, kit) => Mounted::load(gun, kit).map(Loaded::Mounted),
            Self::Body(files) => Body::load(files).map(Loaded::Body),
            Self::Reference(source) => model::load(source).map(grey).map(Loaded::Model),
        }
    }
}

enum Loaded {
    Model(Model),
    Mounted(Mounted),
    Body(Body),
}

enum State {
    Empty,
    Loading(Receiver<Result<Loaded, String>>),
    Ready(Box<Scene>),
    Failed(String),
}

struct Scene {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// First index, count, texture and material.
    parts: Vec<(u32, u32, wgpu::BindGroup)>,
    center: Vec3,
    half: Vec3,
    /// Set for a gun on the pylon, whose vertices are written again when it moves.
    mounted: Option<Mounted>,
    /// Set for a machine's body.
    body: Option<Body>,
}

pub(super) struct Pipeline {
    pub(super) pipeline: wgpu::RenderPipeline,
    pub(super) view: wgpu::Buffer,
    pub(super) view_group: wgpu::BindGroup,
    pub(super) material_layout: wgpu::BindGroupLayout,
    pub(super) sampler: wgpu::Sampler,
}

struct Target {
    size: [u32; 2],
    color: wgpu::TextureView,
    resolved: wgpu::TextureView,
    depth: wgpu::TextureView,
    id: egui::TextureId,
}

pub struct Preview {
    /// Set once the window exists; `None` leaves the view blank.
    pub render_state: Option<RenderState>,
    /// The model on show and when its file was written, so a rebuilt model loads again.
    file: Option<(Content, Option<SystemTime>)>,
    state: State,
    camera: Camera,
    /// Where a reset puts the camera.
    home: Camera,
    pipeline: Option<Pipeline>,
    target: Option<Target>,
    /// What the target holds; `None` when it must be drawn again.
    drawn: Option<Camera>,
    /// The axis arrow the point tool is dragging, while the primary button is held.
    gizmo_drag: Option<GizmoDrag>,
}

impl Default for Preview {
    fn default() -> Self {
        Self {
            render_state: None,
            file: None,
            state: State::Empty,
            camera: Camera::default(),
            home: Camera::default(),
            pipeline: None,
            target: None,
            drawn: None,
            gizmo_drag: None,
        }
    }
}

impl Preview {
    pub fn reset_camera(&mut self) {
        self.camera = self.home;
    }

    pub fn set_home(&mut self, home: Camera) {
        self.home = home;
        self.camera = home;
    }

    /// Drops an unfinished point drag, as when the tool closes.
    pub fn cancel_point_drag(&mut self) {
        self.gizmo_drag = None;
    }

    /// Starts loading `file` unless it is already the one on show.
    pub fn sync(&mut self, file: Option<Source>, ctx: &egui::Context) {
        self.sync_content(file.map(Content::Model), ctx);
    }

    pub fn sync_content(&mut self, file: Option<Content>, ctx: &egui::Context) {
        let file = file.map(|f| {
            let written = std::fs::metadata(f.file()).and_then(|m| m.modified()).ok();
            (f, written)
        });
        if file == self.file {
            return;
        }
        self.file = file;
        self.drawn = None;
        self.gizmo_drag = None;
        let Some((content, _)) = self.file.clone() else {
            self.state = State::Empty;
            return;
        };
        // Replacing the receiver drops the result of any load still running.
        let (tx, rx) = channel();
        self.state = State::Loading(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(content.load());
            ctx.request_repaint();
        });
    }

    fn receive(&mut self) {
        let State::Loading(rx) = &self.state else {
            return;
        };
        let loaded = match rx.try_recv() {
            Ok(loaded) => loaded,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(text::model_unreadable().into()),
        };
        let Some(rs) = self.render_state.clone() else {
            return;
        };
        let pipeline = self
            .pipeline
            .get_or_insert_with(|| Pipeline::new(&rs.device));
        let scene = loaded.and_then(|loaded| match loaded {
            Loaded::Model(model) => Scene::new(&rs, pipeline, &model),
            Loaded::Mounted(mounted) => {
                let mut scene = Scene::new(&rs, pipeline, mounted.model())?;
                scene.mounted = Some(mounted);
                Ok(scene)
            }
            Loaded::Body(body) => {
                let mut scene = Scene::new(&rs, pipeline, &body.model)?;
                scene.body = Some(body);
                Ok(scene)
            }
        });
        self.state = match scene {
            Ok(scene) => State::Ready(Box::new(scene)),
            Err(e) => State::Failed(e),
        };
        self.drawn = None;
    }

    /// Fills `size` with the view and handles the camera: drag to rotate, scroll to zoom,
    /// right-drag to pan, double-click to reset.
    pub fn show(&mut self, ui: &mut egui::Ui, size: Vec2, missing: &str) {
        let _ = self.show_impl(ui, size, missing, None, None);
    }

    /// The same view with an optional editable point: its RGB axis arrows can be dragged to
    /// move the point, while dragging elsewhere still turns the camera. Each frame of a drag
    /// returns the new point; `finished` marks the release. An orange arrow from the point shows
    /// the alternate fire's firing direction, out of the barrel along -Z.
    pub fn show_point_tool(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        point: Option<[f64; 3]>,
    ) -> Option<PointEdit> {
        if point.is_none() {
            self.gizmo_drag = None;
        }
        let arrow = Arrow {
            direction: Vec3::NEG_Z,
            label: text::alternate_fire(),
        };
        self.show_impl(ui, size, missing, point.map(Handle::own), Some(arrow))
    }

    /// The point tool's view of a gun on the pylon: the arrows sit at the gun's offset and the
    /// gun is drawn where `placement` puts it.
    pub fn show_pylon_tool(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        placement: Placement,
    ) -> Option<PointEdit> {
        self.receive();
        self.place(placement);
        let handle = Handle::own(placement.offset);
        self.show_impl(ui, size, missing, Some(handle), None)
    }

    /// The point tool's view of a mount on the F-4's body: the arrows sit `mount.offset` from its
    /// base, and the points returned are offsets from it too.
    pub fn show_mount_tool(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        mount: BodyMount,
    ) -> Option<PointEdit> {
        self.receive();
        let base = match &self.state {
            State::Ready(scene) => scene.body.as_ref().map(|body| match mount.base {
                MountBase::Shoulder(side) => body.pivot(side),
                MountBase::Part(part) => body.part_origin(part),
            }),
            _ => None,
        };
        let handle = base.map(|base| Handle {
            point: mount.offset,
            base,
        });
        let turn = Placement {
            rot: mount.rot,
            ..Placement::default()
        };
        let arrow = Arrow {
            direction: turn.matrix().transform_vector3(Vec3::NEG_Z),
            label: mount.arrow,
        };
        self.show_impl(ui, size, missing, handle, Some(arrow))
    }

    /// The point tool's view of a jump unit's exhaust: the arrows sit `offset` from the nozzle
    /// `joint`, both in the model's frame, and the orange arrow shows the flame.
    pub fn show_nozzle_tool(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        offset: [f64; 3],
        joint: Vec3,
        direction: Vec3,
    ) -> Option<PointEdit> {
        let handle = Handle {
            point: offset,
            base: joint,
        };
        let arrow = Arrow {
            direction,
            label: text::nozzle_flame(),
        };
        self.show_impl(ui, size, missing, Some(handle), Some(arrow))
    }

    /// Moves the gun of a mounted view. The camera keeps its frame while an arrow is dragged.
    fn place(&mut self, placement: Placement) {
        let (State::Ready(scene), Some(rs)) = (&mut self.state, &self.render_state) else {
            return;
        };
        let Some(mounted) = &mut scene.mounted else {
            return;
        };
        if !mounted.place(placement) {
            return;
        }
        let model = mounted.model();
        rs.queue
            .write_buffer(&scene.vertices, 0, &vertex_data(model));
        if self.gizmo_drag.is_none() {
            (scene.center, scene.half) = frame(model);
        }
        self.drawn = None;
    }

    fn show_impl(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        point: Option<Handle>,
        arrow: Option<Arrow>,
    ) -> Option<PointEdit> {
        let pal = Palette::of(ui);
        self.receive();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, pal.stripe);
        let message = |ui: &egui::Ui, text: String, color: Color32| {
            let galley = ui.painter().layout(
                text,
                egui::FontId::proportional(12.5),
                color,
                rect.width() - 24.0,
            );
            ui.painter()
                .galley(rect.center() - galley.size() / 2.0, galley, color);
        };
        let scene = match &self.state {
            State::Ready(scene) => scene,
            State::Empty => {
                self.gizmo_drag = None;
                message(ui, missing.into(), pal.dim);
                return None;
            }
            State::Loading(_) => {
                message(ui, text::loading().into(), pal.dim);
                return None;
            }
            State::Failed(e) => {
                self.gizmo_drag = None;
                message(ui, text::cant_show_model(e), pal.danger);
                return None;
            }
        };

        let pointer = ui.input(|i| i.pointer.latest_pos());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let any_down = ui.input(|i| i.pointer.any_down());
        let aspect = rect.aspect_ratio();

        // Test the arrows against the camera before this frame's camera input changes it.
        let mut hovered_axis = None;
        let mut grabbed = self.gizmo_drag.is_some();
        if let Some(handle) = point {
            let at = handle.world();
            let (view_proj, turn) = scene.view_proj(aspect, self.camera);
            if let Some(gizmo) = gizmo_at(view_proj, turn, rect, at)
                && self.gizmo_drag.is_none()
            {
                if resp.hovered()
                    && !any_down
                    && let Some(pos) = pointer
                {
                    hovered_axis = hit_axis(pos, &gizmo);
                }
                if pressed
                    && resp.hovered()
                    && let Some(pos) = pointer
                    && let Some(axis) = hit_axis(pos, &gizmo)
                    && let Some((normal, start_s)) = axis_drag_start(view_proj, rect, pos, at, axis)
                {
                    self.gizmo_drag = Some(GizmoDrag {
                        axis,
                        base: handle.base,
                        start: handle.point,
                        normal,
                        start_s,
                        current: handle.point,
                    });
                    grabbed = true;
                }
            }
        }
        let camera_locked = grabbed || self.gizmo_drag.is_some();

        let turn = resp.drag_delta() * 0.01;
        if resp.dragged_by(PointerButton::Primary) && !camera_locked {
            self.camera.yaw -= turn.x;
            self.camera.pitch = (self.camera.pitch + turn.y).clamp(-1.5, 1.5);
        }
        if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
            let per_point = 2.0 * scene.distance(aspect) * self.camera.zoom * (FOV_Y / 2.0).tan()
                / rect.height();
            let moved = resp.drag_delta() * per_point;
            self.camera.pan += vec2(-moved.x, moved.y);
        }
        if resp.hovered() && !camera_locked {
            let scroll = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
            self.camera.zoom = (self.camera.zoom * (-scroll * 0.002).exp()).clamp(0.08, 3.0);
        }
        if resp.double_clicked() && hovered_axis.is_none() {
            self.camera = self.home;
        }

        // Move the grabbed point along its axis. The camera does not move during the drag.
        let mut edit = None;
        if let Some(drag) = &mut self.gizmo_drag {
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos()) {
                let (view_proj, _) = scene.view_proj(aspect, self.camera);
                let start = vec3(drag.start) + drag.base;
                if let Some((origin, dir)) = cursor_ray(view_proj, rect, pos)
                    && let Some(hit) = plane_hit(origin, dir, start, drag.normal)
                {
                    let axes = AXES[drag.axis].to_array();
                    let delta = (hit - start).dot(AXES[drag.axis]) - drag.start_s;
                    for (i, value) in drag.current.iter_mut().enumerate() {
                        *value = round_2(f64::from(axes[i] * delta) + drag.start[i]);
                    }
                }
            }
            edit = Some(PointEdit {
                point: drag.current,
                finished: !primary_down,
            });
        }
        if edit.is_some_and(|e| e.finished) {
            self.gizmo_drag = None;
        }

        let Some(rs) = self.render_state.clone() else {
            return edit;
        };
        let max = rs.device.limits().max_texture_dimension_2d;
        let pixels = rect.size() * ui.pixels_per_point();
        let size = [pixels.x, pixels.y].map(|v| (v.round() as u32).clamp(1, max));
        if self.target.as_ref().is_none_or(|t| t.size != size) {
            let old = self.target.take().map(|t| t.id);
            self.target = Some(Target::new(&rs, size, old));
            self.drawn = None;
        }
        let (Some(target), Some(pipeline)) = (&self.target, &self.pipeline) else {
            return edit;
        };
        if self.drawn != Some(self.camera) {
            scene.draw(&rs, pipeline, target, self.camera);
            self.drawn = Some(self.camera);
        }
        let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(target.id, rect, uv, Color32::WHITE);

        let moved = |handle: Handle| Handle {
            point: edit.map_or(handle.point, |e| e.point),
            ..handle
        };
        if let Some(at) = point.map(|handle| moved(handle).world()) {
            let (view_proj, turn) = scene.view_proj(aspect, self.camera);
            // The firing arrow sits under the handles so the drag arrows stay easy to grab.
            if let Some(arrow) = arrow
                && let Some((origin, tip)) = fire_direction(view_proj, rect, at, arrow.direction)
            {
                draw_fire_direction(ui.painter(), origin, tip, arrow.label);
            }
            if let Some(gizmo) = gizmo_at(view_proj, turn, rect, at) {
                let active = self.gizmo_drag.as_ref().map(|d| d.axis);
                draw_gizmo(ui.painter(), &gizmo, hovered_axis, active);
            }
        }
        let cursor = if self.gizmo_drag.is_some() {
            egui::CursorIcon::Grabbing
        } else if hovered_axis.is_some() {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Grab
        };
        resp.on_hover_cursor(cursor);
        edit
    }
}

impl Pipeline {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("preview view"),
            entries: &[uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("preview material"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("preview"),
            bind_group_layouts: &[Some(&view_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("preview"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (VERTEX_FLOATS * 4) as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(COLOR.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("preview view"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preview view"),
            layout: &view_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("preview"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            view,
            view_group,
            material_layout,
            sampler,
        }
    }
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}

fn vertex_data(model: &Model) -> Vec<u8> {
    floats(model.vertices.iter().flat_map(|v| {
        v.position
            .into_iter()
            .chain(v.normal)
            .chain(v.uv)
            .chain(v.color)
    }))
}

/// The middle of the model and half its size, which the camera frames.
fn frame(model: &Model) -> (Vec3, Vec3) {
    let (min, max) = (Vec3::from(model.min), Vec3::from(model.max));
    (
        (min + max) / 2.0,
        ((max - min) / 2.0).max(Vec3::splat(1e-3)),
    )
}

/// Each level half the one before, so a large texture does not shimmer when drawn small.
fn mips(texture: &Texture) -> Vec<Texture> {
    let mut levels = vec![texture.clone()];
    while let Some(last) = levels.last()
        && (last.width > 1 || last.height > 1)
    {
        let (w, h) = ((last.width / 2).max(1), (last.height / 2).max(1));
        let at = |x: u32, y: u32, c: usize| {
            let (x, y) = (x.min(last.width - 1), y.min(last.height - 1));
            u32::from(last.rgba[(y * last.width + x) as usize * 4 + c])
        };
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let sum = at(2 * x, 2 * y, c)
                        + at(2 * x + 1, 2 * y, c)
                        + at(2 * x, 2 * y + 1, c)
                        + at(2 * x + 1, 2 * y + 1, c);
                    rgba.push(((sum + 2) / 4) as u8);
                }
            }
        }
        levels.push(Texture {
            width: w,
            height: h,
            rgba,
        });
    }
    levels
}

fn upload(rs: &RenderState, texture: &Texture) -> wgpu::TextureView {
    let levels = mips(texture);
    let data: Vec<u8> = levels.iter().flat_map(|l| l.rgba.iter().copied()).collect();
    rs.device
        .create_texture_with_data(
            &rs.queue,
            &wgpu::TextureDescriptor {
                label: Some("preview base color"),
                size: wgpu::Extent3d {
                    width: texture.width,
                    height: texture.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &data,
        )
        .create_view(&Default::default())
}

impl Scene {
    fn new(rs: &RenderState, pipeline: &Pipeline, model: &Model) -> Result<Self, String> {
        let limits = rs.device.limits();
        let vertex_bytes = (model.vertices.len() * VERTEX_FLOATS * 4) as u64;
        let index_bytes = (model.indices.len() * 4) as u64;
        if vertex_bytes.max(index_bytes) > limits.max_buffer_size {
            return Err(text::model_too_large().into());
        }
        let buffer = |contents: &[u8], usage| {
            rs.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("preview"),
                    contents,
                    usage,
                })
        };
        let vertices = vertex_data(model);
        let indices: Vec<u8> = model.indices.iter().flat_map(|i| i.to_le_bytes()).collect();

        let white = upload(
            rs,
            &Texture {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            },
        );
        // A texture the device can't hold is left white rather than failing the model.
        let textures: Vec<_> = model
            .textures
            .iter()
            .map(|t| {
                let fits = t.width.max(t.height) <= limits.max_texture_dimension_2d;
                (fits && !t.rgba.is_empty()).then(|| upload(rs, t))
            })
            .collect();
        let parts = model
            .parts
            .iter()
            .map(|part| {
                let base = part
                    .texture
                    .and_then(|i| textures.get(i)?.as_ref())
                    .unwrap_or(&white);
                let material = buffer(
                    &floats([part.cutoff, 0.0, 0.0, 0.0]),
                    wgpu::BufferUsages::UNIFORM,
                );
                let group = rs.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("preview material"),
                    layout: &pipeline.material_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(base),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&pipeline.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: material.as_entire_binding(),
                        },
                    ],
                });
                (part.first, part.count, group)
            })
            .collect();

        let (center, half) = frame(model);
        Ok(Self {
            vertices: buffer(
                &vertices,
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            ),
            indices: buffer(&indices, wgpu::BufferUsages::INDEX),
            parts,
            center,
            half,
            mounted: None,
            body: None,
        })
    }

    /// How far back the camera stands to fit the whole model, from any side.
    fn distance(&self, aspect: f32) -> f32 {
        let across = self.half.x.max(self.half.z);
        let tan = (FOV_Y / 2.0).tan();
        (self.half.y / tan).max(across / (tan * aspect)) * 1.08 + across
    }

    /// The camera matrix and world rotation for the preview's fixed perspective.
    fn view_proj(&self, aspect: f32, camera: Camera) -> (Mat4, Quat) {
        let distance = self.distance(aspect) * camera.zoom;
        let turn = Quat::from_rotation_y(camera.yaw) * Quat::from_rotation_x(-camera.pitch);
        let look_at = self.center + turn * Vec3::new(camera.pan.x, camera.pan.y, 0.0);
        let eye = look_at + turn * Vec3::Z * distance;
        let far = distance + self.half.length() * 8.0;
        let view_proj = proj::directx::perspective(FOV_Y, aspect, distance * 0.02, far)
            * view::look_at_mat4(eye, look_at, Vec3::Y);
        (view_proj, turn)
    }

    fn draw(&self, rs: &RenderState, pipeline: &Pipeline, target: &Target, camera: Camera) {
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        let (view_proj, turn) = self.view_proj(aspect, camera);
        // The light sits a little above and beside the camera.
        let light = turn * Vec3::new(0.3, 0.45, 0.85).normalize();
        rs.queue.write_buffer(
            &pipeline.view,
            0,
            &floats(
                view_proj
                    .to_cols_array()
                    .into_iter()
                    .chain(light.extend(0.0).to_array()),
            ),
        );

        let mut encoder = rs.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("preview"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.color,
                    depth_slice: None,
                    resolve_target: Some(&target.resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &target.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline.pipeline);
            pass.set_bind_group(0, &pipeline.view_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (first, count, group) in &self.parts {
                pass.set_bind_group(1, group, &[]);
                pass.draw_indexed(*first..first + count, 0, 0..1);
            }
        }
        rs.queue.submit([encoder.finish()]);
    }
}

fn vec3(point: [f64; 3]) -> Vec3 {
    Vec3::new(point[0] as f32, point[1] as f32, point[2] as f32)
}

fn round_2(value: f64) -> f64 {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// A world point in egui's screen coordinates, if it is in front of the camera.
fn project(view_proj: Mat4, rect: Rect, point: Vec3) -> Option<Pos2> {
    let clip = view_proj * point.extend(1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite() {
        return None;
    }
    Some(pos2(
        rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(),
        rect.top() + (0.5 - ndc.y * 0.5) * rect.height(),
    ))
}

/// The world ray through a screen position.
fn cursor_ray(view_proj: Mat4, rect: Rect, pos: Pos2) -> Option<(Vec3, Vec3)> {
    let inv = view_proj.inverse();
    let x = ((pos.x - rect.left()) / rect.width()) * 2.0 - 1.0;
    let y = 1.0 - ((pos.y - rect.top()) / rect.height()) * 2.0;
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

/// The plane through the start point that contains the dragged axis and faces the camera.
fn drag_plane(ray_dir: Vec3, axis: Vec3) -> Option<Vec3> {
    let normal = ray_dir - axis * ray_dir.dot(axis);
    let length = normal.length();
    (length > 0.08).then(|| normal / length)
}

fn plane_hit(origin: Vec3, dir: Vec3, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let denom = dir.dot(normal);
    (denom.abs() > 1e-5).then(|| origin + dir * ((point - origin).dot(normal) / denom))
}

fn axis_drag_start(
    view_proj: Mat4,
    rect: Rect,
    pos: Pos2,
    start: [f64; 3],
    axis: usize,
) -> Option<(Vec3, f32)> {
    let (origin, dir) = cursor_ray(view_proj, rect, pos)?;
    let axis_dir = AXES[axis];
    let normal = drag_plane(dir, axis_dir)?;
    let point = vec3(start);
    let hit = plane_hit(origin, dir, point, normal)?;
    Some((normal, (hit - point).dot(axis_dir)))
}

fn gizmo_at(view_proj: Mat4, turn: Quat, rect: Rect, point: [f64; 3]) -> Option<Gizmo> {
    let p = vec3(point);
    let origin = project(view_proj, rect, p)?;
    let side = project(view_proj, rect, p + turn * Vec3::X)?;
    let pixels_per_metre = origin.distance(side);
    if !pixels_per_metre.is_finite() || pixels_per_metre < 1e-4 {
        return None;
    }
    let length = HANDLE_PX / pixels_per_metre;
    let tips = AXES.map(|axis| project(view_proj, rect, p + axis * length).unwrap_or(origin));
    Some(Gizmo { origin, tips })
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

fn hit_axis(pointer: Pos2, gizmo: &Gizmo) -> Option<usize> {
    (0..AXES.len())
        .map(|i| (i, distance_to_segment(pointer, gizmo.origin, gizmo.tips[i])))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .filter(|(_, distance)| *distance <= GRAB_PX)
        .map(|(i, _)| i)
}

/// The firing arrow from `point` along `direction`, kept a constant length on screen and
/// shortened near the window edge so its head stays visible.
fn fire_direction(
    view_proj: Mat4,
    rect: Rect,
    point: [f64; 3],
    direction: Vec3,
) -> Option<(Pos2, Pos2)> {
    let p = vec3(point);
    let origin = project(view_proj, rect, p)?;
    let ahead = project(view_proj, rect, p + direction)?;
    let delta = ahead - origin;
    let length = delta.length();
    if !length.is_finite() || length < 1e-3 {
        return None;
    }
    let dir = delta / length;
    let inside = rect.shrink(10.0);
    let mut fit = FIRE_PX;
    for (d, to_min, to_max) in [
        (dir.x, origin.x - inside.left(), inside.right() - origin.x),
        (dir.y, origin.y - inside.top(), inside.bottom() - origin.y),
    ] {
        if d > 1e-4 {
            fit = fit.min(to_max / d);
        } else if d < -1e-4 {
            fit = fit.min(to_min / -d);
        }
    }
    let fit = fit.clamp(0.0, FIRE_PX);
    (fit >= 16.0).then(|| (origin, origin + dir * fit))
}

fn draw_fire_direction(painter: &Painter, origin: Pos2, tip: Pos2, label: &str) {
    let delta = tip - origin;
    let length = delta.length();
    if length < 12.0 {
        return;
    }
    let dir = delta / length;
    let perp = vec2(-dir.y, dir.x);
    let head = (length * 0.2).clamp(9.0, 15.0);
    let base = tip - dir * head;
    let shadow = Color32::from_black_alpha(110);
    painter.line_segment([origin, base], Stroke::new(5.0, shadow));
    painter.line_segment([origin, base], Stroke::new(2.2, FIRE_COLOR));
    for at in [0.34_f32, 0.6] {
        let center = origin + delta * at;
        for side in [-1.0_f32, 1.0] {
            let wing = center - dir * 5.0 + perp * (4.5 * side);
            painter.line_segment([center, wing], Stroke::new(4.0, shadow));
        }
    }
    for at in [0.34_f32, 0.6] {
        let center = origin + delta * at;
        for side in [-1.0_f32, 1.0] {
            let wing = center - dir * 5.0 + perp * (4.5 * side);
            painter.line_segment([center, wing], Stroke::new(2.0, FIRE_COLOR));
        }
    }
    let half = (head * 0.45).clamp(4.5, 7.0);
    let head_points = vec![tip, base + perp * half, base - perp * half];
    painter.add(Shape::convex_polygon(
        head_points,
        FIRE_COLOR,
        Stroke::new(2.0, shadow),
    ));
    // Label beside the middle of the shaft, on the side that keeps it off the gizmo.
    let side = if perp.y >= 0.0 { 1.0 } else { -1.0 };
    let at = origin + delta * 0.5 + perp * side * 16.0;
    let font = egui::FontId::proportional(11.5);
    painter.text(
        at + vec2(1.0, 1.0),
        egui::Align2::CENTER_CENTER,
        label,
        font.clone(),
        Color32::from_black_alpha(180),
    );
    painter.text(at, egui::Align2::CENTER_CENTER, label, font, FIRE_COLOR);
}

fn lit(color: Color32) -> Color32 {
    Color32::from_rgb(
        color.r().saturating_add(75),
        color.g().saturating_add(75),
        color.b().saturating_add(75),
    )
}

fn draw_gizmo(painter: &Painter, gizmo: &Gizmo, hovered: Option<usize>, active: Option<usize>) {
    let lit_axis = active.or(hovered);
    for (i, tip) in gizmo.tips.into_iter().enumerate() {
        let color = if lit_axis == Some(i) {
            lit(AXIS_COLORS[i])
        } else {
            AXIS_COLORS[i]
        };
        let width = if lit_axis == Some(i) { 4.0 } else { 2.6 };
        let delta = tip - gizmo.origin;
        let length = delta.length();
        if length < 0.75 {
            continue;
        }
        let dir = delta / length;
        let head = (length * 0.55).clamp(4.0, 11.0);
        let base = tip - dir * head;
        let perp = vec2(-dir.y, dir.x);
        painter.line_segment([gizmo.origin, base], Stroke::new(width, color));
        painter.add(Shape::convex_polygon(
            vec![
                tip,
                base + perp * (head * 0.42),
                base - perp * (head * 0.42),
            ],
            color,
            Stroke::NONE,
        ));
    }
    painter.circle_filled(gizmo.origin, 4.2, Color32::WHITE);
    painter.circle_stroke(
        gizmo.origin,
        4.2,
        Stroke::new(1.4, Color32::from_black_alpha(190)),
    );
}

impl Target {
    /// `old` is the id egui already has for the previous size, which is reused.
    fn new(rs: &RenderState, size: [u32; 2], old: Option<egui::TextureId>) -> Self {
        let view = |format, sample_count, usage| {
            rs.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("preview target"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let color = view(COLOR, SAMPLES, attach);
        let depth = view(DEPTH, SAMPLES, attach);
        let resolved = view(COLOR, 1, attach | wgpu::TextureUsages::TEXTURE_BINDING);
        let mut renderer = rs.renderer.write();
        let filter = wgpu::FilterMode::Linear;
        let id = match old {
            Some(id) => {
                renderer.update_egui_texture_from_wgpu_texture(&rs.device, &resolved, filter, id);
                id
            }
            None => renderer.register_native_texture(&rs.device, &resolved, filter),
        };
        Self {
            size,
            color,
            resolved,
            depth,
            id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(rect: Rect) -> Mat4 {
        proj::directx::perspective(FOV_Y, rect.aspect_ratio(), 0.1, 100.0)
            * view::look_at_mat4(Vec3::new(0.0, 0.0, 10.0), Vec3::ZERO, Vec3::Y)
    }

    fn rect() -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
    }

    #[test]
    fn a_point_projects_through_the_preview_camera_and_back_to_its_ray() {
        let (rect, view_proj) = (rect(), view(rect()));
        let center = project(view_proj, rect, Vec3::ZERO).unwrap();
        assert!(center.distance(pos2(400.0, 300.0)) < 0.01, "{center:?}");
        let right = project(view_proj, rect, Vec3::X).unwrap();
        assert!(right.x > center.x && (right.y - center.y).abs() < 0.01);
        assert_eq!(project(view_proj, rect, Vec3::new(0.0, 0.0, 20.0)), None);
        let (origin, dir) = cursor_ray(view_proj, rect, center).unwrap();
        assert!(dir.z < -0.9, "{dir:?}");
        let hit = plane_hit(origin, dir, Vec3::ZERO, Vec3::Z).unwrap();
        assert!(hit.length() < 1e-3, "{hit:?}");
    }

    #[test]
    fn dragging_an_axis_moves_only_that_coordinate() {
        let (rect, view_proj) = (rect(), view(rect()));
        let start = [0.0, 0.0, 0.0];
        let from = project(view_proj, rect, vec3(start)).unwrap();
        let to = project(view_proj, rect, Vec3::new(2.0, 0.0, 0.0)).unwrap();
        let (normal, start_s) = axis_drag_start(view_proj, rect, from, start, 0).unwrap();
        let (origin, dir) = cursor_ray(view_proj, rect, to).unwrap();
        let hit = plane_hit(origin, dir, vec3(start), normal).unwrap();
        let delta = (hit - vec3(start)).dot(Vec3::X);
        let moved = delta - start_s;
        let rounded = [
            round_2(f64::from(moved) + start[0]),
            round_2(start[1]),
            round_2(start[2]),
        ];
        assert!((rounded[0] - 2.0).abs() < 0.02, "{rounded:?}");
        assert_eq!(&rounded[1..], &[0.0, 0.0]);
        // An axis pointing straight at the camera has no usable drag plane.
        assert_eq!(drag_plane(Vec3::X, Vec3::X), None);
    }

    #[test]
    fn the_gizmo_stays_screen_sized_and_picks_the_nearest_arrow() {
        let (rect, view_proj) = (rect(), view(rect()));
        let gizmo = gizmo_at(view_proj, Quat::IDENTITY, rect, [0.0, 0.0, 0.0]).unwrap();
        assert!(gizmo.origin.distance(pos2(400.0, 300.0)) < 0.01);
        assert!((gizmo.tips[0] - gizmo.origin).length() - HANDLE_PX < 0.1);
        assert_eq!(hit_axis(pos2(450.0, 301.0), &gizmo), Some(0));
        assert_eq!(hit_axis(pos2(401.0, 250.0), &gizmo), Some(1));
        assert_eq!(hit_axis(pos2(700.0, 100.0), &gizmo), None);
    }

    #[test]
    fn the_fire_arrow_points_out_of_the_barrel_along_minus_z() {
        let rect = rect();
        // Look from the gun's right side, so -Z runs left to right on screen.
        let side = proj::directx::perspective(FOV_Y, rect.aspect_ratio(), 0.1, 100.0)
            * view::look_at_mat4(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, Vec3::Y);
        let (origin, tip) = fire_direction(side, rect, [0.0, 0.0, 0.0], Vec3::NEG_Z).unwrap();
        let delta = tip - origin;
        assert!((delta.length() - FIRE_PX).abs() < 0.1, "{delta:?}");
        assert!(delta.x > 0.0 && delta.y.abs() < 0.01, "{delta:?}");
        // It runs opposite +Z (the blue gizmo arrow), i.e. out along the barrel.
        let back = project(side, rect, Vec3::Z).unwrap() - origin;
        assert!(delta.normalized().dot(back.normalized()) < -0.99);
        // Looking straight down the barrel leaves no screen direction to show.
        assert_eq!(
            fire_direction(view(rect), rect, [0.0; 3], Vec3::NEG_Z),
            None
        );
    }

    #[test]
    fn the_fire_arrow_shortens_near_the_window_edge() {
        let rect = rect();
        let side = proj::directx::perspective(FOV_Y, rect.aspect_ratio(), 0.1, 100.0)
            * view::look_at_mat4(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, Vec3::Y);
        // At z = -3 the point projects near the right edge, with under 128 px left of it.
        let (origin, tip) = fire_direction(side, rect, [0.0, 0.0, -3.0], Vec3::NEG_Z).unwrap();
        assert!(origin.x > 700.0 && origin.x < 780.0, "{origin:?}");
        let length = (tip - origin).length();
        assert!((16.0..FIRE_PX).contains(&length), "{length}");
        assert!(tip.x <= rect.right() - 10.0, "{tip:?}");
    }
}
