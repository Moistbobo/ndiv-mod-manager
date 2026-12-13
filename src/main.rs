#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ndiv_mod_manager::config::{self, AppPaths, Config};
use ndiv_mod_manager::conflict::{self, Conflict};
use ndiv_mod_manager::deploy::Deployment;
use ndiv_mod_manager::link::LinkKind;
use ndiv_mod_manager::store::{Store, StoreMod};
use ndiv_mod_manager::watch::{self, ReadyMod, WatchEvent, Watcher};
use ndiv_mod_manager::{game, logger};

mod ui;
use ui::Action;

/// How often the game-running check repeats, which is also how often a waiting update retries.
const WAIT_POLL: Duration = Duration::from_secs(3);
/// Newest messages kept on screen; the log file has all of them.
const MAX_MESSAGES: usize = 8;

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
            .with_title("NDIV Mod Manager")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 520.0])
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
            app.icon = Some(cc.egui_ctx.load_texture(
                "app_icon",
                egui::ColorImage::from_rgba_unmultiplied([36, 36], &ui::icon::rgba(36)),
                egui::TextureOptions::LINEAR,
            ));
            app.start_watch(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    )
}

struct App {
    paths: AppPaths,
    config: Config,
    store: Store,
    mods: Vec<StoreMod>,
    conflicts: Vec<Conflict>,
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
    /// The installed game's version, from its changelog.
    game_version: Option<String>,
    /// The app icon for the top bar, loaded once the window exists.
    icon: Option<egui::TextureHandle>,
    /// Whether the settings dialog is open.
    settings_open: bool,
    /// What the journal says is linked into the game's mods folder.
    deployed: Vec<(String, LinkKind)>,
}

impl App {
    fn new(paths: AppPaths, exe_dir: &Path) -> Self {
        let mut errors = Vec::new();
        let mut config = config::load::<Config>(&paths.config).unwrap_or_else(|e| {
            errors.push(e.to_string());
            Config::default()
        });
        if let Some(dir) = game::detect_game_dir(exe_dir) {
            config.game_dir = Some(dir);
        } else if config
            .game_dir
            .as_deref()
            .is_some_and(|d| !game::is_game_dir(d))
        {
            config.game_dir = None;
        }
        let (tx, rx) = channel();
        let mut app = Self {
            store: Store::new(config.store_dir(&paths)),
            paths,
            config,
            mods: Vec::new(),
            conflicts: Vec::new(),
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
            game_version: None,
            icon: None,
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

    fn recover(&mut self) {
        let Some(dep) = self.deployment() else { return };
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

    fn refresh(&mut self) {
        match self.store.scan() {
            Ok(scan) => {
                self.mods = scan.mods;
                for p in scan.problems {
                    log::warn!("store: {p}");
                }
            }
            Err(e) => return self.fail(e),
        }
        let on: Vec<&StoreMod> = self
            .mods
            .iter()
            .filter(|m| self.config.enabled.contains(&m.manifest.id))
            .collect();
        match conflict::analyze(&on) {
            Ok(c) => self.conflicts = c,
            Err(e) => self.fail(e),
        }
        self.refresh_deployed();
    }

    fn read_game_version(&mut self) {
        self.game_version = self
            .config
            .game_dir
            .as_deref()
            .and_then(game::installed_version);
    }

    fn refresh_deployed(&mut self) {
        self.deployed = match self.deployment().map(|d| d.load_journal()) {
            Some(Ok(j)) => j.entries.into_iter().map(|(n, e)| (n, e.kind)).collect(),
            Some(Err(e)) => {
                log::warn!("journal: {e}");
                Vec::new()
            }
            None => Vec::new(),
        };
    }

    fn add_dropped(&mut self, path: &Path) {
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
        match dep.sync_enabled(&self.mods, &self.config.enabled) {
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
            if self.config.enabled.contains(&r.id) {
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
            Action::Toggle(id, on) => {
                if on {
                    self.config.enabled.insert(id);
                } else {
                    self.config.enabled.remove(&id);
                }
                self.save_config();
                self.refresh();
            }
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
        }
        ui.request_repaint_after(WAIT_POLL);

        for action in ui::draw(self, ui) {
            self.act(action, ui.ctx());
        }
    }
}
