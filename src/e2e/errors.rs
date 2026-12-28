//! What the window says when a file cannot be added, and where it says it.

use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;
use super::tour::open_settings;

fn drop_new(gui: &mut Gui, name: &str, bytes: &[u8]) {
    let path = gui.dir.join("downloads").join(name);
    write(&path, bytes);
    gui.drop_file(&path);
}

/// Whether the window says `name` was not added.
fn sees_refusal(gui: &Gui, name: &str) -> bool {
    gui.sees_part(&text::not_added(name, ""))
}

#[test]
fn a_refused_file_is_named_without_its_path() {
    journey(
        module_path!(),
        "a_refused_file_is_named_without_its_path",
        |gui| {
            drop_new(gui, "notes.txt", b"not a mod");
            drop_new(gui, "broken.zip", b"not a zip");
            let why = text::add_not_a_mod(text::expected_zip());
            assert!(
                gui.sees(&text::not_added("notes.txt", &why)),
                "{}",
                gui.screen()
            );
            let damaged = text::not_added("broken.zip", text::add_zip_damaged());
            assert!(gui.sees(&damaged), "{}", gui.screen());
            assert!(!gui.sees_part("downloads"), "{}", gui.screen());
            assert!(!gui.sees_part("EOCD"), "{}", gui.screen());
        },
    );
}

#[test]
fn an_error_stays_on_its_tab_until_dismissed() {
    journey(
        module_path!(),
        "an_error_stays_on_its_tab_until_dismissed",
        |gui| {
            drop_new(gui, "broken.zip", b"not a zip");
            assert!(sees_refusal(gui, "broken.zip"), "{}", gui.screen());

            gui.click_starting("Custom Pilots");
            assert!(!sees_refusal(gui, "broken.zip"), "{}", gui.screen());
            drop_new(gui, "Alva.glb", b"not a model");
            assert!(gui.sees_part("Alva.glb"), "{}", gui.screen());

            gui.click_starting("Mods");
            assert!(sees_refusal(gui, "broken.zip"), "{}", gui.screen());
            assert!(!gui.sees_part("Alva.glb"), "{}", gui.screen());

            open_settings(gui);
            assert!(!sees_refusal(gui, "broken.zip"), "{}", gui.screen());
            gui.click(text::done());

            gui.click(text::dismiss());
            assert!(!sees_refusal(gui, "broken.zip"), "{}", gui.screen());
            gui.click_starting("Custom Pilots");
            assert!(gui.sees_part("Alva.glb"), "{}", gui.screen());
        },
    );
}

#[test]
fn a_mixed_drop_shows_the_tab_that_has_the_error() {
    journey(
        module_path!(),
        "a_mixed_drop_shows_the_tab_that_has_the_error",
        |gui| {
            let broken = gui.dir.join("downloads/broken.zip");
            write(&broken, "not a zip");
            let model = gui.dir.join("downloads/Alva.glb");
            write(&model, super::gui::glb());

            gui.drop_files(&[&broken, &model]);

            assert!(sees_refusal(gui, "broken.zip"), "{}", gui.screen());
        },
    );
}
