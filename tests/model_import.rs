//! Picking a model: `.gltf` packing, the written scene, and what a save puts into the mod.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use ndiv_mod_manager::equipment::{self, Backups, Document, ModelSlot, PendingFiles};
use ndiv_mod_manager::model::{MAX_MODEL_BYTES, Model, Part, Vertex};
use ndiv_mod_manager::store::{Store, StoreMod};
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::{self, Layout, Nose, Picked};
use serde_json::{Value, json};

/// One triangle: positions, then the indices.
fn bin(first: [f32; 3]) -> Vec<u8> {
    let points = [first, [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    points
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn gltf(buffer: &str, nodes: Value) -> Value {
    json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": (0..nodes.as_array().unwrap().len()).collect::<Vec<_>>()}],
        "nodes": nodes,
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                       "min": [0, 0, 0], "max": [2, 1, 1]}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"uri": buffer, "byteLength": 36}],
    })
}

/// A `.gltf` in `folder` with its `.bin` beside it, the nose along +X.
fn write_gltf(folder: &Path, buffer: &str, nodes: Value) -> std::path::PathBuf {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("the data.bin"), bin([2.0, 0.0, 0.0])).unwrap();
    let path = folder.join("m.gltf");
    fs::write(&path, gltf(buffer, nodes).to_string()).unwrap();
    path
}

fn one_node() -> Value {
    json!([{"mesh": 0}])
}

fn model(path: &Path) -> Arc<Model> {
    match tscn::load(path) {
        Ok(Picked::Model(model)) => model,
        Ok(Picked::Scene(_)) => panic!("read as a scene"),
        Err(why) => panic!("{why}"),
    }
}

fn refusal(path: &Path) -> String {
    tscn::load(path).err().expect("refused")
}

#[test]
fn a_gltf_is_read_with_the_files_beside_it() {
    let t = tempfile::tempdir().unwrap();
    for buffer in ["the%20data.bin", "./the data.bin"] {
        let path = write_gltf(t.path(), buffer, one_node());
        assert_eq!(model(&path).indices.len(), 3, "{buffer}");
    }
}

#[test]
fn a_gltf_cannot_name_a_file_outside_its_folder() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("secret.bin"), bin([9.0, 9.0, 9.0])).unwrap();
    let absolute = t.path().join("secret.bin").display().to_string();
    for buffer in [
        "../secret.bin",
        "%2e%2e/secret.bin",
        "..%5Csecret.bin",
        "file:///C:/secret.bin",
        "//server/share/a.bin",
        "\\\\server\\share\\a.bin",
        "/secret.bin",
        "bad%zz.bin",
        "bad%ff.bin",
        "cut%2",
        absolute.as_str(),
    ] {
        let path = write_gltf(&t.path().join("in"), buffer, one_node());
        assert_eq!(refusal(&path), text::model_file_outside(buffer));
    }
}

#[test]
fn a_missing_file_is_named() {
    let t = tempfile::tempdir().unwrap();
    let path = write_gltf(t.path(), "gone.bin", one_node());
    assert_eq!(refusal(&path), text::model_file_missing("gone.bin"));
}

#[test]
fn a_gltf_over_the_limit_with_its_files_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let path = write_gltf(t.path(), "big.bin", one_node());
    let big = fs::File::create(t.path().join("big.bin")).unwrap();
    big.set_len(MAX_MODEL_BYTES).unwrap();
    assert_eq!(refusal(&path), text::model_files_too_large());
}

#[test]
fn the_nose_is_turned_to_minus_z() {
    let t = tempfile::tempdir().unwrap();
    let model = model(&write_gltf(t.path(), "the data.bin", one_node()));
    let aabb = |nose| {
        let scene = tscn::write(&model, nose, Layout::Single).unwrap();
        let line = scene.lines().find(|l| l.starts_with("\"aabb\"")).unwrap();
        line.to_owned()
    };
    assert_eq!(aabb(Nose::Forward), "\"aabb\": AABB(0, 0, 0, 2, 1, 1),");
    // The point at x = 2 is now at z = -2.
    assert_eq!(aabb(Nose::Right), "\"aabb\": AABB(0, 0, -2, 1, 1, 2),");
}

