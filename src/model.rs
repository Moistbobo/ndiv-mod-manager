//! Reads a `.glb` for the preview and contact sheets. The model is flattened into triangles;
//! contact sheets can also sample the clips embedded in the file. Morph targets and every
//! texture but the base color are left out.

use crate::archive;
use crate::bounded;
use crate::godot;
use crate::link;
use crate::text;
use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use gltf::accessor::{DataType, Dimensions};
use gltf::animation::util::ReadOutputs;
use gltf::animation::{Interpolation, Property};
use gltf::{Semantic, buffer, image, material::AlphaMode, mesh::Mode};

/// The largest `.glb` the preview and contact sheets read.
pub const MAX_MODEL_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Linear: the material's base color times the vertex color.
    pub color: [f32; 4],
}

/// A run of `Model::indices` drawn with one texture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub first: u32,
    pub count: u32,
    /// Index into `Model::textures`.
    pub texture: Option<usize>,
    /// Pixels with less alpha than this are not drawn.
    pub cutoff: f32,
    pub double_sided: bool,
    /// Placed by a matrix that flips it, so its triangles wind the other way.
    pub mirrored: bool,
    /// The rack missile it is part of, from a node named `Missile1` and so on.
    pub missile: Option<Missile>,
}

/// A node a rack hides as it fires: its number and where its origin is in the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Missile {
    pub number: u8,
    pub place: [f32; 3],
}

/// The most missiles a rack holds.
pub const MAX_MISSILES: u8 = 24;

pub(crate) fn missile_number(name: Option<&str>) -> Option<u8> {
    let digits = name?.strip_prefix("Missile")?;
    let number: u8 = digits.parse().ok()?;
    ((1..=MAX_MISSILES).contains(&number) && digits == number.to_string()).then_some(number)
}

/// sRGB, four bytes a pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Counts and sizes worth showing beside a model. Vertices are the source vertices, before
/// primitives are expanded into the preview buffers. Textures are every image in the file, not
/// only the base colour ones the preview draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelInfo {
    pub triangles: usize,
    pub vertices: usize,
    pub primitives: usize,
    pub materials: usize,
    pub textures: usize,
    /// GPU memory for every image as uncompressed RGBA with a full mip chain.
    pub texture_bytes: u64,
    /// The size of the vertex and index data, counting a shared buffer once.
    pub geometry_bytes: u64,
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
    Zipped {
        zip: PathBuf,
        entry: String,
    },
    /// The copy Godot imported, in a mod that ships no `.glb`. `file` is the mod's zip, or the
    /// model's `.import` file in a folder mod.
    Imported {
        file: PathBuf,
        /// The mod's folder, or `file` again for a zip.
        root: PathBuf,
        /// The `.glb`'s path in the mod.
        model: String,
    },
}

impl Source {
    /// The file on disk that holds the model.
    pub fn file(&self) -> &Path {
        match self {
            Source::File(path) => path,
            Source::Zipped { zip, .. } => zip,
            Source::Imported { file, .. } => file,
        }
    }

    /// The model's own file name: the `.glb` name inside a zip, not the zip itself.
    pub fn display_name(&self) -> Option<String> {
        match self {
            Source::File(path) => path.file_name(),
            Source::Zipped { entry, .. } | Source::Imported { model: entry, .. } => {
                Path::new(entry).file_name()
            }
        }
        .map(|name| name.to_string_lossy().into_owned())
    }

    /// The size of the model bytes, not the zip holding them.
    pub fn byte_len(&self) -> Option<u64> {
        match self {
            Source::File(path) => std::fs::metadata(path).ok().map(|meta| meta.len()),
            Source::Zipped { zip, entry } => {
                if !archive::is_safe_name(entry) {
                    return None;
                }
                let mut archive_file = archive::open(zip).ok()?;
                let entry = archive_file.by_name(entry).ok()?;
                let size = entry.size();
                (entry.is_file() && size <= MAX_MODEL_BYTES).then_some(size)
            }
            Source::Imported { root, model, .. } => {
                let import = mod_file(root, &format!("{model}.import")).ok()?;
                let scene = godot::import_target(&import)?;
                mod_file(root, &scene).ok().map(|bytes| bytes.len() as u64)
            }
        }
    }

    fn read(&self) -> Result<Vec<u8>, String> {
        let too_large = |e: std::io::Error| {
            if bounded::is_too_large(&e) {
                text::model_too_large().to_owned()
            } else {
                e.to_string()
            }
        };
        match self {
            // Not a `.glb`: `imported` reads it.
            Source::Imported { .. } => Err(text::model_damaged().to_owned()),
            Source::File(path) => bounded::read_file(path, MAX_MODEL_BYTES).map_err(too_large),
            Source::Zipped { zip, entry } => {
                if !archive::is_safe_name(entry) {
                    return Err(crate::error::Error::UnsafePath {
                        path: zip.clone(),
                        name: entry.clone(),
                    }
                    .to_string());
                }
                let err = |e: &dyn std::fmt::Display| e.to_string();
                let mut archive_file = archive::open(zip).map_err(|e| err(&e))?;
                let mut file = archive_file.by_name(entry).map_err(|e| err(&e))?;
                archive::read_entry(&mut file, MAX_MODEL_BYTES).map_err(|error| match error {
                    archive::ReadError::TooBig { .. } => text::model_too_large().to_owned(),
                    other => other.into_error(zip, entry).to_string(),
                })
            }
        }
    }
}

/// A file of a mod by its path in it: `root` is the mod's folder or zip.
fn mod_file(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    if root.is_dir() {
        let path = link::confined_rel(root, rel).map_err(|e| e.to_string())?;
        return Source::File(path).read();
    }
    Source::Zipped {
        zip: root.to_path_buf(),
        entry: rel.to_owned(),
    }
    .read()
}

/// The model of `rel` as Godot imported it, a panic in a decoder being an error.
fn imported(
    root: &Path,
    rel: &str,
    place: &dyn Fn(Option<&str>) -> Option<Mat4>,
) -> Result<Model, String> {
    let import = mod_file(root, &format!("{rel}.import"))?;
    let scene = godot::import_target(&import).ok_or_else(|| text::model_damaged().to_owned())?;
    let bytes = mod_file(root, &scene)?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        godot::load(&bytes, &mut |rel| mod_file(root, rel), place)
    }))
    .unwrap_or_else(|_| Err(text::model_damaged().into()))
}

/// `parse_bytes` for a file from anywhere: a panic in the parser is an error.
pub fn parse_guarded(bytes: &[u8]) -> Result<Asset, String> {
    std::panic::catch_unwind(|| parse_bytes(bytes))
        .unwrap_or_else(|_| Err(text::model_damaged().into()))
}

pub fn load(source: &Source) -> Result<Model, String> {
    load_asset(source).map(|asset| asset.model)
}

pub fn load_asset(source: &Source) -> Result<Asset, String> {
    if let Source::Imported { root, model, .. } = source {
        let model = imported(root, model, &|_| Some(Mat4::IDENTITY))?;
        return Ok(Asset { model, rig: None });
    }
    let bytes = source.read()?;
    // A damaged file can trip an assertion inside the parser.
    parse_guarded(&bytes)
}

pub fn parse_bytes(bytes: &[u8]) -> Result<Asset, String> {
    parse(bytes, &|_| Some(Mat4::IDENTITY))
}

/// Only the meshes of the nodes whose name starts with `prefix`.
pub fn load_nodes(source: &Source, prefix: &str) -> Result<Model, String> {
    load_placed(source, |name| {
        name.is_some_and(|name| name.starts_with(prefix))
            .then_some(Mat4::IDENTITY)
    })
}

