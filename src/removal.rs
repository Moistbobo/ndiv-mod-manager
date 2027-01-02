//! Taking the manager out of the game, and deleting what it keeps. Only what a journal records
//! leaves the game, and only the files and folders named here leave the manager's folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::agent::{self, Access};
use crate::config::{self, Config};
use crate::deploy::{self, Deployment, Journal};
use crate::dropbox::Dropbox;
use crate::error::{Error, Result};
use crate::game::{self, MusicPlace};
use crate::link;
use crate::override_cfg::OVERRIDE_FILE;
use crate::pilots::Pilots;
use crate::script_mod::{self, live::Blocks};
use crate::session::{LOCK_FILE, Locked, Session};
use crate::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Remove every link and copy from the game. The library and the settings stay.
    Game,
    /// Also delete the library, the settings and the registry entry.
    Everything,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptWhy {
    ChosenFolder,
    /// A data folder that is also a folder of the game.
    GameFolder,
    /// A pilots folder with no record that the manager made it.
    Unproven,
}

#[derive(Debug, Default)]
pub struct Preview {
    pub mods: usize,
    pub pilots: usize,
    pub files: usize,
    pub decals: usize,
    /// Folders and files of script mods.
    pub scripts: usize,
    /// Settings in `override.cfg`, which can be there with nothing linked.
    pub settings: usize,
    /// Size of the data folders that `Level::Everything` deletes.
    pub library_bytes: u64,
    /// Size of the settings, journals and log it deletes.
    pub settings_bytes: u64,
    pub kept: Vec<(PathBuf, KeptWhy)>,
}

impl Preview {
    pub fn links(&self) -> usize {
        self.mods + self.pilots + self.files + self.decals + self.scripts
    }

