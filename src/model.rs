//! Reads a `.glb` for the preview and contact sheets. The model is flattened into triangles;
//! contact sheets can also sample the clips embedded in the file. Morph targets and every
//! texture but the base color are left out.

use crate::text;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation, Property};
use gltf::{buffer, image, material::AlphaMode, mesh::Mode};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Linear: the material's base color times the vertex color.
    pub color: [f32; 4],
}

/// A run of `Model::indices` drawn with one texture.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub first: u32,
    pub count: u32,
    /// Index into `Model::textures`.
    pub texture: Option<usize>,
    /// Pixels with less alpha than this are not drawn.
    pub cutoff: f32,
}

/// sRGB, four bytes a pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Counts and sizes worth showing beside a model. Vertices are the source vertices, before
/// primitives are expanded into the preview buffers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelInfo {
    pub triangles: usize,
    pub vertices: usize,
    pub primitives: usize,
    pub materials: usize,
    pub textures: usize,
    pub skins: usize,
    pub clips: usize,
}

/// Y is up and the front faces +Z.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub textures: Vec<Texture>,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub info: ModelInfo,
}

/// A model ready to draw, plus the data needed to pose it when it has animation clips.
#[derive(Debug, Clone)]
pub struct Asset {
    pub model: Model,
    pub rig: Option<Rig>,
}

/// Where a model's bytes are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    Zipped { zip: PathBuf, entry: String },
}

impl Source {
    /// The file on disk that holds the model.
    pub fn file(&self) -> &Path {
        match self {
            Source::File(path) => path,
            Source::Zipped { zip, .. } => zip,
        }
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        let err = |e: &dyn std::fmt::Display| e.to_string();
        match self {
            Source::File(path) => std::fs::read(path).map_err(|e| err(&e)),
            Source::Zipped { zip, entry } => {
                let file = std::fs::File::open(zip).map_err(|e| err(&e))?;
                let mut zip = zip::ZipArchive::new(file).map_err(|e| err(&e))?;
                let mut entry = zip.by_name(entry).map_err(|e| err(&e))?;
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).map_err(|e| err(&e))?;
                Ok(bytes)
            }
        }
    }
}

pub fn load(source: &Source) -> Result<Model, String> {
    load_asset(source).map(|asset| asset.model)
}

pub fn load_asset(source: &Source) -> Result<Asset, String> {
    let bytes = source.read()?;
    // A damaged file can trip an assertion inside the parser.
    std::panic::catch_unwind(|| parse(&bytes)).unwrap_or_else(|_| Err(text::model_damaged().into()))
}

/// A name and length for one embedded animation clip.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipInfo {
    pub name: String,
    pub duration: f32,
}

/// Geometry in one pose. It has the same vertices and indices layout as the rest model, so the
/// texture and material bindings made for that model can draw it unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// The skeleton, source primitives and sampled channels of an animated model.
#[derive(Debug, Clone)]
pub struct Rig {
    nodes: Vec<RigNode>,
    primitives: Vec<RigPrimitive>,
    clips: Vec<Clip>,
}

#[derive(Debug, Clone)]
struct RigNode {
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
}

#[derive(Debug, Clone)]
struct RigPrimitive {
    node: usize,
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    joints: Vec<[u16; 4]>,
    weights: Vec<[f32; 4]>,
    indices: Vec<u32>,
    skin: Option<SkinBinding>,
}

#[derive(Debug, Clone)]
struct SkinBinding {
    joints: Vec<usize>,
    inverse_bind: Vec<Mat4>,
}

#[derive(Debug, Clone)]
struct Clip {
    name: String,
    duration: f32,
    channels: Vec<Channel>,
}

