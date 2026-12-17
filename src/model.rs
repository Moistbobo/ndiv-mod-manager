//! Reads a `.glb` into triangles in its rest pose, for the preview. Animations, morph
//! targets and every texture but the base color are left out.

use crate::text;
use std::io::Read;
use std::path::{Path, PathBuf};

use glam::{Mat3, Mat4, Vec3, Vec4};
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

/// Y is up and the front faces +Z.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub parts: Vec<Part>,
    pub textures: Vec<Texture>,
    pub min: [f32; 3],
    pub max: [f32; 3],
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
    let bytes = source.read()?;
    // A damaged file can trip an assertion inside the parser.
    std::panic::catch_unwind(|| parse(&bytes)).unwrap_or_else(|_| Err(text::model_damaged().into()))
}

fn parse(bytes: &[u8]) -> Result<Model, String> {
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

    let data = |b: buffer::Buffer| buffers.get(b.index()).map(|d| d.0.as_slice());
    let mut model = Model::default();
    // Image index to texture index, so a shared image is converted once.
    let mut used = vec![None; images.len()];
    for node in shown {
        let Some(mesh) = node.mesh() else { continue };
        let global = globals[node.index()].unwrap_or(Mat4::IDENTITY);
        // A skinned mesh is placed by its joints alone, not by its own node.
        let joints: Vec<Mat4> = match node.skin() {
            Some(skin) => {
                let inverse: Vec<Mat4> = skin
                    .reader(data)
                    .read_inverse_bind_matrices()
                    .map(|m| m.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                    .unwrap_or_default();
                skin.joints()
                    .enumerate()
                    .map(|(i, j)| {
                        globals[j.index()].unwrap_or(Mat4::IDENTITY)
                            * inverse.get(i).copied().unwrap_or(Mat4::IDENTITY)
                    })
                    .collect()
            }
            None => Vec::new(),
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
            model.indices.extend(indices.iter().map(|i| start + i));
        }
    }

    if model.indices.is_empty() {
        return Err(text::model_no_triangles().into());
    }
    let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
    for &i in &model.indices {
        let p = Vec3::from(model.vertices[i as usize].position);
        min = min.min(p);
        max = max.max(p);
    }
    model.min = min.to_array();
    model.max = max.to_array();
    Ok(model)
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
    fn glb(extensions: &str) -> Vec<u8> {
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
                {{"buffer": 0, "byteOffset": 48, "byteLength": 48}}
            ],
            "accessors": [
                {{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                  "min": [0, 0, 0], "max": [1, 1, 0.5]}},
                {{"bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4"}},
                {{"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4"}}
            ]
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

    #[test]
    fn a_skinned_model_is_posed_by_its_joints() {
        let m = load_bytes("a.glb", &glb("")).unwrap();
        assert_eq!(m.indices, [0, 1, 2]);
        assert_eq!((m.min, m.max), ([0.0, 1.0, 0.0], [1.0, 2.0, 0.5]));
        assert_eq!(m.vertices[0].color, [0.5, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        assert!(load_bytes("a.glb", b"model").is_err());
        let whole = glb("");
        assert!(load_bytes("a.glb", &whole[..whole.len() - 40]).is_err());
    }
}