#[test]
fn a_rack_keeps_its_missiles_apart_and_writes_none_of_the_models_text() {
    let t = tempfile::tempdir().unwrap();
    let nodes = json!([
        {"mesh": 0, "name": "evil\"]\n[sub_resource type=\"GDScript\" id=\"x\"]"},
        {"mesh": 0, "name": "Missile2", "translation": [0.5, 1, -2]},
        {"mesh": 0, "name": "Missile99"},
    ]);
    let model = model(&write_gltf(t.path(), "the data.bin", nodes));
    let scene = tscn::write(&model, Nose::Forward, Layout::Rack).unwrap();
    assert!(!scene.contains("evil") && !scene.contains("GDScript") && !scene.contains("99"));
    let nodes: Vec<&str> = scene.lines().filter(|l| l.starts_with("[node")).collect();
    assert_eq!(
        nodes,
        [
            "[node name=\"Model\" type=\"Node3D\"]",
            "[node name=\"Body\" type=\"MeshInstance3D\" parent=\".\"]",
            "[node name=\"Missile2\" type=\"MeshInstance3D\" parent=\".\"]",
        ]
    );
    assert!(scene.contains("transform = Transform3D(1, 0, 0, 0, 1, 0, 0, 0, 1, 0.5, 1, -2)"));

    let single = tscn::write(&model, Nose::Forward, Layout::Single).unwrap();
    assert_eq!(single.matches("[node").count(), 1);
    assert_eq!(single.matches("\"primitive\": 3").count(), 3);
}

#[test]
fn a_value_that_is_not_a_number_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let path = write_gltf(t.path(), "nan.bin", one_node());
    fs::write(t.path().join("nan.bin"), bin([f32::NAN, 0.0, 0.0])).unwrap();
    let written = tscn::write(&model(&path), Nose::Forward, Layout::Single);
    assert_eq!(written.err().as_deref(), Some(text::model_bad_number()));
}

/// The engine reads 2 byte indices up to 65536 vertices.
#[test]
fn indices_widen_past_65536_vertices() {
    for (count, bytes) in [(65536_u32, 2), (65537, 4)] {
        let vertex = Vertex {
            position: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            color: [1.0; 4],
        };
        // Every vertex once, in whole triangles.
        let mut indices: Vec<u32> = (0..count).collect();
        indices.resize(indices.len().next_multiple_of(3), 0);
        let model = Model {
            vertices: vec![vertex; count as usize],
            parts: vec![Part {
                count: indices.len() as u32,
                ..Part::default()
            }],
            indices: indices.clone(),
            ..Model::default()
        };
        let scene = tscn::write(&model, Nose::Forward, Layout::Single).unwrap();
        let line = scene.lines().find(|l| l.starts_with("\"index_data\""));
        let encoded = line.unwrap().split('"').nth(3).unwrap();
        let decoded = base64::decode(encoded).unwrap();
        assert_eq!(decoded.len(), indices.len() * bytes, "{count}");
    }
}

#[test]
fn a_scene_is_copied_as_it_is_unless_it_needs_other_files() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("m.tscn");
    let good = "[gd_scene format=3]\n\n[node name=\"M\" type=\"Node3D\"]\n";
    fs::write(&path, good).unwrap();
    assert!(matches!(tscn::load(&path), Ok(Picked::Scene(bytes)) if bytes == good.as_bytes()));
    fs::write(&path, "[gd_scene]\n[ext_resource path=\"res://a.png\"]\n").unwrap();
    assert_eq!(refusal(&path), text::scene_needs_files());
    fs::write(&path, "glTF").unwrap();
    assert_eq!(refusal(&path), text::not_a_scene());
}

