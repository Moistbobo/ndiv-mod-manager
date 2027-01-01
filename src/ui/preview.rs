//! The 3D view of a pilot's model. It loads the file off the UI thread, then draws it with eframe's
//! own wgpu device into a texture that egui shows as an image. It redraws only when the view changes.

use ndiv_mod_manager::text;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::SystemTime;

use eframe::egui::{
    self, Color32, Painter, PointerButton, Pos2, Sense, Shape, Stroke, Vec2, pos2, vec2,
};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::camera::rh::{proj, view};
use glam::{Mat4, Quat, Vec3};
use ndiv_mod_manager::body::{Body, BodyFiles};
use ndiv_mod_manager::equipment::{Part, Side};
use ndiv_mod_manager::model::{self, Model, Source, Texture};
use ndiv_mod_manager::pylon::{KitFiles, Mounted, Placement};
use ndiv_mod_manager::render::{COLOR, DEPTH, FOV_Y, Pipeline, SAMPLES, VERTEX_FLOATS};

use super::gizmo::{Edit, Field, Gizmo, View};
use super::list_keys;
use super::theme::Palette;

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

/// What a mount on the F-4's body hangs from.
#[derive(Clone, Copy)]
pub enum MountBase {
    Shoulder(Side),
    Part(Part),
}

/// An orange arrow from the handles, such as the way shots fly.
#[derive(Clone, Copy)]
pub struct Arrow {
    pub direction: Vec3,
    pub label: &'static str,
    /// Times the usual length.
    pub length: f32,
}

