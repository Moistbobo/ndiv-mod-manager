//! The Mod Editor: changing an item, putting it back, and making new things.

use std::path::{Path, PathBuf};

use eframe::egui::Pos2;
use ndiv_mod_manager::equipment::ModelSlot;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;

/// The number to the right of a row's label.
fn number_beside(gui: &Gui, label: &str, value: &str) -> Pos2 {
    let label = gui.at(label);
    gui.all(value)
        .into_iter()
        .find(|at| (at.center().y - label.center().y).abs() < 8.0 && at.left() > label.right())
        .unwrap_or_else(|| panic!("no {value} beside:\n{}", gui.screen()))
        .center()
}

#[test]
fn a_changed_gun_is_saved_and_restored_to_the_same_bytes() {
    journey(
        module_path!(),
        "a_changed_gun_is_saved_and_restored_to_the_same_bytes",
        |gui| {
            let file = gui.dir.join("store/alpha/data/equipment/guns/rifle.json");
            let before = std::fs::read(&file).unwrap();
            gui.click(text::tab_editor());
            gui.click("ALPHA RIFLE");

            let damage = number_beside(gui, text::stat_damage(), "3.00");
            gui.type_at(damage, "7");
            assert_eq!(
                std::fs::read(&file).unwrap(),
                before,
                "nothing is written before Save"
            );
            gui.click(text::save());
            let saved: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert_eq!(
                saved["stats"]["dmg"].as_f64(),
                Some(7.0),
                "{:?}",
                gui.app.errors
            );

            gui.click(text::restore());
            gui.click_topmost(text::restore());
            assert_eq!(std::fs::read(&file).unwrap(), before, "{}", gui.screen());
        },
    );
}

#[test]
fn a_new_mod_takes_a_patch_of_a_game_gun() {
    journey(
        module_path!(),
        "a_new_mod_takes_a_patch_of_a_game_gun",
        |gui| {
            gui.click(text::tab_editor());
            gui.click(text::new_mod_more());
            let name_box = gui.below(text::new_mod_title());
            gui.type_at(name_box, "Zed Test");
            let made = gui.dir.join("store/zed_test");
            assert!(
                made.join("mod.json").is_file(),
                "{:?} {}",
                gui.app.errors,
                gui.screen()
            );

            // The `Add…` button on the new mod's header, which is last by name.
            gui.click_last(text::add_more());
            gui.click(text::add_guns());
            // The mods that patch it are listed under the same name, so the menu's is the one.
            gui.click_topmost("STOCK RIFLE");
            let patch = made.join("patches/zed_test/data/equipment/guns/stock.json");
            assert!(patch.is_file(), "{:?} {}", gui.app.errors, gui.screen());
        },
    );
}

#[test]
fn a_mod_takes_a_research_tree() {
    journey(module_path!(), "a_mod_takes_a_research_tree", |gui| {
        gui.click(text::tab_editor());
        // Alpha Base's header is the first.
        gui.click(text::add_more());
        gui.click_topmost(text::add_research());
        let tree = gui.dir.join("store/alpha/data/research/alpha.json");
        assert!(tree.is_file(), "{:?} {}", gui.app.errors, gui.screen());
    });
}

/// Writes a `.gltf` and its `.bin`: three corners, drawn `triangles` times over.
fn model_of(dir: &Path, triangles: usize) -> PathBuf {
    let corners = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut bin: Vec<u8> = corners.iter().flat_map(|v| v.to_le_bytes()).collect();
    let indices = [0u16, 1, 2].iter().flat_map(|v| v.to_le_bytes());
    let drawn: Vec<u8> = indices.collect::<Vec<_>>().repeat(triangles);
    let (first, count, bytes) = (bin.len(), triangles * 3, drawn.len());
    bin.extend(drawn);
    let name = format!("shot_{triangles}");
    write(&dir.join(format!("{name}.bin")), &bin);
    let gltf = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }] }],
        "buffers": [{ "uri": format!("{name}.bin"), "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteLength": first },
            { "buffer": 0, "byteOffset": first, "byteLength": bytes }
        ],
        "accessors": [
            {
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]
            },
            { "bufferView": 1, "componentType": 5123, "count": count, "type": "SCALAR" }
        ]
    });
    let path = dir.join(format!("{name}.gltf"));
    write(&path, gltf.to_string());
    path
}

#[test]
fn a_heavy_projectile_model_is_warned_about_and_still_saved() {
    journey(
        module_path!(),
        "a_heavy_projectile_model_is_warned_about_and_still_saved",
        |gui| {
            gui.click(text::tab_editor());
            gui.click("ALPHA RIFLE");
            let item = gui.app.editor.selected.clone().unwrap();
            let pick = |gui: &mut Gui, triangles| {
                let path = model_of(&gui.dir.join("picked"), triangles);
                gui.app.add_model(&item, ModelSlot::Projectile, &path);
                gui.settle();
                assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
                // The warning's place is below the fold.
                let nose = gui.at(text::nose_label()).center();
                gui.scroll_down(nose);
            };

            pick(gui, 20_000);
            assert!(!gui.sees_part("frame rate"), "{}", gui.screen());
            gui.shot("heavy-model-at-the-limit");

            pick(gui, 20_001);
            assert!(gui.sees_part("20,001 triangles"), "{}", gui.screen());
            gui.shot("heavy-model-over-the-limit");

            gui.click(text::nose_forward());
            gui.click_topmost(text::nose_back());
            assert!(gui.sees(text::nose_back()), "{}", gui.screen());
            assert!(gui.sees_part("20,001 triangles"), "{}", gui.screen());

            gui.click(text::save());
            let file = gui.dir.join("store/alpha/data/equipment/guns/rifle.json");
            let saved: serde_json::Value =
                serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            let model = saved["projectile"]["model"].as_str().unwrap_or_default();
            let model = model.strip_prefix("res://").unwrap_or_default();
            assert!(
                model.ends_with(".tscn") && gui.dir.join("store/alpha").join(model).is_file(),
                "{model:?} {:?}",
                gui.app.errors
            );
        },
    );
}