    /// Whether the manager has anything in the game.
    pub fn in_game(&self) -> bool {
        self.links() > 0 || self.settings > 0
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub removed: usize,
    /// Something else is under a journalled name now; it was kept.
    pub not_ours: Vec<PathBuf>,
    /// What could not be removed. Empty means done.
    pub left: Vec<(PathBuf, String)>,
    pub kept: Vec<(PathBuf, KeptWhy)>,
}

#[derive(Debug, Clone, Copy)]
enum Records {
    Mods,
    Pilots,
    Files,
    Decals,
    Scripts,
}

/// Every journal, with the folder of `game` that it links into.
fn journals(session: &Session, game: &Path) -> Vec<(Records, Deployment)> {
    let paths = &session.paths;
    let library = session.config.user_dropbox_dir(paths);
    let pilots = Pilots::new(session.config.pilots_dir(paths), game, &paths.pilot_journal);
    let mut found = vec![
        (
            Records::Mods,
            Deployment::new(game::mods_dir(game), &paths.journal),
        ),
        (Records::Pilots, pilots.deployment()),
    ];
    for place in MusicPlace::ALL {
        let shelf = Dropbox::new(&library, game, &paths.dropbox_journal).at(place);
        found.push((Records::Files, shelf.deployment()));
    }
    let decals = Dropbox::decals(&library, game, &paths.dropbox_journal);
    found.push((Records::Decals, decals.deployment()));
    found.push((
        Records::Scripts,
        Deployment::new(game, &paths.script_journal),
    ));
    found
}

fn journal_paths(session: &Session) -> Vec<PathBuf> {
    journals(session, Path::new(""))
        .into_iter()
        .map(|(_, d)| d.journal_path)
        .collect()
}

/// Where the journal at `index` of `journals` links to, in each of `games`.
fn link_folders(session: &Session, games: &[PathBuf], index: usize) -> Vec<PathBuf> {
    games
        .iter()
        .map(|game| journals(session, game).swap_remove(index).1.mods_dir)
        .collect()
}

/// Every folder that may hold links: a changed game folder leaves them behind in the old one, and
/// a folder that has lost `NDIV.exe` is no longer in `config.game_dir`.
fn game_folders(session: &Session) -> Vec<PathBuf> {
    let saved = config::load::<Config>(&session.paths.config).unwrap_or_default();
    let blocks = config::load::<Blocks>(&session.paths.script_blocks).unwrap_or_default();
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in [
        session.config.game_dir.clone(),
        session.config.linked_game_dir.clone(),
        saved.game_dir,
        saved.linked_game_dir,
        game::detect_game_dir(&session.exe_dir),
    ]
    .into_iter()
    .flatten()
    .chain(blocks.games().cloned())
    {
        if !found.iter().any(|f| agent::same_folder(f, &dir)) {
            found.push(dir);
        }
    }
    found
}

/// Whether the game is running from any folder that may hold links.
pub fn game_running(session: &Session) -> bool {
    let running = game::running_exes();
    game_folders(session)
        .iter()
        .any(|dir| game::is_running(dir, running.iter().map(PathBuf::as_path)))
}

/// Refuses when a file that says what is in the game, or where the data is, cannot be read.
fn check_readable(session: &Session) -> Result<()> {
    config::load::<Config>(&session.paths.config)?;
    for path in journal_paths(session) {
        config::load::<Journal>(&path)?;
    }
    config::load::<Blocks>(&session.paths.script_blocks)?;
    Ok(())
}

struct Data {
    delete: Vec<PathBuf>,
    kept: Vec<(PathBuf, KeptWhy)>,
}

fn overlap(a: &Path, b: &Path) -> bool {
    link::is_under(a, b) || link::is_under(b, a)
}

/// Which of the data folders `Level::Everything` deletes. A folder the player chose is never one,
/// nor is one that is a folder of the game, as `custom_pilots` is beside `NDIV.exe`. The game may
/// be gone and forgotten, so `custom_pilots` also needs the record that the manager made it.
fn data_folders(session: &Session, games: &[PathBuf]) -> Data {
    let paths = &session.paths;
    let config = &session.config;
    let chosen: Vec<&PathBuf> = [
        (&config.mods_source, &paths.store),
        (&config.pilots_source, &paths.pilots),
        (&config.user_dropbox_source, &paths.user_dropbox),
    ]
    .into_iter()
    .filter_map(|(source, default)| {
        source
            .as_ref()
            .filter(|dir| !agent::same_folder(dir, default))
    })
    .collect();
    let mut kept: Vec<(PathBuf, KeptWhy)> = chosen
        .iter()
        .map(|dir| ((*dir).clone(), KeptWhy::ChosenFolder))
        .collect();
    let mut delete = Vec::new();
    let made_pilots = fs::read_to_string(&paths.pilots_made)
        .is_ok_and(|made| agent::same_folder(Path::new(&made), &paths.pilots));
    for folder in [
        paths.store.clone(),
        paths.pilots.clone(),
        paths.user_dropbox.clone(),
        paths.edit_backups.clone(),
        paths.script_mods.clone(),
        paths.overrides.clone(),
        paths.user_dropbox.with_file_name("localizations"),
    ] {
        if fs::symlink_metadata(&folder).is_err() {
            continue;
        }
        let of_the_game = games.iter().any(|game| {
            link::is_under(&folder, game)
                || [
                    game::mods_dir(game),
                    game::pilots_dir(game),
                    game::translations_dir(game),
                    game.join(game::DECALS_DIR),
                ]
                .iter()
                .any(|dir| overlap(dir, &folder))
        });
        if of_the_game {
            kept.push((folder, KeptWhy::GameFolder));
        } else if chosen.iter().any(|dir| link::is_under(&folder, dir)) {
            if !chosen.iter().any(|dir| agent::same_folder(dir, &folder)) {
                kept.push((folder, KeptWhy::ChosenFolder));
            }
        } else if folder == paths.pilots && !made_pilots {
            kept.push((folder, KeptWhy::Unproven));
        } else {
            if let Ok(target) = link::junction_target(&folder) {
                kept.push((target, KeptWhy::ChosenFolder));
            }
            delete.push(folder);
        }
    }
    Data { delete, kept }
}

/// The settings, journals and log. The lock is not one: it goes last.
fn state_files(session: &Session) -> Vec<PathBuf> {
    let paths = &session.paths;
    let mut json = vec![
        paths.config.clone(),
        paths.profiles.clone(),
        paths.added.clone(),
        paths.folders.clone(),
        paths.pilot_folders.clone(),
        paths.script_blocks.clone(),
    ];
    json.extend(journal_paths(session));
    let tmp: Vec<PathBuf> = json.iter().map(|p| p.with_extension("json.tmp")).collect();
    json.extend(tmp);
    json.push(paths.log.clone());
    json.push(paths.pilots_made.clone());
    json
}

/// Bytes under `path`, without following links.
fn size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if link::is_reparse_or_symlink(path) {
        0
    } else if meta.is_dir() {
        let entries = fs::read_dir(path).into_iter().flatten().flatten();
        entries.map(|e| size(&e.path())).sum()
    } else {
        meta.len()
    }
}

