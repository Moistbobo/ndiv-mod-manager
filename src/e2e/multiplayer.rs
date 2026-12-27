//! Copying a mod list, and comparing one that was pasted.

use eframe::egui::Event;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::journey;

fn paste(gui: &mut Gui, list: &str) {
    // Opening the box again empties it.
    if gui.sees(text::mp_stop()) {
        gui.click(text::mp_stop());
    }
    gui.click(text::mp_compare());
    gui.click(text::mp_paste_here());
    gui.send(Event::Paste(list.to_owned()));
}

/// The warnings about your own mods that a comparison leaves out.
fn own_warnings() -> [String; 3] {
    [
        text::mp_not_ticked("Alpha Base"),
        text::mp_not_ticked("Delta Patch"),
        text::mp_added_by_hand("Old tank pack"),
    ]
}

#[test]
fn a_copied_list_matches_itself_and_a_changed_one_does_not() {
    journey(
        module_path!(),
        "a_copied_list_matches_itself_and_a_changed_one_does_not",
        |gui| {
            write(
                &gui.dir.join("game/mods/byhand/mod.json"),
                r#"{"id":"byhand","name":"Old tank pack","version":"1"}"#,
            );
            gui.restart();
            gui.tick("Alpha Base");
            gui.tick("Delta Patch");
            gui.click(text::tab_multiplayer());
            gui.shot("multiplayer_own_137");
            for line in own_warnings() {
                assert!(gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
            gui.click(text::mp_copy());
            let mine = gui.copied.clone();
            assert!(mine.contains("alpha |"), "{mine:?}\n{}", gui.screen());

            paste(gui, &mine);
            assert!(gui.sees(&text::mp_differences(0)), "{}", gui.screen());
            assert!(gui.all("⚠").is_empty(), "{}", gui.screen());

            paste(gui, &mine.replace("alpha |", "gone |"));
            assert!(gui.sees(&text::mp_differences(2)), "{}", gui.screen());
            gui.shot("multiplayer_compare_137");
            for line in own_warnings() {
                assert!(!gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
            let badges = gui.all(text::mp_mismatch());
            let icons = gui.all("⚠");
            assert_eq!(badges.len(), 2, "{}", gui.screen());
            assert_eq!(icons.len(), badges.len(), "{}", gui.screen());
            assert!(gui.sees(text::mp_same()), "{}", gui.screen());
            for (icon, badge) in icons.iter().zip(&badges) {
                let apart = (icon.center().y - badge.center().y).abs();
                assert!(apart < 6.0, "{}", gui.screen());
            }
            gui.click(text::mp_copy_actions());
            assert!(
                gui.copied.contains(text::mp_no_guarantee()),
                "{}",
                gui.copied
            );

            paste(gui, "hello");
            assert!(gui.sees_part(text::mp_not_a_list()), "{}", gui.screen());
            for line in own_warnings() {
                assert!(gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
        },
    );
}
