//! The notice for a game on a drive without links.

use ndiv_mod_manager::text;

use super::journey;
use super::tour::open_settings;

#[test]
fn the_compatibility_notice_is_closed_once_and_stays_in_the_settings() {
    journey(
        module_path!(),
        "the_compatibility_notice_is_closed_once_and_stays_in_the_settings",
        |gui| {
            assert!(!gui.sees(text::compat_mode()), "{}", gui.screen());
            // The sandbox is on NTFS, so the drive is said to lack links.
            gui.app.compatibility_mode = true;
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
