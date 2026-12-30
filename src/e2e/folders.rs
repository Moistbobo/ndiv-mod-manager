//! Sorting the mod list into folders.

use eframe::egui::Event;
use ndiv_mod_manager::text;

use super::journey;

#[test]
fn mods_are_sorted_into_folders_by_hand_and_by_type() {
    journey(
        module_path!(),
        "mods_are_sorted_into_folders_by_hand_and_by_type",
        |gui| {
            gui.click("Alpha Base");
            gui.right_click("Alpha Base");
            gui.click(text::move_to_folder());
            gui.click(text::new_folder_more());
            gui.send(Event::Text("Favourites".into()));
            gui.shot("new_folder");
            gui.click(text::create());
            // A folder that a move has just made is open.
            assert!(gui.sees("Favourites"), "{}", gui.screen());
            assert!(gui.sees("Alpha Base"), "{}", gui.screen());

            gui.click(text::auto_categorize());
            assert!(gui.sees(&text::categorize_q(3)), "{}", gui.screen());
            gui.shot("auto_categorize");
            gui.click(text::move_());
            let guns = text::folder_guns();
            assert!(gui.sees(guns), "{}", gui.screen());
            assert!(!gui.sees("Delta Patch"), "{}", gui.screen());
            gui.click(guns);
            assert!(gui.sees("Delta Patch"), "{}", gui.screen());
            gui.shot("folders");

            gui.restart();
            assert!(gui.sees("Favourites") && gui.sees(guns), "{}", gui.screen());
            let folders = gui.app.session.folders.as_ref().unwrap();
            assert_eq!(folders.of("alpha"), Some("Favourites"));
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
        },
    );
}
