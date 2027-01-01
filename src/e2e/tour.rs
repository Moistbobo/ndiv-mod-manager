//! A picture of each screen, for a person to look over. It asserts little: it is for judging how
//! the window reads, not whether it works. Skipped by default.
//!
//! `$env:NDIV_SHOTS = "C:\path\for\pictures"; cargo test e2e::tour -- --ignored`
//!
//! `NDIV_SHOTS_CONTENT` can name a folder of real mods, pilots and user files to fill it with.

use eframe::egui::{Event, Key, Modifiers, Pos2, vec2};
use ndiv_mod_manager::config::{LanguageChoice, ThemeChoice};
use ndiv_mod_manager::text;
use serde_json::json;

use super::gui::{Gui, glb, write};
use super::{journey, ntfs_journey, xinba};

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

fn escape() -> Event {
    key(Key::Escape)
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

/// A `.glb` of boxes, each with a name, a middle and half its size.
fn boxes(list: &[(&str, [f32; 3], [f32; 3])]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    for corner in 0..8 {
        for axis in 0..3 {
            let side = if corner >> axis & 1 == 1 { 1f32 } else { -1.0 };
            bin.extend(side.to_le_bytes());
        }
    }
    let triangles: [u16; 36] = [
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    bin.extend(triangles.iter().flat_map(|i| i.to_le_bytes()));
    let nodes: Vec<_> = list
        .iter()
        .map(|(name, at, half)| json!({"name": name, "mesh": 0, "translation": at, "scale": half}))
        .collect();
    let file = json!({
        "asset": {"version": "2.0"}, "scene": 0,
        "scenes": [{"nodes": (0..nodes.len()).collect::<Vec<_>>()}], "nodes": nodes,
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": [{"buffer": 0, "byteLength": 96},
                        {"buffer": 0, "byteOffset": 96, "byteLength": 72}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3",
                       "min": [-1, -1, -1], "max": [1, 1, 1]},
                      {"bufferView": 1, "componentType": 5123, "count": 36, "type": "SCALAR"}],
    });
    let mut text = file.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend(((28 + text.len() + bin.len()) as u32).to_le_bytes());
    for (kind, chunk) in [(b"JSON", &text), (b"BIN\0", &bin)] {
        out.extend((chunk.len() as u32).to_le_bytes());
        out.extend(kind);
        out.extend(chunk);
    }
    out
}

/// A gun on the pylon, the F-4's body and a custom TSF, all made of boxes.
fn add_models(gui: &mut Gui) {
    let kit = gui.dir.join("game/mods/MODDING_KIT");
    let f4 = kit.join("game_files/assets/tsf/f4");
    let plate = boxes(&[("gaplatel_dk", [0.0, 0.0, 0.0], [0.3, 0.8, 0.1])]);
    write(&f4.join("f4_pylons.glb"), plate);
    let turn = std::f32::consts::FRAC_1_SQRT_2;
    let pivots = json!({"modes": {"fwd": {"plate": [turn, 0, 0, turn]}, "over": {"k": 2}}});
    write(&f4.join("f4_pylons.json"), pivots.to_string());
    let body = [
        ("torso_dk", [0.0, 2.5, 0.0], [2.5, 3.0, 2.0]),
        ("padl_lt", [0.0; 3], [1.0, 1.2, 1.5]),
        ("padr_lt", [0.0; 3], [1.0, 1.2, 1.5]),
        ("hips_dk", [0.0, -3.0, 0.0], [1.8, 3.5, 1.6]),
    ];
    write(&f4.join("f4_torso.glb"), boxes(&body));
    let joint = |name, at| (name, at, [1.0; 3]);
    let skeleton = boxes(&[
        joint("JOINT_padl", [-3.8, 13.5, 0.0]),
        joint("JOINT_padr", [3.8, 13.5, 0.0]),
        joint("JOINT_torso_waist", [0.0, 9.5, 0.0]),
        joint("JOINT_hips", [0.0, 7.5, 0.0]),
    ]);
    write(&kit.join("reference/tsf_f4_skeleton.glb"), skeleton);

    let alpha = gui.dir.join("store/alpha");
    let gun = [
        ("body", [0.0, 0.0, 0.0], [0.3, 0.5, 2.0]),
        ("barrel", [0.0, 0.2, -3.5], [0.12, 0.12, 1.6]),
        ("grip", [0.0, -1.0, 0.8], [0.15, 0.6, 0.3]),
    ];
    write(&alpha.join("assets/rifle.glb"), boxes(&gun));
    let rifle = json!({
        "name": "ALPHA RIFLE", "model": "res://assets/rifle.glb", "stats": {"rate": 10, "dmg": 3},
        "points": {"muzzle2": [0, -0.4, -2]},
        "pylon": {"ok": true, "offset": [0, 0, 0], "rot": [0, 0, 0], "scale": 1},
    });
    write(
        &alpha.join("data/equipment/guns/rifle.json"),
        rifle.to_string(),
    );
    let mounts = json!([{"side": "left", "offset": [-0.9, 1.3, 0.4], "rot": [0, 20, 0]}]);
    let phantom = json!({"name": "PHANTOM", "pauldron_mounts": mounts, "aux_pylons": mounts});
    write(&alpha.join("data/tsf_stats/f4.json"), phantom.to_string());
    let machine = [
        ("torso", [0.0, 2.0, 0.0], [0.9, 1.2, 0.6]),
        ("JOINT_nozzlel", [-0.7, 1.0, 0.9], [0.3, 0.5, 0.3]),
        ("JOINT_nozzler", [0.7, 1.0, 0.9], [0.3, 0.5, 0.3]),
    ];
    write(&alpha.join("tsf/f5/f5.glb"), boxes(&machine));
    let tsf = json!({"name": "TIGER", "base": "f4", "nozzle": {"r": {"pitch": 10, "yaw": 25}}});
    write(&alpha.join("tsf/f5/tsf.json"), tsf.to_string());
}

