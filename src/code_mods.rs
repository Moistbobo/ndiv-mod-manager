//! What the window does with mods that run code: asks before adding one, unpacks it on a thread
//! of its own, and switches, updates, accepts and deletes those in the library.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eframe::egui;
use ndiv_mod_manager::error::{Error, short_name};
use ndiv_mod_manager::override_cfg::block;
use ndiv_mod_manager::script_mod::findings::Finding;
use ndiv_mod_manager::script_mod::live::{self, Clash};
use ndiv_mod_manager::script_mod::{self, Contents, Package, Problem, Refusal, Staged, Strength};
use ndiv_mod_manager::{added, game, import, package, store, text};

use crate::{App, Tab, ui};

/// Everything the window holds about mods that run code.
#[derive(Default)]
pub struct CodeMods {
    pub rows: Vec<CodeRow>,
    /// Among the mods that are on. Their places are those in `on_names`.
    pub clashes: Vec<Clash>,
    pub on_names: Vec<String>,
    pub clashes_open: bool,
    /// Dropped packages that have not been asked about yet.
    queue: VecDeque<Package>,
    pub ask: Option<Ask>,
    pub unpack: Option<Unpack>,
    /// Unpacked folders that the dialog about ordinary mods still reads from.
    held: Vec<Staged>,
    pub delete: Option<CodeDelete>,
    pub accept: Option<Accept>,
}

pub struct CodeRow {
    /// Imported, and its disclaimer not accepted yet.
    pub unaccepted: bool,
    pub id: String,
    pub name: String,
    /// The version in use.
    pub release: String,
    /// Highest first.
    pub releases: Vec<String>,
    pub folders: Vec<String>,
    pub files_dir: PathBuf,
    pub on: bool,
    /// Its place among the mods that are on, from 1. The highest wins a clash.
    pub priority: Option<usize>,
    pub changed: bool,
    pub clashes: bool,
    /// It starts Xinba's own scripts.
    pub xinba: bool,
    /// The parts of the game it replaces.
    pub replaces: Vec<&'static str>,
}

/// The question before a package is added.
pub struct Ask {
    package: Package,
    pub file: String,
    pub contents: Contents,
    pub update: Option<Update>,
    /// What it will be stored as.
    pub release: String,
    /// Installed mods that are on and may clash with it.
    pub clashes: Vec<String>,
    /// The mod it can update, when that one is on and would clash with it as a separate mod.
    /// Empty for a weak match, which `clashes` covers.
    pub separate_clash: Option<String>,
    /// For each of the contents' findings, whether the version in use has no such thing.
    pub new: Vec<bool>,
    pub ticked: bool,
}

/// The installed mod a package is another version of.
pub struct Update {
    pub id: String,
    pub name: String,
    pub from: String,
    /// Files the mod or the player added, which follow the version in use.
    pub added: usize,
    /// All they share is the loader, so it is more likely another mod.
    pub weak: bool,
}

pub struct Unpack {
    pub job: ui::Job<Result<Option<Staged>, Problem>>,
    /// The id of the mod it is a version of.
    of: Option<String>,
    path: PathBuf,
}

pub struct CodeDelete {
    pub id: String,
    /// One version, or the whole mod.
    pub release: Option<String>,
    pub label: String,
    /// The number and size of the files that go with it, that the mod or the player added.
    pub added: (usize, u64),
}

pub struct Accept {
    pub unaccepted: bool,
    pub id: String,
    pub name: String,
    pub replaces: Vec<&'static str>,
    /// What its files reach for now.
    pub findings: Vec<Finding>,
    pub ticked: bool,
}

fn today() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    added::date(now.map_or(0, |since| since.as_secs()))
}

/// Why a package was not added, naming what was dropped.
fn refused(path: &Path, refusal: &Refusal) -> String {
    let name = short_name(path);
    match refusal {
        Refusal::NoScript => text::refused_no_script(&name),
        Refusal::NoSettings => text::refused_no_settings(&name),
        Refusal::Settings(block::Refusal::NotPlain { line }) => text::refused_line(&name, *line),
        Refusal::Settings(block::Refusal::SecondFile) => text::refused_second_file(&name),
        Refusal::UnsafeName(file) => text::refused_unsafe(&name, file),
    }
}

