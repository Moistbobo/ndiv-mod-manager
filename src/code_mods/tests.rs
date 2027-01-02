use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, PointerButton, Pos2, RawInput, Rect, epaint::Shape, vec2};
use ndiv_mod_manager::config::AppPaths;
use ndiv_mod_manager::text;

use crate::App;

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn zip(path: &Path, files: &[(&str, &str)]) -> PathBuf {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, contents) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path.to_path_buf()
}

/// A zip of a mod that loads `Tree/boot.gd` and bundles one ordinary mod.
fn tree(dir: &Path, version: &str) -> PathBuf {
    let manifest = format!(
        r#"{{"id":"jet","name":"Jet","version":"{version}","author":"Ann","requires":[]}}"#
    );
    zip(
        &dir.join(format!("Tree_v{version}.zip")),
        &[
            ("override.cfg", "[autoload]\nTree=\"res://Tree/boot.gd\"\n"),
            ("Tree/boot.gd", &format!("extends Node # {version}")),
            ("mods/jet/mod.json", &manifest),
        ],
    )
}

struct Window {
    tmp: tempfile::TempDir,
    app: App,
    ctx: egui::Context,
    time: f64,
}

impl Window {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("game/NDIV.exe"), b"");
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        app.session.config.game_dir = Some(tmp.path().join("game"));
        app.session.lock().unwrap().save_config().unwrap();
        app.refresh();
        Self {
            tmp,
            app,
            ctx: egui::Context::default(),
            time: 0.0,
        }
    }

    /// Ticks the box, presses the button and waits for the unpacking.
    fn accept(&mut self) {
        self.app.code.ask.as_mut().expect("a question").ticked = true;
        self.app.confirm_code_add(false);
        let start = Instant::now();
        while self.app.code.unpack.is_some() {
            assert!(start.elapsed() < Duration::from_secs(30), "still unpacking");
            std::thread::sleep(Duration::from_millis(5));
            self.app.follow_code_mods(&self.ctx);
        }
    }

    fn add(&mut self, version: &str) {
        let package = tree(self.tmp.path(), version);
        self.app.add_dropped(&package);
        self.accept();
    }

    fn id(&self) -> String {
        self.app.code.rows[0].id.clone()
    }

    fn errors(&self) -> Vec<&str> {
        self.app.errors.iter().map(|p| p.message.as_str()).collect()
    }

    /// Draws the whole window and gives each text with the middle of where it is.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        self.time += 0.5;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.frame(ui));
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0)),
                _ => None,
            })
            .collect()
    }

    /// Whether these words are drawn, once a new window has been measured.
    fn shows(&mut self, words: &str) -> bool {
        self.frame(Vec::new());
        self.frame(Vec::new());
        self.frame(Vec::new()).iter().any(|(t, _)| t == words)
    }

    fn click(&mut self, label: &str) {
        self.press(label, PointerButton::Primary);
    }

    fn press(&mut self, label: &str, button: PointerButton) {
        // A new window is measured on one frame and drawn from the next.
        self.frame(Vec::new());
        self.frame(Vec::new());
        let texts = self.frame(Vec::new());
        let pos = texts
            .iter()
            .rfind(|(t, _)| t == label)
            .unwrap_or_else(|| panic!("no {label} in {texts:?}"))
            .1;
        let button = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(pos), button(true)]);
        self.frame(vec![button(false)]);
    }
}

/// A zip of a mod that runs through Xinba's loader and keeps its files in `folder`.
fn loader(dir: &Path, file: &str, folder: &str) -> PathBuf {
    zip(
        &dir.join(file),
        &[
            (
                "override.cfg",
                "[autoload]\nXinbaModules=\"res://XinbaModules.gd\"\n",
            ),
            ("XinbaModules.gd", file),
            (&format!("{folder}/boot.gd"), "extends Node"),
        ],
    )
}

