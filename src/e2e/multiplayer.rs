//! Copying a mod list, and comparing one that was pasted.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::Event;
use ndiv_mod_manager::text;

use super::gui::{Gui, write};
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

/// The warnings about your own mods that a comparison leaves out.
fn own_warnings() -> [String; 3] {
    [
        text::mp_not_ticked("Alpha Base"),
        text::mp_not_ticked("Delta Patch"),
        text::mp_added_by_hand("Old tank pack"),
    ]
}

#[test]
fn a_copied_list_matches_itself_and_a_changed_one_does_not() {
    journey(
        module_path!(),
        "a_copied_list_matches_itself_and_a_changed_one_does_not",
        |gui| {
            write(
                &gui.dir.join("game/mods/byhand/mod.json"),
                r#"{"id":"byhand","name":"Old tank pack","version":"1"}"#,
            );
            gui.restart();
            gui.tick("Alpha Base");
            gui.tick("Delta Patch");
            gui.click(text::tab_multiplayer());
            gui.wait_for_mods();
            gui.shot("multiplayer_own_137");
            for line in own_warnings() {
                assert!(gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
            gui.click(text::mp_copy());
            let mine = gui.copied.clone();
            assert!(mine.contains("alpha |"), "{mine:?}\n{}", gui.screen());

            paste(gui, &mine);
            assert!(gui.sees(&text::mp_differences(0)), "{}", gui.screen());
            assert!(gui.all("⚠").is_empty(), "{}", gui.screen());

            paste(gui, &mine.replace("alpha |", "gone |"));
            assert!(gui.sees(&text::mp_differences(2)), "{}", gui.screen());
            gui.shot("multiplayer_compare_137");
            for line in own_warnings() {
                assert!(!gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
            let badges = gui.all(text::mp_mismatch());
            let icons = gui.all("⚠");
            assert_eq!(badges.len(), 2, "{}", gui.screen());
            assert_eq!(icons.len(), badges.len(), "{}", gui.screen());
            assert!(gui.sees(text::mp_same()), "{}", gui.screen());
            for (icon, badge) in icons.iter().zip(&badges) {
                let apart = (icon.center().y - badge.center().y).abs();
                assert!(apart < 6.0, "{}", gui.screen());
            }
            gui.click(text::mp_copy_actions());
            assert!(
                gui.copied.contains(text::mp_no_guarantee()),
                "{}",
                gui.copied
            );

            paste(gui, "hello");
            assert!(gui.sees_part(text::mp_not_a_list()), "{}", gui.screen());
            for line in own_warnings() {
                assert!(gui.sees_part(&line), "{line}\n{}", gui.screen());
            }
        },
    );
}

/// Bytes that differ with `seed`, so that no two files share a hash.
fn filler(len: usize, seed: usize) -> Vec<u8> {
    (0..len).map(|i| (i + seed) as u8).collect()
}

fn folder_mod(store: &Path, id: &str, files: usize, len: usize) {
    let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#);
    write(&store.join(id).join("mod.json"), manifest);
    for i in 0..files {
        let file = store.join(id).join(format!("data/{id}_{i}.json"));
        write(&file, filler(len, i));
    }
}

fn zip_mod(store: &Path, id: &str, len: usize) {
    let file = std::fs::File::create(store.join(format!("{id}.zip"))).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"}}"#);
    for (name, bytes) in [
        ("mod.json".to_owned(), manifest.into_bytes()),
        (format!("data/{id}.json"), filler(len, 0)),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&bytes).unwrap();
    }
    zip.finish().unwrap();
}

/// Enough mods that reading them takes about a second.
fn many_mods(gui: &mut Gui) -> Vec<String> {
    let store = gui.dir.join("store");
    let mut ids = Vec::new();
    for i in 0..60 {
        ids.push(format!("big{i}"));
        folder_mod(&store, &ids[ids.len() - 1], 1, 8 << 20);
    }
    for i in 0..20 {
        ids.push(format!("many{i}"));
        folder_mod(&store, &ids[ids.len() - 1], 200, 1 << 10);
    }
    for i in 0..5 {
        ids.push(format!("zipped{i}"));
        zip_mod(&store, &ids[ids.len() - 1], 8 << 20);
    }
    gui.restart();
    ids
}

/// As many mods as the issue measured, and large enough to take about as long.
fn few_mods(gui: &mut Gui) -> Vec<String> {
    let store = gui.dir.join("store");
    let ids: Vec<String> = (0..21).map(|i| format!("mod{i}")).collect();
    for id in &ids {
        folder_mod(&store, id, 1, 18 << 20);
    }
    gui.restart();
    ids
}

/// Opens the tab and waits for the list of `mods`. Returns the longest frame and the time to it.
fn open_tab(gui: &mut Gui, mods: usize) -> (Duration, Duration) {
    gui.slowest = Duration::ZERO;
    let started = Instant::now();
    gui.click(text::tab_multiplayer());
    while !gui.sees(&text::mp_must_match(mods)) {
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "{}",
            gui.screen()
        );
        std::thread::sleep(Duration::from_millis(1));
        gui.settle();
    }
    (gui.slowest, started.elapsed())
}

/// `$env:NDIV_FREEZE = "large"; cargo test --release e2e::multiplayer::freeze -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, for a release build"]
fn freeze() {
    journey(module_path!(), "freeze", |gui| {
        let large = std::env::var("NDIV_FREEZE").is_ok_and(|size| size == "large");
        let ids = if large { many_mods(gui) } else { few_mods(gui) };
        let store = gui.dir.join("store");
        let mods = ids.len();
        let changed = store.join(&ids[0]).join(format!("data/{}_0.json", ids[0]));
        gui.app.set_mods(ids, true);
        gui.settle();
        let report = |what: &str, (frame, list): (Duration, Duration)| {
            println!(
                "FREEZE {what}: longest frame {:.1} ms, list after {:.1} ms",
                frame.as_secs_f64() * 1e3,
                list.as_secs_f64() * 1e3
            );
        };
        report("first open", open_tab(gui, mods));
        for (what, rewrite) in [("unchanged reopen", false), ("one rebuilt", true)] {
            gui.click_starting("Mods (");
            if rewrite {
                let len = std::fs::metadata(&changed).unwrap().len() as usize;
                write(&changed, filler(len, 7));
            }
            gui.click(text::refresh());
            report(what, open_tab(gui, mods));
        }
    });
}

#[test]
#[ignore = "takes pictures: set NDIV_SHOTS"]
fn reading_pictures() {
    journey(module_path!(), "reading_pictures", |gui| {
        let ids = many_mods(gui);
        gui.app.set_mods(ids, true);
        gui.settle();
        gui.click(text::tab_multiplayer());
        // Every installed mod is read the first time, the sandbox's own four included.
        let total = format!(" / {} · ", gui.app.mods.len());
        while !gui.sees_part(&total) {
            assert!(
                gui.app.multiplayer.is_reading(),
                "read too soon for a picture"
            );
            std::thread::sleep(Duration::from_millis(1));
            gui.settle();
        }
        gui.shot("multiplayer_reading_154");
        gui.wait_for_mods();
        gui.shot("multiplayer_read_154");
    });
}
