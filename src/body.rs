//! The F-4's body for the 3D view, put together from two of the kit's files: `f4_torso.glb` holds
//! every part about its own joint, and `tsf_f4_skeleton.glb` says where the joints are. The
//! skeleton file requires a glTF extension the model reader refuses, so only its JSON is read.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec3};
use serde_json::Value;

use crate::bounded;
use crate::equipment::{Part, Side};
use crate::game;
use crate::model::{self, MAX_MODEL_BYTES, Model, Source};
use crate::text;

/// The game file of the machine that the body belongs to.
pub const F4_FILE: &str = "data/tsf_stats/f4.json";
/// The glb has no materials. Linear.
const BODY_COLOR: [f32; 4] = [0.25, 0.27, 0.3, 1.0];

/// The kit's two files about the F-4's body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyFiles {
    pub torso: PathBuf,
    pub skeleton: PathBuf,
}

impl BodyFiles {
    /// `None` unless the kit in `game_dir` has both.
    pub fn find(game_dir: &Path) -> Option<Self> {
        let files = game::modding_kit_files(game_dir);
        let files = Self {
            torso: files.join("assets/tsf/f4/f4_torso.glb"),
            skeleton: files
                .with_file_name("reference")
                .join("tsf_f4_skeleton.glb"),
        };
        (files.torso.is_file() && files.skeleton.is_file()).then_some(files)
    }
}

/// The body in its rest pose.
#[derive(Debug)]
pub struct Body {
    pub model: Model,
    /// Left, then right.
    pivots: [Vec3; 2],
    /// Torso, then hips.
    parts: [Vec3; 2],
}

impl Body {
    pub fn load(files: &BodyFiles) -> Result<Self, String> {
        let skeleton = bounded::read_file(&files.skeleton, MAX_MODEL_BYTES);
        let skeleton = skeleton.map_err(|e| e.to_string())?;
        let unreadable = || text::body_skeleton_unreadable().to_owned();
        let joints = joints(&skeleton).ok_or_else(unreadable)?;
        let pivot = |name| joints.get(name).copied().ok_or_else(unreadable);
        let pivots = [pivot("JOINT_padl")?, pivot("JOINT_padr")?];
        let parts = [pivot("JOINT_torso_waist")?, pivot("JOINT_hips")?];
        let mut model = model::load_placed(&Source::File(files.torso.clone()), |name| {
            let joint = joint_of(name?);
            joints.get(&joint).map(|&at| Mat4::from_translation(at))
        })?;
        for vertex in &mut model.vertices {
            vertex.color = BODY_COLOR;
        }
        Ok(Self {
            model,
            pivots,
            parts,
        })
    }

    /// The point a shoulder's pauldron turns about.
    pub fn pivot(&self, side: Side) -> Vec3 {
        self.pivots[match side {
            Side::Left => 0,
            Side::Right => 1,
        }]
    }

    /// The origin that an extra arm's mount is measured from.
    pub fn part_origin(&self, part: Part) -> Vec3 {
        self.parts[match part {
            Part::Torso => 0,
            Part::Hips => 1,
        }]
    }
}

/// The joint a mesh such as `padl_lt` hangs on. The chest hatch and its fittings have no joint of
/// their own and are modelled about the torso's, so without them the chest is open.
fn joint_of(mesh: &str) -> String {
    match mesh.split('_').next().unwrap_or_default() {
        "torso" | "hatch" | "hbolt" | "hrail" => "JOINT_torso_waist".to_owned(),
        part => format!("JOINT_{part}"),
    }
}

