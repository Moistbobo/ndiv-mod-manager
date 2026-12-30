//! The Mod Editor: changing an item, putting it back, and making new things.

use std::path::{Path, PathBuf};

use eframe::egui::{Event, Key, Modifiers, Pos2};
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::equipment::ModelSlot;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;
use super::tour::speak;

const LANGUAGES: [(LanguageChoice, text::Lang); 14] = [
    (LanguageChoice::En, text::Lang::En),
    (LanguageChoice::ZhHans, text::Lang::ZhHans),
    (LanguageChoice::ZhHant, text::Lang::ZhHant),
    (LanguageChoice::Ja, text::Lang::Ja),
    (LanguageChoice::Ko, text::Lang::Ko),
    (LanguageChoice::Es, text::Lang::Es),
    (LanguageChoice::Ru, text::Lang::Ru),
    (LanguageChoice::PtBr, text::Lang::PtBr),
    (LanguageChoice::El, text::Lang::El),
    (LanguageChoice::De, text::Lang::De),
    (LanguageChoice::Fr, text::Lang::Fr),
    (LanguageChoice::FrCa, text::Lang::FrCa),
    (LanguageChoice::Pl, text::Lang::Pl),
    (LanguageChoice::Uk, text::Lang::Uk),
];

/// The list's `Add…` buttons stay clear of the divider at its right.
fn add_buttons_clear_the_divider(gui: &Gui) {
    const LIST_WIDTH: f32 = 300.0;
    let buttons = gui.all(text::add_more());
    assert!(!buttons.is_empty(), "{}", gui.screen());
    for at in buttons {
        let button_right = at.right() + gui.ctx().global_style().spacing.button_padding.x;
        assert!(
            button_right <= LIST_WIDTH - 8.0,
            "{:?}: ends at {button_right}",
            text::lang()
        );
    }
}

/// A point over the item's form, to scroll it.
const FORM: Pos2 = Pos2::new(700.0, 400.0);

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

#[test]
fn the_small_editor_fits_every_language() {
    journey(
        module_path!(),
        "the_small_editor_fits_every_language",
        |gui| {
            for (language, lang) in LANGUAGES {
                speak(gui, language, lang);
                gui.click_starting(text::tab_editor());
                add_buttons_clear_the_divider(gui);
                gui.click("ALPHA RIFLE");

                let preview = gui.at(text::preview_model());
                let more = if gui.sees(text::restore()) {
                    text::restore()
                } else {
                    "…"
                };
                let right = gui.at(more);
                assert!(
                    (preview.center().y - right.center().y).abs() < 8.0,
                    "{lang:?}: two rows\n{}",
                    gui.screen()
                );
                assert!(
                    right.left() > preview.right(),
                    "{lang:?}: the buttons overlap\n{}",
                    gui.screen()
                );
                if more == "…" {
                    gui.click("…");
                    assert!(gui.sees(text::restore()), "{}", gui.screen());
                    assert!(gui.sees(text::overwrite_defaults()), "{}", gui.screen());
                }
            }
        },
    );
}

#[test]
fn the_restore_buttons_are_inline_when_there_is_room() {
    journey(
        module_path!(),
        "the_restore_buttons_are_inline_when_there_is_room",
        |gui| {
            gui.click(text::tab_editor());
            gui.click("ALPHA RIFLE");
            assert!(gui.sees(text::restore()), "{}", gui.screen());
            assert!(gui.sees(text::overwrite_defaults()), "{}", gui.screen());
            assert!(!gui.sees("…"), "{}", gui.screen());
        },
    );
}

#[test]
fn a_long_card_title_stays_on_one_line() {
    journey(
        module_path!(),
        "a_long_card_title_stays_on_one_line",
        |gui| {
            speak(gui, LanguageChoice::Uk, text::Lang::Uk);
            gui.click_starting(text::tab_editor());
            gui.click("ALPHA RIFLE");
            let rounds = gui.at("600").center().y;
            let dashes = gui.all("—");
            assert!(!dashes.is_empty(), "{}", gui.screen());
            for dash in dashes
                .iter()
                .filter(|d| (d.center().y - rounds).abs() < 40.0)
            {
                assert!((dash.center().y - rounds).abs() < 4.0, "{}", gui.screen());
            }
        },
    );
}

#[test]
fn greek_translates_the_patch_badge_and_the_mods_header() {
    journey(
        module_path!(),
        "greek_translates_the_patch_badge_and_the_mods_header",
        |gui| {
            speak(gui, LanguageChoice::El, text::Lang::El);
            assert!(gui.sees("ΤΡΟΠΟΠΟΙΗΣΕΙΣ"), "{}", gui.screen());
            assert!(!gui.sees("MODS"), "{}", gui.screen());
            gui.click_starting(text::tab_editor());
            assert!(gui.sees("ΔΙΟΡΘΩΣΗ"), "{}", gui.screen());
            assert!(!gui.sees("PATCH"), "{}", gui.screen());
        },
    );
}

#[test]
fn undo_brings_back_a_reset_projectile_model_and_saving_the_reset_drops_its_size() {
    journey(
        module_path!(),
        "undo_brings_back_a_reset_projectile_model_and_saving_the_reset_drops_its_size",
        |gui| {
            let file = gui.dir.join("store/alpha/data/equipment/guns/rifle.json");
            let model = "res://assets/mods/alpha/shot.tscn";
            write(
                &file,
                format!(
                    r#"{{"name":"ALPHA RIFLE","projectile":{{"model":"{model}","model_scale":3}}}}"#
                ),
            );
            let projectile = || -> serde_json::Value {
                let saved: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
                saved["projectile"].clone()
            };
            gui.click(text::tab_editor());
            gui.click("ALPHA RIFLE");
            // The model's rows are below the fold.
            gui.scroll_down(FORM);

            let reset = number_beside(gui, text::model_row(), text::reset());
            gui.click_at(reset);
            gui.send(Event::Key {
                key: Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            });
            assert!(gui.sees("shot.tscn"), "{}", gui.screen());
            number_beside(gui, text::model_scale_label(), "3.00");

            let reset = number_beside(gui, text::model_row(), text::reset());
            gui.click_at(reset);
            gui.click(text::save());
            assert_eq!(projectile()["model"], serde_json::Value::Null);
            assert_eq!(projectile()["model_scale"], serde_json::Value::Null);
        },
    );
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
                gui.scroll_down(FORM);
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