#[test]
fn a_picked_file_over_the_limit_or_cut_short_is_refused() {
    let t = tempfile::tempdir().unwrap();
    for name in ["m.glb", "m.gltf", "m.tscn"] {
        let path = t.path().join(name);
        let file = fs::File::create(&path).unwrap();
        file.set_len(ndiv_mod_manager::model::MAX_MODEL_BYTES + 1)
            .unwrap();
        assert_eq!(refusal(&path), text::model_too_large(), "{name}");
        fs::write(&path, "[gd_").unwrap();
        assert!(tscn::load(&path).is_err(), "{name}");
    }
}

const GUN: &str = "data/equipment/guns/g.json";

fn gun_mod(root: &Path, zipped: bool) -> StoreMod {
    let manifest = r#"{"id":"m","name":"m","version":"1","game_version":"0.7.10"}"#;
    let files = [("mod.json", manifest), (GUN, r#"{"name":"G"}"#)];
    if zipped {
        fs::create_dir_all(root).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(root.join("m.zip")).unwrap());
        for (name, text) in files {
            z.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    } else {
        for (name, text) in files {
            let path = root.join("m").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }
    Store::new(root).scan().unwrap().mods.remove(0)
}

/// Saves the gun with `scene` as its projectile's model, or with none.
fn save(m: &StoreMod, backups: &Backups, scene: Option<&str>) {
    let item = equipment::items(m).unwrap().remove(0);
    let opened = equipment::read(m, GUN).unwrap();
    let mut doc = Document::parse(&opened).unwrap();
    let mut files = PendingFiles::new();
    match scene {
        Some(scene) => {
            let bytes = scene.as_bytes().to_vec();
            let rel = equipment::model_path(m, &files, "My Shell.glb", &bytes).unwrap();
            doc.set_model(ModelSlot::Projectile, &format!("res://{rel}"));
            files.insert(rel, Arc::new(bytes));
        }
        None => doc.reset(ModelSlot::Projectile.path()),
    }
    backups
        .save(m, &item, &opened, &doc.to_bytes(), &files)
        .unwrap();
}

fn models(m: &StoreMod) -> Vec<String> {
    let mut files = m.list_files().unwrap();
    files.retain(|f| f.contains("editor_models/"));
    files.sort();
    files
}

#[test]
fn a_save_puts_the_model_in_the_mod_and_removes_it_when_it_is_no_longer_named() {
    let t = tempfile::tempdir().unwrap();
    for zipped in [false, true] {
        let root = t.path().join(zipped.to_string());
        let m = gun_mod(&root.join("store"), zipped);
        let backups = Backups::new(root.join("backups"));
        let first = "assets/mods/m/editor_models/my_shell.tscn";

        save(&m, &backups, Some("[gd_scene] one"));
        assert_eq!(models(&m), [first], "zipped: {zipped}");

        // The same name with other bytes is numbered. The first stays for the restore.
        save(&m, &backups, Some("[gd_scene] two"));
        let second = "assets/mods/m/editor_models/my_shell_2.tscn";
        assert!(models(&m).contains(&second.to_owned()));
        let saved = Document::parse(&equipment::read(&m, GUN).unwrap()).unwrap();
        let named = format!("res://{second}");
        assert_eq!(saved.model(ModelSlot::Projectile), Some(named.as_str()));

        save(&m, &backups, None);
        assert_eq!(models(&m), Vec::<String>::new(), "zipped: {zipped}");
    }
}

#[test]
fn a_name_from_the_picked_file_stays_inside_the_models_folder() {
    let t = tempfile::tempdir().unwrap();
    let m = gun_mod(t.path(), false);
    let rel = equipment::model_path(&m, &PendingFiles::new(), "..\\..\\A b.GLB", b"x");
    let rel = rel.unwrap();
    let name = rel.strip_prefix("assets/mods/m/editor_models/").unwrap();
    assert!(!name.contains(['/', '\\']), "{name}");
}
