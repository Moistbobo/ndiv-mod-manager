//! The one journey that needs the game itself: the manager links a mod, and the game, started
//! with no window, says that it loaded it. Skipped by default, as CI has no copy of the game.
//!
//! `$env:NDIV_GAME_DIR = "C:\path\to\game"; cargo test e2e -- --ignored`
//!
//! For its length the game folder holds one more mod, named `ndivmm_e2e_probe`: a link, or a
//! copy when the game is on another drive. The game's saves and ticks are in the journey's throwaway `APPDATA`, not the player's.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use ndiv_mod_manager::game;

use super::gui::write;
use super::journey;

const PROBE: &str = "ndivmm_e2e_probe";

/// Takes the probe out of the game folder even when the journey fails.
struct Unlink(PathBuf);

impl Drop for Unlink {
    fn drop(&mut self) {
        // On a link this removes the link alone, not what it points to.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the game without a window until it ends by itself, and returns what it printed.
fn play(game_dir: &Path, log: &Path) -> String {
    let out = std::fs::File::create(log).unwrap();
    let mut child = Command::new(game_dir.join(game::EXE_NAME))
        // The dummy renderer breaks with the game's separate render thread.
        .args([
            "--headless",
            "--render-thread",
            "safe",
            "--quit-after",
            "300",
        ])
        .current_dir(game_dir)
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            panic!("the game did not end within two minutes");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    String::from_utf8_lossy(&std::fs::read(log).unwrap()).into_owned()
}

#[test]
#[ignore = "needs the game: set NDIV_GAME_DIR"]
fn the_game_loads_a_mod_that_the_manager_linked() {
    journey(
        module_path!(),
        "the_game_loads_a_mod_that_the_manager_linked",
        |gui| {
            let game_dir = PathBuf::from(
                std::env::var_os("NDIV_GAME_DIR").expect("set NDIV_GAME_DIR to the game's folder"),
            );
            assert!(game::is_game_dir(&game_dir), "no game in {game_dir:?}");
            let link = game_dir.join("mods").join(PROBE);
            assert!(!link.exists(), "{link:?} is left from before; remove it");
            let version = game::installed_version(&game_dir).expect("the game's version");

            let probe = gui.dir.join("store").join(PROBE);
            write(
                &probe.join("mod.json"),
                format!(
                    r#"{{"id":"{PROBE}","name":"E2E Probe","version":"1.0","game_version":"{version}"}}"#
                ),
            );
            // A gun the game accepts: the modding kit's example, from the player's own copy.
            let example = game_dir
                .join("mods/MODDING_KIT/equipment_example/data/equipment/guns/t87_carbine.json");
            let gun = std::fs::read(&example).expect("the modding kit's example gun");
            write(&probe.join("data/equipment/guns/e2e_probe_gun.json"), gun);
            gui.app.session.config.game_dir = Some(game_dir.clone());
            gui.app.session.config.compat_notice_for = Some(game_dir.clone());
            gui.app.session.lock().unwrap().save_config().unwrap();
            gui.restart();

            let _unlink = Unlink(link.clone());
            gui.tick("E2E Probe");
            assert!(gui.app.sync_now(), "{:?}", gui.app.errors);
            assert!(link.join("mod.json").is_file(), "{:?}", gui.app.errors);

            // The game's own MODS list, where a mod is ticked once before it loads.
            write(
                &game::settings_file().unwrap(),
                format!("[mods]\n\nenabled=[\"{PROBE}\"]\n"),
            );
            let said = play(&game_dir, &gui.dir.join("game.log"));
            assert!(said.contains(&format!("MODS: loaded {PROBE}")), "{said}");
            let guns = said.lines().find(|l| l.starts_with("EQUIPMENT: guns "));
            assert!(guns.is_some_and(|l| l.contains("e2e_probe_gun")), "{said}");

            gui.tick("E2E Probe");
            assert!(gui.app.sync_now(), "{:?}", gui.app.errors);
            assert!(!link.exists(), "unticking takes it out of the game again");
        },
    );
}