/// What there is to remove and delete, for the player to read before saying so.
pub fn preview(session: &Session) -> Result<Preview> {
    check_readable(session)?;
    let games = game_folders(session);
    let data = data_folders(session, &games);
    let mut preview = Preview {
        settings: config::load::<Blocks>(&session.paths.script_blocks)?.settings(),
        library_bytes: data.delete.iter().map(|p| size(p)).sum(),
        settings_bytes: state_files(session).iter().map(|p| size(p)).sum(),
        kept: data.kept,
        ..Preview::default()
    };
    for (i, (records, deployment)) in journals(session, Path::new("")).into_iter().enumerate() {
        let journal: Journal = config::load(&deployment.journal_path)?;
        let folders = link_folders(session, &games, i);
        let there = journal
            .entries
            .keys()
            .filter(|name| {
                folders
                    .iter()
                    .any(|dir| fs::symlink_metadata(dir.join(name)).is_ok())
            })
            .count();
        *match records {
            Records::Mods => &mut preview.mods,
            Records::Pilots => &mut preview.pilots,
            Records::Files => &mut preview.files,
            Records::Decals => &mut preview.decals,
            Records::Scripts => &mut preview.scripts,
        } += there;
    }
    Ok(preview)
}

/// Removes a data folder. A junction in its place, or inside it, is unlinked and not followed.
fn delete_folder(path: &Path) -> Result<()> {
    if !link::junction_exists(path) && link::is_reparse_or_symlink(path) {
        return fs::remove_dir(path)
            .or_else(|_| fs::remove_file(path))
            .map_err(Error::io(path));
    }
    link::delete_path(path)
}

fn why(error: Error) -> String {
    match error {
        Error::Io { source, .. } => source.to_string(),
        other => other.to_string(),
    }
}

fn delete_file(path: &Path, left: &mut Vec<(PathBuf, String)>) {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            left.push((path.to_path_buf(), e.to_string()));
        }
        _ => {}
    }
}

