//! A gun on the F-4's back pylon, for the 3D view. The kit does not state how the game mounts it,
//! so this is inferred from `f4_pylons.json`: the gun's origin is at `gun_at`, the plate's pivot at
//! `ct`, and the gun keeps its own size.

use std::path::{Path, PathBuf};

use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use serde_json::Value;

use crate::bounded;
use crate::game;
use crate::model::{self, Model, Part, Source, Vertex};
use crate::text;

/// The native gun side of `f4_pylons.glb`; the game mirrors it for the other side.
const PLATE_NODES: &str = "gaplatel";
/// The glb has no materials.
const PLATE_COLOR: [f32; 4] = [0.18, 0.19, 0.2, 1.0];
const MAX_PIVOT_BYTES: u64 = 1024 * 1024;

/// Where the gun's `pylon` block moves it from the place the Type 87 has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub offset: [f64; 3],
    /// Degrees about x, y and z.
    pub rot: [f64; 3],
    pub scale: f64,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            offset: [0.0; 3],
            rot: [0.0; 3],
            scale: 1.0,
        }
    }
}

impl Placement {
    /// Scales, turns in Godot's default order (YXZ), then moves.
    pub fn matrix(&self) -> Mat4 {
        let [x, y, z] = self.rot.map(|degrees| (degrees as f32).to_radians());
        Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale as f32),
            Quat::from_euler(EulerRot::YXZ, y, x, z),
            Vec3::from(self.offset.map(|v| v as f32)),
        )
    }
}

/// The kit's two files about the F-4's pylons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitFiles {
    pub glb: PathBuf,
    pub pivots: PathBuf,
}

impl KitFiles {
    /// `None` unless the kit in `game_dir` has both.
    pub fn find(game_dir: &Path) -> Option<Self> {
        let folder = game::modding_kit_files(game_dir).join("assets/tsf/f4");
        let files = Self {
            glb: folder.join("f4_pylons.glb"),
            pivots: folder.join("f4_pylons.json"),
        };
        (files.glb.is_file() && files.pivots.is_file()).then_some(files)
    }
}

/// Where the pylon's plate is in the gun's own frame, with the pylon out to the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mount(Mat4);

impl Mount {
    pub fn parse(pivots: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(pivots).ok()?;
        let mode = json.pointer("/modes/fwd")?;
        let numbers = |key: &str| -> Option<Vec<f32>> {
            let list = mode.get(key)?.as_array()?;
            list.iter().map(|v| Some(v.as_f64()? as f32)).collect()
        };
        let three = |key| Some(Vec3::from(<[f32; 3]>::try_from(numbers(key)?).ok()?));
        let turn = Quat::from_array(<[f32; 4]>::try_from(numbers("plate")?).ok()?);
        let place = three("ct")? - three("gun_at")?;
        (turn.length_squared() > f32::EPSILON)
            .then(|| Self(Mat4::from_rotation_translation(turn.normalize(), place)))
    }
}

/// The plate and a gun as one model. A new placement moves only the gun's vertices.
#[derive(Debug)]
pub struct Mounted {
    model: Model,
    gun_rest: Vec<Vertex>,
    placement: Placement,
}

impl Mounted {
    pub fn load(gun: &Source, kit: &KitFiles) -> Result<Self, String> {
        let pivots = bounded::read_file(&kit.pivots, MAX_PIVOT_BYTES).map_err(|e| e.to_string())?;
        let mount =
            Mount::parse(&pivots).ok_or_else(|| text::pylon_pivots_unreadable().to_owned())?;
        let plate = model::load_nodes(&Source::File(kit.glb.clone()), PLATE_NODES)?;
        Ok(Self::new(plate, mount, model::load(gun)?))
    }

