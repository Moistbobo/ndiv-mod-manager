//! Times what a player waits for, so that `tools/perf-compare.ps1` can set two builds side by side.
//!
//! The script copies this file over the one of the older build, so that both do the same work.
//! Use only what the harness of the last release has.

use std::time::Instant;

use ndiv_mod_manager::text;

use super::gui::{Gui, glb, write};
use super::ntfs_journey;

const MODS: usize = 600;
const PILOTS: usize = 50;

fn library(gui: &mut Gui) {
    for n in 0..MODS {
        let dir = gui.dir.join(format!("store/m{n:03}"));
        write(
            &dir.join("mod.json"),
            format!(r#"{{"id":"m{n:03}","name":"Mod {n:03}","version":"1.0"}}"#),
        );
        write(
            &dir.join(format!("data/equipment/guns/g{n:03}.json")),
            format!(r#"{{"name":"RIFLE {n:03}","stats":{{"rate":1}}}}"#),
        );
    }
    for n in 0..PILOTS {
        write(
            &gui.dir.join(format!("custom_pilots/P{n:03}/P{n:03}.glb")),
            glb(),
        );
    }
}

/// One line per measurement, which the script reads.
fn time(gui: &mut Gui, name: &str, work: impl FnOnce(&mut Gui)) {
    let started = Instant::now();
    work(gui);
    println!("PERF|{name}|{:.1}", started.elapsed().as_secs_f64() * 1e3);
}

#[test]
#[ignore = "a measurement, for tools/perf-compare.ps1"]
fn compare() {
    ntfs_journey(module_path!(), "compare", |gui| {
        library(gui);
        time(gui, "start", |gui| gui.restart());
        time(gui, "refresh", |gui| gui.click(text::refresh()));

        gui.click_starting("Custom Pilots");
        gui.click(text::select_all());
        time(gui, "enable 50 pilots", |gui| gui.click(text::enable()));

        gui.click_starting("Mods");
        gui.click(text::select_all());
        time(gui, "tick 600 mods", |gui| gui.click_last(text::enable()));
        time(gui, "first launch", |gui| gui.launch());
        assert!(gui.linked_mods().len() >= MODS, "{:?}", gui.app.errors);
        time(gui, "launch again", |gui| gui.launch());

        time(gui, "open multiplayer", |gui| {
            gui.click(text::tab_multiplayer());
            gui.wait_for_mods();
        });
    });
}
