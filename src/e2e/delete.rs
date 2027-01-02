//! Removing the manager from the game and deleting its data.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::time::Duration;

use eframe::egui::vec2;
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;
use super::tour::open_settings;
use crate::ui::Action;

/// Ticks a mod and launches, which links it.
fn link_a_mod(gui: &mut Gui) {
    gui.tick("Alpha Base");
    gui.launch();
    assert_eq!(gui.linked_mods(), ["alpha"]);
}

fn ask(gui: &mut Gui) {
    open_settings(gui);
    gui.click(text::delete_all_button());
}

fn choose_everything(gui: &mut Gui) {
    gui.click(text::delete_level_all());
    gui.settle();
}

fn type_the_word(gui: &mut Gui) {
    gui.type_at(gui.below(text::delete_type_confirm()), "DELETE");
}

fn act(gui: &mut Gui, action: Action) {
    let ctx = gui.ctx().clone();
    gui.app.act(action, &ctx);
    gui.settle();
}

#[test]
fn removing_from_the_game_keeps_the_library() {
    journey(
        module_path!(),
        "removing_from_the_game_keeps_the_library",
        |gui| {
            link_a_mod(gui);
            open_settings(gui);
            gui.shot("delete-settings");
            gui.click(text::delete_all_button());
            let counts = text::delete_counts(1, 0, 0, 0);
            assert!(gui.sees(&counts), "{}", gui.screen());
            assert!(!gui.sees(text::delete_type_confirm()), "{}", gui.screen());
            gui.shot("delete-level-1");

            gui.click(text::remove());

            assert!(gui.sees(text::delete_done_game()), "{}", gui.screen());
            assert!(gui.linked_mods().is_empty());
            assert!(gui.dir.join("store/alpha/mod.json").is_file());
            gui.click(text::done());
            gui.restart();
            assert!(gui.linked_mods().is_empty());
            assert!(gui.app.session.enabled().is_empty());
        },
    );
}

#[test]
fn overrides_are_taken_out_of_the_game_when_nothing_is_linked() {
    journey(
        module_path!(),
        "overrides_are_taken_out_of_the_game_when_nothing_is_linked",
        |gui| {
            let locked = gui.app.session.lock().unwrap();
            let file = locked.make_overrides_file().unwrap();
            write(&file, "[game]\nspeed=9\n");
            drop(locked);
            assert!(gui.app.sync_now());
            let cfg = gui.dir.join("game/override.cfg");
            assert!(std::fs::read_to_string(&cfg).unwrap().contains("speed=9"));

            ask(gui);
            gui.click_topmost(text::remove());
            assert!(gui.sees(text::delete_done_game()), "{}", gui.screen());
            assert!(!cfg.exists());
            assert!(file.is_file());
        },
    );
}

#[test]
fn deleting_everything_needs_the_word_and_writes_nothing_back() {
    journey(
        module_path!(),
        "deleting_everything_needs_the_word_and_writes_nothing_back",
        |gui| {
            link_a_mod(gui);
            ask(gui);
            choose_everything(gui);
            assert!(gui.sees(text::delete_cannot_undo()), "{}", gui.screen());
            gui.click(text::delete_everything());
            assert!(gui.dir.join("config.json").is_file());
            assert_eq!(gui.linked_mods(), ["alpha"]);

            type_the_word(gui);
            gui.click(text::delete_everything());

            assert!(gui.sees(text::delete_done_all()), "{}", gui.screen());
            gui.shot("delete-everything-done");
            std::thread::sleep(crate::WAIT_POLL + Duration::from_millis(200));
            gui.drop_file(&gui.dir.join("game/CHANGELOG.txt"));
            gui.settle();
            for gone in [
                "config.json",
                "profiles.json",
                "added.json",
                "deployed.json",
                "ndiv_mod_manager.lock",
                "store",
            ] {
                assert!(!gui.dir.join(gone).exists(), "{gone}");
            }
            assert!(gui.linked_mods().is_empty());
            assert!(!gui.closed);
            gui.click(text::close());
            assert!(gui.closed);
        },
    );
}

#[test]
fn a_chosen_folder_is_named_and_kept() {
    journey(module_path!(), "a_chosen_folder_is_named_and_kept", |gui| {
        let chosen = gui.dir.join("my-build");
        write(&chosen.join("keep.txt"), "keep");
        gui.app.set_mods_source(Some(chosen.clone()));
        gui.settle();
        ask(gui);
        choose_everything(gui);
        assert!(gui.sees(text::delete_kept_chosen()), "{}", gui.screen());
        assert!(gui.sees(&chosen.display().to_string()), "{}", gui.screen());
        gui.shot("delete-level-2-kept");

        type_the_word(gui);
        gui.click(text::delete_everything());

        assert!(gui.sees(&chosen.display().to_string()), "{}", gui.screen());
        assert!(chosen.join("keep.txt").is_file());
    });
}

#[test]
fn deleting_is_refused_while_the_game_runs() {
    journey(
        module_path!(),
        "deleting_is_refused_while_the_game_runs",
        |gui| {
            let _game = gui.run_game();
            ask(gui);
            assert!(gui.sees(text::delete_close_game()), "{}", gui.screen());
            assert!(!gui.sees(text::delete_level_game()), "{}", gui.screen());
        },
    );
}

#[test]
fn what_could_not_be_removed_is_named_and_can_be_tried_again() {
    journey(
        module_path!(),
        "what_could_not_be_removed_is_named_and_can_be_tried_again",
        |gui| {
            let held = OpenOptions::new()
                .read(true)
                .share_mode(0x3)
                .open(gui.dir.join("store/alpha/mod.json"))
                .unwrap();
            ask(gui);
            choose_everything(gui);
            type_the_word(gui);
            gui.click(text::delete_everything());

            assert!(gui.sees(text::delete_left_title()), "{}", gui.screen());
            let store = gui.dir.join("store").display().to_string();
            assert!(gui.sees(&store), "{}", gui.screen());
            assert!(gui.dir.join("config.json").is_file());
            gui.shot("delete-not-everything");

            drop(held);
            gui.click(text::try_again());

            assert!(gui.sees(text::delete_done_all()), "{}", gui.screen());
            assert!(!gui.dir.join("store").exists());
        },
    );
}

#[test]
fn both_levels_fit_the_smallest_window_in_german() {
    journey(
        module_path!(),
        "both_levels_fit_the_smallest_window_in_german",
        |gui| {
            gui.size = vec2(1060.0, 520.0);
            let chosen = gui.dir.join("my-build");
            gui.app.set_mods_source(Some(chosen));
            act(gui, Action::SetLanguage(LanguageChoice::De));
            act(gui, Action::AskDeleteAll);
            for shown in [text::delete_level_all(), text::remove(), text::cancel()] {
                assert!(gui.sees(shown), "{shown}\n{}", gui.screen());
            }
            gui.shot("delete-level-1-german-small");

            choose_everything(gui);
            for shown in [
                text::delete_cannot_undo(),
                text::delete_type_confirm(),
                text::delete_everything(),
                text::cancel(),
            ] {
                assert!(gui.sees(shown), "{shown}\n{}", gui.screen());
            }
            gui.shot("delete-level-2-german-small");
        },
    );
}
