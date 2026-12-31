//! A model written as a text `.tscn`, which the game loads without a Godot import. Nothing of the
//! model's own text is written: every name in the scene is one of the manager's.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use glam::{Mat3, Vec3};

use crate::model::{self, Missile, Model, Part, Texture};
use crate::{bounded, gltf_pack, text};

/// The longest side of a texture in a scene. It is stored uncompressed.
pub const MAX_TEXTURE_SIDE: u32 = 1024;
/// The largest scene written or copied.
pub const MAX_SCENE_BYTES: usize = 64 * 1024 * 1024;
/// The kinds of file a model can be picked from.
pub const EXTENSIONS: [&str; 3] = ["glb", "gltf", "tscn"];

/// Which way the picked model's nose points. The game wants it along -Z.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Nose {
    #[default]
    Forward,
    Back,
    Right,
    Left,
    Up,
    Down,
}

impl Nose {
    pub const ALL: [Self; 6] = [
        Self::Forward,
        Self::Back,
        Self::Right,
        Self::Left,
        Self::Up,
        Self::Down,
    ];

    /// The turn that brings the nose to -Z, exact so that no vertex drifts.
    fn turn(self) -> Mat3 {
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        // Where the model's x, y and z axes go.
        match self {
            Self::Forward => Mat3::from_cols(x, y, z),
            Self::Back => Mat3::from_cols(-x, y, -z),
            Self::Right => Mat3::from_cols(-z, y, x),
            Self::Left => Mat3::from_cols(z, y, -x),
            Self::Up => Mat3::from_cols(x, -z, y),
            Self::Down => Mat3::from_cols(x, z, -y),
        }
    }
}

/// How the scene's meshes are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// One mesh, as the game draws only the first on a projectile.
    Single,
    /// A body, and a node for each missile so that the game can hide them as they leave.
    Rack,
}

/// A picked model file that can go into a mod.
pub enum Picked {
    /// A `.tscn`, copied as it is.
    Scene(Vec<u8>),
    /// A `.glb` or `.gltf`, converted.
    Model(Arc<Model>),
}

pub fn load(path: &Path) -> Result<Picked, String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let bytes = bounded::read_file(path, model::MAX_MODEL_BYTES).map_err(|error| {
        if bounded::is_too_large(&error) {
            text::model_too_large().to_owned()
        } else {
            error.to_string()
        }
    })?;
    match extension.as_str() {
        "tscn" => check_scene(bytes).map(Picked::Scene),
        "gltf" => {
            let folder = path
                .parent()
                .ok_or_else(|| text::model_damaged().to_owned())?;
            let glb = gltf_pack::pack(&bytes, &mut gltf_pack::folder_reader(folder))?;
            converted(&glb)
        }
        _ => converted(&bytes),
    }
}

fn converted(glb: &[u8]) -> Result<Picked, String> {
    Ok(Picked::Model(Arc::new(model::parse_guarded(glb)?.model)))
}

/// A scene that stands on its own: the files it refers to would not be in the mod.
fn check_scene(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let scene = std::str::from_utf8(&bytes).map_err(|_| text::not_a_scene())?;
    if !scene
        .trim_start_matches('\u{feff}')
        .starts_with("[gd_scene")
    {
        return Err(text::not_a_scene().into());
    }
    if scene.contains("[ext_resource") {
        return Err(text::scene_needs_files().into());
    }
    Ok(bytes)
}

fn bytes_value(bytes: &[u8]) -> String {
    format!("PackedByteArray(\"{}\")", base64::encode(bytes))
}

fn number(value: f32) -> Result<f32, String> {
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| text::model_bad_number().into())
}

/// One surface's buffers, in the layout of Godot's surface version 2.
struct Surface {
    positions: Vec<Vec3>,
    normals: Vec<u8>,
    attributes: Vec<u8>,
    indices: Vec<u32>,
}

/// A unit vector folded onto a square, two 16 bit numbers, as Godot stores a normal.
fn octahedron(normal: Vec3) -> [u8; 4] {
    let n = normal / (normal.x.abs() + normal.y.abs() + normal.z.abs()).max(f32::MIN_POSITIVE);
    let (x, y) = if n.z >= 0.0 {
        (n.x, n.y)
    } else {
        let sign = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        ((1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y))
    };
    let unit = |v: f32| ((v * 0.5 + 0.5) * 65535.0).clamp(0.0, 65535.0) as u16;
    let [a, b] = unit(x).to_le_bytes();
    let [c, d] = unit(y).to_le_bytes();
    [a, b, c, d]
}

