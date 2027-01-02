//! The settings dialog.

use eframe::egui::{Pos2, vec2};
use ndiv_mod_manager::text;

use super::journey;
use super::tour::open_settings;

#[test]
fn settings_in_the_smallest_window() {
    journey(module_path!(), "settings_in_the_smallest_window", |gui| {
        gui.size = vec2(1060.0, 520.0);
        gui.settle();
        open_settings(gui);
        assert!(gui.sees(text::language()), "{}", gui.screen());
        assert!(gui.sees(text::done()), "{}", gui.screen());

        gui.click("English");
        for name in [
            "English",
            "简体中文",
            "繁體中文",
            "日本語",
            "한국어",
            "Español",
            "Русский",
            "Português (Brasil)",
            "Ελληνικά",
            "Deutsch",
            "Français",
            "Français (Canada)",
            "Polski",
            "Українська",
        ] {
            assert!(gui.sees(name), "{name}\n{}", gui.screen());
        }
        gui.click(text::settings());

        gui.scroll_down(Pos2::new(530.0, 260.0));
        let version = text::manager_version(env!("CARGO_PKG_VERSION"));
        assert!(gui.sees(&version), "{}", gui.screen());
        assert!(gui.sees(text::done()), "{}", gui.screen());
    });
}

#[test]
fn settings_follows_the_window_size() {
    journey(module_path!(), "settings_follows_the_window_size", |gui| {
        let version = text::manager_version(env!("CARGO_PKG_VERSION"));
        // The note about compatibility mode makes it taller.
        let tall = if gui.without_links() { 900.0 } else { 800.0 };
        gui.size = vec2(1280.0, tall);
        gui.settle();
        open_settings(gui);
        assert!(gui.sees(&version), "all of it fits:\n{}", gui.screen());
        gui.click(text::done());

        gui.size = vec2(1060.0, 520.0);
        gui.settle();
        open_settings(gui);
        assert!(gui.sees(text::settings()), "{}", gui.screen());
        assert!(gui.sees(text::language()), "{}", gui.screen());
    });
}
