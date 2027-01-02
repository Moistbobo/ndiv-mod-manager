//! The list in the dialogs of what a mod with code reaches for.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::vec2;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::ntfs_journey;

const CFG: (&str, &str) = ("override.cfg", "[autoload]\nBoot=\"*res://Cam/Boot.gd\"\n");

fn zip_of(gui: &Gui, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let path = gui.dir.join(name);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (file, body) in [CFG].iter().chain(files) {
        zip.start_file(*file, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn accept(gui: &mut Gui, confirm: &str) {
    gui.click(text::i_understand());
    gui.click(confirm);
    let started = Instant::now();
    while gui.app.code.unpack.is_some() || gui.app.code.rows.is_empty() {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{}",
            gui.screen()
        );
        std::thread::sleep(Duration::from_millis(5));
        gui.settle();
    }
}

#[test]
fn the_add_dialog_lists_what_a_script_runs() {
    ntfs_journey(
        module_path!(),
        "the_add_dialog_lists_what_a_script_runs",
        |gui| {
            let script = "extends Node\nfunc _ready():\n\tOS.execute(\"ffmpeg\", [])\n";
            let first = zip_of(gui, "Cam_v1.0.zip", &[("Cam/Boot.gd", script)]);
            gui.drop_file(&first);
            assert!(gui.sees(text::findings_programs()), "{}", gui.screen());
            assert!(gui.sees("Cam/Boot.gd:3 · execute"), "{}", gui.screen());
            assert!(gui.sees(text::disclaimer_trust()), "{}", gui.screen());
            assert!(!gui.sees(text::finding_new()), "{}", gui.screen());
            accept(gui, text::code_add());
        },
    );
}

#[test]
fn finding_nothing_is_said_and_does_not_block() {
    ntfs_journey(
        module_path!(),
        "finding_nothing_is_said_and_does_not_block",
        |gui| {
            let first = zip_of(gui, "Cam_v1.0.zip", &[("Cam/Boot.gd", "extends Node\n")]);
            gui.drop_file(&first);
            assert!(gui.sees(text::findings_none()), "{}", gui.screen());
            accept(gui, text::code_add());
        },
    );
}

#[test]
fn an_update_marks_only_what_is_new_and_a_changed_mod_lists_without_marks() {
    ntfs_journey(
        module_path!(),
        "an_update_marks_only_what_is_new_and_a_changed_mod_lists_without_marks",
        |gui| {
            let used = "OS.shell_open(url)\n";
            let first = zip_of(gui, "Cam_v1.0.zip", &[("Cam/Boot.gd", used)]);
            gui.drop_file(&first);
            accept(gui, text::code_add());

            let moved = "extends Node\nOS.shell_open(url)\nvar h := HTTPRequest.new()\n";
            let second = zip_of(gui, "Cam_v2.0.zip", &[("Cam/Boot.gd", moved)]);
            gui.drop_file(&second);
            // The box of the new version says the same word, above the list.
            let list = gui.at(text::findings_intro()).bottom();
            let mut marks = gui.all(text::finding_new());
            marks.retain(|mark| mark.top() > list);
            assert_eq!(marks.len(), 1, "{}", gui.screen());
            let network = gui.at("Cam/Boot.gd:3 · HTTPRequest");
            assert!((marks[0].center().y - network.center().y).abs() < 6.0);
            accept(gui, text::code_update());

            let row = &gui.app.code.rows[0];
            write(
                &row.files_dir.join("Cam/Boot.gd"),
                "OS.create_process(path, [])\n",
            );
            gui.restart();
            gui.click(text::badge_changed());
            assert!(
                gui.sees("Cam/Boot.gd:1 · create_process"),
                "{}",
                gui.screen()
            );
            assert!(!gui.sees(text::finding_new()), "{}", gui.screen());
        },
    );
}

#[test]
fn every_group_leaves_the_buttons_in_the_smallest_window() {
    ntfs_journey(
        module_path!(),
        "every_group_leaves_the_buttons_in_the_smallest_window",
        |gui| {
            gui.size = vec2(1060.0, 520.0);
            let script = "OS.create_process(p)\nGDExtensionManager.x()\nHTTPClient.new()\n\
                          ClassDB.x()\nProjectSettings.load_resource_pack(p)\n"
                .repeat(20);
            let first = zip_of(
                gui,
                "Cam_v1.0.zip",
                &[("Cam/Boot.gd", &script), ("Cam/a.pck", "x")],
            );
            gui.drop_file(&first);
            gui.shot("findings_smallest");
            let add = gui.at(text::code_add());
            let cancel = gui.at(text::cancel());
            assert!(add.bottom() < 505.0, "{add:?}");
            assert!(cancel.bottom() < 505.0, "{cancel:?}");
        },
    );
}