    pub fn new(mut plate: Model, mount: Mount, gun: Model) -> Self {
        for vertex in &mut plate.vertices {
            move_vertex(vertex, mount.0);
            vertex.color = PLATE_COLOR;
        }
        let first_vertex = plate.vertices.len() as u32;
        let first_index = plate.indices.len() as u32;
        let texture_count = plate.textures.len();
        plate.vertices.extend_from_slice(&gun.vertices);
        plate
            .indices
            .extend(gun.indices.iter().map(|i| first_vertex + i));
        plate.parts.extend(gun.parts.into_iter().map(|part| Part {
            first: first_index + part.first,
            texture: part.texture.map(|t| texture_count + t),
            ..part
        }));
        plate.textures.extend(gun.textures);
        let mut mounted = Self {
            model: plate,
            gun_rest: gun.vertices,
            placement: Placement::default(),
        };
        mounted.lay();
        mounted
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Returns whether the gun moved.
    pub fn place(&mut self, placement: Placement) -> bool {
        if placement == self.placement {
            return false;
        }
        self.placement = placement;
        self.lay();
        true
    }

    fn lay(&mut self) {
        let matrix = self.placement.matrix();
        let first = self.model.vertices.len() - self.gun_rest.len();
        for (vertex, rest) in self.model.vertices[first..].iter_mut().zip(&self.gun_rest) {
            *vertex = *rest;
            move_vertex(vertex, matrix);
        }
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for &i in &self.model.indices {
            let point = Vec3::from(self.model.vertices[i as usize].position);
            (min, max) = (min.min(point), max.max(point));
        }
        (self.model.min, self.model.max) = (min.to_array(), max.to_array());
    }
}

/// `matrix` turns, moves and scales evenly, so it turns a normal the same way.
fn move_vertex(vertex: &mut Vertex, matrix: Mat4) {
    vertex.position = matrix
        .transform_point3(Vec3::from(vertex.position))
        .to_array();
    vertex.normal = (Mat3::from_mat4(matrix) * Vec3::from(vertex.normal))
        .normalize_or_zero()
        .to_array();
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIVOTS: &str = r#"{"modes": {"fwd": {
        "ct": [-2.0, 2.0, 1.0], "gun_at": [-2.0, 1.5, 0.0], "plate": [0.707107, 0.0, 0.0, 0.707107]
    }}}"#;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        Vec3::from(a).distance(Vec3::from(b)) < 1e-4
    }

    fn triangle(at: [f32; 3]) -> Model {
        let vertex = Vertex {
            position: at,
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            color: [1.0; 4],
        };
        Model {
            vertices: vec![vertex; 3],
            indices: vec![0, 1, 2],
            parts: vec![Part {
                first: 0,
                count: 3,
                texture: None,
                cutoff: 0.0,
                ..Part::default()
            }],
            ..Model::default()
        }
    }

    #[test]
    fn the_plate_sits_where_the_pivots_put_it_from_the_gun() {
        let mount = Mount::parse(PIVOTS.as_bytes()).unwrap();
        let point = mount.0.transform_point3(Vec3::Y);
        assert!(near(point.to_array(), [0.0, 0.5, 2.0]), "{point}");
        assert!(Mount::parse(b"{}").is_none());
    }

    #[test]
    fn a_point_is_scaled_then_turned_then_moved() {
        let placement = Placement {
            offset: [10.0, 0.0, 0.0],
            rot: [0.0, 90.0, 0.0],
            scale: 2.0,
        };
        let point = placement.matrix().transform_point3(Vec3::Z);
        assert!(near(point.to_array(), [12.0, 0.0, 0.0]), "{point}");
    }

    #[test]
    fn x_turns_before_y() {
        let placement = Placement {
            rot: [90.0, 90.0, 0.0],
            ..Placement::default()
        };
        let point = placement.matrix().transform_point3(Vec3::Y);
        assert!(near(point.to_array(), [1.0, 0.0, 0.0]), "{point}");
    }

    #[test]
    fn a_new_placement_moves_the_gun_and_leaves_the_plate() {
        let mount = Mount::parse(PIVOTS.as_bytes()).unwrap();
        let mut mounted = Mounted::new(triangle([0.0; 3]), mount, triangle([0.0, 0.0, -1.0]));
        let plate = mounted.model().vertices[0].position;
        assert_eq!(mounted.model().indices, [0, 1, 2, 3, 4, 5]);
        assert_eq!(mounted.model().parts[1].first, 3);

        let moved = Placement {
            offset: [0.0, 1.0, 0.0],
            ..Placement::default()
        };
        assert!(mounted.place(moved));
        assert_eq!(mounted.model().vertices[0].position, plate);
        assert!(near(mounted.model().vertices[3].position, [0.0, 1.0, -1.0]));
        assert!(!mounted.place(moved));

        assert!(mounted.place(Placement::default()));
        assert!(near(mounted.model().vertices[3].position, [0.0, 0.0, -1.0]));
    }
}
