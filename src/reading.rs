//! Reading the mods on a thread of its own, so that a large library does not freeze the window.
//! The thread only reads. It takes no lock, and the window keeps working meanwhile.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use eframe::egui;
use ndiv_mod_manager::store::Store;

use crate::App;
use crate::ui::EditorPane;

/// What the window does once the mods are read.
#[derive(Clone, Default)]
pub struct Then {
    /// The rest of the Refresh button's work.
    pub refresh: bool,
    /// Opens the Mod Editor.
    pub editor: bool,
    /// And shows this mod's items there.
    pub show: Option<String>,
}

pub struct Reading {
    pub then: Then,
    /// The thread reads for the Mod Editor too.
    pub for_editor: bool,
    /// The window has read the mods itself since this started.
    pub outdated: bool,
    /// What the thread read for the Mod Editor, if it had to.
    result: Receiver<Option<EditorPane>>,
}

impl Reading {
    pub fn start(app: &App, then: Then, ctx: egui::Context) -> Self {
        let store = Store::new(app.session.store.root());
        let chosen = app.session.config.mod_versions.clone();
        let game_dir = app.session.config.game_dir.clone();
        let for_editor = app.editor.opened() || then.editor;
        let last_read = app.editor.last_read();
        let (tx, rx) = channel();
        thread::spawn(move || {
            // An error is reported by the window, which reads again.
            let editor = store.scan().ok().and_then(|mut scan| {
                let _seen = scan.seen();
                scan.choose(&chosen);
                let mods = scan.mods;
                // The file lists are kept, for the window to use.
                for m in &mods {
                    let _ = m.list_files();
                }
                for_editor.then(|| EditorPane::read_ahead(&mods, game_dir.as_deref(), last_read))?
            });
            if tx.send(editor).is_ok() {
                ctx.request_repaint();
            }
        });
        Self {
            then,
            for_editor,
            outdated: false,
            result: rx,
        }
    }

    /// What to do and what was read, once the thread is done.
    pub fn poll(&self) -> Option<(Then, Option<EditorPane>)> {
        let editor = match self.result.try_recv() {
            Ok(editor) => editor,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        Some((self.then.clone(), editor))
    }
}
