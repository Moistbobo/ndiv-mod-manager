// The test build keeps its console, so that the programs it starts open no window of their own.
#![cfg_attr(not(any(debug_assertions, test)), windows_subsystem = "windows")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::WgpuSetup;
use ndiv_mod_manager::added;
use ndiv_mod_manager::agent::Access;
use ndiv_mod_manager::collection;
use ndiv_mod_manager::config::{AppPaths, Config, Sharing};
use ndiv_mod_manager::conflict::{self, Conflict};
use ndiv_mod_manager::deploy::SyncReport;
use ndiv_mod_manager::dropbox::{self, AddOutcome, FileKind, UserFile};
use ndiv_mod_manager::equipment::{self, Backup, ItemRef, ModelSlot};
use ndiv_mod_manager::error::Error;
use ndiv_mod_manager::error::short_name;
use ndiv_mod_manager::export::{self, Source as ExportSource};
use ndiv_mod_manager::folders::{self, Folders};
use ndiv_mod_manager::game::{MusicPlace, Switches};
use ndiv_mod_manager::gpu;
use ndiv_mod_manager::import::{self, Destination};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::link::LinkKind;
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::multiplayer;
use ndiv_mod_manager::override_cfg::{self, Entry, OffLines, block};
use ndiv_mod_manager::package::{self, Package};
use ndiv_mod_manager::pilots::Pilot;
use ndiv_mod_manager::profiles::Profiles;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::removal::{self, Level};
use ndiv_mod_manager::replacement;
use ndiv_mod_manager::requires::{self, Refusal};
use ndiv_mod_manager::script_mod::live;
use ndiv_mod_manager::session::{AddedMod, AddedMods, Outcome, Restore, ScriptStatus, Session};
use ndiv_mod_manager::sound;
use ndiv_mod_manager::store::{self, Store, StoreMod};
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::{self, Nose, Picked};
use ndiv_mod_manager::watch::{self, ReadyMod, WatchEvent, Watcher};
use ndiv_mod_manager::xinba;
use ndiv_mod_manager::{game, logger};

mod busy;
mod code_mods;
mod poll;
mod reading;
mod telemetry;
mod ui;
use telemetry::Telemetry;
use ui::{Action, SheetKey, SoundSource, Turn};

/// Which page the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Mods,
    Pilots,
    Editor,
    UserFiles,
    Multiplayer,
}

/// An error on screen, and where it was raised.
#[derive(Debug, Clone)]
struct Problem {
    tab: Tab,
    in_settings: bool,
    message: String,
    /// The full path and technical cause, where `message` leaves them out.
    detail: Option<String>,
}

/// How often the game-running check repeats, which is also how often a waiting update retries.
const WAIT_POLL: Duration = Duration::from_secs(3);
const TITLE: &str = concat!("NDIV Mod Manager ", env!("CARGO_PKG_VERSION"));
/// Newest messages kept on screen; the log file has all of them.
const MAX_MESSAGES: usize = 8;
/// Presses on the version text that offer to enable the Mod Editor.
const UNLOCK_PRESSES: u8 = 7;

/// What the delete dialog is asking about.
struct PendingDelete {
    /// The page the items are on.
    tab: Tab,
    /// For the User files page: which panel the items came from, for the dialog's wording.
    file_kind: Option<FileKind>,
    items: Vec<DeleteItem>,
    breaks: Breaks,
}

/// The names of the mods a deletion leaves without what they need, and of the deleted mods they
/// need.
#[derive(Default)]
struct Breaks {
    needed: Vec<String>,
    stops: Vec<String>,
}

struct DeleteItem {
    /// A mod's id, or a pilot's or user file's lower case name.
    key: String,
    name: String,
    /// What will be removed from disk, for the user to read. A mod has one for each version.
    paths: Vec<PathBuf>,
}

/// What the mod editor writes into an item file.
#[derive(Clone, Copy)]
enum ItemWrite {
    Draft,
    Original,
}

/// What the mod editor is asking about before it does it.
#[derive(Clone, Copy)]
enum Confirm {
    Restore,
    Overwrite,
    /// Take the selected patch or research tree out of its mod.
    Remove,
}

/// The scripts `override.cfg` loads from outside `mods/`, as last read.
#[derive(Default)]
struct Scripts {
    /// The file the rows were read from. A switch is written only over these bytes.
    bytes: Vec<u8>,
    rows: Vec<ScriptRow>,
}

