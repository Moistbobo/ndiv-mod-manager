//! Custom pilots and user files, and the settings.

use std::io::{Cursor, Write};

use ndiv_mod_manager::config::LanguageChoice;
use ndiv_mod_manager::text;

use super::gui::{Gui, glb, names, write};
use super::journey;

fn drop_new(gui: &mut Gui, name: &str, bytes: &[u8]) {
    let path = gui.dir.join("downloads").join(name);
    write(&path, bytes);
    gui.drop_file(&path);
}

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The names of the files at any depth, sorted.
fn files_under(dir: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(Result::unwrap)
    {
        if entry.path().is_dir() {
            found.extend(files_under(&entry.path()));
        } else {
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    found.sort();
    found
}

/// A WAV file of a tenth of a second of silence.
pub(super) fn silence() -> Vec<u8> {
    let data = vec![0u8; 1600];
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    // PCM, one channel, 8000 samples a second of 16 bits.
    for half in [1u16, 1] {
        wav.extend(half.to_le_bytes());
    }
    wav.extend(8000u32.to_le_bytes());
    wav.extend(16000u32.to_le_bytes());
    for half in [2u16, 16] {
        wav.extend(half.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    wav
}

fn pilots_in_game(gui: &Gui) -> Vec<String> {
    names(&gui.dir.join("game/custom_pilots"), "")
}

#[test]
fn dropped_pilots_go_into_the_game_and_come_out_again() {
    journey(
        module_path!(),
        "dropped_pilots_go_into_the_game_and_come_out_again",
        |gui| {
            drop_new(gui, "Alva.glb", &glb());
            drop_new(gui, "Brin.glb", &glb());
            assert!(gui.sees("Alva") && gui.sees("Brin"), "{}", gui.screen());
            assert!(pilots_in_game(gui).is_empty());

            gui.tick("Alva");
            assert_eq!(
                pilots_in_game(gui).len(),
                1,
                "{:?} {}",
                gui.app.errors,
                gui.screen()
            );
            gui.click(text::select_all());
            gui.click(text::enable());
            assert_eq!(pilots_in_game(gui).len(), 2, "{:?}", gui.app.errors);
            gui.click(text::disable());
            assert!(pilots_in_game(gui).is_empty(), "{:?}", gui.app.errors);
        },
    );
}

#[test]
fn a_pilot_whose_model_is_gone_cannot_make_a_contact_sheet() {
    journey(
        module_path!(),
        "a_pilot_whose_model_is_gone_cannot_make_a_contact_sheet",
        |gui| {
            drop_new(gui, "Alva.glb", &glb());
            gui.tick("Alva");
            assert!(gui.sees("GLB"), "{}", gui.screen());
            let folder = gui.dir.join("custom_pilots/Alva");
            for file in files_under(&folder) {
                if file.ends_with(".glb") {
                    std::fs::remove_file(folder.join(file)).unwrap();
                }
            }
            gui.click(text::refresh());
            assert!(gui.sees("Alva") && !gui.sees("GLB"), "{}", gui.screen());

            gui.right_click("Alva");
            assert!(
                gui.sees(text::open_location())
                    && gui.sees(text::generate_contact_sheet())
                    && gui.sees(text::delete_more()),
                "{}",
                gui.screen()
            );
            gui.click_topmost(text::generate_contact_sheet());
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
        },
    );
}

#[test]
fn a_dropped_file_that_is_not_a_model_is_refused() {
    journey(
        module_path!(),
        "a_dropped_file_that_is_not_a_model_is_refused",
        |gui| {
            drop_new(gui, "Alva.glb", b"just some text");
            assert_eq!(gui.app.errors.len(), 1, "{:?}", gui.app.errors);
            assert!(
                !gui.sees_part(&text::added_pilot("Alva")),
                "{}",
                gui.screen()
            );
            assert!(!gui.sees("Alva"), "{}", gui.screen());
            assert!(files_under(&gui.dir.join("custom_pilots")).is_empty());
        },
    );
}

#[test]
fn nothing_is_switched_while_the_game_runs() {
    journey(
        module_path!(),
        "nothing_is_switched_while_the_game_runs",
        |gui| {
            drop_new(gui, "Alva.glb", &glb());
            let game = gui.run_game();
            // Puts off the poll, so the window still offers Launch when it is clicked below, however
            // long a busy computer takes to get there.
            gui.app.last_poll = std::time::Instant::now() + std::time::Duration::from_secs(3600);
            gui.tick("Alva");
            assert!(pilots_in_game(gui).is_empty(), "{}", gui.screen());
            assert_eq!(gui.app.errors.len(), 1, "{:?}", gui.app.errors);

            gui.click(&text::tab_mods(0, 4));
            gui.tick("Alpha Base");
            gui.click(text::launch());
            assert!(gui.linked_mods().is_empty(), "{:?}", gui.app.errors);
            drop(game);
            gui.click(text::refresh());
            gui.launch();
            assert_eq!(gui.linked_mods(), ["alpha"], "{:?}", gui.app.errors);
        },
    );
}

#[test]
fn a_dropped_translation_and_song_are_put_in_the_game() {
    journey(
        module_path!(),
        "a_dropped_translation_and_song_are_put_in_the_game",
        |gui| {
            let in_game = |gui: &Gui| files_under(&gui.dir.join("game/user-dropbox"));
            drop_new(gui, "el.po", b"msgid \"\"\nmsgstr \"Language: el\\n\"\n");
            drop_new(gui, "broken.ogg", b"not audio");
            assert_eq!(
                gui.app.errors.len(),
                1,
                "a file that is no audio is refused"
            );
            drop_new(gui, "anthem.wav", &silence());
            assert!(
                gui.sees_part("el.po"),
                "{:?}\n{}",
                gui.app.errors,
                gui.screen()
            );
            assert!(gui.sees_part("anthem.wav"), "{}", gui.screen());
            // A song that is added is switched on by itself. A translation waits to be ticked.
            assert_eq!(in_game(gui), ["anthem.wav"], "{:?}", gui.app.errors);
            gui.tick("el.po");
            assert_eq!(
                in_game(gui),
                ["anthem.wav", "el.po"],
                "{:?}",
                gui.app.errors
            );
        },
    );
}

#[test]
fn a_translation_in_a_dropped_zip_is_added_and_updated() {
    journey(
        module_path!(),
        "a_translation_in_a_dropped_zip_is_added_and_updated",
        |gui| {
            let library = gui.dir.join("user_dropbox");
            let in_game = gui.dir.join("game/user-dropbox");
            gui.app.decals_in_front = true;
            let first = zip_of(&[("Greek/readme.txt", "read me"), ("Greek/el.po", "first")]);
            drop_new(gui, "greek.zip", &first);
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            assert!(gui.app.tab == crate::Tab::UserFiles && !gui.app.decals_in_front);
            assert!(gui.sees("el.po"), "{}", gui.screen());
            assert_eq!(files_under(&library), ["el.po"]);
            assert!(files_under(&in_game).is_empty());

            gui.tick("el.po");
            assert_eq!(files_under(&in_game), ["el.po"], "{:?}", gui.app.errors);

            let newer = zip_of(&[("el.po", "second")]);
            drop_new(gui, "greek.zip", &newer);
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            for folder in [&library, &in_game] {
                assert_eq!(files_under(folder), ["el.po"]);
                let text = std::fs::read_to_string(folder.join("el.po")).unwrap();
                assert_eq!(text, "second", "{}", folder.display());
            }
        },
    );
}

#[test]
fn a_dropped_mod_that_holds_a_translation_is_added_as_a_mod() {
    journey(
        module_path!(),
        "a_dropped_mod_that_holds_a_translation_is_added_as_a_mod",
        |gui| {
            let manifest = r#"{"id":"foxtrot","name":"Foxtrot Pack","version":"2.0"}"#;
            let zip = zip_of(&[("mod.json", manifest), ("lang/el.po", "greek")]);
            drop_new(gui, "foxtrot.zip", &zip);
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            assert!(gui.sees("Foxtrot Pack"), "{}", gui.screen());
            assert!(files_under(&gui.dir.join("user_dropbox")).is_empty());
        },
    );
}

#[test]
fn the_translations_menu_opens_its_pages_in_the_browser() {
    journey(
        module_path!(),
        "the_translations_menu_opens_its_pages_in_the_browser",
        |gui| {
            let menu = "Get translations";
            let links = [
                (
                    "Download translations\nGet the latest files from GitHub",
                    "https://github.com/Moistbobo/ndiv-localisation-automation/releases",
                ),
                (
                    "Request a language\nAsk for one that is missing",
                    "https://github.com/Moistbobo/ndiv-localisation-automation/issues/new?template=request-language.yml",
                ),
            ];
            gui.click_starting("User files");
            for file in [None, Some("el.po")] {
                if let Some(name) = file {
                    drop_new(gui, name, b"msgid \"\"\nmsgstr \"Language: el\\n\"\n");
                    assert!(gui.sees(name), "{}", gui.screen());
                }
                // One on the page, so the Music panel has none.
                assert_eq!(gui.all(menu).len(), 1, "{}", gui.screen());
                for (item, url) in links {
                    gui.click(menu);
                    gui.point_at(item);
                    assert!(gui.sees(url), "{}", gui.screen());
                    assert!(gui.opened.is_empty(), "{:?}", gui.opened);
                    gui.click(item);
                    assert_eq!(std::mem::take(&mut gui.opened), [url]);
                    assert!(!gui.sees(item), "{}", gui.screen());
                }
            }
            gui.click(text::panel_decals());
            assert!(!gui.sees(menu), "{}", gui.screen());
        },
    );
}

#[test]
fn another_language_changes_the_window_and_stays() {
    journey(
        module_path!(),
        "another_language_changes_the_window_and_stays",
        |gui| {
            // The gear is painted, to the left of Refresh.
            let refresh = gui.at(text::refresh());
            gui.click_at(refresh.left_center() - eframe::egui::vec2(28.0, 0.0));
            assert!(
                gui.sees(text::done()),
                "the settings are open:\n{}",
                gui.screen()
            );
            let settings = gui.at(text::done());
            gui.scroll_down(settings.center() - eframe::egui::vec2(100.0, 300.0));
            gui.click("English");
            gui.click("Deutsch");
            assert_eq!(gui.app.session.config.language, LanguageChoice::De);
            assert!(gui.sees("Aktualisieren"), "{}", gui.screen());
            gui.restart();
            assert!(gui.sees("Aktualisieren"), "{}", gui.screen());
        },
    );
}

#[test]
fn a_pilots_background_is_saved_unless_the_file_changed_meanwhile() {
    journey(
        module_path!(),
        "a_pilots_background_is_saved_unless_the_file_changed_meanwhile",
        |gui| {
            drop_new(gui, "Alva.glb", &glb());
            gui.click("Alva");
            let record = gui.dir.join("custom_pilots/Alva/pilot.json");

            gui.click(text::background_hint());
            let box_at = gui.pointer;
            gui.type_at(box_at, "Flies low.");
            gui.click(text::save());
            let saved = std::fs::read_to_string(&record).unwrap();
            assert!(saved.contains("Flies low."), "{saved} {:?}", gui.app.errors);

            gui.type_at(box_at, "Flies high.");
            let outside = r#"{"background":"Written by hand."}"#;
            write(&record, outside);
            gui.click(text::save());
            assert_eq!(std::fs::read_to_string(&record).unwrap(), outside);
            assert!(gui.sees_part(text::read_again()), "{:?}", gui.app.errors);
        },
    );
}

#[test]
fn a_script_is_turned_off_at_once_and_on_only_after_asking() {
    journey(
        module_path!(),
        "a_script_is_turned_off_at_once_and_on_only_after_asking",
        |gui| {
            let cfg = gui.dir.join("game/override.cfg");
            let on = "[autoload]\nExtraCode=\"*res://extra.gd\"\n";
            write(&gui.dir.join("game/extra.gd"), "extends Node\n");
            write(&cfg, on);
            gui.restart();

            gui.click("ExtraCode");
            let off = std::fs::read_to_string(&cfg).unwrap();
            assert_ne!(off, on, "{:?} {}", gui.app.errors, gui.screen());

            gui.click("ExtraCode");
            assert_eq!(std::fs::read_to_string(&cfg).unwrap(), off, "it asks first");
            gui.click_topmost(text::turn_on());
            assert_eq!(
                std::fs::read_to_string(&cfg).unwrap(),
                on,
                "{:?}",
                gui.app.errors
            );
        },
    );
}

#[test]
fn a_renamed_song_is_named_once_after_the_game_folder_moves() {
    journey(
        module_path!(),
        "a_renamed_song_is_named_once_after_the_game_folder_moves",
        |gui| {
            drop_new(gui, "Alva.glb", &glb());
            gui.tick("Alva");
            drop_new(gui, "anthem.wav", &silence());
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);

            let library = gui.dir.join("user_dropbox");
            std::fs::rename(library.join("anthem.wav"), library.join("march.wav")).unwrap();
            let moved = gui.dir.join("moved");
            write(&moved.join("NDIV.exe"), b"");
            gui.app.session.config.game_dir = Some(moved.clone());
            gui.app.session.lock().unwrap().save_config().unwrap();
            gui.restart();

            let gone = text::restore_gone("anthem.wav");
            let waiting = text::restore_unreachable(0, 1);
            let shown: Vec<&str> = gui.app.errors.iter().map(|p| p.message.as_str()).collect();
            assert_eq!(shown, [gone.as_str()], "{}", gui.screen());
            assert!(gui.sees_part(&gone), "{}", gui.screen());
            assert!(!gui.sees_part(&waiting), "{}", gui.screen());
            assert_eq!(names(&moved.join("custom_pilots"), "").len(), 1);
            gui.shot("162-named-once");

            gui.restart();
            assert!(gui.app.errors.is_empty(), "{:?}", gui.app.errors);
            assert!(!gui.sees_part(&gone), "{}", gui.screen());
            assert!(!gui.sees_part(&waiting), "{}", gui.screen());
            gui.shot("162-second-start");
        },
    );
}
