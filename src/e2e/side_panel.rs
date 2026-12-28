//! Long names and headings in the side panel, at the smallest window.

use eframe::egui::{Event, Rect, vec2};
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;

const SMALLEST: eframe::egui::Vec2 = vec2(1060.0, 520.0);
const LONG_NAME: &str = "Two Dogs On A Toyota Hilux Chasing The Whole Convoy";

/// The side panel's copy of a text that the mod list shows too.
#[track_caller]
fn in_side_panel(gui: &Gui, text: &str) -> Rect {
    let found = gui.all(text).into_iter();
    found
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap_or_else(|| panic!("{text:?} is not on screen:\n{}", gui.screen()))
}

#[test]
fn a_long_mod_name_stops_short_of_its_badge_and_hover_shows_it_all() {
    journey(
        module_path!(),
        "a_long_mod_name_stops_short_of_its_badge_and_hover_shows_it_all",
        |gui| {
            write(
                &gui.dir.join("store/hilux/mod.json"),
                format!(r#"{{"id":"hilux","name":"{LONG_NAME}","version":"1.0"}}"#),
            );
            gui.restart();
            gui.size = SMALLEST;
            gui.settle();
            gui.tick(LONG_NAME);
            gui.shot("long_name_on_launch");
            assert!(
                in_side_panel(gui, LONG_NAME).right() <= gui.at(text::badge_on_launch()).left(),
                "{}",
                gui.screen()
            );

            gui.click(text::launch());
            gui.shot("long_name_linked");
            let name = in_side_panel(gui, LONG_NAME);
            assert!(name.right() <= SMALLEST.x - 10.0, "{}", gui.screen());

            gui.send(Event::PointerMoved(name.center()));
            gui.shot("long_name_hover");
            assert!(
                gui.sees_part(&format!("{LONG_NAME}\nhilux")),
                "{}",
                gui.screen()
            );
        },
    );
}

#[test]
fn a_long_heading_stops_short_of_its_count() {
    journey(
        module_path!(),
        "a_long_heading_stops_short_of_its_count",
        |gui| {
            gui.app.session.config.language = LanguageChoice::Es;
            gui.app.session.lock().unwrap().save_config().unwrap();
            gui.restart();
            crate::ui::fonts::install(gui.ctx(), text::Lang::Es);
            gui.size = SMALLEST;
            gui.settle();
            gui.shot("long_heading_es");
            let heading = gui.at(text::in_game_folder());
            assert!(
                heading.right() <= gui.at(&text::linked_count(0)).left() - 8.0,
                "{}",
                gui.screen()
            );

            gui.send(Event::PointerMoved(heading.center()));
            assert_eq!(gui.all(text::in_game_folder()).len(), 2, "{}", gui.screen());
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
