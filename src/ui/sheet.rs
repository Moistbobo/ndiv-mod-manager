//! Generates a contact sheet in a worker thread: samples poses or orbit views, draws each tile
//! with the preview's shader into an off-screen wgpu target, then composes the poster and text
//! on the CPU and encodes it as PNG.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::SystemTime;

use eframe::wgpu;
use eframe::wgpu::util::DeviceExt;
use glam::camera::rh::{proj, view};
use glam::{Quat, Vec3};
use ndiv_mod_manager::model::{self, ClipInfo, Model, Pose, Source, Texture, Vertex};
use ndiv_mod_manager::text;

use super::preview::{FOV_Y, Pipeline};
use super::sheet_canvas::{Canvas, TextRenderer};

pub(super) const SHEET_W: u32 = 1800;
pub(super) const SHEET_H: u32 = 2048;
pub(super) const TILE: u32 = 528;

/// The tile grid is centred: three 528 px tiles with 20 px gaps leave 88 px either side.
const MARGIN_X: u32 = 88;
const GAP: u32 = 20;
const GRID_TOP: u32 = 192;
const META_TOP: u32 = 1836;
const META_H: u32 = 148;

const BG: [u8; 3] = [13, 18, 25];
const PANEL: [u8; 4] = [22, 31, 43, 255];
const LINE: [u8; 4] = [48, 62, 79, 255];
const TEXT: [u8; 4] = [237, 242, 248, 255];
const DIM: [u8; 4] = [150, 165, 182, 255];
const FAINT: [u8; 4] = [100, 116, 134, 255];
const ACCENT: [u8; 4] = [94, 224, 176, 255];

/// What a sheet shows. `Auto` chooses the longest embedded clip, or orbit views when the model
/// has no clips.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum PosePlan {
    #[default]
    Auto,
    Views,
    Clip(usize),
}

/// The file facts used to tell whether a finished sheet still matches the model on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub path: PathBuf,
    pub len: u64,
    pub modified: Option<SystemTime>,
}

