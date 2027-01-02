//! Times the window over a large library. Skipped by default:
//!
//! ```powershell
//! cargo test --release e2e::bench -- --ignored --nocapture
//! $env:NDIV_BENCH_MODS = "1000"   # 10000 without this
//! ```

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use sysinfo::{ProcessesToUpdate, System};

use zip::write::SimpleFileOptions;

use super::gui::{Gui, write};
use super::journey;
use crate::Tab;

/// A zip per mod: `mod.json`, one gun file and six small files.
fn library(store: &Path, count: usize) {
    for n in 0..count {
        let id = format!("synth{n:05}");
        let file = std::fs::File::create(store.join(format!("{id}.zip"))).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let mut add = |name: String, text: String| {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        };
        add(
            "mod.json".into(),
            format!(r#"{{"id":"{id}","name":"Synthetic {n:05}","version":"1.0"}}"#),
        );
        add(
            format!("data/equipment/guns/{id}.json"),
            format!(r#"{{"name":"RIFLE {n:05}","stats":{{"rate":10,"dmg":3}}}}"#),
        );
        for extra in 0..6 {
            add(format!("assets/{id}/file{extra}.txt"), "small".into());
        }
        zip.finish().unwrap();
    }
}

fn median(gui: &mut Gui) -> Duration {
    let mut times: Vec<Duration> = (0..9).map(|_| gui.redraw()).collect();
    times.sort();
    times[times.len() / 2]
}

fn report(what: &str, time: Duration) {
    println!("bench | {what} | {:.1} ms", time.as_secs_f64() * 1000.0);
}

/// Frames until the window is no longer reading mods, and the longest one.
fn finish_reading(gui: &mut Gui) -> (Duration, Duration) {
    let started = Instant::now();
    let mut longest = gui.redraw();
    while gui.app.reading.is_some() {
        assert!(started.elapsed() < Duration::from_secs(600));
        // A frame's time at 60 a second.
        std::thread::sleep(Duration::from_millis(16));
        longest = longest.max(gui.redraw());
    }
    (started.elapsed(), longest)
}

/// Presses Refresh.
fn refresh(gui: &mut Gui) {
    let ctx = gui.ctx().clone();
    gui.app.act(crate::ui::Action::Refresh, &ctx);
}

#[test]
#[ignore = "takes minutes"]
fn a_large_library() {
    journey(module_path!(), "a_large_library", |gui| {
        let count = std::env::var("NDIV_BENCH_MODS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(10_000);
        library(&gui.dir.join("store"), count);
        // Keeps the periodic check out of the frames that are timed.
        write(&gui.dir.join("game/mods/.keep"), "");

        let started = Instant::now();
        gui.restart();
        report(
            "first load of new files, and three frames",
            started.elapsed(),
        );

        for ticked in [false, true] {
            let label = if ticked { "ticked" } else { "unticked" };
            if ticked {
                let ids = gui.app.mods.iter().map(|m| m.manifest.id.clone()).collect();
                let mods = gui.app.mods.clone();
                let mut session = gui.app.session.lock().unwrap();
                session
                    .set_mods(&mods, &[], ids, true)
                    .unwrap()
                    .saved
                    .unwrap();
            }
            gui.app.tab = Tab::Mods;
            refresh(gui);
            finish_reading(gui);
            report(&format!("{label}: Mods redraw"), median(gui));

            let started = Instant::now();
            refresh(gui);
            let called = started.elapsed();
            let (read, longest) = finish_reading(gui);
            report(&format!("{label}: Refresh, until done"), called + read);
            report(
                &format!("{label}: Refresh, longest standstill"),
                called.max(longest),
            );
        }

        // The first visit is timed with every mod ticked.
        gui.app.tab = Tab::Editor;
        let (read, longest) = finish_reading(gui);
        report("first Mod Editor visit, until done", read);
        report("first Mod Editor visit, longest standstill", longest);
        report("Mod Editor redraw", median(gui));
        let mut system = System::new().unwrap();
        let me = sysinfo::get_current_pid().unwrap();
        system.refresh_processes(ProcessesToUpdate::Some(&[me]), true);
        let bytes = system.process(me).unwrap().memory();
        println!("bench | memory, no window | {} MB", bytes / 1_000_000);
    });
}