fn surface(model: &Model, part: &Part, turn: Mat3, origin: Vec3) -> Result<Surface, String> {
    let damaged = || text::model_damaged().to_owned();
    let range = part.first as usize..(part.first + part.count) as usize;
    let mut out = Surface {
        positions: Vec::new(),
        normals: Vec::new(),
        attributes: Vec::new(),
        indices: Vec::new(),
    };
    let mut kept = HashMap::new();
    for triangle in model
        .indices
        .get(range)
        .ok_or_else(damaged)?
        .as_chunks::<3>()
        .0
    {
        // Godot's front faces wind clockwise, glTF's the other way.
        let order = if part.mirrored { [0, 1, 2] } else { [0, 2, 1] };
        for at in order {
            let index = triangle[at];
            let next = out.positions.len() as u32;
            let new = *kept.entry(index).or_insert(next);
            out.indices.push(new);
            if new != next {
                continue;
            }
            let vertex = model.vertices.get(index as usize).ok_or_else(damaged)?;
            let position = turn * Vec3::from(vertex.position) - origin;
            for value in position.to_array() {
                number(value)?;
            }
            out.positions.push(position);
            let normal = turn * Vec3::from(vertex.normal);
            let normal = if normal.is_finite() { normal } else { Vec3::Y };
            out.normals.extend(octahedron(normal));
            for channel in vertex.color {
                let channel = number(channel)?.clamp(0.0, 1.0);
                out.attributes.push((channel * 255.0).round() as u8);
            }
            for value in vertex.uv {
                out.attributes.extend(number(value)?.to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// Vertex, normal, colour, UV and index, at surface version 2.
const FORMAT: u64 = 1 | 2 | 8 | 16 | (1 << 12) | (1 << 35);

fn write_surface(out: &mut String, surface: &Surface, material: usize) -> Result<(), String> {
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    let mut vertices = Vec::new();
    for position in &surface.positions {
        low = low.min(*position);
        high = high.max(*position);
        for value in position.to_array() {
            vertices.extend(value.to_le_bytes());
        }
    }
    vertices.extend_from_slice(&surface.normals);
    let size = high - low;
    for value in size.to_array() {
        number(value)?;
    }
    let count = surface.positions.len();
    // The engine reads 2 byte indices up to this many vertices, and 4 byte ones past it.
    let short = count <= 1 << 16;
    let mut indices = Vec::new();
    for &index in &surface.indices {
        if short {
            indices.extend((index as u16).to_le_bytes());
        } else {
            indices.extend(index.to_le_bytes());
        }
    }
    let _ = write!(
        out,
        "{{\n\"aabb\": AABB({}, {}, {}, {}, {}, {}),\n\"attribute_data\": {},\n\
         \"format\": {FORMAT},\n\"index_count\": {},\n\"index_data\": {},\n\
         \"material\": SubResource(\"material{material}\"),\n\"primitive\": 3,\n\
         \"vertex_count\": {count},\n\"vertex_data\": {}\n}}",
        low.x,
        low.y,
        low.z,
        size.x,
        size.y,
        size.z,
        bytes_value(&surface.attributes),
        surface.indices.len(),
        bytes_value(&indices),
        bytes_value(&vertices),
    );
    Ok(())
}

/// The image and every smaller level of it, without which a far texture shimmers.
fn mipmaps(texture: &Texture) -> Result<(u32, u32, Vec<u8>), String> {
    let image = image::RgbaImage::from_raw(texture.width, texture.height, texture.rgba.clone())
        .filter(|image| image.width() > 0 && image.height() > 0)
        .ok_or_else(|| text::model_damaged().to_owned())?;
    let shrink = |image: &image::RgbaImage, width: u32, height: u32| {
        image::imageops::resize(
            image,
            width.max(1),
            height.max(1),
            image::imageops::FilterType::Triangle,
        )
    };
    let longest = image.width().max(image.height());
    let mut level = if longest > MAX_TEXTURE_SIDE {
        let side =
            |v: u32| (u64::from(v) * u64::from(MAX_TEXTURE_SIDE) / u64::from(longest)) as u32;
        shrink(&image, side(image.width()), side(image.height()))
    } else {
        image
    };
    let (width, height) = level.dimensions();
    let mut data = level.as_raw().clone();
    while level.width() > 1 || level.height() > 1 {
        level = shrink(&level, level.width() / 2, level.height() / 2);
        data.extend_from_slice(level.as_raw());
    }
    Ok((width, height, data))
}

/// What tells one material from another.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    texture: Option<usize>,
    cutoff: f32,
    double_sided: bool,
}

fn material(looks: &mut Vec<Look>, part: &Part) -> usize {
    let look = Look {
        texture: part.texture,
        cutoff: part.cutoff,
        double_sided: part.double_sided,
    };
    looks.iter().position(|l| *l == look).unwrap_or_else(|| {
        looks.push(look);
        looks.len() - 1
    })
}

/// The scene that shows `model` with its nose turned to -Z.
pub fn write(model: &Model, nose: Nose, layout: Layout) -> Result<String, String> {
    let turn = nose.turn();
    // Missile number 0 is the body.
    let mut meshes: BTreeMap<u8, (Vec3, Vec<&Part>)> = BTreeMap::new();
    for part in model.parts.iter().filter(|part| part.count >= 3) {
        let (number, origin) = match (layout, part.missile) {
            (Layout::Rack, Some(Missile { number, place })) => (number, turn * Vec3::from(place)),
            _ => (0, Vec3::ZERO),
        };
        let mesh = meshes.entry(number).or_insert((origin, Vec::new()));
        mesh.1.push(part);
    }
    if meshes.is_empty() {
        return Err(text::model_no_triangles().into());
    }

    let too_big = || text::scene_too_big().to_owned();
    let mut looks = Vec::new();
    let mut resources = String::new();
    let mut surfaces = Vec::new();
    for (number, (origin, parts)) in &meshes {
        let mut mesh = String::new();
        for (at, part) in parts.iter().enumerate() {
            if at > 0 {
                mesh.push_str(", ");
            }
            let look = material(&mut looks, part);
            write_surface(&mut mesh, &surface(model, part, turn, *origin)?, look)?;
            if mesh.len() > MAX_SCENE_BYTES {
                return Err(too_big());
            }
        }
        surfaces.push((*number, mesh));
    }

    let mut written = BTreeMap::new();
    for (at, look) in looks.iter().enumerate() {
        if let Some(index) = look.texture
            && !written.contains_key(&index)
        {
            let texture = model
                .textures
                .get(index)
                .ok_or_else(|| text::model_damaged().to_owned())?;
            let (width, height, data) = mipmaps(texture)?;
            let _ = write!(
                resources,
                "[sub_resource type=\"Image\" id=\"image{index}\"]\ndata = {{\n\"data\": {},\n\
                 \"format\": \"RGBA8\",\n\"height\": {height},\n\"mipmaps\": true,\n\
                 \"width\": {width}\n}}\n\n\
                 [sub_resource type=\"ImageTexture\" id=\"texture{index}\"]\n\
                 image = SubResource(\"image{index}\")\n\n",
                bytes_value(&data),
            );
            written.insert(index, ());
            if resources.len() > MAX_SCENE_BYTES {
                return Err(too_big());
            }
        }
        let _ = write!(
            resources,
            "[sub_resource type=\"StandardMaterial3D\" id=\"material{at}\"]\n\
             vertex_color_use_as_albedo = true\n"
        );
        if look.double_sided {
            resources.push_str("cull_mode = 2\n");
        }
        if look.cutoff > 0.0 {
            let _ = writeln!(
                resources,
                "transparency = 2\nalpha_scissor_threshold = {}",
                number(look.cutoff)?
            );
        }
        if let Some(index) = look.texture {
            let _ = writeln!(
                resources,
                "albedo_texture = SubResource(\"texture{index}\")"
            );
        }
        resources.push('\n');
    }

    let mut out = String::from("[gd_scene format=4]\n\n");
    out.push_str(&resources);
    for (number, mesh) in &surfaces {
        let _ = write!(
            out,
            "[sub_resource type=\"ArrayMesh\" id=\"mesh{number}\"]\n_surfaces = [{mesh}]\n\n"
        );
    }
    match layout {
        Layout::Single => {
            out.push_str(
                "[node name=\"Model\" type=\"MeshInstance3D\"]\nmesh = SubResource(\"mesh0\")\n",
            );
        }
        Layout::Rack => {
            out.push_str("[node name=\"Model\" type=\"Node3D\"]\n");
            for (number, (origin, _)) in &meshes {
                let name = match number {
                    0 => "Body".to_owned(),
                    n => format!("Missile{n}"),
                };
                let _ = write!(
                    out,
                    "\n[node name=\"{name}\" type=\"MeshInstance3D\" parent=\".\"]\n"
                );
                if *number > 0 {
                    for value in origin.to_array() {
                        self::number(value)?;
                    }
                    let _ = writeln!(
                        out,
                        "transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, {}, {}, {})",
                        origin.x, origin.y, origin.z
                    );
                }
                let _ = writeln!(out, "mesh = SubResource(\"mesh{number}\")");
            }
        }
    }
    if out.len() > MAX_SCENE_BYTES {
        return Err(too_big());
    }
    Ok(out)
}
