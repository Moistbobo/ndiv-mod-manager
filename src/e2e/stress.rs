//! The window under strain: the smallest size, long names, many items, and work that takes a while.

use eframe::egui::{self, Event, Key, Modifiers, vec2};
use std::sync::atomic::Ordering;

use ndiv_mod_manager::config::AppPaths;
use ndiv_mod_manager::equipment::{self, Kind};
use ndiv_mod_manager::text::{self, Lang};

use super::gui::{Gui, glb, write};
use super::journey;
use crate::Tab;
use crate::busy::HOLD_BUSY;

const SMALLEST: egui::Vec2 = vec2(1060.0, 520.0);

const LONG: &str = "Very Long Name That Goes On And On And Never Seems To Stop At All Anywhere";

const VERSION: &str = "12.345.6789-beta.final";
const AUTHOR: &str = "An Author With A Name Far Too Long For One Column";

/// Long names, versions and authors in every list.
fn crowd(gui: &mut Gui) {
    write(
        &gui.dir.join("store/long/mod.json"),
        format!(r#"{{"id":"long","name":"{LONG}","version":"{VERSION}","author":"{AUTHOR}"}}"#),
    );
    write(
        &gui.dir.join("store/long/data/equipment/guns/long.json"),
        format!(r#"{{"name":"{LONG} RIFLE","stats":{{"rate":1}}}}"#),
    );
    write(
        &gui.dir.join(format!("custom_pilots/{LONG}/{LONG}.glb")),
        glb(),
    );
    write(
        &gui.dir.join(format!("user_dropbox/{LONG}.wav")),
        super::library::silence(),
    );
    write(
        &gui.dir.join(format!("user_dropbox/{LONG}.po")),
        "msgid \"\"\nmsgstr \"Language: el\\n\"\n",
    );
    gui.restart();
}

#[test]
fn nothing_covers_anything_at_the_smallest_size_in_any_language() {
    journey(
        module_path!(),
        "nothing_covers_anything_at_the_smallest_size_in_any_language",
        |gui| {
            crowd(gui);
            gui.size = SMALLEST;
            gui.tick("Delta Patch");
            gui.tick("Echo Patch");
            let mut found = Vec::new();
            for lang in Lang::ALL {
                gui.set_lang(lang);
                for tab in [
                    Tab::Mods,
                    Tab::Pilots,
                    Tab::UserFiles,
                    Tab::Multiplayer,
                    Tab::Editor,
                ] {
                    gui.app.tab = tab;
                    gui.settle();
                    gui.wait_for_mods();
                    gui.shot(&format!("overlap_{lang:?}_{tab:?}"));
                    found.extend(
                        gui.overlaps()
                            .into_iter()
                            .map(|pair| format!("{lang:?} {tab:?}: {pair}")),
                    );
                }
            }
            assert!(found.is_empty(), "{}", found.join("\n"));
            // A longer line takes the place of the game's version when there is no game.
            gui.app.session.config.game_dir = None;
            gui.app.session.config.compat_notice_for = None;
            gui.app.tab = Tab::Mods;
            for lang in Lang::ALL {
                gui.set_lang(lang);
                let found = gui.overlaps();
                assert!(found.is_empty(), "no game, {lang:?}: {}", found.join("\n"));
            }

            gui.size = vec2(1280.0, 800.0);
            gui.set_lang(Lang::En);
            gui.app.tab = Tab::UserFiles;
            gui.settle();
            gui.shot("m4_userfiles_en_1280");
            let label = gui.at("MUSIC").right();
            let hint = gui.all(text::hint_name())[1].left();
            assert!(hint - label >= 8.0, "{label} {hint}\n{}", gui.screen());
        },
    );
}

#[test]
fn the_translations_menu_fits_at_the_smallest_size_in_every_language() {
    journey(
        module_path!(),
        "the_translations_menu_fits_at_the_smallest_size_in_every_language",
        |gui| {
            gui.size = SMALLEST;
            gui.app.tab = Tab::UserFiles;
            // Text cut off by the edge of the window would touch it.
            let window = egui::Rect::from_min_size(egui::Pos2::ZERO, SMALLEST).shrink(2.0);
            for lang in Lang::ALL {
                gui.set_lang(lang);
                let menu = text::get_translations();
                gui.click(menu);
                gui.shot(&format!("translations_menu_{lang:?}"));
                let at = gui.at(menu);
                for filter in [
                    text::show_all(),
                    text::show_enabled(),
                    text::show_disabled(),
                ] {
                    let filter = gui.at(filter);
                    assert!(filter.right() < at.left(), "{lang:?}\n{}", gui.screen());
                    let apart = (filter.center().y - at.center().y).abs();
                    assert!(apart < 4.0, "{lang:?}\n{}", gui.screen());
                }
                assert!(at.right() < SMALLEST.x / 2.0, "{lang:?}\n{}", gui.screen());
                let item = |label, note| format!("{label}\n{note}");
                for shown in [
                    menu.to_owned(),
                    item(
                        text::download_translations(),
                        text::download_translations_note(),
                    ),
                    item(text::request_language(), text::request_language_note()),
                ] {
                    assert!(!gui.cut(&shown), "{lang:?} {shown}\n{}", gui.screen());
                    let at = gui.at(&shown);
                    assert!(window.contains_rect(at), "{lang:?} {shown} {at:?}");
                }
                press(gui, Key::Escape, Modifiers::NONE);
            }
        },
    );
}

#[test]
fn what_does_not_fit_ends_in_an_ellipsis_and_shows_in_full_on_hover() {
    journey(
        module_path!(),
        "what_does_not_fit_ends_in_an_ellipsis_and_shows_in_full_on_hover",
        |gui| {
            crowd(gui);
            gui.size = SMALLEST;
            gui.settle();
            for text in [LONG, VERSION, AUTHOR] {
                assert!(gui.cut(text), "{text}\n{}", gui.screen());
            }
            // Cut at its end, so it still starts in its own column.
            let version = gui.at(VERSION);
            assert!(version.left() >= gui.at(LONG).right(), "{}", gui.screen());
            assert!(gui.at(AUTHOR).right() <= gui.at(text::col_added()).left());
            let row = gui.at(LONG).center();
            gui.send(egui::Event::PointerMoved(row));
            assert!(
                gui.sees_part(&format!("{LONG}\n{AUTHOR}\n")),
                "{}",
                gui.screen()
            );

            for tab in [Tab::Pilots, Tab::UserFiles, Tab::Editor] {
                gui.app.tab = tab;
                gui.send(egui::Event::PointerGone);
                let name = if tab == Tab::Editor {
                    format!("{LONG} RIFLE")
                } else {
                    LONG.to_owned()
                };
                let file = if tab == Tab::UserFiles {
                    format!("{LONG}.wav")
                } else {
                    name
                };
                assert!(gui.cut(&file), "{tab:?} {file}\n{}", gui.screen());
                gui.send(egui::Event::PointerMoved(gui.at(&file).center()));
                assert_eq!(gui.all(&file).len(), 2, "{tab:?}\n{}", gui.screen());
                gui.shot(&format!("hover_{tab:?}"));
            }
            // The long version leaves the mod's name enough to be told apart.
            let header = gui.at(&LONG.to_uppercase());
            assert!(header.width() >= 90.0, "{header:?}");
        },
    );
}

/// 200 pilots and 604 mods of tiny files.
fn many(gui: &mut Gui) {
    for n in 0..200 {
        write(
            &gui.dir.join(format!("custom_pilots/P{n:03}/P{n:03}.glb")),
            glb(),
        );
    }
    for n in 0..600 {
        write(
            &gui.dir.join(format!("store/m{n:03}/mod.json")),
            format!(r#"{{"id":"m{n:03}","name":"Mod {n:03}","version":"1.0"}}"#),
        );
    }
    gui.restart();
}

#[test]
#[ignore = "prints how long the window stands still"]
fn longest_frame_under_bulk_work() {
    journey(module_path!(), "longest_frame_under_bulk_work", |gui| {
        many(gui);
        gui.click_starting("Custom Pilots");
        gui.click(text::select_all());
        gui.slowest = std::time::Duration::ZERO;
        let started = std::time::Instant::now();
        gui.click(text::enable());
        println!(
            "enable 200 pilots: longest frame {:?}, all {:?}",
            gui.slowest,
            started.elapsed()
        );
        gui.click_starting("Mods");
        gui.click(text::select_all());
        gui.click_last(text::enable());
        gui.slowest = std::time::Duration::ZERO;
        let started = std::time::Instant::now();
        gui.launch();
        println!(
            "launch 604 mods: longest frame {:?}, all {:?}",
            gui.slowest,
            started.elapsed()
        );
        assert_eq!(gui.linked_mods().len(), 604, "{:?}", gui.app.errors);
    });
}

#[test]
fn the_window_answers_and_says_what_it_is_doing_during_bulk_work() {
    journey(
        module_path!(),
        "the_window_answers_and_says_what_it_is_doing_during_bulk_work",
        |gui| {
            many(gui);
            gui.click_starting("Custom Pilots");
            gui.click(text::select_all());
            HOLD_BUSY.store(true, Ordering::Relaxed);
            gui.click(text::enable());
            // Frames keep coming while the work is held, and the count goes up.
            for _ in 0..2000 {
                if gui.sees(&text::copying_pilots(200, 200)) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                gui.settle();
            }
            assert!(
                gui.sees(&text::copying_pilots(200, 200)),
                "{}",
                gui.screen()
            );
            gui.shot("busy_pilots");
            // Nothing is done for a click meanwhile.
            gui.click_starting("Mods");
            assert_eq!(gui.app.tab, Tab::Pilots);
            HOLD_BUSY.store(false, Ordering::Relaxed);
            gui.click_starting("Custom Pilots");
            assert!(gui.app.busy.is_none(), "{}", gui.screen());
            let linked = super::gui::names(&gui.dir.join("game/custom_pilots"), "");
            assert_eq!(linked.len(), 200, "{:?}", gui.app.errors);

            gui.click_starting("Mods");
            gui.click(text::select_all());
            gui.click_last(text::enable());
            HOLD_BUSY.store(true, Ordering::Relaxed);
            gui.click(text::launch());
            assert!(gui.sees(text::copying_mods()), "{}", gui.screen());
            gui.shot("busy_launch");
            HOLD_BUSY.store(false, Ordering::Relaxed);
            gui.click_starting("Mods");
            assert!(gui.app.busy.is_none(), "{}", gui.screen());
            assert_eq!(gui.linked_mods().len(), 604, "{:?}", gui.app.errors);
        },
    );
}

#[test]
fn closing_over_unsaved_changes_asks_first() {
    journey(
        module_path!(),
        "closing_over_unsaved_changes_asks_first",
        |gui| {
            gui.request_close();
            assert!(!gui.kept_open && !gui.sees(text::close_unsaved_q()));

            gui.click(text::tab_editor());
            gui.click("ALPHA RIFLE");
            let label = gui.at(text::stat_damage());
            let value = gui
                .all("3.00")
                .into_iter()
                .find(|at| (at.center().y - label.center().y).abs() < 8.0)
                .unwrap();
            gui.type_at(value.center(), "7");
            assert!(gui.app.editor.has_unsaved(), "{}", gui.screen());

            gui.request_close();
            assert!(gui.kept_open, "{}", gui.screen());
            assert!(gui.sees(text::close_unsaved_q()), "{}", gui.screen());
            gui.shot("close_dialog");
            gui.click(text::cancel());
            assert!(!gui.closed && !gui.sees(text::close_unsaved_q()));
            assert!(gui.app.editor.has_unsaved());

            gui.request_close();
            gui.click(text::close_without_saving());
            assert!(gui.closed, "{}", gui.screen());
            // The window then asks to close again, and is let go.
            gui.request_close();
            assert!(!gui.kept_open);
        },
    );
}

#[test]
fn what_add_made_can_be_removed_again() {
    journey(
        module_path!(),
        "what_add_made_can_be_removed_again",
        |gui| {
            gui.click(text::tab_editor());
            // Alpha Base's header is the first. It has a whole gun of its own, which stays.
            gui.right_click("ALPHA RIFLE");
            assert!(!gui.sees(text::remove_from_mod()), "{}", gui.screen());
            gui.send(escape());

            gui.click(text::add_more());
            gui.click_topmost(text::add_research());
            let tree = gui.dir.join("store/alpha/data/research/alpha.json");
            assert!(tree.is_file(), "{:?}", gui.app.errors);
            // A second Add… still names the tree, greyed out.
            gui.click(text::add_more());
            assert!(gui.sees(text::add_research()), "{}", gui.screen());
            gui.shot("add_menu_with_tree");
            gui.send(escape());

            let patch = gui
                .dir
                .join("store/delta/patches/delta/data/equipment/guns/stock.json");
            for (row, file) in [("Alpha Base", &tree), ("STOCK RIFLE", &patch)] {
                let name = if row == "Alpha Base" {
                    gui.app
                        .editor
                        .selected
                        .as_ref()
                        .map(|i| gui.app.editor.item_name(i).to_owned())
                        .unwrap()
                } else {
                    row.to_owned()
                };
                gui.right_click(&name);
                gui.click_topmost(text::remove_from_mod());
                assert!(file.is_file(), "asked first");
                assert!(
                    gui.sees_part(".json"),
                    "the file is named\n{}",
                    gui.screen()
                );
                gui.shot("remove_confirm");
                gui.click_topmost(text::remove());
                assert!(!file.is_file(), "{:?} {}", gui.app.errors, gui.screen());
            }
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            assert!(gui.app.editor.selected.is_none());
        },
    );
}

fn escape() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_tree_that_an_item_unlocks_from_is_kept() {
    journey(
        module_path!(),
        "a_tree_that_an_item_unlocks_from_is_kept",
        |gui| {
            let tree = gui.dir.join("store/alpha/data/research/alpha.json");
            write(&tree, r#"{"nodes":[{"id":"alpha_node1"}]}"#);
            write(
                &gui.dir.join("store/alpha/data/equipment/guns/rifle.json"),
                r#"{"name":"ALPHA RIFLE","requires_tech":"alpha_node1","stats":{}}"#,
            );
            gui.restart();
            let m = gui.app.mods.iter().find(|m| m.manifest.id == "alpha");
            let m = m.unwrap().clone();
            let items = equipment::items(&m).unwrap();
            let item = items.iter().find(|i| i.kind == Kind::Research).unwrap();
            let locked = gui.app.session.lock().unwrap();
            assert_eq!(
                locked.remove_item(&m, item).unwrap_err().to_string(),
                text::tree_still_unlocks(1)
            );
            assert!(tree.is_file());
        },
    );
}

#[test]
fn an_empty_manager_says_what_is_so() {
    journey(module_path!(), "an_empty_manager_says_what_is_so", |gui| {
        gui.click_starting("Multiplayer");
        gui.wait_for_mods();
        assert!(gui.sees(text::mp_no_mods_on()), "{}", gui.screen());

        std::fs::remove_dir_all(gui.dir.join("store")).unwrap();
        gui.restart();
        gui.click_starting("Multiplayer");
        gui.wait_for_mods();
        assert!(gui.sees(text::mp_no_mods_on()), "{}", gui.screen());
        gui.click(text::tab_editor());
        assert!(gui.sees(text::no_items()), "{}", gui.screen());

        // There is nothing in the game to take out.
        super::tour::open_settings(gui);
        gui.click(text::delete_all_button());
        gui.click(text::remove());
        assert!(!gui.sees(text::delete_done_game()), "{}", gui.screen());
        gui.click(text::cancel());

        gui.app.session.config.game_dir = None;
        gui.settle();
        assert!(!gui.sees(text::watching()), "{}", gui.screen());
    });
}

#[test]
fn names_with_emoji_and_arabic_are_drawn() {
    journey(
        module_path!(),
        "names_with_emoji_and_arabic_are_drawn",
        |gui| {
            let name = "Wolf \u{1F43A} مرحبا بالعالم 123";
            write(
                &gui.dir.join("store/wolf/mod.json"),
                format!(r#"{{"id":"wolf","name":"{name}","version":"1.0"}}"#),
            );
            gui.restart();
            let font = egui::FontId::proportional(13.0);
            for letter in ['\u{1F43A}', 'م'] {
                let known = gui.ctx().fonts_mut(|f| f.has_glyph(&font, letter));
                assert!(known, "{letter}");
            }
            gui.shot("emoji_and_arabic");
        },
    );
}

fn press(gui: &mut Gui, key: Key, modifiers: Modifiers) {
    gui.send(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
}

/// The button that empties a filter is just left of the count of what is on.
fn clear_filter(gui: &mut Gui, count: &str) {
    let at = gui.at(count);
    gui.click_at(egui::pos2(at.left() - 33.0, at.center().y));
}

#[test]
fn keys_select_delete_and_find_on_the_mods_list() {
    journey(
        module_path!(),
        "keys_select_delete_and_find_on_the_mods_list",
        |gui| {
            press(gui, Key::Delete, Modifiers::NONE);
            assert!(!gui.sees(text::delete_permanent()), "{}", gui.screen());
            press(gui, Key::A, Modifiers::COMMAND);
            assert!(gui.sees(&text::selected(4)), "{}", gui.screen());
            press(gui, Key::Delete, Modifiers::NONE);
            assert!(
                gui.sees(text::delete_permanent()),
                "it asks first:\n{}",
                gui.screen()
            );
            // The list behind a dialog takes no keys.
            press(gui, Key::F, Modifiers::COMMAND);
            gui.send(Event::Text("zzz".into()));
            gui.click_topmost(text::cancel());
            assert!(gui.sees("Bravo Addon"), "{}", gui.screen());

            press(gui, Key::F, Modifiers::COMMAND);
            gui.send(Event::Text("alpha".into()));
            assert!(!gui.sees("Echo Patch"), "{}", gui.screen());
            // Delete edits the text while the field has the keys.
            press(gui, Key::Delete, Modifiers::NONE);
            assert!(!gui.sees(text::delete_permanent()), "{}", gui.screen());
            gui.shot("filter_with_clear_button");
            clear_filter(gui, "0/4");
            assert!(gui.sees("Echo Patch"), "{}", gui.screen());
        },
    );
}

#[test]
fn keys_act_on_the_user_files_panel_that_was_clicked_last() {
    journey(
        module_path!(),
        "keys_act_on_the_user_files_panel_that_was_clicked_last",
        |gui| {
            write(
                &gui.dir.join("user_dropbox/el.po"),
                "msgid \"\"\nmsgstr \"Language: el\\n\"\n",
            );
            for song in ["one.wav", "two.wav"] {
                write(
                    &gui.dir.join("user_dropbox").join(song),
                    super::library::silence(),
                );
            }
            gui.restart();
            gui.click_starting("User files");
            press(gui, Key::A, Modifiers::COMMAND);
            assert!(gui.sees(&text::selected(1)), "{}", gui.screen());
            assert!(!gui.sees(&text::selected(2)), "{}", gui.screen());

            gui.click(text::panel_music());
            // A small song does not read as nothing.
            assert!(gui.sees_part(" KB"), "{}", gui.screen());
            assert!(!gui.sees_part("0.0 MB"), "{}", gui.screen());
            press(gui, Key::A, Modifiers::COMMAND);
            assert!(gui.sees(&text::selected(2)), "{}", gui.screen());
            press(gui, Key::Delete, Modifiers::NONE);
            assert!(gui.sees(text::delete_permanent()), "{}", gui.screen());
            assert!(gui.sees_part("two.wav"), "{}", gui.screen());
        },
    );
}

#[test]
fn delete_removes_what_add_made_from_the_editor() {
    journey(
        module_path!(),
        "delete_removes_what_add_made_from_the_editor",
        |gui| {
            gui.click(text::tab_editor());
            gui.click("STOCK RIFLE");
            press(gui, Key::Delete, Modifiers::NONE);
            assert!(gui.sees(text::remove()), "{}", gui.screen());
            gui.click_topmost(text::cancel());
            press(gui, Key::F, Modifiers::COMMAND);
            gui.send(Event::Text("alpha".into()));
            assert!(!gui.sees("Delta Patch"), "{}", gui.screen());
        },
    );
}

/// Changes a number in the Mod Editor and leaves it unsaved.
fn leave_a_change_unsaved(gui: &mut Gui) {
    gui.click(text::tab_editor());
    gui.click("ALPHA RIFLE");
    let label = gui.at(text::stat_damage());
    let value = gui
        .all("3.00")
        .into_iter()
        .find(|at| (at.center().y - label.center().y).abs() < 8.0)
        .unwrap();
    gui.type_at(value.center(), "7");
    assert!(gui.app.editor.has_unsaved(), "{}", gui.screen());
}

#[test]
fn closing_a_minimized_window_over_unsaved_changes_asks_first() {
    journey(
        module_path!(),
        "closing_a_minimized_window_over_unsaved_changes_asks_first",
        |gui| {
            gui.minimized_pass(vec![egui::ViewportEvent::Close]);
            assert!(!gui.kept_open && !gui.restored, "nothing to ask about");

            leave_a_change_unsaved(gui);
            gui.minimized_pass(vec![egui::ViewportEvent::Close]);
            assert!(gui.kept_open && gui.restored);
            gui.settle();
            assert!(gui.sees(text::close_unsaved_q()), "{}", gui.screen());
            gui.click(text::cancel());
            assert!(!gui.closed && gui.app.editor.has_unsaved());

            // A window that is seen is not asked to come back.
            gui.request_close();
            assert!(gui.kept_open && !gui.restored);
        },
    );
}

#[test]
fn a_launch_finishes_while_the_window_is_minimized() {
    journey(
        module_path!(),
        "a_launch_finishes_while_the_window_is_minimized",
        |gui| {
            gui.tick("Alpha Base");
            HOLD_BUSY.store(true, Ordering::Relaxed);
            gui.click(text::launch());
            assert!(gui.app.busy.is_some(), "{}", gui.screen());

            gui.minimized_pass(vec![egui::ViewportEvent::Close]);
            assert!(gui.kept_open && gui.restored, "closed part way through");
            assert!(
                gui.ctx().has_requested_repaint(),
                "no further pass would come"
            );

            HOLD_BUSY.store(false, Ordering::Relaxed);
            let started = std::time::Instant::now();
            while gui.app.busy.is_some() {
                assert!(started.elapsed().as_secs() < 60, "it never finished");
                std::thread::sleep(std::time::Duration::from_millis(5));
                gui.minimized_pass(Vec::new());
            }
            assert_eq!(gui.linked_mods(), ["alpha"], "{:?}", gui.app.errors);
            gui.settle();
            assert!(gui.sees(text::game_started()), "{}", gui.screen());
        },
    );
}

#[test]
fn a_removed_item_leaves_the_list_when_its_backups_cannot_be_deleted() {
    journey(
        module_path!(),
        "a_removed_item_leaves_the_list_when_its_backups_cannot_be_deleted",
        |gui| {
            gui.click(text::tab_editor());
            // A folder where a backup file would be cannot be deleted as one.
            let backup = AppPaths::in_dir(&gui.dir)
                .edit_backups
                .join("delta/patches/delta/data/equipment/guns/stock.json.orig");
            std::fs::create_dir_all(&backup).unwrap();
            gui.click("STOCK RIFLE");
            press(gui, Key::Delete, Modifiers::NONE);
            gui.click_topmost(text::remove());
            let patch = gui
                .dir
                .join("store/delta/patches/delta/data/equipment/guns/stock.json");
            assert!(!patch.exists(), "{:?}", gui.app.errors);
            assert!(gui.app.editor.selected.is_none(), "{}", gui.screen());
            assert_eq!(gui.all("STOCK RIFLE").len(), 1, "{}", gui.screen());
        },
    );
}