impl App {
    /// Takes a dropped zip or folder that is for this side of the manager. `false` leaves it to
    /// be added as an ordinary mod or package.
    pub(crate) fn take_code_package(&mut self, path: &Path) -> bool {
        let zip = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(game::ZIP_EXTENSION));
        if !(zip || path.is_dir()) || store::read_manifest(path).is_ok() {
            return false;
        }
        match script_mod::inspect(path) {
            // A folder of ordinary mods goes the usual way.
            Ok(package) if package.contents().is_none() && !zip => false,
            Ok(package) => {
                self.code.queue.push_back(package);
                self.next_code_package();
                true
            }
            // What the usual way says about these is as good, or it can still use them.
            Err(Problem::Refused(Refusal::NoScript | Refusal::UnsafeName(_)))
            | Err(Problem::Failed(_)) => false,
            // An `override.cfg` that sets nothing is no reason to leave a folder's mods out.
            Err(Problem::Refused(Refusal::NoSettings)) if !zip => false,
            Err(Problem::Refused(refusal)) => {
                self.fail(refused(path, &refusal));
                true
            }
        }
    }

    /// Asks about the next package once nothing else is being asked or unpacked.
    fn next_code_package(&mut self) {
        while self.code.ask.is_none() && self.code.unpack.is_none() {
            let Some(package) = self.code.queue.pop_front() else {
                return;
            };
            match package.contents().cloned() {
                Some(contents) => self.ask_code_package(package, contents),
                // Only ordinary mods, which need no accepting.
                None => self.unpack(package, None),
            }
        }
    }

    fn ask_code_package(&mut self, package: Package, contents: Contents) {
        let found = match self.session.script_mods() {
            Ok(found) => found,
            Err(e) => return self.fail(e),
        };
        let matched = script_mod::updated_by(&found.mods, &contents);
        let known = matched.map(|m| m.installed);
        let release = contents.version.clone().unwrap_or_else(|| {
            let date = today().replace('-', ".");
            let numbered = (2..).map(|n| format!("{date}.{n}"));
            std::iter::once(date.clone())
                .chain(numbered)
                .find(|r| known.is_none_or(|m| m.version(r).is_none()))
                .expect("the numbers do not end")
        });
        let there = known.and_then(|m| m.version(&release));
        if let Some(there) = there
            && script_mod::same_title(&there.record.name, &contents.name)
        {
            return self.fail(Error::AlreadyInStore {
                id: there.record.name.clone(),
                version: there.record.release.clone(),
            });
        }
        // Another mod that happens to have a version of that number can only be added.
        let known = known.filter(|_| there.is_none());
        let weak = matched.is_some_and(|m| m.strength == Strength::LoaderOnly);
        let update = known.map(|m| {
            let used = m.in_use(&self.session.config.script_versions);
            Update {
                id: m.id.clone(),
                name: used.record.name.clone(),
                from: used.record.release.clone(),
                added: m
                    .versions
                    .iter()
                    .filter_map(|v| v.added_files().ok())
                    .map(|files| files.len())
                    .sum(),
                weak,
            }
        });
        let new = match known.filter(|_| !weak) {
            Some(m) => m
                .in_use(&self.session.config.script_versions)
                .new_findings(&contents.findings),
            None => vec![false; contents.findings.len()],
        };
        let (on, _) = self.session.active_scripts(&found.mods);
        // An update replaces the version of the mod that is on, so only a strong match leaves it
        // out of the list.
        let replaced = known.filter(|_| !weak);
        let (replaced, others): (Vec<_>, Vec<_>) = on
            .into_iter()
            .partition(|a| replaced.is_some_and(|m| m.id == a.id));
        let clashes = script_mod::may_clash(&contents, &others);
        let separate_clash = script_mod::may_clash(&contents, &replaced).pop();
        self.code.ask = Some(Ask {
            file: short_name(package.path()).into_owned(),
            package,
            contents,
            update,
            release,
            clashes,
            separate_clash,
            new,
            ticked: false,
        });
    }

    fn unpack(&mut self, package: Package, of: Option<String>) {
        let library = self.session.script_library();
        let path = package.path().to_path_buf();
        let job = ui::Job::start(move |step| {
            let staged = package.stage(&library, import::free_space, |done, total| {
                step(ndiv_mod_manager::export::Section::Mods, done, total)
            });
            Ok(Some(staged))
        });
        self.code.unpack = Some(Unpack { job, of, path });
    }

    /// The dialog's Add or Update button, or with `separate` the one that adds a package as a mod
    /// of its own although it can update one.
    pub(crate) fn confirm_code_add(&mut self, separate: bool) {
        if !self.code.ask.as_ref().is_some_and(|ask| ask.ticked) {
            return;
        }
        let ask = self.code.ask.take().expect("just seen");
        self.tab = Tab::Mods;
        self.clear_errors();
        let update = ask.update.filter(|_| !separate);
        self.unpack(ask.package, update.map(|u| u.id));
    }

    pub(crate) fn cancel_code_add(&mut self) {
        self.code.ask = None;
        self.next_code_package();
    }

    pub(crate) fn cancel_unpack(&mut self) {
        if let Some(unpack) = &self.code.unpack {
            unpack.job.cancel();
        }
    }

    /// Puts an unpacked package in the library once its thread has ended.
    pub(crate) fn follow_code_mods(&mut self, ctx: &egui::Context) {
        if self.pending_packages.is_empty() {
            self.code.held.clear();
        }
        let Some(unpack) = &self.code.unpack else {
            return self.next_code_package();
        };
        if !unpack.job.is_finished() {
            return ctx.request_repaint_after(Duration::from_millis(100));
        }
        let Unpack { job, of, path } = self.code.unpack.take().expect("just seen");
        match job.finish() {
            Ok(Some(Ok(Some(staged)))) => self.keep_unpacked(staged, of.as_deref(), &path),
            // Cancelled.
            Ok(Some(Ok(None)) | None) => {}
            Ok(Some(Err(problem))) => self.code_problem(&path, problem),
            Err(e) => self.fail_add(&path, e),
        }
        self.next_code_package();
    }

    fn code_problem(&mut self, path: &Path, problem: Problem) {
        match problem {
            Problem::Refused(refusal) => self.fail(refused(path, &refusal)),
            Problem::Failed(e) => self.fail_add(path, e),
        }
    }

    fn keep_unpacked(&mut self, staged: Staged, of: Option<&str>, path: &Path) {
        if !staged.has_code() {
            match package::read(&self.session.store, staged.bundled_dir()) {
                Ok(Some(found)) => {
                    self.pending_packages.push(found);
                    self.code.held.push(staged);
                }
                Ok(None) => self.note(text::no_new_mods().into()),
                Err(e) => self.fail_add(path, e),
            }
            return;
        }
        let added = self
            .session
            .lock()
            .map_err(Problem::from)
            .and_then(|mut s| s.add_script_mod(&staged, of, &today()));
        let added = match added {
            Ok(added) => added,
            Err(problem) => return self.code_problem(path, problem),
        };
        for e in added.bundled.into_iter().filter_map(Result::err) {
            // Versions that are there already are skipped without a word.
            if !matches!(e, Error::AlreadyInStore { .. }) {
                self.fail_add(path, e);
            }
        }
        if let Err(e) = added.saved {
            self.fail(e);
        }
        self.refresh();
        let used = added.added.in_use(&self.session.config.script_versions);
        let (name, release) = (used.record.name.clone(), used.record.release.clone());
        self.note(match of {
            Some(_) => text::code_updated(&name, &release),
            None => text::code_added(&name),
        });
    }

    pub(crate) fn refresh_code_mods(&mut self) {
        let found = match self.session.script_mods() {
            Ok(found) => found,
            Err(e) => return self.fail(e),
        };
        for problem in &found.problems {
            log::warn!("mods with code: {problem}");
        }
        let (on, _) = self.session.active_scripts(&found.mods);
        let clashes = live::clashes(&on);
        let clashing: Vec<&str> = clashes
            .iter()
            .flat_map(|c| c.mods.iter().map(|at| on[*at].id))
            .collect();
        let mut rows: Vec<CodeRow> = found
            .mods
            .iter()
            .map(|m| {
                let used = m.in_use(&self.session.config.script_versions);
                let place = on.iter().position(|a| a.id == m.id);
                CodeRow {
                    id: m.id.clone(),
                    name: used.record.name.clone(),
                    release: used.record.release.clone(),
                    releases: m
                        .versions
                        .iter()
                        .map(|v| v.record.release.clone())
                        .collect(),
                    folders: used.linked().folders.into_iter().collect(),
                    files_dir: used.files_dir(),
                    on: place.is_some(),
                    priority: place.map(|at| at + 1),
                    unaccepted: used.record.unaccepted,
                    changed: used.changed(),
                    clashes: clashing.contains(&m.id.as_str()),
                    xinba: used.starts_xinba(),
                    replaces: script_mod::replaced_parts(&used.record.settings),
                }
            })
            .collect();
        // Those on first, in priority order, so that a move takes the row along. The sort is
        // stable: the rest stay as the library lists them.
        rows.sort_by_key(|r| (r.priority.is_none(), r.priority));
        let on_names = on.iter().map(|a| a.version.record.name.clone()).collect();
        self.code.rows = rows;
        self.code.clashes = clashes;
        self.code.on_names = on_names;
    }

    pub(crate) fn toggle_code_mod(&mut self, id: &str, on: bool) {
        self.clear_errors();
        let row = self.code.rows.iter().find(|r| r.id == id);
        if on && row.is_some_and(|r| r.unaccepted) {
            return self.ask_code_accept(id);
        }
        let ticked = self
            .session
            .lock()
            .and_then(|mut s| s.set_script_mod(id, on));
        match ticked {
            Ok(ticked) => {
                if let Err(e) = ticked.saved {
                    self.fail(e);
                }
            }
            Err(e) => self.fail(e),
        }
        self.refresh();
    }

    pub(crate) fn move_code_mod(&mut self, id: &str, up: bool) {
        self.clear_errors();
        let moved = self
            .session
            .lock()
            .and_then(|mut s| s.move_script_mod(id, up));
        if let Err(e) = moved {
            self.fail(e);
        }
        self.refresh_code_mods();
    }

    pub(crate) fn drag_code_mod(&mut self, id: &str, onto: &str) {
        self.clear_errors();
        let moved = self
            .session
            .lock()
            .and_then(|mut s| s.drag_script_mod(id, onto));
        if let Err(e) = moved {
            self.fail(e);
        }
        self.refresh_code_mods();
    }

    pub(crate) fn use_code_version(&mut self, id: &str, release: &str) {
        self.clear_errors();
        let used = self
            .session
            .lock()
            .and_then(|mut s| s.use_script_version(id, release));
        if let Err(e) = used {
            self.fail(e);
        }
        self.refresh();
    }

    pub(crate) fn ask_code_delete(&mut self, id: &str, release: Option<String>) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_delete());
        }
        let Some(row) = self.code.rows.iter().find(|r| r.id == id) else {
            return;
        };
        let label = match &release {
            Some(release) => format!("{} {release}", row.name),
            None => row.name.clone(),
        };
        // While another version stays, the added files move to it.
        let all = release.is_none() || row.releases.len() == 1;
        let added = if all {
            self.session.lock().and_then(|s| s.added_to_script_mod(id))
        } else {
            Ok((0, 0))
        };
        match added {
            Ok(added) => {
                self.code.delete = Some(CodeDelete {
                    id: id.to_owned(),
                    release,
                    label,
                    added,
                });
            }
            Err(e) => self.fail(e),
        }
    }

    pub(crate) fn confirm_code_delete(&mut self) {
        let Some(asked) = self.code.delete.take() else {
            return;
        };
        self.clear_errors();
        let report = self
            .session
            .lock()
            .and_then(|mut s| s.delete_script_mod(&asked.id, asked.release.as_deref()));
        match report {
            Ok(report) => {
                for trouble in &report.troubles {
                    self.fail(trouble);
                }
                if report.troubles.is_empty() {
                    self.note(text::code_deleted(&asked.label));
                }
            }
            Err(e) => self.fail(e),
        }
        self.refresh();
    }

    pub(crate) fn ask_code_accept(&mut self, id: &str) {
        let found = match self.session.script_mods() {
            Ok(found) => found,
            Err(e) => return self.fail(e),
        };
        let row = self.code.rows.iter().find(|r| r.id == id);
        let mod_ = found.mods.iter().find(|m| m.id == id);
        let (Some(row), Some(mod_)) = (row, mod_) else {
            return;
        };
        let findings = mod_.in_use(&self.session.config.script_versions).findings();
        match findings {
            Ok(findings) => {
                self.code.accept = Some(Accept {
                    id: row.id.clone(),
                    name: row.name.clone(),
                    unaccepted: row.unaccepted,
                    replaces: row.replaces.clone(),
                    findings,
                    ticked: false,
                });
            }
            Err(e) => self.fail(e),
        }
    }

    pub(crate) fn confirm_code_accept(&mut self) {
        let Some(asked) = self.code.accept.take_if(|a| a.ticked) else {
            return;
        };
        self.clear_errors();
        let accepted = self
            .session
            .lock()
            .and_then(|s| s.accept_script_mod(&asked.id));
        match accepted {
            // An imported one was asked about because the player ticked it.
            Ok(()) if asked.unaccepted => {
                self.refresh_code_mods();
                return self.toggle_code_mod(&asked.id, true);
            }
            Ok(()) => {}
            Err(e) => self.fail(e),
        }
        self.refresh_code_mods();
    }
}

#[cfg(test)]
mod tests;
