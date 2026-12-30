//! Reads the model Godot imported, for a mod that ships no `.glb`: the binary scene and the
//! textures its `.import` files point at. Static meshes and their base color only.
//!
//! The formats are Godot 4's own (`resource_format_binary.cpp`, `compressed_texture.cpp`).
//! Every count and offset comes from the file, so each one is checked against what is there.

use std::io::Read;

use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};

use crate::model::{
    self, MAX_MODEL_BYTES, Missile, Model, ModelInfo, Part, Texture, Vertex, missile_number,
};
use crate::text;

/// Containers inside containers. Godot's scenes are a handful deep.
const MAX_DEPTH: usize = 32;
/// Parsed values in one scene, so a small file cannot ask for a huge tree.
const MAX_VALUES: usize = 1 << 20;
/// The widest texture Godot imports.
const MAX_SIDE: u32 = 16384;

type Result<T> = std::result::Result<T, String>;

fn damaged() -> String {
    text::model_damaged().into()
}

#[derive(Debug)]
enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Color([f32; 4]),
    Transform(Mat4),
    Vec4([f32; 4]),
    /// Corner, then size.
    Aabb([f32; 6]),
    Bytes(Vec<u8>),
    Ints(Vec<i32>),
    Strs(Vec<String>),
    Array(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    Internal(u32),
    External(u32),
    /// A value of a kind the preview has no use for.
    Other,
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        let Value::Dict(pairs) = self else {
            return None;
        };
        pairs
            .iter()
            .find_map(|(k, v)| matches!(k, Value::Str(s) if s == key).then_some(v))
    }

    fn int(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    fn bytes(&self) -> &[u8] {
        match self {
            Value::Bytes(b) => b,
            _ => &[],
        }
    }
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(len).ok_or_else(damaged)?;
        let slice = self.data.get(self.at..end).ok_or_else(damaged)?;
        self.at = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| damaged())
    }

    fn u16(&mut self) -> Result<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32> {
        self.array().map(f32::from_le_bytes)
    }

    /// A count of items that take at least `size` bytes each, so it cannot ask for more than
    /// the file has left.
    fn count(&mut self, size: usize) -> Result<usize> {
        let n = (self.u32()? & 0x7fff_ffff) as usize;
        if n > (self.data.len() - self.at) / size {
            return Err(damaged());
        }
        Ok(n)
    }

    /// Length, then that many bytes ending in a NUL.
    fn string(&mut self) -> Result<String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?;
        let bytes = bytes.split(|&b| b == 0).next().unwrap_or_default();
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// The resource's bytes and where its header starts in them; the offsets inside count from the
/// first byte. A plain one starts with `RSRC`, and `RSCC` wraps one without it in zstd blocks.
pub(crate) fn unpack(file: &[u8]) -> Result<(std::borrow::Cow<'_, [u8]>, usize)> {
    const ZSTD: u32 = 2;
    if file.starts_with(b"RSRC") {
        return Ok((file.into(), 4));
    }
    let mut c = Cursor::new(file);
    if c.take(4)? != b"RSCC" || c.u32()? != ZSTD {
        return Err(damaged());
    }
    let block = c.u32()? as usize;
    let total = c.u32()? as usize;
    if block == 0 || total as u64 > MAX_MODEL_BYTES {
        return Err(damaged());
    }
    let blocks = total / block + 1;
    if blocks > (file.len() - c.at) / 4 {
        return Err(damaged());
    }
    let sizes = (0..blocks).map(|_| c.u32()).collect::<Result<Vec<_>>>()?;
    let mut out = Vec::new();
    for size in sizes {
        let want = block.min(total - out.len());
        let packed = c.take(size as usize)?;
        if want == 0 {
            break;
        }
        let decoder = ruzstd::decoding::StreamingDecoder::new(packed).map_err(|e| e.to_string())?;
        decoder
            .take(want as u64)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
    }
    if out.len() != total {
        return Err(damaged());
    }
    Ok((out.into(), 0))
}

