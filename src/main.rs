#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ndiv_mod_manager::added::{self, Added};
use ndiv_mod_manager::config::{self, AppPaths, Config};
use ndiv_mod_manager::conflict::{self, Conflict};
use ndiv_mod_manager::deploy::Deployment;
use ndiv_mod_manager::equipment::{self, Backup, Backups};
use ndiv_mod_manager::link::LinkKind;
use ndiv_mod_manager::pilots::{Pilot, PilotState, Pilots};
use ndiv_mod_manager::profiles::Profiles;
use ndiv_mod_manager::sound;
use ndiv_mod_manager::store::{Store, StoreMod};
use ndiv_mod_manager::watch::{self, ReadyMod, WatchEvent, Watcher};
use ndiv_mod_manager::{game, logger};

mod ui;
use ui::Action;

/// Which page the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Mods,
    Pilots,
    Editor,
}

/// How often the game-running check repeats, which is also how often a waiting update retries.
const WAIT_POLL: Duration = Duration::from_secs(3);
const TITLE: &str = concat!("NDIV Mod Manager ", env!("CARGO_PKG_VERSION"));
/// Newest messages kept on screen; the log file has all of them.
const MAX_MESSAGES: usize = 8;

/// What the delete dialog is asking about.
struct PendingDelete {
    /// The page the items are on.
    tab: Tab,
    items: Vec<DeleteItem>,
}

