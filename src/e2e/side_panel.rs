//! Long names and headings in the side panel, at the smallest window.

use eframe::egui::{Event, vec2};
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::write;
use super::journey;

const SMALLEST: eframe::egui::Vec2 = vec2(1060.0, 520.0);
const LONG_ID: &str = "2_dogs_on_a_toyota_hilux_mbb";

#[test]
fn a_long_mod_id_stops_short_of_its_badge_and_hover_shows_it_all() {
    journey(
        module_path!(),
        "a_long_mod_id_stops_short_of_its_badge_and_hover_shows_it_all",
        |gui| {
            write(
                &gui.dir.join("store").join(LONG_ID).join("mod.json"),
                format!(r#"{{"id":"{LONG_ID}","name":"Hilux","version":"1.0"}}"#),
            );
            gui.restart();
            gui.size = SMALLEST;
            gui.settle();
            gui.tick("Hilux");
            gui.shot("long_id_on_launch");
            assert!(
                gui.at(LONG_ID).right() <= gui.at(text::badge_on_launch()).left(),
                "{}",
                gui.screen()
            );

            gui.click(text::launch());
            gui.shot("long_id_linked");
            let id = gui.at(LONG_ID);
            let badge = [text::badge_junction(), text::badge_hardlink()]
                .into_iter()
                .find_map(|badge| gui.all(badge).first().copied())
                .unwrap_or_else(|| panic!("no link badge:\n{}", gui.screen()));
            assert!(id.right() <= badge.left(), "{}", gui.screen());

            gui.send(Event::PointerMoved(id.center()));
            gui.shot("long_id_hover");
            assert_eq!(gui.all(LONG_ID).len(), 2, "{}", gui.screen());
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
