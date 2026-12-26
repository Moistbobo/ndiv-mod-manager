#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ndiv_mod_manager::added::{self, Added};
use ndiv_mod_manager::config::{self, AppPaths, Config};
use ndiv_mod_manager::conflict::{self, Conflict};
use ndiv_mod_manager::deploy::{Deployment, SyncReport};
use ndiv_mod_manager::dropbox::{self, AddOutcome, Dropbox, FileKind, FileState, UserFile};
use ndiv_mod_manager::equipment::{self, Backup, Backups, ItemRef, ModelSlot};
use ndiv_mod_manager::game::MusicPlace;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::link::LinkKind;
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::override_cfg::{self, Entry};
use ndiv_mod_manager::pilots::{Pilot, PilotState, Pilots};
use ndiv_mod_manager::profiles::Profiles;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::replacement;
use ndiv_mod_manager::requires::{self, Refusal};
use ndiv_mod_manager::sound;
use ndiv_mod_manager::store::{self, Store, StoreMod};
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::{self, Nose, Picked};
use ndiv_mod_manager::watch::{self, ReadyMod, WatchEvent, Watcher};
use ndiv_mod_manager::{game, logger};

mod ui;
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
}

struct DeleteItem {
    /// A mod's entry name, or a pilot's or user file's lower case name.
    key: String,
    name: String,
    /// What will be removed from disk, for the user to read.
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Badge {
    RunsCode,
    Off,
    /// The script files differ from when the player last allowed them.
    Changed,
    Missing,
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

/// The entries of these journals that the game folder lacks: those that can be made now, and
/// those whose source cannot be reached. A journal that cannot be read counts as none here, and
/// the restore reports it.
fn lacking(deps: impl Iterator<Item = Deployment>) -> (usize, usize) {
    deps.filter_map(|d| d.lacking().ok())
        .fold((0, 0), |(a, b), (there, away)| (a + there, b + away))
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
    let options = eframe::NativeOptions {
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
    eframe::run_native(
        "NDIV Mod Manager",
        options,
        Box::new(|cc| {
            ui::fonts::install(&cc.egui_ctx, text::lang());
            ui::theme::install(&cc.egui_ctx);
            ui::theme::apply(&cc.egui_ctx, app.config.theme);
            app.pane.preview.render_state = cc.wgpu_render_state.clone();
            app.model_window.preview.render_state = cc.wgpu_render_state.clone();
            app.sheets.set_gpu(cc.wgpu_render_state.as_ref());
            app.start_watch(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}

struct App {
    paths: AppPaths,
    exe_dir: PathBuf,
    config: Config,
    /// False when config.json is there but unreadable, so it must not be written unasked.
    config_read: bool,
    /// `None` when profiles.json or the old ticks could not be read: nothing is ticked, and
    /// nothing is linked or unlinked.
    profiles: Option<Profiles>,
    profile_dialog: Option<ProfileDialog>,
    /// Set while the new mod dialog is open, with the name being typed.
    new_mod: Option<String>,
    store: Store,
    mods: Vec<StoreMod>,
    conflicts: Vec<Conflict>,
    conflicts_open: bool,
    /// Mod ids in the order the game loads them, as far as its MODS list has them.
    load_order: Vec<String>,
    pilot_list: Vec<Pilot>,
    /// `None` when added.json could not be read, so that it is not overwritten.
    added: Option<Added>,
    messages: Vec<String>,
    errors: Vec<String>,
    ctx: Option<egui::Context>,
    watcher: Option<Watcher>,
    tx: Sender<WatchEvent>,
    rx: Receiver<WatchEvent>,
    /// Entry names of finished builds not yet deployed because the game is running.
    waiting: BTreeSet<String>,
    /// Songs dropped while the game was running, to switch on once it has closed.
    pending_music: BTreeSet<(MusicPlace, String)>,
    /// The ticked mods the game will skip, with the mods they need that won't load.
    unmet: BTreeMap<String, Vec<String>>,
    last_poll: Instant,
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
    music_filter: String,
    music_selection: ui::Selection,
    /// Set while the delete dialog is open.
    pending_delete: Option<PendingDelete>,
    /// Set while the editor asks about the selected item.
    pending_confirm: Option<Confirm>,
    /// Set while the launch button asks about unsaved changes.
    pending_launch: bool,
    /// The installed game's version, from its changelog.
    game_version: Option<String>,
    /// The kit's list of files, when the game is new enough for the Multiplayer tab.
    mp_reference: Option<Reference>,
    multiplayer: ui::MultiplayerPane,
    /// The ids that more than one entry of the mods folder has.
    duplicates: BTreeSet<String>,
    /// From the game's modding kit; `None` when it can't be read.
    limits: Option<Limits>,
    /// Whether the settings dialog is open.
    settings_open: bool,
    /// Presses on the version text since the settings were opened. At `UNLOCK_PRESSES` the dialog
    /// that enables the Mod Editor is open.
    version_presses: u8,
    scripts: Scripts,
    /// Set while the dialog that allows a script is open.
    pending_script: Option<PendingScript>,
    /// What the journal says is linked into the game's mods folder.
    deployed: Vec<(String, LinkKind)>,
}

impl App {
    fn new(paths: AppPaths, exe_dir: &Path) -> Self {
        text::set_lang(config::LanguageChoice::System.lang());
        let mut errors = Vec::new();
        let loaded = config::load::<Config>(&paths.config);
        let config_read = loaded.is_ok();
        let mut config = loaded.unwrap_or_else(|e| {
            errors.push(e.to_string());
            Config::default()
        });
        text::set_lang(config.language.lang());
        // Without config.json the old ticks are unknown, so no first profile is made from them.
        let profiles = (config_read || paths.profiles.exists())
            .then(|| Profiles::open(&paths.profiles, &config.enabled))
            .and_then(|p| p.map_err(|e| errors.push(e.to_string())).ok());
        if profiles.is_some() {
            config.enabled.clear();
        }
        // Before detection replaces `game_dir`: a config from before this was recorded made its
        // links in the folder it saved.
        if config.linked_game_dir.is_none() {
            config.linked_game_dir.clone_from(&config.game_dir);
        }
        if let Some(dir) = game::detect_game_dir(exe_dir) {
            config.game_dir = Some(dir);
        } else if config
            .game_dir
            .as_deref()
            .is_some_and(|d| !game::is_game_dir(d))
        {
            config.game_dir = None;
        }
        let added = config::load::<Added>(&paths.added)
            .map_err(|e| errors.push(e.to_string()))
            .ok();
        // Translations and music now share one folder. Carry the old default `localizations\`
        // folder and the journal's paths over once, unless a folder of the user's own was chosen.
        if config_read && config.user_dropbox_source.is_none() {
            let old = paths.user_dropbox.with_file_name("localizations");
            match dropbox::carry_over_library(&old, &paths.user_dropbox, &paths.dropbox_journal) {
                Ok(true) => log::info!(
                    "moved {} to {}",
                    old.display(),
                    paths.user_dropbox.display()
                ),
                Ok(false) => {}
                Err(e) => errors.push(e.to_string()),
            }
        }
        let (tx, rx) = channel();
        let mut app = Self {
            store: Store::new(config.store_dir(&paths)),
            paths,
            exe_dir: exe_dir.to_path_buf(),
            config,
            config_read,
            profiles,
            profile_dialog: None,
            new_mod: None,
            mods: Vec::new(),
            conflicts: Vec::new(),
            conflicts_open: false,
            load_order: Vec::new(),
            pilot_list: Vec::new(),
            added,
            messages: Vec::new(),
            errors,
            ctx: None,
            watcher: None,
            tx,
            rx,
            waiting: BTreeSet::new(),
            pending_music: BTreeSet::new(),
            unmet: BTreeMap::new(),
            last_poll: Instant::now(),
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
            music_filter: String::new(),
            music_selection: ui::Selection::default(),
            pending_delete: None,
            pending_confirm: None,
            pending_launch: false,
            game_version: None,
            mp_reference: None,
            multiplayer: ui::MultiplayerPane::default(),
            duplicates: BTreeSet::new(),
            limits: None,
            settings_open: false,
            version_presses: 0,
            scripts: Scripts::default(),
            pending_script: None,
            deployed: Vec::new(),
        };
        app.read_game_version();
        app.refresh();
        app.recover();
        app.restore_links();
        app
    }

    fn deployment(&self) -> Option<Deployment> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Deployment::new(
            game::mods_dir(game_dir),
            &self.paths.journal,
        ))
    }

    fn pilots(&self) -> Option<Pilots> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Pilots::new(
            self.config.pilots_dir(&self.paths),
            game_dir,
            &self.paths.pilot_journal,
        ))
    }

    fn dropbox(&self) -> Option<Dropbox> {
        let game_dir = self.config.game_dir.as_deref()?;
        Some(Dropbox::new(
            self.config.user_dropbox_dir(&self.paths),
            game_dir,
            &self.paths.dropbox_journal,
        ))
    }

    /// The User Dropbox's folder for `place`.
    fn dropbox_at(&self, place: MusicPlace) -> Option<Dropbox> {
        self.dropbox().map(|d| d.at(place))
    }

    fn recover(&mut self) {
        let pilots = self.pilots().map(|p| p.deployment());
        let folders = MusicPlace::ALL.map(|p| self.dropbox_at(p).map(|d| d.deployment()));
        for dep in [self.deployment(), pilots]
            .into_iter()
            .chain(folders)
            .flatten()
        {
            self.roll_back(&dep);
        }
    }

    fn roll_back(&mut self, dep: &Deployment) {
        match dep.load_journal().and_then(|mut j| dep.recover(&mut j)) {
            Ok(names) if !names.is_empty() => {
                self.messages.push(text::rolled_back(&names.join(", ")));
            }
            Ok(_) => {}
            Err(e) => self.fail(e),
        }
    }

    fn restore_links(&mut self) {
        let running = self.game_running();
        self.restore_links_unless(running);
    }

    /// Puts the pilots and user files that were on into a game folder that has just changed.
    /// While the game is running, or while a source cannot be reached, this says so and the
    /// restore stays pending.
    fn restore_links_unless(&mut self, running: bool) {
        let Some(dir) = self.config.game_dir.clone() else {
            return;
        };
        if !self.config_read || self.config.linked_game_dir.as_ref() == Some(&dir) {
            return;
        }
        // With nothing recorded yet, there is no earlier folder to restore from.
        if self.config.linked_game_dir.is_some() {
            let pilots = self.pilots();
            let files = MusicPlace::ALL.map(|p| self.dropbox_at(p));
            let (ready_pilots, away_pilots) = lacking(pilots.iter().map(Pilots::deployment));
            let (ready_files, away_files) =
                lacking(files.iter().flatten().map(Dropbox::deployment));
            if running {
                if ready_pilots + ready_files > 0 {
                    self.note_once(text::restore_waiting(ready_pilots, ready_files));
                }
                return;
            }
            let away = away_pilots + away_files;
            // A retry with nothing new to make is left alone, as this runs on every poll.
            if away > 0 && ready_pilots + ready_files == 0 {
                return self.note_once(text::restore_unreachable(away_pilots, away_files));
            }
            let restored_pilots = pilots.map_or(0, |p| self.restored(p.restore()));
            let mut restored_files = 0;
            for files in files.into_iter().flatten() {
                restored_files += self.restored(files.restore());
            }
            if restored_pilots + restored_files > 0 {
                self.note(text::links_restored(restored_pilots, restored_files));
            }
            if away > 0 {
                self.note_once(text::restore_unreachable(away_pilots, away_files));
                self.refresh_pilots();
                self.refresh_user_files();
                return;
            }
        }
        self.config.linked_game_dir = Some(dir);
        self.save_config();
        self.refresh_pilots();
        self.refresh_user_files();
    }

    /// Reports what one restore could not do, and counts what it did.
    fn restored(&mut self, report: ndiv_mod_manager::Result<SyncReport>) -> usize {
        match report {
            Ok(report) => {
                for (name, _) in &report.apply.refused {
                    self.fail(text::not_restored(name));
                }
                for (name, why) in &report.apply.failed {
                    self.fail(format!("{name}: {why}"));
                }
                let failed = &report.apply.failed;
                report
                    .created()
                    .iter()
                    .filter(|n| !failed.iter().any(|(f, _)| f == *n))
                    .count()
            }
            Err(e) => {
                self.fail(e);
                0
            }
        }
    }

    fn note_once(&mut self, message: String) {
        if self.messages.last() != Some(&message) {
            self.note(message);
        }
    }

    fn fail(&mut self, e: impl std::fmt::Display) {
        log::error!("{e}");
        self.errors.push(e.to_string());
    }

    fn save_config(&mut self) {
        if let Err(e) = config::save(&self.paths.config, &self.config) {
            self.fail(e);
        }
    }

    /// The mods ticked in the active profile.
    fn enabled(&self) -> &BTreeSet<String> {
        static NONE: BTreeSet<String> = BTreeSet::new();
        self.profiles.as_ref().map_or(&NONE, Profiles::enabled)
    }

    fn save_profiles(&mut self) {
        if let Some(profiles) = &self.profiles
            && let Err(e) = config::save(&self.paths.profiles, profiles)
        {
            self.fail(e);
        }
    }

    /// Takes over the ticks of the profile that has just become active.
    fn on_profile_changed(&mut self) {
        let Some(profiles) = &self.profiles else {
            return;
        };
        let name = profiles.active().to_owned();
        let on = profiles.enabled().len();
        self.waiting.retain(|id| profiles.enabled().contains(id));
        self.save_profiles();
        self.refresh();
        let s = if on == 1 { "" } else { "s" };
        self.note(text::profile_applied(&name, on, s));
    }

    fn select_profile(&mut self, name: &str) {
        if self.profiles.as_mut().is_some_and(|p| p.select(name)) {
            self.on_profile_changed();
        }
    }

    /// The profile dialog's confirm button.
    fn confirm_profile(&mut self) {
        let (Some(dialog), Some(profiles)) = (self.profile_dialog.take(), &mut self.profiles)
        else {
            return;
        };
        let changed = match dialog {
            ProfileDialog::New(name) => profiles.create(&name),
            ProfileDialog::Rename(name) => profiles.rename(&name),
            ProfileDialog::Delete => {
                profiles.delete_active();
                Ok(())
            }
        };
        match changed {
            Ok(()) => self.on_profile_changed(),
            Err(why) => self.fail(why),
        }
    }

    fn refresh(&mut self) {
        match self.store.scan() {
            Ok(scan) => {
                self.mods = scan.mods;
                self.duplicates = scan.duplicates;
                for p in scan.problems {
                    log::warn!("store: {p}");
                }
            }
            Err(e) => self.fail(e),
        }
        let on: Vec<&StoreMod> = self
            .mods
            .iter()
            .filter(|m| self.enabled().contains(&m.manifest.id))
            .collect();
        match conflict::analyze(&on) {
            Ok(mut c) => {
                conflict::name_items(&mut c, &on, self.config.game_dir.as_deref());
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
        self.sync_editor();
        self.multiplayer.forget();
    }

    fn refresh_load_order(&mut self) {
        let settings = game::settings_file().and_then(|path| std::fs::read_to_string(path).ok());
        let listed = game::mods_list_order(&settings.unwrap_or_default());
        let mods: Vec<&ModManifest> = self.mods.iter().map(|m| &m.manifest).collect();
        self.load_order = requires::load_order(&mods, &listed);
    }

    fn refresh_unmet(&mut self) {
        // Read here because the game folder may have just changed.
        let installed = self
            .config
            .game_dir
            .as_deref()
            .and_then(game::installed_version);
        if installed.is_some_and(|v| game::is_older(&v, game::REQUIRES_SINCE)) {
            return self.unmet.clear();
        }
        let mods: Vec<&ModManifest> = self.mods.iter().map(|m| &m.manifest).collect();
        self.unmet = requires::unmet(&mods, self.enabled(), &self.mods_put_in_game());
    }

    /// The ids of the mods in the game's folder that the manager did not put there.
    fn mods_put_in_game(&self) -> BTreeSet<String> {
        self.mods_added_by_hand()
            .into_iter()
            .map(|m| m.id)
            .collect()
    }

    fn mods_added_by_hand(&self) -> Vec<ModManifest> {
        let Some(dir) = self.config.game_dir.as_deref().map(game::mods_dir) else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                !game::is_reserved_entry(&name) && !self.deployed.iter().any(|(n, _)| *n == name)
            })
            .filter_map(|e| store::read_manifest(&e.path()).ok())
            .map(|(manifest, _)| manifest)
            .collect()
    }

    /// Reads `override.cfg` beside the game and the scripts it loads. A script that is on and
    /// was never seen for this game folder already runs, so its files are recorded unasked.
    fn refresh_scripts(&mut self) {
        let config = &self.config;
        let Some(game_dir) = config.game_dir.clone().filter(|d| game::is_game_dir(d)) else {
            self.scripts = Scripts::default();
            return;
        };
        let bytes = override_cfg::read(&game_dir).unwrap_or_else(|e| {
            if e.kind() != std::io::ErrorKind::NotFound {
                log::warn!("{}: {e}", override_cfg::OVERRIDE_FILE);
            }
            Vec::new()
        });
        let settings = game::settings_file();
        let user_dir = settings.as_deref().and_then(Path::parent);
        let allowed = config.script_hashes.get(&game_dir);
        let mut first_seen = Vec::new();
        let mut prints = override_cfg::Fingerprinter::new(&game_dir, user_dir);
        let rows = override_cfg::entries(&bytes)
            .into_iter()
            .map(|entry| {
                let print = prints.of(&entry.targets);
                let seen = allowed.and_then(|a| a.get(&entry.name));
                let badge = match &print {
                    _ if !entry.on => Badge::Off,
                    Some(p) if p.missing => Badge::Missing,
                    Some(p) if seen.is_some_and(|hash| *hash != p.hash) => Badge::Changed,
                    _ => Badge::RunsCode,
                };
                let hash = print.map(|p| p.hash);
                if entry.on
                    && seen.is_none()
                    && let Some(hash) = &hash
                {
                    first_seen.push((entry.name.clone(), hash.clone()));
                }
                ScriptRow { entry, badge, hash }
            })
            .collect();
        self.scripts = Scripts { bytes, rows };
        // A config.json that could not be read is not written over unasked.
        if first_seen.is_empty() || !self.config_read {
            return;
        }
        let allowed = self.config.script_hashes.entry(game_dir).or_default();
        for (name, hash) in first_seen {
            allowed.entry(name).or_insert(hash);
        }
        if let Err(e) = config::save(&self.paths.config, &self.config) {
            log::warn!("script hashes: {e}");
        }
    }

    /// A script's box. Off is written at once; on only asks.
    fn toggle_script(&mut self, name: &str) {
        self.errors.clear();
        if self.game_running() {
            self.fail(text::running_no_script_change());
            return self.refresh_scripts();
        }
        let now = self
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
        let written = self.switch_script(&self.scripts.bytes, name, false);
        if let Err(e) = written {
            self.fail(e);
        }
        self.refresh_scripts();
    }

    fn ask_script(&mut self, name: &str, turn_on: bool) {
        let Some(game_dir) = self.config.game_dir.clone() else {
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
        self.errors.clear();
        if self.config.game_dir.as_ref() != Some(&asked.game_dir) {
            return;
        }
        if asked.turn_on {
            // Against the bytes the dialog was opened on, however often the list was read since.
            let written = self.switch_script(&asked.bytes, &asked.name, true);
            if let Err(e) = written {
                self.fail(e);
                return self.refresh_scripts();
            }
        }
        let allowed = self.config.script_hashes.entry(asked.game_dir).or_default();
        match asked.hash {
            Some(hash) => allowed.insert(asked.name, hash),
            None => allowed.remove(&asked.name),
        };
        self.save_config();
        self.refresh_scripts();
    }

    /// Switches an `override.cfg` script on or off, if the file still holds `seen`.
    fn switch_script(&self, seen: &[u8], name: &str, on: bool) -> ndiv_mod_manager::Result<()> {
        if self.game_running() {
            return Err(ndiv_mod_manager::Error::GameRunning(
                text::running_no_script_change(),
            ));
        }
        let game_dir = self.config.game_dir.as_deref();
        let game_dir = game_dir.ok_or(ndiv_mod_manager::Error::GameNotFound)?;
        override_cfg::replace(
            &game_dir.join(override_cfg::OVERRIDE_FILE),
            seen,
            &override_cfg::switched(seen, name, on),
        )
    }

    /// Dates the mods, pilots, translations and songs seen for the first time.
    fn record_added(&mut self) {
        let Some(added) = &mut self.added else { return };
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
        if changed && let Err(e) = config::save(&self.paths.added, added) {
            self.fail(e);
        }
    }

    /// The Refresh button: reads the game, mods, pilots and user files folders again. It links
    /// and unlinks nothing.
    fn refresh_all(&mut self) {
        self.errors.clear();
        let previous_game_dir = self.config.game_dir.clone();
        if !self
            .config
            .game_dir
            .as_deref()
            .is_some_and(game::is_game_dir)
        {
            self.config.game_dir = game::detect_game_dir(&self.exe_dir);
        }
        if self.config.game_dir != previous_game_dir {
            self.pending_script = None;
        }
        self.read_game_version();
        self.running = self.game_running();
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
        self.pilot_list = match self.pilots() {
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
        let mut translations = Vec::new();
        let mut music = Vec::new();
        for files in MusicPlace::ALL.iter().filter_map(|p| self.dropbox_at(*p)) {
            for file in files.list()? {
                match file.kind {
                    FileKind::Translation => translations.push(file),
                    FileKind::Music => music.push(file),
                }
            }
        }
        self.translation_list = translations;
        self.music_list = music;
        self.record_added();
        Ok(())
    }

    /// Ticks or unticks files in one panel of the User files page.
    fn set_user_files(&mut self, kind: FileKind, keys: &[String], on: bool) {
        self.errors.clear();
        self.restore_links();
        if self.game_running() {
            return self.fail(text::close_before_user_files());
        }
        let list = match kind {
            FileKind::Translation => &self.translation_list,
            FileKind::Music => &self.music_list,
        };
        let changing: Vec<(MusicPlace, String)> = list
            .iter()
            .filter(|l| (l.state != FileState::Off) != on && keys.contains(&l.key()))
            .map(|l| (l.place, l.name.clone()))
            .collect();
        let mut done = 0;
        for (place, name) in changing {
            let Some(files) = self.dropbox_at(place) else {
                return self.fail(ndiv_mod_manager::Error::GameNotFound);
            };
            match files.set(&name, on) {
                Ok(()) => done += 1,
                Err(e) => self.fail(e),
            }
        }
        if done > 0 {
            self.note(match (kind, on) {
                (FileKind::Translation, true) => text::translations_in(done),
                (FileKind::Translation, false) => text::translations_out(done),
                (FileKind::Music, true) => text::music_in(done),
                (FileKind::Music, false) => text::music_out(done),
            });
        }
        self.refresh_user_files();
    }

    /// Moves songs to the folder the game plays at `place`.
    fn move_music(&mut self, keys: &[String], place: MusicPlace) {
        self.errors.clear();
        self.restore_links();
        if self.game_running() {
            return self.fail(text::close_before_user_files());
        }
        let moving: Vec<UserFile> = self
            .music_list
            .iter()
            .filter(|l| l.place != place && keys.contains(&l.key()))
            .cloned()
            .collect();
        let mut done = 0;
        for mut song in moving {
            let (Some(from), Some(to)) = (self.dropbox_at(song.place), self.dropbox_at(place))
            else {
                return self.fail(ndiv_mod_manager::Error::GameNotFound);
            };
            if let Err(e) = from.move_song(&song.name, &to) {
                self.fail(e);
                continue;
            }
            done += 1;
            let old_key = song.key();
            song.place = place;
            if let Some(added) = &mut self.added
                && let Some(date) = added.music.remove(&old_key)
            {
                added.music.insert(song.key(), date);
            }
        }
        if done > 0 {
            self.save_added();
            self.note(text::songs_moved(done, ui::place_name(place)));
        }
        self.refresh_user_files();
    }

    fn delete_user_files(&mut self, items: &[DeleteItem]) {
        let (mut translations, mut music) = (0, 0);
        for item in items {
            let song = self.music_list.iter().find(|f| f.key() == item.key);
            let is_music = song.is_some();
            let place = song.map_or(MusicPlace::Anywhere, |f| f.place);
            let Some(files) = self.dropbox_at(place) else {
                return self.fail(ndiv_mod_manager::Error::GameNotFound);
            };
            if let Err(e) = files.delete(&item.name) {
                self.fail(e);
                continue;
            }
            if is_music {
                music += 1;
            } else {
                translations += 1;
            }
            log::info!("deleted user file {}", item.name);
            if let Some(added) = &mut self.added {
                if is_music {
                    added.music.remove(&item.key);
                } else {
                    added.localizations.remove(&item.key);
                }
            }
        }
        self.save_added();
        self.refresh_user_files();
        if translations > 0 {
            self.note(text::deleted_translations(translations));
        }
        if music > 0 {
            self.note(text::deleted_music(music));
        }
    }

    /// Copies a dropped translation or song into the User Dropbox folder. A new song is switched
    /// on straight away, or queued for when the game closes.
    fn add_user_file(&mut self, path: &Path) {
        self.restore_links();
        let place = dropbox::place_for_drop(&self.music_list, path);
        let Some(files) = self.dropbox_at(place) else {
            return self.fail(ndiv_mod_manager::Error::GameNotFound);
        };
        match files.add_for_drop(path, self.game_running()) {
            Ok(AddOutcome::TranslationAdded(added)) => {
                self.note(text::added_translation(&added.name));
            }
            Ok(AddOutcome::TranslationUpdated { file, .. }) => {
                self.note(text::updated_file(&file.name));
            }
            Ok(AddOutcome::MusicAddedAndOn(added)) => {
                self.note(text::added_music(&added.name));
            }
            Ok(AddOutcome::MusicAddedWaiting(added)) => {
                self.pending_music.insert((place, added.name.clone()));
                self.note(text::added_music_waiting(&added.name));
            }
            Ok(AddOutcome::MusicUpdatedRelinked(added))
            | Ok(AddOutcome::MusicUpdatedOff(added)) => {
                self.note(text::updated_file(&added.name));
            }
            Ok(AddOutcome::MusicUpdatedWaiting(added)) => {
                self.pending_music.insert((place, added.name.clone()));
                self.note(text::updated_file(&added.name));
            }
            Err(e) => self.fail(e),
        }
        self.refresh_user_files();
    }

    /// Switches on songs dropped (or updated) while the game was running. Called from the poll;
    /// a name whose library file is gone is skipped.
    fn try_switch_pending_music(&mut self) {
        if self.pending_music.is_empty() || self.running || self.config.game_dir.is_none() {
            return;
        }
        let pending = std::mem::take(&mut self.pending_music);
        let mut switched = 0;
        for (place, name) in pending {
            let Some(files) = self.dropbox_at(place) else {
                return;
            };
            if !files.library().join(&name).is_file() {
                continue;
            }
            match files.set(&name, true) {
                Ok(()) => switched += 1,
                Err(e) => self.fail(e),
            }
        }
        if switched > 0 {
            self.note(text::music_in(switched));
        }
        self.refresh_user_files();
    }

    fn set_user_dropbox_source(&mut self, source: Option<PathBuf>) {
        let in_game = self.config.game_dir.as_deref().map(game::translations_dir);
        if source.is_some() && source == in_game {
            return self.fail(text::games_own_dropbox_folder());
        }
        self.config.user_dropbox_source = source;
        self.save_config();
        self.refresh_user_files();
    }

    fn sync_pane(&mut self) {
        if let Some(ctx) = &self.ctx {
            self.pane.sync(&self.pilot_list, ctx);
        }
    }

    fn save_pilot(&mut self) {
        self.errors.clear();
        if self.game_running() {
            return self.fail(text::close_before_pilot_save());
        }
        let Some(key) = self.pane.selected.clone() else {
            return;
        };
        let Some(edits) = self.pane.edits(&key).cloned() else {
            return;
        };
        let Some(pilots) = self.pilots() else {
            return self.fail(ndiv_mod_manager::Error::GameNotFound);
        };
        match pilots.save(&key, &edits) {
            Ok(()) => {
                self.pane.discard_draft(&key);
                self.note(text::saved_pilot(&key));
            }
            Err(e) => self.fail(e),
        }
        self.refresh_pilots();
    }

    fn backups(&self) -> Backups {
        Backups::new(&self.paths.edit_backups)
    }

    fn sync_editor(&mut self) {
        let backups = self.backups();
        self.editor
            .sync(&self.mods, &backups, self.config.game_dir.as_deref());
    }

    /// Ctrl+Z and redo belong to the Mod Editor only, and not while a dialog is over it. A focused
    /// text field keeps its own undo, which knows where the cursor is.
    fn editor_shortcuts_enabled(&self, ctx: &egui::Context) -> bool {
        self.tab == Tab::Editor
            && !ctx.text_edit_focused()
            && self.pending_delete.is_none()
            && self.pending_confirm.is_none()
            && !self.pending_launch
            && self.pending_script.is_none()
            && self.profile_dialog.is_none()
            && self.new_mod.is_none()
            && self.editor.replace.dialog.is_none()
            && !self.settings_open
            && !self.conflicts_open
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
        match self.backups().make_default(&item) {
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
        self.errors.clear();
        if self.game_running() {
            self.fail(text::close_before_mod());
            return false;
        }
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
        let written = if write_file
            && item.kind == equipment::Kind::Research
            && matches!(what, ItemWrite::Draft)
        {
            self.backups().save_tree(m, &item, &opened, &new, &locks)
        } else if write_file {
            self.backups().save(m, &item, &opened, &new, &files)
        } else {
            Ok(())
        };
        let written = written.and_then(|()| match &edit {
            Some(edit) => self.backups().set_manifest(m, edit),
            None => Ok(()),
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
        self.errors.clear();
        if self.game_running() {
            return self.fail(text::close_before_mod());
        }
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(mod_id));
        };
        let added = equipment::add_patch(m, target);
        self.show_added(added);
    }

    /// Adds a research tree to a mod, and selects it.
    fn add_research(&mut self, mod_id: &str) {
        self.errors.clear();
        if self.game_running() {
            return self.fail(text::close_before_mod());
        }
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == mod_id) else {
            return self.fail(text::not_in_folder_now(mod_id));
        };
        let added = equipment::add_tree(m);
        self.show_added(added);
    }

    fn show_added(&mut self, added: ndiv_mod_manager::Result<ItemRef>) {
        let added = added.and_then(|item| {
            // An earlier mod of this id may have left backups under the same path.
            self.backups().make_default(&item)?;
            Ok(item)
        });
        match added {
            Ok(item) => {
                self.refresh();
                let backups = self.backups();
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
        self.errors.clear();
        if self.game_running() {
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
        if let Err(e) = equipment::replace_file(m, target, bytes, &self.backups()) {
            return self.fail(e);
        }
        log::info!("editor: replaced {target} in {name}");
        self.player.stop();
        self.note(text::replacement_added(target, &name));
        self.refresh();
        self.editor.show_replacements(mod_id);
    }

    fn play_replacement(&mut self, mod_id: String, rel: String) {
        self.errors.clear();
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
        self.errors.clear();
        match self.store.create(&name) {
            Ok(_) => {
                self.refresh();
                self.editor.show_all();
            }
            Err(e) => self.fail(e),
        }
    }

    /// Puts a sound file the user picks on the selected gun. It reaches the mod on Save.
    fn pick_sound(&mut self, key: &str) {
        self.errors.clear();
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
        open.files.insert(rel, Rc::new(picked.bytes));
        let seconds = picked.seconds;
        self.note(text::sound_added(&name, seconds));
        if let Some(before) = before {
            self.editor.record_change(&item, before);
        }
    }

    /// Puts a model file the user picks on the selected gun or rack. It reaches the mod on Save.
    fn pick_model(&mut self, slot: ModelSlot) {
        self.errors.clear();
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
        self.errors.clear();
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
        files.insert(rel.clone(), Rc::new(bytes));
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
        self.errors.clear();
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
        let game_dir = self.config.game_dir.as_deref();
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

    fn set_mods(&mut self, ids: Vec<String>, on: bool) {
        let asked: BTreeSet<String> = ids.into_iter().collect();
        let mods: Vec<&ModManifest> = self.mods.iter().map(|m| &m.manifest).collect();
        let mut also = if on {
            &requires::needs_of(&mods, &asked) - &self.mods_put_in_game()
        } else {
            requires::dependents_of(&mods, &asked)
        };
        also.retain(|id| self.enabled().contains(id) != on);
        let Some(profiles) = &mut self.profiles else {
            return;
        };
        for id in asked.iter().chain(&also) {
            profiles.set(id, on);
        }
        self.save_profiles();
        self.refresh();
        if !also.is_empty() {
            let ids = also.into_iter().collect::<Vec<_>>().join(", ");
            self.note(if on {
                text::also_ticked(&ids)
            } else {
                text::also_unticked(&ids)
            });
        }
    }

    fn set_pilots(&mut self, names: &[String], on: bool) {
        self.errors.clear();
        self.restore_links();
        if self.game_running() {
            return self.fail(text::close_before_pilots());
        }
        let Some(pilots) = self.pilots() else {
            return self.fail(ndiv_mod_manager::Error::GameNotFound);
        };
        // Only those not already there: switching on a pilot the game added would fail.
        let changing: Vec<String> = self
            .pilot_list
            .iter()
            .filter(|p| (p.state != PilotState::Off) != on && names.contains(&p.name))
            .map(|p| p.name.clone())
            .collect();
        let mut done = Vec::new();
        for name in changing {
            match pilots.set(&name, on) {
                Ok(()) => done.push(name),
                Err(e) => self.fail(e),
            }
        }
        match done.as_slice() {
            [] => {}
            [one] if on => self.note(text::pilot_in(one)),
            [one] => self.note(text::pilot_out(one)),
            many if on => self.note(text::pilots_in(many.len())),
            many => self.note(text::pilots_out(many.len())),
        }
        self.refresh_pilots();
    }

    /// Opens the delete dialog for these mod entry names, pilot or user file keys.
    fn ask_delete(&mut self, tab: Tab, keys: Vec<String>) {
        self.errors.clear();
        if self.game_running() {
            return self.fail(text::close_before_delete());
        }
        let mut items = Vec::new();
        let mut file_kind = None;
        match tab {
            Tab::Mods => {
                for m in &self.mods {
                    let key = m.entry_name();
                    if keys.contains(&key) {
                        items.push(DeleteItem {
                            key,
                            name: m.manifest.name.clone(),
                            paths: vec![m.path.clone()],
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
                    .filter(|l| keys.contains(&l.key()))
                    .cloned()
                    .collect();
                for file in listed {
                    let Some(files) = self.dropbox_at(file.place) else {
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
                let Some(pilots) = self.pilots() else {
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
            self.pending_delete = Some(PendingDelete {
                tab,
                file_kind,
                items,
            });
        }
    }

    /// The dialog's Delete button.
    fn confirm_delete(&mut self) {
        let Some(pending) = self.pending_delete.take() else {
            return;
        };
        self.errors.clear();
        self.restore_links();
        if self.game_running() {
            return self.fail(text::close_before_delete());
        }
        match pending.tab {
            Tab::Mods => self.delete_mods(&pending.items),
            Tab::Pilots => self.delete_pilots(&pending.items),
            Tab::UserFiles => self.delete_user_files(&pending.items),
            Tab::Editor | Tab::Multiplayer => {}
        }
    }

    fn delete_mods(&mut self, items: &[DeleteItem]) {
        let targets: Vec<StoreMod> = self
            .mods
            .iter()
            .filter(|m| items.iter().any(|i| i.key == m.entry_name()))
            .cloned()
            .collect();
        // Out of the game first: a hard link or a copy would outlive the mod.
        let mut kept = BTreeSet::new();
        if let Some(dep) = self.deployment() {
            let names = targets.iter().map(StoreMod::entry_name).collect();
            match dep.unlink(&names) {
                Ok(report) => {
                    for (name, why) in report.refused.into_iter().chain(report.failed) {
                        self.fail(text::mod_not_deleted(&name, &why));
                        kept.insert(name);
                    }
                }
                Err(e) => return self.fail(e),
            }
        }
        let mut deleted = 0;
        for m in targets.iter().filter(|m| !kept.contains(&m.entry_name())) {
            if let Err(e) = self.store.delete(m) {
                self.fail(e);
                continue;
            }
            deleted += 1;
            let id = &m.manifest.id;
            log::info!("deleted {}", m.path.display());
            if let Some(profiles) = &mut self.profiles {
                profiles.forget_mod(id);
            }
            self.waiting.remove(id);
            self.editor.forget_mod(id);
            if let Some(added) = &mut self.added {
                added.mods.remove(id);
            }
        }
        self.save_profiles();
        self.save_added();
        self.refresh();
        if deleted > 0 {
            let s = if deleted == 1 { "" } else { "s" };
            self.note(text::deleted_mods(deleted, s));
        }
    }

    fn delete_pilots(&mut self, items: &[DeleteItem]) {
        let Some(pilots) = self.pilots() else {
            return self.fail(ndiv_mod_manager::Error::GameNotFound);
        };
        let mut deleted = 0;
        for item in items {
            if let Err(e) = pilots.delete(&item.name) {
                self.fail(e);
                continue;
            }
            deleted += 1;
            log::info!("deleted pilot {}", item.name);
            self.pane.discard_draft(&item.key);
            if let Some(added) = &mut self.added {
                added.pilots.remove(&item.key);
            }
        }
        self.save_added();
        self.refresh_pilots();
        if deleted > 0 {
            let s = if deleted == 1 { "" } else { "s" };
            self.note(text::deleted_pilots(deleted, s));
        }
    }

    fn save_added(&mut self) {
        if let Some(added) = &self.added
            && let Err(e) = config::save(&self.paths.added, added)
        {
            self.fail(e);
        }
    }

    fn set_pilots_source(&mut self, source: Option<PathBuf>) {
        let game_pilots = self.config.game_dir.as_deref().map(game::pilots_dir);
        if source.is_some() && source == game_pilots {
            return self.fail(text::games_own_folder());
        }
        self.config.pilots_source = source;
        self.save_config();
        self.refresh_pilots();
    }

    fn read_game_version(&mut self) {
        self.game_version = self
            .config
            .game_dir
            .as_deref()
            .and_then(game::installed_version);
        self.limits = self.config.game_dir.as_deref().and_then(Limits::for_game);
        let old = self
            .game_version
            .as_deref()
            .is_some_and(|v| game::is_older(v, game::MULTIPLAYER_TAB_SINCE));
        let kit = self.config.game_dir.as_deref().filter(|_| !old);
        self.mp_reference = kit.and_then(|dir| Reference::load(&game::modding_kit_reference(dir)));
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

    /// The journal's entries that are still in the game's mods folder.
    fn try_refresh_deployed(&mut self) -> ndiv_mod_manager::Result<()> {
        self.deployed.clear();
        let Some(dep) = self.deployment() else {
            return Ok(());
        };
        // A presence check only: verifying a copied mod would hash it on every tick.
        self.deployed = dep
            .load_journal()?
            .entries
            .into_iter()
            .filter(|(n, _)| std::fs::symlink_metadata(dep.mods_dir.join(n)).is_ok())
            .map(|(n, e)| (n, e.kind))
            .collect();
        Ok(())
    }

    fn add_dropped(&mut self, path: &Path) {
        let is_model = path.is_file()
            && path.extension().is_some_and(|e| {
                game::PILOT_MODEL_EXTENSIONS
                    .iter()
                    .any(|m| e.eq_ignore_ascii_case(m))
            });
        if dropbox::is_user_file(path) {
            self.tab = Tab::UserFiles;
            return self.add_user_file(path);
        }
        self.tab = if is_model { Tab::Pilots } else { Tab::Mods };
        if is_model {
            match self.pilots().map(|p| p.add(path)) {
                Some(Ok(name)) => self.note(text::added_pilot(&name)),
                Some(Err(e)) => self.fail(e),
                None => self.fail(ndiv_mod_manager::Error::GameNotFound),
            }
            return self.refresh_pilots();
        }
        match self.store.add(path) {
            Ok(m) => {
                self.messages.push(text::added_mod(&m.manifest.name));
                log::info!("added {}", m.manifest.id);
            }
            Err(e) => self.fail(e),
        }
        self.refresh();
    }

    fn note(&mut self, message: String) {
        log::info!("{message}");
        self.messages.push(message);
        if self.messages.len() > MAX_MESSAGES {
            self.messages.remove(0);
        }
    }

    fn game_running(&self) -> bool {
        self.config.game_dir.as_deref().is_some_and(|dir| {
            game::is_running(dir, game::running_exes().iter().map(PathBuf::as_path))
        })
    }

    /// recover -> plan -> apply, the same for Launch and for a finished build.
    fn sync_now(&mut self) -> bool {
        let Some(dep) = self.deployment() else {
            self.fail(ndiv_mod_manager::Error::GameNotFound);
            return false;
        };
        if self.profiles.is_none() {
            self.fail(text::profiles_not_read());
            return false;
        }
        match dep.sync_enabled(&self.mods, self.enabled()) {
            Ok(report) => {
                self.waiting.clear();
                for n in &report.rolled_back {
                    self.note(text::rolled_back(n));
                }
                for (name, why) in report.apply.refused.iter().chain(&report.apply.failed) {
                    self.fail(format!("{name}: {why}"));
                }
                for name in &report.apply.source_missing {
                    self.note(text::source_missing(game::entry_id(name)));
                }
                for name in report.created() {
                    self.note(text::build_deployed(game::entry_id(name)));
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
        if self.game_running() {
            return self.fail(text::running_no_launch());
        }
        if self.editor.has_unsaved() || self.pane.has_unsaved() {
            self.pending_launch = true;
            return;
        }
        self.launch();
    }

    fn launch(&mut self) {
        self.messages.clear();
        if self.game_running() {
            return self.fail(text::running_no_launch());
        }
        if !self.sync_now() {
            return;
        }
        if let Some(dir) = self.config.game_dir.clone() {
            match game::launch(&dir) {
                Ok(()) => self.note(text::game_started().into()),
                Err(e) => self.fail(e),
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
        let root = self.store.root().to_path_buf();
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

    fn on_ready(&mut self, ready: Vec<ReadyMod>) {
        let known: BTreeSet<String> = self.mods.iter().map(|m| m.manifest.id.clone()).collect();
        self.refresh();
        let mut deploy_now = false;
        for r in ready {
            log::info!("watch: {} is ready", r.id);
            if !known.contains(&r.id) {
                self.note(text::new_mod(&r.id));
            }
            if self.enabled().contains(&r.id) {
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
        self.running = self.game_running();
        self.restore_links_unless(self.running);
        self.try_switch_pending_music();
        if self.waiting.is_empty() || self.config.game_dir.is_none() {
            return;
        }
        if self.running {
            let msg = text::update_waiting().to_string();
            if self.messages.last() != Some(&msg) {
                self.note(msg);
            }
            return;
        }
        self.sync_now();
    }

    fn act(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::SetMods(ids, on) => self.set_mods(ids, on),
            Action::SelectProfile(name) => self.select_profile(&name),
            Action::AskProfile(dialog) => self.profile_dialog = Some(dialog),
            Action::ConfirmProfile => self.confirm_profile(),
            Action::CancelProfile => self.profile_dialog = None,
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
            Action::Refresh => self.refresh_all(),
            Action::PickGameDir => self.pick_game_dir(),
            Action::PickModsSource => {
                if let Some(dir) = pick_folder(text::mods_folder_hover(), Some(self.store.root())) {
                    self.set_mods_source(Some(dir));
                }
            }
            Action::DefaultModsSource => self.set_mods_source(None),
            Action::SetPilots(names, on) => self.set_pilots(&names, on),
            Action::OpenLocation(path) => {
                self.errors.clear();
                if !path.exists() {
                    self.fail(text::no_longer_there(&path.display().to_string()));
                } else if let Err(e) = ndiv_mod_manager::reveal::reveal(&path) {
                    self.fail(text::explorer_failed(&e.to_string()));
                }
            }
            Action::AskDelete(tab, keys) => self.ask_delete(tab, keys),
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
                let backups = self.backups();
                self.editor.show_mod(&id, &self.mods, &backups);
                self.tab = Tab::Editor;
                if let Some(item) = self.editor.selected.clone() {
                    self.follow_editor_item(&item);
                }
            }
            Action::SelectItem(item) => {
                self.model_window.finish_drag(&mut self.editor);
                self.model_window.stop_tool();
                let backups = self.backups();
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
                self.config.rpm = rpm;
                self.save_config();
            }
            Action::AskRestore => self.pending_confirm = Some(Confirm::Restore),
            Action::AskOverwrite => self.pending_confirm = Some(Confirm::Overwrite),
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
                    Some(&self.config.pilots_dir(&self.paths)),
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
                    Some(&self.config.user_dropbox_dir(&self.paths)),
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
            Action::SetTheme(choice) => {
                self.config.theme = choice;
                self.save_config();
                ui::theme::apply(ctx, choice);
            }
            Action::SetLanguage(choice) => {
                self.config.language = choice;
                self.save_config();
                text::set_lang(choice.lang());
                ui::fonts::install(ctx, text::lang());
                // What has already been said stays in the old language, so drop it and read
                // the folders again.
                self.errors.clear();
                self.messages.clear();
                self.refresh();
            }
            Action::DismissErrors => self.errors.clear(),
            Action::ToggleScript(name) => self.toggle_script(&name),
            Action::ReallowScript(name) => self.ask_script(&name, false),
            Action::ConfirmScript => self.confirm_script(),
            Action::CancelScript => self.pending_script = None,
            Action::OpenSettings => self.settings_open = true,
            Action::CloseSettings => {
                self.settings_open = false;
                self.version_presses = 0;
            }
            Action::PressVersion => {
                if !self.config.mod_editor {
                    self.version_presses = (self.version_presses + 1).min(UNLOCK_PRESSES);
                }
            }
            Action::EnableModEditor => {
                self.config.mod_editor = true;
                self.version_presses = 0;
                self.save_config();
            }
            Action::CancelModEditor => self.version_presses = 0,
            Action::OpenConflicts => {
                // The order may have been changed in the game since the last refresh.
                self.refresh_load_order();
                self.conflicts_open = true;
            }
            Action::CloseConflicts => self.conflicts_open = false,
        }
    }

    fn set_mods_source(&mut self, source: Option<PathBuf>) {
        self.config.mods_source = source;
        self.save_config();
        self.store = Store::new(self.config.store_dir(&self.paths));
        self.editor = ui::EditorPane::default();
        self.refresh();
        self.restart_watch();
        self.note(text::mods_folder_now(&self.store.root().display()));
    }
    fn pick_game_dir(&mut self) {
        let current = self.config.game_dir.as_deref();
        let Some(dir) = pick_folder(text::choose_game_dialog(), current) else {
            return;
        };
        if game::is_game_dir(&dir) {
            self.config.game_dir = Some(dir);
            self.pending_script = None;
            self.save_config();
            self.recover();
            self.restore_links();
            self.read_game_version();
            self.refresh_deployed();
            self.refresh_pilots();
            self.refresh_user_files();
            self.refresh_scripts();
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
        let backups = self.backups();
        self.editor.select(item.clone(), &self.mods, &backups);
        let source =
            match self
                .editor
                .model_source(&item, &self.mods, self.config.game_dir.as_deref())
            {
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        for p in dropped {
            self.add_dropped(&p);
        }
        while let Ok(event) = self.rx.try_recv() {
            match event {
                WatchEvent::Ready(ready) => self.on_ready(ready),
                WatchEvent::Failed(e) => self.fail(e),
            }
        }
        if self.last_poll.elapsed() >= WAIT_POLL {
            self.try_auto_sync();
            self.refresh_pilots();
            self.refresh_user_files();
            self.refresh_scripts();
        }
        ui.request_repaint_after(WAIT_POLL);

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

#[cfg(test)]
mod tests {
    use super::*;
    use ndiv_mod_manager::equipment::Kind;
    use ndiv_mod_manager::manifest::ManifestEdit;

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
        app.config.game_dir = Some(dir.join("game"));
        app.refresh();
        app
    }

    fn on(app: &App) -> Vec<&str> {
        app.enabled().iter().map(String::as_str).collect()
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
            std::fs::read(app.paths.store.join("skin/assets/a.png")).unwrap(),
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
        assert_eq!(app.errors, [text::sound_refused("mine.png", &why)]);
        assert!(!app.paths.store.join("skin/assets").exists());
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
        assert!(!app.config.mod_editor);
        press(&mut app, 7);
        app.act(Action::EnableModEditor, &ctx);
        let saved = config::load::<Config>(&app.paths.config).unwrap();
        assert!(saved.mod_editor);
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

    #[test]
    fn a_tree_is_not_saved_over_an_items_unsaved_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app_with_mods(tmp.path(), &[("m", "[]")]);
        let gun = app.paths.store.join("m/data/equipment/guns/g.json");
        write(&gun, br#"{"name":"G"}"#);
        app.refresh();
        app.act(Action::AddResearch("m".into()), &egui::Context::default());
        let tree = app.editor.selected.clone().unwrap();
        let item = ItemRef {
            mod_id: "m".into(),
            kind: Kind::Gun,
            rel: "data/equipment/guns/g.json".into(),
        };
        let backups = app.backups();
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
        assert_eq!(app.errors, [text::save_item_first("Renamed")]);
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
            &app.paths.store.join("b/data/equipment/racks/r.json"),
            br#"{"name":"R"}"#,
        );
        app.refresh();
        let item = ItemRef {
            mod_id: "b".into(),
            kind: Kind::Rack,
            rel: "data/equipment/racks/r.json".into(),
        };
        let backups = app.backups();
        app.editor.select(item, &app.mods, &backups);
        let manifest = app.paths.store.join("b/mod.json");
        let saved = std::fs::read(&manifest).unwrap();
        let edit = ManifestEdit {
            author: Some("me".into()),
            requires: Some(vec!["a".into()]),
        };
        app.editor.set_edit("b", edit.clone());

        assert!(!app.write_item(ItemWrite::Draft));
        assert_eq!(app.errors, [text::needs_loop()]);
        assert_eq!(std::fs::read(&manifest).unwrap(), saved);
        assert_eq!(app.editor.manifest_edit("b"), Some(&edit));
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
        app.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(in_new(dir), (true, true), "{:?}", app.errors);
        assert_eq!(states(&app), (PilotState::Linked, FileState::Linked));
        assert_eq!(app.messages.last(), Some(&text::links_restored(1, 1)));
        // And back again, where the old links still are.
        app.config.game_dir = Some(dir.join("game"));
        app.restore_links();
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        assert_eq!(states(&app), (PilotState::Linked, FileState::Linked));
    }

    #[test]
    fn a_restore_waits_for_the_game_to_close_even_over_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        app.config.game_dir = Some(dir.join("new"));
        app.restore_links_unless(true);
        assert_eq!(in_new(dir), (false, false));
        assert_eq!(app.messages.last(), Some(&text::restore_waiting(1, 1)));
        app.save_config();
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
        app.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs");
        assert_eq!(app.errors, [text::not_restored("el.po")]);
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
    fn what_cannot_be_reached_is_restored_once_it_is_back() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut app = app_with_links(dir);
        std::fs::rename(dir.join("custom_pilots"), dir.join("away")).unwrap();
        std::fs::rename(dir.join("user_dropbox/el.po"), dir.join("away.po")).unwrap();
        app.config.game_dir = Some(dir.join("new"));
        app.restore_links();
        assert_eq!(app.messages.last(), Some(&text::restore_unreachable(1, 1)));
        // Another tick in the meantime must not drop what is still to be restored.
        write(&dir.join("user_dropbox/fr.po"), b"po");
        app.set_user_files(FileKind::Translation, &["fr.po".into()], true);
        assert!(app.errors.is_empty(), "{:?}", app.errors);
        std::fs::rename(dir.join("away"), dir.join("custom_pilots")).unwrap();
        std::fs::rename(dir.join("away.po"), dir.join("user_dropbox/el.po")).unwrap();
        app.restore_links();
        assert_eq!(in_new(dir), (true, true), "{:?}", app.errors);
        assert_eq!(app.config.linked_game_dir, Some(dir.join("new")));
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
        assert_eq!(app.errors, [text::override_changed()]);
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
        assert_eq!(app.errors, [text::override_changed()]);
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
        let running = app.game_running();
        do_all(&mut app, [Action::ConfirmScript]);
        let confirmed = (read(&cfg), app.errors.clone());
        do_all(&mut app, [toggle("One")]);
        let toggled = (read(&cfg), app.errors.clone());
        game.kill().unwrap();
        game.wait().unwrap();
        assert!(running);
        let refused = vec![text::running_no_script_change().to_owned()];
        assert_eq!(confirmed, (before.clone(), refused.clone()));
        assert_eq!(toggled, (before, refused));
    }

    #[test]
    fn changed_scripts_are_marked_until_allowed_again() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, cfg) = app_with_scripts(tmp.path());
        let game = tmp.path().join("game");
        // Seen for the first time, so recorded without a question.
        let saved = config::load::<Config>(&app.paths.config).unwrap();
        assert_eq!(saved.script_hashes[&game].len(), 2);

        write(&game.join("one/lib/extra.gd"), b"new");
        app.refresh();
        assert_eq!(
            badges(&app),
            [("One", Badge::Changed), ("Two", Badge::RunsCode)]
        );
        do_all(&mut app, [Action::ReallowScript("One".to_owned())]);
        assert_eq!(badges(&app)[0], ("One", Badge::Changed));
        do_all(&mut app, [Action::ConfirmScript]);
        assert_eq!(badges(&app)[0], ("One", Badge::RunsCode));
        assert_eq!(read(&cfg), TWO_SCRIPTS);

        std::fs::remove_file(game.join("two/two.gd")).unwrap();
        app.refresh();
        assert_eq!(badges(&app)[1], ("Two", Badge::Missing));
    }

    #[test]
    fn hashes_are_kept_for_each_game_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut app, _) = app_with_scripts(tmp.path());
        let other = tmp.path().join("other");
        write(&other.join("NDIV.exe"), b"");
        write(&other.join("override.cfg"), TWO_SCRIPTS.as_bytes());
        write(&other.join("one/one.gd"), b"different");
        app.config.game_dir = Some(other.clone());
        app.refresh();
        assert_eq!(badges(&app)[0], ("One", Badge::RunsCode));
        assert_eq!(app.config.script_hashes.len(), 2);
    }
}