/// Where each joint of a `.glb` is at rest: its translation on top of its parents'. Rotations are
/// left out, as the kit's skeleton is saved mid-pose.
fn joints(glb: &[u8]) -> Option<HashMap<String, Vec3>> {
    let length = u32::from_le_bytes(glb.get(12..16)?.try_into().ok()?);
    if glb.get(..4)? != b"glTF" || glb.get(16..20)? != b"JSON" {
        return None;
    }
    let json = glb.get(20..)?.get(..usize::try_from(length).ok()?)?;
    let json: Value = serde_json::from_slice(json).ok()?;
    let nodes = json.get("nodes")?.as_array()?;
    let mut parents = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        let children = node.get("children").and_then(Value::as_array);
        for child in children.into_iter().flatten() {
            let child = usize::try_from(child.as_u64()?).ok()?;
            *parents.get_mut(child)? = Some(index);
        }
    }
    let translation = |index: usize| {
        let list = nodes[index].get("translation").and_then(Value::as_array);
        let mut at = Vec3::ZERO;
        for (to, from) in at.as_mut().iter_mut().zip(list.into_iter().flatten()) {
            *to = from.as_f64().unwrap_or_default() as f32;
        }
        at
    };
    let joints = nodes.iter().enumerate().filter_map(|(index, node)| {
        let name = node.get("name")?.as_str()?;
        name.starts_with("JOINT_").then(|| {
            // Bounded by the node count, so a loop of parents ends.
            let chain = std::iter::successors(Some(index), |&i| parents[i]).take(nodes.len());
            (name.to_owned(), chain.map(translation).sum())
        })
    });
    Some(joints.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut out = b"glTF".to_vec();
        let mut put = |bytes: &[u8]| out.extend_from_slice(bytes);
        let chunks = if bin.is_empty() { 8 } else { 16 };
        put(&2u32.to_le_bytes());
        put(&((12 + chunks + json.len() + bin.len()) as u32).to_le_bytes());
        put(&(json.len() as u32).to_le_bytes());
        put(b"JSON");
        put(&json);
        if !bin.is_empty() {
            put(&(bin.len() as u32).to_le_bytes());
            put(b"BIN\0");
            put(bin);
        }
        out
    }

    /// Meshes of one triangle each: a pauldron, the torso, a finger with no joint and the hatch.
    fn torso() -> Vec<u8> {
        let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let bin: Vec<u8> = corners.iter().flat_map(|v| v.to_le_bytes()).collect();
        let json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0,1,2,3]}],
            "nodes":[{"name":"padl_lt","mesh":0},{"name":"torso_dk","mesh":0},
                     {"name":"fingl00_dk","mesh":0},{"name":"hatch_lt","mesh":0}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
            "buffers":[{"byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
                          "min":[0,0,0],"max":[1,1,0]}]}"#;
        glb(json, &bin)
    }

    /// The waist turns a quarter, which the rest pose leaves out.
    const SKELETON: &str = r#"{"extensionsRequired":["KHR_node_visibility"],"nodes":[
        {"name":"JOINT_hips","translation":[0,10,0],"children":[1]},
        {"name":"JOINT_torso_waist","translation":[0,1,0],"rotation":[0,0.707,0,0.707],
         "children":[2,3]},
        {"name":"JOINT_padl","translation":[-4,3,0]},
        {"name":"JOINT_padr","translation":[4,3,0]}]}"#;

    #[test]
    fn each_part_sits_on_its_joint_and_a_part_without_one_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let files = BodyFiles {
            torso: dir.path().join("torso.glb"),
            skeleton: dir.path().join("skeleton.glb"),
        };
        std::fs::write(&files.torso, torso()).unwrap();
        std::fs::write(&files.skeleton, glb(SKELETON, &[])).unwrap();
        let body = Body::load(&files).unwrap();

        assert_eq!(body.pivot(Side::Left), Vec3::new(-4.0, 14.0, 0.0));
        assert_eq!(body.pivot(Side::Right), Vec3::new(4.0, 14.0, 0.0));
        assert_eq!(body.part_origin(Part::Torso), Vec3::new(0.0, 11.0, 0.0));
        assert_eq!(body.part_origin(Part::Hips), Vec3::new(0.0, 10.0, 0.0));
        let starts: Vec<_> = body.model.vertices.iter().step_by(3).collect();
        let at: Vec<_> = starts.iter().map(|v| v.position).collect();
        assert_eq!(at, [[-4.0, 14.0, 0.0], [0.0, 11.0, 0.0], [0.0, 11.0, 0.0]]);
    }

    #[test]
    fn a_skeleton_without_the_pauldrons_is_refused() {
        assert!(joints(b"glTF").is_none());
        let found = joints(&glb(r#"{"nodes":[{"name":"JOINT_hips"}]}"#, &[])).unwrap();
        assert!(!found.contains_key("JOINT_padl"));
    }

    #[test]
    fn a_loop_of_parents_ends() {
        let json = r#"{"nodes":[{"name":"JOINT_a","children":[1]},{"children":[0]}]}"#;
        assert!(joints(&glb(json, &[])).is_some());
    }
}