/// Presses **Adjust in 3D** in the row or card of `label`, once the page is scrolled to it.
#[track_caller]
fn adjust(gui: &mut Gui, label: &str) {
    // The 3D window of the field before is over the page.
    gui.app.model_window.open = false;
    gui.settle();
    let below = |gui: &Gui| {
        let label = *gui.all(label).first()?;
        let mut buttons = gui.all(text::adjust_in_3d()).into_iter();
        buttons.find(|at| at.top() > label.top() - 8.0)
    };
    for _ in 0..12 {
        if let Some(at) = below(gui) {
            return gui.click_at(at.center());
        }
        gui.scroll(Pos2::new(700.0, 400.0), -150.0);
    }
    panic!("no button for {label:?}:\n{}", gui.screen());
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Waits for the model to load.
fn wait_for_model(gui: &mut Gui) {
    let started = std::time::Instant::now();
    while gui.sees(text::loading()) && started.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        gui.settle();
    }
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn adjusting_in_3d() {
    tour("adjusting_in_3d", |gui| {
        add_models(gui);
        gui.restart();
        gui.click_starting(text::tab_editor());
        let all = [
            ("move", Key::W, text::tool_move()),
            ("rotate", Key::E, text::tool_rotate()),
            ("scale", Key::R, text::tool_scale()),
        ];
        for (item, label, name, tools) in [
            ("ALPHA RIFLE", text::alternate_fire_point(), "point", 1),
            ("ALPHA RIFLE", text::pylon_card(), "pylon", 3),
            ("PHANTOM", text::mounts_card(), "rack", 2),
            ("PHANTOM", text::arms_card(), "arm", 2),
            ("TIGER", text::nozzle_card(), "nozzle", 3),
        ] {
            gui.click(item);
            adjust(gui, label);
            wait_for_model(gui);
            for (index, (tool, pressed, button)) in all.into_iter().enumerate() {
                assert_eq!(
                    gui.sees(button),
                    tools > 1 && index < tools,
                    "{name} {tool}"
                );
                if index < tools {
                    gui.send(key(pressed));
                    gui.shot(&format!("38_adjust_{name}_{tool}"));
                }
            }
        }
        gui.point_at(text::tool_rotate());
        gui.shot("39_adjust_tooltip");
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
    ntfs_journey(module_path!(), "built_in", |gui| {
        gui.size = WINDOW;
        gui.settle();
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
        gui.click(text::get_translations());
        gui.shot("84_get_translations");
        gui.send(escape());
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
