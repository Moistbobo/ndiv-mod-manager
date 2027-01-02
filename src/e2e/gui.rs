//! The window, a sandbox for it, and the few things a player can do.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, epaint::Shape, vec2};
use ndiv_mod_manager::agent::Access;
use ndiv_mod_manager::config::{AppPaths, LanguageChoice};
use ndiv_mod_manager::{game, text};

use super::camera::Camera;
use crate::{App, ui};

const SCREEN: egui::Vec2 = vec2(1600.0, 1000.0);
const ALONE: &str = "NDIV_E2E";
/// A folder on a drive without links, such as exFAT, for the second run of each journey.
const NON_NTFS: &str = "NDIV_E2E_NON_NTFS";

/// Runs `body` in a process of its own, once on the system's drive and once on a drive without
/// links when `NDIV_E2E_NON_NTFS` names one. `name` is the test's path, without the crate.
pub fn journey(module: &str, name: &str, body: impl FnOnce(&mut Gui)) {
    let without_links = std::env::var_os(NON_NTFS)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from);
    if let Some(dir) = &without_links {
        assert!(
            ndiv_mod_manager::link::lacks_links(dir),
            "{NON_NTFS} is on a drive with links: {}",
            dir.display()
        );
    }
    let roots = std::iter::once(std::env::temp_dir()).chain(without_links);
    run(module, name, roots, body);
}

/// For what a drive without links turns off, such as mods with code.
pub fn ntfs_journey(module: &str, name: &str, body: impl FnOnce(&mut Gui)) {
    run(module, name, std::iter::once(std::env::temp_dir()), body);
}

fn run(
    module: &str,
    name: &str,
    roots: impl Iterator<Item = PathBuf>,
    body: impl FnOnce(&mut Gui),
) {
    let module = module.split_once("::").map_or(module, |(_, rest)| rest);
    let test = format!("{module}::{name}");
    if std::env::var(ALONE).is_ok_and(|running| running == test) {
        let sandbox = PathBuf::from(std::env::var_os("NDIV_E2E_DIR").unwrap());
        let mut gui = Gui::new(&sandbox);
        body(&mut gui);
        write(&sandbox.join("done"), "");
        return;
    }
    for root in roots {
        let sandbox = tempfile::tempdir_in(&root).unwrap();
        // The long form of the path, which is how a running program's path reads.
        let dir = std::fs::canonicalize(sandbox.path()).unwrap();
        let dir = PathBuf::from(dir.to_string_lossy().trim_start_matches(r"\\?\").to_owned());
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &test, "--nocapture", "--include-ignored"])
            .env(ALONE, &test)
            .env("NDIV_E2E_DIR", &dir)
            .env("APPDATA", dir.join("appdata"))
            .status()
            .unwrap();
        let on = root.display();
        assert!(status.success(), "on {on}: see the output above");
        // A child that matched no test ends well too.
        assert!(dir.join("done").is_file(), "{test} did not run on {on}");
    }
}

