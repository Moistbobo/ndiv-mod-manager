//! Importing an export. The native open dialog is not covered, so a journey opens the file the
//! dialog would give.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui::vec2;
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::{Gui, glb, names, write};
use super::journey;
use super::tour::open_settings;
use crate::ui::HOLD_MIDWAY;

#[track_caller]
fn wait_for(gui: &mut Gui, done: impl Fn(&Gui) -> bool) {
    let started = Instant::now();
    while !done(gui) {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "{}",
            gui.screen()
        );
        std::thread::sleep(Duration::from_millis(10));
        gui.settle();
    }
    // A dialog that has just changed is laid out at its old size for one frame.
    gui.settle();
}

/// An export of the sandbox with a mod ticked and a pilot and a translation switched on.
fn exported(gui: &mut Gui) -> PathBuf {
    write(&gui.dir.join("custom_pilots/Ace/Ace.glb"), glb());
    write(&gui.dir.join("user_dropbox/el.po"), "po");
    gui.restart();
    gui.tick("Alpha Base");
    switch(gui, true);
    let dest = gui.dir.join("ndiv-backup.zip");
    gui.app.start_export(dest.clone());
    wait_for(gui, |gui| gui.sees(text::export_finished()));
    gui.click(text::done());
    dest
}

fn switch(gui: &mut Gui, on: bool) {
    let session = gui.app.session.lock().unwrap();
    session.pilots().unwrap().set("Ace", on).unwrap();
    session.dropbox().unwrap().set("el.po", on).unwrap();
}

/// Leaves the manager as a new install with the same game folder.
fn empty(gui: &mut Gui) {
    gui.click(text::refresh());
    gui.tick("Alpha Base");
    gui.app.session.lock().unwrap().sync(&[]).unwrap();
    switch(gui, false);
    for folder in ["store", "custom_pilots", "user_dropbox"] {
        std::fs::remove_dir_all(gui.dir.join(folder)).unwrap();
    }
    for file in ["profiles.json", "added.json"] {
        std::fs::remove_file(gui.dir.join(file)).unwrap();
    }
    gui.restart();
}

fn open(gui: &mut Gui, zip: &Path) {
    gui.app.open_import(zip);
    gui.settle();
    gui.settle();
}

fn run(gui: &mut Gui) {
    gui.click(text::import_button());
    wait_for(gui, |gui| gui.sees(text::import_finished()));
}

#[test]
fn an_import_into_an_empty_manager_brings_the_library_back() {
    journey(
        module_path!(),
        "an_import_into_an_empty_manager_brings_the_library_back",
        |gui| {
            let zip = exported(gui);
            empty(gui);
            assert_eq!(gui.linked_mods(), Vec::<String>::new());
            open_settings(gui);
            assert!(gui.sees(text::import_data()), "{}", gui.screen());
            assert!(gui.sees(text::your_data_note()), "{}", gui.screen());
            gui.shot("import-settings");

            open(gui, &zip);
            assert!(gui.sees(text::import_adds()), "{}", gui.screen());
            assert!(gui.sees_part("ndiv-backup.zip · "), "{}", gui.screen());
            gui.shot("import-summary");
            run(gui);
            gui.shot("import-finished");
            assert!(!gui.sees(text::import_skipped()), "{}", gui.screen());
            gui.click(text::done());

            assert!(gui.sees("Alpha Base"), "{}", gui.screen());
            assert_eq!(gui.linked_mods(), ["alpha"]);
            assert!(gui.dir.join("game/custom_pilots/Ace/Ace.glb").is_file());
            assert!(gui.dir.join("game/user-dropbox/el.po").is_file());
        },
    );
}

#[test]
fn deleting_everything_after_an_import_takes_what_the_import_made() {
    journey(
        module_path!(),
        "deleting_everything_after_an_import_takes_what_the_import_made",
        |gui| {
            let zip = exported(gui);
            empty(gui);
            open(gui, &zip);
            run(gui);
            gui.click(text::done());

            open_settings(gui);
            gui.click(text::delete_all_button());
            gui.click(text::delete_level_all());
            gui.settle();
            gui.type_at(gui.below(text::delete_type_confirm()), "DELETE");
            gui.click(text::delete_everything());

            assert!(gui.sees(text::delete_done_all()), "{}", gui.screen());
            for gone in ["store", "custom_pilots", "user_dropbox", "pilots_made.txt"] {
                assert!(!gui.dir.join(gone).exists(), "{gone}");
            }
            assert!(!gui.dir.join("game/custom_pilots/Ace").exists());
        },
    );
}

