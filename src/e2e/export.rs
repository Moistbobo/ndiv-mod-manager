//! Exporting all data. The native save dialog is not covered, so a journey starts the export with
//! the path the dialog would give.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui::vec2;
use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::{Gui, names, write};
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

#[test]
fn an_export_ends_with_its_size_and_place() {
    journey(
        module_path!(),
        "an_export_ends_with_its_size_and_place",
        |gui| {
            open_settings(gui);
            assert!(gui.sees(text::export_all()), "{}", gui.screen());
            gui.shot("export-settings");

            let dest = gui.dir.join("backups").join("ndiv-backup.zip");
            std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
            gui.app.start_export(dest.clone());
            wait_for(gui, |gui| gui.sees(text::export_finished()));

            assert!(dest.is_file());
            assert!(gui.sees(&dest.display().to_string()), "{}", gui.screen());
            assert!(gui.sees_part(" KB "), "{}", gui.screen());
            assert!(gui.sees(text::show_in_folder()), "{}", gui.screen());
            gui.shot("export-finished");
            gui.click(text::done());
            assert!(!gui.sees(text::export_finished()), "{}", gui.screen());
        },
    );
}

#[test]
fn the_finished_dialog_fits_the_smallest_window_in_german() {
    journey(
        module_path!(),
        "the_finished_dialog_fits_the_smallest_window_in_german",
        |gui| {
            write(&gui.dir.join("store/holiday.doc"), "not a mod");
            gui.size = vec2(1060.0, 520.0);
            let ctx = gui.ctx().clone();
            gui.app
                .act(crate::ui::Action::SetLanguage(LanguageChoice::De), &ctx);
            gui.settle();
            let dest = gui.dir.join("ndiv-backup.zip");
            gui.app.start_export(dest);
            wait_for(gui, |gui| gui.sees(text::export_finished()));

            assert!(gui.sees("mods/holiday.doc"), "{}", gui.screen());
            assert!(gui.sees(text::show_in_folder()), "{}", gui.screen());
            assert!(gui.sees(text::done()), "{}", gui.screen());
            gui.shot("export-finished-german-small");
        },
    );
}

#[test]
fn a_cancelled_export_leaves_no_file() {
    journey(module_path!(), "a_cancelled_export_leaves_no_file", |gui| {
        let song = gui.dir.join("user_dropbox/long.mp3");
        write(&song, "");
        std::fs::File::options()
            .write(true)
            .open(&song)
            .unwrap()
            .set_len(8 * 1024 * 1024)
            .unwrap();
        let out = gui.dir.join("backups");
        std::fs::create_dir(&out).unwrap();
        HOLD_MIDWAY.store(true, Ordering::Relaxed);
        gui.app.start_export(out.join("ndiv-backup.zip"));
        gui.settle();
        let copying = format!("{} ·", text::export_user_files());
        wait_for(gui, |gui| gui.sees_part(&copying));
        assert!(gui.sees(text::exporting()), "{}", gui.screen());
        gui.shot("export-progress");

        gui.click(text::cancel());
        wait_for(gui, |gui| !gui.sees(text::exporting()));

        assert!(gui.sees(text::export_cancelled()), "{}", gui.screen());
        assert_eq!(names(&out, ""), Vec::<String>::new());
    });
}