pub fn write(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The smallest `.glb` there is: a header and a JSON chunk.
pub fn glb() -> Vec<u8> {
    let json = br#"{"asset":{"version":"2.0"}} "#;
    let mut file = b"glTF".to_vec();
    file.extend(2u32.to_le_bytes());
    file.extend((20 + json.len() as u32).to_le_bytes());
    file.extend((json.len() as u32).to_le_bytes());
    file.extend(b"JSON");
    file.extend(json);
    file
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// The stand-in game while it runs. Dropping it closes it.
pub struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Gui {
    pub dir: PathBuf,
    pub app: App,
    ctx: egui::Context,
    time: f64,
    /// Every text on screen, with where it is.
    seen: Vec<(String, Rect)>,
    /// The texts on screen that were cut short.
    elided: Vec<String>,
    /// Where the mouse was last clicked.
    pub pointer: Pos2,
    /// What was last put on the clipboard.
    pub copied: String,
    /// The addresses opened in the browser, oldest first.
    pub opened: Vec<String>,
    /// Whether the window has asked to be closed.
    pub closed: bool,
    /// Whether the last request to close was turned down.
    pub kept_open: bool,
    /// Whether the window has asked to be brought back from the taskbar.
    pub restored: bool,
    /// What eframe hands to the app with each call.
    window: eframe::Frame,
    /// The size of the window that is drawn.
    pub size: egui::Vec2,
    /// The longest one frame has taken, which is how long the window stood still.
    pub slowest: Duration,
    camera: Option<Camera>,
}

impl Gui {
    fn new(dir: &Path) -> Self {
        sandbox(dir);
        // The first start writes the settings that the journeys begin with.
        let mut first = App::new(AppPaths::in_dir(dir), dir);
        first.session.config.game_dir = Some(dir.join("game"));
        // Read already, where the drive has no links: it would stand in front of every journey.
        first.session.config.compat_notice_for = first.session.config.game_dir.clone();
        first.session.config.language = LanguageChoice::En;
        first.session.config.mod_editor = true;
        first.session.lock().unwrap().save_config().unwrap();
        drop(first);
        text::set_lang(text::Lang::En);
        let mut gui = Self {
            dir: dir.to_owned(),
            app: start(dir),
            ctx: egui::Context::default(),
            time: 0.0,
            seen: Vec::new(),
            elided: Vec::new(),
            pointer: Pos2::ZERO,
            copied: String::new(),
            opened: Vec::new(),
            closed: false,
            kept_open: false,
            restored: false,
            window: eframe::Frame::_new_kittest(),
            size: SCREEN,
            slowest: Duration::ZERO,
            camera: Camera::from_env(),
        };
        ui::fonts::install(&gui.ctx, text::lang());
        ui::theme::install(&gui.ctx);
        gui.plug_in_camera();
        gui.settle();
        gui
    }

    /// Whether this is the run on a drive without links.
    pub fn without_links(&self) -> bool {
        ndiv_mod_manager::link::lacks_links(&self.dir)
    }

    /// Closes the manager and opens it again.
    pub fn restart(&mut self) {
        self.app = start(&self.dir);
        self.plug_in_camera();
        self.settle();
    }

    fn frame(&mut self, events: Vec<Event>, dropped: Vec<PathBuf>) {
        self.draw(events, dropped, Vec::new());
    }

    /// One frame with no input, and how long it took.
    pub fn redraw(&mut self) -> Duration {
        let started = Instant::now();
        self.frame(Vec::new(), Vec::new());
        started.elapsed()
    }

    /// The window's close button, or Alt+F4.
    pub fn request_close(&mut self) {
        (self.kept_open, self.restored) = (false, false);
        self.draw(Vec::new(), Vec::new(), vec![egui::ViewportEvent::Close]);
        self.settle();
    }

    fn draw(
        &mut self,
        events: Vec<Event>,
        dropped: Vec<PathBuf>,
        window: Vec<egui::ViewportEvent>,
    ) {
        self.time += 0.5;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            viewports: std::iter::once((
                egui::ViewportId::ROOT,
                egui::ViewportInfo {
                    events: window,
                    ..Default::default()
                },
            ))
            .collect(),
            dropped_files: dropped
                .into_iter()
                .map(|p| Arc::new(Dropped(p)) as egui::DroppedFileHandle)
                .collect(),
            ..Default::default()
        };
        let (app, window) = (&mut self.app, &mut self.window);
        let started = Instant::now();
        // The calls of eframe for a window that is seen, in its order.
        let mut output = self.ctx.run_ui(input, |ui| {
            eframe::App::logic(app, ui.ctx(), window);
            eframe::App::ui(app, ui, window);
        });
        self.slowest = self.slowest.max(started.elapsed());
        if let Some(camera) = &mut self.camera {
            camera.follow(&output);
        }
        output.textures_delta.clear();
        for command in output.viewport_output.values().flat_map(|v| &v.commands) {
            self.obey(command);
        }
        for command in &output.platform_output.commands {
            match command {
                egui::OutputCommand::CopyText(text) => self.copied.clone_from(text),
                egui::OutputCommand::OpenUrl(link) => self.opened.push(link.url.clone()),
                _ => {}
            }
        }
        self.seen.clear();
        self.elided.clear();
        for clipped in &output.shapes {
            collect(
                &clipped.shape,
                clipped.clip_rect,
                &mut self.seen,
                &mut self.elided,
            );
        }
    }

    fn obey(&mut self, command: &egui::ViewportCommand) {
        self.closed |= *command == egui::ViewportCommand::Close;
        self.kept_open |= *command == egui::ViewportCommand::CancelClose;
        self.restored |= *command == egui::ViewportCommand::Minimized(false);
    }

    /// What eframe does while the window is minimized: `App::logic` alone, with nothing drawn.
    pub fn minimized_pass(&mut self, events: Vec<egui::ViewportEvent>) {
        (self.kept_open, self.restored) = (false, false);
        let info = egui::ViewportInfo {
            minimized: Some(true),
            events,
            ..Default::default()
        };
        let input = egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, info)).collect(),
            ..Default::default()
        };
        let (app, window) = (&mut self.app, &mut self.window);
        let output = self
            .ctx
            .run_logic(&input, |ctx| eframe::App::logic(app, ctx, window));
        for command in output.viewport_commands.values().flatten() {
            self.obey(command);
        }
    }

    /// Writes the window in `lang`, with that language's fonts.
    pub fn set_lang(&mut self, lang: text::Lang) {
        text::set_lang(lang);
        ui::fonts::install(&self.ctx, lang);
        self.settle();
    }

    /// The pairs of texts on screen that are drawn over each other.
    pub fn overlaps(&self) -> Vec<String> {
        let drawn: Vec<&(String, Rect)> = self
            .seen
            .iter()
            .filter(|(text, _)| !text.trim().is_empty())
            .collect();
        let mut found = Vec::new();
        for (n, (a, at)) in drawn.iter().enumerate() {
            for (b, other) in &drawn[n + 1..] {
                let shared = at.intersect(*other);
                if shared.width() > 1.0 && shared.height() > 1.0 {
                    found.push(format!("{a:?} at {at:?} and {b:?} at {other:?}"));
                }
            }
        }
        found
    }

    /// Whether `text` is on screen with its end cut off.
    pub fn cut(&self, text: &str) -> bool {
        self.elided.iter().any(|seen| seen == text)
    }

    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    /// What the window does with its graphics card: the 3D view and the contact sheets.
    fn plug_in_camera(&mut self) {
        if let Some(camera) = &self.camera {
            self.app.pane.preview.render_state = Some(camera.gpu.clone());
            self.app.model_window.preview.render_state = Some(camera.gpu.clone());
            self.app.sheets.set_gpu(Some(&camera.gpu));
            // As `main` does, so that a picture has the player's theme and the folder watcher.
            ui::theme::apply(&self.ctx, self.app.session.config.theme);
            self.app.start_watch(self.ctx.clone());
        }
    }

    /// Clicks the first text that starts with `prefix`, such as a tab with a count in its name.
    #[track_caller]
    pub fn click_starting(&mut self, prefix: &str) {
        let at = self.seen.iter().find(|(seen, _)| seen.starts_with(prefix));
        let at = at
            .unwrap_or_else(|| panic!("{prefix:?} is not on screen:\n{}", self.screen()))
            .1;
        self.click_at(at.center());
    }

    /// Saves a picture of the window as it is now, when pictures are being taken.
    pub fn shot(&mut self, name: &str) {
        if let Some(camera) = &mut self.camera {
            camera.take(&self.ctx, self.size, name);
        }
    }

    /// One event of the player's, such as a paste.
    pub fn send(&mut self, event: Event) {
        self.frame(vec![event], Vec::new());
        self.settle();
    }

    /// Frames until the Multiplayer page has read the mods.
    #[track_caller]
    pub fn wait_for_mods(&mut self) {
        let started = Instant::now();
        while self.app.multiplayer.is_reading() {
            assert!(
                started.elapsed() < Duration::from_secs(120),
                "{}",
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(1));
            self.settle();
        }
        self.settle();
    }

    /// Frames with no input, for layouts that take more than one to settle.
    pub fn settle(&mut self) {
        let started = Instant::now();
        loop {
            // What has just been read still needs its three frames.
            let was_reading = self.app.reading.is_some();
            for _ in 0..3 {
                self.frame(Vec::new(), Vec::new());
            }
            if !was_reading && self.app.reading.is_none() {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(600),
                "{}",
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Where `text` is, top to bottom and then left to right.
    pub fn all(&self, text: &str) -> Vec<Rect> {
        let mut found: Vec<Rect> = self
            .seen
            .iter()
            .filter(|(seen, _)| seen == text)
            .map(|(_, at)| *at)
            .collect();
        found.sort_by(|a, b| {
            (a.top(), a.left())
                .partial_cmp(&(b.top(), b.left()))
                .unwrap()
        });
        found
    }

    pub fn sees(&self, text: &str) -> bool {
        !self.all(text).is_empty()
    }

    /// Whether some text on screen holds `part`.
    pub fn sees_part(&self, part: &str) -> bool {
        self.seen.iter().any(|(seen, _)| seen.contains(part))
    }

    pub fn screen(&self) -> String {
        self.seen
            .iter()
            .map(|(text, at)| format!("{:>5.0},{:<5.0} {text}", at.left(), at.top()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[track_caller]
    pub fn at(&self, text: &str) -> Rect {
        match self.all(text).first() {
            Some(at) => *at,
            None => panic!("{text:?} is not on screen:\n{}", self.screen()),
        }
    }

    fn press(&mut self, pos: Pos2, button: PointerButton, modifiers: Modifiers) {
        let event = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        self.pointer = pos;
        self.frame(vec![Event::PointerMoved(pos)], Vec::new());
        self.frame(vec![event(true)], Vec::new());
        self.frame(vec![event(false)], Vec::new());
        self.settle();
        self.wait_until_idle();
    }

    /// Frames until a change on another thread has ended, unless a journey holds it.
    #[track_caller]
    fn wait_until_idle(&mut self) {
        let started = Instant::now();
        while self.app.busy.is_some() && !crate::busy::HOLD_BUSY.load(Ordering::Relaxed) {
            assert!(
                started.elapsed() < Duration::from_secs(300),
                "{}",
                self.screen()
            );
            std::thread::sleep(Duration::from_millis(1));
            self.settle();
        }
    }

    pub fn click_at(&mut self, pos: Pos2) {
        self.press(pos, PointerButton::Primary, Modifiers::NONE);
    }

    #[track_caller]
    pub fn click(&mut self, text: &str) {
        let at = self.at(text).center();
        self.click_at(at);
    }

    /// The last of several, such as the button of a dialog drawn over one of the same name.
    #[track_caller]
    pub fn click_last(&mut self, text: &str) {
        let at = *self
            .all(text)
            .last()
            .unwrap_or_else(|| panic!("{text:?} is not on screen:\n{}", self.screen()));
        self.click_at(at.center());
    }

    /// The one drawn last, so on top: an entry of a menu rather than what is under it.
    #[track_caller]
    pub fn click_topmost(&mut self, text: &str) {
        let at = self.seen.iter().rev().find(|(seen, _)| seen == text);
        let at = at
            .unwrap_or_else(|| panic!("{text:?} is not on screen:\n{}", self.screen()))
            .1;
        self.click_at(at.center());
    }

    /// Leaves the mouse on `text` until its tooltip shows.
    #[track_caller]
    pub fn point_at(&mut self, text: &str) {
        self.pointer = self.at(text).center();
        self.send(Event::PointerMoved(self.pointer));
        self.settle();
    }

    /// Turns the mouse wheel over `pos`, towards the end of the page.
    pub fn scroll_down(&mut self, pos: Pos2) {
        self.scroll(pos, -2000.0);
    }

    /// Turns the mouse wheel over `pos`. Down is negative.
    pub fn scroll(&mut self, pos: Pos2, by: f32) {
        self.frame(vec![Event::PointerMoved(pos)], Vec::new());
        self.send(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        for _ in 0..6 {
            self.settle();
        }
    }

    /// The leftmost of several: the list's row rather than the side pane's, which names mods too.
    #[track_caller]
    fn leftmost(&self, text: &str) -> Rect {
        let found = self.all(text).into_iter();
        let at = found.min_by(|a, b| a.left().total_cmp(&b.left()));
        at.unwrap_or_else(|| panic!("{text:?} is not on screen:\n{}", self.screen()))
    }

    #[track_caller]
    pub fn right_click(&mut self, text: &str) {
        let at = self.leftmost(text).center();
        self.press(at, PointerButton::Secondary, Modifiers::NONE);
    }

    /// Drags with the left button held from one point to another.
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.pointer = from;
        self.frame(vec![Event::PointerMoved(from)], Vec::new());
        self.frame(
            vec![Event::PointerButton {
                pos: from,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        );
        let steps = 4;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            let pos = Pos2::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.pointer = pos;
            self.frame(vec![Event::PointerMoved(pos)], Vec::new());
        }
        self.frame(
            vec![Event::PointerButton {
                pos: to,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            Vec::new(),
        );
        self.settle();
        self.wait_until_idle();
    }

    /// The checkbox of the list row that shows `name`.
    #[track_caller]
    pub fn tick(&mut self, name: &str) {
        let at = self.leftmost(name);
        self.click_at(Pos2::new(at.left() - 16.0, at.center().y));
    }

    /// Replaces what is in the text box or number at `pos`.
    pub fn type_at(&mut self, pos: Pos2, text: &str) {
        self.click_at(pos);
        let key = |key, modifiers| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let select_all = key(Key::A, Modifiers::COMMAND);
        self.frame(vec![select_all], Vec::new());
        self.frame(vec![Event::Text(text.to_owned())], Vec::new());
        self.frame(vec![key(Key::Enter, Modifiers::NONE)], Vec::new());
        self.settle();
    }

    /// A spot just under a title, where a dialog has its text box.
    #[track_caller]
    pub fn below(&self, title: &str) -> Pos2 {
        let at = self.at(title);
        Pos2::new(at.left() + 20.0, at.bottom() + 20.0)
    }

    /// Drags a file from Explorer onto the window.
    pub fn drop_file(&mut self, path: &Path) {
        self.drop_files(&[path]);
    }

    /// Drags several at once.
    pub fn drop_files(&mut self, paths: &[&Path]) {
        let paths = paths.iter().map(|p| p.to_path_buf()).collect();
        self.frame(Vec::new(), paths);
        self.settle();
    }

    pub fn run_game(&mut self) -> Running {
        let exe = self.dir.join("game/NDIV.exe");
        let child = Command::new(exe)
            .args(["-n", "120", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Running(child)
    }

    /// Clicks Launch and waits for the stand-in game that it starts to end. Until then the
    /// manager sees the game as running.
    #[track_caller]
    pub fn launch(&mut self) {
        self.click(text::launch());
        let game = self.dir.join("game");
        let started = Instant::now();
        while game::is_running(&game, game::running_exes().iter().map(PathBuf::as_path)) {
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "the stand-in game did not end"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The names of the mods linked into the game, without the folder of the modding kit.
    pub fn linked_mods(&self) -> Vec<String> {
        names(&self.dir.join("game/mods"), "MODDING_KIT")
    }
}

/// The names in a folder, sorted, without `skip`. None when there is no such folder.
pub fn names(dir: &Path, skip: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != skip)
        .collect();
    found.sort();
    found
}

fn start(dir: &Path) -> App {
    let mut app = App::new(AppPaths::in_dir(dir), dir);
    // Never the player's own permission for `ndivmm-cli`.
    app.agent_access = Access::at(r"Software\ndiv_mod_manager\e2e-never-written");
    app
}

fn collect(shape: &Shape, clip: Rect, found: &mut Vec<(String, Rect)>, elided: &mut Vec<String>) {
    match shape {
        Shape::Text(t) => {
            let at = t.visual_bounding_rect();
            if clip.contains(at.center()) {
                found.push((t.galley.text().to_owned(), at.intersect(clip)));
                if t.galley.elided {
                    elided.push(t.galley.text().to_owned());
                }
            }
        }
        Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, found, elided)),
        _ => {}
    }
}

/// A game of version 0.7.12 with a modding kit, and a handful of mods.
fn sandbox(dir: &Path) {
    let game = dir.join("game");
    std::fs::create_dir_all(&game).unwrap();
    // A program that ends at once without arguments, standing in for the game.
    let ping = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/PING.EXE");
    std::fs::copy(ping, game.join("NDIV.exe")).unwrap();
    write(&game.join("CHANGELOG.txt"), "0.7.12\n");
    let kit = game.join("mods/MODDING_KIT");
    write(
        &kit.join("mod_reference.json"),
        r#"{"format":1,"files":[]}"#,
    );
    write(
        &kit.join("game_files/data/equipment/guns/stock.json"),
        r#"{"name":"STOCK RIFLE","stats":{"rate":10,"dmg":4}}"#,
    );
    let store = dir.join("store");
    for (id, name, requires) in [
        ("alpha", "Alpha Base", "[]"),
        ("bravo", "Bravo Addon", r#"["alpha"]"#),
        ("delta", "Delta Patch", "[]"),
        ("echo", "Echo Patch", "[]"),
    ] {
        write(
            &store.join(id).join("mod.json"),
            format!(r#"{{"id":"{id}","name":"{name}","version":"1.0","requires":{requires}}}"#),
        );
    }
    write(
        &store.join("alpha/data/equipment/guns/rifle.json"),
        r#"{"name":"ALPHA RIFLE","stats":{"rate":10,"dmg":3}}"#,
    );
    // Two patches of one value, which is a conflict.
    for (id, dmg) in [("delta", 5), ("echo", 9)] {
        write(
            &store
                .join(id)
                .join(format!("patches/{id}/data/equipment/guns/stock.json")),
            format!(r#"{{"stats":{{"dmg":{dmg}}}}}"#),
        );
    }
}