impl Window {
    /// Presses a button of the dialog about a package and waits for the unpacking.
    fn answer(&mut self, label: &str) {
        self.click(text::i_understand());
        self.click(label);
        assert!(self.app.code.ask.is_none());
        let start = Instant::now();
        while self.app.code.unpack.is_some() {
            assert!(start.elapsed() < Duration::from_secs(30), "still unpacking");
            std::thread::sleep(Duration::from_millis(5));
            self.app.follow_code_mods(&self.ctx);
        }
    }

    /// Each mod's name and versions, by name.
    fn mods(&self) -> Vec<(String, Vec<String>)> {
        let rows = self.app.code.rows.iter();
        let mut mods: Vec<_> = rows.map(|r| (r.name.clone(), r.releases.clone())).collect();
        mods.sort();
        mods
    }
}

fn named(name: &str, releases: &[&str]) -> (String, Vec<String>) {
    let releases = releases.iter().map(|r| (*r).to_owned()).collect();
    (name.to_owned(), releases)
}

#[test]
fn a_package_that_shares_only_the_loader_is_added_beside_and_updates_go_to_their_own() {
    let mut window = Window::new();
    let dir = window.tmp.path().to_path_buf();
    let tree = loader(&dir, "TECH TREE_v4.2.0.zip", "NDIV_Loadouts");
    window.app.add_dropped(&tree);
    window.accept();
    let id = window.id();
    window.app.toggle_code_mod(&id, true);

    // The same version number as the tree, which is not the same package.
    let laser = loader(&dir, "LASER REWORK_v4.2.0.zip", "NDIV_Optics");
    window.app.add_dropped(&laser);
    let ask = window.app.code.ask.as_ref().expect("asked, not refused");
    assert!(ask.update.is_none());
    assert_eq!(ask.clashes, ["TECH TREE"]);
    window.app.cancel_code_add();

    let laser = loader(&dir, "LASER REWORK_v24.zip", "NDIV_Optics");
    window.app.add_dropped(&laser);
    let ask = window.app.code.ask.as_ref().unwrap();
    assert!(ask.update.as_ref().unwrap().weak);
    assert_eq!(ask.clashes, ["TECH TREE"]);
    assert!(!window.shows(&text::code_update_title("TECH TREE", "24")));
    window.answer(text::code_add_separate());
    assert_eq!(
        window.mods(),
        [
            named("LASER REWORK", &["24"]),
            named("TECH TREE", &["4.2.0"])
        ]
    );

    let later = loader(&dir, "LASER REWORK_v25.zip", "NDIV_Optics");
    window.app.add_dropped(&later);
    let ask = window.app.code.ask.as_ref().unwrap();
    assert_eq!(ask.update.as_ref().unwrap().name, "LASER REWORK");
    window.answer(text::code_update());
    assert_eq!(
        window.mods(),
        [
            named("LASER REWORK", &["25", "24"]),
            named("TECH TREE", &["4.2.0"])
        ]
    );
}

#[test]
fn the_button_that_is_not_the_main_one_does_what_it_says() {
    let mut window = Window::new();
    window.add("1.0");
    let newer = tree(window.tmp.path(), "1.1");
    window.app.add_dropped(&newer);
    window.answer(text::code_add_separate());
    assert_eq!(
        window.mods(),
        [named("Tree", &["1.0"]), named("Tree", &["1.1"])]
    );
}

#[test]
fn nothing_is_stored_until_the_disclaimer_is_ticked_and_add_pressed() {
    let mut window = Window::new();
    let package = tree(window.tmp.path(), "1.0");
    window.app.add_dropped(&package);
    let library = window.app.session.paths.script_mods.clone();

    window.click(text::code_add());
    assert!(window.app.code.ask.is_some());
    assert!(!library.exists());

    window.click(text::i_understand());
    window.click(text::code_add());
    assert!(window.app.code.ask.is_none());
    let start = Instant::now();
    while window.app.code.rows.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(30), "not added");
        window.frame(Vec::new());
    }
    assert!(!window.app.code.rows[0].on, "a new one is off");
    assert_eq!(window.errors(), Vec::<&str>::new());
}

