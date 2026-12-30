//! A picture of each screen, for a person to look over. It asserts little: it is for judging how
//! the window reads, not whether it works. Skipped by default.
//!
//! `$env:NDIV_SHOTS = "C:\path\for\pictures"; cargo test e2e::tour -- --ignored`
//!
//! `NDIV_SHOTS_CONTENT` can name a folder of real mods, pilots and user files to fill it with.

use eframe::egui::{Pos2, vec2};
use ndiv_mod_manager::config::{LanguageChoice, ThemeChoice};
use ndiv_mod_manager::text;

use super::gui::{Gui, glb, write};
use super::{journey, xinba};

const WINDOW: eframe::egui::Vec2 = vec2(1280.0, 800.0);
const SMALLEST: eframe::egui::Vec2 = vec2(1060.0, 520.0);

fn tour(name: &str, body: impl FnOnce(&mut Gui)) {
    journey(module_path!(), name, |gui| {
        gui.size = WINDOW;
        gui.settle();
        body(gui);
    });
}

pub(super) fn open_settings(gui: &mut Gui) {
    let gear = gui.at(text::refresh()).left_center() - vec2(28.0, 0.0);
    gui.click_at(gear);
}

fn escape() -> eframe::egui::Event {
    eframe::egui::Event::Key {
        key: eframe::egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: eframe::egui::Modifiers::NONE,
    }
}