struct DeleteItem {
    /// A mod's entry name, or a pilot's lower case name.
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

/// The open profile dialog, with the name being typed.
enum ProfileDialog {
    New(String),
    Rename(String),
    Delete,
}

/// Opens Explorer on the folder holding `path`, with it highlighted.
fn reveal(path: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    // Explorer ignores a path with forward slashes, and reads its own command line.
    let path: PathBuf = path.components().collect();
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(drop)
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
            ui::theme::install(&cc.egui_ctx);
            ui::theme::apply(&cc.egui_ctx, app.config.theme);
            app.pane.preview.render_state = cc.wgpu_render_state.clone();
            app.start_watch(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}

struct App {
    paths: AppPaths,
    exe_dir: PathBuf,
    config: Config,
    /// `None` when profiles.json or the old ticks could not be read: nothing is ticked, and
    /// nothing is linked or unlinked.
    profiles: Option<Profiles>,
    profile_dialog: Option<ProfileDialog>,
    store: Store,
    mods: Vec<StoreMod>,
    conflicts: Vec<Conflict>,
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
    last_poll: Instant,
    /// Whether the game was running at the last poll.
    running: bool,
    /// Text in the mod list's filter box, and what it searches.
    filter: String,
    filter_field: ui::FilterField,
    /// Text in the pilot list's filter box.
    pilot_filter: String,
    tab: Tab,
    pane: ui::PilotPane,
    editor: ui::EditorPane,
    mod_selection: ui::Selection,
    pilot_selection: ui::Selection,
    /// Set while the delete dialog is open.
    pending_delete: Option<PendingDelete>,
    /// The installed game's version, from its changelog.
    game_version: Option<String>,
    /// Whether the settings dialog is open.
    settings_open: bool,
    /// What the journal says is linked into the game's mods folder.
    deployed: Vec<(String, LinkKind)>,
}

impl App {
    fn new(paths: AppPaths, exe_dir: &Path) -> Self {
        let mut errors = Vec::new();
        let loaded = config::load::<Config>(&paths.config);
        let config_read = loaded.is_ok();
        let mut config = loaded.unwrap_or_else(|e| {
            errors.push(e.to_string());
            Config::default()
        });
        // Without config.json the old ticks are unknown, so no first profile is made from them.
        let profiles = (config_read || paths.profiles.exists())
            .then(|| Profiles::open(&paths.profiles, &config.enabled))
            .and_then(|p| p.map_err(|e| errors.push(e.to_string())).ok());
        if profiles.is_some() {
            config.enabled.clear();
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
        let (tx, rx) = channel();
        let mut app = Self {
            store: Store::new(config.store_dir(&paths)),
            paths,
            exe_dir: exe_dir.to_path_buf(),
            config,
            profiles,
            profile_dialog: None,
            mods: Vec::new(),
            conflicts: Vec::new(),
            pilot_list: Vec::new(),
            added,
            messages: Vec::new(),
            errors,
            ctx: None,
            watcher: None,
            tx,
            rx,
            waiting: BTreeSet::new(),
            last_poll: Instant::now(),
            running: false,
            filter: String::new(),
            filter_field: ui::FilterField::default(),
            pilot_filter: String::new(),
            tab: Tab::Mods,
            pane: ui::PilotPane::default(),
            editor: ui::EditorPane::default(),
            mod_selection: ui::Selection::default(),
            pilot_selection: ui::Selection::default(),
            pending_delete: None,
            game_version: None,
            settings_open: false,
            deployed: Vec::new(),
        };
        app.read_game_version();
        app.refresh();
        app.recover();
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

    fn recover(&mut self) {
        let pilots = self.pilots().map(|p| p.deployment());
        for dep in [self.deployment(), pilots].into_iter().flatten() {
            self.roll_back(&dep);
        }
    }

    fn roll_back(&mut self, dep: &Deployment) {
        match dep.load_journal().and_then(|mut j| dep.recover(&mut j)) {
            Ok(names) if !names.is_empty() => {
                self.messages.push(format!(
                    "Rolled back an unfinished change: {}",
                    names.join(", ")
                ));
            }
            Ok(_) => {}
            Err(e) => self.fail(e),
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
        self.note(format!(
            "Profile {name}: {on} mod{s} ticked. Launch applies it."
        ));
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
            Ok(c) => self.conflicts = c,
            Err(e) => self.fail(e),
        }
        self.refresh_deployed();
        self.refresh_pilots();
        self.sync_editor();
    }

    /// Dates the mods and pilots seen for the first time.
    fn record_added(&mut self) {
        let Some(added) = &mut self.added else { return };
        let mut changed = false;
        for m in &self.mods {
            changed |= added::record(&mut added.mods, &m.manifest.id, &m.path);
        }
        for p in &self.pilot_list {
            changed |= added::record(&mut added.pilots, &p.name.to_lowercase(), &p.path);
        }
        if changed && let Err(e) = config::save(&self.paths.added, added) {
            self.fail(e);
        }
    }

    /// The Refresh button: reads the game, mods and pilots folders again. It links and unlinks
    /// nothing.
    fn refresh_all(&mut self) {
        self.errors.clear();
        if !self
            .config
            .game_dir
            .as_deref()
            .is_some_and(game::is_game_dir)
        {
            self.config.game_dir = game::detect_game_dir(&self.exe_dir);
        }
        self.read_game_version();
        self.running = self.game_running();
        self.refresh();
        // The poll only logs these two, so that they don't repeat on screen.
        if let Err(e) = self.try_refresh_deployed() {
            self.fail(e);
        }
        if let Err(e) = self.try_refresh_pilots() {
            self.fail(e);
        }
        if self.watcher.is_none() {
            self.restart_watch();
        }
        if self.errors.is_empty() {
            self.note(format!(
                "Refreshed: {} mods, {} linked, {} pilots.",
                self.mods.len(),
                self.deployed.len(),
                self.pilot_list.len()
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

    fn sync_pane(&mut self) {
        if let Some(ctx) = &self.ctx {
            self.pane.sync(&self.pilot_list, ctx);
        }
    }

    fn save_background(&mut self) {
        self.errors.clear();
        if self.game_running() {
            return self.fail("Close the game before saving a pilot's background.");
        }
        let Some(key) = self.pane.selected.clone() else {
            return;
        };
        let Some(text) = self.pane.draft(&key).map(str::to_owned) else {
            return;
        };
        let Some(pilots) = self.pilots() else {
            return self.fail(ndiv_mod_manager::Error::GameNotFound);
        };
        match pilots.set_background(&key, &text) {
            Ok(()) => {
                self.pane.discard_draft(&key);
                self.note(format!("Saved the background of {key}."));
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
        self.editor.sync(&self.mods, &backups);
    }

    /// Writes the selected item's changes, or its original, into its mod.
    fn write_item(&mut self, what: ItemWrite) {
        self.errors.clear();
        if self.game_running() {
            return self.fail("Close the game before changing a mod.");
        }
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let Some(open) = self.editor.get(&item) else {
            return;
        };
        // Saving an unchanged file would still lay it out again, so only a changed one is written.
        let write_file = matches!(what, ItemWrite::Original) || open.dirty();
        let opened = open.bytes.clone();
        let (new, sounds) = match what {
            ItemWrite::Draft => (open.doc.to_bytes(), open.sounds.clone()),
            ItemWrite::Original => match &open.backup {
                Backup::Edited { original } => (original.clone(), Default::default()),
                _ => return,
            },
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return self.fail(format!(
                "{} is not in the mods folder right now",
                item.mod_id
            ));
        };
        let name = m.manifest.name.clone();
        let author = match what {
            ItemWrite::Draft => self.editor.author_draft(&item.mod_id).map(str::to_owned),
            ItemWrite::Original => None,
        };
        let written = if write_file {
            self.backups().save(m, &item, &opened, &new, &sounds)
        } else {
            Ok(())
        };
        let written = written.and_then(|()| match &author {
            Some(author) => self.backups().set_author(m, author.trim()),
            None => Ok(()),
        });
        match written {
            Ok(()) => {
                self.editor.forget(&item);
                if author.is_some() {
                    self.editor.discard_author(&item.mod_id);
                }
                let done = match what {
                    ItemWrite::Draft => "Saved",
                    ItemWrite::Original => "Restored",
                };
                let what = match (write_file, author.is_some()) {
                    (true, true) => format!("{} and the author", item.id()),
                    (true, false) => item.id().to_owned(),
                    (false, _) => "the author".to_owned(),
                };
                log::info!("editor: {done} {what} in {}", m.path.display());
                self.note(format!("{done} {what} in {name}."));
            }
            Err(e @ ndiv_mod_manager::Error::ChangedOnDisk { .. }) => {
                self.editor.forget(&item);
                self.fail(format!("{e}. It has been read again."));
            }
            Err(e) => self.fail(e),
        }
        // The mod list shows the author, so read the mods again rather than wait for the watcher.
        if author.is_some() {
            self.refresh();
        } else {
            self.sync_editor();
        }
    }

    /// Puts a sound file the user picks on the selected gun. It reaches the mod on Save.
    fn pick_sound(&mut self, key: &str) {
        self.errors.clear();
        let Some(item) = self.editor.selected.clone() else {
            return;
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title("Choose a sound")
            .add_filter("Sound (.ogg, .wav, .mp3)", &sound::EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        let name = path
            .file_name()
            .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
        let picked = match sound::load(&path) {
            Ok(picked) => picked,
            Err(why) => return self.fail(format!("{name} was not added: {why}.")),
        };
        let Some(m) = self.mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return self.fail(format!(
                "{} is not in the mods folder right now",
                item.mod_id
            ));
        };
        let Some(open) = self.editor.get_mut(&item) else {
            return;
        };
        match equipment::sound_path(m, &open.sounds, &name, &picked.bytes) {
            Ok(rel) => {
                open.doc.set_sound(key, &format!("res://{rel}"));
                open.sounds.insert(rel, picked.bytes);
                self.note(format!(
                    "{name} ({:.1} s) is added to the mod when you save.",
                    picked.seconds
                ));
            }
            Err(e) => self.fail(e),
        }
    }

    fn set_mods(&mut self, ids: Vec<String>, on: bool) {
        let Some(profiles) = &mut self.profiles else {
            return;
        };
        for id in ids {
            profiles.set(&id, on);
        }
        self.save_profiles();
        self.refresh();
    }

    fn set_pilots(&mut self, names: &[String], on: bool) {
        self.errors.clear();
        if self.game_running() {
            return self.fail("Close the game before switching custom pilots.");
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
        let place = if on { "in the game" } else { "out of the game" };
        match done.as_slice() {
            [] => {}
            [one] => self.note(format!("Pilot {one} is {place}.")),
            many => self.note(format!("{} pilots are {place}.", many.len())),
        }
        self.refresh_pilots();
    }

    /// Opens the delete dialog for these mod entry names or pilot keys.
    fn ask_delete(&mut self, tab: Tab, keys: Vec<String>) {
        self.errors.clear();
        if self.game_running() {
            return self.fail("Close the game before deleting.");
        }
        let mut items = Vec::new();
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
            Tab::Editor => {}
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
            self.pending_delete = Some(PendingDelete { tab, items });
        }
    }

    /// The dialog's Delete button.
    fn confirm_delete(&mut self) {
        let Some(pending) = self.pending_delete.take() else {
            return;
        };
        self.errors.clear();
        if self.game_running() {
            return self.fail("Close the game before deleting.");
        }
        match pending.tab {
            Tab::Mods => self.delete_mods(&pending.items),
            Tab::Pilots => self.delete_pilots(&pending.items),
            Tab::Editor => {}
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
                        self.fail(format!("{name}: {why}. The mod was not deleted."));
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
            self.note(format!("Deleted {deleted} mod{s}."));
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
            self.note(format!("Deleted {deleted} pilot{s}."));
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
            return self.fail("That is the game's own folder. Keep your models somewhere else.");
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
        self.tab = if is_model { Tab::Pilots } else { Tab::Mods };
        if is_model {
            match self.pilots().map(|p| p.add(path)) {
                Some(Ok(name)) => self.note(format!("Added pilot {name}. Tick it to use it.")),
                Some(Err(e)) => self.fail(e),
                None => self.fail(ndiv_mod_manager::Error::GameNotFound),
            }
            return self.refresh_pilots();
        }
        match self.store.add(path) {
            Ok(m) => {
                self.messages.push(format!(
                    "Added {}. Tick it, press Launch, then tick it once in the game's MODS menu.",
                    m.manifest.name
                ));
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
            self.fail("The mod profiles could not be read, so the mods folder was not changed.");
            return false;
        }
        match dep.sync_enabled(&self.mods, self.enabled()) {
            Ok(report) => {
                self.waiting.clear();
                for n in &report.rolled_back {
                    self.note(format!("Rolled back an unfinished change: {n}"));
                }
                for (name, why) in report.apply.refused.iter().chain(&report.apply.failed) {
                    self.fail(format!("{name}: {why}"));
                }
                for name in &report.apply.source_missing {
                    self.note(format!(
                        "{}: source missing from the mods folder, its link was left as it is",
                        game::entry_id(name)
                    ));
                }
                for name in report.created() {
                    self.note(format!("{}: new build deployed", game::entry_id(name)));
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

    fn launch(&mut self) {
        self.messages.clear();
        if self.game_running() {
            return self.fail(
                "The game is running, so the mods folder was not changed and nothing was launched. \
                 Close the game first; waiting updates are deployed when it exits.",
            );
        }
        if !self.sync_now() {
            return;
        }
        if let Some(dir) = self.config.game_dir.clone() {
            match game::launch(&dir) {
                Ok(()) => self.note("Game started.".into()),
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
                self.note(format!(
                    "New mod {}. Tick it, press Launch, then tick it once in the game's MODS menu and restart the game.",
                    r.id
                ));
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

    /// Deploys waiting builds unless the game is running; then it stays waiting.
    fn try_auto_sync(&mut self) {
        self.last_poll = Instant::now();
        self.running = self.game_running();
        if self.waiting.is_empty() || self.config.game_dir.is_none() {
            return;
        }
        if self.running {
            let msg = "update waiting: the game is running".to_string();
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
            Action::ShowTab(tab) => self.tab = tab,
            Action::Refresh => self.refresh_all(),
            Action::PickGameDir => self.pick_game_dir(),
            Action::PickModsSource => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Choose the folder your mods are built into")
                    .pick_folder()
                {
                    self.set_mods_source(Some(dir));
                }
            }
            Action::DefaultModsSource => self.set_mods_source(None),
            Action::SetPilots(names, on) => self.set_pilots(&names, on),
            Action::OpenLocation(path) => {
                self.errors.clear();
                if !path.exists() {
                    self.fail(format!("{} is no longer there", path.display()));
                } else if let Err(e) = reveal(&path) {
                    self.fail(format!("Could not open Explorer: {e}"));
                }
            }
            Action::AskDelete(tab, keys) => self.ask_delete(tab, keys),
            Action::ConfirmDelete => self.confirm_delete(),
            Action::CancelDelete => self.pending_delete = None,
            Action::SelectPilot(key) => {
                self.pane.select(key);
                self.sync_pane();
            }
            Action::SaveBackground => self.save_background(),
            Action::EditMod(id) => {
                let backups = self.backups();
                self.editor.show_mod(&id, &self.mods, &backups);
                self.tab = Tab::Editor;
            }
            Action::SelectItem(item) => {
                let backups = self.backups();
                self.editor.select(item, &self.mods, &backups);
            }
            Action::SaveItem => self.write_item(ItemWrite::Draft),
            Action::PickSound(key) => self.pick_sound(key),
            Action::SetRpm(rpm) => {
                self.config.rpm = rpm;
                self.save_config();
            }
            Action::RestoreItem => self.write_item(ItemWrite::Original),
            Action::DiscardItem => {
                if let Some(item) = self.editor.selected.clone() {
                    self.editor.forget(&item);
                    self.editor.discard_author(&item.mod_id);
                    self.sync_editor();
                }
            }
            Action::RevertBackground => {
                if let Some(key) = self.pane.selected.clone() {
                    self.pane.discard_draft(&key);
                }
            }
            Action::PickPilotsSource => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Choose the folder your pilot models are in")
                    .pick_folder()
                {
                    self.set_pilots_source(Some(dir));
                }
            }
            Action::DefaultPilotsSource => self.set_pilots_source(None),
            Action::Launch => {
                self.errors.clear();
                self.launch();
            }
            Action::SetTheme(choice) => {
                self.config.theme = choice;
                self.save_config();
                ui::theme::apply(ctx, choice);
            }
            Action::DismissErrors => self.errors.clear(),
            Action::OpenSettings => self.settings_open = true,
            Action::CloseSettings => self.settings_open = false,
        }
    }

    fn set_mods_source(&mut self, source: Option<PathBuf>) {
        self.config.mods_source = source;
        self.save_config();
        self.store = Store::new(self.config.store_dir(&self.paths));
        self.editor = ui::EditorPane::default();
        self.refresh();
        self.restart_watch();
        self.note(format!(
            "Mods folder is now {}. The next deploy moves the links over.",
            self.store.root().display()
        ));
    }
    fn pick_game_dir(&mut self) {
        let Some(dir) = rfd::FileDialog::new()
            .set_title("Choose the Never Die in Vain folder")
            .pick_folder()
        else {
            return;
        };
        if game::is_game_dir(&dir) {
            self.config.game_dir = Some(dir);
            self.save_config();
            self.recover();
            self.read_game_version();
            self.refresh_deployed();
            self.refresh_pilots();
        } else {
            self.fail(format!("{} is not in that folder", game::EXE_NAME));
        }
    }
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
        }
        ui.request_repaint_after(WAIT_POLL);

        for action in ui::draw(self, ui) {
            self.act(action, ui.ctx());
        }
    }
}