#[test]
fn turning_it_on_ticks_its_mods_and_turning_it_off_leaves_them() {
    let mut window = Window::new();
    window.add("1.0");
    let id = window.id();

    window.app.toggle_code_mod(&id, true);
    assert!(window.app.code.rows[0].on);
    assert!(window.app.session.enabled().contains("jet"));

    window.app.toggle_code_mod(&id, false);
    assert!(!window.app.code.rows[0].on);
    assert!(window.app.session.enabled().contains("jet"));
}

#[test]
fn a_newer_version_is_offered_as_an_update_and_both_can_be_switched_and_deleted() {
    let mut window = Window::new();
    window.add("1.0");
    let newer = tree(window.tmp.path(), "1.1");
    window.app.add_dropped(&newer);
    let update = window.app.code.ask.as_ref().unwrap().update.as_ref();
    assert_eq!(update.unwrap().from, "1.0");
    window.accept();

    let id = window.id();
    assert_eq!(window.app.code.rows.len(), 1);
    assert_eq!(window.app.code.rows[0].release, "1.1");
    assert_eq!(window.app.code.rows[0].releases, ["1.1", "1.0"]);

    window.app.use_code_version(&id, "1.0");
    assert_eq!(window.app.code.rows[0].release, "1.0");

    window.app.ask_code_delete(&id, Some("1.0".into()));
    window.app.confirm_code_delete();
    assert_eq!(window.app.code.rows[0].releases, ["1.1"]);
    assert_eq!(window.errors(), Vec::<&str>::new());
}

#[test]
fn deleting_the_whole_mod_counts_what_was_added_to_it() {
    let mut window = Window::new();
    window.add("1.0");
    let id = window.id();
    let added = window.app.code.rows[0].files_dir.join("Tree/clip.bin");
    write(&added, b"12345");

    window.app.ask_code_delete(&id, None);
    assert_eq!(window.app.code.delete.as_ref().unwrap().added, (1, 5));
    window.app.confirm_code_delete();
    assert!(window.app.code.rows.is_empty());
    assert_eq!(window.errors(), Vec::<&str>::new());
}

#[test]
fn a_changed_script_is_marked_until_the_disclaimer_is_accepted() {
    let mut window = Window::new();
    window.add("1.0");
    let id = window.id();
    let script = window.app.code.rows[0].files_dir.join("Tree/boot.gd");
    write(&script, b"changed");
    window.app.refresh();
    assert!(window.app.code.rows[0].changed);

    window.app.ask_code_accept(&id);
    window.app.confirm_code_accept();
    assert!(window.app.code.rows[0].changed, "not ticked yet");
    window.app.code.accept.as_mut().unwrap().ticked = true;
    window.app.confirm_code_accept();
    assert!(!window.app.code.rows[0].changed);
}

#[test]
fn an_installed_version_is_refused_without_a_question() {
    let mut window = Window::new();
    window.add("1.0");
    let again = tree(window.tmp.path(), "1.0");
    window.app.add_dropped(&again);
    assert!(window.app.code.ask.is_none());
    assert_eq!(window.errors().len(), 1);
}

/// Drops a zip with this `override.cfg`, whose script is in `folder`.
fn drop_cfg(window: &mut Window, name: &str, folder: &str, cfg: &str) {
    let package = zip(
        &window.tmp.path().join(format!("{name}.zip")),
        &[
            ("override.cfg", cfg),
            (&format!("{folder}/x.gd"), "extends Node"),
        ],
    );
    window.app.add_dropped(&package);
}

fn sets(name: &str, folder: &str) -> String {
    format!("[autoload]\n{name}=\"*res://{folder}/x.gd\"\n")
}

#[test]
fn a_mod_that_replaces_the_mod_loader_is_asked_about_with_a_warning() {
    let mut window = Window::new();
    drop_cfg(&mut window, "Loader", "x", &sets("Mods", "x"));
    assert_eq!(window.errors(), Vec::<&str>::new());
    assert!(window.app.code.ask.is_some());
    assert!(window.shows(text::code_replaces_loader()));
    window.accept();
    assert_eq!(window.app.code.rows.len(), 1);
}

