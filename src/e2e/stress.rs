//! The window under strain: the smallest size, long names, many items, and work that takes a while.

use eframe::egui::{self, vec2};
use ndiv_mod_manager::text::{self, Lang};

use super::gui::{Gui, glb, write};
use super::journey;
use crate::Tab;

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
                    if tab == Tab::Mods {
                        let heading = text::in_game_folder();
                        assert!(!gui.cut(heading), "{lang:?}: {heading}");
                    }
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
