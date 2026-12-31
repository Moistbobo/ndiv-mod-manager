//! Long names and headings in the side panel, at the smallest window.

use eframe::egui::{Event, vec2};
use ndiv_mod_manager::text;

use super::gui::write;
use super::journey;

const SMALLEST: eframe::egui::Vec2 = vec2(1060.0, 520.0);
const LONG_NAME: &str = "Two Dogs On A Toyota Hilux Chasing The Whole Convoy";

#[test]
fn a_long_mod_name_stops_short_of_the_window_edge_and_hover_shows_it_all() {
    journey(
        module_path!(),
        "a_long_mod_name_stops_short_of_the_window_edge_and_hover_shows_it_all",
        |gui| {
            write(
                &gui.dir.join("game/mods/hilux/mod.json"),
                format!(r#"{{"id":"hilux","name":"{LONG_NAME}","version":"1.0"}}"#),
            );
            gui.restart();
            gui.size = SMALLEST;
            gui.settle();
            gui.shot("long_name_added_in_game");
            let name = gui.at(LONG_NAME);
            assert!(name.right() <= SMALLEST.x - 10.0, "{}", gui.screen());

            gui.send(Event::PointerMoved(name.center()));
            gui.shot("long_name_hover");
            assert!(
                gui.sees_part(&format!("{LONG_NAME}\n{}", text::added_by_hand_hover())),
                "{}",
                gui.screen()
            );
        },
    );
}

#[test]
fn long_script_and_conflict_rows_stop_short_of_what_is_on_their_right() {
    journey(
        module_path!(),
        "long_script_and_conflict_rows_stop_short_of_what_is_on_their_right",
        |gui| {
            let name = "AVeryLongAutoloadNameThatCannotFitTheSidePanel";
            let file = "a_very_long_script_file_name_that_cannot_fit_the_side_panel.gd";
            let game = gui.dir.join("game");
            write(&game.join(file), "extends Node\n");
            write(
                &game.join("override.cfg"),
                format!("[autoload]\n{name}=\"*res://{file}\"\n"),
            );
            gui.restart();
            gui.size = SMALLEST;
            gui.settle();
            gui.tick("Delta Patch");
            gui.tick("Echo Patch");
            gui.shot("long_script_and_conflict");
            for long in [name, file] {
                let drawn = gui.at(long);
                assert!(
                    drawn.right() <= gui.at(text::badge_runs_code()).left(),
                    "{}",
                    gui.screen()
                );
                gui.send(Event::PointerMoved(drawn.center()));
                assert_eq!(gui.all(long).len(), 2, "{}", gui.screen());
            }
            gui.shot("long_script_hover");
        },
    );
}
