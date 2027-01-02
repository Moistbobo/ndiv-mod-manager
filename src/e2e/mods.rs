//! Ticking mods, profiles, launching, adding and deleting.

use std::io::Write;

use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::write;
use super::tour::speak;
use super::{journey, ntfs_journey};

#[test]
fn ticked_mods_are_linked_at_launch_and_unlinked_once_unticked() {
    journey(
        module_path!(),
        "ticked_mods_are_linked_at_launch_and_unlinked_once_unticked",
        |gui| {
            assert!(gui.sees("0.7.12"), "{}", gui.screen());
            assert!(gui.sees(&text::tab_mods(0, 4)), "{}", gui.screen());
            assert!(gui.linked_mods().is_empty());

            gui.tick("Bravo Addon");
            let on: Vec<&str> = gui
                .app
                .session
                .enabled()
                .iter()
                .map(String::as_str)
                .collect();
            assert_eq!(on, ["alpha", "bravo"], "a mod's needs are ticked with it");
            let said = text::also_ticked("Alpha Base");
            assert!(gui.sees_part(&said), "{}", gui.screen());
            gui.shot("also_ticked");
            gui.tick("Delta Patch");
            gui.tick("Echo Patch");
            assert_eq!(gui.app.game_conflicts().count(), 1);
            assert!(
                gui.linked_mods().is_empty(),
                "nothing is linked before Launch"
            );

            gui.launch();
            assert_eq!(
                gui.linked_mods(),
                ["alpha", "bravo", "delta", "echo"],
                "{}",
                gui.screen()
            );
            assert!(gui.sees_part(text::game_started()), "{}", gui.screen());
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            gui.shot("launched");
            // Only the list names a mod the manager linked.
            assert_eq!(gui.all("Alpha Base").len(), 1, "{}", gui.screen());
            for badge in [
                text::badge_junction(),
                text::badge_hardlink(),
                text::badge_copy(),
            ] {
                assert!(!gui.sees(badge), "{}", gui.screen());
            }
            for name in ["Alpha Base", "Bravo Addon", "Delta Patch", "Echo Patch"] {
                assert!(
                    !gui.sees_part(&text::build_deployed(name)),
                    "{}",
                    gui.screen()
                );
            }

            gui.restart();
            assert_eq!(gui.app.session.enabled().len(), 4, "the ticks are saved");
            gui.click(text::select_all());
            gui.click(text::disable());
            assert!(gui.app.session.enabled().is_empty());
            gui.launch();
            assert!(gui.linked_mods().is_empty(), "{}", gui.screen());
        },
    );
}

#[test]
fn a_mod_put_in_the_game_by_hand_is_listed_by_name() {
    journey(
        module_path!(),
        "a_mod_put_in_the_game_by_hand_is_listed_by_name",
        |gui| {
            assert!(!gui.sees(text::badge_added_in_game()), "{}", gui.screen());

            super::gui::write(
                &gui.dir.join("game/mods/by_hand/mod.json"),
                r#"{"id":"by_hand","name":"Golf Skins Remastered for Every Pilot, Night Operations Edition","version":"1.0"}"#,
            );
            gui.click(text::refresh());

            assert!(gui.sees_part("Golf Skins"), "{}", gui.screen());
            assert!(gui.sees(text::badge_added_in_game()), "{}", gui.screen());
            gui.shot("added_in_game");
        },
    );
}

#[test]
fn each_profile_keeps_its_own_ticks() {
    journey(module_path!(), "each_profile_keeps_its_own_ticks", |gui| {
        let first = gui
            .app
            .session
            .profiles
            .as_ref()
            .unwrap()
            .active()
            .to_owned();
        gui.tick("Alpha Base");
        gui.click(text::new());
        let name_box = gui.below(text::new_profile());
        gui.type_at(name_box, "Second");
        assert_eq!(
            gui.app.session.profiles.as_ref().unwrap().active(),
            "Second"
        );
        gui.tick("Alpha Base");
        assert!(gui.app.session.enabled().is_empty());

        gui.click("Second");
        gui.click(&first);
        assert_eq!(gui.app.session.enabled().len(), 1, "{}", gui.screen());

        gui.click(&first);
        gui.click_last("Second");
        gui.click(text::delete_more());
        gui.click_last(text::delete());
        assert_eq!(
            gui.app.session.profiles.as_ref().unwrap().names(),
            [first.as_str()]
        );
    });
}