struct Resource {
    kind: String,
    properties: Vec<(String, Value)>,
}

impl Resource {
    fn get(&self, name: &str) -> Option<&Value> {
        self.properties
            .iter()
            .find_map(|(n, v)| (n == name).then_some(v))
    }
}

struct Scene {
    external: Vec<String>,
    /// In the order they are referred to by: a resource's own references come before it, the
    /// scene last.
    internal: Vec<Resource>,
}

impl Scene {
    fn resource(&self, value: Option<&Value>) -> Option<&Resource> {
        match value {
            Some(&Value::Internal(id)) => self.internal.get(id as usize),
            _ => None,
        }
    }
}

struct Parser<'a> {
    c: Cursor<'a>,
    names: Vec<String>,
    values: usize,
}

impl Parser<'_> {
    /// A string table index, or an inline string when the top bit is set.
    fn name(&mut self) -> Result<String> {
        let id = self.c.u32()?;
        if id & 0x8000_0000 == 0 {
            return self.names.get(id as usize).cloned().ok_or_else(damaged);
        }
        let bytes = self.c.take((id & 0x7fff_ffff) as usize)?;
        let bytes = bytes.split(|&b| b == 0).next().unwrap_or_default();
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.c.f32()?;
        }
        Ok(out)
    }

    fn skip(&mut self, len: usize) -> Result<Value> {
        self.c.take(len)?;
        Ok(Value::Other)
    }

    fn packed(&mut self, size: usize) -> Result<Value> {
        let n = self.c.count(size)?;
        self.skip(n * size)
    }

    fn value(&mut self, depth: usize) -> Result<Value> {
        self.values += 1;
        if depth > MAX_DEPTH || self.values > MAX_VALUES {
            return Err(damaged());
        }
        Ok(match self.c.u32()? {
            1 => Value::Other,
            2 => Value::Int(i64::from(self.c.u32()? != 0)),
            3 => Value::Int(i64::from(self.c.u32()? as i32)),
            4 => Value::Float(f64::from(self.c.f32()?)),
            5 | 44 => Value::Str(self.c.string()?),
            10 | 45 => self.skip(8)?,
            11 | 46 => self.skip(16)?,
            12 | 47 => self.skip(12)?,
            13 | 14 => self.skip(16)?,
            50 => Value::Vec4(self.floats()?),
            51 => self.skip(16)?,
            15 => Value::Aabb(self.floats()?),
            16 => self.skip(36)?,
            // The basis by rows, then the origin.
            17 => {
                let [a, b, c, d, e, f, g, h, i, x, y, z] = self.floats()?;
                let basis = Mat3::from_cols_array(&[a, b, c, d, e, f, g, h, i]).transpose();
                let mut m = Mat4::from_mat3(basis);
                m.w_axis = Vec4::new(x, y, z, 1.0);
                Value::Transform(m)
            }
            18 => self.skip(24)?,
            20 => Value::Color(self.floats()?),
            22 => {
                let names = self.c.u16()?;
                let subnames = self.c.u16()? & 0x7fff;
                for _ in 0..u32::from(names) + u32::from(subnames) {
                    self.name()?;
                }
                Value::Other
            }
            23 => self.skip(4)?,
            24 => match self.c.u32()? {
                0 => Value::Other,
                2 => Value::Internal(self.c.u32()?),
                3 => Value::External(self.c.u32()?),
                _ => return Err(damaged()),
            },
            25 | 42 | 43 => Value::Other,
            26 => {
                let n = self.c.count(8)?;
                let mut pairs = Vec::new();
                for _ in 0..n {
                    pairs.push((self.value(depth + 1)?, self.value(depth + 1)?));
                }
                Value::Dict(pairs)
            }
            30 => {
                let n = self.c.count(4)?;
                let mut items = Vec::new();
                for _ in 0..n {
                    items.push(self.value(depth + 1)?);
                }
                Value::Array(items)
            }
            31 => {
                let n = self.c.u32()? as usize;
                let bytes = self.c.take(n)?.to_vec();
                self.c.take((4 - n % 4) % 4)?;
                Value::Bytes(bytes)
            }
            32 => {
                let n = self.c.count(4)?;
                let ints = (0..n)
                    .map(|_| self.c.u32().map(|v| v as i32))
                    .collect::<Result<_>>()?;
                Value::Ints(ints)
            }
            33 => self.packed(4)?,
            34 => {
                let n = self.c.count(4)?;
                Value::Strs((0..n).map(|_| self.c.string()).collect::<Result<_>>()?)
            }
            35 => self.packed(12)?,
            36 => self.packed(16)?,
            37 => self.packed(8)?,
            53 => self.packed(16)?,
            40 => Value::Int(self.c.u64()? as i64),
            41 => Value::Float(f64::from_bits(self.c.u64()?)),
            48 | 49 => self.packed(8)?,
            52 => self.skip(64)?,
            _ => return Err(damaged()),
        })
    }
}

