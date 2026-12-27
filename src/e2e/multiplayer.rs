//! Copying a mod list, and comparing one that was pasted.

use eframe::egui::Event;
use ndiv_mod_manager::text;

use super::gui::Gui;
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

#[test]
fn a_copied_list_matches_itself_and_a_changed_one_does_not() {
    journey(
        module_path!(),
        "a_copied_list_matches_itself_and_a_changed_one_does_not",
        |gui| {
            gui.tick("Alpha Base");
            gui.click(text::tab_multiplayer());
            gui.click(text::mp_copy());
            let mine = gui.copied.clone();
            assert!(mine.contains("alpha |"), "{mine:?}\n{}", gui.screen());

            paste(gui, &mine);
            assert!(gui.sees(&text::mp_differences(0)), "{}", gui.screen());

            paste(gui, &mine.replace("alpha |", "gone |"));
            assert!(gui.sees(&text::mp_differences(2)), "{}", gui.screen());
            assert!(gui.sees(text::mp_mismatch()));
            gui.click(text::mp_copy_actions());
            assert!(
                gui.copied.contains(text::mp_no_guarantee()),
                "{}",
                gui.copied
            );

            paste(gui, "hello");
            assert!(gui.sees_part(text::mp_not_a_list()), "{}", gui.screen());
        },
    );
}