#[derive(Debug, Clone)]
struct Channel {
    node: usize,
    property: Property,
    sampling: Sampling,
    inputs: Vec<f32>,
    /// Four components per key. Cubic splines have three keys per input: in-tangent, value,
    /// out-tangent.
    values: Vec<[f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sampling {
    Step,
    Linear,
    Cubic,
}

impl Rig {
    pub fn clips(&self) -> Vec<ClipInfo> {
        self.clips
            .iter()
            .map(|clip| ClipInfo {
                name: clip.name.clone(),
                duration: clip.duration,
            })
            .collect()
    }

    pub fn clip(&self, index: usize) -> Option<ClipInfo> {
        self.clips.get(index).map(|clip| ClipInfo {
            name: clip.name.clone(),
            duration: clip.duration,
        })
    }

    /// Poses the skeleton at `time` seconds into `clip`. A missing clip or bad index is an error
    /// the sheet can show; partially bad channels are skipped while the clip is read.
    pub fn pose(&self, clip: usize, time: f32) -> Result<Pose, String> {
        let clip = self
            .clips
            .get(clip)
            .ok_or_else(|| text::sheet_missing_clip().to_owned())?;
        let time = time.clamp(0.0, clip.duration);
        let mut locals: Vec<(Vec3, Quat, Vec3)> = self
            .nodes
            .iter()
            .map(|n| (n.translation, n.rotation, n.scale))
            .collect();
        for channel in &clip.channels {
            let Some(target) = locals.get_mut(channel.node) else {
                continue;
            };
            let v = channel.sample(time);
            match channel.property {
                Property::Translation => target.0 = Vec3::new(v[0], v[1], v[2]),
                Property::Rotation => {
                    let q = Quat::from_xyzw(v[0], v[1], v[2], v[3]);
                    target.1 = normalize_quat(q);
                }
                Property::Scale => target.2 = Vec3::new(v[0], v[1], v[2]),
                Property::MorphTargetWeights => {}
            }
        }

        let mut globals = vec![Mat4::IDENTITY; self.nodes.len()];
        let mut seen = vec![0_u8; self.nodes.len()];
        for node in 0..self.nodes.len() {
            global(node, &self.nodes, &locals, &mut globals, &mut seen);
        }

        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for primitive in &self.primitives {
            let global = globals[primitive.node];
            let skin_mats: Vec<Mat4> = primitive
                .skin
                .as_ref()
                .map(|skin| {
                    skin.joints
                        .iter()
                        .enumerate()
                        .map(|(i, &joint)| {
                            globals[joint]
                                * skin.inverse_bind.get(i).copied().unwrap_or(Mat4::IDENTITY)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let start = vertices.len() as u32;
            for (i, position) in primitive.positions.iter().enumerate() {
                let skinned = primitive.joints.get(i).zip(primitive.weights.get(i)).map(
                    |(bones, weights)| {
                        bones
                            .iter()
                            .zip(weights)
                            .filter(|(_, weight)| **weight > 0.0)
                            .fold(Mat4::ZERO, |sum, (&bone, &weight)| {
                                sum + skin_mats.get(usize::from(bone)).copied().unwrap_or(global)
                                    * weight
                            })
                    },
                );
                let place = match skinned {
                    Some(m) if !skin_mats.is_empty() && m != Mat4::ZERO => m,
                    _ => global,
                };
                let normal = primitive.normals.get(i).copied().unwrap_or(Vec3::Y);
                vertices.push(Vertex {
                    position: place.transform_point3(*position).to_array(),
                    normal: (Mat3::from_mat4(place) * normal)
                        .normalize_or_zero()
                        .to_array(),
                    uv: primitive.uvs.get(i).copied().unwrap_or_default(),
                    color: primitive.colors.get(i).copied().unwrap_or([1.0; 4]),
                });
            }
            indices.extend(primitive.indices.iter().map(|i| start + i));
        }
        let (min, max) = bounds(&vertices, &indices)?;
        Ok(Pose {
            vertices,
            indices,
            min,
            max,
        })
    }
}

/// Global matrix of a node, following parents wherever they sit in the file.
fn global(
    node: usize,
    nodes: &[RigNode],
    locals: &[(Vec3, Quat, Vec3)],
    globals: &mut [Mat4],
    seen: &mut [u8],
) -> Mat4 {
    if seen[node] == 2 {
        return globals[node];
    }
    // A cycle is invalid glTF. Treat the node as a root rather than recursing forever.
    if seen[node] == 1 {
        return Mat4::IDENTITY;
    }
    seen[node] = 1;
    let (t, r, s) = locals[node];
    let local = Mat4::from_scale_rotation_translation(s, r, t);
    let matrix = match nodes[node].parent {
        Some(parent) if parent != node => global(parent, nodes, locals, globals, seen) * local,
        _ => local,
    };
    seen[node] = 2;
    globals[node] = matrix;
    matrix
}

impl Channel {
    fn sample(&self, time: f32) -> [f32; 4] {
        let Some(first) = self.inputs.first().copied() else {
            return [0.0; 4];
        };
        let last_key = self.inputs.len().saturating_sub(1);
        let last = self.inputs[last_key];
        let key = |i: usize| -> [f32; 4] {
            if self.sampling == Sampling::Cubic {
                self.values
                    .get(i * 3 + 1)
                    .copied()
                    .unwrap_or(self.values.get(i).copied().unwrap_or_default())
            } else {
                self.values.get(i).copied().unwrap_or_default()
            }
        };
        if time <= first {
            return key(0);
        }
        if time >= last {
            return key(last_key);
        }
        let i = self
            .inputs
            .partition_point(|&t| t <= time)
            .saturating_sub(1)
            .min(last_key.saturating_sub(1));
        let t0 = self.inputs[i];
        let t1 = self.inputs.get(i + 1).copied().unwrap_or(t0);
        let dt = (t1 - t0).max(f32::EPSILON);
        let a = key(i);
        let b = key(i + 1);
        let out = match self.sampling {
            Sampling::Step => a,
            Sampling::Linear => lerp(a, b, (time - t0) / dt),
            Sampling::Cubic => {
                let tangent_out = self.values.get(i * 3 + 2).copied().unwrap_or_default();
                let tangent_in = self.values.get((i + 1) * 3).copied().unwrap_or_default();
                let s = (time - t0) / dt;
                let (s2, s3) = (s * s, s * s * s);
                let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
                let h10 = s3 - 2.0 * s2 + s;
                let h01 = -2.0 * s3 + 3.0 * s2;
                let h11 = s3 - s2;
                let mut v = [0.0; 4];
                for c in 0..4 {
                    v[c] = h00 * a[c]
                        + h10 * dt * tangent_out[c]
                        + h01 * b[c]
                        + h11 * dt * tangent_in[c];
                }
                v
            }
        };
        match self.property {
            Property::Rotation => {
                let q = Quat::from_xyzw(out[0], out[1], out[2], out[3]);
                normalize_quat(q).to_array()
            }
            _ => out,
        }
    }
}

fn normalize_quat(q: Quat) -> Quat {
    if q.length_squared() > f32::EPSILON {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

fn lerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut out = [0.0; 4];
    for c in 0..4 {
        out[c] = a[c] + (b[c] - a[c]) * t;
    }
    out
}

fn parse(bytes: &[u8]) -> Result<Asset, String> {
    // Without this the parser reads anything else as JSON, and says so in those terms.
    if !bytes.starts_with(b"glTF") {
        return Err(text::not_glb().into());
    }
    let (doc, buffers, images) = gltf::import_slice(bytes).map_err(|e| e.to_string())?;

    // Where every node of the shown scene ends up, parents before children.
    let mut globals = vec![None; doc.nodes().len()];
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or(text::model_no_scene())?;
    let mut queue: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    let mut shown = Vec::new();
    while let Some((node, parent)) = queue.pop() {
        if globals[node.index()].is_some() {
            continue;
        }
        let global = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        globals[node.index()] = Some(global);
        queue.extend(node.children().map(|c| (c, global)));
        shown.push(node);
    }
    shown.sort_by_key(|n| n.index());

    let has_animations = doc.animations().len() > 0;
    let nodes: Vec<RigNode> = if has_animations {
        let mut parents = vec![None; doc.nodes().len()];
        for node in doc.nodes() {
            for child in node.children() {
                parents[child.index()] = Some(node.index());
            }
        }
        doc.nodes()
            .map(|node| {
                let (translation, rotation, scale) = node.transform().decomposed();
                RigNode {
                    parent: parents[node.index()],
                    translation: Vec3::from(translation),
                    rotation: normalize_quat(Quat::from_xyzw(
                        rotation[0],
                        rotation[1],
                        rotation[2],
                        rotation[3],
                    )),
                    scale: Vec3::from(scale),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut rig_primitives = Vec::new();
    let mut material_ids = BTreeSet::new();
    let mut skin_ids = BTreeSet::new();
    let mut source_vertices = 0_usize;

    let data = |b: buffer::Buffer| buffers.get(b.index()).map(|d| d.0.as_slice());
    let mut model = Model::default();
    // Image index to texture index, so a shared image is converted once.
    let mut used = vec![None; images.len()];
    for node in shown {
        let Some(mesh) = node.mesh() else { continue };
        let global = globals[node.index()].unwrap_or(Mat4::IDENTITY);
        if let Some(skin) = node.skin() {
            skin_ids.insert(skin.index());
        }
        // A skinned mesh is placed by its joints alone, not by its own node.
        let (joints, skin_binding): (Vec<Mat4>, Option<SkinBinding>) = match node.skin() {
            Some(skin) => {
                let inverse: Vec<Mat4> = skin
                    .reader(data)
                    .read_inverse_bind_matrices()
                    .map(|m| m.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                    .unwrap_or_default();
                let ids: Vec<usize> = skin.joints().map(|j| j.index()).collect();
                let mats = ids
                    .iter()
                    .enumerate()
                    .map(|(i, &j)| {
                        globals[j].unwrap_or(Mat4::IDENTITY)
                            * inverse.get(i).copied().unwrap_or(Mat4::IDENTITY)
                    })
                    .collect();
                let binding = SkinBinding {
                    joints: ids,
                    inverse_bind: inverse,
                };
                (mats, Some(binding))
            }
            None => (Vec::new(), None),
        };
        for prim in mesh.primitives() {
            if prim.mode() != Mode::Triangles {
                continue;
            }
            let reader = prim.reader(data);
            let Some(positions) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<Vec3> = positions.map(Vec3::from).collect();
            let count = positions.len();
            let mut indices: Vec<u32> = match reader.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..count as u32).collect(),
            };
            indices.truncate(indices.len() / 3 * 3);
            if indices.iter().any(|&i| i as usize >= count) {
                return Err(text::model_bad_triangle().into());
            }

            let material = prim.material();
            material_ids.insert(material.index().unwrap_or(usize::MAX));
            source_vertices += count;
            let pbr = material.pbr_metallic_roughness();
            let factor = Vec4::from(pbr.base_color_factor());
            let base = pbr.base_color_texture();
            let set = base.as_ref().map_or(0, |t| t.tex_coord());
            let normals: Vec<Vec3> = match reader.read_normals() {
                Some(n) => n.map(Vec3::from).collect(),
                None => smooth_normals(&positions, &indices),
            };
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(set)
                .map(|t| t.into_f32().collect())
                .unwrap_or_default();
            let colors: Vec<[f32; 4]> = reader
                .read_colors(0)
                .map(|c| c.into_rgba_f32().collect())
                .unwrap_or_default();
            let bones: Vec<[u16; 4]> = reader
                .read_joints(0)
                .map(|j| j.into_u16().collect())
                .unwrap_or_default();
            let weights: Vec<[f32; 4]> = reader
                .read_weights(0)
                .map(|w| w.into_f32().collect())
                .unwrap_or_default();

            let start = model.vertices.len() as u32;
            for (i, position) in positions.iter().enumerate() {
                let skinned = bones.get(i).zip(weights.get(i)).map(|(b, w)| {
                    b.iter().zip(w).filter(|(_, w)| **w > 0.0).fold(
                        Mat4::ZERO,
                        |sum, (&bone, &weight)| {
                            sum + joints.get(usize::from(bone)).copied().unwrap_or(global) * weight
                        },
                    )
                });
                let place = match skinned {
                    Some(m) if !joints.is_empty() && m != Mat4::ZERO => m,
                    _ => global,
                };
                let normal = normals.get(i).copied().unwrap_or(Vec3::Y);
                let tint = colors.get(i).copied().map_or(Vec4::ONE, Vec4::from);
                model.vertices.push(Vertex {
                    position: place.transform_point3(*position).to_array(),
                    normal: (Mat3::from_mat4(place) * normal)
                        .normalize_or_zero()
                        .to_array(),
                    uv: uvs.get(i).copied().unwrap_or_default(),
                    color: (factor * tint).to_array(),
                });
            }

            let texture = base.and_then(|t| {
                let at = t.texture().source().index();
                let slot = used.get_mut(at)?;
                if slot.is_none() {
                    model.textures.push(rgba(&images[at])?);
                    *slot = Some(model.textures.len() - 1);
                }
                *slot
            });
            model.parts.push(Part {
                first: model.indices.len() as u32,
                count: indices.len() as u32,
                texture,
                cutoff: match material.alpha_mode() {
                    AlphaMode::Opaque => 0.0,
                    AlphaMode::Mask => material.alpha_cutoff().unwrap_or(0.5),
                    AlphaMode::Blend => 0.5,
                },
            });
            if has_animations {
                rig_primitives.push(RigPrimitive {
                    node: node.index(),
                    positions: positions.clone(),
                    normals: normals.clone(),
                    uvs: uvs.clone(),
                    colors: colors
                        .iter()
                        .map(|c| (factor * Vec4::from(*c)).to_array())
                        .collect(),
                    joints: bones,
                    weights,
                    indices: indices.clone(),
                    skin: skin_binding.clone(),
                });
            }
            model.indices.extend(indices.iter().map(|i| start + i));
        }
    }

    if model.indices.is_empty() {
        return Err(text::model_no_triangles().into());
    }
    let (min, max) = bounds(&model.vertices, &model.indices)?;
    model.min = min;
    model.max = max;
    let clips = if has_animations {
        Some(read_clips(&doc, data)?)
    } else {
        None
    };
    model.info = ModelInfo {
        triangles: model.indices.len() / 3,
        vertices: source_vertices,
        primitives: model.parts.len(),
        materials: material_ids.len(),
        textures: model.textures.len(),
        skins: skin_ids.len(),
        clips: clips.as_ref().map_or(0, Vec::len),
    };
    let rig = clips.map(|clips| Rig {
        nodes,
        primitives: rig_primitives,
        clips,
    });
    Ok(Asset { model, rig })
}

fn read_clips<'a>(
    doc: &'a gltf::Document,
    data: impl Clone + Fn(buffer::Buffer<'a>) -> Option<&'a [u8]>,
) -> Result<Vec<Clip>, String> {
    let mut clips = Vec::new();
    for (index, animation) in doc.animations().enumerate() {
        let mut channels = Vec::new();
        let mut duration = 0.0_f32;
        for channel in animation.channels() {
            let target = channel.target();
            let property = target.property();
            if property == Property::MorphTargetWeights {
                continue;
            }
            let sampler = channel.sampler();
            let sampling = match sampler.interpolation() {
                Interpolation::Step => Sampling::Step,
                Interpolation::Linear => Sampling::Linear,
                Interpolation::CubicSpline => Sampling::Cubic,
            };
            let reader = channel.reader(data.clone());
            let Some(inputs) = reader.read_inputs() else {
                continue;
            };
            let inputs: Vec<f32> = inputs.collect();
            if inputs.is_empty() {
                continue;
            }
            let Some(outputs) = reader.read_outputs() else {
                continue;
            };
            let values: Vec<[f32; 4]> = match outputs {
                ReadOutputs::Translations(it) => it.map(|v| [v[0], v[1], v[2], 0.0]).collect(),
                ReadOutputs::Rotations(rotations) => rotations.into_f32().collect(),
                ReadOutputs::Scales(it) => it.map(|v| [v[0], v[1], v[2], 1.0]).collect(),
                ReadOutputs::MorphTargetWeights(_) => continue,
            };
            if values.len() < if sampling == Sampling::Cubic { 3 } else { 1 } {
                continue;
            }
            duration = duration.max(inputs.last().copied().unwrap_or(0.0));
            channels.push(Channel {
                node: target.node().index(),
                property,
                sampling,
                inputs,
                values,
            });
        }
        clips.push(Clip {
            name: animation
                .name()
                .map(str::to_owned)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("Clip {}", index + 1)),
            duration,
            channels,
        });
    }
    Ok(clips)
}

fn bounds(vertices: &[Vertex], indices: &[u32]) -> Result<([f32; 3], [f32; 3]), String> {
    let Some(first) = indices.first().copied() else {
        return Err(text::model_no_triangles().into());
    };
    let mut min = Vec3::from(vertices[first as usize].position);
    let mut max = min;
    for &i in indices {
        let p = Vec3::from(vertices[i as usize].position);
        min = min.min(p);
        max = max.max(p);
    }
    Ok((min.to_array(), max.to_array()))
}

fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = (*t).map(|i| positions[i as usize]);
        let face = (b - a).cross(c - a);
        for &i in t {
            normals[i as usize] += face;
        }
    }
    normals.into_iter().map(Vec3::normalize_or_zero).collect()
}

/// `None` for the floating point formats, which a base color never uses.
fn rgba(data: &image::Data) -> Option<Texture> {
    use image::Format;
    // Bytes a channel, then channels. 16 bit values are little endian: keep the high byte.
    let (width, channels) = match data.format {
        Format::R8 => (1, 1),
        Format::R8G8 => (1, 2),
        Format::R8G8B8 => (1, 3),
        Format::R8G8B8A8 => (1, 4),
        Format::R16 => (2, 1),
        Format::R16G16 => (2, 2),
        Format::R16G16B16 => (2, 3),
        Format::R16G16B16A16 => (2, 4),
        Format::R32G32B32FLOAT | Format::R32G32B32A32FLOAT => return None,
    };
    let rgba = data
        .pixels
        .chunks_exact(width * channels)
        .flat_map(|px| {
            let c = |n: usize| px[n * width + width - 1];
            match channels {
                1 => [c(0), c(0), c(0), 255],
                2 => [c(0), c(0), c(0), c(1)],
                3 => [c(0), c(1), c(2), 255],
                _ => [c(0), c(1), c(2), c(3)],
            }
        })
        .collect();
    Some(Texture {
        width: data.width,
        height: data.height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One triangle skinned to a joint one unit up, on a mesh node that is off to the side.
    fn glb(extensions: &str, animate: bool) -> Vec<u8> {
        let mut bin = Vec::new();
        for f in [0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.5] {
            bin.extend(f.to_le_bytes());
        }
        bin.extend([0_u8; 12]); // joints: all the first
        for _ in 0..3 {
            for w in [1.0_f32, 0.0, 0.0, 0.0] {
                bin.extend(w.to_le_bytes());
            }
        }
        let (extra_views, extra_accessors, animations) = if animate {
            // The joint lifts from y=1 to y=3 between t=0 and t=1.
            for t in [0.0_f32, 1.0] {
                bin.extend(t.to_le_bytes());
            }
            for y in [1.0_f32, 3.0] {
                for f in [0.0_f32, y, 0.0] {
                    bin.extend(f.to_le_bytes());
                }
            }
            (
                r#", {"buffer": 0, "byteOffset": 96, "byteLength": 8},
                    {"buffer": 0, "byteOffset": 104, "byteLength": 24}"#,
                r#", {"bufferView": 3, "componentType": 5126, "count": 2, "type": "SCALAR",
                      "min": [0.0], "max": [1.0]},
                    {"bufferView": 4, "componentType": 5126, "count": 2, "type": "VEC3"}"#,
                r#", "animations": [{"name": "Lift",
                    "samplers": [{"input": 3, "output": 4, "interpolation": "LINEAR"}],
                    "channels": [{"sampler": 0, "target": {"node": 1, "path": "translation"}}]}]"#,
            )
        } else {
            ("", "", "")
        };
        let json = format!(
            r#"{{
            "asset": {{"version": "2.0"}}, {extensions}
            "scene": 0, "scenes": [{{"nodes": [0, 1]}}],
            "nodes": [
                {{"mesh": 0, "skin": 0, "translation": [9, 9, 9]}},
                {{"translation": [0, 1, 0]}}
            ],
            "skins": [{{"joints": [1]}}],
            "materials": [{{"pbrMetallicRoughness": {{"baseColorFactor": [0.5, 1, 1, 1]}}}}],
            "meshes": [{{"primitives": [{{"material": 0,
                "attributes": {{"POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2}}}}]}}],
            "buffers": [{{"byteLength": {len}}}],
            "bufferViews": [
                {{"buffer": 0, "byteOffset": 0, "byteLength": 36}},
                {{"buffer": 0, "byteOffset": 36, "byteLength": 12}},
                {{"buffer": 0, "byteOffset": 48, "byteLength": 48}}{extra_views}
            ],
            "accessors": [
                {{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                  "min": [0, 0, 0], "max": [1, 1, 0.5]}},
                {{"bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4"}},
                {{"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4"}}{extra_accessors}
            ]{animations}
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

    fn load_bytes(name: &str, bytes: &[u8]) -> Result<Model, String> {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        load(&Source::File(path))
    }

    fn load_asset_bytes(name: &str, bytes: &[u8]) -> Result<Asset, String> {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        load_asset(&Source::File(path))
    }

    #[test]
    fn a_skinned_model_is_posed_by_its_joints() {
        let m = load_bytes("a.glb", &glb("", false)).unwrap();
        assert_eq!(m.indices, [0, 1, 2]);
        assert_eq!((m.min, m.max), ([0.0, 1.0, 0.0], [1.0, 2.0, 0.5]));
        assert_eq!(m.vertices[0].color, [0.5, 1.0, 1.0, 1.0]);
        assert_eq!(m.info.triangles, 1);
        assert_eq!(m.info.vertices, 3);
        assert_eq!(m.info.materials, 1);
        assert_eq!(m.info.clips, 0);
    }

    #[test]
    fn an_embedded_clip_lifts_the_joint() {
        let asset = load_asset_bytes("lift.glb", &glb("", true)).unwrap();
        assert_eq!(asset.model.info.clips, 1);
        assert_eq!(asset.model.info.skins, 1);
        let rig = asset.rig.as_ref().expect("animated models keep their rig");
        assert_eq!(rig.clips().len(), 1);
        assert_eq!(rig.clips()[0].name, "Lift");
        assert_eq!(rig.clips()[0].duration, 1.0);

        let start = rig.pose(0, 0.0).unwrap();
        let half = rig.pose(0, 0.5).unwrap();
        let end = rig.pose(0, 1.0).unwrap();
        assert!((start.vertices[0].position[1] - 1.0).abs() < 1e-5);
        assert!((half.vertices[0].position[1] - 2.0).abs() < 1e-5);
        assert!((end.vertices[0].position[1] - 3.0).abs() < 1e-5);
        assert_eq!(end.vertices.len(), asset.model.vertices.len());
        assert_eq!(end.indices, asset.model.indices);
        assert!(rig.pose(1, 0.0).is_err());
    }

    #[test]
    fn a_model_without_clips_has_no_rig() {
        let asset = load_asset_bytes("still.glb", &glb("", false)).unwrap();
        assert!(asset.rig.is_none());
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        assert!(load_bytes("a.glb", b"model").is_err());
        let whole = glb("", false);
        assert!(load_bytes("a.glb", &whole[..whole.len() - 40]).is_err());
    }
}