impl Locked<'_> {
    /// Removes what the manager put in the game and, for `Level::Everything`, then deletes its own
    /// data and the permission `access` holds for this folder. Nothing changes when this returns
    /// an error before the first removal. Run it again to finish what `Report::left` names.
    pub fn delete_all(&mut self, level: Level, access: &Access) -> Result<Report> {
        if game_running(self) {
            return Err(Error::GameRunning(text::delete_close_game()));
        }
        check_readable(self)?;
        let games = game_folders(self);
        if level == Level::Game
            && let Some(profiles) = &mut self.profiles
        {
            for id in profiles.enabled().clone() {
                profiles.set(&id, false);
            }
            for id in profiles.scripts().to_vec() {
                profiles.set_script(&id, false);
            }
            self.save_profiles()?;
        }

        let mut report = Report::default();
        // Before the links go, so that no line names a missing script.
        script_mod::live::collect(&self.paths.script_mods)?;
        for game in &games {
            let library = self.config.pilots_dir(&self.paths);
            Pilots::new(library, game, &self.paths.pilot_journal).take_back()?;
            if let Err(e) = self.live(game, &self.overrides_file(game)).clear_override() {
                report.left.push((game.join(OVERRIDE_FILE), why(e)));
            }
        }
        if !report.left.is_empty() {
            return Ok(report);
        }
        for (i, journal) in journal_paths(self).into_iter().enumerate() {
            let done = deploy::withdraw(&journal, &link_folders(self, &games, i))?;
            report.removed += done.removed;
            report.not_ours.extend(done.not_ours);
            report.left.extend(done.left);
        }
        // The journals and the library are what a second run needs.
        if level == Level::Game || !report.left.is_empty() {
            return Ok(report);
        }

        if let Err(e) = access.revoke(&self.exe_dir) {
            report.left.push((self.exe_dir.clone(), e.to_string()));
        }
        let data = data_folders(self, &games);
        report.kept = data.kept;
        for folder in data.delete {
            if let Err(e) = delete_folder(&folder) {
                report.left.push((folder, why(e)));
            }
        }
        if !report.left.is_empty() {
            return Ok(report);
        }
        for file in state_files(self) {
            delete_file(&file, &mut report.left);
        }
        if report.left.is_empty() {
            let lock = self.paths.config.with_file_name(LOCK_FILE);
            delete_file(&lock, &mut report.left);
        }
        Ok(report)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::process::{Child, Command, Stdio};

    use tempfile::TempDir;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::*;
    use crate::config::{AppPaths, LanguageChoice};
    use crate::deploy::{EntryState, JournalEntry};
    use crate::link::LinkKind;

    const SHARE_READ_WRITE: u32 = 0x3;

    fn write(path: &Path, bytes: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A manager folder and a stand-in game, both in a folder of their own, and a registry key
    /// that only this test uses.
    struct Sandbox {
        tmp: TempDir,
        app: PathBuf,
        game: PathBuf,
        key: String,
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.key);
        }
    }

    impl Sandbox {
        fn new() -> Self {
            Self::with(|root| (root.join("app"), root.join("game")))
        }

        fn with(layout: impl FnOnce(&Path) -> (PathBuf, PathBuf)) -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let (app, game) = layout(tmp.path());
            write(&game.join(game::EXE_NAME), "");
            fs::create_dir_all(&app).unwrap();
            let name = tmp.path().file_name().unwrap().to_string_lossy();
            let key = format!(r"Software\NDIVModManagerTest\{name}");
            let sandbox = Self {
                tmp,
                app,
                game,
                key,
            };
            sandbox.configure(|_| {});
            sandbox
        }

        fn paths(&self) -> AppPaths {
            AppPaths::in_dir(&self.app)
        }

        fn access(&self) -> Access {
            Access::at(&self.key)
        }

        fn configure(&self, change: impl FnOnce(&mut Config)) {
            let path = self.paths().config;
            let mut config: Config = config::load(&path).unwrap();
            config.language = LanguageChoice::En;
            config.game_dir.get_or_insert(self.game.clone());
            change(&mut config);
            config::save(&path, &config).unwrap();
        }

        fn open(&self) -> Session {
            let (session, errors) = Session::open(self.paths(), &self.app);
            assert_eq!(errors, Vec::<String>::new());
            session
        }

        fn run(&self, level: Level) -> Result<Report> {
            let mut session = self.open();
            let mut locked = session.lock().unwrap();
            locked.delete_all(level, &self.access())
        }

        /// Links `src` as `dst` and records it, as a sync does.
        fn link(&self, journal: &str, kind: LinkKind, src: &Path, dst: &Path) {
            fs::create_dir_all(dst.parent().unwrap()).unwrap();
            link::create(kind, src, dst).unwrap();
            let path = self.app.join(journal);
            let mut recorded: Journal = config::load(&path).unwrap();
            recorded.entries.insert(
                dst.file_name().unwrap().to_string_lossy().into_owned(),
                JournalEntry {
                    kind,
                    src: src.to_path_buf(),
                    state: EntryState::Done,
                    identity: Some(link::identity(kind, dst).unwrap()),
                },
            );
            config::save(&path, &recorded).unwrap();
        }

        /// Records `custom_pilots` as made by the manager, as adding the first pilot does.
        fn made_pilots(&self) {
            let paths = self.paths();
            fs::write(
                &paths.pilots_made,
                paths.pilots.to_string_lossy().as_bytes(),
            )
            .unwrap();
        }

        /// One link of every journal and kind. Returns where each is in the game.
        fn link_everything(&self, game: &Path) -> Vec<PathBuf> {
            let paths = self.paths();
            write(&paths.store.join("folder/mod.json"), "folder");
            write(&paths.store.join("copied/data/a.json"), "copied");
            write(&paths.store.join("zipped.zip"), "zip");
            write(&paths.pilots.join("ace/ace.glb"), "ace");
            for file in ["words.po", "menu/a.ogg", "base/b.ogg", "combat/c.ogg"] {
                write(&paths.user_dropbox.join(file), file);
            }
            write(&paths.user_dropbox.join("decals/star.png"), "star");
            use LinkKind::{Copy, Hardlink, Junction};
            let store = &paths.store;
            let library = &paths.user_dropbox;
            [
                (
                    "deployed.json",
                    Junction,
                    store.join("folder"),
                    "mods/folder",
                ),
                ("deployed.json", Copy, store.join("copied"), "mods/copied"),
                (
                    "deployed.json",
                    Hardlink,
                    store.join("zipped.zip"),
                    "mods/zipped.zip",
                ),
                (
                    "deployed_pilots.json",
                    Junction,
                    paths.pilots.join("ace"),
                    "custom_pilots/ace",
                ),
                (
                    "deployed_localizations.json",
                    Hardlink,
                    library.join("words.po"),
                    "user-dropbox/words.po",
                ),
                (
                    "deployed_music_menu.json",
                    Hardlink,
                    library.join("menu/a.ogg"),
                    "user-dropbox/menu/a.ogg",
                ),
                (
                    "deployed_music_base.json",
                    Hardlink,
                    library.join("base/b.ogg"),
                    "user-dropbox/base/b.ogg",
                ),
                (
                    "deployed_music_combat.json",
                    Hardlink,
                    library.join("combat/c.ogg"),
                    "user-dropbox/combat/c.ogg",
                ),
                (
                    "deployed_decals.json",
                    Copy,
                    library.join("decals/star.png"),
                    "decals/star.png",
                ),
            ]
            .into_iter()
            .map(|(journal, kind, src, dst)| {
                let dst = game.join(dst);
                self.link(journal, kind, &src, &dst);
                dst
            })
            .collect()
        }
    }

    const PLAYERS: [&str; 5] = [
        "mods/own.zip",
        "custom_pilots/own/own.glb",
        "user-dropbox/own.po",
        "user-dropbox/menu/own.ogg",
        "decals/own.png",
    ];

    fn players_files(game: &Path) {
        for file in PLAYERS {
            write(&game.join(file), "the player's");
        }
    }

    #[track_caller]
    fn assert_players_files(game: &Path) {
        for file in PLAYERS {
            assert_eq!(
                fs::read_to_string(game.join(file)).unwrap(),
                "the player's",
                "{file}"
            );
        }
    }

    fn there(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    #[test]
    fn level_game_takes_out_the_links_and_keeps_the_library() {
        let s = Sandbox::new();
        let linked = s.link_everything(&s.game);
        players_files(&s.game);
        let mut session = s.open();
        {
            let mut locked = session.lock().unwrap();
            locked.profiles.as_mut().unwrap().set("folder", true);
            locked.save_profiles().unwrap();
        }
        let before = preview(&session).unwrap();
        assert_eq!(
            (before.mods, before.pilots, before.files, before.decals),
            (3, 1, 4, 1)
        );

        let report = s.run(Level::Game).unwrap();

        assert_eq!(report.removed, linked.len());
        assert_eq!(report.left, []);
        assert!(linked.iter().all(|p| !there(p)), "{linked:?}");
        assert_players_files(&s.game);
        let paths = s.paths();
        for kept in ["folder/mod.json", "copied/data/a.json", "zipped.zip"] {
            assert!(paths.store.join(kept).is_file(), "{kept}");
        }
        assert!(paths.pilots.join("ace/ace.glb").is_file());
        assert!(paths.user_dropbox.join("decals/star.png").is_file());
        assert_eq!(s.open().enabled().len(), 0);
    }

    #[test]
    fn everything_deletes_the_data_and_this_folders_permission_only() {
        let s = Sandbox::new();
        let paths = s.paths();
        let model = s.tmp.path().join("own.glb");
        let json = br#"{"asset":{"version":"2.0"}} "#;
        let mut glb = b"glTF".to_vec();
        for n in [2, 20 + json.len() as u32, json.len() as u32] {
            glb.extend(n.to_le_bytes());
        }
        glb.extend(b"JSON");
        glb.extend(json);
        fs::write(&model, glb).unwrap();
        Pilots::new(&paths.pilots, &s.game, &paths.pilot_journal)
            .add(&model)
            .unwrap();
        let linked = s.link_everything(&s.game);
        players_files(&s.game);
        write(&paths.edit_backups.join("a.json"), "backup");
        write(&s.app.join("localizations/old.po"), "old");
        write(&paths.added.with_extension("json.tmp"), "half");
        write(&paths.log, "log");
        write(&s.app.join("ndiv_mod_manager.exe"), "exe");
        write(&s.app.join("notes.txt"), "mine");
        let access = s.access();
        let other = s.tmp.path().join("other");
        access.allow(&s.app, &s.game).unwrap();
        access.allow(&other, &s.game).unwrap();

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        assert!(linked.iter().all(|p| !there(p)), "{linked:?}");
        assert_players_files(&s.game);
        let mut left: Vec<String> = fs::read_dir(&s.app)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["ndiv_mod_manager.exe", "notes.txt"]);
        assert!(!access.knows(&s.app));
        assert!(access.knows(&other));
    }

    #[test]
    fn chosen_folders_are_left_alone() {
        let s = Sandbox::new();
        let mods = s.tmp.path().join("my-build");
        let pilots = s.tmp.path().join("my-pilots");
        let files = s.paths().store.join("inside-the-default");
        for dir in [&mods, &pilots, &files] {
            write(&dir.join("keep.txt"), "keep");
        }
        s.configure(|c| {
            c.mods_source = Some(mods.clone());
            c.pilots_source = Some(pilots.clone());
            c.user_dropbox_source = Some(files.clone());
        });

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        for dir in [&mods, &pilots, &files] {
            assert!(dir.join("keep.txt").is_file(), "{dir:?}");
            assert!(
                report.kept.contains(&(dir.clone(), KeptWhy::ChosenFolder)),
                "{:?}",
                report.kept
            );
        }
    }

    #[test]
    fn a_manager_beside_the_game_keeps_the_games_pilots() {
        let s = Sandbox::with(|root| (root.join("game"), root.join("game")));
        players_files(&s.game);
        write(&s.paths().store.join("m/mod.json"), "m");

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        assert_players_files(&s.game);
        assert!(!there(&s.paths().store));
        assert!(s.game.join(game::EXE_NAME).is_file());
        assert_eq!(report.kept, [(s.paths().pilots, KeptWhy::GameFolder)]);
    }

    #[test]
    fn pilots_stay_when_the_game_beside_the_manager_is_forgotten() {
        let s = Sandbox::with(|root| (root.join("game"), root.join("game")));
        players_files(&s.game);
        write(&s.paths().store.join("m/mod.json"), "m");
        fs::remove_file(s.game.join(game::EXE_NAME)).unwrap();
        fs::remove_file(s.paths().config).unwrap();

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        assert_players_files(&s.game);
        assert!(!there(&s.paths().store));
        assert_eq!(report.kept, [(s.paths().pilots, KeptWhy::Unproven)]);
    }

    #[test]
    fn a_players_file_under_a_journalled_name_stays() {
        let s = Sandbox::new();
        s.link_everything(&s.game);
        let taken = s.game.join("mods/zipped.zip");
        fs::remove_file(&taken).unwrap();
        write(&taken, "the player's");

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.not_ours, std::slice::from_ref(&taken));
        assert_eq!(report.left, []);
        assert_eq!(fs::read_to_string(taken).unwrap(), "the player's");
    }

    #[test]
    fn the_old_game_folder_is_cleaned_too() {
        let s = Sandbox::new();
        let old = s.tmp.path().join("old-game");
        let in_old = s.link_everything(&old);
        write(&s.game.join("mods/zipped.zip"), "the player's");
        // It has lost the game, so only the saved config still names it.
        s.configure(|c| c.linked_game_dir = Some(old.clone()));

        let report = s.run(Level::Game).unwrap();

        assert_eq!(report.left, []);
        assert!(in_old.iter().all(|p| !there(p)), "{in_old:?}");
        assert!(s.game.join("mods/zipped.zip").is_file());
    }

    fn hold(path: &Path, share: u32) -> fs::File {
        OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(path)
            .unwrap()
    }

    #[test]
    fn what_is_held_is_named_and_a_second_run_finishes() {
        let s = Sandbox::new();
        s.link_everything(&s.game);
        let copy = s.game.join("mods/copied");
        let zipped = s.game.join("mods/zipped.zip");
        write(&s.paths().store.join("copied/data/b.json"), "b");
        fs::copy(
            s.paths().store.join("copied/data/b.json"),
            copy.join("data/b.json"),
        )
        .unwrap();
        let journal = s.paths().journal;
        let mut recorded: Journal = config::load(&journal).unwrap();
        recorded.entries.get_mut("copied").unwrap().identity =
            Some(link::identity(LinkKind::Copy, &copy).unwrap());
        config::save(&journal, &recorded).unwrap();

        let held_in_copy = hold(&copy.join("data/b.json"), SHARE_READ_WRITE);
        let held_link = hold(&zipped, 0);

        let report = s.run(Level::Everything).unwrap();

        let named: Vec<&PathBuf> = report.left.iter().map(|(p, _)| p).collect();
        assert_eq!(named, [&copy, &zipped]);
        assert!(copy.join("data/a.json").is_file());
        assert!(copy.join("data/b.json").is_file());
        assert!(s.paths().store.join("zipped.zip").is_file());
        assert!(s.paths().config.is_file());

        drop((held_in_copy, held_link));
        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        assert_eq!(report.not_ours, Vec::<PathBuf>::new());
        assert!(!there(&copy) && !there(&zipped));
        assert!(!there(&s.paths().store) && !there(&s.paths().config));
    }

    #[test]
    fn a_data_folder_that_cannot_be_deleted_keeps_the_settings_for_another_run() {
        let s = Sandbox::new();
        write(&s.paths().store.join("m/mod.json"), "m");
        let held = hold(&s.paths().store.join("m/mod.json"), SHARE_READ_WRITE);

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left.len(), 1);
        assert_eq!(report.left[0].0, s.paths().store);
        assert!(s.paths().config.is_file());

        drop(held);
        assert_eq!(s.run(Level::Everything).unwrap().left, []);
        assert!(!there(&s.paths().store) && !there(&s.paths().config));
    }

    struct Running(Child);

    impl Drop for Running {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn run_game(game: &Path) -> Running {
        let ping = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/PING.EXE");
        let exe = game.join(game::EXE_NAME);
        fs::copy(ping, &exe).unwrap();
        let child = Command::new(exe)
            .args(["-n", "120", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Running(child)
    }

    #[test]
    fn nothing_changes_while_the_game_runs_from_either_folder() {
        for running_in_old in [false, true] {
            let s = Sandbox::new();
            let old = s.tmp.path().join("old-game");
            write(&old.join(game::EXE_NAME), "");
            s.configure(|c| c.linked_game_dir = Some(old.clone()));
            let linked = s.link_everything(&s.game);
            let _game = run_game(if running_in_old { &old } else { &s.game });

            let refused = s.run(Level::Everything);

            assert!(matches!(refused, Err(Error::GameRunning(_))), "{refused:?}");
            assert!(linked.iter().all(|p| there(p)));
            assert!(s.paths().store.join("zipped.zip").is_file());
        }
    }

    #[test]
    fn a_junction_inside_the_data_is_not_followed() {
        let s = Sandbox::new();
        let outside = s.tmp.path().join("outside");
        write(&outside.join("keep.txt"), "keep");
        fs::create_dir_all(s.paths().store.join("m")).unwrap();
        junction::create(&outside, s.paths().store.join("m/link")).unwrap();
        junction::create(&outside, &s.paths().pilots).unwrap();
        s.made_pilots();

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left, []);
        assert!(!there(&s.paths().store) && !there(&s.paths().pilots));
        assert!(outside.join("keep.txt").is_file());
        assert_eq!(report.kept.len(), 1, "{:?}", report.kept);
    }

    #[test]
    fn an_unreadable_journal_refuses_before_anything_changes() {
        let s = Sandbox::new();
        let linked = s.link_everything(&s.game);
        let session = s.open();
        write(&s.app.join("deployed_decals.json"), "not json");

        assert!(preview(&session).is_err());
        let refused = s.run(Level::Everything).unwrap_err();

        assert!(
            refused.to_string().contains("deployed_decals.json"),
            "{refused}"
        );
        assert!(linked.iter().all(|p| there(p)));
        assert!(s.paths().store.join("zipped.zip").is_file());
    }

    #[test]
    fn links_with_no_known_game_folder_keep_the_data() {
        let s = Sandbox::new();
        s.link_everything(&s.game);
        let path = s.paths().config;
        let mut saved: Config = config::load(&path).unwrap();
        saved.game_dir = None;
        saved.linked_game_dir = None;
        config::save(&path, &saved).unwrap();

        let report = s.run(Level::Everything).unwrap();

        assert_eq!(report.left.len(), 9);
        assert!(s.paths().store.join("zipped.zip").is_file());
        assert!(path.is_file());
    }
}