fn drop_new(gui: &mut Gui, name: &str, bytes: &[u8]) {
    let path = gui.dir.join("downloads").join(name);
    write(&path, bytes);
    gui.drop_file(&path);
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn first_start() {
    tour("first_start", |gui| {
        gui.app.session.config.game_dir = None;
        gui.app.session.lock().unwrap().save_config().unwrap();
        gui.restart();
        gui.shot("01_no_game_folder");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn nothing_installed() {
    tour("nothing_installed", |gui| {
        std::fs::remove_dir_all(gui.dir.join("store")).unwrap();
        gui.restart();
        gui.shot("03_empty_mods");
        for tab in ["Custom Pilots", "User files", "Multiplayer", "Mod Editor"] {
            gui.click_starting(tab);
            gui.shot(&format!("04_empty_{}", tab.replace(' ', "_")));
        }
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn playing_with_mods() {
    tour("playing_with_mods", |gui| {
        gui.shot("10_mods");
        gui.tick("Bravo Addon");
        gui.shot("11_ticked_a_mod_that_needs_another");
        gui.tick("Delta Patch");
        gui.tick("Echo Patch");
        gui.shot("12_conflict");
        gui.click("Alpha Base");
        gui.shot("13_row_selected");
        gui.right_click("Alpha Base");
        gui.shot("14_row_menu");
        gui.click_topmost(text::delete_more());
        gui.shot("15_after_delete_menu");
        if gui.sees(text::cancel()) {
            gui.click_topmost(text::cancel());
        }
        gui.click(text::launch());
        gui.shot("16_just_after_launch");
        let _game = gui.run_game();
        std::thread::sleep(std::time::Duration::from_secs(3));
        gui.settle();
        gui.shot("17_game_running");
        gui.tick("Delta Patch");
        gui.shot("18_tick_while_running");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn adding_things() {
    tour("adding_things", |gui| {
        drop_new(gui, "notes.txt", b"not a mod");
        gui.shot("20_dropped_a_text_file");
        drop_new(gui, "broken.zip", b"not a zip");
        gui.shot("21_dropped_a_broken_zip");
        drop_new(gui, "Alva.glb", b"not a model");
        gui.shot("22_dropped_a_broken_model");
        gui.click_starting("Custom Pilots");
        gui.shot("23_pilots_after_drop");
        if gui.sees("Alva") {
            gui.click("Alva");
            gui.shot("24_broken_pilot_selected");
        }
        gui.click_starting("Mods");
        gui.click(text::new());
        gui.shot("25_new_profile");
        gui.click(text::cancel());
        open_settings(gui);
        gui.shot("26_settings");
        gui.scroll_down(Pos2::new(640.0, 400.0));
        gui.shot("27_settings_end");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn editing() {
    tour("editing", |gui| {
        gui.click_starting("Mod Editor");
        gui.shot("30_editor");
        gui.click("ALPHA RIFLE");
        gui.shot("31_gun_open");
        let dmg = gui.at(text::stat_damage());
        let number = gui.all("3.00");
        if let Some(number) = number
            .iter()
            .find(|n| (n.center().y - dmg.center().y).abs() < 20.0)
        {
            gui.type_at(number.center(), "900000");
            gui.shot("32_changed_and_unsaved");
        }
        gui.click_starting("Mods");
        gui.shot("33_left_with_unsaved_changes");
        gui.click_starting("Mod Editor");
        gui.click(text::new_mod_more());
        gui.shot("34_new_mod");
        gui.click(text::cancel());
        gui.click(text::add_more());
        gui.shot("35_add_menu");
        gui.click_topmost(text::add_guns());
        gui.shot("36_choose_a_gun");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn research() {
    tour("research", |gui| {
        gui.click_starting("Mod Editor");
        gui.click(text::add_more());
        gui.click_topmost(text::add_research());
        gui.shot("37_research_tree");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn multiplayer() {
    tour("multiplayer", |gui| {
        gui.tick("Alpha Base");
        gui.tick("Delta Patch");
        gui.click(text::launch());
        gui.click_starting("Multiplayer");
        gui.wait_for_mods();
        gui.shot("40_multiplayer");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn scripts() {
    tour("scripts", |gui| {
        let cfg = gui.dir.join("game/override.cfg");
        write(&gui.dir.join("game/extra.gd"), "extends Node\n");
        write(&cfg, "[autoload]\nExtraCode=\"*res://extra.gd\"\n");
        gui.restart();
        gui.shot("45_script_on");
        gui.click("ExtraCode");
        gui.shot("46_script_off");
        gui.click("ExtraCode");
        gui.shot("47_turn_on_question");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn light_and_small() {
    tour("light_and_small", |gui| {
        gui.app.session.config.theme = ThemeChoice::Light;
        gui.app.session.lock().unwrap().save_config().unwrap();
        gui.restart();
        gui.tick("Bravo Addon");
        gui.shot("50_light_mods");
        gui.click_starting("Mod Editor");
        gui.click("ALPHA RIFLE");
        gui.shot("51_light_editor");
        gui.size = SMALLEST;
        gui.settle();
        gui.shot("52_small_editor");
        gui.click_starting("Multiplayer");
        gui.wait_for_mods();
        gui.shot("53_small_multiplayer");
        gui.click_starting("Mods");
        gui.shot("54_small_mods");
        open_settings(gui);
        gui.shot("55_small_settings");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn built_in() {
    tour("built_in", |gui| {
        xinba::game_is(gui, "0.8.0");
        xinba::add_research(gui);
        gui.shot("70_library_on");
        gui.click(xinba::NAME);
        gui.shot("71_library_off_pack_on");
        gui.click(xinba::NAME);
        xinba::put_by_hand(gui, "");
        gui.shot("72_by_hand");
        xinba::put_by_hand(gui, "\u{feff}");
        gui.shot("73_by_hand_unswitchable");

        xinba::put_by_hand(gui, "");
        gui.app.session.config.theme = ThemeChoice::Light;
        gui.app.session.lock().unwrap().save_config().unwrap();
        gui.restart();
        gui.size = SMALLEST;
        gui.settle();
        gui.shot("74_light_smallest");

        speak(gui, LanguageChoice::De, text::Lang::De);
        gui.shot("75_de_smallest");
        speak(gui, LanguageChoice::Ru, text::Lang::Ru);
        gui.shot("76_ru_smallest");

        gui.size = WINDOW;
        speak(gui, LanguageChoice::En, text::Lang::En);
        gui.size = WINDOW;
        xinba::game_is(gui, "0.7.13");
        gui.shot("77_game_0_7_13");
    });
}

/// Restarts in `language`, in the smallest window there is.
pub(super) fn speak(gui: &mut Gui, language: LanguageChoice, lang: text::Lang) {
    gui.app.session.config.language = language;
    gui.app.session.lock().unwrap().save_config().unwrap();
    gui.restart();
    crate::ui::fonts::install(gui.ctx(), lang);
    gui.size = SMALLEST;
    gui.settle();
}

fn in_language(gui: &mut Gui, language: LanguageChoice, lang: text::Lang, code: &str) {
    speak(gui, language, lang);
    gui.tick("Bravo Addon");
    gui.shot(&format!("60_{code}_mods"));
    gui.click_starting(text::tab_editor());
    gui.click("ALPHA RIFLE");
    gui.shot(&format!("61_{code}_editor"));
    if gui.sees("…") {
        gui.click("…");
        gui.shot(&format!("61_{code}_editor_menu"));
        gui.send(escape());
    }
    gui.click_starting(text::tab_multiplayer());
    gui.wait_for_mods();
    gui.shot(&format!("62_{code}_multiplayer"));
    open_settings(gui);
    gui.shot(&format!("63_{code}_settings"));
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn japanese() {
    tour("japanese", |gui| {
        in_language(gui, LanguageChoice::Ja, text::Lang::Ja, "ja");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn chinese() {
    tour("chinese", |gui| {
        in_language(gui, LanguageChoice::ZhHans, text::Lang::ZhHans, "zh");
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn real_content() {
    tour("real_content", |gui| {
        let Some(content) = std::env::var_os("NDIV_SHOTS_CONTENT") else {
            return;
        };
        let mut files: Vec<_> = std::fs::read_dir(content)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for file in &files {
            gui.drop_file(file);
        }
        gui.shot("70_after_dropping_many");
        gui.click(text::select_all());
        gui.click(text::enable());
        gui.shot("71_all_enabled");
        gui.click(text::launch());
        gui.shot("72_launched");
        gui.click_starting("Custom Pilots");
        gui.shot("73_pilots");
        for name in pilot_names(&files) {
            if gui.sees(&name) {
                gui.click(&name);
                std::thread::sleep(std::time::Duration::from_secs(2));
                gui.settle();
                gui.shot("74_pilot_selected");
                break;
            }
        }
        gui.click_starting("User files");
        gui.shot("75_user_files");
        gui.click_starting("Mod Editor");
        gui.shot("76_editor");
        gui.click_starting("Mods");
        gui.size = SMALLEST;
        gui.settle();
        gui.shot("77_small_full_list");
    });
}

fn pilot_names(files: &[std::path::PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter(|f| f.extension().is_some_and(|e| e == "glb"))
        .filter_map(|f| Some(f.file_stem()?.to_str()?.to_owned()))
        .collect()
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn deleting_and_details() {
    tour("deleting_and_details", |gui| {
        drop_new(gui, "Alva.glb", &glb());
        drop_new(gui, "fr.po", b"po");
        gui.click_starting("Mods");
        gui.tick("Delta Patch");
        gui.tick("Echo Patch");
        if gui.sees(text::conflicts_details()) {
            gui.click(text::conflicts_details());
            gui.shot("80_conflict_details");
            gui.send(escape());
        }
        gui.right_click("Alpha Base");
        gui.click_topmost(text::delete_more());
        gui.shot("81_delete_a_needed_mod");
        gui.click_topmost(text::cancel());
        gui.click_starting("Custom Pilots");
        gui.right_click("Alva");
        gui.shot("82_pilot_menu");
        gui.click_topmost(text::delete_more());
        gui.shot("83_delete_a_pilot");
        gui.click_topmost(text::cancel());
        gui.click_starting("User files");
        gui.right_click("fr.po");
        gui.click_topmost(text::delete_more());
        gui.shot("84_delete_a_translation");
        gui.click_topmost(text::cancel());
        gui.click_starting("Mods");
        gui.click(text::new());
        let at = gui.below(text::new_profile());
        gui.type_at(at, "Second");
        gui.shot("85_new_profile_made");
        if gui.sees(text::delete_more()) {
            gui.click(text::delete_more());
            gui.shot("86_delete_a_profile");
        }
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn every_other_language() {
    tour("every_other_language", |gui| {
        for (language, lang, code) in [
            (LanguageChoice::ZhHant, text::Lang::ZhHant, "zht"),
            (LanguageChoice::Ko, text::Lang::Ko, "ko"),
            (LanguageChoice::Es, text::Lang::Es, "es"),
            (LanguageChoice::Ru, text::Lang::Ru, "ru"),
            (LanguageChoice::PtBr, text::Lang::PtBr, "ptbr"),
            (LanguageChoice::El, text::Lang::El, "el"),
            (LanguageChoice::De, text::Lang::De, "de"),
            (LanguageChoice::Fr, text::Lang::Fr, "fr"),
            (LanguageChoice::FrCa, text::Lang::FrCa, "frca"),
            (LanguageChoice::Pl, text::Lang::Pl, "pl"),
            (LanguageChoice::Uk, text::Lang::Uk, "uk"),
        ] {
            in_language(gui, language, lang, code);
        }
    });
}
