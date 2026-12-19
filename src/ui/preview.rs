//! The 3D view of a pilot's model. It loads the file off the UI thread, then draws it with eframe's
//! own wgpu device into a texture that egui shows as an image. It redraws only when the view changes.

use ndiv_mod_manager::text;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::SystemTime;

use eframe::egui::{self, Color32, PointerButton, Sense, Vec2, pos2, vec2};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::camera::rh::{proj, view};
use glam::{Quat, Vec3};
use ndiv_mod_manager::model::{self, Model, Source, Texture};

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

enum State {
    Empty,
    Loading(Receiver<Result<Model, String>>),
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
    file: Option<(Source, Option<SystemTime>)>,
    state: State,
    camera: Camera,
    /// Where a reset puts the camera.
    home: Camera,
    pipeline: Option<Pipeline>,
    target: Option<Target>,
    /// What the target holds; `None` when it must be drawn again.
    drawn: Option<Camera>,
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
        let file = file.map(|f| {
            let written = std::fs::metadata(f.file()).and_then(|m| m.modified()).ok();
            (f, written)
        });
        if file == self.file {
            return;
        }
        self.file = file;
        self.drawn = None;
        let Some((source, _)) = self.file.clone() else {
            self.state = State::Empty;
            return;
        };
        // Replacing the receiver drops the result of any load still running.
        let (tx, rx) = channel();
        self.state = State::Loading(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(model::load(&source));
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
        self.state = match loaded.and_then(|m| Scene::new(&rs, pipeline, &m)) {
            Ok(scene) => State::Ready(Box::new(scene)),
            Err(e) => State::Failed(e),
        };
        self.drawn = None;
    }

    /// Fills `size` with the view and handles the camera: drag to rotate, scroll to zoom,
    /// right-drag to pan, double-click to reset.
    pub fn show(&mut self, ui: &mut egui::Ui, size: Vec2, missing: &str) {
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
            State::Empty => return message(ui, missing.into(), pal.dim),
            State::Loading(_) => return message(ui, text::loading().into(), pal.dim),
            State::Failed(e) => {
                return message(ui, text::cant_show_model(e), pal.danger);
            }
        };

        let turn = resp.drag_delta() * 0.01;
        if resp.dragged_by(PointerButton::Primary) {
            self.camera.yaw -= turn.x;
            self.camera.pitch = (self.camera.pitch + turn.y).clamp(-1.5, 1.5);
        }
        if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
            let per_point =
                2.0 * scene.distance(rect.aspect_ratio()) * self.camera.zoom * (FOV_Y / 2.0).tan()
                    / rect.height();
            let moved = resp.drag_delta() * per_point;
            self.camera.pan += vec2(-moved.x, moved.y);
        }
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta().y);
            self.camera.zoom = (self.camera.zoom * (-scroll * 0.002).exp()).clamp(0.08, 3.0);
        }
        if resp.double_clicked() {
            self.camera = self.home;
        }

        let Some(rs) = self.render_state.clone() else {
            return;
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
            return;
        };
        if self.drawn != Some(self.camera) {
            scene.draw(&rs, pipeline, target, self.camera);
            self.drawn = Some(self.camera);
        }
        let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(target.id, rect, uv, Color32::WHITE);
        resp.on_hover_cursor(egui::CursorIcon::Grab);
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
        let vertices = floats(model.vertices.iter().flat_map(|v| {
            v.position
                .into_iter()
                .chain(v.normal)
                .chain(v.uv)
                .chain(v.color)
        }));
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

        let (min, max) = (Vec3::from(model.min), Vec3::from(model.max));
        Ok(Self {
            vertices: buffer(&vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer(&indices, wgpu::BufferUsages::INDEX),
            parts,
            center: (min + max) / 2.0,
            half: ((max - min) / 2.0).max(Vec3::splat(1e-3)),
        })
    }

    /// How far back the camera stands to fit the whole model, from any side.
    fn distance(&self, aspect: f32) -> f32 {
        let across = self.half.x.max(self.half.z);
        let tan = (FOV_Y / 2.0).tan();
        (self.half.y / tan).max(across / (tan * aspect)) * 1.08 + across
    }

    fn draw(&self, rs: &RenderState, pipeline: &Pipeline, target: &Target, camera: Camera) {
        let aspect = target.size[0] as f32 / target.size[1] as f32;
        let distance = self.distance(aspect) * camera.zoom;
        let turn = Quat::from_rotation_y(camera.yaw) * Quat::from_rotation_x(-camera.pitch);
        let look_at = self.center + turn * Vec3::new(camera.pan.x, camera.pan.y, 0.0);
        let eye = look_at + turn * Vec3::Z * distance;
        let far = distance + self.half.length() * 8.0;
        let view_proj = proj::directx::perspective(FOV_Y, aspect, distance * 0.02, far)
            * view::look_at_mat4(eye, look_at, Vec3::Y);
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