fn parse_scene(data: &[u8], start: usize) -> Result<Scene> {
    const NAMED_IDS: u32 = 1;
    const UIDS: u32 = 2;
    const REAL_64: u32 = 4;
    const SCRIPT_CLASS: u32 = 8;
    let mut p = Parser {
        c: Cursor { data, at: start },
        names: Vec::new(),
        values: 0,
    };
    let big_endian = p.c.u32()?;
    let real_64 = p.c.u32()?;
    let major = p.c.u32()?;
    p.c.take(8)?;
    if big_endian != 0 || real_64 != 0 || major != 4 || p.c.string()? != "PackedScene" {
        return Err(damaged());
    }
    p.c.take(8)?;
    let flags = p.c.u32()?;
    if flags & REAL_64 != 0 || flags & NAMED_IDS == 0 {
        return Err(damaged());
    }
    p.c.take(8)?;
    if flags & SCRIPT_CLASS != 0 {
        p.c.string()?;
    }
    p.c.take(11 * 4)?;
    let n = p.c.count(4)?;
    for _ in 0..n {
        let name = p.c.string()?;
        p.names.push(name);
    }
    let n = p.c.count(8)?;
    let mut external = Vec::new();
    for _ in 0..n {
        p.c.string()?;
        external.push(p.c.string()?);
        if flags & UIDS != 0 {
            p.c.take(8)?;
        }
    }
    let n = p.c.count(12)?;
    let mut table = Vec::new();
    for _ in 0..n {
        p.c.string()?;
        table.push(p.c.u64()?);
    }
    let mut scene = Scene {
        external,
        internal: Vec::new(),
    };
    for offset in table {
        p.c.at = usize::try_from(offset)
            .ok()
            .filter(|&o| o <= data.len())
            .ok_or_else(damaged)?;
        let kind = p.c.string()?;
        let n = p.c.count(8)?;
        let mut properties = Vec::new();
        for _ in 0..n {
            let name = p.name()?;
            properties.push((name, p.value(0)?));
        }
        scene.internal.push(Resource { kind, properties });
    }
    Ok(scene)
}

struct Node {
    parent: Option<usize>,
    name: String,
    transform: Mat4,
    mesh: Option<u32>,
}