#[test]
fn a_dropped_zip_is_added_and_a_right_click_deletes_it() {
    journey(
        module_path!(),
        "a_dropped_zip_is_added_and_a_right_click_deletes_it",
        |gui| {
            let zip = gui.dir.join("foxtrot.zip");
            let mut archive = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            archive
                .start_file("mod.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            archive
                .write_all(br#"{"id":"foxtrot","name":"Foxtrot Pack","version":"2.0"}"#)
                .unwrap();
            archive.finish().unwrap();

            gui.drop_file(&zip);
            assert!(gui.sees("Foxtrot Pack"), "{}", gui.screen());
            assert!(gui.sees(&text::tab_mods(0, 5)), "{}", gui.screen());

            gui.right_click("Foxtrot Pack");
            gui.click_topmost(text::delete_more());
            assert!(
                gui.sees(text::delete_permanent()),
                "it asks first:\n{}",
                gui.screen()
            );
            gui.click_last(text::delete());
            assert!(!gui.sees("Foxtrot Pack"), "{}", gui.screen());
            assert_eq!(
                super::gui::names(&gui.dir.join("store"), ""),
                ["alpha", "bravo", "delta", "echo"]
            );
        },
    );
}

#[test]
fn deleting_a_needed_mod_names_the_mods_that_will_stop_working() {
    journey(
        module_path!(),
        "deleting_a_needed_mod_names_the_mods_that_will_stop_working",
        |gui| {
            let warning = text::delete_breaks("Alpha Base", "Bravo Addon");

            gui.right_click("Alpha Base");
            gui.click_topmost(text::delete_more());
            assert!(gui.sees(&warning), "{}", gui.screen());
            gui.click(text::cancel());

            gui.right_click("Delta Patch");
            gui.click_topmost(text::delete_more());
            assert!(gui.sees(text::delete_permanent()), "{}", gui.screen());
            assert!(!gui.sees_part("will stop working"), "{}", gui.screen());
        },
    );
}

#[test]
fn launch_says_the_game_is_running() {
    journey(module_path!(), "launch_says_the_game_is_running", |gui| {
        gui.tick("Alpha Base");
        let game = gui.run_game();
        gui.click(text::refresh());
        assert!(gui.sees(text::launch_running()), "{}", gui.screen());
        assert!(!gui.sees(text::launch()), "{}", gui.screen());

        gui.click(text::launch_running());
        assert!(gui.linked_mods().is_empty());
        assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);

        drop(game);
        gui.click(text::refresh());
        assert!(gui.sees(text::launch()), "{}", gui.screen());
        assert!(!gui.sees(text::launch_running()), "{}", gui.screen());
    });
}

#[test]
fn a_tick_while_the_game_runs_says_when_it_applies() {
    journey(
        module_path!(),
        "a_tick_while_the_game_runs_says_when_it_applies",
        |gui| {
            gui.tick("Alpha Base");
            gui.launch();
            let game = gui.run_game();
            gui.click(text::refresh());
            let at_launch = text::running_apply_at_launch();
            assert!(!gui.sees(at_launch), "{}", gui.screen());

            gui.tick("Alpha Base");
            assert!(gui.sees(at_launch), "{}", gui.screen());
            assert_eq!(gui.linked_mods(), ["alpha"]);
            gui.tick("Alpha Base");
            assert!(!gui.sees(at_launch), "{}", gui.screen());
            gui.tick("Delta Patch");
            assert!(gui.sees(at_launch), "{}", gui.screen());

            // A rebuilt mod is linked, with every tick, as soon as the game closes.
            gui.app.waiting.insert("alpha".to_owned());
            gui.settle();
            assert!(gui.sees(text::running_apply_at_close()), "{}", gui.screen());
            assert!(!gui.sees(at_launch), "{}", gui.screen());
            gui.app.waiting.clear();

            drop(game);
            gui.click(text::refresh());
            assert!(!gui.sees(at_launch), "{}", gui.screen());
            gui.launch();
            assert_eq!(gui.linked_mods(), ["alpha", "delta"], "{}", gui.screen());
        },
    );
}

#[test]
fn the_tallest_add_dialog_fits_the_smallest_window() {
    ntfs_journey(
        module_path!(),
        "the_tallest_add_dialog_fits_the_smallest_window",
        |gui| {
            let dir = gui.dir.clone();
            let zip_of = |name: &str, files: &[(&str, &str)]| {
                let path = dir.join(name);
                let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
                for (file, body) in files {
                    zip.start_file(*file, zip::write::SimpleFileOptions::default())
                        .unwrap();
                    zip.write_all(body.as_bytes()).unwrap();
                }
                zip.finish().unwrap();
                path
            };
            let first = zip_of(
                "All_v1.0.zip",
                &[
                    ("override.cfg", "[autoload]\nBoot=\"*res://x/x.gd\"\n"),
                    ("x/x.gd", "extends Node\n"),
                ],
            );
            gui.drop_file(&first);
            gui.click(text::i_understand());
            gui.click(text::code_add());
            let started = std::time::Instant::now();
            while gui.app.code.rows.is_empty() {
                assert!(started.elapsed().as_secs() < 30, "{}", gui.screen());
                std::thread::sleep(std::time::Duration::from_millis(5));
                gui.settle();
            }

            // An update that replaces every part, found in a text file, in a long language.
            speak(gui, LanguageChoice::El, text::Lang::El);
            let parts = ["Mods", "Crash", "Terrain", "Game", "Net", "Pilots", "Xinba"];
            let lines: String = ["Boot"]
                .iter()
                .chain(&parts)
                .map(|name| format!("{name}=\"res://x/x.gd\"\n"))
                .collect();
            let second = zip_of(
                "All_v2.0.zip",
                &[("README.txt", &lines), ("x/x.gd", "extends Node\n")],
            );
            gui.drop_file(&second);
            let title = gui.at(&text::code_update_title("All", "2.0"));
            let warning = gui.at(&text::code_replaces_parts(&parts.join(", ")));
            let update = gui.at(text::code_update());
            let cancel = gui.at(text::cancel());
            // The frame around the dialog needs some room beyond its first and last words.
            assert!(title.top() > 15.0, "{title:?}");
            assert!(warning.bottom() < update.top(), "{warning:?}");
            assert!(update.bottom() < 505.0, "{update:?}");
            assert!(cancel.bottom() < 505.0, "{cancel:?}");
        },
    );
}

#[test]
fn a_list_longer_than_the_window_scrolls_to_mods_that_work() {
    journey(
        module_path!(),
        "a_list_longer_than_the_window_scrolls_to_mods_that_work",
        |gui| {
            for n in 0..200 {
                let id = format!("zulu{n:03}");
                write(
                    &gui.dir.join(format!("store/{id}/mod.json")),
                    format!(r#"{{"id":"{id}","name":"Zulu {n:03}","version":"1.0"}}"#),
                );
                write(
                    &gui.dir
                        .join(format!("store/{id}/data/equipment/guns/{id}.json")),
                    format!(r#"{{"name":"RIFLE {n:03}","stats":{{"rate":1}}}}"#),
                );
            }
            gui.restart();
            assert!(!gui.sees("Zulu 199"));
            let over_the_list = gui.at("Alpha Base").center();
            for _ in 0..4 {
                gui.scroll_down(over_the_list);
            }
            assert!(!gui.sees("Alpha Base"));
            gui.tick("Zulu 199");
            assert!(gui.app.session.enabled().contains("zulu199"));

            // The Mod Editor's list brings the mod's item into view.
            gui.right_click("Zulu 199");
            gui.click_topmost(text::edit());
            assert!(gui.sees("ZULU 199"), "{}", gui.screen());
            assert!(gui.sees("RIFLE 199"), "{}", gui.screen());
        },
    );
}