impl Fingerprint {
    pub fn of(source: &Source) -> Self {
        let path = source.file().to_path_buf();
        let meta = std::fs::metadata(&path).ok();
        Self {
            len: meta.as_ref().map_or(0, |m| m.len()),
            modified: meta.and_then(|m| m.modified().ok()),
            path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRequest {
    /// Lower-case pilot key, used to find the pilot's latest sheet.
    pub key: String,
    pub pilot: String,
    pub source: Source,
    pub plan: PosePlan,
    pub fingerprint: Fingerprint,
}

#[derive(Debug, Clone)]
pub struct SheetOutput {
    pub png: Vec<u8>,
    pub clips: Vec<ClipInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    Loading,
    Rendering { done: usize, total: usize },
    Compositing,
}

#[derive(Debug, Clone)]
pub enum GenerateError {
    Cancelled,
    Failed(String),
}

struct Shot {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    focus_y: f32,
}

struct TilePlan {
    label: String,
    shot: Shot,
    pose: usize,
}

struct Plan {
    tiles: Vec<TilePlan>,
    poses: Vec<Pose>,
    clip_name: Option<String>,
}

const HERO: Shot = Shot {
    yaw: 0.55,
    pitch: 0.10,
    zoom: 1.0,
    focus_y: 0.0,
};

type ViewEntry = (Shot, fn() -> &'static str);

fn orbit_plan() -> Vec<ViewEntry> {
    vec![
        (
            Shot {
                yaw: 0.0,
                pitch: 0.06,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_front,
        ),
        (
            Shot {
                yaw: -0.65,
                pitch: 0.10,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_front_quarter,
        ),
        (
            Shot {
                yaw: -1.57,
                pitch: 0.06,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_side,
        ),
        (
            Shot {
                yaw: -2.5,
                pitch: 0.10,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_back_quarter,
        ),
        (
            Shot {
                yaw: std::f32::consts::PI,
                pitch: 0.06,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_back,
        ),
        (
            Shot {
                yaw: 0.65,
                pitch: -0.28,
                zoom: 0.98,
                focus_y: 0.0,
            },
            text::sheet_view_low,
        ),
        (
            Shot {
                yaw: 0.5,
                pitch: 0.55,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_high,
        ),
        (
            Shot {
                yaw: 0.0,
                pitch: 1.18,
                zoom: 1.0,
                focus_y: 0.0,
            },
            text::sheet_view_overhead,
        ),
        (
            Shot {
                yaw: 0.55,
                pitch: 0.12,
                zoom: 0.72,
                focus_y: 0.20,
            },
            text::sheet_view_closeup,
        ),
    ]
}

fn plan_sheet(
    asset: &model::Asset,
    clips: &[ClipInfo],
    requested: PosePlan,
    cancelled: &dyn Fn() -> bool,
) -> Result<Plan, GenerateError> {
    let plan = match requested {
        PosePlan::Auto if !clips.is_empty() => {
            let longest = clips
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.duration.total_cmp(&b.duration))
                .map_or(0, |(i, _)| i);
            PosePlan::Clip(longest)
        }
        PosePlan::Auto => PosePlan::Views,
        other => other,
    };
    match plan {
        PosePlan::Clip(index) => {
            let clip = clips
                .get(index)
                .ok_or_else(|| GenerateError::Failed(text::sheet_missing_clip().into()))?;
            let rig = asset
                .rig
                .as_ref()
                .ok_or_else(|| GenerateError::Failed(text::sheet_missing_clip().into()))?;
            let mut poses = Vec::with_capacity(9);
            let mut tiles = Vec::with_capacity(9);
            for i in 0..9 {
                if cancelled() {
                    return Err(GenerateError::Cancelled);
                }
                let t = clip.duration * i as f32 / 8.0;
                let pose = rig.pose(index, t).map_err(GenerateError::Failed)?;
                poses.push(pose);
                tiles.push(TilePlan {
                    label: format!("{}  ·  {:.2}s", clip.name, t),
                    shot: Shot { ..HERO },
                    pose: i,
                });
            }
            Ok(Plan {
                tiles,
                poses,
                clip_name: Some(clip.name.clone()),
            })
        }
        PosePlan::Views | PosePlan::Auto => {
            let rest = Pose {
                vertices: asset.model.vertices.clone(),
                indices: asset.model.indices.clone(),
                min: asset.model.min,
                max: asset.model.max,
            };
            let tiles = orbit_plan()
                .into_iter()
                .map(|(shot, label)| TilePlan {
                    label: label().to_owned(),
                    shot,
                    pose: 0,
                })
                .collect();
            Ok(Plan {
                tiles,
                poses: vec![rest],
                clip_name: None,
            })
        }
    }
}

/// Generates one sheet. `progress` and `cancelled` may be called from this worker thread.
pub fn generate(
    device: wgpu::Device,
    queue: wgpu::Queue,
    request: &SheetRequest,
    progress: impl Fn(Progress),
    cancelled: impl Fn() -> bool,
) -> Result<SheetOutput, GenerateError> {
    if cancelled() {
        return Err(GenerateError::Cancelled);
    }
    progress(Progress::Loading);
    let asset = model::load_asset(&request.source).map_err(GenerateError::Failed)?;
    if cancelled() {
        return Err(GenerateError::Cancelled);
    }
    let clips = asset
        .rig
        .as_ref()
        .map(|rig| rig.clips())
        .unwrap_or_default();
    let plan = plan_sheet(&asset, &clips, request.plan, &cancelled)?;

    let file_len = std::fs::metadata(request.source.file())
        .map(|m| m.len())
        .unwrap_or(request.fingerprint.len);
    let mut fit_half = Vec3::splat(1e-3);
    for pose in &plan.poses {
        let half = (Vec3::from(pose.max) - Vec3::from(pose.min)) / 2.0;
        fit_half = fit_half.max(half.max(Vec3::splat(1e-3)));
    }

    let gpu = GpuModel::new(&device, &queue, &asset.model).map_err(GenerateError::Failed)?;
    let mut canvas = Canvas::new(SHEET_W, SHEET_H, BG);
    let total = plan.tiles.len();
    progress(Progress::Rendering { done: 0, total });
    for (i, tile) in plan.tiles.iter().enumerate() {
        if cancelled() {
            return Err(GenerateError::Cancelled);
        }
        let (x, y) = tile_origin(i);
        canvas.gradient_rect(
            x as i32,
            y as i32,
            TILE as i32,
            TILE as i32,
            [30, 41, 55],
            [19, 27, 38],
        );
        let pose = &plan.poses[tile.pose];
        let center = (Vec3::from(pose.min) + Vec3::from(pose.max)) / 2.0;
        let rgba = gpu
            .render(
                &device,
                &queue,
                &pose.vertices,
                &pose.indices,
                &tile.shot,
                center,
                fit_half,
            )
            .map_err(GenerateError::Failed)?;
        canvas.blit(x as i32, y as i32, &rgba, TILE, TILE);
        canvas.stroke_rect(x as i32, y as i32, TILE as i32, TILE as i32, LINE);
        progress(Progress::Rendering { done: i + 1, total });
    }
    if cancelled() {
        return Err(GenerateError::Cancelled);
    }
    progress(Progress::Compositing);
    let text = TextRenderer::new();
    draw_poster_text(&mut canvas, &text, request, &plan, &asset.model, file_len);
    let rgba = canvas.rgba;
    let image = image::RgbaImage::from_raw(SHEET_W, SHEET_H, rgba)
        .ok_or_else(|| GenerateError::Failed("contact sheet buffer has the wrong size".into()))?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| GenerateError::Failed(e.to_string()))?;
    Ok(SheetOutput { png, clips })
}

fn tile_origin(index: usize) -> (u32, u32) {
    let col = (index % 3) as u32;
    let row = (index / 3) as u32;
    (MARGIN_X + col * (TILE + GAP), GRID_TOP + row * (TILE + GAP))
}

#[allow(clippy::too_many_arguments)]
fn draw_poster_text(
    canvas: &mut Canvas,
    text: &TextRenderer,
    request: &SheetRequest,
    plan: &Plan,
    model: &Model,
    file_len: u64,
) {
    let content_w = (SHEET_W - MARGIN_X * 2) as f32;
    let file_name = request
        .source
        .file()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| request.pilot.clone());
    let subtitle = match &plan.clip_name {
        Some(clip) => text::sheet_poses_subtitle(clip, plan.tiles.len()),
        None => text::sheet_views_subtitle(plan.tiles.len()),
    };

    // Header.
    text.draw_spaced(
        canvas,
        &text::sheet_kicker().to_uppercase(),
        MARGIN_X as f32,
        48.0,
        19.0,
        3.8,
        ACCENT,
    );
    text.draw_fitted(
        canvas,
        &request.pilot,
        MARGIN_X as f32,
        110.0,
        62.0,
        content_w,
        TEXT,
        false,
    );
    let line = format!("{file_name}  ·  {subtitle}");
    text.draw_fitted(
        canvas,
        &line,
        MARGIN_X as f32,
        148.0,
        23.0,
        content_w,
        DIM,
        false,
    );
    canvas.fill_rect(MARGIN_X as i32, 172, content_w as i32, 1, [45, 59, 75, 255]);

    // Each tile's caption in a dark pill, over the lower-left corner of the view.
    for (i, tile) in plan.tiles.iter().enumerate() {
        let (x, y) = tile_origin(i);
        let shown: String = tile.label.chars().take(36).collect();
        let tw = text.width(&shown, 17.0, false);
        let pill_w = (tw + 26.0).min((TILE - 36) as f32);
        let pill_x = x as f32 + 18.0;
        let pill_y = y as f32 + TILE as f32 - 18.0 - 34.0;
        canvas.fill_rect(
            pill_x as i32,
            pill_y as i32,
            pill_w.ceil() as i32,
            34,
            [8, 13, 20, 215],
        );
        canvas.stroke_rect(
            pill_x as i32,
            pill_y as i32,
            pill_w.ceil() as i32,
            34,
            [88, 106, 125, 190],
        );
        if !shown.is_empty() {
            text.draw_fitted(
                canvas,
                &shown,
                pill_x + 13.0,
                pill_y + 23.0,
                17.0,
                pill_w - 26.0,
                [241, 246, 251, 255],
                false,
            );
        }
    }

    // Metadata band.
    let meta_x = MARGIN_X as i32;
    let meta_w = content_w as i32;
    canvas.fill_rect(meta_x, META_TOP as i32, meta_w, META_H as i32, PANEL);
    canvas.stroke_rect(meta_x, META_TOP as i32, meta_w, META_H as i32, LINE);
    canvas.fill_rect(meta_x, META_TOP as i32, 3, META_H as i32, ACCENT);

    let dims = (Vec3::from(model.max) - Vec3::from(model.min)).abs();
    let dimension = format!("{:.2} x {:.2} x {:.2}", dims.x, dims.y, dims.z);
    let columns: [(String, String, String, f32); 6] = [
        (
            text::sheet_triangles().to_uppercase(),
            commas(model.info.triangles),
            text::sheet_rendered().into(),
            38.0,
        ),
        (
            text::sheet_vertices().to_uppercase(),
            commas(model.info.vertices),
            text::sheet_source_vertices().into(),
            38.0,
        ),
        (
            text::sheet_materials().to_uppercase(),
            commas(model.info.materials),
            text::sheet_primitives(model.info.primitives),
            38.0,
        ),
        (
            text::sheet_textures().to_uppercase(),
            commas(model.info.textures),
            text::sheet_images(model.info.textures),
            38.0,
        ),
        (
            text::sheet_dimensions().to_uppercase(),
            dimension,
            text::sheet_model_units().into(),
            28.0,
        ),
        (
            text::sheet_file().to_uppercase(),
            bytes(file_len),
            "GLB".into(),
            36.0,
        ),
    ];
    let widths = [210.0_f32, 210.0, 210.0, 210.0, 444.0, 340.0];
    let mut x = MARGIN_X as f32;
    for (i, ((label, value, note, size), width)) in columns.iter().zip(widths).enumerate() {
        if i > 0 {
            canvas.fill_rect(
                x.round() as i32,
                META_TOP as i32 + 20,
                1,
                META_H as i32 - 40,
                LINE,
            );
        }
        let cx = x + 20.0;
        let max_w = width - 36.0;
        text.draw_fitted(
            canvas,
            label.as_str(),
            cx,
            META_TOP as f32 + 32.0,
            16.0,
            max_w,
            DIM,
            false,
        );
        text.draw_fitted(
            canvas,
            value,
            cx,
            META_TOP as f32 + 76.0,
            *size,
            max_w,
            TEXT,
            false,
        );
        text.draw_fitted(
            canvas,
            note,
            cx,
            META_TOP as f32 + 112.0,
            16.0,
            max_w,
            FAINT,
            false,
        );
        x += width;
    }

    // Footer.
    text.draw(
        canvas,
        text::sheet_generated_by(),
        MARGIN_X as f32,
        (SHEET_H - 24) as f32,
        16.0,
        FAINT,
        false,
    );
    let date = chrono::Local::now().format("%Y-%m-%d").to_string();
    let date_w = text.width(&date, 16.0, true);
    text.draw(
        canvas,
        &date,
        (SHEET_W - MARGIN_X) as f32 - date_w,
        (SHEET_H - 24) as f32,
        16.0,
        FAINT,
        true,
    );
}

fn commas(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn bytes(n: u64) -> String {
    const KB: f64 = 1024.0;
    let n = n as f64;
    if n < KB {
        format!("{n:.0} B")
    } else if n < KB * KB {
        format!("{:.1} KB", n / KB)
    } else if n < KB * KB * KB {
        format!("{:.1} MB", n / (KB * KB))
    } else {
        format!("{:.2} GB", n / (KB * KB * KB))
    }
}

/// GPU resources for one model: the preview pipeline, its textures and material bindings, and a
/// square off-screen target that each tile is rendered into and read back from.
struct GpuModel {
    pipeline: Pipeline,
    parts: Vec<(u32, u32, wgpu::BindGroup)>,
    target: TileTarget,
}

struct TileTarget {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: wgpu::Texture,
    resolved_view: wgpu::TextureView,
}

impl GpuModel {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, model: &Model) -> Result<Self, String> {
        let limits = device.limits();
        let vertex_bytes = (model.vertices.len() * 12 * 4) as u64;
        let index_bytes = (model.indices.len() * 4) as u64;
        if vertex_bytes.max(index_bytes) > limits.max_buffer_size {
            return Err(text::model_too_large().into());
        }
        let pipeline = Pipeline::new(device);
        let white = upload(
            device,
            queue,
            &Texture {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            },
        );
        let textures: Vec<_> = model
            .textures
            .iter()
            .map(|t| {
                let fits = t.width.max(t.height) <= limits.max_texture_dimension_2d;
                (fits && !t.rgba.is_empty()).then(|| upload(device, queue, t))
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
                let material = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("contact sheet material"),
                    contents: &floats([part.cutoff, 0.0, 0.0, 0.0]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("contact sheet material"),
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
        let target = TileTarget::new(device, [TILE, TILE]);
        Ok(Self {
            pipeline,
            parts,
            target,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[Vertex],
        indices: &[u32],
        shot: &Shot,
        center: Vec3,
        fit_half: Vec3,
    ) -> Result<Vec<u8>, String> {
        let size = [TILE, TILE];
        let aspect = size[0] as f32 / size[1] as f32;
        let tan = (FOV_Y / 2.0).tan();
        let across = fit_half.x.max(fit_half.z);
        let full = (fit_half.y / tan).max(across / (tan * aspect)) * 1.08 + across;
        let distance = full * shot.zoom;
        let turn = Quat::from_rotation_y(shot.yaw) * Quat::from_rotation_x(-shot.pitch);
        let look_at = center + Vec3::Y * (shot.focus_y * fit_half.y);
        let eye = look_at + turn * Vec3::Z * distance;
        let far = distance + fit_half.length() * 8.0;
        let view_proj = proj::directx::perspective(FOV_Y, aspect, distance * 0.02, far)
            * view::look_at_mat4(eye, look_at, Vec3::Y);
        let light = turn * Vec3::new(0.3, 0.45, 0.85).normalize();
        queue.write_buffer(
            &self.pipeline.view,
            0,
            &floats(
                view_proj
                    .to_cols_array()
                    .into_iter()
                    .chain(light.extend(0.0).to_array()),
            ),
        );

        let vertex_data: Vec<u8> = vertices
            .iter()
            .flat_map(|v| {
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.uv)
                    .chain(v.color)
            })
            .flat_map(f32::to_le_bytes)
            .collect();
        let index_data: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("contact sheet vertices"),
            contents: &vertex_data,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("contact sheet indices"),
            contents: &index_data,
            usage: wgpu::BufferUsages::INDEX,
        });

        let unpadded = TILE * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = unpadded.div_ceil(align) * align;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("contact sheet readback"),
            size: u64::from(padded) * u64::from(TILE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("contact sheet tile"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.target.color,
                    depth_slice: None,
                    resolve_target: Some(&self.target.resolved_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.target.depth,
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
            pass.set_pipeline(&self.pipeline.pipeline);
            pass.set_bind_group(0, &self.pipeline.view_group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.set_index_buffer(index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            for (first, count, group) in &self.parts {
                pass.set_bind_group(1, group, &[]);
                pass.draw_indexed(*first..first + count, 0, 0..1);
            }
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target.resolved,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(TILE),
                },
            },
            wgpu::Extent3d {
                width: TILE,
                height: TILE,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);

        let (tx, rx) = mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let range = readback
            .slice(..)
            .get_mapped_range()
            .map_err(|e| e.to_string())?;
        let mut pixels = Vec::with_capacity((TILE * TILE * 4) as usize);
        for row in 0..TILE {
            let start = (row * padded) as usize;
            pixels.extend_from_slice(&range[start..start + unpadded as usize]);
        }
        drop(range);
        readback.unmap();
        Ok(pixels)
    }
}

impl TileTarget {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let view = |format, sample_count, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("contact sheet target"),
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
        let resolved = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("contact sheet resolved target"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: attach | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let resolved_view = resolved.create_view(&Default::default());
        Self {
            color: view(wgpu::TextureFormat::Rgba8Unorm, 4, attach),
            depth: view(wgpu::TextureFormat::Depth32Float, 4, attach),
            resolved,
            resolved_view,
        }
    }
}

fn floats(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}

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

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, texture: &Texture) -> wgpu::TextureView {
    let levels = mips(texture);
    let data: Vec<u8> = levels.iter().flat_map(|l| l.rgba.iter().copied()).collect();
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("contact sheet base color"),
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

#[cfg(test)]
pub(super) mod test_support {
    use super::*;

    /// A headless device for tests. `None` when the machine has no usable adapter.
    pub fn headless_gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))
        .ok()?;
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("contact sheet test"),
            ..Default::default()
        }))
        .ok()
    }

    /// A small, valid GLB with one coloured triangle and no animations.
    pub fn triangle_glb() -> Vec<u8> {
        triangle_glb_with(false)
    }

    /// The same triangle, sliding two units right over a one-second clip called "Slide".
    pub fn animated_triangle_glb() -> Vec<u8> {
        triangle_glb_with(true)
    }

    fn triangle_glb_with(animate: bool) -> Vec<u8> {
        let mut bin = Vec::new();
        for position in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for f in position {
                bin.extend(f.to_le_bytes());
            }
        }
        let (views, accessors, animations) = if animate {
            for t in [0.0_f32, 1.0] {
                bin.extend(t.to_le_bytes());
            }
            for x in [0.0_f32, 2.0] {
                for f in [x, 0.0, 0.0] {
                    bin.extend(f.to_le_bytes());
                }
            }
            (
                r#", {"buffer": 0, "byteOffset": 36, "byteLength": 8},
                    {"buffer": 0, "byteOffset": 44, "byteLength": 24}"#,
                r#", {"bufferView": 1, "componentType": 5126, "count": 2, "type": "SCALAR",
                      "min": [0.0], "max": [1.0]},
                    {"bufferView": 2, "componentType": 5126, "count": 2, "type": "VEC3"}"#,
                r#", "animations": [{"name": "Slide",
                    "samplers": [{"input": 1, "output": 2, "interpolation": "LINEAR"}],
                    "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}]}]"#,
            )
        } else {
            ("", "", "")
        };
        let json = format!(
            r#"{{
            "asset": {{"version": "2.0"}},
            "scene": 0, "scenes": [{{"nodes": [0]}}],
            "nodes": [{{"mesh": 0}}],
            "materials": [{{"pbrMetallicRoughness": {{"baseColorFactor": [0.2, 0.8, 0.5, 1]}}}}],
            "meshes": [{{"primitives": [{{"material": 0, "attributes": {{"POSITION": 0}}}}]}}],
            "buffers": [{{"byteLength": {len}}}],
            "bufferViews": [{{"buffer": 0, "byteOffset": 0, "byteLength": 36}}{views}],
            "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]}}{accessors}]{animations}
        }}"#,
            len = bin.len()
        );
        let mut json = json.into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = b"glTF".to_vec();
        out.extend(2_u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::test_support::*;
    use super::*;

    #[test]
    fn a_sheet_is_rendered_in_order_and_has_the_promised_size() {
        let Some((device, queue)) = headless_gpu() else {
            eprintln!("skipped: no headless wgpu adapter");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("triangle.glb");
        std::fs::write(&path, triangle_glb()).unwrap();
        let source = Source::File(path);
        let request = SheetRequest {
            key: "tester".into(),
            pilot: "Tester テスト".into(),
            fingerprint: Fingerprint::of(&source),
            source,
            plan: PosePlan::Views,
        };
        let progress = RefCell::new(Vec::new());
        let output = generate(
            device,
            queue,
            &request,
            |step| progress.borrow_mut().push(step),
            || false,
        )
        .expect("the sheet renders");
        let steps = progress.borrow();
        assert_eq!(steps.first(), Some(&Progress::Loading));
        assert_eq!(steps.last(), Some(&Progress::Compositing));
        assert_eq!(
            steps
                .iter()
                .filter(|step| matches!(step, Progress::Rendering { .. }))
                .count(),
            10
        );
        assert!(steps.contains(&Progress::Rendering { done: 9, total: 9 }));

        let image = image::load_from_memory(&output.png).unwrap();
        assert_eq!((image.width(), image.height()), (SHEET_W, SHEET_H));
        assert!(output.clips.is_empty());
        if let Some(sample) = std::env::var_os("NDIV_SHEET_SAMPLE") {
            std::fs::write(sample, &output.png).unwrap();
        }
    }

    #[test]
    fn auto_uses_the_embedded_clip_for_its_poses() {
        let Some((device, queue)) = headless_gpu() else {
            eprintln!("skipped: no headless wgpu adapter");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("slide.glb");
        std::fs::write(&path, animated_triangle_glb()).unwrap();
        let source = Source::File(path);
        let request = SheetRequest {
            key: "tester".into(),
            pilot: "Tester".into(),
            fingerprint: Fingerprint::of(&source),
            source,
            plan: PosePlan::Auto,
        };
        let output = generate(device, queue, &request, |_| {}, || false).unwrap();
        assert_eq!(output.clips.len(), 1);
        assert_eq!(output.clips[0].name, "Slide");
        let image = image::load_from_memory(&output.png).unwrap();
        assert_eq!((image.width(), image.height()), (SHEET_W, SHEET_H));
    }

    #[test]
    fn an_already_cancelled_job_does_no_work() {
        let Some((device, queue)) = headless_gpu() else {
            return;
        };
        let source = Source::File(PathBuf::from("not-read.glb"));
        let request = SheetRequest {
            key: "tester".into(),
            pilot: "Tester".into(),
            fingerprint: Fingerprint::of(&source),
            source,
            plan: PosePlan::Auto,
        };
        let result = generate(device, queue, &request, |_| {}, || true);
        assert!(matches!(result, Err(GenerateError::Cancelled)));
    }

    #[test]
    fn counters_are_grouped_and_byte_sizes_are_short() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1234567), "1,234,567");
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(2048), "2.0 KB");
        assert_eq!(bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