/// The nodes of a `PackedScene`, from the int array `_bundled` packs them into.
fn nodes(scene: &Scene) -> Result<Vec<Node>> {
    /// The low bits of a name; the rest say where the node sits among its siblings.
    const NAME_MASK: i32 = (1 << 18) - 1;
    /// A property index keeps flags above this.
    const PROPERTY_MASK: i32 = (1 << 30) - 1;
    let root = scene.internal.last().ok_or_else(damaged)?;
    let bundled = root.get("_bundled").ok_or_else(damaged)?;
    let Some(Value::Strs(names)) = bundled.get("names") else {
        return Err(damaged());
    };
    let Some(Value::Array(variants)) = bundled.get("variants") else {
        return Err(damaged());
    };
    let Some(Value::Ints(packed)) = bundled.get("nodes") else {
        return Err(damaged());
    };
    let count = bundled
        .get("node_count")
        .and_then(Value::int)
        .ok_or_else(damaged)?;
    let mut at = packed.iter().copied();
    let mut next = || at.next().ok_or_else(damaged);
    let name_of = |i: i32| {
        usize::try_from(i)
            .ok()
            .and_then(|i| names.get(i))
            .ok_or_else(damaged)
    };
    let mut nodes: Vec<Node> = Vec::new();
    for _ in 0..count {
        let parent = next()?;
        let _owner = next()?;
        let _type = next()?;
        let name = name_of(next()? & NAME_MASK)?.clone();
        let _instance = next()?;
        let mut node = Node {
            // A root has -1; only earlier nodes can be parents.
            parent: usize::try_from(parent).ok().filter(|&p| p < nodes.len()),
            name,
            transform: Mat4::IDENTITY,
            mesh: None,
        };
        for _ in 0..next()? {
            let property = name_of(next()? & PROPERTY_MASK)?;
            let value = usize::try_from(next()?)
                .ok()
                .and_then(|v| variants.get(v))
                .ok_or_else(damaged)?;
            match (property.as_str(), value) {
                ("transform", Value::Transform(m)) => node.transform = *m,
                ("mesh", Value::Internal(id)) => node.mesh = Some(*id),
                _ => {}
            }
        }
        for _ in 0..next()? {
            next()?;
        }
        nodes.push(node);
    }
    Ok(nodes)
}

/// One surface of an `ArrayMesh`, unpacked.
struct Surface {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<Vec4>,
    indices: Vec<u32>,
}

/// The unit vector packed as two 16 bit octahedron coordinates.
fn oct_decode(x: u16, y: u16) -> Vec3 {
    let f = Vec2::new(f32::from(x), f32::from(y)) / 65535.0 * 2.0 - Vec2::ONE;
    let mut n = Vec3::new(f.x, f.y, 1.0 - f.x.abs() - f.y.abs());
    let t = (-n.z).clamp(0.0, 1.0);
    n.x += if n.x >= 0.0 { -t } else { t };
    n.y += if n.y >= 0.0 { -t } else { t };
    n.normalize_or_zero()
}

/// The normal of a frame packed as an axis and an angle (`_axis_angle_to_tbn` in Godot).
fn frame_normal(axis: Vec3, packed: f32) -> Vec3 {
    let angle = (packed * 2.0 - 1.0).abs() * std::f32::consts::PI;
    let (sin, cos) = angle.sin_cos();
    let spun = axis * (1.0 - cos) * axis.z;
    (spun + Vec3::new(-sin * axis.y, sin * axis.x, cos)).normalize_or_zero()
}

