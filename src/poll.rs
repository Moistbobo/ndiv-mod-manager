//! The reads of the periodic check that are too slow for the UI thread.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use eframe::egui;
use ndiv_mod_manager::dropbox::{Dropbox, FileKind, UserFile};
use ndiv_mod_manager::game::{self, Switches};
use ndiv_mod_manager::pilots::{Pilot, Pilots};

pub struct Checked {
    pub pilots: ndiv_mod_manager::Result<Vec<Pilot>>,
    pub files: ndiv_mod_manager::Result<UserFiles>,
    pub running: bool,
    pub switches: Switches,
}

#[derive(Default)]
pub struct UserFiles {
    pub translations: Vec<UserFile>,
    pub music: Vec<UserFile>,
    pub decals: Vec<UserFile>,
}

pub fn list_user_files(shelves: &[Dropbox]) -> ndiv_mod_manager::Result<UserFiles> {
    let mut found = UserFiles::default();
    for shelf in shelves {
        for file in shelf.list()? {
            match file.kind {
                FileKind::Translation => found.translations.push(file),
                FileKind::Music => found.music.push(file),
                FileKind::Decal => found.decals.push(file),
            }
        }
    }
    Ok(found)
}

/// Reads on a thread of its own and asks for a repaint once the result is there.
pub fn start(
    pilots: Option<Pilots>,
    shelves: Vec<Dropbox>,
    game_dir: Option<PathBuf>,
    ctx: egui::Context,
) -> Receiver<Checked> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let pilots = pilots.map_or_else(|| Ok(Vec::new()), |p| p.list());
        let files = list_user_files(&shelves);
        let switches = game::mod_switches(&game::settings_text());
        // Last, so that it is as fresh as can be when a deploy acts on it.
        let running = game_dir.is_some_and(|dir| {
            game::is_running(&dir, game::running_exes().iter().map(PathBuf::as_path))
        });
        let checked = Checked {
            pilots,
            files,
            running,
            switches,
        };
        if tx.send(checked).is_ok() {
            ctx.request_repaint();
        }
    });
    rx
}
