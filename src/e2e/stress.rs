//! The window under strain: the smallest size, long names, many items, and work that takes a while.

use eframe::egui::{self, vec2};
use ndiv_mod_manager::text::{self, Lang};

use super::gui::{Gui, glb, write};
use super::journey;
use crate::Tab;

const SMALLEST: egui::Vec2 = vec2(1060.0, 520.0);

const LONG: &str = "Very Long Name That Goes On And On And Never Seems To Stop At All Anywhere";

/// Long names, versions and authors in every list.
fn crowd(gui: &mut Gui) {
    write(
        &gui.dir.join("store/long/mod.json"),
        format!(
            r#"{{"id":"long","name":"{LONG}","version":"12.345.6789-beta.final","author":"An Author With A Name Far Too Long For One Column"}}"#
        ),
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