/// sRGB bytes as Godot stores vertex colors, which the preview wants linear.
fn linear(byte: u8) -> f32 {
    let c = f32::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn surface(data: &Value) -> Result<Option<Surface>> {
    const COLOR: i64 = 1 << 3;
    const TEX_UV: i64 = 1 << 4;
    const NORMAL: i64 = 1 << 1;
    const TANGENT: i64 = 1 << 2;
    const COMPRESSED: i64 = 1 << 29;
    /// `PRIMITIVE_TRIANGLES`.
    const TRIANGLES: i64 = 3;
    let field = |name| data.get(name).and_then(Value::int).ok_or_else(damaged);
    if field("primitive")? != TRIANGLES {
        return Ok(None);
    }
    let format = field("format")?;
    let count = usize::try_from(field("vertex_count")?).map_err(|_| damaged())?;
    let vertex_data = data
        .get("vertex_data")
        .map(Value::bytes)
        .unwrap_or_default();
    let compressed = format & COMPRESSED != 0;
    let position_size = if compressed { 8 } else { 12 };
    if count == 0 || count > vertex_data.len() / position_size {
        return Err(damaged());
    }

    let mut c = Cursor::new(vertex_data);
    let mut positions = Vec::with_capacity(count);
    // A compressed vertex keeps the turn of its normal frame beside its position.
    let mut angles = Vec::new();
    if compressed {
        let Some(&Value::Aabb([x, y, z, w, h, d])) = data.get("aabb") else {
            return Err(damaged());
        };
        for _ in 0..count {
            let mut axis = || c.u16().map(|v| f32::from(v) / 65535.0);
            let at = Vec3::new(axis()?, axis()?, axis()?);
            angles.push(axis()?);
            positions.push(Vec3::new(x, y, z) + at * Vec3::new(w, h, d));
        }
    } else {
        for _ in 0..count {
            positions.push(Vec3::new(c.f32()?, c.f32()?, c.f32()?));
        }
    }
    let mut normals = Vec::new();
    if format & NORMAL != 0 {
        // Normals follow all the positions, each with its tangent when there is one. Compressed,
        // the two are one axis, and the angle turns it into the frame.
        // Only a compressed mesh has angles.
        let mut angles = angles.into_iter();
        for _ in 0..count {
            let axis = oct_decode(c.u16()?, c.u16()?);
            let angle = angles.next();
            if let Some(angle) = angle.filter(|_| format & TANGENT != 0) {
                normals.push(frame_normal(axis, angle));
                continue;
            }
            normals.push(axis);
            if format & TANGENT != 0 {
                c.take(4)?;
            }
        }
    }

    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    let attributes = data
        .get("attribute_data")
        .map(Value::bytes)
        .unwrap_or_default();
    if format & (COLOR | TEX_UV) != 0 {
        let stride = attributes.len() / count;
        for row in attributes.chunks_exact(stride.max(1)).take(count) {
            let mut c = Cursor::new(row);
            if format & COLOR != 0 {
                let [r, g, b, a] = c.array()?;
                colors.push(Vec4::new(
                    linear(r),
                    linear(g),
                    linear(b),
                    f32::from(a) / 255.0,
                ));
            }
            if format & TEX_UV != 0 {
                uvs.push(if compressed {
                    let mut axis = || c.u16().map(|v| f32::from(v) / 65535.0);
                    let at = Vec2::new(axis()?, axis()?);
                    match data.get("uv_scale") {
                        // Zero means they all fitted in 0 to 1.
                        Some(&Value::Vec4([x, y, ..])) if x != 0.0 || y != 0.0 => {
                            ((at - Vec2::splat(0.5)) * Vec2::new(x, y)).to_array()
                        }
                        _ => at.to_array(),
                    }
                } else {
                    [c.f32()?, c.f32()?]
                });
            }
        }
    }

    let indices = match data.get("index_data") {
        Some(Value::Bytes(bytes)) => {
            // Two bytes an index while every vertex fits in them.
            if count <= 1 << 16 {
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u32::from(u16::from_le_bytes(*b)))
                    .collect()
            } else {
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| u32::from_le_bytes(*b))
                    .collect::<Vec<_>>()
            }
        }
        _ => (0..u32::try_from(count).map_err(|_| damaged())?).collect(),
    };
    if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= count) {
        return Err(damaged());
    }
    Ok(Some(Surface {
        positions,
        normals,
        uvs,
        colors,
        indices,
    }))
}

/// The pixels of a `GST2` texture stored losslessly. `None` for one compressed for the graphics
/// card, which leaves the surface in its plain color.
fn texture(file: &[u8]) -> Result<Option<Texture>> {
    const PNG: u32 = 1;
    const WEBP: u32 = 2;
    let mut c = Cursor::new(file);
    if c.take(4)? != b"GST2" {
        return Err(damaged());
    }
    // Version, size, flags, mipmap limit and three spares.
    c.take(8 * 4)?;
    let data_format = c.u32()?;
    if data_format != PNG && data_format != WEBP {
        return Ok(None);
    }
    // Width, height, mipmap count, pixel format. The first image is the largest.
    c.take(2 + 2 + 4 + 4)?;
    let len = c.u32()? as usize;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(c.take(len)?))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let pixels = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(Some(Texture {
        width: pixels.width(),
        height: pixels.height(),
        rgba: pixels.into_raw(),
    }))
}

