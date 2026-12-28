//! The Mod Editor: changing an item, putting it back, and making new things.

use eframe::egui::{Event, Key, Modifiers, Pos2};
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
