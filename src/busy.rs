//! A change that would hold a frame for seconds, made on a thread of its own. The thread has the
//! manager's lock until the window takes it back, so nothing else may write meanwhile.

use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;

use ndiv_mod_manager::deploy::SyncReport;
use ndiv_mod_manager::link::Progress;
use ndiv_mod_manager::session::{Lock, Outcome};

/// While set, a change stays unfinished, so that a journey can look at the window meanwhile.
#[cfg(test)]
pub static HOLD_BUSY: AtomicBool = AtomicBool::new(false);

pub enum Done {
    Pilots {
        on: bool,
        outcome: ndiv_mod_manager::Result<Outcome>,
    },
    Launch(ndiv_mod_manager::Result<SyncReport>),
    /// The same linking, without a launch.
    Sync(ndiv_mod_manager::Result<SyncReport>),
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Pilots { on: bool, total: usize },
    Launch,
    Sync,
}

pub struct Busy {
    pub kind: Kind,
    /// How many of the pilots have been gone through.
    pub done: Arc<AtomicUsize>,
    /// The bytes that linking has to copy.
    pub copied: Arc<Progress>,
    thread: JoinHandle<Done>,
    lock: Lock,
}

impl Busy {
    pub fn start(
        kind: Kind,
        lock: Lock,
        work: impl FnOnce(&AtomicUsize, Arc<Progress>) -> Done + Send + 'static,
    ) -> Self {
        let done = Arc::new(AtomicUsize::new(0));
        let counted = done.clone();
        let copied = Arc::new(Progress::default());
        let copying = copied.clone();
        let thread = std::thread::spawn(move || {
            let result = work(&counted, copying);
            #[cfg(test)]
            while HOLD_BUSY.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            result
        });
        Self {
            kind,
            done,
            copied,
            thread,
            lock,
        }
    }

    pub fn progress(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }

    /// From 0 to 1, or `None` when there is nothing to measure.
    pub fn fraction(&self) -> Option<f32> {
        let (done, total) = match self.kind {
            Kind::Pilots { total, .. } => (self.progress() as u64, total as u64),
            Kind::Launch | Kind::Sync => (
                self.copied.done.load(Ordering::Relaxed),
                self.copied.total.load(Ordering::Relaxed),
            ),
        };
        (total > 0).then(|| (done as f32 / total as f32).min(1.0))
    }

    pub fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for the change.
    pub fn finish(self) -> (Lock, Done) {
        match self.thread.join() {
            Ok(done) => (self.lock, done),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }
}
