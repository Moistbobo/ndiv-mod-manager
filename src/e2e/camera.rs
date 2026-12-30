//! Pictures of the window, drawn on the graphics card with no window. Only taken when
//! `NDIV_SHOTS` names a folder for them.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;

use eframe::egui::mutex::RwLock;
use eframe::egui::{self, FullOutput};
use eframe::egui_wgpu::{RenderState, Renderer, RendererOptions, ScreenDescriptor};
use eframe::wgpu;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Camera {
    pub gpu: RenderState,
    dir: PathBuf,
    last: Vec<egui::epaint::ClippedShape>,
}

impl Camera {
    pub fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("NDIV_SHOTS")?);
        std::fs::create_dir_all(&dir).unwrap();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("no graphics adapter to draw the pictures with");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let renderer = Renderer::new(&device, FORMAT, RendererOptions::default());
        Some(Self {
            gpu: RenderState {
                available_adapters: vec![adapter.clone()],
                adapter,
                instance,
                device,
                queue,
                target_format: FORMAT,
                renderer: Arc::new(RwLock::new(renderer)),
            },
            dir,
            last: Vec::new(),
        })
    }

    /// Every frame goes through here: textures such as the letters are sent once.
    pub fn follow(&mut self, output: &FullOutput) {
        let mut renderer = self.gpu.renderer.write();
        for (id, deltas) in &output.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(&self.gpu.device, &self.gpu.queue, *id, delta);
            }
        }
        for id in &output.textures_delta.free {
            renderer.free_texture(id);
        }
        self.last.clone_from(&output.shapes);
    }

    /// Writes the last frame to `<name>.png`.
    pub fn take(&mut self, ctx: &egui::Context, size: egui::Vec2, name: &str) {
        let (width, height) = (size.x as u32, size.y as u32);
        let jobs = ctx.tessellate(self.last.clone(), 1.0);
        let screen = ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: 1.0,
        };
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        // Rows of a copy start on a 256 byte boundary.
        let row = (width * 4).next_multiple_of(256);
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut renderer = self.gpu.renderer.write();
        let extra = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
        {
            let view = target.create_view(&Default::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            renderer.render(&mut pass, &jobs, &screen);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        queue.submit(extra.into_iter().chain([encoder.finish()]));
        let (tx, rx) = mpsc::channel();
        readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        rx.recv().unwrap().unwrap();
        let data = readback.slice(..).get_mapped_range().unwrap();
        let pixels: Vec<u8> = data
            .chunks(row as usize)
            .flat_map(|line| &line[..width as usize * 4])
            .copied()
            .collect();
        image::RgbaImage::from_raw(width, height, pixels)
            .unwrap()
            .save(self.dir.join(format!("{name}.png")))
            .unwrap();
    }
}