/// The `res://` path a `.import` file says the imported copy is at, without the `res://`.
pub fn import_target(import: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(import).ok()?;
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("path=\"res://"))?;
    let rel = line.strip_suffix('"')?;
    crate::link::is_safe_rel(rel).then(|| rel.to_owned())
}

struct Material {
    color: Vec4,
    texture: Option<usize>,
    cutoff: f32,
    double_sided: bool,
}

/// The model of the imported scene in `file`. `read` gives a file of the mod by its path in it,
/// and `place` moves or leaves out each mesh by its node's name, as for a `.glb`.
pub fn load(
    file: &[u8],
    read: &mut dyn FnMut(&str) -> Result<Vec<u8>>,
    place: &dyn Fn(Option<&str>) -> Option<Mat4>,
) -> Result<Model> {
    let (data, start) = unpack(file)?;
    let scene = parse_scene(&data, start)?;
    let nodes = nodes(&scene)?;

    let mut model = Model::default();
    let mut info = ModelInfo::default();
    // Each external texture is read once.
    let mut textures: Vec<(u32, Option<usize>)> = Vec::new();
    let mut materials = std::collections::BTreeSet::new();
    let mut globals: Vec<Mat4> = Vec::with_capacity(nodes.len());
    let mut missiles: Vec<Option<Missile>> = Vec::with_capacity(nodes.len());
    for node in &nodes {
        let parent = node.parent.map_or(Mat4::IDENTITY, |p| globals[p]);
        let global = parent * node.transform;
        globals.push(global);
        let missile = node.parent.and_then(|p| missiles[p]).or_else(|| {
            missile_number(Some(&node.name)).map(|number| Missile {
                number,
                place: global.w_axis.truncate().to_array(),
            })
        });
        missiles.push(missile);

        let Some(id) = node.mesh else {
            continue;
        };
        let Some(moved) = place(Some(&node.name)) else {
            continue;
        };
        let global = moved * global;
        let mesh = scene
            .resource(Some(&Value::Internal(id)))
            .filter(|r| r.kind == "ArrayMesh")
            .ok_or_else(damaged)?;
        let Some(Value::Array(surfaces)) = mesh.get("_surfaces") else {
            return Err(damaged());
        };
        for data in surfaces {
            let Some(s) = surface(data)? else {
                continue;
            };
            let resource = scene.resource(data.get("material"));
            let material = match resource {
                Some(r) => {
                    if let Some(Value::Internal(id)) = data.get("material") {
                        materials.insert(*id);
                    }
                    let texture = match r.get("albedo_texture") {
                        Some(&Value::External(at)) => {
                            match textures.iter().find(|t| t.0 == at) {
                                Some(t) => t.1,
                                None => {
                                    let path = scene
                                        .external
                                        .get(at as usize)
                                        .and_then(|p| p.strip_prefix("res://"))
                                        .filter(|p| crate::link::is_safe_rel(p))
                                        .ok_or_else(damaged)?;
                                    // A texture the game ships is not in the mod.
                                    let found = read(&format!("{path}.import"))
                                        .ok()
                                        .and_then(|import| import_target(&import));
                                    let slot = match found {
                                        Some(target) => texture(&read(&target)?)?.map(|t| {
                                            model.textures.push(t);
                                            model.textures.len() - 1
                                        }),
                                        None => None,
                                    };
                                    textures.push((at, slot));
                                    slot
                                }
                            }
                        }
                        _ => None,
                    };
                    // `TRANSPARENCY_*`: opaque, alpha, scissor, hash.
                    let cutoff = match r.get("transparency").and_then(Value::int) {
                        Some(2) => match r.get("alpha_scissor_threshold") {
                            Some(&Value::Float(t)) => t as f32,
                            _ => 0.5,
                        },
                        Some(1 | 3 | 4) => 0.5,
                        _ => 0.0,
                    };
                    Material {
                        color: match r.get("albedo_color") {
                            Some(&Value::Color(c)) => Vec4::new(
                                srgb_to_linear(c[0]),
                                srgb_to_linear(c[1]),
                                srgb_to_linear(c[2]),
                                c[3],
                            ),
                            _ => Vec4::ONE,
                        },
                        texture,
                        cutoff,
                        // `CULL_DISABLED`.
                        double_sided: r.get("cull_mode").and_then(Value::int) == Some(2),
                    }
                }
                None => Material {
                    color: Vec4::ONE,
                    texture: None,
                    cutoff: 0.0,
                    double_sided: false,
                },
            };

            let start = u32::try_from(model.vertices.len()).map_err(|_| damaged())?;
            let normals = if s.normals.len() == s.positions.len() {
                s.normals
            } else {
                model::smooth_normals(&s.positions, &s.indices)
            };
            for (i, position) in s.positions.iter().enumerate() {
                let tint = s.colors.get(i).copied().unwrap_or(Vec4::ONE);
                model.vertices.push(Vertex {
                    position: global.transform_point3(*position).to_array(),
                    normal: (Mat3::from_mat4(global) * normals[i])
                        .normalize_or_zero()
                        .to_array(),
                    uv: s.uvs.get(i).copied().unwrap_or_default(),
                    color: (material.color * tint).to_array(),
                });
            }
            model.parts.push(Part {
                first: u32::try_from(model.indices.len()).map_err(|_| damaged())?,
                count: u32::try_from(s.indices.len()).map_err(|_| damaged())?,
                texture: material.texture,
                cutoff: material.cutoff,
                double_sided: material.double_sided,
                mirrored: global.determinant() < 0.0,
                missile,
            });
            // Godot winds front faces clockwise.
            for &[a, b, c] in s.indices.as_chunks::<3>().0 {
                model.indices.extend([start + a, start + c, start + b]);
            }
            info.vertices += s.positions.len();
            info.geometry_bytes += (data.get("vertex_data").map_or(0, |v| v.bytes().len())
                + data.get("attribute_data").map_or(0, |v| v.bytes().len())
                + data.get("index_data").map_or(0, |v| v.bytes().len()))
                as u64;
            if model.vertices.len() > MAX_VALUES * 4 {
                return Err(text::model_too_large().into());
            }
        }
    }

    if model.indices.is_empty() {
        return Err(text::model_no_triangles().into());
    }
    (model.min, model.max) = model::bounds(&model.vertices, &model.indices)?;
    info.triangles = model.indices.len() / 3;
    info.primitives = model.parts.len();
    info.materials = materials.len();
    info.textures = model.textures.len();
    info.texture_bytes = model
        .textures
        .iter()
        .map(|t| model::mip_chain_bytes(t.width, t.height))
        .sum();
    model.info = info;
    Ok(model)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Source;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    /// A mod with only the imported copy of `model.glb` (see `make.py` beside it).
    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/imported")
            .join(name)
    }

    fn imported(zip: PathBuf) -> Source {
        Source::Imported {
            file: zip.clone(),
            root: zip,
            model: "assets/mods/fix/model.glb".to_owned(),
        }
    }

    /// Each triangle's corners, starting from its least, so the two can be compared whatever
    /// order Godot put them in. Winding is kept.
    fn triangles(m: &Model) -> Vec<[Vertex; 3]> {
        let mut out: Vec<[Vertex; 3]> = m
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let t = t.map(|i| m.vertices[i as usize]);
                let first = (0..3)
                    .min_by(|&a, &b| rounded(&t[a]).cmp(&rounded(&t[b])))
                    .unwrap();
                [t[first], t[(first + 1) % 3], t[(first + 2) % 3]]
            })
            .collect();
        out.sort_by_key(|t| [rounded(&t[0]), rounded(&t[1]), rounded(&t[2])]);
        out
    }

    fn rounded(v: &Vertex) -> [i32; 3] {
        v.position.map(|x| (x * 100.0).round() as i32)
    }

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
    }

    #[test]
    fn an_imported_model_reads_as_the_glb_it_came_from() {
        let got = model::load(&imported(fixture("model.zip"))).unwrap();
        let want = model::load(&Source::File(fixture("model.glb"))).unwrap();
        let (a, b) = (triangles(&got), triangles(&want));
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
            assert!(close(&a.position, &b.position), "{a:?} {b:?}");
            assert!(close(&a.normal, &b.normal), "{a:?} {b:?}");
            assert!(close(&a.uv, &b.uv), "{a:?} {b:?}");
            assert!(close(&a.color, &b.color), "{a:?} {b:?}");
        }
        assert_eq!(got.textures, want.textures);
        assert!(close(&got.min, &want.min) && close(&got.max, &want.max));
        let missiles = |m: &Model| m.parts.iter().filter(|p| p.missile.is_some()).count();
        assert_eq!((missiles(&got), missiles(&want)), (1, 1));
        assert_eq!(got.info.triangles, want.info.triangles);
    }

    #[test]
    fn only_the_named_nodes_are_loaded() {
        let source = imported(fixture("model.zip"));
        let all = model::load(&source).unwrap();
        let missile = model::load_nodes(&source, "Missile").unwrap();
        assert_eq!(missile.info.triangles * 2, all.info.triangles);
    }

    #[test]
    fn a_folder_mod_reads_like_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        zip::ZipArchive::new(std::fs::File::open(fixture("model.zip")).unwrap())
            .unwrap()
            .extract(dir.path())
            .unwrap();
        let source = Source::Imported {
            file: dir.path().join("assets/mods/fix/model.glb.import"),
            root: dir.path().to_path_buf(),
            model: "assets/mods/fix/model.glb".to_owned(),
        };
        let zipped = model::load(&imported(fixture("model.zip"))).unwrap();
        assert_eq!(model::load(&source).unwrap(), zipped);
    }

    /// The scene of the fixture, unpacked into a plain `RSRC` file.
    fn plain_scene() -> Vec<u8> {
        let mut archive =
            zip::ZipArchive::new(std::fs::File::open(fixture("model.zip")).unwrap()).unwrap();
        let name = archive
            .file_names()
            .filter_map(std::result::Result::ok)
            .find(|n| n.ends_with(".scn"))
            .unwrap()
            .into_owned();
        let mut packed = Vec::new();
        archive
            .by_name(&name)
            .unwrap()
            .read_to_end(&mut packed)
            .unwrap();
        unpack(&packed).unwrap().0.into_owned()
    }

    #[test]
    fn a_damaged_scene_is_an_error_not_a_panic() {
        let good = plain_scene();
        let try_load = |bytes: &[u8]| {
            let mut none = |_: &str| Err(String::new());
            load(bytes, &mut none, &|_| Some(Mat4::IDENTITY))
        };
        for cut in (0..good.len()).step_by(37) {
            assert!(try_load(&good[..cut]).is_err());
        }
        for at in (0..good.len()).step_by(7) {
            let mut bad = good.clone();
            bad[at] ^= 0xff;
            let _ = try_load(&bad);
        }
        for junk in [&b""[..], b"RSRC", b"RSCC\x02\0\0\0\0\0\0\0\xff\xff\xff\xff"] {
            assert!(try_load(junk).is_err());
        }
    }

    #[test]
    fn a_missing_scene_is_reported() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut zip = zip::ZipWriter::new(file.as_file_mut());
        zip.start_file(
            "assets/mods/fix/model.glb.import",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"[remap]\npath=\"res://.godot/imported/gone.scn\"\n")
            .unwrap();
        zip.finish().unwrap();
        assert!(model::load(&imported(file.path().to_path_buf())).is_err());
    }

    #[test]
    fn an_import_file_cannot_point_outside_the_mod() {
        assert_eq!(import_target(b"path=\"res://../secret.scn\"\n"), None);
        assert_eq!(import_target(b"path=\"C:/secret.scn\"\n"), None);
    }
}