#[test]
fn an_import_into_a_new_profile_leaves_the_old_one_as_it_was() {
    journey(
        module_path!(),
        "an_import_into_a_new_profile_leaves_the_old_one_as_it_was",
        |gui| {
            let zip = exported(gui);
            gui.tick("Alpha Base");
            gui.tick("Delta Patch");

            open(gui, &zip);
            gui.click(text::import_into_profile());
            gui.settle();
            assert!(gui.sees(text::import_profile_default()), "{}", gui.screen());
            gui.shot("import-summary-new-profile");
            run(gui);
            gui.click(text::done());

            let profiles = gui.app.session.profiles.clone().unwrap();
            assert_eq!(profiles.active(), text::import_profile_default());
            assert!(gui.sees(profiles.active()), "{}", gui.screen());
            assert_eq!(profiles.enabled().iter().collect::<Vec<_>>(), ["alpha"]);
            let old: Vec<_> = profiles.ticks("Default").unwrap().iter().collect();
            assert_eq!(old, ["delta"]);
            assert_eq!(gui.linked_mods(), ["alpha"]);
        },
    );
}

#[test]
fn what_is_skipped_is_listed_and_the_result_fits_the_smallest_window_in_german() {
    journey(
        module_path!(),
        "what_is_skipped_is_listed_and_the_result_fits_the_smallest_window_in_german",
        |gui| {
            let zip = exported(gui);
            gui.size = vec2(1060.0, 520.0);
            let ctx = gui.ctx().clone();
            gui.app
                .act(crate::ui::Action::SetLanguage(LanguageChoice::De), &ctx);
            gui.settle();

            open(gui, &zip);
            gui.shot("import-summary-german-small");
            run(gui);

            // The title says how many there are, shown or not.
            let title = text::import_skipped().trim_end_matches(':');
            let counted = format!("{title} (");
            assert!(gui.sees_part(&counted), "{}", gui.screen());
            assert!(gui.sees_part(": Alpha Base 1.0"), "{}", gui.screen());
            assert!(gui.sees(text::done()), "{}", gui.screen());
            gui.shot("import-finished-skips-german-small");
        },
    );
}

#[test]
fn a_damaged_file_and_a_running_game_are_refused_in_the_banner() {
    journey(
        module_path!(),
        "a_damaged_file_and_a_running_game_are_refused_in_the_banner",
        |gui| {
            let zip = exported(gui);
            let damaged = gui.dir.join("backup.zip");
            write(&damaged, "not a zip");
            open(gui, &damaged);
            let refused = text::import_refused(&text::import_damaged("backup.zip"));
            assert!(gui.sees(&refused), "{}", gui.screen());
            gui.shot("import-refused");

            let before = names(&gui.dir.join("store"), "");
            let game = gui.run_game();
            open(gui, &zip);
            gui.click(text::import_button());
            let refused = text::import_refused(text::import_running());
            wait_for(gui, |gui| gui.sees(&refused));
            drop(game);
            assert_eq!(names(&gui.dir.join("store"), ""), before);
            gui.shot("import-refused-game-running");
        },
    );
}

#[test]
fn a_cancelled_import_changes_nothing() {
    journey(
        module_path!(),
        "a_cancelled_import_changes_nothing",
        |gui| {
            let song = gui.dir.join("user_dropbox/long.mp3");
            write(&song, "");
            std::fs::File::options()
                .write(true)
                .open(&song)
                .unwrap()
                .set_len(8 * 1024 * 1024)
                .unwrap();
            let zip = exported(gui);
            std::fs::remove_file(&song).unwrap();

            open(gui, &zip);
            HOLD_MIDWAY.store(true, Ordering::Relaxed);
            gui.click(text::import_button());
            let copying = format!("{} ·", text::export_user_files());
            wait_for(gui, |gui| gui.sees_part(&copying));
            assert!(gui.sees(text::importing()), "{}", gui.screen());
            gui.shot("import-progress");
            gui.click(text::cancel());
            wait_for(gui, |gui| !gui.sees(text::importing()));

            assert!(gui.sees(text::import_cancelled()), "{}", gui.screen());
            assert!(!song.exists());
            assert_eq!(names(&gui.dir.join("user_dropbox"), ""), ["el.po"]);
        },
    );
}
