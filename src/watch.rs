//! Watches the mods folder and reports mods whose build has finished. The debouncer waits until
//! a path has been quiet for the settle time (about 2 s in the app); `ready_entries` then checks
//! the entry really is a mod, which rejects a zip that is still being written (a truncated zip
//! has no central directory, so it does not open). Rejected entries are skipped, and the next
//! change to them tries again.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{
    DebounceEventResult, DebouncedEventBatch, DebouncedEventKind, Debouncer, new_debouncer,
};

use crate::error::{Error, Result};
use crate::game;
use crate::store::{self, StoreMod};

/// How long an entry must stay unchanged before it is looked at.
pub const SETTLE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadyMod {
    pub id: String,
    pub path: PathBuf,
}

#[derive(Debug)]
pub enum WatchEvent {
    /// Finished, valid mods found after a change.
    Ready(Vec<ReadyMod>),
    /// The watcher itself failed.
    Failed(String),
}

/// The top-level entry of `root` that `path` is, or is inside.
fn top_entry(root: &Path, path: &Path) -> Option<PathBuf> {
    let first = path.strip_prefix(root).ok()?.components().next()?;
    Some(root.join(first))
}

/// Which of the changed `paths` are complete, valid mods. Others are skipped with a log line:
/// deleted, not a mod, a misnamed zip, or still being written.
pub fn ready_entries(root: &Path, paths: &[PathBuf]) -> Vec<ReadyMod> {
    let entries: BTreeSet<PathBuf> = paths.iter().filter_map(|p| top_entry(root, p)).collect();
    let mut ready = Vec::new();
    for path in entries {
        if !path.exists() {
            continue;
        }
        let is_zip = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
        if path.is_file() && !is_zip {
            continue;
        }
        match store::read_manifest(&path) {
            Ok((manifest, kind)) => {
                let m = StoreMod {
                    manifest,
                    kind,
                    path,
                };
                if m.is_well_named() {
                    ready.push(ReadyMod {
                        id: m.manifest.id,
                        path: m.path,
                    });
                } else {
                    log::warn!("watch: {}: name does not match mod id", m.path.display());
                }
            }
            Err(e) => log::info!("watch: not ready yet, skipped: {e}"),
        }
    }
    ready
}

/// Keeps watching while it is alive.
pub struct Watcher {
    _debouncer: Debouncer<RecommendedWatcher>,
}

impl Watcher {
    /// Sends a `WatchEvent` through `tx` and calls `wake` (for example `ctx.request_repaint()`)
    /// after each one. Runs on the debouncer's own thread.
    pub fn start(
        root: &Path,
        settle: Duration,
        tx: Sender<WatchEvent>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self> {
        let watch_err = |e: notify_debouncer_mini::notify::Error| Error::Watch {
            path: root.to_path_buf(),
            reason: e.to_string(),
        };
        let watched = root.to_path_buf();
        let mut debouncer = new_debouncer(settle, move |result: DebounceEventResult| {
            let event = match result {
                Ok(DebouncedEventBatch::Events(events)) => {
                    let paths: Vec<PathBuf> = events
                        .into_iter()
                        .filter(|e| e.kind == DebouncedEventKind::Any)
                        .map(|e| e.path)
                        .collect();
                    WatchEvent::Ready(ready_entries(&watched, &paths))
                }
                Ok(_) => {
                    let all: Vec<PathBuf> = fs::read_dir(&watched)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|e| e.path())
                        .collect();
                    WatchEvent::Ready(ready_entries(&watched, &all))
                }
                Err(e) => WatchEvent::Failed(e.to_string()),
            };
            if matches!(&event, WatchEvent::Ready(r) if r.is_empty()) {
                return;
            }
            if tx.send(event).is_ok() {
                wake();
            }
        })
        .map_err(watch_err)?;
        debouncer
            .watcher()
            .watch(root, RecursiveMode::Recursive)
            .map_err(watch_err)?;
        Ok(Self {
            _debouncer: debouncer,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::testutil::make_zip;
    use std::sync::mpsc;

    #[test]
    fn complete_zip_is_ready_and_truncated_zip_is_not() {
        let t = tempfile::tempdir().unwrap();
        let good = t.path().join("good.zip");
        make_zip(&good, "good", &["data/a.json"]);
        let bytes = fs::read(&good).unwrap();
        let cut = t.path().join("cut.zip");
        fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
        let empty = t.path().join("empty.zip");
        fs::write(&empty, b"").unwrap();
        let tmp = t.path().join("half.zip.tmp");
        fs::write(&tmp, &bytes).unwrap();
        let misnamed = t.path().join("other.zip");
        make_zip(&misnamed, "different", &[]);
        let gone = t.path().join("gone.zip");

        let paths = [good.clone(), cut, empty, tmp, misnamed, gone];
        let ready = ready_entries(t.path(), &paths);
        assert_eq!(
            ready,
            vec![ReadyMod {
                id: "good".into(),
                path: good
            }]
        );
    }

    #[test]
    fn folder_mod_changes_map_to_the_folder() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("fm");
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::write(
            dir.join("mod.json"),
            r#"{"id":"fm","name":"F","version":"1"}"#,
        )
        .unwrap();
        fs::write(dir.join("data/x.json"), "{}").unwrap();
        let ready = ready_entries(t.path(), &[dir.join("data/x.json"), dir.join("mod.json")]);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].path, dir);
    }

    #[test]
    fn watcher_reports_a_new_build_and_wakes_the_ui() {
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let (woke_tx, woke_rx) = mpsc::channel();
        let _w = Watcher::start(t.path(), Duration::from_millis(300), tx, move || {
            let _ = woke_tx.send(());
        })
        .unwrap();

        make_zip(&t.path().join("fresh.zip"), "fresh", &[]);
        match rx
            .recv_timeout(Duration::from_secs(20))
            .expect("no event arrived")
        {
            WatchEvent::Ready(r) => assert_eq!(r[0].id, "fresh"),
            WatchEvent::Failed(e) => panic!("{e}"),
        }
        woke_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