/// Only the meshes of the nodes that `place` gives a matrix for, each moved by it.
pub fn load_placed(
    source: &Source,
    place: impl Fn(Option<&str>) -> Option<Mat4>,
) -> Result<Model, String> {
    if let Source::Imported { root, model, .. } = source {
        return imported(root, model, &place);
    }
    let bytes = source.read()?;
    let parsed = std::panic::AssertUnwindSafe(|| parse(&bytes, &place));
    std::panic::catch_unwind(parsed)
        .unwrap_or_else(|_| Err(text::model_damaged().into()))
        .map(|asset| asset.model)
}

pub fn parse_library_bytes(bytes: &[u8]) -> Result<AnimationLibrary, String> {
    parse_library(bytes)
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

/// A shared animation library such as the modding kit's `UAL1_Standard.glb`. Its clips are
/// played on a model's own skeleton by matching bone names, so the library needs no mesh.
#[derive(Debug, Clone)]
pub struct AnimationLibrary(Arc<Skeleton>);

/// The skeleton, source primitives and sampled channels of a model.
#[derive(Debug, Clone)]
pub struct Rig {
    skeleton: Skeleton,
    primitives: Vec<RigPrimitive>,
}

/// Nodes and clips for one skeleton. A model's rig keeps its own skeleton; a library's clips
/// are sampled through this and written onto another skeleton by bone name.
#[derive(Debug, Clone)]
struct Skeleton {
    nodes: Vec<RigNode>,
    clips: Vec<Clip>,
    /// Lower-case bone names are not folded: glTF bone names are matched exactly.
    by_name: HashMap<String, usize>,
    /// Names of every node targeted by a clip channel, used to reject incompatible skeletons.
    required_names: Vec<String>,
    /// Nodes that at least one `Grip_*` clip moves away from the model's rest pose.
    grip_mask: Vec<bool>,
}

#[derive(Debug, Clone)]
struct RigNode {
    parent: Option<usize>,
    name: Option<String>,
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

impl Skeleton {
    fn new(nodes: Vec<RigNode>, clips: Vec<Clip>) -> Self {
        let by_name = nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| node.name.as_ref().map(|name| (name.clone(), index)))
            .collect();
        let mut required: BTreeSet<String> = BTreeSet::new();
        for clip in &clips {
            for channel in &clip.channels {
                if let Some(name) = nodes.get(channel.node).and_then(|n| n.name.as_ref()) {
                    required.insert(name.clone());
                }
            }
        }
        let grip_mask = grip_mask(&nodes, &clips);
        Self {
            nodes,
            clips,
            by_name,
            required_names: required.into_iter().collect(),
            grip_mask,
        }
    }

    fn clips(&self) -> Vec<ClipInfo> {
        self.clips
            .iter()
            .map(|clip| ClipInfo {
                name: clip.name.clone(),
                duration: clip.duration,
            })
            .collect()
    }

    fn clip(&self, index: usize) -> Option<ClipInfo> {
        self.clips.get(index).map(|clip| ClipInfo {
            name: clip.name.clone(),
            duration: clip.duration,
        })
    }

    fn has_names(&self, names: &[String]) -> bool {
        !names.is_empty() && names.iter().all(|name| self.by_name.contains_key(name))
    }
}

/// Which bones a set of `Grip_*` clips actually move. A clip such as `Grip_open` that only
/// repeats the rest pose still belongs to the hand layer: it is meant to reset the fingers, not
/// the rest of the body.
fn grip_mask(nodes: &[RigNode], clips: &[Clip]) -> Vec<bool> {
    let mut mask = vec![false; nodes.len()];
    for clip in clips.iter().filter(|clip| is_grip_clip(&clip.name)) {
        for channel in &clip.channels {
            let Some(node) = nodes.get(channel.node) else {
                continue;
            };
            if !mask[channel.node] && channel.differs_from_rest(node) {
                mask[channel.node] = true;
            }
        }
    }
    mask
}

/// Whether a clip name follows the modding kit's `Grip_*` naming for hand overlays.
pub fn is_grip_clip(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("grip")
}

/// Whether a clip name marks a loop, whose last key repeats its first.
pub fn is_looping_clip(name: &str) -> bool {
    name.to_ascii_lowercase().contains("loop")
}

/// The in-game clip Auto uses when the library is available: `Idle_Loop`, another idle, the
/// first loop, or the first clip.
pub fn preferred_library_clip(clips: &[ClipInfo]) -> Option<usize> {
    let lower = |i: usize| clips[i].name.to_ascii_lowercase();
    (0..clips.len())
        .find(|&i| clips[i].name.eq_ignore_ascii_case("Idle_Loop"))
        .or_else(|| (0..clips.len()).find(|&i| lower(i).contains("idle")))
        .or_else(|| (0..clips.len()).find(|&i| is_looping_clip(&clips[i].name)))
        .or_else(|| (!clips.is_empty()).then_some(0))
}

impl Rig {
    pub fn clips(&self) -> Vec<ClipInfo> {
        self.skeleton.clips()
    }

    pub fn clip(&self, index: usize) -> Option<ClipInfo> {
        self.skeleton.clip(index)
    }

    /// Whether every bone named by the library exists in this model's skeleton.
    pub fn retargets(&self, library: &AnimationLibrary) -> bool {
        self.skeleton.has_names(&library.0.required_names)
    }

    /// Poses the skeleton at `time` seconds into an embedded `clip`. A missing clip or bad index
    /// is an error the sheet can show; partially bad channels are skipped while the clip is read.
    pub fn pose(&self, clip: usize, time: f32) -> Result<Pose, String> {
        self.pose_layers(&self.skeleton, clip, time, None)
    }

    /// Pilot rest pose, then every channel of `body` (matched by bone name when it comes from
    /// another skeleton), then an optional embedded grip clip on the bones grip clips move.
    fn pose_layers(
        &self,
        body: &Skeleton,
        body_clip: usize,
        body_time: f32,
        overlay: Option<(usize, f32)>,
    ) -> Result<Pose, String> {
        let clip = body
            .clips
            .get(body_clip)
            .ok_or_else(|| text::sheet_missing_clip().to_owned())?;
        let time = body_time.clamp(0.0, clip.duration);
        let mut locals: Vec<(Vec3, Quat, Vec3)> = self
            .skeleton
            .nodes
            .iter()
            .map(|n| (n.translation, n.rotation, n.scale))
            .collect();
        let mut applied = 0;
        apply_clip(
            &mut locals,
            &self.skeleton,
            body,
            clip,
            time,
            None,
            &mut applied,
        );
        if !clip.channels.is_empty() && applied == 0 {
            return Err(text::sheet_incompatible().into());
        }
        if let Some((overlay_clip, overlay_time)) = overlay {
            let clip = self
                .skeleton
                .clips
                .get(overlay_clip)
                .ok_or_else(|| text::sheet_missing_clip().to_owned())?;
            let time = overlay_time.clamp(0.0, clip.duration);
            let mut ignored = 0;
            apply_clip(
                &mut locals,
                &self.skeleton,
                &self.skeleton,
                clip,
                time,
                Some(&self.skeleton.grip_mask),
                &mut ignored,
            );
        }
        self.finish_pose(locals)
    }

    fn finish_pose(&self, locals: Vec<(Vec3, Quat, Vec3)>) -> Result<Pose, String> {
        let nodes = &self.skeleton.nodes;
        let mut globals = vec![Mat4::IDENTITY; nodes.len()];
        let mut seen = vec![0_u8; nodes.len()];
        for node in 0..nodes.len() {
            global(node, nodes, &locals, &mut globals, &mut seen);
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

/// Writes a sampled clip from `source` onto `target`'s local transforms, matching bones by name
/// when the skeletons differ. `mask` limits which source nodes may write.
fn apply_clip(
    locals: &mut [(Vec3, Quat, Vec3)],
    target: &Skeleton,
    source: &Skeleton,
    clip: &Clip,
    time: f32,
    mask: Option<&[bool]>,
    applied: &mut usize,
) {
    let same = std::ptr::eq(target, source);
    for channel in &clip.channels {
        if mask.is_some_and(|mask| !mask.get(channel.node).copied().unwrap_or(false)) {
            continue;
        }
        let target_node = if same {
            Some(channel.node)
        } else {
            source
                .nodes
                .get(channel.node)
                .and_then(|node| node.name.as_deref())
                .and_then(|name| target.by_name.get(name).copied())
        };
        let Some(target) = target_node.and_then(|node| locals.get_mut(node)) else {
            continue;
        };
        let v = channel.sample(time);
        match channel.property {
            Property::Translation => target.0 = Vec3::new(v[0], v[1], v[2]),
            Property::Rotation => {
                target.1 = normalize_quat(Quat::from_xyzw(v[0], v[1], v[2], v[3]));
            }
            Property::Scale => target.2 = Vec3::new(v[0], v[1], v[2]),
            Property::MorphTargetWeights => continue,
        }
        *applied += 1;
    }
}

impl AnimationLibrary {
    pub fn clips(&self) -> Vec<ClipInfo> {
        self.0.clips()
    }

    pub fn clip(&self, index: usize) -> Option<ClipInfo> {
        self.0.clip(index)
    }

    /// Poses `rig` with this library's `clip`, optionally adding one of the model's embedded
    /// grip clips on the bones grip clips move.
    pub fn pose(
        &self,
        rig: &Rig,
        clip: usize,
        time: f32,
        overlay: Option<(usize, f32)>,
    ) -> Result<Pose, String> {
        rig.pose_layers(&self.0, clip, time, overlay)
    }
}

/// The modding kit's shared pilot animations inside a game folder.
pub fn ual_path(game_dir: &Path) -> PathBuf {
    game_dir
        .join("mods")
        .join("MODDING_KIT")
        .join("game_files")
        .join("assets")
        .join("quaternius")
        .join("ual")
        .join("UAL1_Standard.glb")
}

/// A configured library wins when it exists; otherwise the modding kit's copy is used.
pub fn find_animation_library(
    configured: Option<&Path>,
    game_dir: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(path) = configured.filter(|path| path.is_file()) {
        return Some(path.to_path_buf());
    }
    game_dir.map(ual_path).filter(|path| path.is_file())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LibraryKey {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
}

type LibraryCache = Mutex<HashMap<LibraryKey, Result<AnimationLibrary, String>>>;

/// Loads the shared clip library, reusing the parsed skeleton and clips until the file changes.
pub fn load_animation_library(path: &Path) -> Result<AnimationLibrary, String> {
    static CACHE: OnceLock<LibraryCache> = OnceLock::new();
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let key = LibraryKey {
        path: path.to_path_buf(),
        len: meta.len(),
        modified: meta.modified().ok(),
    };
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache
        .lock()
        .map_err(|_| "animation library cache is unavailable".to_owned())?
        .get(&key)
    {
        return hit.clone();
    }
    let result = bounded::read_file(path, MAX_MODEL_BYTES)
        .map_err(|e| {
            if bounded::is_too_large(&e) {
                text::model_too_large().to_owned()
            } else {
                e.to_string()
            }
        })
        .and_then(|bytes| {
            std::panic::catch_unwind(|| parse_library_bytes(&bytes))
                .unwrap_or_else(|_| Err(text::model_damaged().into()))
        });
    cache
        .lock()
        .map_err(|_| "animation library cache is unavailable".to_owned())?
        .insert(key, result.clone());
    result
}

/// Rejects an accessor whose declared shape or layout does not match the Rust type the parser
/// reads it as, or that is sparse (the readers assume dense storage).
fn check_accessor(
    accessor: &gltf::Accessor,
    dimensions: Dimensions,
    data_types: &[DataType],
) -> Result<(), String> {
    let damaged = || text::model_damaged().to_owned();
    if accessor.sparse().is_some()
        || accessor.count() == 0
        || accessor.dimensions() != dimensions
        || !data_types.contains(&accessor.data_type())
    {
        return Err(damaged());
    }
    let element = accessor.size();
    let stride = accessor
        .view()
        .and_then(|view| view.stride())
        .unwrap_or(element);
    if stride < element {
        return Err(damaged());
    }
    stride
        .checked_mul(accessor.count() - 1)
        .and_then(|n| n.checked_add(accessor.offset()))
        .and_then(|n| n.checked_add(element))
        .ok_or_else(damaged)?;
    Ok(())
}

/// Checks every accessor the model and animation readers can touch against the shape they read
/// it as, before the glTF crate's unchecked `Iter::new` asserts on the declared shape.
fn validate_accessors(doc: &gltf::Document) -> Result<(), String> {
    use DataType::{F32, I8, I16, U8, U16, U32};
    use Dimensions::{Mat4, Scalar, Vec2, Vec3, Vec4};
    for mesh in doc.meshes() {
        for primitive in mesh.primitives() {
            for (semantic, accessor) in primitive.attributes() {
                match semantic {
                    Semantic::Positions => check_accessor(&accessor, Vec3, &[F32])?,
                    Semantic::Normals => check_accessor(&accessor, Vec3, &[F32])?,
                    Semantic::Tangents => check_accessor(&accessor, Vec4, &[F32])?,
                    Semantic::TexCoords(_) => check_accessor(&accessor, Vec2, &[U8, U16, F32])?,
                    Semantic::Colors(_) => match accessor.dimensions() {
                        Vec3 | Vec4 => {
                            check_accessor(&accessor, accessor.dimensions(), &[U8, U16, F32])?
                        }
                        _ => return Err(text::model_damaged().into()),
                    },
                    Semantic::Joints(_) => check_accessor(&accessor, Vec4, &[U8, U16])?,
                    Semantic::Weights(_) => check_accessor(&accessor, Vec4, &[U8, U16, F32])?,
                }
            }
            if let Some(indices) = primitive.indices() {
                check_accessor(&indices, Scalar, &[U8, U16, U32])?;
            }
        }
    }
    for skin in doc.skins() {
        if let Some(accessor) = skin.inverse_bind_matrices() {
            check_accessor(&accessor, Mat4, &[F32])?;
        }
    }
    for animation in doc.animations() {
        for channel in animation.channels() {
            let property = channel.target().property();
            if property == Property::MorphTargetWeights {
                continue;
            }
            let sampler = channel.sampler();
            check_accessor(&sampler.input(), Scalar, &[F32])?;
            match property {
                Property::Translation | Property::Scale => {
                    check_accessor(&sampler.output(), Vec3, &[F32])?;
                }
                Property::Rotation => {
                    check_accessor(&sampler.output(), Vec4, &[I8, U8, I16, U16, F32])?;
                }
                Property::MorphTargetWeights => {}
            }
        }
    }
    Ok(())
}

/// Whether `file`, `len` bytes long, is a whole `.glb` with a readable JSON chunk. The binary
/// chunk is not read, so any size will do.
pub fn check_container(mut file: impl Read, len: u64) -> Result<(), String> {
    let mut head = Vec::new();
    let mut read = |head: &mut Vec<u8>, count: u64| {
        (&mut file)
            .take(count)
            .read_to_end(head)
            .map_err(|e| e.to_string())
    };
    read(&mut head, 20)?;
    let json_len = head
        .get(12..20)
        .filter(|chunk| &chunk[4..] == b"JSON")
        .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    if let Some(json_len) = json_len {
        read(&mut head, u64::from(json_len).min(MAX_MODEL_BYTES))?;
    }
    check_glb(&head, len)?;
    match json_len {
        Some(json_len) if head.len() as u64 == 20 + u64::from(json_len) => Ok(()),
        _ => Err(text::model_damaged().into()),
    }
}

/// Checks the GLB magic, declared length, and POSITION accessor references before the glTF
/// crate's validation reads them. `bytes` is the start of a file `len` bytes long.
fn check_glb(bytes: &[u8], len: u64) -> Result<(), String> {
    if !bytes.starts_with(b"glTF") {
        return Err(text::not_glb().into());
    }
    let Some(header) = bytes.get(..12) else {
        return Err(text::model_damaged().into());
    };
    let declared = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
    if declared < 12 || u64::from(declared) > len {
        return Err(text::model_damaged().into());
    }
    let Some(chunk) = bytes.get(12..20) else {
        return Ok(());
    };
    if &chunk[4..8] != b"JSON" {
        return Ok(());
    }
    let json_len = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as usize;
    let Some(json) = bytes.get(20..).and_then(|rest| rest.get(..json_len)) else {
        return Ok(());
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(json) else {
        return Err(text::model_damaged().into());
    };
    let accessors = value
        .get("accessors")
        .and_then(|a| a.as_array())
        .map_or(0, Vec::len) as u64;
    let primitives = value
        .get("meshes")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .flat_map(|mesh| {
            mesh.get("primitives")
                .and_then(|p| p.as_array())
                .into_iter()
                .flatten()
        });
    for primitive in primitives {
        let position = primitive
            .get("attributes")
            .and_then(|a| a.get("POSITION"))
            .and_then(|i| i.as_u64());
        if position.is_some_and(|index| index >= accessors) {
            return Err(text::model_damaged().into());
        }
    }
    Ok(())
}

/// What a file may expand into once loaded. A small file can name one mesh or picture many times
/// over, so its size on disk says little.
#[derive(Clone, Copy)]
struct Limits {
    image_bytes: u64,
    vertices: usize,
    indices: usize,
    keys: usize,
}

const LIMITS: Limits = Limits {
    image_bytes: 1 << 30,
    vertices: 8_000_000,
    indices: 24_000_000,
    keys: 8_000_000,
};

fn parse_library(bytes: &[u8]) -> Result<AnimationLibrary, String> {
    parse_library_within(bytes, &LIMITS)
}

fn parse_library_within(bytes: &[u8], limits: &Limits) -> Result<AnimationLibrary, String> {
    if bytes.len() as u64 > MAX_MODEL_BYTES {
        return Err(text::model_too_large().into());
    }
    check_glb(bytes, bytes.len() as u64)?;
    let parsed = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let doc = &parsed.document;
    validate_accessors(doc)?;
    check_expansion(doc, limits)?;
    let blob = parsed.blob.as_deref().unwrap_or_default();
    let data = |buffer: buffer::Buffer| match buffer.source() {
        buffer::Source::Bin => Some(blob),
        buffer::Source::Uri(_) => None,
    };
    let clips = read_clips(doc, data)?;
    if clips.is_empty() {
        return Err(text::sheet_library_empty().into());
    }
    let nodes = read_nodes(doc);
    Ok(AnimationLibrary(Arc::new(Skeleton::new(nodes, clips))))
}

/// Where the left and the right jump unit's nozzle joints are, in the model's frame. `None`
/// when the file can't be read or lacks one of them.
pub fn nozzle_joints(source: &Source) -> Option<[Vec3; 2]> {
    let bytes = source.read().ok()?;
    check_glb(&bytes, bytes.len() as u64).ok()?;
    let gltf = gltf::Gltf::from_slice(&bytes).ok()?;
    let nodes = read_nodes(&gltf.document);
    let locals: Vec<_> = nodes
        .iter()
        .map(|n| (n.translation, n.rotation, n.scale))
        .collect();
    let mut globals = vec![Mat4::IDENTITY; nodes.len()];
    let mut seen = vec![0; nodes.len()];
    let mut joint = |name: &str| {
        let at = nodes.iter().position(|n| n.name.as_deref() == Some(name))?;
        let matrix = global(at, &nodes, &locals, &mut globals, &mut seen);
        Some(matrix.w_axis.truncate()).filter(|place| place.is_finite())
    };
    Some([joint("JOINT_nozzlel")?, joint("JOINT_nozzler")?])
}

/// Every node's parent and rest transform, with its name for matching across skeletons.
fn read_nodes(doc: &gltf::Document) -> Vec<RigNode> {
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
                name: node.name().map(str::to_owned),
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
}

/// Global matrix of a node, following parents wherever they sit in the file.
fn global(
    node: usize,
    nodes: &[RigNode],
    locals: &[(Vec3, Quat, Vec3)],
    globals: &mut [Mat4],
    seen: &mut [u8],
) -> Mat4 {
    // A loop, not recursion: a file can chain more nodes than the stack holds.
    let mut chain = Vec::new();
    let mut at = Some(node);
    // A cycle is invalid glTF. It is cut where it closes rather than followed forever.
    while let Some(index) = at
        && seen[index] == 0
    {
        seen[index] = 1;
        chain.push(index);
        at = nodes[index].parent;
    }
    let mut matrix = match at {
        Some(index) if seen[index] == 2 => globals[index],
        _ => Mat4::IDENTITY,
    };
    for index in chain.into_iter().rev() {
        let (t, r, s) = locals[index];
        matrix *= Mat4::from_scale_rotation_translation(s, r, t);
        seen[index] = 2;
        globals[index] = matrix;
    }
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

impl Channel {
    /// Whether any key moves this channel away from the node's rest transform.
    fn differs_from_rest(&self, rest: &RigNode) -> bool {
        self.inputs.iter().any(|&time| {
            let v = self.sample(time);
            match self.property {
                Property::Translation => {
                    (Vec3::new(v[0], v[1], v[2]) - rest.translation).length_squared() > 1e-8
                }
                Property::Rotation => {
                    let q = Quat::from_xyzw(v[0], v[1], v[2], v[3]);
                    1.0 - q.dot(rest.rotation).abs() > 1e-6
                }
                Property::Scale => {
                    (Vec3::new(v[0], v[1], v[2]) - rest.scale).length_squared() > 1e-8
                }
                Property::MorphTargetWeights => false,
            }
        })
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

fn take<T: Ord + std::ops::Sub<Output = T> + Copy>(left: &mut T, count: T) -> Result<(), String> {
    if count > *left {
        return Err(text::model_too_large().into());
    }
    *left = *left - count;
    Ok(())
}

/// Counts what every node copies from its mesh and skin, and every channel from its keys, before
/// any of it is read. The accessors must have been validated.
fn check_expansion(doc: &gltf::Document, limits: &Limits) -> Result<(), String> {
    let (mut vertices, mut indices, mut keys) = (limits.vertices, limits.indices, limits.keys);
    for node in doc.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let joints = node.skin().map_or(0, |skin| {
            let binds = skin.inverse_bind_matrices().map_or(0, |a| a.count());
            skin.joints().count().max(binds)
        });
        take(&mut vertices, joints)?;
        for primitive in mesh.primitives() {
            let count = primitive.attributes().map(|(_, a)| a.count()).max();
            let count = count.unwrap_or(0);
            // An empty primitive and its copy of the skin still take room.
            take(&mut vertices, count.max(1))?;
            take(&mut vertices, joints)?;
            take(
                &mut indices,
                primitive.indices().map_or(count, |a| a.count()),
            )?;
        }
    }
    for channel in doc.animations().flat_map(|a| a.channels()) {
        if channel.target().property() == Property::MorphTargetWeights {
            continue;
        }
        let sampler = channel.sampler();
        take(&mut keys, sampler.input().count())?;
        take(&mut keys, sampler.output().count())?;
    }
    Ok(())
}

/// What `gltf::import_images` does, counting each picture as it is decoded. Sizing them from their
/// headers first would mean choosing each decoder exactly as the glTF crate does.
fn import_images(
    doc: &gltf::Document,
    buffers: &[buffer::Data],
    mut left: u64,
) -> Result<Vec<image::Data>, String> {
    let mut images = Vec::new();
    for entry in doc.images() {
        let picture =
            image::Data::from_source(entry.source(), None, buffers).map_err(|e| match e {
                gltf::Error::Image(::image::ImageError::Limits(_)) => {
                    text::model_too_large().to_owned()
                }
                e => e.to_string(),
            })?;
        // The preview keeps four bytes a pixel, whatever the file holds.
        let rgba = u64::from(picture.width) * u64::from(picture.height) * 4;
        take(&mut left, rgba.max(picture.pixels.len() as u64))?;
        images.push(picture);
    }
    Ok(images)
}

/// Every image has to say where it is, within its buffer: the glTF crate unwraps the one and
/// slices by the other when it loads one.
fn check_images(doc: &gltf::Document) -> Result<(), String> {
    // It reads a buffer view over a URI, and then needs the view's MIME type.
    let found = doc
        .as_json()
        .images
        .iter()
        .all(|image| match image.buffer_view {
            Some(_) => image.mime_type.is_some(),
            None => image.uri.is_some(),
        });
    // `source` itself unwraps a missing URI, so it is only asked for once `found` holds.
    let within = || {
        doc.images().all(|image| match image.source() {
            image::Source::View { view, .. } => view
                .offset()
                .checked_add(view.length())
                .is_some_and(|end| end <= view.buffer().length()),
            image::Source::Uri { .. } => true,
        })
    };
    (found && within())
        .then_some(())
        .ok_or_else(|| text::model_damaged().into())
}

fn parse(bytes: &[u8], place: &dyn Fn(Option<&str>) -> Option<Mat4>) -> Result<Asset, String> {
    parse_within(bytes, place, &LIMITS)
}

fn parse_within(
    bytes: &[u8],
    place: &dyn Fn(Option<&str>) -> Option<Mat4>,
    limits: &Limits,
) -> Result<Asset, String> {
    if bytes.len() as u64 > MAX_MODEL_BYTES {
        return Err(text::model_too_large().into());
    }
    // Without this the parser reads anything else as JSON, and says so in those terms.
    check_glb(bytes, bytes.len() as u64)?;
    let gltf::Gltf {
        document: doc,
        blob,
    } = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    check_images(&doc)?;
    let buffers = gltf::import_buffers(&doc, None, blob).map_err(|e| e.to_string())?;
    let images = import_images(&doc, &buffers, limits.image_bytes)?;
    validate_accessors(&doc)?;
    check_expansion(&doc, limits)?;

    // Where every node of the shown scene ends up, parents before children.
    let mut globals = vec![None; doc.nodes().len()];
    let scene = doc
        .default_scene()
        .or_else(|| doc.scenes().next())
        .ok_or(text::model_no_scene())?;
    let mut queue: Vec<_> = scene.nodes().map(|n| (n, Mat4::IDENTITY, None)).collect();
    let mut shown = Vec::new();
    let mut missiles = vec![None; doc.nodes().len()];
    while let Some((node, parent, above)) = queue.pop() {
        if globals[node.index()].is_some() {
            continue;
        }
        let global = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        globals[node.index()] = Some(global);
        let missile = above.or_else(|| {
            missile_number(node.name()).map(|number| Missile {
                number,
                place: global.w_axis.truncate().to_array(),
            })
        });
        missiles[node.index()] = missile;
        queue.extend(node.children().map(|c| (c, global, missile)));
        shown.push(node);
    }
    shown.sort_by_key(|n| n.index());

    let has_animations = doc.animations().len() > 0;
    // A skinned model keeps its skeleton even without clips so shared in-game animations can
    // still be applied to it.
    let has_rig = has_animations || shown.iter().any(|node| node.skin().is_some());
    let nodes = if has_rig {
        read_nodes(&doc)
    } else {
        Vec::new()
    };
    let mut rig_primitives = Vec::new();
    let mut material_ids = BTreeSet::new();
    let mut skin_ids = BTreeSet::new();
    let mut source_vertices = 0_usize;
    // Accessor index to its size, so instanced meshes are counted once.
    let mut geometry = HashMap::new();

    let data = |b: buffer::Buffer| buffers.get(b.index()).map(|d| d.0.as_slice());
    let mut model = Model::default();
    // Image index to texture index, so a shared image is converted once.
    let mut used = vec![None; images.len()];
    for node in shown {
        let Some(mesh) = node.mesh() else { continue };
        let Some(placed) = place(node.name()) else {
            continue;
        };
        let global = placed * globals[node.index()].unwrap_or(Mat4::IDENTITY);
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
            for accessor in prim.attributes().map(|(_, a)| a).chain(prim.indices()) {
                geometry.insert(
                    accessor.index(),
                    (accessor.count() * accessor.size()) as u64,
                );
            }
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
                double_sided: material.double_sided(),
                mirrored: global.determinant() < 0.0,
                missile: missiles[node.index()],
            });
            if has_rig {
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
        read_clips(&doc, data)?
    } else {
        Vec::new()
    };
    model.info = ModelInfo {
        triangles: model.indices.len() / 3,
        vertices: source_vertices,
        primitives: model.parts.len(),
        materials: material_ids.len(),
        textures: images.len(),
        texture_bytes: images
            .iter()
            .map(|i| mip_chain_bytes(i.width, i.height))
            .sum(),
        geometry_bytes: geometry.values().sum(),
        skins: skin_ids.len(),
        clips: clips.len(),
    };
    let rig = has_rig.then(|| Rig {
        skeleton: Skeleton::new(nodes, clips),
        primitives: rig_primitives,
    });
    Ok(Asset { model, rig })
}

pub(crate) fn mip_chain_bytes(mut width: u32, mut height: u32) -> u64 {
    let mut total = 0;
    loop {
        total += u64::from(width) * u64::from(height) * 4;
        if width <= 1 && height <= 1 {
            return total;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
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

pub(crate) fn bounds(vertices: &[Vertex], indices: &[u32]) -> Result<([f32; 3], [f32; 3]), String> {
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

pub(crate) fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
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
    use std::io::{Read, Write};

    use super::*;

    #[test]
    fn a_zipped_source_names_and_measures_the_model_entry() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("mod.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        z.start_file(
            "data/equipment/guns/model.glb",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"glb-bytes").unwrap();
        z.finish().unwrap();
        let source = Source::Zipped {
            zip: zip_path.clone(),
            entry: "data/equipment/guns/model.glb".into(),
        };
        assert_eq!(source.display_name().as_deref(), Some("model.glb"));
        assert_eq!(source.byte_len(), Some(9));
        assert_eq!(source.file(), zip_path.as_path());
        assert_eq!(
            Source::File(dir.path().join("other.glb"))
                .display_name()
                .as_deref(),
            Some("other.glb")
        );
    }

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

    /// Small GLB builder for the retargeting fixtures.
    struct Bin {
        bytes: Vec<u8>,
        views: Vec<(usize, usize, Option<&'static str>, Option<usize>)>,
        accessors: Vec<String>,
    }

    impl Bin {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                views: Vec::new(),
                accessors: Vec::new(),
            }
        }

        fn view(&mut self, data: &[u8]) -> usize {
            self.view_with_stride(data, None)
        }

        fn view_with_stride(&mut self, data: &[u8], stride: Option<usize>) -> usize {
            while !self.bytes.len().is_multiple_of(4) {
                self.bytes.push(0);
            }
            let offset = self.bytes.len();
            self.bytes.extend_from_slice(data);
            self.views.push((offset, data.len(), None, stride));
            self.views.len() - 1
        }

        fn accessor(
            &mut self,
            view: usize,
            component: u32,
            count: usize,
            kind: &str,
            bounds: Option<(&str, &str)>,
        ) -> usize {
            let bounds = bounds
                .map(|(min, max)| format!(r#","min":{min},"max":{max}"#))
                .unwrap_or_default();
            self.accessors.push(format!(
                r#"{{"bufferView":{view},"componentType":{component},"count":{count},"type":"{kind}"{bounds}}}"#
            ));
            self.accessors.len() - 1
        }

        fn floats(&mut self, values: &[f32], count: usize, kind: &str) -> usize {
            let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
            let view = self.view(&data);
            self.accessor(view, 5126, count, kind, None)
        }

        fn wrap(self, body: &str) -> Vec<u8> {
            let views: Vec<String> = self
                .views
                .iter()
                .map(|&(offset, len, target, stride)| {
                    let target = target.map_or(String::new(), |t| format!(r#","target":"{t}""#));
                    let stride = stride.map_or(String::new(), |s| format!(r#","byteStride":{s}"#));
                    format!(
                        r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{len}{target}{stride}}}"#
                    )
                })
                .collect();
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"scene":0,{body},"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}]}}"#,
                self.bytes.len(),
                views.join(","),
                self.accessors.join(",")
            );
            let mut json = json.into_bytes();
            json.resize(json.len().next_multiple_of(4), b' ');
            let total = 12 + 8 + json.len() + 8 + self.bytes.len();
            let mut out = b"glTF".to_vec();
            out.extend(2_u32.to_le_bytes());
            out.extend((total as u32).to_le_bytes());
            out.extend((json.len() as u32).to_le_bytes());
            out.extend(b"JSON");
            out.extend(json);
            out.extend((self.bytes.len() as u32).to_le_bytes());
            out.extend(b"BIN\0");
            out.extend(self.bytes);
            out
        }
    }

    fn rotation_x(degrees: f32) -> [f32; 4] {
        let half = degrees.to_radians() / 2.0;
        [half.sin(), 0.0, 0.0, half.cos()]
    }

    /// A skinned triangle on a three-bone hand chain. `Grip_fist` bends the finger; `Grip_open`
    /// repeats the rest pose while still targeting the whole chain.
    fn pilot_with_grips() -> Vec<u8> {
        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3, "VEC3");
        bin.accessors[positions] =
            bin.accessors[positions].replace("}", r#","min":[0,0,0],"max":[1,1,0]}"#);
        let joints_view = bin.view(&[2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0]);
        let joints = bin.accessor(joints_view, 5121, 3, "VEC4", None);
        let weights = bin.floats(
            &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            3,
            "VEC4",
        );
        let times = bin.floats(&[0.0, 1.0], 2, "SCALAR");
        let root_rest = bin.floats(&[0.0; 6], 2, "VEC3");
        let hand_rest = bin.floats(&[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], 2, "VEC3");
        let fist = rotation_x(90.0);
        let fist_rotation = bin.floats(
            &[0.0, 0.0, 0.0, 1.0, fist[0], fist[1], fist[2], fist[3]],
            2,
            "VEC4",
        );
        let open_rotation = bin.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], 2, "VEC4");
        let animation = |name: &str, index: usize| {
            format!(
                r#"{{"name":"{name}","samplers":[
                    {{"input":{times},"output":{root_rest},"interpolation":"LINEAR"}},
                    {{"input":{times},"output":{hand_rest},"interpolation":"LINEAR"}},
                    {{"input":{times},"output":{index},"interpolation":"LINEAR"}}
                ],"channels":[
                    {{"sampler":0,"target":{{"node":1,"path":"translation"}}}},
                    {{"sampler":1,"target":{{"node":2,"path":"translation"}}}},
                    {{"sampler":2,"target":{{"node":3,"path":"rotation"}}}}
                ]}}"#
            )
        };
        let body = format!(
            r#""scenes":[{{"nodes":[0,1]}}],
            "nodes":[
                {{"name":"mesh","mesh":0,"skin":0,"translation":[9,9,9]}},
                {{"name":"root","children":[2]}},
                {{"name":"hand_r","translation":[0,1,0],"children":[3]}},
                {{"name":"index_01_r","translation":[0,1,0]}}
            ],
            "skins":[{{"joints":[1,2,3]}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[0.5,1,1,1]}}}}],
            "meshes":[{{"primitives":[{{"material":0,"attributes":{{"POSITION":{positions},"JOINTS_0":{joints},"WEIGHTS_0":{weights}}}}}]}}],
            "animations":[{},{}]"#,
            animation("Grip_fist", fist_rotation),
            animation("Grip_open", open_rotation)
        );
        bin.wrap(&body)
    }

    /// A meshless animation library on the same named bones. `Idle_Loop` lifts the root two units
    /// and holds the finger at 60 degrees.
    fn library_with_idle() -> Vec<u8> {
        let mut bin = Bin::new();
        let times = bin.floats(&[0.0, 2.0], 2, "SCALAR");
        let root_lift = bin.floats(&[0.0, 0.0, 0.0, 0.0, 2.0, 0.0], 2, "VEC3");
        let hand_rest = bin.floats(&[0.0, 1.0, 0.0, 0.0, 1.0, 0.0], 2, "VEC3");
        let finger = rotation_x(60.0);
        let finger_rest = bin.floats(
            &[
                finger[0], finger[1], finger[2], finger[3], finger[0], finger[1], finger[2],
                finger[3],
            ],
            2,
            "VEC4",
        );
        let body = format!(
            r#""scenes":[{{"nodes":[0]}}],
            "nodes":[
                {{"name":"root","children":[1]}},
                {{"name":"hand_r","translation":[0,1,0],"children":[2]}},
                {{"name":"index_01_r","translation":[0,1,0]}}
            ],
            "animations":[{{"name":"Idle_Loop","samplers":[
                {{"input":{times},"output":{root_lift},"interpolation":"LINEAR"}},
                {{"input":{times},"output":{hand_rest},"interpolation":"LINEAR"}},
                {{"input":{times},"output":{finger_rest},"interpolation":"LINEAR"}}
            ],"channels":[
                {{"sampler":0,"target":{{"node":0,"path":"translation"}}}},
                {{"sampler":1,"target":{{"node":1,"path":"translation"}}}},
                {{"sampler":2,"target":{{"node":2,"path":"rotation"}}}}
            ]}}]"#
        );
        bin.wrap(&body)
    }

    fn assert_near(position: [f32; 3], expected: [f32; 3]) {
        for (a, b) in position.into_iter().zip(expected) {
            assert!((a - b).abs() < 1e-4, "{position:?} != {expected:?}");
        }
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
        assert!(m.info.geometry_bytes > 0);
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
    fn a_skinned_model_without_clips_keeps_its_rig() {
        let asset = load_asset_bytes("still.glb", &glb("", false)).unwrap();
        let rig = asset.rig.as_ref().expect("a skinned model keeps its bones");
        assert!(rig.clips().is_empty());
    }

    #[test]
    fn kit_library_is_discovered_and_a_configured_file_wins() {
        let game = tempfile::tempdir().unwrap();
        assert_eq!(find_animation_library(None, Some(game.path())), None);

        let kit = ual_path(game.path());
        std::fs::create_dir_all(kit.parent().unwrap()).unwrap();
        std::fs::write(&kit, library_with_idle()).unwrap();
        assert_eq!(
            find_animation_library(None, Some(game.path())),
            Some(kit.clone())
        );

        let elsewhere = tempfile::tempdir().unwrap();
        let custom = elsewhere.path().join("custom_ual.glb");
        std::fs::write(&custom, library_with_idle()).unwrap();
        assert_eq!(
            find_animation_library(Some(&custom), Some(game.path())),
            Some(custom)
        );
        // A configured file that was moved away falls back to the kit's copy.
        let missing = elsewhere.path().join("moved.glb");
        assert_eq!(
            find_animation_library(Some(&missing), Some(game.path())),
            Some(kit)
        );
    }

    #[test]
    fn library_clips_retarget_by_name_and_grips_only_touch_moved_bones() {
        let asset = load_asset_bytes("pilot.glb", &pilot_with_grips()).unwrap();
        let rig = asset.rig.as_ref().unwrap();
        assert_eq!(
            rig.clips()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            ["Grip_fist", "Grip_open"]
        );
        let library = parse_library(&library_with_idle()).unwrap();
        assert_eq!(library.clips()[0].name, "Idle_Loop");
        assert_eq!(library.clips()[0].duration, 2.0);
        assert!(rig.retargets(&library));
        assert!(preferred_library_clip(&library.clips()) == Some(0));

        // Without an overlay the library's 60-degree finger rotation and root lift apply.
        let base = library.pose(rig, 0, 0.0, None).unwrap();
        assert_near(base.vertices[2].position, [0.0, 2.5, 0.8660]);
        let lifted = library.pose(rig, 0, 1.0, None).unwrap();
        assert_near(lifted.vertices[0].position, [0.0, 3.0, 0.0]);

        // Grip_open repeats the rest pose. Layered over Idle_Loop it opens the finger (the
        // vertex on the finger comes back to +Y) but leaves the lifted root and hand alone.
        let opened = library.pose(rig, 0, 1.0, Some((1, 0.0))).unwrap();
        assert_near(opened.vertices[2].position, [0.0, 4.0, 0.0]);

        // Grip_fist's 90-degree finger bend applies on the grip bones only.
        let fisted = library.pose(rig, 0, 1.0, Some((0, 1.0))).unwrap();
        assert_near(fisted.vertices[2].position, [0.0, 3.0, 1.0]);
    }

    /// `nodes` copies of one triangle, each drawn `images` pictures of `side` by `side` pixels.
    fn repeated(nodes: usize, images: usize, side: u32) -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        ::image::GrayImage::new(side, side)
            .write_to(&mut png, ::image::ImageFormat::Png)
            .unwrap();
        repeated_picture(nodes, images, png.get_ref(), "image/png")
    }

    fn repeated_picture(nodes: usize, images: usize, picture: &[u8], mime: &str) -> Vec<u8> {
        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3, "VEC3");
        bin.accessors[positions] =
            bin.accessors[positions].replace("}", r#","min":[0,0,0],"max":[1,1,0]}"#);
        let view = bin.view(picture);
        let list = |item: String, count: usize| vec![item; count].join(",");
        let body = format!(
            r#""scenes":[{{"nodes":[{}]}}],"nodes":[{}],"images":[{}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions}}}}}]}}]"#,
            (0..nodes)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(","),
            list(r#"{"mesh":0}"#.into(), nodes),
            list(
                format!(r#"{{"bufferView":{view},"mimeType":"{mime}"}}"#),
                images
            ),
        );
        bin.wrap(&body)
    }

    fn load_within(bytes: &[u8], limits: Limits) -> Result<(), String> {
        parse_within(bytes, &|_| Some(Mat4::IDENTITY), &limits).map(drop)
    }

    #[test]
    fn a_file_that_repeats_a_mesh_or_a_picture_past_the_limit_is_refused() {
        let too_large = Err(text::model_too_large().to_owned());
        // 8 x 8 grey pictures take 256 bytes each once they are RGBA.
        let bytes = repeated(4, 4, 8);
        let fits = Limits {
            image_bytes: 1024,
            vertices: 12,
            indices: 12,
            ..LIMITS
        };
        assert_eq!(load_within(&bytes, fits), Ok(()));
        for over in [
            Limits {
                image_bytes: 1023,
                ..fits
            },
            Limits {
                vertices: 11,
                ..fits
            },
            Limits {
                indices: 11,
                ..fits
            },
        ] {
            assert_eq!(load_within(&bytes, over), too_large);
        }
    }

    #[test]
    fn a_picture_that_its_bytes_do_not_give_away_is_still_counted() {
        let mut jpeg = std::io::Cursor::new(Vec::new());
        ::image::GrayImage::new(8, 8)
            .write_to(&mut jpeg, ::image::ImageFormat::Jpeg)
            .unwrap();
        let mut jpeg = jpeg.into_inner();
        // The decoder skips a stray byte after the start marker. Format guessing does not.
        jpeg.insert(2, 0);
        assert!(::image::guess_format(&jpeg).is_err());
        let bytes = repeated_picture(1, 4, &jpeg, "image/jpeg");
        let fits = Limits {
            image_bytes: 1024,
            ..LIMITS
        };
        assert_eq!(load_within(&bytes, fits), Ok(()));
        let over = Limits {
            image_bytes: 1023,
            ..fits
        };
        assert_eq!(
            load_within(&bytes, over),
            Err(text::model_too_large().to_owned())
        );
    }

    #[test]
    fn animation_keys_are_counted_for_every_channel() {
        let bytes = library_with_idle();
        let none = Limits { keys: 1, ..LIMITS };
        assert_eq!(
            parse_library_within(&bytes, &none).err(),
            Some(text::model_too_large().to_owned())
        );
        assert!(parse_library_within(&bytes, &LIMITS).is_ok());
    }

    #[test]
    fn a_very_deep_chain_of_nodes_is_followed_without_running_out_of_stack() {
        const DEPTH: usize = 100_000;
        let nodes: Vec<String> = (0..DEPTH)
            .map(|i| {
                let name = match i {
                    0 => r#""name":"JOINT_nozzlel","#,
                    1 => r#""name":"JOINT_nozzler","#,
                    _ => "",
                };
                // Each node's parent is the one after it.
                match i {
                    0 => format!(r#"{{{name}"translation":[1,0,0]}}"#),
                    _ => format!(r#"{{{name}"translation":[1,0,0],"children":[{}]}}"#, i - 1),
                }
            })
            .collect();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"nodes":[{}]}}"#,
            nodes.join(",")
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep.glb");
        std::fs::write(&path, glb_from_json(&json)).unwrap();
        let [left, _] = nozzle_joints(&Source::File(path)).unwrap();
        assert_eq!(left.x, DEPTH as f32);
    }

    #[test]
    fn a_damaged_model_gives_no_nozzle_joints() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.glb");
        let whole = pilot_with_grips();
        let joints = |bytes: &[u8]| {
            std::fs::write(&path, bytes).unwrap();
            nozzle_joints(&Source::File(path.clone()))
        };
        for cut in (0..whole.len()).step_by(7) {
            assert_eq!(joints(&whole[..cut]), None, "{cut}");
        }
        // Whatever one broken byte says, reading it must not panic.
        for at in (0..whole.len()).step_by(3) {
            let mut bytes = whole.clone();
            bytes[at] ^= 0x35;
            joints(&bytes);
        }
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        assert!(load_bytes("a.glb", b"model").is_err());
        let whole = glb("", false);
        assert!(load_bytes("a.glb", &whole[..whole.len() - 40]).is_err());
    }

    #[test]
    fn truncated_and_corrupted_models_are_clean_errors() {
        let whole = glb("", false);
        for cut in (0..whole.len()).step_by(5) {
            assert!(
                load_bytes("cut.glb", &whole[..cut]).is_err(),
                "cut at {cut}"
            );
        }
        let mut bad_version = whole.clone();
        bad_version[4] = 1;
        let mut bad_chunk = whole.clone();
        bad_chunk[16..20].copy_from_slice(b"JUNK");
        let mut bad_json_len = whole.clone();
        bad_json_len[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        for (name, bytes) in [
            ("version.glb", bad_version),
            ("chunk.glb", bad_chunk),
            ("len.glb", bad_json_len),
        ] {
            assert!(load_bytes(name, &bytes).is_err(), "{name}");
        }
    }

    #[test]
    fn oversized_models_and_libraries_are_refused_before_parsing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.glb");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_MODEL_BYTES + 1).unwrap();
        drop(file);
        assert_eq!(
            load(&Source::File(path.clone())).unwrap_err(),
            text::model_too_large()
        );
        assert_eq!(
            load_animation_library(&path).unwrap_err(),
            text::model_too_large()
        );

        let zip_path = dir.path().join("big.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        z.start_file("model.glb", zip::write::SimpleFileOptions::default())
            .unwrap();
        let mut zeros = std::io::repeat(0_u8).take(MAX_MODEL_BYTES + 1);
        std::io::copy(&mut zeros, &mut z).unwrap();
        z.finish().unwrap();
        let source = Source::Zipped {
            zip: zip_path,
            entry: "model.glb".into(),
        };
        assert_eq!(load(&source).unwrap_err(), text::model_too_large());
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xffff_ffff_u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320 & mask);
            }
        }
        !crc
    }

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend(kind);
        out.extend(data);
        out.extend(crc32(&out[4..]).to_be_bytes());
        out
    }

    fn huge_png() -> Vec<u8> {
        let mut ihdr = 0xffff_u32.to_be_bytes().to_vec();
        ihdr.extend(0xffff_u32.to_be_bytes());
        ihdr.extend([8, 6, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend(chunk(b"IHDR", &ihdr));
        png.extend(chunk(b"IDAT", &[]));
        png.extend(chunk(b"IEND", &[]));
        png
    }

    fn glb_with_image(png: &[u8]) -> Vec<u8> {
        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], 3, "VEC3");
        bin.accessors[positions] =
            bin.accessors[positions].replace("}", r#","min":[0,0,0],"max":[1,1,0]}"#);
        let image = bin.view(png);
        let body = format!(
            r#""scenes":[{{"nodes":[0]}}],
            "nodes":[{{"mesh":0}}],
            "materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}}}}],
            "textures":[{{"source":0}}],
            "images":[{{"bufferView":{image},"mimeType":"image/png"}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions}}},"material":0}}]}}]"#
        );
        bin.wrap(&body)
    }

    #[test]
    fn an_embedded_image_with_huge_dimensions_is_refused() {
        let bytes = glb_with_image(&huge_png());
        let err = load_bytes("huge.glb", &bytes).unwrap_err();
        assert_eq!(err, text::model_too_large());
    }

    #[test]
    fn byte_entry_points_parse_and_reject_without_a_file() {
        assert!(parse_bytes(&glb("", false)).is_ok());
        assert!(parse_bytes(b"model").is_err());
        let whole = glb("", false);
        assert!(parse_bytes(&whole[..whole.len() - 40]).is_err());
        assert!(parse_library_bytes(&library_with_idle()).is_ok());
        assert!(parse_library_bytes(b"model").is_err());
    }

    #[test]
    fn a_glb_with_a_bad_header_length_is_rejected() {
        // Minimized fuzz crash: a header length under 12 made the glTF crate subtract overflow.
        let bytes = b"glTFg\0\0\0\0\0\0\0";
        assert!(parse_bytes(bytes).is_err());
        assert!(parse_library_bytes(bytes).is_err());
        let mut short = b"glTF".to_vec();
        short.truncate(4);
        assert!(parse_bytes(&short).is_err());
        assert!(parse_library_bytes(&short).is_err());
    }

    fn glb_from_json(json: &str) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + json.len();
        let mut out = b"glTF".to_vec();
        out.extend(2_u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out
    }

    #[test]
    fn a_glb_with_an_image_past_the_end_of_its_buffer_is_rejected() {
        let mut bytes = glb_with_image(&huge_png());
        // Push the image's view, the last one, past the end.
        let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&bytes[20..20 + json_len]).unwrap();
        let at = 20 + json.rfind("\"byteOffset\":").expect("a view") + 13;
        bytes[at] = b'9';
        assert_eq!(
            parse_bytes(&bytes).err().as_deref(),
            Some(text::model_damaged())
        );
    }

    #[test]
    fn a_glb_with_an_image_that_points_nowhere_is_rejected() {
        // Fuzz crash: the glTF crate unwraps the source of an image when it loads it.
        for image in [
            "{}",
            r#"{"bufferView":0}"#,
            r#"{"bufferView":0,"uri":"data:image/png;base64,AAAA"}"#,
        ] {
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":4,"uri":"data:application/octet-stream;base64,AAAAAA=="}}],
                "bufferViews":[{{"buffer":0,"byteLength":4}}],"images":[{image}]}}"#
            );
            assert!(parse_bytes(&glb_from_json(&json)).is_err(), "{image}");
        }
    }

    #[test]
    fn a_glb_position_pointing_past_the_accessors_is_rejected() {
        // Minimized fuzz crash: validation indexed accessors[0] with no accessors present.
        let bytes = glb_from_json(
            r#"{"asset":{"version":"2.0"},"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#,
        );
        assert!(parse_bytes(&bytes).is_err());
        assert!(parse_library_bytes(&bytes).is_err());
    }

    #[test]
    fn an_accessor_with_the_wrong_shape_is_rejected() {
        // Minimized form of the fuzz crash: POSITION declared VEC2 instead of VEC3.
        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0; 6], 3, "VEC2");
        let bytes = bin.wrap(&format!(
            r#""scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions}}}}}]}}]"#
        ));
        assert!(parse_bytes(&bytes).is_err());
        assert!(parse_library_bytes(&bytes).is_err());

        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0; 9], 3, "VEC3");
        let normal = bin.floats(&[0.0; 6], 3, "VEC2");
        let bytes = bin.wrap(&format!(
            r#""scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions},"NORMAL":{normal}}}}}]}}]"#
        ));
        assert!(parse_bytes(&bytes).is_err());
    }

    #[test]
    fn unsupported_index_and_color_component_types_are_rejected() {
        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0; 9], 3, "VEC3");
        let view = bin.view(&[0u8; 12]);
        let indices = bin.accessor(view, 5126, 3, "SCALAR", None);
        let bytes = bin.wrap(&format!(
            r#""scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions}}},"indices":{indices}}}]}}]"#
        ));
        assert!(parse_bytes(&bytes).is_err());

        let mut bin = Bin::new();
        let positions = bin.floats(&[0.0; 9], 3, "VEC3");
        let view = bin.view(&[0u8; 18]);
        let colors = bin.accessor(view, 5122, 3, "VEC3", None);
        let bytes = bin.wrap(&format!(
            r#""scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions},"COLOR_0":{colors}}}}}]}}]"#
        ));
        assert!(parse_bytes(&bytes).is_err());
    }

    #[test]
    fn a_bad_animation_accessor_shape_is_rejected() {
        let mut bin = Bin::new();
        let times = bin.floats(&[0.0, 1.0], 2, "SCALAR");
        let values = bin.floats(&[0.0; 4], 2, "VEC2");
        let bytes = bin.wrap(&format!(
            r#""nodes":[{{"name":"n"}}],
            "animations":[{{"samplers":[{{"input":{times},"output":{values}}}],
            "channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}]"#
        ));
        assert!(parse_library_bytes(&bytes).is_err());
        assert!(parse_bytes(&bytes).is_err());
    }

    #[test]
    fn a_glb_with_invalid_json_is_rejected() {
        // Fuzz crash: a mangled JSON byte skipped the raw checks and glTF validation indexed
        // an empty accessors list for POSITION.
        let json = r#"{"asset":{"version":"2.0"},"accessors":[],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut bytes = glb_from_json(json);
        let at = 20 + json.find("accessors").unwrap() + 5;
        bytes[at] = 0xf6;
        assert!(parse_bytes(&bytes).is_err());
        assert!(parse_library_bytes(&bytes).is_err());
    }

    #[test]
    fn a_too_small_byte_stride_is_rejected() {
        let mut bin = Bin::new();
        let view = bin.view_with_stride(&[0u8; 36], Some(8));
        let positions = bin.accessor(view, 5126, 3, "VEC3", None);
        let bytes = bin.wrap(&format!(
            r#""scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":{positions}}}}}]}}]"#
        ));
        assert!(parse_bytes(&bytes).is_err());
    }
}