#[test]
fn the_warning_names_every_part_a_mod_replaces_and_only_then_is_there() {
    let cases = [
        ("[autoload]\nCrash=\"*res://x/x.gd\"\n", "Crash"),
        ("[autoload]\nterrain=\"*res://x/x.gd\"\n", "Terrain"),
        ("[autoload]\nGAME=null\n", "Game"),
        ("[autoload_prepend]\nnet.windows=\"*res://x/x.gd\"\n", "Net"),
        ("[autoload]\nPilots=\"*res://x/x.gd\"\n", "Pilots"),
        ("[autoload]\nXinba=\"*res://x/x.gd\"\n", "Xinba"),
        (
            "[autoload]\nxinba=null\nMods=\"*res://x/x.gd\"\ncrash=null\nmods.windows=null\n",
            "Mods, Crash, Xinba",
        ),
    ];
    for (cfg, parts) in cases {
        let mut window = Window::new();
        drop_cfg(&mut window, "Part", "x", cfg);
        assert!(window.shows(&text::code_replaces_parts(parts)), "{parts}");
        assert!(!window.shows(text::code_replaces_loader()), "{parts}");
        window.accept();
        assert_eq!(window.errors(), Vec::<&str>::new());
        assert_eq!(window.app.code.rows.len(), 1);
    }

    let mut window = Window::new();
    let package = tree(window.tmp.path(), "1.0");
    window.app.add_dropped(&package);
    assert!(!window.shows(&text::code_replaces_parts("Tree")));
    assert!(!window.shows(text::code_replaces_loader()));
}

#[test]
fn two_mods_that_replace_the_loader_clash_and_the_one_turned_on_last_wins() {
    let mut window = Window::new();
    drop_cfg(&mut window, "One", "one", &sets("Mods", "one"));
    window.accept();
    drop_cfg(&mut window, "Two", "two", &sets("mods", "two"));
    assert!(window.app.code.ask.as_ref().unwrap().update.is_none());
    window.accept();
    let ids: Vec<String> = window.app.code.rows.iter().map(|r| r.id.clone()).collect();
    let id = |name: &str| {
        let row = window.app.code.rows.iter().find(|r| r.name == name);
        row.unwrap().id.clone()
    };
    let (one, two) = (id("One"), id("Two"));
    assert_eq!(ids.len(), 2);

    for (first, last, wins, loses) in [(&one, &two, "two", "one"), (&two, &one, "one", "two")] {
        window.app.toggle_code_mod(&one, false);
        window.app.toggle_code_mod(&two, false);
        window.app.toggle_code_mod(first, true);
        window.app.toggle_code_mod(last, true);
        assert!(window.app.code.rows.iter().all(|r| r.clashes));
        window.app.session.lock().unwrap().sync_scripts().unwrap();
        let cfg = fs::read_to_string(window.tmp.path().join("game/override.cfg")).unwrap();
        assert!(cfg.contains(&format!("res://{wins}/x.gd")), "{cfg}");
        assert!(!cfg.contains(&format!("res://{loses}/x.gd")), "{cfg}");
    }
}

impl Window {
    /// The priority of each mod, by name.
    fn priorities(&self) -> Vec<(&str, Option<usize>)> {
        let rows = self.app.code.rows.iter();
        let mut all: Vec<_> = rows.map(|r| (r.name.as_str(), r.priority)).collect();
        all.sort();
        all
    }