struct ScriptRow {
    entry: Entry,
    badge: Badge,
    /// Of the script files as they are now; `None` when they can't be read.
    hash: Option<String>,
    /// It starts Xinba's own scripts.
    xinba: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Badge {
    RunsCode,
    Off,
    /// The script files differ from when the player last allowed them.
    Changed,
    Missing,
    /// Its autoload stands in for a part of the game.
    ReplacesGame,
}

/// The question before a script is allowed to run.
struct PendingScript {
    game_dir: PathBuf,
    name: String,
    label: String,
    path: String,
    bytes: Vec<u8>,
    hash: Option<String>,
    /// False to allow changed files of a script that is already on.
    turn_on: bool,
}

/// The folder picker, opened in `current`. A folder that no longer exists is ignored.
fn pick_folder(title: impl Into<String>, current: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(dir) = current {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_folder()
}

/// Which list a folder dialog or move is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    Mods,
    Pilots,
}

/// The open folder dialog, with the name being typed.
enum FolderDialog {
    /// `ids` are the mods or pilot keys to move into the new folder.
    New {
        name: String,
        ids: Vec<String>,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete(String),
    /// What auto categorize is about to do.
    Sort(BTreeMap<String, folders::Category>),
}

/// The open profile dialog, with the name being typed.
enum ProfileDialog {
    New(String),
    Rename(String),
    Delete,
}

fn main() -> eframe::Result {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let paths = AppPaths::in_dir(&exe_dir);
    logger::init(&paths.log);
    log::info!("started in {}", exe_dir.display());

    let mut app = App::new(paths, &exe_dir);
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1060.0, 520.0])
            .with_icon(egui::IconData {
                rgba: ui::icon::rgba(64),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    if let Some(backends) = gpu::preferred_backends()
        && let WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
    {
        log::info!("drawing with {backends:?} only");
        setup.instance_descriptor.backends = backends;
    }
    eframe::run_native(
        "NDIV Mod Manager",
        options,
        Box::new(|cc| {
            ui::fonts::install(&cc.egui_ctx, text::lang());
            ui::theme::install(&cc.egui_ctx);
            ui::theme::apply(&cc.egui_ctx, app.session.config.theme);
            app.pane.preview.render_state = cc.wgpu_render_state.clone();
            app.model_window.preview.render_state = cc.wgpu_render_state.clone();
            app.sheets.set_gpu(cc.wgpu_render_state.as_ref());
            app.start_watch(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}

struct App {
    session: Session,
    telemetry: Telemetry,
    profile_dialog: Option<ProfileDialog>,
    folder_dialog: Option<(FolderKind, FolderDialog)>,
    /// The active profile when the dialog was opened.
    profile_dialog_for: String,
    /// Set while the new mod dialog is open, with the name being typed.
    new_mod: Option<String>,
    /// One per id: the version in use.
    mods: Vec<StoreMod>,
    /// Every version of the mods that have more than one, highest first, by mod id.
    versions: BTreeMap<String, Vec<StoreMod>>,
    conflicts: Vec<Conflict>,
    conflicts_open: bool,
    /// The mods' own switches as the game last saved them.
    switches: Switches,
    /// Mod ids in the order the game loads them, as far as its MODS list has them.
    load_order: Vec<String>,
    pilot_list: Vec<Pilot>,
    messages: Vec<String>,
    toasts: ui::toasts::Toasts,
    errors: Vec<Problem>,
    ctx: Option<egui::Context>,
    watcher: Option<Watcher>,
    /// The mods folder the window last set out to watch.
    watched: Option<PathBuf>,
    tx: Sender<WatchEvent>,
    rx: Receiver<WatchEvent>,
    /// Entry names of finished builds not yet deployed because the game is running.
    waiting: BTreeSet<String>,
    /// Songs dropped while the game was running, to switch on once it has closed.
    pending_music: BTreeSet<(MusicPlace, String)>,
    /// The ticked mods the game will skip, with the mods they need that won't load.
    unmet: BTreeMap<String, Vec<String>>,
    /// The mods that fold other mods under them, each with those.
    collections: BTreeMap<String, BTreeSet<String>>,
    /// The collections shown open. All start folded.
    unfolded: BTreeSet<String>,
    /// The folders shown open. All start folded.
    unfolded_folders: BTreeSet<String>,
    /// The pilot folders shown open. All start folded.
    pilot_unfolded_folders: BTreeSet<String>,
    last_poll: Instant,
    /// The periodic check under way, if one is.
    check: Option<Receiver<poll::Checked>>,
    /// Whether the game was running at the last poll.
    running: bool,
    /// Text in the mod list's filter box, and what it searches.
    filter: String,
    filter_field: ui::FilterField,
    /// Text in the pilot list's filter box.
    pilot_filter: String,
    /// Which rows the mod, pilot, translation and music lists show.
    mod_shown: ui::Shown,
    pilot_shown: ui::Shown,
    translation_shown: ui::Shown,
    music_shown: ui::Shown,
    tab: Tab,
    pane: ui::PilotPane,
    editor: ui::EditorPane,
    model_window: ui::ModelWindow,
    sheets: ui::SheetQueue,
    player: ui::Player,
    mod_selection: ui::Selection,
    pilot_selection: ui::Selection,
    translation_list: Vec<UserFile>,
    translation_filter: String,
    translation_selection: ui::Selection,
    music_list: Vec<UserFile>,
    decal_list: Vec<UserFile>,
    decal_filter: String,
    decal_shown: ui::Shown,
    decal_selection: ui::Selection,
    /// The left half of the User files page shows the decals, not the translations.
    decals_in_front: bool,
    music_filter: String,
    music_selection: ui::Selection,
    /// Set while the delete dialog is open.
    pending_delete: Option<PendingDelete>,
    /// Dropped package folders waiting for an answer. The dialog asks about the first.
    pending_packages: Vec<Package>,
    /// Set while the editor asks about the selected item.
    pending_confirm: Option<Confirm>,
    /// Set while the launch button asks about unsaved changes.
    pending_launch: bool,
    /// Set while the manager asks whether to close over unsaved changes.
    pending_close: bool,
    /// Whether keyboard shortcuts on the User files page act on the music.
    music_keys: bool,
    /// The answer was yes, so the next request to close goes through.
    close_confirmed: bool,
    /// A change under way on another thread. Nothing else is done until it ends.
    busy: Option<busy::Busy>,
    /// The mods being read on another thread, for Refresh or the Mod Editor.
    reading: Option<reading::Reading>,
    /// The installed game's version, from its changelog.
    game_version: Option<String>,
    /// The game is on a drive without links, so what goes into it is copied.
    compatibility_mode: bool,
    /// The game's drive or the manager's can't hold mods with code.
    code_mods_off: bool,
    /// The explanation of compatibility mode has been asked for.
    compat_details: bool,
    /// The kit's list of files, when the game is new enough for the Multiplayer tab.
    mp_reference: Option<Reference>,
    multiplayer: ui::MultiplayerPane,
    /// The ids that more than one entry of the mods folder has.
    duplicates: BTreeSet<String>,
    /// From the game's modding kit; `None` when it can't be read.
    limits: Option<Limits>,
    /// Whether the settings dialog is open.
    settings_open: bool,
    /// The export that is running, or whose result is on screen.
    export: Option<ui::ExportJob>,
    /// Set while the delete all data dialog is open.
    delete_all: Option<ui::DeleteDialog>,
    /// The import being asked about, running, or whose result is on screen.
    import: Option<ui::ImportJob>,
    /// Presses on the version text since the settings were opened. At `UNLOCK_PRESSES` the dialog
    /// that enables the Mod Editor is open.
    version_presses: u8,
    /// Where the permission for `ndivmm-cli` is kept.
    agent_access: Access,
    scripts: Scripts,
    code: code_mods::CodeMods,
    /// Set while the dialog that allows a script is open.
    pending_script: Option<PendingScript>,
    /// What the journal says is linked into the game's mods folder.
    deployed: Vec<(String, LinkKind)>,
    /// The mods in the game's folder that the manager did not put there.
    by_hand: Vec<ModManifest>,
}

impl App {
    fn new(paths: AppPaths, exe_dir: &Path) -> Self {
        let (session, errors) = Session::open(paths, exe_dir);
        // First of all, so that a crash while the library is read is reported.
        let mut telemetry = Telemetry::of_build();
        telemetry.apply(session.config.telemetry.as_ref());
        let (tx, rx) = channel();
        let mut app = Self {
            session,
            telemetry,
            profile_dialog: None,
            folder_dialog: None,
            profile_dialog_for: String::new(),
            new_mod: None,
            mods: Vec::new(),
            versions: BTreeMap::new(),
            conflicts: Vec::new(),
            conflicts_open: false,
            switches: Switches::new(),
            load_order: Vec::new(),
            pilot_list: Vec::new(),
            messages: Vec::new(),
            toasts: Default::default(),
            errors: errors
                .into_iter()
                .map(|message| Problem {
                    tab: Tab::Mods,
                    in_settings: false,
                    message,
                    detail: None,
                })
                .collect(),
            ctx: None,
            watcher: None,
            watched: None,
            tx,
            rx,
            waiting: BTreeSet::new(),
            pending_music: BTreeSet::new(),
            unmet: BTreeMap::new(),
            collections: BTreeMap::new(),
            unfolded: BTreeSet::new(),
            unfolded_folders: BTreeSet::new(),
            pilot_unfolded_folders: BTreeSet::new(),
            last_poll: Instant::now(),
            check: None,
            running: false,
            filter: String::new(),
            filter_field: ui::FilterField::default(),
            pilot_filter: String::new(),
            mod_shown: ui::Shown::default(),
            pilot_shown: ui::Shown::default(),
            translation_shown: ui::Shown::default(),
            music_shown: ui::Shown::default(),
            tab: Tab::Mods,
            pane: ui::PilotPane::default(),
            editor: ui::EditorPane::default(),
            model_window: ui::ModelWindow::default(),
            sheets: ui::SheetQueue::default(),
            player: ui::Player::default(),
            mod_selection: ui::Selection::default(),
            pilot_selection: ui::Selection::default(),
            translation_list: Vec::new(),
            translation_filter: String::new(),
            translation_selection: ui::Selection::default(),
            music_list: Vec::new(),
            decal_list: Vec::new(),
            decal_filter: String::new(),
            decal_shown: ui::Shown::default(),
            decal_selection: ui::Selection::default(),
            decals_in_front: false,
            music_filter: String::new(),
            music_selection: ui::Selection::default(),
            pending_delete: None,
            pending_packages: Vec::new(),
            pending_confirm: None,
            pending_launch: false,
            pending_close: false,
            music_keys: false,
            close_confirmed: false,
            busy: None,
            reading: None,
            game_version: None,
            compatibility_mode: false,
            code_mods_off: false,
            compat_details: false,
            mp_reference: None,
            multiplayer: ui::MultiplayerPane::default(),
            duplicates: BTreeSet::new(),
            limits: None,
            settings_open: false,
            export: None,
            delete_all: None,
            import: None,
            version_presses: 0,
            #[cfg(not(test))]
            agent_access: Access::default(),
            // No test may reach the player's own permission.
            #[cfg(test)]
            agent_access: Access::at(r"Software\NDIVModManagerTest\unset"),
            scripts: Scripts::default(),
            code: Default::default(),
            pending_script: None,
            deployed: Vec::new(),
            by_hand: Vec::new(),
        };
        app.read_game_version();
        app.refresh();
        app.recover();
        app.restore_links();
        app
    }

    /// Whether to ask about sharing. Not over a config.json that cannot be read: it may hold the
    /// answer.
    fn asks_telemetry(&self) -> bool {
        self.telemetry.available()
            && self.session.config_read
            && self.session.config.telemetry.is_none()
    }

    /// Takes the player's answer. Sharing starts only once it is saved, and stops in any case.
    fn set_telemetry(&mut self, on: bool) {
        let before = self.session.config.telemetry.clone();
        let answer = if on {
            Sharing::On {
                id: sentry::types::random_uuid().to_string(),
            }
        } else {
            self.telemetry.stop();
            Sharing::Off
        };
        let saved = self.session.lock().and_then(|mut session| {
            session.config.telemetry = Some(answer);
            session.save_config()
        });
        if let Err(e) = saved {
            if on {
                self.session.config.telemetry = before;
            }
            return self.fail(e);
        }
        self.telemetry.apply(self.session.config.telemetry.as_ref());
    }

    /// Counts the install once the game folder is known, or on `closing` without one.
    fn describe_setup(&mut self, closing: bool) {
        let game_version = match &self.session.config.game_dir {
            Some(_) => self.game_version.as_deref().unwrap_or("unknown"),
            None if closing => "no_folder",
            None => return,
        };
        self.telemetry.setup(&telemetry::Setup {
            game_version,
            language: text::lang().code(),
            mod_editor: self.session.config.mod_editor,
            mods: self.mods.len(),
            pilots: self.pilot_list.len(),
            user_files: self.translation_list.len() + self.music_list.len() + self.decal_list.len(),
        });
    }

    fn recover(&mut self) {
        let rolled = self.session.lock().map(|session| session.recover());
        let rolled = match rolled {
            Ok(rolled) => rolled,
            Err(e) => return self.fail(e),
        };
        for rolled in rolled {
            match rolled {
                Ok(names) if !names.is_empty() => {
                    let names: Vec<_> = names.iter().map(|n| self.entry_label(n)).collect();
                    self.note(text::rolled_back(&names.join(", ")));
                }
                Ok(_) => {}
                Err(e) => self.fail(e),
            }
        }
    }

    fn restore_links(&mut self) {
        let running = self.session.game_running();
        self.restore_links_unless(running);
    }

    /// Says what restoring the links into a changed game folder did, or what it waits for.
    fn restore_links_unless(&mut self, running: bool) {
        match self.session.lock().map(|mut s| s.restore_links(running)) {
            Err(e) => self.fail(e),
            Ok(Restore::Settled) => {}
            Ok(Restore::Waiting { pilots, files }) => {
                if pilots + files > 0 {
                    self.note_once(text::restore_waiting(pilots, files));
                }
            }
            Ok(Restore::Unreachable { pilots, files }) => {
                self.note_once(text::restore_unreachable(pilots, files));
            }
            Ok(Restore::Ran(report)) => {
                for name in &report.refused {
                    self.fail(text::not_restored(name));
                }
                for name in &report.gone {
                    self.fail(text::restore_gone(name));
                }
                for (name, why) in &report.failed {
                    self.fail(format!("{name}: {why}"));
                }
                for e in &report.errors {
                    self.fail(e);
                }
                if report.pilots + report.files > 0 {
                    self.note(text::links_restored(report.pilots, report.files));
                }
                if let Some((pilots, files)) = report.away {
                    self.note_once(text::restore_unreachable(pilots, files));
                }
                self.refresh_pilots();
                self.refresh_user_files();
            }
        }
    }

    /// Whether `ndivmm-cli` may be used on this manager folder and the game folder in use.
    fn agents_allowed(&self) -> bool {
        let session = &self.session;
        self.agent_access
            .allows(&session.exe_dir, session.config.game_dir.as_deref())
    }

    /// Only a player who has unlocked the Mod Editor is offered this.
    fn set_agent_access(&mut self, on: bool) {
        let dir = &self.session.exe_dir;
        let done = match &self.session.config.game_dir {
            Some(game) if on && self.session.config.mod_editor => {
                self.agent_access.allow(dir, game)
            }
            _ if on => return,
            _ => self.agent_access.revoke(dir),
        };
        if let Err(e) = done {
            self.fail(e);
        }
    }

    fn note_once(&mut self, message: String) {
        if self.messages.last() != Some(&message) {
            self.note(message);
        }
    }

    fn fail(&mut self, e: impl std::fmt::Display) {
        log::error!("{e}");
        self.report(e.to_string(), None);
    }

    /// `fail` for a file that could not be added: the window leads with its name.
    fn fail_add(&mut self, path: &Path, e: ndiv_mod_manager::Error) {
        log::error!("{}: {e}", path.display());
        let message = e.not_added(&short_name(path));
        let detail = Some(e.to_string()).filter(|detail| *detail != message);
        self.report(message, detail);
    }

    fn report(&mut self, message: String, detail: Option<String>) {
        self.errors.push(Problem {
            tab: self.tab,
            in_settings: self.settings_open,
            message,
            detail,
        });
    }

    /// Whether `problem` belongs to what is in front: the settings, or else the tab.
    fn shows(&self, problem: &Problem) -> bool {
        if self.settings_open {
            problem.in_settings
        } else {
            !problem.in_settings && problem.tab == self.tab
        }
    }

    fn problems_here(&self) -> impl Iterator<Item = &Problem> {
        self.errors.iter().filter(|problem| self.shows(problem))
    }

    /// Drops the errors in front. The others wait on their own tabs.
    fn clear_errors(&mut self) {
        let mut errors = std::mem::take(&mut self.errors);
        errors.retain(|problem| !self.shows(problem));
        self.errors = errors;
    }

    /// Changes the config as it is on disk now, and saves it.
    fn change_config(&mut self, change: impl FnOnce(&mut Config)) {
        let saved = self.session.lock().and_then(|mut session| {
            change(&mut session.config);
            session.save_config()
        });
        if let Err(e) = saved {
            self.fail(e);
        }
    }

    /// Changes the profiles as they are on disk now, and saves them. `change` returns whether
    /// there is anything to take over.
    fn change_profiles(
        &mut self,
        change: impl FnOnce(&mut Profiles) -> Result<bool, &'static str>,
    ) {
        let changed = self.session.lock().and_then(|mut session| {
            let Some(profiles) = &mut session.profiles else {
                return Ok(Ok(false));
            };
            let changed = change(profiles);
            if matches!(changed, Ok(true)) {
                session.save_profiles()?;
            }
            Ok(changed)
        });
        match changed {
            Ok(Ok(true)) => self.on_profile_changed(),
            Ok(Ok(false)) => {}
            Ok(Err(why)) => self.fail(why),
            Err(e) => self.fail(e),
        }
    }

    /// Takes over the ticks of the profile that has just become active.
    fn on_profile_changed(&mut self) {
        let Some(profiles) = &self.session.profiles else {
            return;
        };
        let name = profiles.active().to_owned();
        let on = profiles.enabled().len();
        self.waiting.retain(|id| profiles.enabled().contains(id));
        self.refresh();
        let s = if on == 1 { "" } else { "s" };
        self.note(text::profile_applied(&name, on, s));
    }

    fn select_profile(&mut self, name: &str) {
        self.change_profiles(|profiles| Ok(profiles.select(name)));
    }

    /// The profile dialog's confirm button. Rename and delete act on the profile the dialog was
    /// opened for, even if another process has switched to a different one since.
    fn confirm_profile(&mut self) {
        let Some(dialog) = self.profile_dialog.take() else {
            return;
        };
        let asked = std::mem::take(&mut self.profile_dialog_for);
        self.change_profiles(|profiles| match dialog {
            ProfileDialog::New(name) => profiles.create(&name).map(|()| true),
            ProfileDialog::Rename(name) => profiles.rename_named(&asked, &name),
            ProfileDialog::Delete => Ok(profiles.delete_named(&asked)),
        });
    }

    fn change_folders(&mut self, change: impl FnOnce(&mut Folders)) {
        let changed = self
            .session
            .lock()
            .and_then(|mut session| session.change_folders(change));
        if let Err(e) = changed {
            self.fail(e);
        }
    }

    fn change_pilot_folders(&mut self, change: impl FnOnce(&mut Folders)) {
        let changed = self
            .session
            .lock()
            .and_then(|mut session| session.change_pilot_folders(change));
        if let Err(e) = changed {
            self.fail(e);
        }
    }

    /// Asks before auto categorize moves anything.
    fn ask_sort(&mut self) {
        let Some(folders) = &self.session.folders else {
            return;
        };
        let plan = folders::plan(&self.mods, &self.collections, folders);
        if plan.is_empty() {
            self.note(text::nothing_to_categorize().to_string());
        } else {
            self.folder_dialog = Some((FolderKind::Mods, FolderDialog::Sort(plan)));
        }
    }

    fn confirm_folder(&mut self) {
        let Some((kind, dialog)) = self.folder_dialog.take() else {
            return;
        };
        match kind {
            FolderKind::Mods => match dialog {
                FolderDialog::New { name, ids } => {
                    self.unfolded_folders.insert(name.trim().to_owned());
                    self.change_folders(|folders| {
                        let name = folders.create(&name);
                        folders.file(&ids, Some(&name));
                    });
                }
                FolderDialog::Rename { from, to } => {
                    if self.unfolded_folders.remove(&from) {
                        self.unfolded_folders.insert(to.trim().to_owned());
                    }
                    // Another process may have taken the name since the dialog was drawn.
                    self.change_folders(|folders| {
                        if let Ok(to) = folders.check_name(&to, Some(&from)) {
                            folders.rename(&from, &to);
                        }
                    });
                }
                FolderDialog::Delete(name) => self.change_folders(|folders| folders.delete(&name)),
                FolderDialog::Sort(plan) => self.change_folders(|folders| folders.apply(&plan)),
            },
            FolderKind::Pilots => match dialog {
                FolderDialog::New { name, ids } => {
                    self.pilot_unfolded_folders.insert(name.trim().to_owned());
                    self.change_pilot_folders(|folders| {
                        let name = folders.create(&name);
                        folders.file(&ids, Some(&name));
                    });
                }
                FolderDialog::Rename { from, to } => {
                    if self.pilot_unfolded_folders.remove(&from) {
                        self.pilot_unfolded_folders.insert(to.trim().to_owned());
                    }
                    self.change_pilot_folders(|folders| {
                        if let Ok(to) = folders.check_name(&to, Some(&from)) {
                            folders.rename(&from, &to);
                        }
                    });
                }
                FolderDialog::Delete(name) => {
                    self.change_pilot_folders(|folders| folders.delete(&name));
                }
                FolderDialog::Sort(_) => {}
            },
        }
    }

    fn refresh(&mut self) {
        if let Some(reading) = &mut self.reading {
            reading.outdated = true;
        }
        // Lasts for the whole refresh.
        let mut _seen = None;
        match self.session.scan() {
            Ok(mut scan) => {
                _seen = Some(scan.seen());
                self.mods = scan.mods;
                self.versions = scan.versions;
                self.duplicates = scan.duplicates;
                for p in scan.problems {
                    log::warn!("store: {p}");
                }
            }
            Err(e) => self.fail(e),
        }
        self.switches = game::mod_switches(&game::settings_text());
        let manifests: Vec<_> = self.mods.iter().map(|m| &m.manifest).collect();
        self.collections = collection::collections(&manifests);
        let on: Vec<&StoreMod> = self
            .mods
            .iter()
            .filter(|m| self.session.enabled().contains(&m.manifest.id))
            .collect();
        match conflict::analyze(&on, &self.switches) {
            Ok(mut c) => {
                conflict::name_items(&mut c, &on, self.session.config.game_dir.as_deref());
                self.conflicts = c;
            }
            Err(e) => self.fail(e),
        }
        self.refresh_load_order();
        self.refresh_deployed();
        self.refresh_unmet();
        self.refresh_pilots();
        self.refresh_user_files();
        self.refresh_scripts();
        self.refresh_code_mods();
        self.sync_editor();
        self.multiplayer.forget();
    }

    fn refresh_load_order(&mut self) {
        self.load_order = self.session.load_order(&self.mods);
    }

    fn refresh_unmet(&mut self) {
        self.unmet = self.session.unmet(&self.mods, &self.deployed);
    }

    /// Reads `override.cfg` beside the game and the scripts it loads. A script that is on and
    /// was never seen for this game folder already runs, so its files are recorded unasked.
    fn refresh_scripts(&mut self) {
        let game_dir = self.session.config.game_dir.clone();
        let Some(game_dir) = game_dir.filter(|d| game::is_game_dir(d)) else {
            self.scripts = Scripts::default();
            return;
        };
        let (bytes, found) = self.session.scripts().unwrap_or_else(|e| {
            log::warn!("{}: {e}", override_cfg::OVERRIDE_FILE);
            Default::default()
        });
        let mut first_seen = Vec::new();
        let rows = found
            .into_iter()
            .map(|script| {
                let ScriptStatus {
                    entry,
                    print,
                    allowed,
                } = script;
                let badge = match &print {
                    _ if !entry.on => Badge::Off,
                    _ if block::replaces_game(&entry.name) => Badge::ReplacesGame,
                    Some(p) if p.missing => Badge::Missing,
                    Some(p) if allowed.as_ref().is_some_and(|hash| *hash != p.hash) => {
                        Badge::Changed
                    }
                    _ => Badge::RunsCode,
                };
                let hash = print.map(|p| p.hash);
                if entry.on
                    && allowed.is_none()
                    && let Some(hash) = &hash
                {
                    first_seen.push((entry.name.clone(), hash.clone()));
                }
                let last = entry.targets.last().map(String::as_str);
                let xinba = xinba::starts_scripts(last, |file| game_dir.join(file).is_file());
                ScriptRow {
                    entry,
                    badge,
                    hash,
                    xinba,
                }
            })
            .collect();
        self.scripts = Scripts { bytes, rows };
        let players = self.session.players_override(&self.scripts.bytes);
        let known = self.session.config.scripts_off.get(&game_dir);
        let same = known.map_or_else(
            || override_cfg::off_lines(&players, &OffLines::new()).is_empty(),
            |known| override_cfg::off_lines(&players, known) == *known,
        );
        // A config.json that could not be read is not written over unasked.
        if first_seen.is_empty() && same || !self.session.config_read {
            return;
        }
        let saved = self.session.lock().and_then(|mut session| {
            let off = session.config.scripts_off.entry(game_dir.clone());
            let off = off.or_default();
            *off = override_cfg::off_lines(&players, off);
            let allowed = session.config.script_hashes.entry(game_dir).or_default();
            for (name, hash) in first_seen {
                allowed.entry(name).or_insert(hash);
            }
            session.save_config()
        });
        if let Err(e) = saved {
            log::warn!("scripts: {e}");
        }
    }

    /// A script's box. Off is written at once; on only asks.
    fn toggle_script(&mut self, name: &str) {
        self.clear_errors();
        if self.session.game_running() {
            self.fail(text::running_no_script_change());
            return self.refresh_scripts();
        }
        let now = self
            .session
            .config
            .game_dir
            .as_deref()
            .and_then(|dir| override_cfg::read(dir).ok());
        if now.as_ref() != Some(&self.scripts.bytes) {
            self.fail(text::override_changed());
            return self.refresh_scripts();
        }
        let Some(row) = self.scripts.rows.iter().find(|r| r.entry.name == name) else {
            return;
        };
        if !row.entry.switchable {
            return;
        }
        if !row.entry.on {
            return self.ask_script(name, true);
        }
        let written = self
            .session
            .lock()
            .and_then(|s| s.switch_script(&self.scripts.bytes, name, false));
        if let Err(e) = written {
            self.fail(e);
        }
        self.refresh_scripts();
    }

    fn ask_script(&mut self, name: &str, turn_on: bool) {
        let Some(game_dir) = self.session.config.game_dir.clone() else {
            return;
        };
        self.pending_script = self
            .scripts
            .rows
            .iter()
            .find(|r| r.entry.name == name)
            .map(|row| PendingScript {
                game_dir,
                name: name.to_owned(),
                label: row.entry.name.clone(),
                path: row.entry.targets.last().cloned().unwrap_or_default(),
                bytes: self.scripts.bytes.clone(),
                hash: row.hash.clone(),
                turn_on,
            });
    }

    /// The player allowed the script the dialog asked about.
    fn confirm_script(&mut self) {
        let Some(asked) = self.pending_script.take() else {
            return;
        };
        self.clear_errors();
        if self.session.config.game_dir.as_ref() != Some(&asked.game_dir) {
            return;
        }
        if asked.turn_on {
            // Against the bytes the dialog was opened on, however often the list was read since.
            let written = self
                .session
                .lock()
                .and_then(|s| s.switch_script(&asked.bytes, &asked.name, true));
            if let Err(e) = written {
                self.fail(e);
                return self.refresh_scripts();
            }
        }
        self.change_config(|config| {
            let allowed = config.script_hashes.entry(asked.game_dir).or_default();
            match asked.hash {
                Some(hash) => allowed.insert(asked.name, hash),
                None => allowed.remove(&asked.name),
            };
        });
        self.refresh_scripts();
    }

    /// Dates the mods, pilots, translations and songs seen for the first time.
    fn record_added(&mut self) {
        // Under the lock, so that dates another process has recorded are kept.
        let mut session = match self.session.lock() {
            Ok(session) => session,
            Err(e) => return log::warn!("dates added: {e}"),
        };
        let Some(added) = &mut session.added else {
            return;
        };
        let mut changed = false;
        for m in &self.mods {
            changed |= added::record(&mut added.mods, &m.manifest.id, &m.path);
        }
        for p in &self.pilot_list {
            changed |= added::record(&mut added.pilots, &p.name.to_lowercase(), &p.path);
        }
        for l in &self.translation_list {
            changed |= added::record(&mut added.localizations, &l.key(), &l.path);
        }
        for m in &self.music_list {
            changed |= added::record(&mut added.music, &m.key(), &m.path);
        }
        for d in &self.decal_list {
            changed |= added::record(&mut added.decals, &d.key(), &d.path);
        }
        if changed && let Err(e) = session.save_added() {
            drop(session);
            self.fail(e);
        }
    }

    /// The Refresh button: reads the game, mods, pilots and user files folders again. It links
    /// and unlinks nothing.
    fn refresh_all(&mut self) {
        self.errors.clear();
        let previous_game_dir = self.session.config.game_dir.clone();
        if !self
            .session
            .config
            .game_dir
            .as_deref()
            .is_some_and(game::is_game_dir)
        {
            self.session.config.game_dir = game::detect_game_dir(&self.session.exe_dir);
        }
        if self.session.config.game_dir != previous_game_dir {
            self.pending_script = None;
        }
        self.read_game_version();
        self.running = self.session.game_running();
        self.restore_links_unless(self.running);
        self.refresh();
        // The poll only logs these three, so that they don't repeat on screen.
        if let Err(e) = self.try_refresh_deployed() {
            self.fail(e);
        }
        if let Err(e) = self.try_refresh_pilots() {
            self.fail(e);
        }
        if let Err(e) = self.try_refresh_user_files() {
            self.fail(e);
        }
        if self.watcher.is_none() {
            self.restart_watch();
        }
        if self.errors.is_empty() {
            self.note(text::refreshed(
                self.mods.len(),
                self.deployed.len(),
                self.pilot_list.len(),
            ));
        }
    }

    /// The game adds pilots too, so this also runs on every poll. A failure is logged, not shown,
    /// so that it does not repeat on screen.
    fn refresh_pilots(&mut self) {
        if let Err(e) = self.try_refresh_pilots() {
            log::warn!("pilots: {e}");
        }
    }

    fn try_refresh_pilots(&mut self) -> ndiv_mod_manager::Result<()> {
        // A check that started before now would bring back the old lists.
        self.check = None;
        self.pilot_list = match self.session.pilots() {
            Some(p) => p.list()?,
            None => Vec::new(),
        };
        self.record_added();
        self.sync_pane();
        Ok(())
    }

    /// Like `refresh_pilots`: the player can put files in the game's folder by hand.
    fn refresh_user_files(&mut self) {
        if let Err(e) = self.try_refresh_user_files() {
            log::warn!("user files: {e}");
        }
    }

    fn try_refresh_user_files(&mut self) -> ndiv_mod_manager::Result<()> {
        self.check = None;
        let shelves: Vec<_> = self.session.shelves().collect();
        self.show_user_files(poll::list_user_files(&shelves)?);
        self.record_added();
        Ok(())
    }

    fn show_user_files(&mut self, files: poll::UserFiles) {
        self.translation_list = files.translations;
        self.music_list = files.music;
        self.decal_list = files.decals;
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        self.last_poll = Instant::now();
        self.follow_outside_changes(ctx);
        self.check = Some(poll::start(
            self.session.pilots(),
            self.session.shelves().collect(),
            self.session.config.game_dir.clone(),
            ctx.clone(),
        ));
    }

    fn finish_check(&mut self) {
        let Some(check) = &self.check else {
            return;
        };
        let checked = match check.try_recv() {
            Ok(checked) => checked,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => return self.check = None,
        };
        self.check = None;
        match checked.pilots {
            Ok(pilots) => self.pilot_list = pilots,
            Err(e) => log::warn!("pilots: {e}"),
        }
        match checked.files {
            Ok(files) => self.show_user_files(files),
            Err(e) => log::warn!("user files: {e}"),
        }
        self.record_added();
        self.sync_pane();
        // The game may have started since the worker looked, so a deploy looks again.
        let running = checked.running || (self.may_deploy() && self.session.game_running());
        self.auto_sync(running);
        self.refresh_scripts();
        if checked.switches != self.switches {
            self.refresh();
        }
    }

    /// Whether `auto_sync` has anything to put into the game, if it is closed.
    fn may_deploy(&self) -> bool {
        let config = &self.session.config;
        config.game_dir.is_some()
            && (!self.waiting.is_empty()
                || !self.pending_music.is_empty()
                || config.linked_game_dir != config.game_dir)
    }

    /// Ticks or unticks files in one panel of the User files page.
    fn set_user_files(&mut self, kind: FileKind, keys: &[String], on: bool) {
        self.clear_errors();
        self.restore_links();
        let list = match kind {
            FileKind::Translation => &self.translation_list,
            FileKind::Music => &self.music_list,
            FileKind::Decal => &self.decal_list,
        };
        let asked: Vec<UserFile> = list
            .iter()
            .filter(|l| keys.contains(&l.key()))
            .cloned()
            .collect();
        let outcome = match self
            .session
            .lock()
            .and_then(|s| s.set_user_files(&asked, on))
        {
            Ok(outcome) => outcome,
            Err(e) => return self.fail(e),
        };
        for e in &outcome.errors {
            self.fail(e);
        }
        let done = outcome.done.len();
        if done > 0 {
            self.note(match (kind, on) {
                (FileKind::Translation, true) => text::translations_in(done),
                (FileKind::Translation, false) => text::translations_out(done),
                (FileKind::Music, true) => text::music_in(done),
                (FileKind::Music, false) => text::music_out(done),
                (FileKind::Decal, true) => text::decals_in(done),
                (FileKind::Decal, false) => text::decals_out(done),
            });
        }
        self.refresh_user_files();
    }

    /// Moves songs to the folder the game plays at `place`.
    fn move_music(&mut self, keys: &[String], place: MusicPlace) {
        self.clear_errors();
        self.restore_links();
        let moving: Vec<UserFile> = self
            .music_list
            .iter()
            .filter(|l| keys.contains(&l.key()))
            .cloned()
            .collect();
        let outcome = match self
            .session
            .lock()
            .and_then(|mut s| s.move_music(&moving, place))
        {
            Ok(outcome) => outcome,
            Err(e) => return self.fail(e),
        };
        for e in &outcome.errors {
            self.fail(e);
        }
        if !outcome.done.is_empty() {
            self.note(text::songs_moved(outcome.done.len(), ui::place_name(place)));
        }
        self.refresh_user_files();
    }

    fn delete_user_files(&mut self, items: &[DeleteItem]) {
        let targets: Vec<UserFile> = self
            .translation_list
            .iter()
            .chain(&self.music_list)
            .chain(&self.decal_list)
            .filter(|f| items.iter().any(|i| i.key == f.key()))
            .cloned()
            .collect();
        let outcome = match self
            .session
            .lock()
            .and_then(|mut s| s.delete_user_files(&targets))
        {
            Ok(outcome) => outcome,
            Err(e) => return self.fail(e),
        };
        for e in &outcome.errors {
            self.fail(e);
        }
        let music = targets
            .iter()
            .filter(|f| f.kind == FileKind::Music && outcome.done.contains(&f.key()))
            .count();
        let decals = targets
            .iter()
            .filter(|f| f.kind == FileKind::Decal && outcome.done.contains(&f.key()))
            .count();
        let translations = outcome.done.len() - music - decals;
        self.refresh_user_files();
        if translations > 0 {
            self.note(text::deleted_translations(translations));
        }
        if music > 0 {
            self.note(text::deleted_music(music));
        }
        if decals > 0 {
            self.note(text::deleted_decals(decals));
        }
    }

    /// Copies a dropped translation, song or decal into the User Dropbox folder. A new song or
    /// decal is switched on straight away, or queued for when the game closes.
    fn add_user_file(&mut self, path: &Path) {
        self.restore_links();
        let (place, outcome) = match self
            .session
            .lock()
            .and_then(|s| s.add_user_file(&self.music_list, path))
        {
            Ok(added) => added,
            Err(e) => {
                self.fail_add(path, e);
                return self.refresh_user_files();
            }
        };
        match outcome {
            AddOutcome::TranslationAdded(added) => {
                self.note(text::added_translation(&added.name));
            }
            AddOutcome::TranslationUpdated { file, .. } => {
                self.note(text::updated_file(&file.name));
            }
            AddOutcome::AddedAndOn(added) => {
                self.note(text::added_music(&added.name));
            }
            AddOutcome::AddedWaiting(added) => {
                self.pending_music.insert((place, added.name.clone()));
                self.note(text::added_music_waiting(&added.name));
            }
            AddOutcome::UpdatedRelinked(added) | AddOutcome::UpdatedOff(added) => {
                self.note(text::updated_file(&added.name));
            }
            AddOutcome::UpdatedWaiting(added) => {
                self.pending_music.insert((place, added.name.clone()));
                self.note(text::updated_file(&added.name));
            }
        }
        self.refresh_user_files();
    }

    /// Switches on songs dropped (or updated) while the game was running. Called from the poll;
    /// a name whose library file is gone is skipped.
    fn try_switch_pending_music(&mut self) {
        if self.pending_music.is_empty() || self.running || self.session.config.game_dir.is_none() {
            return;
        }
        let switched = self
            .session
            .lock()
            .map(|session| session.switch_on_songs(&self.pending_music));
        let outcome = match switched {
            Ok(outcome) => outcome,
            // Kept for the next poll.
            Err(e) => return self.note_once(e.to_string()),
        };
        self.pending_music.clear();
        for e in &outcome.errors {
            self.fail(e);
        }
        if !outcome.done.is_empty() {
            let decals = outcome
                .done
                .iter()
                .filter(|n| dropbox::kind_of(Path::new(n)) == Some(FileKind::Decal))
                .count();
            if outcome.done.len() > decals {
                self.note(text::music_in(outcome.done.len() - decals));
            }
            if decals > 0 {
                self.note(text::decals_in(decals));
            }
        }
        self.refresh_user_files();
    }

    fn set_user_dropbox_source(&mut self, source: Option<PathBuf>) {
        let in_game = self
            .session
            .config
            .game_dir
            .as_deref()
            .map(game::translations_dir);
        if source.is_some() && source == in_game {
            return self.fail(text::games_own_dropbox_folder());
        }
        self.change_config(|config| config.user_dropbox_source = source);
        self.refresh_user_files();
    }

    fn sync_pane(&mut self) {
        if let Some(ctx) = &self.ctx {
            self.pane.sync(&self.pilot_list, ctx);
        }
    }

    fn save_pilot(&mut self) {
        self.clear_errors();
        let Some(key) = self.pane.selected.clone() else {
            return;
        };
        let Some((opened, edits)) = self.pane.draft(&key) else {
            return;
        };
        let (opened, edits) = (opened.clone(), edits.clone());
        let saved = self
            .session
            .lock()
            .and_then(|s| s.set_pilot(&key, &opened, &edits));
        match saved {
            Ok(()) => {
                self.pane.discard_draft(&key);
                self.note(text::saved_pilot(&key));
            }
            Err(e @ ndiv_mod_manager::Error::ChangedOnDisk { .. }) => {
                self.fail(format!("{e}\n{}", text::read_again()));
                self.refresh_pilots();
                return self.pane.rebase_draft(&key);
            }
            Err(e) => self.fail(e),
        }
        self.refresh_pilots();
    }

    /// Until the Mod Editor has been opened, only lists what the mods list asks about.
    fn sync_editor(&mut self) {
        if !self.editor.opened() {
            self.editor
                .list(&self.mods, self.session.config.game_dir.as_deref());
            return;
        }
        let backups = self.session.backups();
        self.editor.sync(
            &self.mods,
            &backups,
            self.session.config.game_dir.as_deref(),
        );
    }

    /// The Mod Editor is on screen. The first time, its mods are read on another thread.
    fn visit_editor(&mut self, ctx: &egui::Context) {
        if !self.editor.opened() && self.reading.is_none() {
            self.read_for_editor(None, ctx);
        }
    }

    /// Reads for the Mod Editor on another thread, and then shows the mod `show`.
    fn read_for_editor(&mut self, show: Option<String>, ctx: &egui::Context) {
        let mut then = self.wanted();
        then.editor = true;
        then.show = show;
        self.read_then(then, ctx);
    }

    /// What is already to be done once the read under way ends.
    fn wanted(&self) -> reading::Then {
        let reading = self.reading.as_ref();
        reading.map_or_else(Default::default, |r| r.then.clone())
    }

    /// Reads the mods on another thread and then does `then`. A read under way does for it,
    /// unless the Mod Editor now needs more than that one reads.
    fn read_then(&mut self, then: reading::Then, ctx: &egui::Context) {
        match &mut self.reading {
            Some(reading) if reading.for_editor || !then.editor => reading.then = then,
            _ => self.reading = Some(reading::Reading::start(self, then, ctx.clone())),
        }
    }

    fn show_in_editor(&mut self, mod_id: &str) {
        let backups = self.session.backups();
        self.editor.show_mod(mod_id, &self.mods, &backups);
        if let Some(item) = self.editor.selected.clone() {
            self.follow_editor_item(&item);
        }
    }

    /// The Refresh button. Reads the mods on another thread, so that the window keeps
    /// drawing, and then does the rest of `refresh_all`.
    fn ask_refresh(&mut self, ctx: &egui::Context) {
        let mut then = self.wanted();
        then.refresh = true;
        self.read_then(then, ctx);
    }

    fn finish_reading(&mut self) {
        // Refreshing would wait for the lock that an import or a removal holds.
        if self.import.is_some() || self.delete_all.is_some() {
            return;
        }
        let Some((then, editor)) = self.reading.as_ref().and_then(reading::Reading::poll) else {
            return;
        };
        let outdated = self.reading.take().is_some_and(|r| r.outdated);
        if let Some(read) = editor {
            self.editor.adopt(read);
        }
        if then.refresh {
            self.refresh_all();
        }
        if then.editor {
            // Opens it here if the thread could not.
            self.open_editor();
            // The mods were refreshed while the thread was reading them.
            if outdated {
                self.sync_editor();
            }
            if let Some(id) = then.show.filter(|_| self.tab == Tab::Editor) {
                self.show_in_editor(&id);
            }
        }
    }

    /// The first time the Mod Editor is needed, reads what its page shows.
    fn open_editor(&mut self) {
        let backups = self.session.backups();
        self.editor.open_page(
            &self.mods,
            &backups,
            self.session.config.game_dir.as_deref(),
        );
    }

    /// Ctrl+Z and redo belong to the Mod Editor only, and not while a dialog is over it. A focused
    /// text field keeps its own undo, which knows where the cursor is.
    fn editor_shortcuts_enabled(&self, ctx: &egui::Context) -> bool {
        self.tab == Tab::Editor
            && !ctx.text_edit_focused()
            && self.pending_delete.is_none()
            && self.pending_packages.is_empty()
            && self.pending_confirm.is_none()
            && !self.pending_launch
            && !self.pending_close
            && self.pending_script.is_none()
            && self.profile_dialog.is_none()
            && self.folder_dialog.is_none()
            && self.new_mod.is_none()
            && self.editor.replace.dialog.is_none()
            && !self.settings_open
            && !self.conflicts_open
            && self.export.is_none()
            && self.import.is_none()
            && self.delete_all.is_none()
    }

    fn ask_delete_all(&mut self) {
        if self.export.is_some() || self.import.is_some() {
            return;
        }
        self.settings_open = false;
        self.version_presses = 0;
        if removal::game_running(&self.session) {
            return self.fail(Error::GameRunning(text::delete_close_game()));
        }
        match removal::preview(&self.session) {
            Ok(preview) => self.delete_all = Some(ui::DeleteDialog::ask(preview)),
            Err(e) => self.fail(e),
        }
    }

    /// Removes the manager from the game, and with `Level::Everything` deletes its data.
    fn delete_all(&mut self, level: Level) {
        // Neither may hold a folder or file that is to go.
        self.watcher = None;
        self.player.stop();
        let done = self
            .session
            .lock()
            .and_then(|mut session| session.delete_all(level, &self.agent_access));
        match done {
            Ok(report) => {
                self.waiting.clear();
                self.pending_music.clear();
                let dialog = ui::DeleteDialog::Done { level, report };
                let erased = dialog.erased();
                self.delete_all = Some(dialog);
                if erased {
                    self.telemetry.stop();
                    return;
                }
            }
            Err(e) => {
                self.delete_all = None;
                self.fail(e);
            }
        }
        self.refresh();
        self.refresh_deployed();
        self.refresh_pilots();
        self.refresh_user_files();
        self.restart_watch();
    }

    fn ask_export(&mut self) {
        let now = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
        let picked = rfd::FileDialog::new()
            .add_filter("zip", &["zip"])
            .set_file_name(format!("ndiv-mods-backup-{now}.zip"))
            .save_file();
        if let Some(path) = picked {
            self.start_export(path);
        }
    }

    /// Writes everything the manager holds for the player to `dest`, on a thread of its own.
    fn start_export(&mut self, dest: PathBuf) {
        if self.export.is_some() || self.import.is_some() {
            return;
        }
        match self
            .session
            .lock()
            .and_then(|s| ExportSource::from_session(&s))
        {
            Ok(source) => {
                self.settings_open = false;
                self.version_presses = 0;
                let running = ui::Job::start(move |step| export::write(&source, &dest, step));
                self.export = Some(ui::ExportJob::Running(running));
            }
            Err(e) => self.fail(e),
        }
    }

    /// Takes over the result of an export that has ended.
    fn follow_export(&mut self, ctx: &egui::Context) {
        let running = match self.export.take() {
            Some(ui::ExportJob::Running(running)) if running.is_finished() => running,
            other => {
                if matches!(other, Some(ui::ExportJob::Running(_))) {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                self.export = other;
                return;
            }
        };
        match running.finish() {
            Ok(Some(report)) => {
                self.export = Some(ui::ExportJob::Done(report));
            }
            Ok(None) => self.note(text::export_cancelled().into()),
            Err(e) => self.fail(e),
        }
    }

    fn ask_import(&mut self) {
        let picked = rfd::FileDialog::new()
            .add_filter("zip", &["zip"])
            .pick_file();
        if let Some(path) = picked {
            self.open_import(&path);
        }
    }

    /// Checks the export at `path`, then asks where it should go.
    fn open_import(&mut self, path: &Path) {
        if self.export.is_some() || self.import.is_some() || self.delete_all.is_some() {
            return;
        }
        let archive = match import::inspect(path) {
            Ok(archive) => archive,
            Err(e) => return self.refuse_import(e),
        };
        self.settings_open = false;
        self.version_presses = 0;
        let name = self
            .session
            .profiles
            .as_ref()
            .map_or_else(String::new, |p| {
                import::free_profile_name(p, text::import_profile_default())
            });
        self.import = Some(ui::ImportJob::Asking(Box::new(ui::ImportQuestion {
            archive,
            new_profile: false,
            name,
        })));
    }

    fn refuse_import(&mut self, why: impl std::fmt::Display) {
        self.fail(text::import_refused(&why.to_string()));
    }

    /// Unpacks the export beside the library, on a thread of its own.
    fn start_import(&mut self) {
        let asking = match self.import.take() {
            Some(ui::ImportJob::Asking(asking)) => asking,
            other => return self.import = other,
        };
        self.errors.clear();
        let target = asking.target();
        match self
            .session
            .lock()
            .and_then(|s| Destination::from_session(&s))
        {
            Ok(to) => {
                let archive = asking.archive;
                let running = ui::Job::start(move |step| {
                    import::stage(archive, &to, import::free_space, step)
                });
                self.import = Some(ui::ImportJob::Running(running, target));
            }
            Err(e) => self.refuse_import(e),
        }
    }

    /// Puts an unpacked export into the library once its thread has ended.
    fn follow_import(&mut self, ctx: &egui::Context) {
        let (running, target) = match self.import.take() {
            Some(ui::ImportJob::Running(running, target)) if running.is_finished() => {
                (running, target)
            }
            other => {
                if matches!(other, Some(ui::ImportJob::Running(..))) {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                self.import = other;
                return;
            }
        };
        let done = running.finish().and_then(|staged| {
            let Some(staged) = staged else {
                return Ok(None);
            };
            let mut session = self.session.lock()?;
            import::commit(staged, target, &mut session).map(Some)
        });
        match done {
            Ok(Some(report)) => {
                self.show_reloaded(ctx);
                self.import = Some(ui::ImportJob::Done(report));
            }
            Ok(None) => self.note(text::import_cancelled().into()),
            Err(e) => self.refuse_import(e),
        }
    }

    fn undo_item(&mut self) {
        if let Some(item) = self.editor.selected.clone() {
            self.editor.undo(&item);
        }
    }

    fn redo_item(&mut self) {
        if let Some(item) = self.editor.selected.clone() {
            self.editor.redo(&item);
        }
    }

    /// Writes the selected item's changes, or its original, into its mod.
    /// Saves what is unsaved, then makes the item as it is the one Restore original returns to.
    fn overwrite_defaults(&mut self) {
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let unsaved = self.editor.get(&item).is_some_and(|open| open.dirty())
            || self.editor.manifest_edit(&item.mod_id).is_some();
        if unsaved && !self.write_item(ItemWrite::Draft) {
            return;
        }
        match self
            .session
            .lock()
            .and_then(|s| s.backups().make_default(&item))
        {
            Ok(()) => {
                self.editor.clear_history(&item);
                self.note(text::defaults_overwritten(item.id()));
            }
            Err(e) => self.fail(e),
        }
        self.sync_editor();
    }

    /// Returns whether it was written.
    fn write_item(&mut self, what: ItemWrite) -> bool {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return false;
        };
        let Some(open) = self.editor.get(&item) else {
            return false;
        };
        // Saving an unchanged file would still lay it out again, so only a changed one is written.
        let write_file = matches!(what, ItemWrite::Original) || open.dirty();
        let opened = open.bytes.clone();
        let (new, files) = match what {
            ItemWrite::Draft => (open.doc.to_bytes(), open.files.clone()),
            ItemWrite::Original => match &open.backup {
                Backup::Edited { original } => (original.clone(), Default::default()),
                _ => return false,
            },
        };
        let edit = match what {
            ItemWrite::Draft => self.editor.manifest_edit(&item.mod_id).cloned(),
            ItemWrite::Original => None,
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            self.fail(text::not_in_folder_now(&item.mod_id));
            return false;
        };
        // Checked before anything is written: an unsaved change to another mod may have made
        // what was picked a loop.
        if let Some(after) = edit.as_ref().and_then(|e| e.requires.as_ref()) {
            let mods: Vec<&ModManifest> = self.mods.iter().map(|m| &m.manifest).collect();
            let before = &m.manifest.requires;
            if let Some(refused) = requires::refusal(&mods, &item.mod_id, before, after) {
                self.fail(match refused {
                    Refusal::Loop => text::needs_loop().into(),
                    Refusal::Full => text::needs_full(requires::MAX_REQUIRES),
                });
                return false;
            }
        }
        let name = m.manifest.name.clone();
        let locks = match what {
            ItemWrite::Draft => open.locks.clone(),
            ItemWrite::Original => Default::default(),
        };
        // The files a tree's unlocks are written to, which their own pages may be editing.
        let touched: Vec<ItemRef> = self.editor.items_at(&item.mod_id, &locks);
        if let Some(unsaved) = touched.iter().find(|i| self.editor.is_unsaved(i)) {
            self.fail(text::save_item_first(self.editor.item_name(unsaved)));
            return false;
        }
        let file = write_file.then_some((opened.as_slice(), new.as_slice(), &files));
        let tree = write_file
            && item.kind == equipment::Kind::Research
            && matches!(what, ItemWrite::Draft);
        let written = self.session.lock().and_then(|s| {
            if tree {
                s.write_tree(m, &item, (&opened, &new), &locks, edit.as_ref())
            } else {
                s.write_item(m, &item, file, edit.as_ref())
            }
        });
        let done = written.is_ok();
        match written {
            Ok(()) => {
                self.editor.forget(&item);
                for touched in &touched {
                    self.editor.forget(touched);
                }
                let saved = std::iter::once(&item)
                    .chain(&touched)
                    .map(ItemRef::id)
                    .collect::<Vec<_>>()
                    .join(", ");
                if edit.is_some() {
                    self.editor.discard_manifest_edit(&item.mod_id);
                }
                let message = match (what, write_file, edit.is_some()) {
                    (_, false, _) => text::saved_manifest(&name),
                    (ItemWrite::Draft, true, true) => {
                        text::saved_item(&text::item_and_manifest(&saved), &name)
                    }
                    (ItemWrite::Draft, true, false) => text::saved_item(&saved, &name),
                    (ItemWrite::Original, ..) => text::restored_item(item.id(), &name),
                };
                log::info!("editor: wrote {}", m.path.display());
                self.note(message);
            }
            Err(e @ ndiv_mod_manager::Error::ChangedOnDisk { .. }) => {
                self.editor.forget(&item);
                self.fail(format!("{e}\n{}", text::read_again()));
            }
            Err(e) => self.fail(e),
        }
        // The mod list shows what mod.json says, so read the mods again rather than wait for the
        // watcher.
        if edit.is_some() {
            self.refresh();
        } else {
            self.sync_editor();
        }
        done
    }

    /// Adds a patch of a game file to a mod, and selects it.
    fn add_patch(&mut self, mod_id: &str, target: &str) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_mod());
        }
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(mod_id));
        };
        let added = self.session.lock().and_then(|s| s.add_patch(m, target));
        self.show_added(added);
    }

    /// Adds a research tree to a mod, and selects it.
    fn add_research(&mut self, mod_id: &str) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_mod());
        }
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(mod_id));
        };
        let added = self.session.lock().and_then(|s| s.add_tree(m));
        self.show_added(added);
    }

    /// Takes the selected item's file out of its mod.
    fn remove_item(&mut self) {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return self.fail(text::not_in_folder_now(&item.mod_id));
        };
        let removed = self.session.lock().and_then(|s| s.remove_item(m, &item));
        if let Err(e) = removed {
            return self.fail(e);
        }
        self.model_window.stop_tool();
        self.editor.forget(&item);
        self.editor.selected = None;
        self.refresh();
    }

    fn show_added(&mut self, added: ndiv_mod_manager::Result<ItemRef>) {
        match added {
            Ok(item) => {
                self.refresh();
                self.open_editor();
                let backups = self.session.backups();
                self.editor.show(item.clone(), &self.mods, &backups);
                self.follow_editor_item(&item);
            }
            Err(e) => self.fail(e),
        }
    }

    /// Opens the replace dialog on the game's list as it is now.
    fn ask_replace(&mut self, mod_id: String) {
        self.sync_editor();
        self.editor.replace.ask(mod_id);
    }

    fn pick_replacement(&mut self) {
        let Some((mod_id, target)) = self.editor.replace.picked() else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(text::replace_menu())
            .add_filter(&target, replacement::extensions(&target))
            .pick_file()
        else {
            return;
        };
        self.editor.replace.dialog = None;
        self.add_replacement(&mod_id, &target, &path);
    }

    /// Checks the file and copies it into the mod at the game path `target`.
    fn add_replacement(&mut self, mod_id: &str, target: &str, path: &Path) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_mod());
        }
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(mod_id));
        };
        let name = m.manifest.name.clone();
        let file = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let bytes = match replacement::load(path, target) {
            Ok(bytes) => bytes,
            Err(why) => return self.fail(text::sound_refused(&file, &why)),
        };
        let replaced = self
            .session
            .lock()
            .and_then(|s| s.replace_file(m, target, bytes));
        if let Err(e) = replaced {
            return self.fail(e);
        }
        log::info!("editor: replaced {target} in {name}");
        self.player.stop();
        self.note(text::replacement_added(target, &name));
        self.refresh();
        self.editor.show_replacements(mod_id);
    }

    fn play_replacement(&mut self, mod_id: String, rel: String) {
        self.clear_errors();
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(&mod_id));
        };
        let max_megabytes = Some(replacement::MAX_FILE_BYTES / (1024 * 1024));
        let played = equipment::read_media(m, &rel)
            .map_err(|e| e.to_string())
            .and_then(|bytes| sound::read(&rel.to_ascii_lowercase(), &bytes, max_megabytes))
            .and_then(|pcm| {
                let source = SoundSource::File {
                    mod_id,
                    rel: rel.clone(),
                };
                self.player.play(source, rel.clone(), pcm)
            });
        if let Err(why) = played {
            self.fail(format!("{rel}: {why}"));
        }
    }

    fn create_mod(&mut self) {
        let Some(name) = self.new_mod.take() else {
            return;
        };
        self.clear_errors();
        let created = self.session.lock().and_then(|s| s.create_mod(&name));
        match created {
            Ok(_) => {
                self.refresh();
                self.editor.show_all();
            }
            Err(e) => self.fail(e),
        }
    }

    /// Puts a sound file the user picks on the selected gun. It reaches the mod on Save.
    fn pick_sound(&mut self, key: &str) {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let before = self.editor.draft(&item);
        let Some(path) = rfd::FileDialog::new()
            .set_title(text::choose_sound())
            .add_filter(text::sound_filter(), &sound::EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let picked = match sound::load(&path, self.limits.as_ref().map(|l| l.sound_megabytes)) {
            Ok(picked) => picked,
            Err(why) => return self.fail(text::sound_refused(&name, &why)),
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return self.fail(text::not_in_folder_now(&item.mod_id));
        };
        let Some(open) = self.editor.get_mut(&item) else {
            return;
        };
        let rel = match equipment::sound_path(m, &open.files, &name, &picked.bytes) {
            Ok(rel) => rel,
            Err(e) => return self.fail(e),
        };
        open.doc.set_sound(key, &format!("res://{rel}"));
        open.files.insert(rel, Arc::new(picked.bytes));
        let seconds = picked.seconds;
        self.note(text::sound_added(&name, seconds));
        if let Some(before) = before {
            self.editor.record_change(&item, before);
        }
    }

    /// Puts a model file the user picks on the selected gun or rack. It reaches the mod on Save.
    fn pick_model(&mut self, slot: ModelSlot) {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(text::choose_model())
            .add_filter(text::model_filter(), &tscn::EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.add_model(&item, slot, &path);
    }

    /// Checks and converts the model at `path` and holds it for `item` until Save.
    fn add_model(&mut self, item: &ItemRef, slot: ModelSlot, path: &Path) {
        let name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let loaded = tscn::load(path).and_then(|picked| match picked {
            Picked::Scene(bytes) => Ok((bytes, None)),
            Picked::Model(model) => {
                let nose = Nose::default();
                let scene = tscn::write(&model, nose, slot.layout())?;
                let name = name.clone();
                Ok((scene.into_bytes(), Some(Turn { name, model, nose })))
            }
        });
        let (bytes, turn) = match loaded {
            Ok(loaded) => loaded,
            Err(why) => return self.fail(text::model_refused(&name, &why)),
        };
        if self.hold_model(item, slot, &name, bytes, turn) {
            self.note(text::model_added(&name));
        }
    }

    /// Converts the picked model again with its nose pointing another way.
    fn turn_model(&mut self, slot: ModelSlot, nose: Nose) {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let turn = self.editor.get(&item).and_then(|open| {
            let rel = open.doc.model(slot)?.strip_prefix("res://")?;
            open.turns.get(rel).cloned()
        });
        let Some(Turn { name, model, .. }) = turn else {
            return;
        };
        match tscn::write(&model, nose, slot.layout()) {
            Ok(scene) => {
                let turn = Turn {
                    name: name.clone(),
                    model,
                    nose,
                };
                self.hold_model(&item, slot, &name, scene.into_bytes(), Some(turn));
            }
            Err(why) => self.fail(text::model_refused(&name, &why)),
        }
    }

    /// Makes `bytes` the unsaved file the item's `slot` names, as one step of its undo history.
    fn hold_model(
        &mut self,
        item: &ItemRef,
        slot: ModelSlot,
        name: &str,
        bytes: Vec<u8>,
        turn: Option<Turn>,
    ) -> bool {
        let before = self.editor.draft(item);
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            self.fail(text::not_in_folder_now(&item.mod_id));
            return false;
        };
        let Some(open) = self.editor.get_mut(item) else {
            return false;
        };
        // The file this slot held until now is replaced, unless the other slot names it too.
        let mut files = open.files.clone();
        let mut turns = open.turns.clone();
        if let Some(old) = open.doc.model(slot).and_then(|m| m.strip_prefix("res://")) {
            let shared = ModelSlot::ALL
                .into_iter()
                .any(|other| other != slot && open.doc.model(other) == open.doc.model(slot));
            if !shared {
                files.remove(old);
                turns.remove(old);
            }
        }
        let rel = match equipment::model_path(m, &files, name, &bytes) {
            Ok(rel) => rel,
            Err(e) => {
                self.fail(e);
                return false;
            }
        };
        open.doc.set_model(slot, &format!("res://{rel}"));
        files.insert(rel.clone(), Arc::new(bytes));
        match turn {
            Some(turn) => turns.insert(rel, turn),
            None => turns.remove(&rel),
        };
        open.files = files;
        open.turns = turns;
        if let Some(before) = before {
            self.editor.record_change(item, before);
        }
        true
    }

    fn play_sound(&mut self, key: &'static str) {
        self.clear_errors();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let Some(open) = self.editor.get(&item) else {
            return;
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return self.fail(text::not_in_folder_now(&item.mod_id));
        };
        let name = open.doc.sound(key).unwrap_or_default().to_owned();
        let game_dir = self.session.config.game_dir.as_deref();
        let max_megabytes = self.limits.as_ref().map(|l| l.sound_megabytes);
        let played = equipment::sound_bytes(m, &name, &open.files, game_dir, max_megabytes)
            .map_err(|e| e.to_string())
            .and_then(|bytes| bytes.ok_or_else(|| text::sound_missing().to_owned()))
            .and_then(|bytes| sound::read(&name.to_ascii_lowercase(), &bytes, max_megabytes))
            .and_then(|pcm| {
                let source = SoundSource::Row { item, key };
                self.player.play(source, name.clone(), pcm)
            });
        if let Err(why) = played {
            self.fail(text::sound_refused(&name, &why));
        }
    }

    /// A collection in `ids` takes its members with it.
    fn set_mods(&mut self, ids: Vec<String>, on: bool) {
        let members = ids
            .iter()
            .filter_map(|id| self.collections.get(id))
            .flatten()
            .cloned()
            .collect();
        self.set_selected(ids, members, on);
    }

    /// Ticks or unticks `ids`, and `members` along with them as a collection's row does.
    fn set_selected(&mut self, ids: Vec<String>, mut members: BTreeSet<String>, on: bool) {
        members.retain(|member| !ids.contains(member));
        let ticked = self
            .session
            .lock()
            .map(|mut s| s.set_mods_with(&self.mods, &self.deployed, ids, members, on));
        let ticked = match ticked {
            Ok(Some(ticked)) => ticked,
            Ok(None) => return,
            Err(e) => return self.fail(e),
        };
        if let Err(e) = ticked.saved {
            self.fail(e);
        }
        self.refresh();
        if !ticked.also.is_empty() {
            let names = self.mod_names(&ticked.also);
            self.note(if on {
                text::also_ticked(&names)
            } else {
                text::also_unticked(&names)
            });
        }
    }

    /// Every installed version of a mod, highest first.
    fn installed(&self, id: &str) -> &[StoreMod] {
        store::installed(&self.mods, &self.versions, id)
    }

    /// Puts one version of a mod in use. The game gets it the next time the mods are linked.
    fn use_version(&mut self, id: String, version: String) {
        let used = self.session.lock();
        if let Err(e) = used.and_then(|mut s| s.use_version(&id, &version)) {
            self.fail(e);
        }
        self.refresh();
    }

    fn set_pilots(&mut self, names: &[String], on: bool) {
        self.clear_errors();
        self.restore_links();
        let started = self.session.lock().and_then(|s| {
            let work = s.switch_pilots(names.to_vec(), on)?;
            Ok((work, s.hand_over()))
        });
        let (work, lock) = match started {
            Ok(started) => started,
            Err(e) => return self.fail(e),
        };
        let kind = busy::Kind::Pilots {
            on,
            total: names.len(),
        };
        self.start_busy(busy::Busy::start(kind, lock, move |done, _| {
            busy::Done::Pilots {
                on,
                outcome: work(done),
            }
        }));
    }

    fn has_unsaved(&self) -> bool {
        self.editor.has_unsaved() || self.pane.has_unsaved()
    }

    /// Keeps the window open over unsaved changes, to ask, and over a change that is under way.
    fn on_close_requested(&mut self, ctx: &egui::Context) {
        let asks = self.busy.is_none() && self.has_unsaved() && !self.close_confirmed;
        if asks || self.busy.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // The question, or what is under way, has to be seen.
            if ctx.input(|i| i.viewport().visible()) == Some(false) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        self.pending_close = asks;
    }

    fn start_busy(&mut self, busy: busy::Busy) {
        // A check that started before now would act in the middle of the change.
        self.check = None;
        self.busy = Some(busy);
    }

    /// Takes the lock back and says what the change did.
    fn finish_busy(&mut self) {
        let Some(busy) = self.busy.take() else {
            return;
        };
        let (lock, done) = busy.finish();
        match done {
            busy::Done::Pilots { on, outcome } => {
                drop(self.session.take_back(lock));
                self.show_pilots_switched(on, outcome);
            }
            busy::Done::Sync(synced) => {
                let session = self.session.take_back(lock);
                let synced = synced.and_then(|report| Ok((report, session.sync_scripts()?)));
                drop(session);
                self.show_synced(synced);
            }
            busy::Done::Launch(synced) => {
                let session = self.session.take_back(lock);
                let synced = synced.and_then(|report| Ok((report, session.sync_scripts()?)));
                drop(session);
                self.finish_launch(synced);
            }
        }
    }

    fn show_pilots_switched(&mut self, on: bool, outcome: ndiv_mod_manager::Result<Outcome>) {
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(e) => return self.fail(e),
        };
        for e in &outcome.errors {
            self.fail(e);
        }
        match outcome.done.as_slice() {
            [] => {}
            [one] if on => self.note(text::pilot_in(one)),
            [one] => self.note(text::pilot_out(one)),
            many if on => self.note(text::pilots_in(many.len())),
            many => self.note(text::pilots_out(many.len())),
        }
        self.refresh_pilots();
    }

    /// A mod that keeps a version, or has a copy put in the game by hand, is still there for the
    /// mods that need it.
    fn breaks(&self, items: &[DeleteItem]) -> Breaks {
        let by_hand = self.session.mods_added_by_hand(&self.deployed);
        let going: BTreeSet<String> = items
            .iter()
            .filter(|item| {
                let mut versions = self.installed(&item.key).iter();
                versions.all(|v| item.paths.contains(&v.path))
                    && by_hand.iter().all(|m| m.id != item.key)
            })
            .map(|item| item.key.clone())
            .collect();
        let manifests: Vec<&ModManifest> = self
            .mods
            .iter()
            .map(|m| &m.manifest)
            .chain(&by_hand)
            .collect();
        let stops = requires::dependents_of(&manifests, &going);
        let needed = going
            .into_iter()
            .filter(|id| {
                let one = BTreeSet::from([id.clone()]);
                !requires::dependents_of(&manifests, &one).is_disjoint(&stops)
            })
            .collect();
        let names = |mut ids: BTreeSet<String>| {
            let listed = manifests.iter().filter(|m| ids.remove(&m.id));
            listed.map(|m| m.name.clone()).collect()
        };
        Breaks {
            needed: names(needed),
            stops: names(stops),
        }
    }

    /// Opens the delete dialog for these mod entry names, pilot or user file keys.
    fn ask_delete(&mut self, tab: Tab, keys: Vec<String>) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_delete());
        }
        let mut items = Vec::new();
        let mut file_kind = None;
        match tab {
            Tab::Mods => {
                for m in &self.mods {
                    if keys.contains(&m.entry_name()) {
                        let versions = self.installed(&m.manifest.id);
                        items.push(DeleteItem {
                            key: m.manifest.id.clone(),
                            name: m.manifest.name.clone(),
                            paths: versions.iter().map(|v| v.path.clone()).collect(),
                        });
                    }
                }
            }
            Tab::Editor | Tab::Multiplayer => {}
            Tab::UserFiles => {
                let listed: Vec<UserFile> = self
                    .translation_list
                    .iter()
                    .chain(&self.music_list)
                    .chain(&self.decal_list)
                    .filter(|l| keys.contains(&l.key()))
                    .cloned()
                    .collect();
                for file in listed {
                    let Some(files) = self.session.shelf(file.kind, file.place) else {
                        return self.fail(ndiv_mod_manager::Error::GameNotFound);
                    };
                    match files.files(&file.name) {
                        Ok(paths) => {
                            file_kind = Some(file.kind);
                            items.push(DeleteItem {
                                key: file.key(),
                                name: file.name,
                                paths,
                            });
                        }
                        Err(e) => self.fail(e),
                    }
                }
            }
            Tab::Pilots => {
                let Some(pilots) = self.session.pilots() else {
                    return self.fail(ndiv_mod_manager::Error::GameNotFound);
                };
                let listed: Vec<String> = self
                    .pilot_list
                    .iter()
                    .filter(|p| keys.contains(&p.name.to_lowercase()))
                    .map(|p| p.name.clone())
                    .collect();
                for name in listed {
                    match pilots.files(&name) {
                        Ok(paths) => items.push(DeleteItem {
                            key: name.to_lowercase(),
                            name,
                            paths,
                        }),
                        Err(e) => self.fail(e),
                    }
                }
            }
        }
        if !items.is_empty() {
            let breaks = match tab {
                Tab::Mods => self.breaks(&items),
                _ => Breaks::default(),
            };
            self.pending_delete = Some(PendingDelete {
                tab,
                file_kind,
                breaks,
                items,
            });
        }
    }

    /// Opens the delete dialog for one version of a mod.
    fn ask_delete_version(&mut self, id: &str, path: &Path) {
        self.clear_errors();
        if self.session.game_running() {
            return self.fail(text::close_before_delete());
        }
        let Some(m) = self.installed(id).iter().find(|m| m.path == path) else {
            return;
        };
        let items = vec![DeleteItem {
            key: m.manifest.id.clone(),
            name: format!("{} {}", m.manifest.name, m.manifest.version),
            paths: vec![m.path.clone()],
        }];
        self.pending_delete = Some(PendingDelete {
            tab: Tab::Mods,
            file_kind: None,
            breaks: self.breaks(&items),
            items,
        });
    }

    /// The dialog's Delete button.
    fn confirm_delete(&mut self) {
        let Some(pending) = self.pending_delete.take() else {
            return;
        };
        self.clear_errors();
        self.restore_links();
        match pending.tab {
            Tab::Mods => self.delete_mods(&pending.items),
            Tab::Pilots => self.delete_pilots(&pending.items),
            Tab::UserFiles => self.delete_user_files(&pending.items),
            Tab::Editor | Tab::Multiplayer => {}
        }
    }

    /// Deletes the versions whose paths the items have.
    fn delete_mods(&mut self, items: &[DeleteItem]) {
        let targets: Vec<StoreMod> = items
            .iter()
            .flat_map(|item| {
                let versions = self.installed(&item.key).iter();
                versions.filter(|m| item.paths.contains(&m.path))
            })
            .cloned()
            .collect();
        let report = match self
            .session
            .lock()
            .and_then(|mut s| s.delete_mods(&targets))
        {
            Ok(report) => report,
            Err(e) => return self.fail(e),
        };
        for (name, why) in &report.kept {
            let name = self.mod_name(game::entry_id(name));
            self.fail(text::mod_not_deleted(&name, why));
        }
        for e in &report.errors {
            self.fail(e);
        }
        for id in &report.ids {
            self.waiting.remove(id);
            self.editor.forget_mod(id);
        }
        self.refresh();
        for m in &report.versions {
            self.note(text::deleted_version(&m.name, &m.version));
        }
        let deleted = report.ids.len();
        if deleted > 0 {
            let s = if deleted == 1 { "" } else { "s" };
            self.note(text::deleted_mods(deleted, s));
        }
    }

    fn delete_pilots(&mut self, items: &[DeleteItem]) {
        let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
        let outcome = match self
            .session
            .lock()
            .and_then(|mut s| s.delete_pilots(&names))
        {
            Ok(outcome) => outcome,
            Err(e) => return self.fail(e),
        };
        for e in &outcome.errors {
            self.fail(e);
        }
        for name in &outcome.done {
            self.pane.discard_draft(&name.to_lowercase());
        }
        self.refresh_pilots();
        let deleted = outcome.done.len();
        if deleted > 0 {
            let s = if deleted == 1 { "" } else { "s" };
            self.note(text::deleted_pilots(deleted, s));
        }
    }

    fn set_pilots_source(&mut self, source: Option<PathBuf>) {
        let game_pilots = self
            .session
            .config
            .game_dir
            .as_deref()
            .map(game::pilots_dir);
        if source.is_some() && source == game_pilots {
            return self.fail(text::games_own_folder());
        }
        self.change_config(|config| config.pilots_source = source);
        self.refresh_pilots();
    }

    fn has_xinba_built_in(&self) -> bool {
        let version = self.game_version.as_deref();
        version.is_some_and(|v| !game::is_older(v, game::XINBA_BUILT_IN_SINCE))
    }

    fn xinba_pack_ticked(&self) -> bool {
        let library = self.mods.iter().map(|m| &m.manifest);
        xinba::pack_is_on(library, self.session.enabled())
    }

    fn read_game_version(&mut self) {
        let game_dir = self.session.config.game_dir.as_deref();
        self.compatibility_mode = game_dir.is_some_and(ndiv_mod_manager::link::lacks_links);
        self.code_mods_off = !self.session.script_mods_supported();
        self.game_version = self
            .session
            .config
            .game_dir
            .as_deref()
            .and_then(game::installed_version);
        self.limits = self
            .session
            .config
            .game_dir
            .as_deref()
            .and_then(Limits::for_game);
        let game_dir = self.session.config.game_dir.as_deref();
        self.mp_reference =
            game_dir.and_then(|dir| multiplayer::reference(dir, self.game_version.as_deref()).ok());
        if self.mp_reference.is_none() && self.tab == Tab::Multiplayer {
            self.tab = Tab::Mods;
        }
        self.multiplayer.forget();
    }

    fn refresh_deployed(&mut self) {
        if let Err(e) = self.try_refresh_deployed() {
            log::warn!("journal: {e}");
        }
    }

    fn try_refresh_deployed(&mut self) -> ndiv_mod_manager::Result<()> {
        self.deployed.clear();
        self.by_hand.clear();
        self.deployed = self.session.deployed()?;
        self.by_hand = self.session.mods_added_by_hand(&self.deployed);
        Ok(())
    }

    fn add_dropped(&mut self, path: &Path) {
        self.telemetry.used("drop_file");
        let is_model = path.is_file()
            && path.extension().is_some_and(|e| {
                game::PILOT_MODEL_EXTENSIONS
                    .iter()
                    .any(|m| e.eq_ignore_ascii_case(m))
            });
        if dropbox::is_user_file(path) {
            self.tab = Tab::UserFiles;
            if let Some(kind) = dropbox::kind_of(path) {
                // Music has the right half to itself.
                if kind != FileKind::Music {
                    self.decals_in_front = kind == FileKind::Decal;
                }
            }
            return self.add_user_file(path);
        }
        self.tab = if is_model { Tab::Pilots } else { Tab::Mods };
        if is_model {
            let added = self.session.lock().and_then(|s| {
                let pilots = s.pilots().ok_or(ndiv_mod_manager::Error::GameNotFound)?;
                pilots.add(path)
            });
            match added {
                Ok(name) => self.note(text::added_pilot(&name)),
                Err(e) => self.fail_add(path, e),
            }
            return self.refresh_pilots();
        }
        if self.take_code_package(path) {
            return;
        }
        if let Some(unpacked) = dropbox::unpack_translations(path).transpose() {
            self.tab = Tab::UserFiles;
            self.decals_in_front = false;
            return match unpacked {
                Ok(translations) => {
                    for file in translations.files() {
                        self.add_user_file(file);
                    }
                }
                Err(e) => self.fail_add(path, e),
            };
        }
        if path.is_dir() && !path.join(game::MANIFEST_FILE).is_file() {
            match package::read(&self.session.store, path) {
                Ok(Some(found)) => return self.pending_packages.push(found),
                // Refused below, like any folder that is no mod.
                Ok(None) => {}
                Err(e) => return self.fail_add(path, e),
            }
        }
        match self.session.lock().and_then(|mut s| s.add_mod(path)) {
            Ok(AddedMod { added, saved }) => {
                self.note(text::added_mod(&added.manifest.name));
                if let Err(e) = saved {
                    self.fail(e);
                }
            }
            Err(e) => self.fail_add(path, e),
        }
        self.refresh();
    }

    /// The package dialog's Add button.
    fn confirm_package(&mut self) {
        if self.pending_packages.is_empty() {
            return;
        }
        let found = self.pending_packages.remove(0);
        // A model dropped with the folder may have moved the tab.
        self.tab = Tab::Mods;
        self.clear_errors();
        let added = self.session.lock().and_then(|mut s| s.add_mods(&found.new));
        let AddedMods { results, saved } = match added {
            Ok(added) => added,
            Err(e) => return self.fail(e),
        };
        let mut count = 0;
        for (path, e) in found.unreadable {
            self.fail_add(&path, e);
        }
        for (path, result) in found.new.iter().zip(results) {
            match result {
                Ok(_) => count += 1,
                // Added since the folder was read, so there is nothing to say.
                Err(ndiv_mod_manager::Error::AlreadyInStore { .. }) => {}
                Err(e) => self.fail_add(path, e),
            }
        }
        let s = if count == 1 { "" } else { "s" };
        self.note(text::added_mods(count, s));
        if let Err(e) = saved {
            self.fail(e);
        }
        self.refresh();
    }

    fn cancel_package(&mut self) {
        if !self.pending_packages.is_empty() {
            self.pending_packages.remove(0);
        }
    }

    fn note(&mut self, message: String) {
        log::info!("{message}");
        self.toasts.push(&message);
        self.messages.push(message);
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }
    }

    /// recover -> plan -> apply, the same for Launch and for a finished build.
    fn sync_now(&mut self) -> bool {
        // Read under the lock, so that a version another process has just chosen is linked.
        let synced = self
            .session
            .lock()
            .and_then(|s| Ok((s.sync(&s.scan()?.mods)?, s.sync_scripts()?)));
        self.show_synced(synced)
    }

    fn show_synced(
        &mut self,
        synced: ndiv_mod_manager::Result<(SyncReport, live::Report)>,
    ) -> bool {
        match synced {
            Ok((report, scripts)) => {
                for trouble in &scripts.troubles {
                    self.fail(trouble);
                }
                if scripts.changed {
                    self.refresh_scripts();
                }
                self.waiting.clear();
                for n in &report.rolled_back {
                    let n = self.entry_label(n).into_owned();
                    self.note(text::rolled_back(&n));
                }
                for (name, why) in report.apply.refused.iter().chain(&report.apply.failed) {
                    let name = self.mod_name(game::entry_id(name));
                    self.fail(format!("{name}: {why}"));
                }
                for name in &report.apply.source_missing {
                    let name = self.mod_name(game::entry_id(name)).into_owned();
                    self.note(text::source_missing(&name));
                }
                for name in report.redeployed() {
                    let name = self.mod_name(game::entry_id(name)).into_owned();
                    self.note(text::build_deployed(&name));
                }
                self.refresh_deployed();
                true
            }
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    /// Launches straight away, or asks first when unsaved edits would be left out.
    fn ask_launch(&mut self) {
        if let Err(e) = self.session.refuse_launch_while_running() {
            return self.fail(e);
        }
        if self.has_unsaved() {
            self.pending_launch = true;
            return;
        }
        self.launch();
    }

    /// Links the ticked mods, away from the window's thread, then starts the game.
    fn launch(&mut self) {
        self.messages.clear();
        if let Err(e) = self.session.refuse_launch_while_running() {
            return self.fail(e);
        }
        self.link_away(busy::Kind::Launch, busy::Done::Launch);
    }

    /// Links the ticked mods on a thread of their own, with the window showing how far it is.
    fn link_away(
        &mut self,
        kind: busy::Kind,
        done: fn(ndiv_mod_manager::Result<SyncReport>) -> busy::Done,
    ) {
        // Read under the lock, so that a version another process has just chosen is linked.
        let started = self.session.lock().and_then(|s| {
            let work = s.sync_scanned()?;
            Ok((work, s.hand_over()))
        });
        let (work, lock) = match started {
            Ok(started) => started,
            Err(e) => return self.fail(e),
        };
        self.start_busy(busy::Busy::start(kind, lock, move |_, copied| {
            done(work(copied))
        }));
    }

    fn finish_launch(&mut self, synced: ndiv_mod_manager::Result<(SyncReport, live::Report)>) {
        if !self.show_synced(synced) {
            return;
        }
        if let Some(dir) = self.session.config.game_dir.clone() {
            match game::launch(&dir) {
                Ok(()) => self.note(text::game_started().into()),
                Err(e) => self.fail(e),
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_until_idle(&mut self) {
        while self.busy.is_some() {
            std::thread::sleep(Duration::from_millis(1));
            if self.busy.as_ref().is_some_and(busy::Busy::is_finished) {
                self.finish_busy();
            }
        }
    }

    fn start_watch(&mut self, ctx: egui::Context) {
        self.ctx = Some(ctx);
        self.restart_watch();
    }

    fn restart_watch(&mut self) {
        self.watcher = None;
        let Some(ctx) = self.ctx.clone() else { return };
        let root = self.session.store.root().to_path_buf();
        self.watched = Some(root.clone());
        if let Err(e) = std::fs::create_dir_all(&root) {
            return self.fail(format!("{}: {e}", root.display()));
        }
        match Watcher::start(&root, watch::SETTLE, self.tx.clone(), move || {
            ctx.request_repaint()
        }) {
            Ok(w) => self.watcher = Some(w),
            Err(e) => self.fail(e),
        }
    }

    /// Reads and shows what another process, such as the command line, has changed.
    fn follow_outside_changes(&mut self, ctx: &egui::Context) {
        if self.session.changed_on_disk() {
            let read = self.session.lock().map(drop);
            if let Err(e) = read {
                self.note_once(e.to_string());
            }
        }
        if self.session.take_reloaded() {
            self.show_reloaded(ctx);
        }
    }

    /// Shows the settings, profiles and library as they are now.
    fn show_reloaded(&mut self, ctx: &egui::Context) {
        self.check = None;
        self.telemetry.apply(self.session.config.telemetry.as_ref());
        // Installing fonts reads large files, so only a changed language does it.
        let lang = self.session.config.language.lang();
        if lang != text::lang() {
            text::set_lang(lang);
            ui::fonts::install(ctx, lang);
        }
        ui::theme::apply(ctx, self.session.config.theme);
        self.read_game_version();
        if let Some(profiles) = &self.session.profiles {
            self.waiting.retain(|id| profiles.enabled().contains(id));
        }
        if self.watched.as_deref() != Some(self.session.store.root()) {
            self.editor = ui::EditorPane::default();
            self.restart_watch();
        }
        self.refresh();
    }

    fn on_ready(&mut self, ready: Vec<ReadyMod>) {
        let known: BTreeSet<String> = self.mods.iter().map(|m| m.manifest.id.clone()).collect();
        self.refresh();
        let mut deploy_now = false;
        for r in ready {
            log::info!("watch: {} is ready", r.id);
            if !known.contains(&r.id) {
                let name = self.mod_name(&r.id).into_owned();
                self.note(text::new_mod(&name));
            }
            if self.session.enabled().contains(&r.id) {
                deploy_now = true;
                self.waiting.insert(r.id);
            }
        }
        if deploy_now {
            self.try_auto_sync();
        }
    }

    /// Deploys waiting builds and switches on waiting songs unless the game is running.
    fn try_auto_sync(&mut self) {
        self.last_poll = Instant::now();
        let running = self.session.game_running();
        self.auto_sync(running);
    }

    fn auto_sync(&mut self, running: bool) {
        self.running = running;
        self.restore_links_unless(running);
        self.try_switch_pending_music();
        if self.waiting.is_empty() || self.session.config.game_dir.is_none() {
            return;
        }
        if self.running {
            let msg = text::update_waiting().to_string();
            if self.messages.last() != Some(&msg) {
                self.note(msg);
            }
            return;
        }
        // Copies take long enough to show.
        if self.compatibility_mode {
            self.link_away(busy::Kind::Sync, busy::Done::Sync);
        } else {
            self.sync_now();
        }
    }

    fn act(&mut self, action: Action, ctx: &egui::Context) {
        // So that the click acts on what is on disk, not on lists read before someone else wrote.
        self.follow_outside_changes(ctx);
        self.telemetry.count(&action);
        match action {
            Action::SetMods(ids, on) => self.set_mods(ids, on),
            Action::SetSelected(ids, members, on) => self.set_selected(ids, members, on),
            Action::ConfirmPackage => self.confirm_package(),
            Action::CancelPackage => self.cancel_package(),
            Action::ConfirmCodeAdd { separate } => self.confirm_code_add(separate),
            Action::CancelCodeAdd => self.cancel_code_add(),
            Action::CancelUnpack => self.cancel_unpack(),
            Action::ToggleCodeMod(id, on) => self.toggle_code_mod(&id, on),
            Action::MoveCodeMod(id, up) => self.move_code_mod(&id, up),
            Action::DragCodeMod(id, onto) => self.drag_code_mod(&id, &onto),
            Action::UseCodeVersion(id, release) => self.use_code_version(&id, &release),
            Action::AskCodeDelete(id, release) => self.ask_code_delete(&id, release),
            Action::ConfirmCodeDelete => self.confirm_code_delete(),
            Action::CancelCodeDelete => self.code.delete = None,
            Action::AskCodeAccept(id) => self.ask_code_accept(&id),
            Action::ConfirmCodeAccept => self.confirm_code_accept(),
            Action::CancelCodeAccept => self.code.accept = None,
            Action::ShowCodeClashes(open) => self.code.clashes_open = open,
            Action::SelectProfile(name) => self.select_profile(&name),
            Action::AskProfile(dialog) => {
                self.profile_dialog_for = self
                    .session
                    .profiles
                    .as_ref()
                    .map_or_else(Default::default, |p| p.active().to_owned());
                self.profile_dialog = Some(dialog);
            }
            Action::ConfirmProfile => self.confirm_profile(),
            Action::CancelProfile => self.profile_dialog = None,
            Action::MoveToFolder(kind, ids, to) => match kind {
                FolderKind::Mods => {
                    self.change_folders(|folders| folders.file(&ids, to.as_deref()));
                }
                FolderKind::Pilots => {
                    self.change_pilot_folders(|folders| folders.file(&ids, to.as_deref()));
                }
            },
            Action::AskFolder(kind, dialog) => self.folder_dialog = Some((kind, dialog)),
            Action::AskSort => self.ask_sort(),
            Action::ConfirmFolder => self.confirm_folder(),
            Action::CancelFolder => self.folder_dialog = None,
            Action::ShowTab(tab) => {
                self.tab = tab;
                if tab == Tab::Multiplayer {
                    // The order and ticks may have been changed in the game.
                    self.refresh_load_order();
                    self.multiplayer.forget();
                }
            }
            Action::CopyText(copied, message) => {
                ctx.copy_text(copied);
                self.note(message.into());
            }
            Action::CopyId(id) => {
                ctx.copy_text(id);
                self.note(text::telemetry_id_copied().into());
            }
            Action::Refresh => self.ask_refresh(ctx),
            Action::PickGameDir => self.pick_game_dir(),
            Action::PickModsSource => {
                if let Some(dir) =
                    pick_folder(text::mods_folder_hover(), Some(self.session.store.root()))
                {
                    self.set_mods_source(Some(dir));
                }
            }
            Action::DefaultModsSource => self.set_mods_source(None),
            Action::SetPilots(names, on) => self.set_pilots(&names, on),
            Action::OpenLocation(path) => {
                self.clear_errors();
                if !path.exists() {
                    self.fail(text::no_longer_there(&path.display().to_string()));
                } else if let Err(e) = ndiv_mod_manager::reveal::reveal(&path) {
                    self.fail(text::explorer_failed(&e.to_string()));
                }
            }
            Action::AskDelete(tab, keys) => self.ask_delete(tab, keys),
            Action::AskDeleteVersion(id, path) => self.ask_delete_version(&id, &path),
            Action::UseVersion(id, version) => self.use_version(id, version),
            Action::ConfirmDelete => self.confirm_delete(),
            Action::CancelDelete => self.pending_delete = None,
            Action::SelectPilot(key) => {
                self.pane.select(key.clone());
                self.sync_pane();
                let label = self
                    .pilot_list
                    .iter()
                    .find(|pilot| pilot.name.to_lowercase() == key)
                    .map_or_else(|| key.clone(), |pilot| pilot.name.clone());
                self.sheets.follow(&SheetKey::Pilot(key), &label);
            }
            Action::AddPatch(mod_id, target) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                self.add_patch(&mod_id, &target);
            }
            Action::AddResearch(mod_id) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                self.add_research(&mod_id);
            }
            Action::AskNewMod => self.new_mod = Some(String::new()),
            Action::ConfirmNewMod => self.create_mod(),
            Action::CancelNewMod => self.new_mod = None,
            Action::AskReplace(mod_id) => self.ask_replace(mod_id),
            Action::PickReplacement => self.pick_replacement(),
            Action::CancelReplace => self.editor.replace.dialog = None,
            Action::ShowReplacements(mod_id) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                self.editor.show_replacements(&mod_id);
            }
            Action::PlayReplacement(mod_id, rel) => self.play_replacement(mod_id, rel),
            Action::SavePilot => self.save_pilot(),
            Action::EditMod(id) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                self.tab = Tab::Editor;
                if self.editor.opened() {
                    self.show_in_editor(&id);
                } else {
                    self.read_for_editor(Some(id), ctx);
                }
            }
            Action::SelectItem(item) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                let backups = self.session.backups();
                self.editor.select(item.clone(), &self.mods, &backups);
                self.follow_editor_item(&item);
            }
            Action::ShowModel(open) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                self.model_window.open = open;
            }
            Action::AdjustCannonPoint => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.open = true;
                self.model_window.adjust_cannon();
            }
            Action::AdjustPylon => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.open = true;
                self.model_window.adjust_pylon();
            }
            Action::AdjustRackMount(side) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.open = true;
                self.model_window.adjust_rack(side);
            }
            Action::AdjustArm(side) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.open = true;
                self.model_window.adjust_arm(side);
            }
            Action::AdjustNozzle(side) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.open = true;
                self.model_window.adjust_nozzle(side);
            }
            Action::SaveItem => {
                self.write_item(ItemWrite::Draft);
            }
            Action::PickSound(key) => self.pick_sound(key),
            Action::PickModel(slot) => self.pick_model(slot),
            Action::TurnModel(slot, nose) => self.turn_model(slot, nose),
            Action::PlaySound(key) => self.play_sound(key),
            Action::StopSound => self.player.stop(),
            Action::SetRpm(rpm) => {
                self.change_config(|config| config.rpm = rpm);
            }
            Action::AskRestore => self.pending_confirm = Some(Confirm::Restore),
            Action::AskOverwrite => self.pending_confirm = Some(Confirm::Overwrite),
            Action::AskRemoveItem(item) => {
                self.act(Action::SelectItem(item), ctx);
                self.pending_confirm = Some(Confirm::Remove);
            }
            Action::RemoveItem => {
                self.pending_confirm = None;
                self.remove_item();
            }
            Action::CancelConfirm => self.pending_confirm = None,
            Action::RestoreItem => {
                self.pending_confirm = None;
                self.write_item(ItemWrite::Original);
            }
            Action::OverwriteDefaults => {
                self.pending_confirm = None;
                self.overwrite_defaults();
            }
            Action::DiscardItem => {
                if let Some(item) = self.editor.selected.clone() {
                    self.editor.forget(&item);
                    self.editor.discard_manifest_edit(&item.mod_id);
                    self.sync_editor();
                }
            }
            Action::Undo => self.undo_item(),
            Action::Redo => self.redo_item(),
            Action::RevertPilot => {
                if let Some(key) = self.pane.selected.clone() {
                    self.pane.discard_draft(&key);
                }
            }
            Action::ContactSheet(key) => self.contact_sheet(&key, ctx),
            Action::ItemContactSheet(item) => self.item_contact_sheet(item, ctx),
            Action::SaveSheetJpg => self.export_sheet(),
            Action::SelectSheetJob(id) => self.sheets.select(id, ctx),
            Action::CancelSheetJob(id) => self.sheets.cancel(id),
            Action::RemoveSheetJob(id) => self.sheets.remove(id, ctx),
            Action::RetrySheetJob(id) => self.sheets.retry(id, ctx),
            Action::ClearSheetJobs => self.sheets.clear_finished(ctx),
            Action::CloseContactSheet => self.sheets.close(),
            Action::PickPilotsSource => {
                if let Some(dir) = pick_folder(
                    text::choose_pilots_dialog(),
                    Some(&self.session.config.pilots_dir(&self.session.paths)),
                ) {
                    self.set_pilots_source(Some(dir));
                }
            }
            Action::DefaultPilotsSource => self.set_pilots_source(None),
            Action::SetFiles(kind, keys, on) => self.set_user_files(kind, &keys, on),
            Action::MoveMusic(keys, place) => self.move_music(&keys, place),
            Action::PickDropboxSource => {
                if let Some(dir) = pick_folder(
                    text::choose_dropbox_dialog(),
                    Some(&self.session.config.user_dropbox_dir(&self.session.paths)),
                ) {
                    self.set_user_dropbox_source(Some(dir));
                }
            }
            Action::DefaultDropboxSource => self.set_user_dropbox_source(None),
            Action::Launch => {
                self.errors.clear();
                self.ask_launch();
            }
            Action::ConfirmLaunch => {
                self.pending_launch = false;
                self.launch();
            }
            Action::CancelLaunch => self.pending_launch = false,
            Action::ConfirmClose => {
                self.pending_close = false;
                self.close_confirmed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::CancelClose => self.pending_close = false,
            Action::SetTheme(choice) => {
                self.change_config(|config| config.theme = choice);
                ui::theme::apply(ctx, choice);
            }
            Action::SetLanguage(choice) => {
                self.change_config(|config| config.language = choice);
                text::set_lang(choice.lang());
                ui::fonts::install(ctx, text::lang());
                // What has already been said stays in the old language, so drop it and read
                // the folders again.
                self.errors.clear();
                self.messages.clear();
                self.toasts.clear();
                self.refresh();
            }
            Action::DismissErrors => self.clear_errors(),
            Action::ToggleScript(name) => self.toggle_script(&name),
            Action::ReallowScript(name) => self.ask_script(&name, false),
            Action::ConfirmScript => self.confirm_script(),
            Action::CancelScript => self.pending_script = None,
            Action::OpenSettings => self.settings_open = true,
            Action::CloseSettings => {
                self.settings_open = false;
                self.version_presses = 0;
                // Else an error raised there would be lost unseen.
                for problem in &mut self.errors {
                    problem.in_settings = false;
                }
            }
            Action::AskExport => self.ask_export(),
            Action::CancelExport => {
                if let Some(ui::ExportJob::Running(running)) = &self.export {
                    running.cancel();
                }
            }
            Action::CloseExport => self.export = None,
            Action::AskDeleteAll => self.ask_delete_all(),
            Action::DeleteAll(level) => self.delete_all(level),
            Action::CloseDeleteAll => self.delete_all = None,
            Action::CloseManager => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::AskImport => self.ask_import(),
            Action::StartImport => self.start_import(),
            Action::CancelImport => match &self.import {
                Some(ui::ImportJob::Running(running, _)) => running.cancel(),
                _ => self.import = None,
            },
            Action::CloseImport => self.import = None,
            Action::PressVersion => {
                if !self.session.config.mod_editor {
                    self.version_presses = (self.version_presses + 1).min(UNLOCK_PRESSES);
                }
            }
            Action::EnableModEditor => {
                self.version_presses = 0;
                self.change_config(|config| config.mod_editor = true);
            }
            Action::CancelModEditor => self.version_presses = 0,
            Action::CompatDetails => self.compat_details = true,
            Action::CloseCompatNotice => {
                self.compat_details = false;
                let read = self.session.config.game_dir.clone();
                self.change_config(|config| config.compat_notice_for = read);
            }
            Action::SetAgentAccess(on) => self.set_agent_access(on),
            Action::SetTelemetry(on) => self.set_telemetry(on),
            Action::OpenConflicts => {
                // The order may have been changed in the game since the last refresh.
                self.refresh_load_order();
                self.conflicts_open = true;
            }
            Action::CloseConflicts => self.conflicts_open = false,
        }
    }

    fn set_mods_source(&mut self, source: Option<PathBuf>) {
        self.change_config(|config| config.mods_source = source);
        self.session.store = Store::new(self.session.config.store_dir(&self.session.paths));
        self.editor = ui::EditorPane::default();
        self.refresh();
        self.restart_watch();
        self.note(text::mods_folder_now(&self.session.store.root().display()));
    }
    fn pick_game_dir(&mut self) {
        let current = self.session.config.game_dir.as_deref();
        let Some(dir) = pick_folder(text::choose_game_dialog(), current) else {
            return;
        };
        self.use_game_dir(dir);
    }

    /// Takes the folder the player picked as the game folder.
    fn use_game_dir(&mut self, dir: PathBuf) {
        if game::is_game_dir(&dir) {
            self.pending_script = None;
            self.change_config(|config| config.game_dir = Some(dir));
            self.recover();
            self.restore_links();
            self.read_game_version();
            self.refresh_deployed();
            self.refresh_pilots();
            self.refresh_user_files();
            self.refresh_scripts();
            self.refresh_code_mods();
        } else {
            self.fail(text::exe_not_there(game::EXE_NAME));
        }
    }

    fn contact_sheet(&mut self, key: &str, ctx: &egui::Context) {
        let Some(pilot) = self
            .pilot_list
            .iter()
            .find(|pilot| pilot.name.to_lowercase() == key)
            .cloned()
        else {
            return;
        };
        let Some(model) = pilot.model() else {
            self.fail(text::no_model_file());
            return;
        };
        // The menu can target a selected row other than the one shown in the side panel.
        self.pane.select(key.to_owned());
        self.sync_pane();
        self.sheets.generate(
            &SheetKey::Pilot(key.to_owned()),
            &pilot.name,
            Source::File(model),
            ctx,
        );
    }

    /// Follows the selected editor item in the contact sheet window, if it is open.
    fn follow_editor_item(&mut self, item: &ItemRef) {
        let label = self.editor.item_name(item).to_owned();
        self.sheets.follow(&SheetKey::item(item), &label);
    }

    fn item_contact_sheet(&mut self, item: ItemRef, ctx: &egui::Context) {
        let backups = self.session.backups();
        self.editor.select(item.clone(), &self.mods, &backups);
        let source = match self.editor.model_source(
            &item,
            &self.mods,
            self.session.config.game_dir.as_deref(),
        ) {
            Ok(Some(source)) => source,
            Ok(None) => {
                self.fail(text::no_model_file());
                return;
            }
            Err(e) => {
                self.fail(e);
                return;
            }
        };
        let label = self.editor.item_name(&item).to_owned();
        self.sheets
            .generate(&SheetKey::item(&item), &label, source, ctx);
    }

    fn export_sheet(&mut self) {
        let Some((pilot, jpg)) = self.sheets.selected_export() else {
            return;
        };
        let file_name = text::sheet_export_name(&pilot);
        let Some(path) = rfd::FileDialog::new()
            .set_title(text::sheet_export_title())
            .set_file_name(&file_name)
            .add_filter("JPG", &["jpg", "jpeg"])
            .save_file()
        else {
            return;
        };
        let path = jpg_path(path);
        match std::fs::write(&path, jpg) {
            Ok(()) => {
                log::info!("contact sheet saved to {}", path.display());
                self.note(text::sheet_exported(&path.display()));
            }
            Err(e) => self.fail(text::sheet_export_failed(&e)),
        }
    }
}

