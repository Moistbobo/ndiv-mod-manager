//! The notice for a game on a drive without links.

use std::io::Write;

use ndiv_mod_manager::text;

use super::journey;
use super::tour::open_settings;

#[test]
fn the_compatibility_notice_is_closed_once_and_stays_in_the_settings() {
    journey(
        module_path!(),
        "the_compatibility_notice_is_closed_once_and_stays_in_the_settings",
        |gui| {
            assert_eq!(gui.sees(text::compat_mode()), gui.without_links());
            // On NTFS the drive is said to lack links.
            gui.app.compatibility_mode = true;
            gui.app.session.config.compat_notice_for = None;
            gui.settle();
            assert!(gui.sees(text::compat_mode_note()), "{}", gui.screen());
            gui.shot("compat-notice");

            gui.click(text::close());
            assert!(!gui.sees(text::compat_mode_note()), "{}", gui.screen());
            let config = &gui.app.session.config;
            assert_eq!(config.compat_notice_for, config.game_dir);

            // The banner stays, and brings the explanation back.
            gui.shot("compat-banner");
            gui.click(text::details());
            assert!(gui.sees(text::compat_mode_note()), "{}", gui.screen());
            gui.click(text::close());
            assert!(!gui.sees(text::compat_mode_note()), "{}", gui.screen());

            open_settings(gui);
            assert!(gui.sees(text::compat_mode_note()), "{}", gui.screen());
            gui.shot("compat-settings");
        },
    );
}

#[test]
fn a_mod_with_code_is_explained_and_not_added_without_links() {
    journey(
        module_path!(),
        "a_mod_with_code_is_explained_and_not_added_without_links",
        |gui| {
            if !gui.without_links() {
                return;
            }
            let zip = gui.dir.join("Radar_v1.0.zip");
            let mut out = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            for (name, body) in [
                (
                    "override.cfg",
                    "[autoload]\nRadar=\"*res://Radar/Radar.gd\"\n",
                ),
                ("Radar/Radar.gd", "extends Node\n"),
            ] {
                out.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                out.write_all(body.as_bytes()).unwrap();
            }
            out.finish().unwrap();

            gui.drop_file(&zip);
            assert!(gui.sees(text::compat_mode_note()), "{}", gui.screen());
            assert!(gui.app.code.ask.is_none() && gui.app.code.rows.is_empty());
        },
    );
}