    /// Drags the row that reads `from` onto the one that reads `to`.
    fn drag(&mut self, from: &str, to: &str) {
        self.frame(Vec::new());
        self.frame(Vec::new());
        let texts = self.frame(Vec::new());
        let at = |label: &str| texts.iter().rfind(|(t, _)| t == label).unwrap().1;
        let (from, to) = (at(from), at(to));
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![Event::PointerMoved(from), button(from, true)]);
        self.frame(vec![Event::PointerMoved(to)]);
        self.frame(vec![button(to, false)]);
    }

    /// The mods' names from the top of the list down, as drawn.
    fn listed(&mut self) -> Vec<String> {
        self.frame(Vec::new());
        self.frame(Vec::new());
        let mut names: Vec<_> = self.frame(Vec::new());
        names.retain(|(t, _)| ["One", "Two", "Three"].contains(&t.as_str()));
        names.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
        names.into_iter().map(|(t, _)| t).collect()
    }

    /// The mod that the clashes dialog names as the one used.
    fn used_in_clash(&mut self) -> String {
        self.app.code.clashes_open = true;
        assert!(self.shows(text::clash_used()));
        let texts = self.frame(Vec::new());
        self.app.code.clashes_open = false;
        let at = texts.iter().position(|(t, _)| t == text::clash_used());
        texts[at.unwrap() + 1].0.clone()
    }
}

#[test]
fn mods_that_are_on_are_numbered_and_the_menu_moves_them() {
    let mut w = Window::new();
    for (name, folder) in [("One", "one"), ("Two", "two"), ("Three", "three")] {
        drop_cfg(&mut w, name, folder, &sets("Mods", folder));
        w.accept();
    }
    assert!(!w.shows("1"));
    for name in ["Two", "One"] {
        let row = w.app.code.rows.iter().find(|r| r.name == name);
        let id = row.unwrap().id.clone();
        w.app.toggle_code_mod(&id, true);
    }
    let two_first = [("One", Some(2)), ("Three", None), ("Two", Some(1))];
    let one_first = [("One", Some(1)), ("Three", None), ("Two", Some(2))];
    assert_eq!(w.priorities(), two_first);
    assert_eq!(w.listed(), ["Two", "One", "Three"], "those on come first");
    assert!(w.shows("1") && w.shows("2") && !w.shows("3"));
    assert_eq!(w.used_in_clash(), "One");

    w.press("Two", PointerButton::Secondary);
    w.click(text::move_up());
    assert_eq!(w.priorities(), two_first, "greyed out on number 1");
    w.press("Two", PointerButton::Secondary);
    w.click(text::move_down());
    assert_eq!(w.priorities(), one_first);
    assert_eq!(w.listed(), ["One", "Two", "Three"], "the row moved");
    assert_eq!(w.used_in_clash(), "Two");
    w.press("Two", PointerButton::Secondary);
    w.click(text::move_down());
    assert_eq!(w.priorities(), one_first, "greyed out on the last");

    w.drag("Two", "One");
    assert_eq!(w.listed(), ["Two", "One", "Three"], "dragged up");
    assert_eq!(w.used_in_clash(), "One");
    w.drag("Two", "One");
    assert_eq!(w.listed(), ["One", "Two", "Three"], "dragged down");
    w.drag("Three", "One");
    w.drag("One", "Three");
    assert_eq!(w.priorities(), one_first, "one that is off takes no part");

    w.app = App::new(AppPaths::in_dir(w.tmp.path()), w.tmp.path());
    w.app.refresh();
    assert_eq!(w.priorities(), one_first, "after a restart");
}

#[test]
fn a_zip_of_only_ordinary_mods_is_asked_about_like_a_folder_of_them() {
    let mut window = Window::new();
    let manifest = r#"{"id":"jet","name":"Jet","version":"1","author":"Ann","requires":[]}"#;
    let package = zip(
        &window.tmp.path().join("Jets.zip"),
        &[("mods/jet/mod.json", manifest)],
    );
    window.app.add_dropped(&package);
    let start = Instant::now();
    while window.app.pending_packages.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(30), "not unpacked");
        std::thread::sleep(Duration::from_millis(5));
        window.app.follow_code_mods(&window.ctx);
    }
    window.app.confirm_package();
    assert_eq!(window.app.mods.len(), 1);
    assert_eq!(window.errors(), Vec::<&str>::new());
}