/// Makes sure a chosen contact-sheet path ends in `.jpg`.
fn jpg_path(mut path: PathBuf) -> PathBuf {
    let is_jpg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    if !is_jpg {
        let mut name = path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        name.push(".jpg");
        path.set_file_name(name);
    }
    path
}

impl eframe::App for App {
    fn on_exit(&mut self) {
        self.describe_setup(true);
    }

    /// Comes before each `ui`, and alone while the window is minimized or covered, when eframe
    /// calls nothing else. What must not wait for the window to be seen is done here.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // After deleting everything, closing has nothing to ask and nothing runs.
        if self.delete_all.as_ref().is_some_and(|d| d.erased()) {
            return;
        }
        // Here, so that every way of choosing or finding the game folder is seen.
        self.describe_setup(false);
        if ctx.input(|i| i.viewport().close_requested()) {
            self.on_close_requested(ctx);
        }
        if self.busy.as_ref().is_some_and(busy::Busy::is_finished) {
            self.finish_busy();
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl App {
    /// One frame of the window, which is all of `ui`.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // Once everything is deleted, reading or showing anything would write it back.
        if let Some(state) = self.delete_all.as_mut().filter(|d| d.erased()) {
            let mut actions = Vec::new();
            ui::delete_all_dialog(state, ui, &mut actions);
            if actions.iter().any(|a| matches!(a, Action::CloseManager)) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if self.busy.is_some() {
            // The change holds the lock, so this frame only draws: nothing is read, written or
            // taken from the player.
            ui::draw(self, ui);
            return;
        }
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        let before = self.errors.len();
        for p in dropped {
            self.add_dropped(&p);
        }
        // Several files can end on a tab other than the one with the error.
        let new = &self.errors[before..];
        if let Some(first) = new.first()
            && !new.iter().any(|problem| self.shows(problem))
        {
            self.tab = first.tab;
        }
        while let Ok(event) = self.rx.try_recv() {
            match event {
                WatchEvent::Ready(ready) => self.on_ready(ready),
                WatchEvent::Failed(e) => self.fail(e),
            }
        }
        self.finish_reading();
        self.finish_check();
        if self.check.is_none() && self.last_poll.elapsed() >= WAIT_POLL {
            self.start_check(ui.ctx());
        }
        ui.request_repaint_after(WAIT_POLL);
        self.follow_export(ui.ctx());
        self.follow_import(ui.ctx());
        self.follow_code_mods(ui.ctx());

        // Redo has to be checked first: egui ignores an extra Shift on Ctrl+Z.
        if self.editor_shortcuts_enabled(ui.ctx()) {
            let shortcut = ui.input_mut(|i| {
                if i.consume_key(
                    egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                    egui::Key::Z,
                ) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
                {
                    Some(Action::Redo)
                } else if i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z) {
                    Some(Action::Undo)
                } else {
                    None
                }
            });
            match shortcut {
                Some(Action::Undo) => self.undo_item(),
                Some(Action::Redo) => self.redo_item(),
                _ => {}
            }
        }

        self.sheets.pump(ui.ctx());
        for action in ui::draw(self, ui) {
            self.act(action, ui.ctx());
        }
        // `logic` then keeps the passes coming, also if the window is minimized at once.
        if self.busy.is_some() {
            ui.ctx().request_repaint();
        }
        // A sound belongs to its row, so it ends when the row goes or names another file.
        let editor = &self.editor;
        let shown = self.tab == Tab::Editor;
        let named = |source: &SoundSource| match source {
            _ if !shown => None,
            SoundSource::Row { item, key } => {
                let selected = editor.selected.as_ref().filter(|s| *s == item)?;
                editor.get(selected)?.doc.sound(key)
            }
            SoundSource::File { mod_id, rel } => editor.replace.on_page(mod_id, rel),
        };
        if self.player.update(named) {
            ui.request_repaint_after(Duration::from_millis(100));
        }
    }
}

#[cfg(all(test, windows))]
mod e2e;

#[cfg(test)]
mod tests {
    use super::*;
    use ndiv_mod_manager::config;
    use ndiv_mod_manager::dropbox::FileState;
    use ndiv_mod_manager::equipment::Kind;
    use ndiv_mod_manager::manifest::ManifestEdit;
    use ndiv_mod_manager::pilots::PilotState;

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn app_with_mods(dir: &Path, mods: &[(&str, &str)]) -> App {
        write(&dir.join("game/NDIV.exe"), b"");
        let paths = AppPaths::in_dir(dir);
        for (id, requires) in mods {
            let json =
                format!(r#"{{"id":"{id}","name":"{id}","version":"1","requires":{requires}}}"#);
            write(&paths.store.join(id).join("mod.json"), json.as_bytes());
        }
        let mut app = App::new(paths, dir);
        app.session.config.game_dir = Some(dir.join("game"));
        app.refresh();
        app
    }

    fn on(app: &App) -> Vec<&str> {
        app.session.enabled().iter().map(String::as_str).collect()
    }

    fn folder_of<'a>(app: &'a App, id: &str) -> Option<&'a str> {
        app.session.folders.as_ref().unwrap().of(id)
    }