const FIRE_COLOR: Color32 = Color32::from_rgb(255, 178, 66);
const FIRE_PX: f32 = 128.0;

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
    pub gizmo: Gizmo,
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
            gizmo: Gizmo::default(),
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
        self.gizmo.cancel();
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

    /// Fills `size` with the view and handles the camera: drag to turn it, scroll to zoom,
    /// right-drag to pan, double-click to reset.
    pub fn show(&mut self, ui: &mut egui::Ui, size: Vec2, missing: &str) {
        let _ = self.show_field(ui, size, missing, None);
    }

    /// Where a mount of the body on show is measured from. `None` until the body has loaded.
    pub fn mount_base(&mut self, base: MountBase) -> Option<Vec3> {
        self.receive();
        let State::Ready(scene) = &self.state else {
            return None;
        };
        let body = scene.body.as_ref()?;
        Some(match base {
            MountBase::Shoulder(side) => body.pivot(side),
            MountBase::Part(part) => body.part_origin(part),
        })
    }

    /// Moves the gun of a mounted view. The camera keeps its frame while a handle is dragged.
    pub fn place(&mut self, placement: Placement) {
        self.receive();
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
        if !self.gizmo.dragging() {
            (scene.center, scene.half) = frame(model);
        }
        self.drawn = None;
    }

    /// The same view with the handles of `field`, and the arrow beside it. Dragging a handle
    /// changes its number, while dragging elsewhere still turns the camera. Each frame of a drag
    /// returns the number.
    pub fn show_field(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        missing: &str,
        field: Option<(&Field, Option<Arrow>)>,
    ) -> Option<Edit> {
        let (field, arrow) = field.unzip();
        let arrow = arrow.flatten();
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
                self.gizmo.cancel();
                message(ui, missing.into(), pal.dim);
                return None;
            }
            State::Loading(_) => {
                message(ui, text::loading().into(), pal.dim);
                return None;
            }
            State::Failed(e) => {
                self.gizmo.cancel();
                message(ui, text::cant_show_model(e), pal.danger);
                return None;
            }
        };

        let pointer = ui.input(|i| i.pointer.latest_pos());
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        let primary_down = ui.input(|i| i.pointer.primary_down());
        let any_down = ui.input(|i| i.pointer.any_down());
        let aspect = rect.aspect_ratio();

        // Test the handles against the camera before this frame's camera input changes it.
        let mut hovered = None;
        if let Some(field) = field {
            let keys = list_keys(ui);
            self.gizmo.choose(ui.ctx(), field, keys);
            let view = scene.view(rect, self.camera);
            if let Some(pos) = pointer.filter(|_| resp.hovered() && !self.gizmo.dragging()) {
                if pressed {
                    self.gizmo.press(view, field, pos);
                } else if !any_down {
                    hovered = self.gizmo.hit(view, field, pos);
                }
            }
        } else {
            self.gizmo.cancel();
        }
        let camera_locked = self.gizmo.dragging();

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
        if resp.double_clicked() && hovered.is_none() {
            self.camera = self.home;
        }

        let view = scene.view(rect, self.camera);
        let edit = self.gizmo.follow(view, pointer, !primary_down);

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

        if let Some(field) = field {
            let field = edit.map_or_else(|| field.clone(), |edit| field.with(edit));
            let painter = ui.painter_at(rect);
            // The arrow sits under the handles so that they stay easy to grab.
            if let Some(arrow) = arrow
                && let Some((origin, tip)) = arrow_line(view, field.origin(), arrow)
            {
                draw_labelled_arrow(&painter, origin, tip, arrow.label);
            }
            self.gizmo.draw(&painter, view, &field, hovered);
            self.gizmo.draw_value(ui, view, &field);
            self.gizmo.buttons(ui, rect, &field);
        }
        let cursor = if self.gizmo.dragging() {
            egui::CursorIcon::Grabbing
        } else if hovered.is_some() {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Grab
        };
        resp.on_hover_cursor(cursor);
        edit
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

    fn view(&self, rect: egui::Rect, camera: Camera) -> View {
        let (view_proj, turn) = self.view_proj(rect.aspect_ratio(), camera);
        View {
            view_proj,
            turn,
            rect,
        }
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

/// `arrow` from `at`, kept a constant length on screen and shortened near the window edge so its
/// head stays visible.
fn arrow_line(view: View, at: Vec3, arrow: Arrow) -> Option<(Pos2, Pos2)> {
    let origin = view.project(at)?;
    let ahead = view.project(at + arrow.direction)?;
    let delta = ahead - origin;
    let length = delta.length();
    if !length.is_finite() || length < 1e-3 {
        return None;
    }
    let dir = delta / length;
    let inside = view.rect.shrink(10.0);
    let longest = FIRE_PX * arrow.length;
    let mut fit = longest;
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
    let fit = fit.clamp(0.0, longest);
    (fit >= 16.0).then(|| (origin, origin + dir * fit))
}

fn draw_labelled_arrow(painter: &Painter, origin: Pos2, tip: Pos2, label: &str) {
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

    /// Looks from the gun's right side, so -Z runs left to right on screen.
    fn from_the_side() -> View {
        let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let look = view::look_at_mat4(Vec3::X * 10.0, Vec3::ZERO, Vec3::Y);
        View {
            view_proj: proj::directx::perspective(FOV_Y, rect.aspect_ratio(), 0.1, 100.0) * look,
            turn: Quat::from_mat4(&look).inverse(),
            rect,
        }
    }

    fn arrow(direction: Vec3, length: f32) -> Arrow {
        Arrow {
            direction,
            label: "",
            length,
        }
    }

    #[test]
    fn the_fire_arrow_points_out_of_the_barrel_along_minus_z() {
        let side = from_the_side();
        let line = |direction, length| arrow_line(side, Vec3::ZERO, arrow(direction, length));
        let (origin, tip) = line(Vec3::NEG_Z, 1.0).unwrap();
        let delta = tip - origin;
        assert!((delta.length() - FIRE_PX).abs() < 0.1, "{delta:?}");
        assert!(delta.x > 0.0 && delta.y.abs() < 0.01, "{delta:?}");
        // It runs opposite +Z (the blue handle), i.e. out along the barrel.
        let back = side.project(Vec3::Z).unwrap() - origin;
        assert!(delta.normalized().dot(back.normalized()) < -0.99);
        // Looking straight down the barrel leaves no screen direction to show.
        assert_eq!(line(Vec3::X, 1.0), None);

        let (origin, tip) = line(Vec3::NEG_Z, 2.0).unwrap();
        assert!(((tip - origin).length() - 2.0 * FIRE_PX).abs() < 0.1);
    }

    #[test]
    fn the_fire_arrow_shortens_near_the_window_edge() {
        let side = from_the_side();
        // At z = -3 the point projects near the right edge, with under 128 px left of it.
        let (origin, tip) = arrow_line(side, Vec3::Z * -3.0, arrow(Vec3::NEG_Z, 1.0)).unwrap();
        assert!(origin.x > 700.0 && origin.x < 780.0, "{origin:?}");
        let length = (tip - origin).length();
        assert!((16.0..FIRE_PX).contains(&length), "{length}");
        assert!(tip.x <= side.rect.right() - 10.0, "{tip:?}");
    }
}