#[test]
fn a_hand_installed_script_that_replaces_part_of_the_game_is_marked() {
    let mut window = Window::new();
    let cfg = window.tmp.path().join("game/override.cfg");
    write(&cfg, b"[autoload]\nMods=\"res://x/x.gd\"\n");
    write(&window.tmp.path().join("game/x/x.gd"), b"extends Node");
    window.app.refresh();
    assert_eq!(window.app.scripts.rows[0].badge, crate::Badge::ReplacesGame);
}

#[test]
fn ticking_an_imported_mod_asks_for_the_disclaimer_first() {
    let mut w = Window::new();
    w.add("1.0");
    let id = w.id();
    // As an import leaves it.
    let file = w
        .tmp
        .path()
        .join(format!("script_mods/{id}/1.0/package.json"));
    let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    record["unaccepted"] = true.into();
    write(&file, record.to_string().as_bytes());
    w.app.refresh();

    w.app.toggle_code_mod(&id, true);
    assert!(!w.app.code.rows[0].on);
    w.app.confirm_code_accept();
    assert!(!w.app.code.rows[0].on, "the box is not ticked yet");
    w.click(text::i_understand());
    w.click(text::code_accept());
    assert!(w.app.code.rows[0].on, "{:?}", w.errors());
    assert!(w.app.session.enabled().contains("jet"));
}

#[test]
fn an_imported_mod_that_replaces_the_loader_says_so_beside_the_disclaimer() {
    let mut w = Window::new();
    drop_cfg(&mut w, "Loader_v1.0", "x", &sets("Mods", "x"));
    w.accept();
    let id = w.id();
    // As an import leaves it.
    let file = w
        .tmp
        .path()
        .join(format!("script_mods/{id}/1.0/package.json"));
    let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    record["unaccepted"] = true.into();
    write(&file, record.to_string().as_bytes());
    w.app.refresh();

    w.app.toggle_code_mod(&id, true);
    assert!(w.app.code.accept.is_some());
    assert!(w.shows(text::code_replaces_loader()));
}

#[test]
fn a_mod_that_loses_to_the_players_own_settings_is_marked_with_what_won() {
    let mut window = Window::new();
    let cfg = sets("One", "one") + "[game]\nspeed=2\nsize=2\n";
    drop_cfg(&mut window, "One", "one", &cfg);
    window.accept();
    let id = window.app.code.rows[0].id.clone();
    window.app.toggle_code_mod(&id, true);
    assert!(window.shows(text::edit_overrides()));
    assert!(!window.shows(text::badge_overridden()));

    let override_cfg = window.tmp.path().join("game/override.cfg");
    write(&override_cfg, b"[game]\nspeed=1\nsize=1\n");
    let locked = window.app.session.lock().unwrap();
    let file = locked.make_overrides_file().unwrap();
    drop(locked);
    write(&file, b"[game]\nsize=3\n");
    assert!(window.app.sync_now());
    assert!(!window.shows(text::badge_runs_code()));
    let texts = window.frame(Vec::new());
    let badge = texts.iter().find(|(t, _)| t == text::badge_overridden());
    window.frame(vec![Event::PointerMoved(badge.unwrap().1)]);
    assert!(window.shows(&format!(
        "{}\ngame/speed: {}\ngame/size: {}",
        text::overridden_hover(),
        text::overridden_by_hand(),
        text::overridden_by_manual()
    )));

    // The badge of a clash does not hide it.
    drop_cfg(
        &mut window,
        "Two",
        "two",
        &(sets("Two", "two") + "[game]\nspeed=1\n"),
    );
    window.accept();
    let rows = window.app.code.rows.iter();
    let two = rows.clone().find(|r| r.name == "Two").unwrap().id.clone();
    window.app.toggle_code_mod(&two, true);
    assert!(window.shows(text::badge_clash()) && window.shows(text::badge_overridden()));
    let rows = window.app.code.rows.iter();
    let lost: Vec<_> = rows
        .map(|r| (r.name.as_str(), r.overridden.len()))
        .collect();
    assert_eq!(lost, [("One", 2), ("Two", 0)]);

    window.app.toggle_code_mod(&id, false);
    assert!(!window.shows(text::badge_overridden()));
}