    #[test]
    fn the_mod_editor_is_read_when_its_page_is_first_drawn() {
        let tmp = tempfile::tempdir().unwrap();
        let gun = tmp.path().join("store/m/data/equipment/guns/g.json");
        write(&gun, br#"{"name":"Cannon"}"#);
        let mut app = app_with_mods(tmp.path(), &[("m", "[]")]);
        let item = ItemRef {
            mod_id: "m".into(),
            kind: Kind::Gun,
            rel: "data/equipment/guns/g.json".into(),
        };
        assert!(app.editor.has_items("m"), "the mods list offers Edit");
        assert_eq!(app.editor.item_name(&item), "g", "not read yet");

        app.tab = Tab::Editor;
        let ctx = window();
        frame(&mut app, &ctx);
        assert!(app.reading.is_some(), "read on another thread");
        assert_eq!(app.editor.item_name(&item), "g");
        read_through(&mut app, &ctx);
        assert_eq!(app.editor.item_name(&item), "Cannon");
    }

    #[test]
    fn refresh_reads_on_another_thread_and_then_lists_what_is_new() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("m", "[]")]);
        write(
            &tmp.path().join("store/n/mod.json"),
            br#"{"id":"n","name":"n","version":"1"}"#,
        );
        let ctx = window();
        app.act(Action::Refresh, &ctx);
        assert_eq!(app.mods.len(), 1, "nothing is taken over yet");
        read_through(&mut app, &ctx);
        assert_eq!(app.mods.len(), 2);
    }

    #[test]
    fn a_refresh_asked_for_while_the_mod_editor_is_being_read_still_happens() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("m", "[]")]);
        let ctx = window();
        app.tab = Tab::Editor;
        frame(&mut app, &ctx);
        write(
            &tmp.path().join("store/n/mod.json"),
            br#"{"id":"n","name":"n","version":"1"}"#,
        );
        app.act(Action::Refresh, &ctx);
        read_through(&mut app, &ctx);
        assert_eq!(app.mods.len(), 2);
        assert!(app.editor.opened());
    }

    /// Draws frames until what is being read on another thread has been taken over.
    fn read_through(app: &mut App, ctx: &egui::Context) {
        let started = Instant::now();
        while app.reading.is_some() {
            assert!(started.elapsed() < Duration::from_secs(60), "still reading");
            std::thread::sleep(Duration::from_millis(1));
            frame(app, ctx);
        }
    }

    #[test]
    fn mods_moved_to_a_new_folder_are_still_there_after_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("a", "[]"), ("b", "[]"), ("c", "[]")]);
        let file = app.session.paths.folders.clone();
        assert!(!file.exists(), "no file until there is a folder");
        app.folder_dialog = Some((
            FolderKind::Mods,
            FolderDialog::New {
                name: " Mine ".into(),
                ids: vec!["a".into(), "b".into()],
            },
        ));
        app.confirm_folder();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        let again = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        assert_eq!(
            ["a", "b", "c"].map(|id| folder_of(&again, id)),
            [Some("Mine"), Some("Mine"), None]
        );
    }

    #[test]
    fn auto_categorize_asks_first_and_takes_a_collection_whole() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_collection(tmp.path());
        let gun = app
            .session
            .store
            .root()
            .join("other/data/equipment/guns/x.json");
        write(&gun, b"{}");
        app.change_folders(|f| f.file(&["outside".to_string()], Some("Mine")));
        app.ask_sort();
        assert_eq!(folder_of(&app, "other"), None, "nothing moves unasked");
        app.confirm_folder();
        assert_eq!(
            ["all", "a", "b", "other", "outside", "patch"].map(|id| folder_of(&app, id)),
            [
                Some("Packages"),
                Some("Packages"),
                Some("Packages"),
                Some("Guns"),
                Some("Mine"),
                Some("Other"),
            ]
        );
        app.ask_sort();
        assert!(app.folder_dialog.is_none(), "nothing is left to sort");
    }

    #[test]
    fn a_deleted_mod_leaves_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("a", "[]")]);
        app.change_folders(|f| f.file(&["a".to_string()], Some("Mine")));
        let targets = app.mods.clone();
        app.session.lock().unwrap().delete_mods(&targets).unwrap();
        assert_eq!(folder_of(&app, "a"), None);
        assert_eq!(app.session.folders.as_ref().unwrap().names(), ["Mine"]);
    }

    fn pilot_folder_of<'a>(app: &'a App, name: &str) -> Option<&'a str> {
        app.session
            .pilot_folders
            .as_ref()
            .unwrap()
            .of(&name.to_lowercase())
    }

    #[test]
    fn pilots_moved_to_a_new_folder_are_still_there_after_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let file = app.session.paths.pilot_folders.clone();
        assert!(!file.exists(), "no file until there is a folder");
        app.folder_dialog = Some((
            FolderKind::Pilots,
            FolderDialog::New {
                name: " Aces ".into(),
                ids: vec!["aiko".into(), "beni".into()],
            },
        ));
        app.confirm_folder();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        let again = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        assert_eq!(
            ["Aiko", "Beni", "Cara"].map(|name| pilot_folder_of(&again, name)),
            [Some("Aces"), Some("Aces"), None]
        );
    }

    #[test]
    fn a_deleted_pilot_leaves_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(&dir.join("custom_pilots/Aiko.glb"), b"glb");
        let mut app = app_with_mods(dir, &[]);
        app.change_pilot_folders(|f| f.file(&["aiko".to_string()], Some("Aces")));
        app.session
            .lock()
            .unwrap()
            .delete_pilots(&["Aiko".to_string()])
            .unwrap();
        assert_eq!(pilot_folder_of(&app, "Aiko"), None);
        assert_eq!(
            app.session.pilot_folders.as_ref().unwrap().names(),
            ["Aces"]
        );
    }

    fn messages(app: &App) -> Vec<&str> {
        app.errors.iter().map(|p| p.message.as_str()).collect()
    }

    #[test]
    fn a_good_file_is_added_at_the_games_path_and_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_mods(dir, &[("skin", "[]")]);
        write(
            &dir.join("game/mods/game_files.txt"),
            b"res://assets/a.png\n",
        );
        let picked = dir.join("mine.png");
        image::RgbaImage::new(2, 2).save(&picked).unwrap();
        app.add_replacement("skin", "assets/a.png", &picked);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(
            std::fs::read(app.session.paths.store.join("skin/assets/a.png")).unwrap(),
            std::fs::read(&picked).unwrap()
        );
        assert_eq!(app.editor.replace.of("skin").unwrap(), ["assets/a.png"]);
        assert_eq!(app.editor.replace.shown.as_deref(), Some("skin"));
        assert!(app.editor.selected.is_none());
    }

    #[test]
    fn a_refused_file_leaves_the_mod_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_mods(dir, &[("skin", "[]")]);
        let picked = dir.join("mine.png");
        write(&picked, b"not a picture");
        app.add_replacement("skin", "assets/a.png", &picked);
        let why = text::not_that_picture("png");
        assert_eq!(messages(&app), [text::sound_refused("mine.png", &why)]);
        assert!(!app.session.paths.store.join("skin/assets").exists());
    }

    #[test]
    fn the_mod_editor_is_enabled_by_seven_presses_and_a_confirmation() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let ctx = egui::Context::default();
        let press = |app: &mut App, times| {
            for _ in 0..times {
                app.act(Action::PressVersion, &ctx);
            }
        };
        press(&mut app, 6);
        app.act(Action::CloseSettings, &ctx);
        assert_eq!(app.version_presses, 0, "closing the settings starts over");
        press(&mut app, 9);
        assert_eq!(app.version_presses, UNLOCK_PRESSES);
        app.act(Action::CancelModEditor, &ctx);
        assert!(!app.session.config.mod_editor);
        press(&mut app, 7);
        app.act(Action::EnableModEditor, &ctx);
        let saved = config::load::<Config>(&app.session.paths.config).unwrap();
        assert!(saved.mod_editor);
    }

    #[test]
    fn agent_access_needs_the_mod_editor_and_is_for_one_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let name = tmp.path().file_name().unwrap().to_string_lossy();
        let key = format!(r"Software\NDIVModManagerTest\{name}");
        app.agent_access = Access::at(&key);
        let ctx = egui::Context::default();

        app.act(Action::SetAgentAccess(true), &ctx);
        assert!(!app.agents_allowed(), "the Mod Editor is not unlocked");
        app.session.config.mod_editor = true;
        app.act(Action::SetAgentAccess(true), &ctx);
        assert!(app.agents_allowed());

        let game = app
            .session
            .config
            .game_dir
            .replace(tmp.path().join("other"));
        assert!(!app.agents_allowed(), "another game folder");
        app.session.config.game_dir = game;
        app.act(Action::SetAgentAccess(false), &ctx);
        assert!(!app.agents_allowed());

        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .delete_subkey_all(key)
            .unwrap();
    }

    #[test]
    fn ticking_brings_the_needs_and_unticking_takes_the_dependents() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(
            tmp.path(),
            &[("core", "[]"), ("gun", r#"["core"]"#), ("other", "[]")],
        );
        app.set_mods(vec!["gun".into(), "other".into()], true);
        assert_eq!(on(&app), ["core", "gun", "other"]);
        assert!(app.unmet.is_empty());
        app.set_mods(vec!["core".into()], false);
        assert_eq!(on(&app), ["other"]);
    }

    #[test]
    fn a_need_that_is_not_installed_is_reported_until_it_is_in_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("gun", r#"["core"]"#)]);
        app.set_mods(vec!["gun".into()], true);
        assert_eq!(app.unmet["gun"], ["core"]);
        // An older game doesn't read `requires`, so it skips nothing.
        let changelog = tmp.path().join("game/CHANGELOG.txt");
        write(&changelog, b"0.7.9\n");
        app.refresh();
        assert!(app.unmet.is_empty());
        write(&changelog, b"0.7.10\n");
        app.refresh();
        assert_eq!(app.unmet["gun"], ["core"]);
        // Put there by hand, under any name.
        write(
            &tmp.path().join("game/mods/by_hand/mod.json"),
            br#"{"id":"core","name":"Core","version":"1"}"#,
        );
        app.refresh();
        assert!(app.unmet.is_empty(), "{:?}", app.unmet);
    }

    fn stops(app: &mut App, keys: &[&str]) -> Vec<String> {
        app.ask_delete(Tab::Mods, keys.iter().map(|k| k.to_string()).collect());
        app.pending_delete.take().unwrap().breaks.stops
    }

    #[test]
    fn deleting_a_mod_names_everything_that_needs_it_and_is_not_going_too() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(
            tmp.path(),
            &[
                ("core", "[]"),
                ("lib", r#"["core"]"#),
                ("gun", r#"["lib"]"#),
            ],
        );
        assert_eq!(stops(&mut app, &["core"]), ["gun", "lib"]);
        assert_eq!(stops(&mut app, &["core", "lib"]), ["gun"]);
        assert!(stops(&mut app, &["gun"]).is_empty());
    }

    #[test]
    fn a_needed_mod_with_a_copy_put_in_the_game_by_hand_stops_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("core", "[]"), ("gun", r#"["core"]"#)]);
        write(
            &tmp.path().join("game/mods/by_hand/mod.json"),
            br#"{"id":"core","name":"Core","version":"1"}"#,
        );
        app.refresh();
        assert!(stops(&mut app, &["core"]).is_empty());
    }

    #[test]
    fn a_mod_put_in_the_game_by_hand_is_named_when_its_need_is_deleted() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("core", "[]")]);
        write(
            &tmp.path().join("game/mods/by_hand/mod.json"),
            br#"{"id":"gun","name":"Hand Gun","version":"1","requires":["core"]}"#,
        );
        app.refresh();
        assert_eq!(stops(&mut app, &["core"]), ["Hand Gun"]);
    }

    #[test]
    fn deleting_one_of_two_versions_of_a_needed_mod_stops_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0", "0.2.0"]);
        write(
            &app.session.paths.store.join("gun/mod.json"),
            br#"{"id":"gun","name":"gun","version":"1","requires":["a"]}"#,
        );
        app.refresh();
        let path = app.installed("a")[0].path.clone();
        app.ask_delete_version("a", &path);
        assert!(app.pending_delete.take().unwrap().breaks.stops.is_empty());
        let entry = app
            .mods
            .iter()
            .find(|m| m.manifest.id == "a")
            .unwrap()
            .entry_name();
        assert_eq!(stops(&mut app, &[entry.as_str()]), ["gun"]);
    }

    /// A collection `all` of `a` and `b`, a mod by another author that needs `a`, and a patch by
    /// a third that needs `b` and `other`.
    fn app_with_collection(dir: &Path) -> App {
        let mut app = app_with_mods(dir, &[]);
        for (id, author, requires) in [
            ("all", "Ann", r#"["a","b"]"#),
            ("a", "Ann", "[]"),
            ("b", "Ann", "[]"),
            ("other", "Bo", "[]"),
            ("outside", "Bo", r#"["a"]"#),
            ("patch", "Cy", r#"["b","other"]"#),
        ] {
            let json = format!(
                r#"{{"id":"{id}","name":"{id}","version":"1","author":"{author}","requires":{requires}}}"#
            );
            write(
                &app.session.store.root().join(id).join("mod.json"),
                json.as_bytes(),
            );
        }
        app.refresh();
        assert_eq!(app.collections.keys().collect::<Vec<_>>(), ["all"]);
        app
    }

    #[test]
    fn ticking_a_collection_takes_every_member_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_collection(tmp.path());
        app.set_mods(vec!["other".into()], true);
        app.set_mods(vec!["all".into()], true);
        assert_eq!(on(&app), ["a", "all", "b", "other"]);
        app.set_mods(vec!["all".into()], false);
        assert_eq!(on(&app), ["other"]);
    }

    #[test]
    fn unticking_a_collection_keeps_a_member_an_outside_mod_needs() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_collection(tmp.path());
        app.set_mods(vec!["all".into(), "outside".into()], true);
        app.set_mods(vec!["all".into()], false);
        assert_eq!(on(&app), ["a", "outside"]);
        let ids = &app.collections["all"];
        assert_eq!(
            collection::ticks("all", ids, app.session.enabled()),
            collection::Ticks::Partly
        );
    }

    #[test]
    fn a_patch_folds_nothing_and_unticking_it_leaves_its_needs_on() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_collection(tmp.path());
        app.set_mods(vec!["patch".into()], true);
        app.set_mods(vec!["patch".into()], false);
        assert_eq!(on(&app), ["b", "other"]);
    }

    #[test]
    fn disabling_a_selection_with_a_collection_row_disables_its_members() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_collection(tmp.path());
        app.set_mods(vec!["all".into(), "other".into(), "patch".into()], true);
        app.set_mods(vec!["all".into(), "other".into()], false);
        assert!(on(&app).is_empty(), "{:?}", on(&app));
    }

    /// An extracted package: `all` in the root, its packs in `mods`, and the script parts.
    fn package_folder(dir: &Path) -> PathBuf {
        let package = dir.join("package");
        for (folder, id, requires) in [
            ("all", "all", r#"["a","b"]"#),
            ("mods/a", "a", "[]"),
            ("mods/b", "b", "[]"),
        ] {
            let json = format!(
                r#"{{"id":"{id}","name":"{id}","version":"1","author":"Ann","requires":{requires}}}"#
            );
            write(&package.join(folder).join("mod.json"), json.as_bytes());
        }
        write(&package.join("override.cfg"), b"[autoload]");
        write(&package.join("scripts/boot.gd"), b"extends Node");
        package
    }

    /// Every file in the mods folder, as `/`-separated paths.
    fn stored(app: &App) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for m in &app.mods {
            let entry = m.path.file_name().unwrap().to_string_lossy().into_owned();
            let inside = m.list_files().unwrap();
            files.extend(inside.into_iter().map(|f| format!("{entry}/{f}")));
        }
        assert_eq!(
            std::fs::read_dir(app.session.store.root()).unwrap().count(),
            app.mods.len(),
            "nothing but mods"
        );
        files.sort();
        files
    }

    #[test]
    fn a_dropped_package_folder_adds_its_mods_after_a_confirmation() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let ctx = egui::Context::default();
        app.add_dropped(&package_folder(tmp.path()));
        let found = &app.pending_packages[0];
        assert_eq!((found.new.len(), found.installed), (3, 0));
        assert!(found.has_scripts);
        assert!(app.mods.is_empty(), "nothing before the answer");

        app.act(Action::ConfirmPackage, &ctx);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert!(app.pending_packages.is_empty());
        assert_eq!(stored(&app), ["a/mod.json", "all/mod.json", "b/mod.json"]);
        assert_eq!(app.collections.keys().collect::<Vec<_>>(), ["all"]);
        assert_eq!(app.messages.last(), Some(&text::added_mods(3, "s")));
    }

    #[test]
    fn a_package_counts_installed_mods_and_takes_a_newer_version() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("a", "[]"), ("all", "[]")]);
        let package = package_folder(tmp.path());
        write_version(&package.join("mods/newer"), "a", "3");
        write_version(&package.join("mods/newest"), "b", "2");
        app.add_dropped(&package);
        let found = &app.pending_packages[0];
        // `a` 1 and `all` 1 are there; `a` 3, `b` 1 and `b` 2 are not.
        assert_eq!((found.new.len(), found.installed), (3, 2));

        app.act(Action::ConfirmPackage, &egui::Context::default());
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(in_use(&app, "a"), "3");
        assert_eq!(in_use(&app, "b"), "2", "the highest of the two");
        assert_eq!(installed(&app, "a"), ["3", "1"]);
    }

    #[test]
    fn a_zip_that_cannot_be_read_is_listed_and_the_rest_are_added() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let package = package_folder(tmp.path());
        write(&package.join("mods/broken.zip"), b"not a zip");
        app.add_dropped(&package);
        assert_eq!(app.pending_packages[0].unreadable_names(), ["broken.zip"]);
        app.act(Action::ConfirmPackage, &egui::Context::default());
        assert_eq!(app.mods.len(), 3);
        let damaged = text::not_added("broken.zip", text::add_zip_damaged());
        assert_eq!(messages(&app), [damaged]);
    }

    #[test]
    fn two_dropped_packages_are_asked_about_in_turn_and_cancelling_adds_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let ctx = egui::Context::default();
        let package = package_folder(tmp.path());
        app.add_dropped(&package);
        app.add_dropped(&package);
        app.act(Action::CancelPackage, &ctx);
        assert_eq!(app.pending_packages.len(), 1);
        assert!(app.mods.is_empty());
        app.act(Action::ConfirmPackage, &ctx);
        assert_eq!(app.mods.len(), 3);
    }

    #[test]
    fn a_dropped_folder_without_mods_is_still_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        let empty = tmp.path().join("empty");
        write(&empty.join("readme.txt"), b"hello");
        app.add_dropped(&empty);
        assert!(app.pending_packages.is_empty());
        assert_eq!(app.errors.len(), 1, "{:?}", app.errors);
        assert!(app.errors[0].message.contains(text::no_mod_json_folder()));
    }

    #[test]
    fn a_tree_is_not_saved_over_an_items_unsaved_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("m", "[]")]);
        let gun = app.session.paths.store.join("m/data/equipment/guns/g.json");
        write(&gun, br#"{"name":"G"}"#);
        app.refresh();
        app.act(Action::AddResearch("m".into()), &egui::Context::default());
        let tree = app.editor.selected.clone().unwrap();
        let item = ItemRef {
            mod_id: "m".into(),
            kind: Kind::Gun,
            rel: "data/equipment/guns/g.json".into(),
        };
        let backups = app.session.backups();
        app.editor.select(item.clone(), &app.mods, &backups);
        let open = app.editor.get_mut(&item).unwrap();
        open.doc.set_text("name", "Renamed");
        app.editor.select(tree.clone(), &app.mods, &backups);
        let target = equipment::LockTarget {
            rel: item.rel.clone(),
            key: vec!["requires_tech".into()],
        };
        let open = app.editor.get_mut(&tree).unwrap();
        open.locks.insert(target, Some("n".into()));

        assert!(!app.write_item(ItemWrite::Draft));
        assert_eq!(messages(&app), [text::save_item_first("Renamed")]);
        assert_eq!(std::fs::read(&gun).unwrap(), br#"{"name":"G"}"#);

        app.editor.forget(&item);
        assert!(app.write_item(ItemWrite::Draft), "{:?}", app.errors);
        let saved = std::fs::read_to_string(&gun).unwrap();
        assert!(saved.contains(r#""requires_tech": "n""#), "{saved}");
        assert!(!app.editor.get(&tree).unwrap().dirty());
    }

    #[test]
    fn a_save_that_would_leave_two_mods_needing_each_other_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("a", r#"["b"]"#), ("b", "[]")]);
        write(
            &app.session
                .paths
                .store
                .join("b/data/equipment/racks/r.json"),
            br#"{"name":"R"}"#,
        );
        app.refresh();
        let item = ItemRef {
            mod_id: "b".into(),
            kind: Kind::Rack,
            rel: "data/equipment/racks/r.json".into(),
        };
        let backups = app.session.backups();
        app.editor.select(item, &app.mods, &backups);
        let manifest = app.session.paths.store.join("b/mod.json");
        let saved = std::fs::read(&manifest).unwrap();
        let edit = ManifestEdit {
            author: Some("me".into()),
            requires: Some(vec!["a".into()]),
        };
        app.editor.set_edit("b", edit.clone());

        assert!(!app.write_item(ItemWrite::Draft));
        assert_eq!(messages(&app), [text::needs_loop()]);
        assert_eq!(std::fs::read(&manifest).unwrap(), saved);
        assert_eq!(app.editor.manifest_edit("b"), Some(&edit));
    }

    #[test]
    fn a_dropped_decal_follows_the_player_to_a_new_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(&dir.join("new/NDIV.exe"), b"");
        let mut app = app_with_mods(dir, &[]);
        app.restore_links();
        let incoming = dir.join("downloads/skull.png");
        std::fs::create_dir_all(incoming.parent().unwrap()).unwrap();
        image::RgbaImage::new(2, 2).save(&incoming).unwrap();

        app.add_dropped(&incoming);

        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert!(app.tab == Tab::UserFiles && app.decals_in_front);
        assert_eq!(app.decal_list[0].name, "skull.png");
        assert!(dir.join("game/decals/skull.png").is_file());

        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert!(
            dir.join("new/decals/skull.png").is_file(),
            "{:?}",
            app.errors
        );
    }

    /// An app on `game` with one pilot and one translation switched on, and a second, empty
    /// game folder `new` to move to.
    fn app_with_links(dir: &Path) -> App {
        write(&dir.join("new/NDIV.exe"), b"");
        write(&dir.join("custom_pilots/Aiko.glb"), b"glb");
        write(&dir.join("user_dropbox/el.po"), b"po");
        let mut app = app_with_mods(dir, &[]);
        // `app_with_mods` sets the folder after `App::new`, so this records it.
        app.restore_links();
        app.set_pilots(&["Aiko".into()], true);
        app.wait_until_idle();
        app.set_user_files(FileKind::Translation, &["el.po".into()], true);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        app
    }

    fn in_new(dir: &Path) -> (bool, bool) {
        (
            game::pilots_dir(&dir.join("new"))
                .join("Aiko/Aiko.glb")
                .is_file(),
            game::translations_dir(&dir.join("new"))
                .join("el.po")
                .is_file(),
        )
    }

    fn states(app: &App) -> (PilotState, FileState) {
        (app.pilot_list[0].state, app.translation_list[0].state)
    }

    #[test]
    fn a_new_game_folder_gets_the_pilots_and_user_files_that_were_on() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(in_new(dir), (true, true), "{:?}", app.errors);
        assert_eq!(states(&app), (PilotState::Linked, FileState::Linked));
        assert_eq!(app.messages.last(), Some(&text::links_restored(1, 1)));
        // And back again, where the old links still are.
        app.session.config.game_dir = Some(dir.join("game"));
        app.restore_links();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(states(&app), (PilotState::Linked, FileState::Linked));
    }

    #[test]
    fn a_restore_waits_for_the_game_to_close_even_over_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links_unless(true);
        assert_eq!(in_new(dir), (false, false));
        assert_eq!(app.messages.last(), Some(&text::restore_waiting(1, 1)));
        app.change_config(|_| {});
        let app = App::new(AppPaths::in_dir(dir), &dir.join("new"));
        assert_eq!(in_new(dir), (true, true), "{:?}", app.errors);
    }

    #[test]
    fn a_name_already_in_the_new_folder_is_kept_and_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        let theirs = game::translations_dir(&dir.join("new")).join("el.po");
        write(&theirs, b"theirs");
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(messages(&app), [text::not_restored("el.po")]);
        assert_eq!(states(&app), (PilotState::Linked, FileState::InGame));
        assert_eq!(app.messages.last(), Some(&text::links_restored(1, 0)));
    }

    #[test]
    fn a_link_removed_by_hand_in_the_same_folder_stays_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        let ours = game::translations_dir(&dir.join("game")).join("el.po");
        std::fs::remove_file(&ours).unwrap();
        app.refresh_all();
        assert!(!ours.exists());
    }

    #[test]
    fn a_tick_from_another_process_is_shown_and_kept_by_the_next_one() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("one", "[]"), ("two", "[]")]);
        app.change_config(|_| {});
        let (mut other, errors) = Session::open(AppPaths::in_dir(tmp.path()), tmp.path());
        assert!(errors.is_empty(), "{errors:?}");
        let mods = other.store.scan().unwrap().mods;
        other
            .lock()
            .unwrap()
            .set_mods(&mods, &[], vec!["one".into()], true);
        app.follow_outside_changes(&egui::Context::default());
        assert_eq!(on(&app), ["one"]);
        app.set_mods(vec!["two".into()], true);
        assert_eq!(on(&app), ["one", "two"]);
        other.lock().unwrap();
        assert_eq!(other.enabled().len(), 2);
    }

    #[test]
    fn a_new_mod_goes_to_the_mods_folder_another_process_chose() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("one", "[]")]);
        app.change_config(|_| {});
        let (mut other, errors) = Session::open(AppPaths::in_dir(tmp.path()), tmp.path());
        assert!(errors.is_empty(), "{errors:?}");
        let moved = tmp.path().join("moved");
        {
            let mut locked = other.lock().unwrap();
            locked.config.mods_source = Some(moved.clone());
            locked.save_config().unwrap();
        }
        app.new_mod = Some("Fresh".into());
        app.create_mod();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert!(moved.join("fresh/mod.json").is_file());
    }

    #[test]
    fn what_cannot_be_reached_is_restored_once_it_is_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        std::fs::rename(dir.join("custom_pilots"), dir.join("away")).unwrap();
        std::fs::rename(dir.join("user_dropbox"), dir.join("away_dropbox")).unwrap();
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(app.messages.last(), Some(&text::restore_unreachable(1, 1)));
        std::fs::rename(dir.join("away"), dir.join("custom_pilots")).unwrap();
        std::fs::rename(dir.join("away_dropbox"), dir.join("user_dropbox")).unwrap();
        app.restore_links();
        assert_eq!(in_new(dir), (true, true), "{:?}", app.errors);
        assert_eq!(app.session.config.linked_game_dir, Some(dir.join("new")));
    }

    /// Renames the ticked pilot and translation while the folders that hold them stay.
    fn rename_links(dir: &Path) {
        let pilots = dir.join("custom_pilots");
        std::fs::rename(pilots.join("Aiko"), pilots.join("Beni")).unwrap();
        let files = dir.join("user_dropbox");
        std::fs::rename(files.join("el.po"), files.join("de.po")).unwrap();
    }

    fn both_gone() -> [String; 2] {
        [text::restore_gone("Aiko"), text::restore_gone("el.po")]
    }

    #[test]
    fn a_renamed_item_is_named_once_and_the_others_are_restored() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(&dir.join("user_dropbox/fr.po"), b"po");
        let mut app = app_with_links(dir);
        app.set_user_files(FileKind::Translation, &["fr.po".into()], true);
        rename_links(dir);
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(messages(&app), both_gone());
        assert!(
            game::translations_dir(&dir.join("new"))
                .join("fr.po")
                .is_file()
        );
        assert_eq!(app.session.config.linked_game_dir, Some(dir.join("new")));
        app.restore_links();
        assert_eq!(messages(&app), both_gone());
    }

    #[test]
    fn an_install_stuck_on_renamed_items_is_cleared_at_start() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        rename_links(dir);
        app.session.config.game_dir = Some(dir.join("new"));
        app.change_config(|_| {});
        drop(app);
        let app = App::new(AppPaths::in_dir(dir), &dir.join("new"));
        assert_eq!(messages(&app), both_gone());
        assert_eq!(app.session.config.linked_game_dir, Some(dir.join("new")));
    }

    #[test]
    fn a_gone_item_is_named_while_another_waits_for_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        std::fs::rename(dir.join("custom_pilots"), dir.join("away")).unwrap();
        std::fs::remove_file(dir.join("user_dropbox/el.po")).unwrap();
        app.session.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(messages(&app), [text::restore_gone("el.po")]);
        assert_eq!(app.messages.last(), Some(&text::restore_unreachable(1, 0)));
        std::fs::rename(dir.join("away"), dir.join("custom_pilots")).unwrap();
        app.restore_links();
        assert!(in_new(dir).0, "{:?}", app.errors);
        assert_eq!(messages(&app), [text::restore_gone("el.po")]);
        assert_eq!(app.session.config.linked_game_dir, Some(dir.join("new")));
    }

    /// Writes version `version` of the mod `id` to `dir`, as a folder mod.
    fn write_version(dir: &Path, id: &str, version: &str) {
        let json = format!(r#"{{"id":"{id}","name":"Mod {id}","version":"{version}"}}"#);
        write(&dir.join("mod.json"), json.as_bytes());
    }

    fn write_zip_version(path: &Path, id: &str, version: &str) {
        let json = format!(r#"{{"id":"{id}","name":"Mod {id}","version":"{version}"}}"#);
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        zip.start_file("mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, json.as_bytes()).unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn a_mod_is_a_new_build_only_once_its_link_is_replaced() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("game/mods")).unwrap();
        let mut app = app_with_mods(tmp.path(), &[("b", "[]")]);
        let zip = app.session.paths.store.join("a.zip");
        write_zip_version(&zip, "a", "1");
        app.refresh();
        app.set_mods(vec!["a".into()], true);
        let said = text::build_deployed("Mod a");

        assert!(app.sync_now());
        assert!(!app.messages.contains(&said), "{:?}", app.messages);

        std::fs::remove_file(&zip).unwrap();
        write_zip_version(&zip, "a", "2");
        app.refresh();
        assert!(app.sync_now());
        assert!(app.messages.contains(&said), "{:?}", app.messages);

        app.messages.clear();
        assert!(app.sync_now());
        assert!(app.messages.is_empty(), "{:?}", app.messages);
    }

    /// Drops version `version` of the mod `a` on the window.
    fn drop_version(app: &mut App, version: &str) {
        let from = app.session.exe_dir.join("dropped").join(version).join("a");
        write_version(&from, "a", version);
        app.add_dropped(&from);
    }

    /// An app with `b` at one version, and `a` at each of `versions`, dropped in that order.
    fn app_with_versions(dir: &Path, versions: &[&str]) -> App {
        let mut app = app_with_mods(dir, &[("b", "[]")]);
        for version in versions {
            drop_version(&mut app, version);
        }
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        app
    }

    fn installed<'a>(app: &'a App, id: &str) -> Vec<&'a str> {
        let versions = app.versions.get(id).into_iter().flatten();
        versions.map(|m| m.manifest.version.as_str()).collect()
    }

    fn in_use<'a>(app: &'a App, id: &str) -> &'a str {
        let m = app.mods.iter().find(|m| m.manifest.id == id).unwrap();
        &m.manifest.version
    }

    /// The mods in the game's folder, each with its version.
    fn in_game(dir: &Path) -> Vec<(String, String)> {
        let entries = std::fs::read_dir(game::mods_dir(&dir.join("game")));
        let mut mods: Vec<_> = entries
            .into_iter()
            .flatten()
            .map(|e| {
                let e = e.unwrap();
                let (manifest, _) = store::read_manifest(&e.path()).unwrap();
                (e.file_name().into_string().unwrap(), manifest.version)
            })
            .collect();
        mods.sort();
        mods
    }

    fn entry(name: &str, version: &str) -> (String, String) {
        (name.into(), version.into())
    }

    #[test]
    fn a_dropped_version_joins_its_mod_and_is_the_one_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0", "0.2.0"]);
        assert_eq!(app.mods.len(), 2);
        assert_eq!(installed(&app, "a"), ["0.2.0", "0.1.0"]);
        assert_eq!(in_use(&app, "a"), "0.2.0");
        assert!(installed(&app, "b").is_empty());
        // An older one too, as it was asked for.
        drop_version(&mut app, "0.0.9");
        assert_eq!(in_use(&app, "a"), "0.0.9");
    }

    #[test]
    fn the_chosen_version_is_the_one_linked_and_outlives_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0", "0.2.0"]);
        app.set_mods(vec!["a".into()], true);
        assert!(app.sync_now());
        assert_eq!(in_game(dir), [entry("a", "0.2.0")]);

        app.use_version("a".into(), "0.1.0".into());
        assert_eq!(in_game(dir), [entry("a", "0.2.0")], "until the next launch");
        assert!(app.sync_now());
        assert_eq!(in_game(dir), [entry("a", "0.1.0")]);
        assert_eq!(on(&app), ["a"]);

        let app = App::new(AppPaths::in_dir(dir), dir);
        assert_eq!(in_use(&app, "a"), "0.1.0");
        assert_eq!(on(&app), ["a"]);
    }

    #[test]
    fn a_version_put_there_by_hand_is_used_only_when_none_was_chosen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0"]);
        write_version(&app.session.paths.store.join("by hand"), "a", "0.2.0");
        app.refresh();
        assert_eq!(in_use(&app, "a"), "0.2.0");
        app.use_version("a".into(), "0.1.0".into());
        write_version(&app.session.paths.store.join("newer"), "a", "0.3.0");
        app.refresh();
        assert_eq!(in_use(&app, "a"), "0.1.0");
        // The chosen one is gone, so the highest is used.
        std::fs::remove_dir_all(app.session.paths.store.join("a")).unwrap();
        app.refresh();
        assert_eq!(in_use(&app, "a"), "0.3.0");
    }

    #[test]
    fn a_version_that_is_installed_is_refused_and_its_file_kept() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0"]);
        let marker = app.session.paths.store.join("a/marker");
        write(&marker, b"mine");
        drop_version(&mut app, "0.1.0");
        let refused = text::not_added("a", &text::add_already_stored("0.1.0"));
        assert_eq!(messages(&app), [refused]);
        assert_eq!(std::fs::read(&marker).unwrap(), b"mine");
        assert!(installed(&app, "a").is_empty());
        assert_eq!(
            std::fs::read_dir(&app.session.paths.store).unwrap().count(),
            2
        );
    }

    #[test]
    fn a_version_chosen_by_another_process_is_linked_and_shown() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0", "0.2.0"]);
        app.set_mods(vec!["a".into()], true);
        let (mut other, errors) = Session::open(AppPaths::in_dir(dir), dir);
        assert!(errors.is_empty(), "{errors:?}");
        let older = dir.join("dropped/0.0.9/a");
        write_version(&older, "a", "0.0.9");
        assert!(other.lock().unwrap().add_mod(&older).unwrap().saved.is_ok());
        // Before the window has read its lists again.
        assert!(app.sync_now());
        assert_eq!(in_game(dir), [entry("a", "0.0.9")]);
        app.follow_outside_changes(&egui::Context::default());
        assert_eq!(in_use(&app, "a"), "0.0.9");
        // And the other way, over another change of its own.
        app.use_version("a".into(), "0.2.0".into());
        assert!(other.lock().unwrap().save_config().is_ok());
        assert_eq!(other.scan().unwrap().mods[0].manifest.version, "0.2.0");
    }

    fn delete(app: &mut App, keys: &[&str]) {
        app.ask_delete(Tab::Mods, keys.iter().map(|k| k.to_string()).collect());
        assert!(app.pending_delete.is_some());
        app.confirm_delete();
    }

    #[test]
    fn deleting_a_mod_lists_and_removes_every_version() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0", "0.2.0", "0.3.0"]);
        app.set_mods(vec!["a".into(), "b".into()], true);
        app.session
            .profiles
            .as_mut()
            .unwrap()
            .create("Second")
            .unwrap();
        app.set_mods(vec!["a".into()], true);
        assert!(app.sync_now());

        app.ask_delete(Tab::Mods, vec!["a".into()]);
        let store = app.session.paths.store.clone();
        let asked = &app.pending_delete.as_ref().unwrap().items;
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].name, "Mod a");
        let files = ["a (0.3.0)", "a (0.2.0)", "a"].map(|name| store.join(name));
        assert_eq!(asked[0].paths, files);

        app.confirm_delete();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert!(files.iter().all(|f| !f.exists()));
        assert!(app.mods.iter().all(|m| m.manifest.id != "a"));
        assert!(in_game(dir).iter().all(|(name, _)| name != "a"));
        assert!(!app.session.added.as_ref().unwrap().mods.contains_key("a"));
        assert!(app.session.config.mod_versions.is_empty());
        for profile in ["Second", "Default"] {
            app.select_profile(profile);
            assert!(!on(&app).contains(&"a"), "{profile}");
        }
    }

    #[test]
    fn deleting_several_mods_takes_every_version_of_each() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0", "0.2.0"]);
        write_version(&app.session.paths.store.join("b2"), "b", "2");
        app.refresh();
        delete(&mut app, &["a", "b"]);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(
            std::fs::read_dir(&app.session.paths.store).unwrap().count(),
            0
        );
        assert_eq!(app.messages.last(), Some(&text::deleted_mods(2, "s")));
    }

    fn delete_version(app: &mut App, version: &str) {
        let mut versions = app.installed("a").iter();
        let m = versions.find(|m| m.is_version(version)).unwrap();
        let path = m.path.clone();
        app.ask_delete_version("a", &path);
        app.confirm_delete();
    }

    #[test]
    fn deleting_the_version_in_use_leaves_the_other_in_use_and_ticked() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0", "0.2.0"]);
        app.set_mods(vec!["a".into()], true);
        assert!(app.sync_now());
        app.session
            .added
            .as_mut()
            .unwrap()
            .mods
            .insert("a".into(), 1);

        let path = app.session.paths.store.join("a (0.2.0)");
        app.ask_delete_version("a", &path);
        let asked = &app.pending_delete.as_ref().unwrap().items;
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].name, "Mod a 0.2.0");
        assert_eq!(asked[0].paths, std::slice::from_ref(&path));
        app.confirm_delete();

        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert!(!path.exists());
        assert!(app.session.paths.store.join("a/mod.json").is_file());
        assert_eq!(in_use(&app, "a"), "0.1.0");
        assert!(app.versions.is_empty(), "no list for one version");
        assert_eq!(on(&app), ["a"]);
        assert_eq!(app.session.added.as_ref().unwrap().mods["a"], 1);
        assert_eq!(in_game(dir), [], "its link would have nothing behind it");
        let said = text::deleted_version("Mod a", "0.2.0");
        assert_eq!(app.messages.last(), Some(&said));
        // The choice went with it, so an update put there by hand is used.
        let saved = config::load::<Config>(&app.session.paths.config).unwrap();
        assert!(saved.mod_versions.is_empty());
        assert!(app.sync_now());
        assert_eq!(in_game(dir), [entry("a", "0.1.0")]);
    }

    #[test]
    fn deleting_a_version_unlinks_it_only_when_it_is_the_one_in_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0", "0.2.0", "0.3.0"]);
        app.set_mods(vec!["a".into()], true);
        assert!(app.sync_now());
        delete_version(&mut app, "0.1.0");
        assert_eq!(in_game(dir), [entry("a", "0.3.0")]);
        assert_eq!(app.session.config.mod_versions["a"], "0.3.0");
        // Switched, but not launched since: the game still has the one that goes.
        app.use_version("a".into(), "0.2.0".into());
        delete_version(&mut app, "0.3.0");
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(in_game(dir), []);
        assert_eq!(in_use(&app, "a"), "0.2.0");
    }

    #[test]
    fn a_linked_zip_version_is_unlinked_after_a_switch_to_a_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_versions(dir, &["0.1.0"]);
        let zip = app.session.paths.store.join("a-2.zip");
        write_zip_version(&zip, "a", "0.2.0");
        app.set_mods(vec!["a".into()], true);
        assert!(app.sync_now());
        assert_eq!(in_game(dir), [entry("a.zip", "0.2.0")]);
        app.use_version("a".into(), "0.1.0".into());
        delete_version(&mut app, "0.2.0");
        assert_eq!(in_game(dir), [], "a hard link would outlive the file");
        assert!(!zip.exists());

        write_zip_version(&zip, "a", "0.2.0");
        app.refresh();
        app.use_version("a".into(), "0.2.0".into());
        assert!(app.sync_now());
        app.use_version("a".into(), "0.1.0".into());
        delete(&mut app, &["a"]);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(in_game(dir), []);
    }

    #[test]
    fn a_version_that_cannot_be_deleted_keeps_the_mod() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_versions(tmp.path(), &["0.1.0"]);
        let zip = app.session.paths.store.join("a-2.zip");
        write_zip_version(&zip, "a", "0.2.0");
        app.set_mods(vec!["a".into()], true);
        // Open without sharing, as a program that is still using it would.
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&zip)
            .unwrap();
        delete(&mut app, &["a.zip"]);
        drop(held);
        assert_eq!(app.errors.len(), 1);
        assert!(zip.is_file());
        assert_eq!(in_use(&app, "a"), "0.2.0");
        assert_eq!(on(&app), ["a"]);
        let said = text::deleted_version("Mod a", "0.1.0");
        assert_eq!(app.messages.last(), Some(&said));
    }

    const TWO_SCRIPTS: &str =
        "; mine\r\n[autoload]\r\nOne=\"res://one/one.gd\"\r\nTwo=\"*res://two/two.gd\" ; note\r\n";

    fn app_with_scripts(dir: &Path) -> (App, PathBuf) {
        let game = dir.join("game");
        write(&game.join("override.cfg"), TWO_SCRIPTS.as_bytes());
        write(&game.join("one/one.gd"), b"one");
        write(&game.join("two/two.gd"), b"two");
        (app_with_mods(dir, &[]), game.join("override.cfg"))
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn badges(app: &App) -> Vec<(&str, Badge)> {
        app.scripts
            .rows
            .iter()
            .map(|r| (r.entry.name.as_str(), r.badge))
            .collect()
    }

    fn do_all(app: &mut App, actions: impl IntoIterator<Item = Action>) {
        let ctx = egui::Context::default();
        for action in actions {
            app.act(action, &ctx);
        }
    }

    fn toggle(name: &str) -> Action {
        Action::ToggleScript(name.to_owned())
    }

    #[test]
    fn off_is_written_at_once_and_on_waits_for_the_answer() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        assert_eq!(
            badges(&app),
            [("One", Badge::RunsCode), ("Two", Badge::RunsCode)]
        );

        do_all(&mut app, [toggle("One")]);
        let off = TWO_SCRIPTS.replace("One=", ";ndivmm-off One=");
        assert_eq!(read(&cfg), off);
        assert_eq!(badges(&app)[0], ("One", Badge::Off));

        do_all(&mut app, [toggle("One")]);
        assert!(app.pending_script.is_some());
        assert_eq!(read(&cfg), off);
        do_all(&mut app, [Action::CancelScript]);
        assert!(app.pending_script.is_none());
        assert_eq!(read(&cfg), off);

        do_all(&mut app, [toggle("One"), Action::ConfirmScript]);
        assert_eq!(read(&cfg), TWO_SCRIPTS);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
    }

    #[test]
    fn a_file_changed_since_it_was_read_is_not_written() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        let edited = format!("{TWO_SCRIPTS}; by hand\r\n");
        std::fs::write(&cfg, &edited).unwrap();
        do_all(&mut app, [toggle("One")]);
        assert_eq!(read(&cfg), edited);
        assert_eq!(messages(&app), [text::override_changed()]);
        assert_eq!(app.scripts.bytes, edited.as_bytes());

        do_all(&mut app, [toggle("One"), toggle("One")]);
        assert!(app.pending_script.is_some());
        let off = read(&cfg);
        let edited = format!("{off}; again\r\n");
        std::fs::write(&cfg, &edited).unwrap();
        // The poll reads the list again while the question is open.
        app.refresh_scripts();
        do_all(&mut app, [Action::ConfirmScript]);
        assert_eq!(read(&cfg), edited);
        assert_eq!(messages(&app), [text::override_changed()]);
    }

    #[test]
    fn nothing_is_written_while_the_game_runs() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        do_all(&mut app, [toggle("Two"), toggle("Two")]);
        let before = read(&cfg);
        let exe = tmp.path().join("game/NDIV.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut game = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let running = app.session.game_running();
        do_all(&mut app, [Action::ConfirmScript]);
        let confirmed = (read(&cfg), messages(&app).join("\n"));
        do_all(&mut app, [toggle("One")]);
        let toggled = (read(&cfg), messages(&app).join("\n"));
        game.kill().unwrap();
        game.wait().unwrap();
        assert!(running);
        let refused = text::running_no_script_change().to_owned();
        assert_eq!(confirmed, (before.clone(), refused.clone()));
        assert_eq!(toggled, (before, refused));
    }

    #[test]
    fn changed_scripts_are_marked_until_allowed_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        let game = tmp.path().join("game");
        // Seen for the first time, so recorded without a question.
        let saved = config::load::<Config>(&app.session.paths.config).unwrap();
        assert_eq!(saved.script_hashes[&game].len(), 2);

        write(&game.join("one/lib/extra.gd"), b"new");
        app.refresh();
        assert_eq!(
            badges(&app),
            [("One", Badge::Changed), ("Two", Badge::RunsCode)]
        );
        assert!(app.session.refuse_launch_while_running().is_ok());
        do_all(&mut app, [Action::ReallowScript("One".to_owned())]);
        assert_eq!(badges(&app)[0], ("One", Badge::Changed));
        do_all(&mut app, [Action::ConfirmScript]);
        assert_eq!(badges(&app)[0], ("One", Badge::RunsCode));
        assert_eq!(read(&cfg), TWO_SCRIPTS);

        std::fs::remove_file(game.join("two/two.gd")).unwrap();
        app.refresh();
        assert_eq!(badges(&app)[1], ("Two", Badge::Missing));
    }

    /// Game 0.7.13 writes the whole file again, without comments, when RENDERER changes.
    #[test]
    fn a_script_that_is_off_outlives_the_game_writing_the_file_again() {
        const BY_THE_GAME: &str = concat!(
            "[autoload]\n\nTwo=\"*res://two/two.gd\"\n\n[rendering]\n\n",
            "rendering_device/driver.windows=\"vulkan\"\n\n[ndiv]\n\nrenderer_set=\"vulkan\"\n",
        );
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        do_all(&mut app, [toggle("One")]);

        std::fs::write(&cfg, BY_THE_GAME).unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        assert_eq!(
            badges(&app),
            [("Two", Badge::RunsCode), ("One", Badge::Off)]
        );

        do_all(&mut app, [toggle("One")]);
        assert_eq!(read(&cfg), BY_THE_GAME);
        do_all(&mut app, [Action::ConfirmScript]);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        let on = BY_THE_GAME.replace("two.gd\"\n", "two.gd\"\nOne=\"res://one/one.gd\"\n");
        assert_eq!(read(&cfg), on);
        assert_eq!(
            badges(&app),
            [("Two", Badge::RunsCode), ("One", Badge::RunsCode)]
        );
    }

    #[test]
    fn a_script_that_is_off_is_forgotten_with_its_file_or_once_it_loads_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        do_all(&mut app, [toggle("One")]);
        std::fs::write(&cfg, "[autoload]\nTwo=\"*res://two/two.gd\"\n").unwrap();
        let script = tmp.path().join("game/one/one.gd");
        std::fs::remove_file(&script).unwrap();
        app.refresh();
        assert_eq!(badges(&app), [("Two", Badge::RunsCode)]);

        // Installed again by hand, from another folder.
        write(&tmp.path().join("game/new/one.gd"), b"new");
        std::fs::write(&cfg, "[autoload]\nOne=\"res://new/one.gd\"\n").unwrap();
        app.refresh();
        assert_eq!(app.scripts.rows.len(), 1);
        assert_eq!(app.scripts.rows[0].entry.targets, ["res://new/one.gd"]);
        write(&script, b"one");
        std::fs::write(&cfg, "[autoload]\n").unwrap();
        app.refresh();
        assert!(app.scripts.rows.is_empty());
    }

    #[test]
    fn hashes_are_kept_for_each_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, _) = app_with_scripts(tmp.path());
        let other = tmp.path().join("other");
        write(&other.join("NDIV.exe"), b"");
        write(&other.join("override.cfg"), TWO_SCRIPTS.as_bytes());
        write(&other.join("one/one.gd"), b"different");
        app.session.config.game_dir = Some(other.clone());
        app.refresh();
        assert_eq!(badges(&app)[0], ("One", Badge::RunsCode));
        assert_eq!(app.session.config.script_hashes.len(), 2);
    }

    fn frame(app: &mut App, ctx: &egui::Context) {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| app.frame(ui));
        output.textures_delta.clear();
    }

    fn window() -> egui::Context {
        let ctx = egui::Context::default();
        ui::fonts::install(&ctx, text::lang());
        ui::theme::install(&ctx);
        ctx
    }

    /// Draws frames, with the periodic check always due, until `done`.
    fn check_until(app: &mut App, ctx: &egui::Context, done: impl Fn(&App) -> bool) {
        let started = Instant::now();
        while !done(app) {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "no check did it"
            );
            if app.check.is_none() {
                app.last_poll = Instant::now() - WAIT_POLL;
            }
            frame(app, ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_pilot_the_game_adds_is_listed_after_a_check() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[]);
        write(&tmp.path().join("game/custom_pilots/Aiko/Aiko.glb"), b"glb");
        check_until(&mut app, &window(), |app| {
            app.pilot_list.iter().any(|p| p.name == "Aiko")
        });
    }

    #[test]
    fn a_waiting_build_is_deployed_by_a_check_once_the_game_closes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_mods(dir, &[("skin", "[]")]);
        app.set_mods(vec!["skin".into()], true);
        let exe = dir.join("game/NDIV.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut game = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        app.on_ready(vec![ReadyMod {
            id: "skin".into(),
            path: app.session.paths.store.join("skin"),
        }]);
        let ctx = window();
        app.running = false;
        check_until(&mut app, &ctx, |app| app.running);
        let held = in_game(dir);
        game.kill().unwrap();
        game.wait().unwrap();
        assert_eq!(held, []);
        check_until(&mut app, &ctx, |app| app.waiting.is_empty());
        assert_eq!(in_game(dir), [entry("skin", "1")], "{:?}", app.errors);
    }

    #[test]
    fn a_check_that_saw_no_game_does_not_deploy_once_it_has_started() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_mods(dir, &[("skin", "[]")]);
        app.set_mods(vec!["skin".into()], true);
        let exe = dir.join("game/NDIV.exe");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut game = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        app.on_ready(vec![ReadyMod {
            id: "skin".into(),
            path: app.session.paths.store.join("skin"),
        }]);
        // A check that looked before the game started, and is only now read.
        let (tx, rx) = channel();
        tx.send(poll::Checked {
            pilots: Ok(Vec::new()),
            files: Ok(Default::default()),
            running: false,
            switches: app.switches.clone(),
        })
        .unwrap();
        app.check = Some(rx);
        frame(&mut app, &window());
        let held = in_game(dir);
        game.kill().unwrap();
        game.wait().unwrap();
        assert_eq!(held, []);
        assert!(app.running);
    }

    #[test]
    fn a_check_that_saw_other_switches_reads_the_mods_again() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_mods(dir, &[("one", "[]"), ("two", "[]")]);
        for id in ["one", "two"] {
            write(&app.session.paths.store.join(id).join("data/x.json"), b"{}");
        }
        app.set_mods(vec!["one".into(), "two".into()], true);
        let saved = app.switches.clone();
        app.conflicts.clear();
        app.switches.insert("one/gone".into(), true);
        let (tx, rx) = channel();
        tx.send(poll::Checked {
            pilots: Ok(Vec::new()),
            files: Ok(Default::default()),
            running: false,
            switches: saved.clone(),
        })
        .unwrap();
        app.check = Some(rx);
        frame(&mut app, &window());
        assert_eq!(app.switches, saved);
        assert_eq!(app.conflicts.len(), 1);
    }

    #[test]
    fn a_check_older_than_a_change_of_pilots_does_not_undo_it() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        write(&dir.join("custom_pilots/Aiko.glb"), b"glb");
        let mut app = app_with_mods(dir, &[]);
        app.restore_links();
        app.refresh_pilots();
        let old = app.pilot_list.clone();
        let (tx, rx) = channel();
        app.check = Some(rx);
        app.set_pilots(&["Aiko".into()], true);
        app.wait_until_idle();
        let new = app.pilot_list.clone();
        assert_ne!(new, old, "{:?}", app.errors);
        // Fails when the check has been dropped, as it should have been.
        let _ = tx.send(poll::Checked {
            pilots: Ok(old),
            files: Ok(Default::default()),
            running: false,
            switches: app.switches.clone(),
        });
        frame(&mut app, &window());
        assert_eq!(app.pilot_list, new);
    }
}
