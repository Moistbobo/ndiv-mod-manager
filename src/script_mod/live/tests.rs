use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::*;
use crate::config::{AppPaths, Config};
use crate::game;
use crate::script_mod;
use crate::session::Session;
use crate::store::testutil::make_zip;

const TODAY: &str = "2026-12-29";
const PLAYERS: &str = "; mine\r\n[autoload]\r\nOwn=\"res://own/a.gd\"\r\n\r\n[game]\r\nspeed=1";

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// A manager folder and a stand-in game beside it.
struct Sandbox {
    tmp: TempDir,
    session: Session,
}

impl Sandbox {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        put(&game.join(game::EXE_NAME), "");
        fs::create_dir_all(game.join("mods")).unwrap();
        let config = Config {
            game_dir: Some(game),
            ..Config::default()
        };
        fs::create_dir(tmp.path().join("app")).unwrap();
        let paths = AppPaths::in_dir(&tmp.path().join("app"));
        config::save(&paths.config, &config).unwrap();
        let session = Self::open(tmp.path());
        Self { tmp, session }
    }

    fn open(dir: &Path) -> Session {
        let app = dir.join("app");
        let (session, errors) = Session::open(AppPaths::in_dir(&app), &app);
        assert_eq!(errors, Vec::<String>::new());
        session
    }

    fn game(&self, file: &str) -> PathBuf {
        self.tmp.path().join("game").join(file)
    }

    fn read(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.game(file)).ok()
    }

    fn cfg(&self) -> Option<String> {
        self.read(OVERRIDE_FILE)
    }

    /// Adds a package with these files, as `<name> v<version>`.
    fn add(&mut self, name: &str, files: &[(&str, &str)], of: Option<&str>) -> String {
        let package = self.tmp.path().join("dropped").join(name);
        for (file, body) in files {
            put(&package.join(file), body);
        }
        self.add_folder(&package, of)
    }

    fn add_folder(&mut self, package: &Path, of: Option<&str>) -> String {
        let library = self.session.script_library();
        let staged = script_mod::inspect(package).unwrap();
        let staged = staged.stage(&library, |_| None, |_, _| true);
        let staged = staged.unwrap().unwrap();
        let mut locked = self.session.lock().unwrap();
        let added = locked.add_script_mod(&staged, of, TODAY).unwrap();
        added.saved.unwrap();
        added.added.id
    }

    fn turn(&mut self, id: &str, on: bool) {
        let mut locked = self.session.lock().unwrap();
        locked.set_script_mod(id, on).unwrap().saved.unwrap();
    }

    fn sync(&mut self) -> Report {
        self.session.lock().unwrap().sync_scripts().unwrap()
    }

    /// Every file and link of the game folder, with a file's contents.
    fn picture(&self) -> Vec<(String, Vec<u8>)> {
        let mut files = Vec::new();
        store::walk(&self.game(""), "", &mut files).unwrap();
        files.sort();
        let read = |f: String| (f.clone(), fs::read(self.game(&f)).unwrap());
        let mut all: Vec<_> = files.into_iter().map(read).collect();
        for entry in fs::read_dir(self.game("")).unwrap() {
            let path = entry.unwrap().path();
            if let Ok(target) = link::junction_target(&path) {
                all.push((
                    path.display().to_string(),
                    target.display().to_string().into(),
                ));
            }
        }
        all
    }
}

fn settings(name: &str, folder: &str) -> String {
    format!("[autoload]\n{name}=\"*res://{folder}/{name}.gd\"\n")
}

/// `A` and `B` share the folder `Lib` and differ over one file and one setting there.
fn two(s: &mut Sandbox) -> (String, String) {
    let cfg = |name: &str, speed: &str| settings(name, name) + &format!("[game]\nspeed={speed}\n");
    let a = s.add(
        "A v1",
        &[
            (OVERRIDE_FILE, &cfg("A", "2")),
            ("A/A.gd", "a"),
            ("Lib/one.gd", "a"),
            ("Lib/same.gd", "same"),
            ("Loose.gd", "loose"),
        ],
        None,
    );
    let b = s.add(
        "B v1",
        &[
            (OVERRIDE_FILE, &cfg("B", "3")),
            ("B/B.gd", "b"),
            ("lib/One.gd", "b"),
            ("lib/same.gd", "same"),
            ("lib/sub/two.gd", "b"),
        ],
        None,
    );
    assert_ne!(a, b);
    (a, b)
}

/// The speed of `PLAYERS`, where a mod of `two` sets another.
fn by_hand(id: &str) -> Overridden {
    Overridden {
        setting: "game/speed".into(),
        mods: vec![id.into()],
        by: Winner::ByHand,
    }
}

#[test]
fn a_mod_goes_in_and_comes_out_without_a_trace() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    let before = s.picture();
    let (a, _) = two(&mut s);
    assert!(!s.sync().changed, "a new mod is off");

    s.turn(&a, true);
    assert_eq!(s.picture(), before, "until the next sync");
    let report = s.sync();
    assert!(report.changed && report.troubles.is_empty(), "{report:?}");
    assert_eq!(report.in_game, std::slice::from_ref(&a));
    assert_eq!(report.overridden, [by_hand(&a)]);
    assert_eq!(s.read("A/A.gd").as_deref(), Some("a"));
    assert_eq!(s.read("Loose.gd").as_deref(), Some("loose"));
    let cfg = s.cfg().unwrap();
    assert!(cfg.starts_with(PLAYERS));
    assert!(cfg.contains("A=\"*res://A/A.gd\""), "{cfg}");
    assert!(!cfg.contains("speed=2"), "the player's line wins: {cfg}");

    let with = s.picture();
    assert!(!s.sync().changed);
    assert_eq!(s.picture(), with);

    s.turn(&a, false);
    s.sync();
    assert_eq!(s.picture(), before);
}

#[test]
fn a_player_without_script_mods_is_left_alone() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    s.sync();
    let made: Vec<_> = fs::read_dir(s.tmp.path().join("app"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("script"))
        .collect();
    assert!(made.is_empty(), "{made:?}");
}

#[test]
fn an_override_file_the_manager_made_goes_once_nothing_is_left_in_it() {
    let mut s = Sandbox::new();
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    s.sync();
    assert!(s.cfg().is_some());
    s.turn(&a, false);
    s.sync();
    assert_eq!(s.cfg(), None);

    // The game's own settings, and a comment, count as something.
    for left in [
        "[rendering]\nrendering_device/driver=\"d3d12\"\n",
        "; note\n",
    ] {
        s.turn(&a, true);
        s.sync();
        let cfg = s.cfg().unwrap();
        put(&s.game(OVERRIDE_FILE), format!("{left}{cfg}"));
        s.turn(&a, false);
        s.sync();
        assert_eq!(s.cfg().as_deref(), Some(left));
        fs::remove_file(s.game(OVERRIDE_FILE)).unwrap();
        s.sync();
    }

    // One the player had stays, even when empty.
    put(&s.game(OVERRIDE_FILE), "");
    s.turn(&a, true);
    s.sync();
    s.turn(&a, false);
    s.sync();
    assert_eq!(s.cfg().as_deref(), Some(""));
}

/// As the game writes the file: no comments, one section each, the last value of each key.
fn rewritten(cfg: &str) -> String {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let mut at = 0;
    for line in cfg.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            let name = name.trim_end_matches(']').to_owned();
            at = sections
                .iter()
                .position(|s| s.0 == name)
                .unwrap_or_else(|| {
                    sections.push((name, Vec::new()));
                    sections.len() - 1
                });
        } else if let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with(';')) {
            let keys = &mut sections[at].1;
            keys.retain(|(k, _)| k != key);
            keys.push((key.into(), value.into()));
        }
    }
    let lines = |keys: Vec<(String, String)>| -> String {
        keys.into_iter()
            .map(|(k, v)| format!("{k}={v}\n"))
            .collect()
    };
    let text = sections
        .into_iter()
        .map(|(name, keys)| format!("[{name}]\n\n{}\n", lines(keys)));
    text.collect()
}

#[test]
fn the_block_is_still_the_managers_after_the_game_wrote_the_file() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.sync();
    let cfg = rewritten(&s.cfg().unwrap());
    put(&s.game(OVERRIDE_FILE), &cfg);
    let listed = |s: &Sandbox| -> Vec<String> {
        let found = s.session.scripts().unwrap().1;
        found.into_iter().map(|s| s.entry.name).collect()
    };
    assert_eq!(
        listed(&s),
        ["Own"],
        "a script mod's own is not listed twice"
    );

    s.turn(&b, true);
    s.sync();
    put(&s.game(OVERRIDE_FILE), rewritten(&s.cfg().unwrap()));
    s.turn(&a, false);
    s.turn(&b, false);
    s.sync();
    let says = |cfg: &str| -> Vec<String> {
        let lines = cfg.lines().filter(|line| !line.is_empty());
        lines.map(str::to_owned).collect()
    };
    assert_eq!(says(&s.cfg().unwrap()), says(&rewritten(PLAYERS)));
}

#[test]
fn the_mod_turned_on_last_wins_and_the_clashes_are_named() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    for (first, last, one, speed) in [(&a, &b, "b", "3"), (&b, &a, "a", "2")] {
        s.turn(&a, false);
        s.turn(&b, false);
        s.turn(first, true);
        s.turn(last, true);
        assert!(s.sync().troubles.is_empty());
        assert_eq!(s.read("Lib/one.gd").as_deref(), Some(one));
        assert_eq!(s.read("Lib/sub/two.gd").as_deref(), Some("b"));
        assert_eq!(s.read("A/A.gd").as_deref(), Some("a"));
        assert_eq!(s.read("B/B.gd").as_deref(), Some("b"));
        let cfg = s.cfg().unwrap();
        assert!(cfg.contains(&format!("speed={speed}\n")), "{cfg}");
        assert!(!s.sync().changed);

        let mods = s.session.script_mods().unwrap().mods;
        let clashes = clashes(&s.session.active_scripts(&mods).0);
        let what: Vec<String> = clashes
            .iter()
            .map(|c| match &c.what {
                Clashing::File(f) => f.to_lowercase(),
                Clashing::Setting(f) => f.clone(),
            })
            .collect();
        assert_eq!(what, ["game/speed", "lib/one.gd"]);
        assert!(clashes.iter().all(|c| c.mods == [0, 1]));
    }
    let merged = merged_folders(&s.session.paths.script_mods).unwrap();
    assert_eq!(merged.len(), 1, "one that is not in use is deleted");
}

#[test]
fn a_moved_mod_wins_and_each_profile_keeps_its_own_order() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    // One that is not in the library any more, which a move steps over.
    for id in [&a, "gone", &b] {
        s.turn(id, true);
    }
    s.sync();
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("b"));

    let move_ = |s: &mut Sandbox, up| {
        let mut locked = s.session.lock().unwrap();
        locked.move_script_mod(&a, up).unwrap();
    };
    move_(&mut s, false);
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("b"), "until a sync");
    assert_eq!(s.sync().in_game, [b.clone(), a.clone()]);
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("a"));
    let cfg = s.cfg().unwrap();
    assert!(cfg.contains("speed=2\n"), "{cfg}");

    let change = |s: &mut Sandbox, change: &dyn Fn(&mut crate::profiles::Profiles)| {
        let mut locked = s.session.lock().unwrap();
        change(locked.profiles.as_mut().unwrap());
        locked.save_profiles().unwrap();
    };
    change(&mut s, &|p| p.create("Two").unwrap());
    move_(&mut s, true);
    s.session = Sandbox::open(s.tmp.path());
    assert_eq!(s.sync().in_game, [a.clone(), b.clone()]);
    change(&mut s, &|p| assert!(p.select("Default")));
    assert_eq!(s.sync().in_game, [b.clone(), a.clone()]);
    change(&mut s, &|p| assert!(p.select("Two")));
    assert_eq!(s.sync().in_game, [a.clone(), b.clone()]);
}

#[test]
fn what_the_game_writes_in_a_shared_folder_reaches_the_mods() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.turn(&b, true);
    s.sync();
    put(&s.game("Lib/clips/new.txt"), "new");
    // Saved beside and renamed over, as many programs do. That breaks the hard link.
    fs::remove_file(s.game("Lib/one.gd")).unwrap();
    put(&s.game("Lib/one.gd"), "edited");
    let later = SystemTime::now() + Duration::from_secs(5);
    let edited = fs::File::options().write(true).open(s.game("Lib/one.gd"));
    edited.unwrap().set_modified(later).unwrap();

    s.sync();
    assert_eq!(s.read("Lib/clips/new.txt").as_deref(), Some("new"));
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("edited"));
    assert!(!s.sync().changed);
    s.turn(&a, false);
    s.sync();
    assert_eq!(s.read("Lib/clips/new.txt").as_deref(), Some("new"));
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("edited"));
    s.turn(&b, false);
    s.turn(&a, true);
    s.sync();
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("a"));
    assert_eq!(s.read("Lib/clips/new.txt"), None);
}

#[test]
fn a_folder_put_there_by_hand_is_not_touched_and_keeps_its_mod_out() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    put(&s.game("a/mine.txt"), "mine");
    s.turn(&a, true);
    s.turn(&b, true);
    let report = s.sync();
    assert_eq!(report.in_game, std::slice::from_ref(&b));
    assert_eq!(report.troubles.len(), 1);
    assert!(matches!(&report.troubles[0], Trouble::Blocked { path, .. } if *path == s.game("A")));
    assert_eq!(s.read("a/mine.txt").as_deref(), Some("mine"));
    assert_eq!(s.read("Loose.gd"), None);
    assert_eq!(s.read("lib/One.gd").as_deref(), Some("b"));
    let cfg = s.cfg().unwrap();
    assert!(cfg.contains("res://B/B.gd") && !cfg.contains("res://A/A.gd"));

    fs::remove_dir_all(s.game("a")).unwrap();
    assert_eq!(s.sync().in_game, [a, b]);
}

#[test]
fn a_players_file_that_can_not_be_followed_is_not_written() {
    let mut s = Sandbox::new();
    let odd = "[input]\nfire={\n}\n";
    put(&s.game(OVERRIDE_FILE), odd);
    let before = s.picture();
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    let report = s.sync();
    assert_eq!(
        report.troubles,
        [Trouble::Override(Refusal::NotPlain { line: 2 })]
    );
    assert!(report.in_game.is_empty());
    assert_eq!(s.picture(), before);
}

#[test]
fn each_profile_has_its_own_script_mods() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    let change = |s: &mut Sandbox, change: &dyn Fn(&mut crate::profiles::Profiles)| {
        let mut locked = s.session.lock().unwrap();
        change(locked.profiles.as_mut().unwrap());
        locked.save_profiles().unwrap();
    };
    change(&mut s, &|p| p.create("Two").unwrap());
    s.turn(&a, false);
    s.turn(&b, true);
    assert_eq!(s.sync().in_game, std::slice::from_ref(&b));
    change(&mut s, &|p| assert!(p.select("Default")));
    s.session = Sandbox::open(s.tmp.path());
    assert_eq!(s.sync().in_game, std::slice::from_ref(&a));
    assert_eq!(s.read("B/B.gd"), None);
    change(&mut s, &|p| {
        p.rename("One").unwrap();
        assert_eq!(p.scripts(), std::slice::from_ref(&a));
        assert!(p.delete_active());
        assert_eq!(p.scripts(), std::slice::from_ref(&b));
        p.create("One").unwrap();
        p.forget_script(&b);
        assert!(p.scripts().is_empty());
    });
}

#[test]
fn added_files_follow_the_version_in_use() {
    let mut s = Sandbox::new();
    let v = |n: &str| {
        [
            ("A/A.gd".to_owned(), n.to_owned()),
            ("A/set.cfg".into(), n.into()),
        ]
    };
    let cfg = settings("A", "A");
    let add = |s: &mut Sandbox, n: &str, of: Option<&str>| {
        let files = v(n);
        let mut files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
        files.push((OVERRIDE_FILE, &cfg));
        s.add(&format!("A v{n}.0"), &files, of)
    };
    let id = add(&mut s, "1", None);
    s.turn(&id, true);
    s.sync();
    put(&s.game("A/clips/a.mov"), "clip");
    put(&s.game("A/set.cfg"), "changed");

    assert_eq!(add(&mut s, "2", Some(&id)), id);
    s.sync();
    assert_eq!(s.read("A/A.gd").as_deref(), Some("2"));
    assert_eq!(s.read("A/clips/a.mov").as_deref(), Some("clip"));
    assert_eq!(
        s.read("A/set.cfg").as_deref(),
        Some("2"),
        "an edit stays with its version"
    );

    let used = s.session.lock().unwrap().use_script_version(&id, "1.0");
    assert!(used.unwrap());
    s.sync();
    assert_eq!(s.read("A/A.gd").as_deref(), Some("1"));
    assert_eq!(s.read("A/clips/a.mov").as_deref(), Some("clip"));
    assert_eq!(s.read("A/set.cfg").as_deref(), Some("changed"));

    // Deleting the version in use hands over to the other, and the last takes everything.
    let mods = s.session.script_mods().unwrap().mods;
    assert_eq!(
        mods[0].version("1.0").unwrap().added_files().unwrap(),
        ["A/clips/a.mov"]
    );
    let deleted = s
        .session
        .lock()
        .unwrap()
        .delete_script_mod(&id, Some("1.0"));
    assert_eq!(deleted.unwrap().troubles, []);
    assert_eq!(s.read("A/A.gd").as_deref(), Some("2"));
    assert_eq!(s.read("A/clips/a.mov").as_deref(), Some("clip"));
    s.session
        .lock()
        .unwrap()
        .delete_script_mod(&id, None)
        .unwrap();
    assert!(!s.game("A").exists() && s.cfg().is_none());
    assert!(s.session.script_mods().unwrap().mods.is_empty());
    assert!(s.session.profiles.as_ref().unwrap().scripts().is_empty());
}

#[test]
fn a_file_added_in_a_shared_folder_moves_to_the_version_in_use() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.turn(&b, true);
    s.sync();
    put(&s.game("Lib/set.txt"), "old");
    let cfg = settings("B", "B");
    let files = [
        (OVERRIDE_FILE, &*cfg),
        ("B/B.gd", "b2"),
        ("lib/One.gd", "b2"),
    ];
    s.add("B v2", &files, Some(&b));
    s.sync();
    assert_eq!(s.read("Lib/set.txt").as_deref(), Some("old"));
    let in_version = |s: &Sandbox, release: &str| {
        let mods = s.session.script_mods().unwrap().mods;
        let m = mods.iter().find(|m| m.id == b).unwrap();
        m.version(release).unwrap().added_files().unwrap()
    };
    assert_eq!(
        in_version(&s, "1"),
        Vec::<String>::new(),
        "moved, not copied"
    );
    assert_eq!(in_version(&s, "2"), ["lib/set.txt"]);

    put(&s.game("Lib/set.txt"), "new");
    let mut locked = s.session.lock().unwrap();
    assert!(locked.use_script_version(&b, "1").unwrap());
    drop(locked);
    s.sync();
    assert_eq!(s.read("Lib/set.txt").as_deref(), Some("new"));
}

#[test]
fn a_broken_script_mod_does_not_keep_another_from_being_deleted() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.turn(&b, true);
    s.sync();
    let library = s.session.paths.script_mods.clone();
    s.session.lock().unwrap().set_script_mod(&a, false).unwrap();
    s.sync();
    fs::remove_dir_all(library.join(format!("{a}/1/files/A"))).unwrap();
    s.turn(&a, true);
    s.session
        .lock()
        .unwrap()
        .delete_script_mod(&b, None)
        .unwrap();
    assert!(!library.join(&b).exists() && !link::junction_exists(&s.game("B")));
    assert!(library.join(&a).exists());
}

#[test]
fn bundled_mods_are_ticked_with_the_script_mod_and_follow_its_version() {
    let mut s = Sandbox::new();
    let add = |s: &mut Sandbox, n: &str, of: Option<&str>| {
        let dir = s.tmp.path().join(format!("dropped/A v{n}.0"));
        put(&dir.join(OVERRIDE_FILE), settings("A", "A"));
        put(&dir.join("A/A.gd"), n);
        let json = format!(r#"{{"id":"gun","name":"Gun","version":"{n}.0"}}"#);
        put(&dir.join("mods/gun/mod.json"), json);
        make_zip(&dir.join("mods/plain.zip"), "plain", &[]);
        s.add_folder(&dir, of)
    };
    let gun = |s: &Session| {
        let mods = s.scan().unwrap().mods;
        let gun = mods.iter().find(|m| m.manifest.id == "gun").unwrap();
        gun.manifest.version.clone()
    };
    let id = add(&mut s, "1", None);
    assert!(s.session.enabled().is_empty());
    s.turn(&id, true);
    let both = BTreeSet::from(["gun".to_owned(), "plain".to_owned()]);
    assert_eq!(*s.session.enabled(), both);
    s.turn(&id, false);
    assert_eq!(*s.session.enabled(), both);

    add(&mut s, "2", Some(&id));
    assert_eq!(gun(&s.session), "2.0");
    let mut locked = s.session.lock().unwrap();
    assert!(locked.use_script_version(&id, "1.0").unwrap());
    assert!(!locked.use_script_version(&id, "3.0").unwrap());
    drop(locked);
    assert_eq!(gun(&s.session), "1.0");
}

#[test]
fn a_mod_new_in_the_version_taken_up_is_ticked_wherever_the_script_mod_is_on() {
    let mut s = Sandbox::new();
    let add = |s: &mut Sandbox, n: &str, mods: &[&str], of: Option<&str>| {
        let dir = s.tmp.path().join(format!("dropped/A v{n}.0"));
        put(&dir.join(OVERRIDE_FILE), settings("A", "A"));
        put(&dir.join("A/A.gd"), n);
        for id in mods {
            let json = format!(r#"{{"id":"{id}","name":"{id}","version":"{n}.0"}}"#);
            put(&dir.join(format!("mods/{id}/mod.json")), json);
        }
        s.add_folder(&dir, of)
    };
    let change = |s: &mut Sandbox, change: &dyn Fn(&mut crate::profiles::Profiles)| {
        let mut locked = s.session.lock().unwrap();
        change(locked.profiles.as_mut().unwrap());
        locked.save_profiles().unwrap();
    };
    let ticked = |s: &Sandbox, profile: &str| -> Vec<String> {
        let profiles = Sandbox::open(s.tmp.path()).profiles.unwrap();
        profiles.ticks(profile).unwrap().iter().cloned().collect()
    };

    let id = add(&mut s, "1", &["gun"], None);
    s.turn(&id, true);
    change(&mut s, &|p| p.create("Two").unwrap());
    change(&mut s, &|p| p.create("Off").unwrap());
    s.turn(&id, false);
    change(&mut s, &|p| assert!(p.select("Default")));
    change(&mut s, &|p| p.set("gun", false));

    // An update. What the player unticked stays unticked.
    add(&mut s, "2", &["gun", "extra"], Some(&id));
    assert_eq!(ticked(&s, "Default"), ["extra"]);
    assert_eq!(ticked(&s, "Two"), ["extra", "gun"]);
    assert_eq!(ticked(&s, "Off"), ["gun"]);

    // A switch.
    let take = |s: &mut Sandbox, release: &str| {
        let mut locked = s.session.lock().unwrap();
        assert!(locked.use_script_version(&id, release).unwrap());
    };
    take(&mut s, "1.0");
    change(&mut s, &|p| p.set("extra", false));
    take(&mut s, "2.0");
    assert_eq!(ticked(&s, "Default"), ["extra"]);

    // Deleting the version in use takes up the one left.
    take(&mut s, "1.0");
    change(&mut s, &|p| p.set("extra", false));
    let mut locked = s.session.lock().unwrap();
    locked.delete_script_mod(&id, Some("1.0")).unwrap();
    drop(locked);
    assert_eq!(ticked(&s, "Default"), ["extra"]);
    assert_eq!(ticked(&s, "Off"), ["gun"]);
}

#[test]
fn deleting_the_version_in_use_takes_up_the_mods_of_the_one_left() {
    let mut s = Sandbox::new();
    let add = |s: &mut Sandbox, n: &str, of: Option<&str>| {
        let dir = s.tmp.path().join(format!("dropped/A v{n}.0"));
        put(&dir.join(OVERRIDE_FILE), settings("A", "A"));
        put(&dir.join("A/A.gd"), n);
        let json = format!(r#"{{"id":"gun","name":"Gun","version":"{n}.0"}}"#);
        put(&dir.join("mods/gun/mod.json"), json);
        s.add_folder(&dir, of)
    };
    let gun = |s: &Session| {
        let mods = s.scan().unwrap().mods;
        let gun = mods.iter().find(|m| m.manifest.id == "gun").unwrap();
        gun.manifest.version.clone()
    };
    let delete = |s: &mut Sandbox, id: &str, release: &str| {
        let mut locked = s.session.lock().unwrap();
        locked.delete_script_mod(id, Some(release)).unwrap();
    };
    let id = add(&mut s, "1", None);
    add(&mut s, "2", Some(&id));
    add(&mut s, "3", Some(&id));

    // Deleting a version not in use leaves the player's choice of the ordinary mod alone.
    s.session
        .config
        .mod_versions
        .insert("gun".into(), "1.0".into());
    s.session.lock().unwrap().save_config().unwrap();
    delete(&mut s, &id, "2.0");
    assert_eq!(gun(&s.session), "1.0");

    let mut locked = s.session.lock().unwrap();
    assert!(locked.use_script_version(&id, "3.0").unwrap());
    drop(locked);
    delete(&mut s, &id, "3.0");
    assert_eq!(gun(&s.session), "1.0");
    assert_eq!(gun(&Sandbox::open(s.tmp.path())), "1.0");
}

#[test]
fn stopping_anywhere_leaves_a_state_the_next_sync_finishes() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    let clean = s.picture();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.turn(&b, true);
    s.sync();
    let full = s.picture();
    let cfg = s.cfg().unwrap();
    let paths = s.session.paths.clone();

    // On record, but not in the file: before the block went in, or just after it came out.
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    assert!(s.sync().changed);
    assert_eq!(s.picture(), full);
    // The links are gone, and the block is still to come.
    let dep = Deployment::new(s.game(""), &paths.script_journal);
    let names = dep.load_journal().unwrap().entries.into_keys().collect();
    dep.unlink(&names).unwrap();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    s.sync();
    assert_eq!(s.picture(), full);
    // A link that was begun and not finished.
    let mut journal = dep.load_journal().unwrap();
    journal.entries.get_mut("A").unwrap().state = deploy::EntryState::Pending;
    config::save(&paths.script_journal, &journal).unwrap();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    s.sync();
    assert_eq!(s.picture(), full);
    // A merged folder that was not finished.
    put(
        &paths.script_mods.join(".merged/.building/lib/x.gd"),
        "half",
    );
    s.turn(&a, false);
    s.turn(&a, true);
    s.sync();
    assert_eq!(s.read("Lib/one.gd").as_deref(), Some("a"));
    assert_eq!(s.read("Lib/x.gd"), None);
    // The record is lost. The markers still say what is the manager's.
    fs::remove_file(&paths.script_blocks).unwrap();
    put(&s.game(OVERRIDE_FILE), &cfg);
    s.turn(&a, false);
    s.turn(&b, false);
    s.sync();
    assert_eq!(s.picture(), clean);
}

#[test]
fn deleting_all_data_takes_script_mods_out_of_the_game() {
    use crate::agent::Access;
    use crate::removal::{self, Level};
    let key = format!("Software\\NDIVModManagerTest\\live{}", std::process::id());
    for level in [Level::Game, Level::Everything] {
        let mut s = Sandbox::new();
        put(&s.game(OVERRIDE_FILE), PLAYERS);
        let clean = s.picture();
        let (a, b) = two(&mut s);
        s.turn(&a, true);
        s.turn(&b, true);
        let file = overrides(&mut s, "[game]\nspeed=9\n");
        s.sync();
        put(&s.game("Lib/new.txt"), "new");
        assert_eq!(removal::preview(&s.session).unwrap().scripts, 4);
        let done = s
            .session
            .lock()
            .unwrap()
            .delete_all(level, &Access::at(&key));
        assert_eq!(done.unwrap().left, []);
        assert_eq!(s.picture(), clean);
        let library = s.session.paths.script_mods.clone();
        assert_eq!(library.exists(), level == Level::Game);
        assert_eq!(file.exists(), level == Level::Game);
        if level == Level::Game {
            // Or the overrides go in again.
            put(&file, "");
            assert!(!s.sync().changed);
            assert!(library.join(format!("{b}/1/files/lib/new.txt")).exists());
        } else {
            assert!(!s.session.paths.script_blocks.exists());
            assert!(!s.session.paths.script_journal.exists());
        }
    }
}

#[test]
fn an_export_turns_no_script_mod_on() {
    let mut s = Sandbox::new();
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    let zip = s.tmp.path().join("export.zip");
    let source = crate::export::Source::from_session(&s.session).unwrap();
    crate::export::write(&source, &zip, |_, _, _| true).unwrap();
    let mut zip = zip::ZipArchive::new(fs::File::open(zip).unwrap()).unwrap();
    let mut entry = zip.by_name("profiles.json").unwrap();
    let mut json = String::new();
    std::io::Read::read_to_string(&mut entry, &mut json).unwrap();
    assert!(!json.contains("scripts"), "{json}");
}

#[test]
fn a_link_that_can_not_be_made_leaves_its_mod_out() {
    let mut s = Sandbox::new();
    let (a, b) = two(&mut s);
    s.turn(&a, true);
    s.turn(&b, true);
    fs::remove_dir_all(s.session.paths.script_mods.join(format!("{a}/1/files/A"))).unwrap();
    let report = s.sync();
    assert_eq!(report.in_game, [b]);
    assert!(matches!(&report.troubles[..], [Trouble::Link { name, .. }] if name == "A"));
    assert!(!s.cfg().unwrap().contains("res://A/A.gd"));
}

#[test]
fn a_script_mod_that_is_gone_from_the_library_is_named() {
    let mut s = Sandbox::new();
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    s.sync();
    fs::remove_dir_all(s.session.paths.script_mods.join(&a)).unwrap();
    let report = s.sync();
    assert_eq!(report.troubles, [Trouble::Gone { id: a }]);
    assert!(s.cfg().is_none() && !link::junction_exists(&s.game("A")));
}

#[test]
fn the_players_own_scripts_are_switched_beside_the_block() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    s.sync();
    let on = s.cfg().unwrap();
    let switch = |s: &mut Sandbox, on: bool| {
        let (seen, found) = s.session.scripts().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.on, !on);
        let locked = s.session.lock().unwrap();
        locked.switch_script(&seen, "Own", on).unwrap();
    };
    switch(&mut s, false);
    assert!(s.cfg().unwrap().contains(";ndivmm-off Own="));
    assert!(s.cfg().unwrap().contains("res://A/A.gd"));
    assert!(!s.sync().changed);
    switch(&mut s, true);
    assert_eq!(s.cfg().unwrap(), on);
    s.turn(&a, false);
    s.sync();
    assert_eq!(s.cfg().as_deref(), Some(PLAYERS));
}

#[test]
fn the_players_own_loader_line_comes_back_when_the_mod_is_off() {
    for players in [PLAYERS, "[autoload]\nMods=\"res://own/mods.gd\"\n"] {
        let mut s = Sandbox::new();
        put(&s.game(OVERRIDE_FILE), players);
        let id = s.add(
            "Tree v1",
            &[
                (OVERRIDE_FILE, &settings("Mods", "Tree")),
                ("Tree/Mods.gd", "x"),
            ],
            None,
        );
        s.turn(&id, true);
        s.sync();
        let cfg = rewritten(&s.cfg().unwrap());
        // A loader line of the player's own stays the one in use.
        assert_eq!(
            cfg.contains("Mods=\"*res://Tree/Mods.gd\""),
            players == PLAYERS,
            "{cfg}"
        );
        put(&s.game(OVERRIDE_FILE), &cfg);
        s.turn(&id, false);
        s.sync();
        let says = |cfg: &str| -> Vec<String> {
            let lines = cfg.lines().filter(|line| !line.is_empty());
            lines.map(str::to_owned).collect()
        };
        assert_eq!(says(&s.cfg().unwrap()), says(&rewritten(players)));
    }
}

/// The value the game ends up with.
fn speed(s: &Sandbox) -> Option<String> {
    let cfg = rewritten(&s.cfg()?);
    let lines: Vec<&str> = cfg.lines().filter(|l| l.starts_with("speed=")).collect();
    assert!(lines.len() <= 1, "{cfg}");
    lines.first().map(|l| l["speed=".len()..].to_owned())
}

/// Writes the file of manual overrides, as the player would after **Edit my overrides**.
fn overrides(s: &mut Sandbox, text: &str) -> PathBuf {
    let path = s.session.lock().unwrap().make_overrides_file().unwrap();
    put(&path, text);
    path
}

#[test]
fn manual_overrides_win_over_all_and_what_was_below_them_comes_back() {
    let mut s = Sandbox::new();
    put(&s.game(OVERRIDE_FILE), PLAYERS);
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    let file = overrides(&mut s, "\u{feff}; mine\n[game]\nspeed=9\nextra=1\n");
    let report = s.sync();
    assert!(report.troubles.is_empty(), "{report:?}");
    let manual = Overridden {
        by: Winner::Manual,
        ..by_hand(&a)
    };
    assert_eq!(report.overridden, std::slice::from_ref(&manual));
    assert!(s.cfg().unwrap().starts_with(PLAYERS));
    assert_eq!(speed(&s).as_deref(), Some("9"));
    assert!(!s.sync().changed);

    // The game writes the file without comments, twice over.
    for _ in 0..2 {
        put(&s.game(OVERRIDE_FILE), rewritten(&s.cfg().unwrap()));
        assert_eq!(s.sync().overridden, std::slice::from_ref(&manual));
        let cfg = s.cfg().unwrap();
        assert_eq!(speed(&s).as_deref(), Some("9"));
        assert_eq!(cfg.matches("extra=").count(), 1, "{cfg}");
        assert_eq!(cfg.matches("res://A/A.gd").count(), 1, "{cfg}");
        assert_eq!(cfg.matches("speed=1").count(), 1, "{cfg}");
    }

    put(&file, "; nothing\n");
    assert_eq!(s.sync().overridden, [by_hand(&a)]);
    assert_eq!(speed(&s).as_deref(), Some("1"));
    let cfg = s.cfg().unwrap();
    assert!(!cfg.contains("extra="), "{cfg}");
    put(&s.game(OVERRIDE_FILE), cfg.replace("speed=1", ""));
    assert_eq!(s.sync().overridden, []);
    assert_eq!(speed(&s).as_deref(), Some("2"), "the mod's");
}

#[test]
fn manual_overrides_need_no_mod_and_no_file_of_the_players() {
    let mut s = Sandbox::new();
    let file = overrides(&mut s, "[game]\nspeed=9\n");
    assert!(s.sync().changed);
    assert_eq!(speed(&s).as_deref(), Some("9"));
    put(&file, "");
    s.sync();
    assert_eq!(s.cfg(), None);

    put(&s.game(OVERRIDE_FILE), PLAYERS);
    put(&file, "[game]\nspeed=9\n");
    s.sync();
    assert_eq!(speed(&s).as_deref(), Some("9"));
    fs::remove_file(&file).unwrap();
    s.sync();
    assert_eq!(s.cfg().as_deref(), Some(PLAYERS));
}

#[test]
fn an_overrides_file_that_can_not_be_used_is_named_and_the_mods_still_go_in() {
    let mut s = Sandbox::new();
    let (a, _) = two(&mut s);
    s.turn(&a, true);
    let file = overrides(&mut s, "[game]\nspeed=9\n");
    s.sync();
    assert_eq!(speed(&s).as_deref(), Some("9"));

    put(&file, "[game]\nspeed=9\nfast=Vector2(1, 2)\n");
    let report = s.sync();
    assert_eq!(
        report.troubles,
        [Trouble::Manual(Refusal::NotPlain { line: 3 })]
    );
    assert!(report.troubles[0].to_string().contains("line 3"));
    assert_eq!(speed(&s).as_deref(), Some("2"));

    put(
        &file,
        "[application]\nconfig/project_settings_override=\"res://b.cfg\"\n",
    );
    assert_eq!(s.sync().troubles, [Trouble::Manual(Refusal::SecondFile)]);

    put(&file, vec![b'\n'; (1 << 20) + 1]);
    assert!(matches!(&s.sync().troubles[..], [Trouble::ManualUnread(_)]));

    put(&file, "[ndiv]\nx=1\n[game]\nspeed=9\n");
    assert_eq!(
        s.sync().troubles,
        [Trouble::ManualLeftOut(vec!["ndiv/x".into()])]
    );
    let cfg = s.cfg().unwrap();
    assert!(!cfg.contains("ndiv]"), "{cfg}");
    assert_eq!(speed(&s).as_deref(), Some("9"));

    let odd = "[input]\nfire={\n}\n";
    put(&s.game(OVERRIDE_FILE), odd);
    put(&file, "[game]\nspeed=9\n");
    assert_eq!(
        s.sync().troubles,
        [
            Trouble::Override(Refusal::NotPlain { line: 2 }),
            Trouble::ManualKeptOut
        ]
    );
    assert_eq!(s.cfg().as_deref(), Some(odd));
}

#[test]
fn the_overrides_file_is_made_once_for_each_game_folder_and_sets_nothing() {
    let mut s = Sandbox::new();
    let made = s.session.lock().unwrap().make_overrides_file().unwrap();
    let text = fs::read_to_string(&made).unwrap();
    assert!(text.contains(&s.game("").parent().unwrap().display().to_string()));
    assert_eq!(read_manual(&made).unwrap(), ModSettings::default());
    assert!(!s.sync().changed);
    assert_eq!(s.cfg(), None);

    put(&made, "[game]\nspeed=9\n");
    let again = s.session.lock().unwrap().make_overrides_file().unwrap();
    assert_eq!(fs::read_to_string(&again).unwrap(), "[game]\nspeed=9\n");

    let other = s.tmp.path().join("other/game");
    put(&other.join(game::EXE_NAME), "");
    s.session.config.game_dir = Some(other);
    s.session.lock().unwrap().save_config().unwrap();
    let other = s.session.lock().unwrap().make_overrides_file().unwrap();
    assert_ne!(other, made);
}

/// Runs a real game with real packages: `NDIVMM_SCRIPT_GAME` is a game folder to link from, on
/// the drive of `NDIVMM_SCRIPT_WORK`, a folder to work in. `NDIVMM_SCRIPT_MODS` lists the
/// packages, split by `;`. Each run's log stays in the work folder.
#[test]
#[ignore = "needs the game and real packages"]
fn real_packages_run_in_the_real_game() {
    let var = |name: &str| std::env::var(name).unwrap();
    let work = PathBuf::from(var("NDIVMM_SCRIPT_WORK"));
    let from = PathBuf::from(var("NDIVMM_SCRIPT_GAME"));
    let game = work.join("game");
    fs::create_dir_all(game.join("mods")).unwrap();
    for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
        let ends = |e: &str| entry.path().extension().is_some_and(|x| x == e);
        if ends("exe") || ends("pck") || ends("dll") {
            fs::hard_link(entry.path(), game.join(entry.file_name())).unwrap();
        }
    }
    put(&game.join(OVERRIDE_FILE), "; mine\r\n[mine]\r\nkept=1\r\n");
    fs::create_dir(work.join("app")).unwrap();
    let config = Config {
        game_dir: Some(game.clone()),
        ..Config::default()
    };
    config::save(&work.join("app/config.json"), &config).unwrap();
    let mut session = Sandbox::open(&work);

    let mut ids = Vec::new();
    for path in var("NDIVMM_SCRIPT_MODS").split(';') {
        let library = session.script_library();
        let package = script_mod::inspect(Path::new(path)).unwrap();
        let mods = session.script_mods().unwrap().mods;
        let of = script_mod::updated_by(&mods, package.contents().unwrap())
            .map(|m| m.installed.id.clone());
        let staged = package.stage(&library, crate::import::free_space, |_, _| true);
        let staged = staged.unwrap().unwrap();
        let mut locked = session.lock().unwrap();
        let added = locked
            .add_script_mod(&staged, of.as_deref(), TODAY)
            .unwrap();
        println!(
            "added {} (update of {of:?}), {} mods",
            added.added.id,
            added.bundled.len()
        );
        if of.is_none() {
            ids.push(added.added.id);
        }
    }
    let play = |name: &str, ticked: &BTreeSet<String>| {
        let data = work.join(format!("appdata-{name}"));
        let settings = data.join("Godot/app_userdata/NDIV/settings.cfg");
        let ticked = serde_json::to_string(ticked).unwrap();
        put(&settings, format!("[mods]\n\nenabled={ticked}\n"));
        let log = fs::File::create(work.join(format!("{name}.log"))).unwrap();
        let ended = std::process::Command::new(game.join(game::EXE_NAME))
            .args([
                "--headless",
                "--render-thread",
                "safe",
                "--quit-after",
                "300",
            ])
            .current_dir(&game)
            .env("APPDATA", &data)
            .env("LOCALAPPDATA", &data)
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .status();
        println!("{name}: {}", ended.unwrap());
    };
    let sync = |session: &mut Session| {
        let locked = session.lock().unwrap();
        let mods = locked.scan().unwrap().mods;
        locked.sync(&mods).unwrap();
        let started = std::time::Instant::now();
        let report = locked.sync_scripts().unwrap();
        println!("synced in {:?}: {report:?}", started.elapsed());
        assert!(report.troubles.is_empty());
        report
    };
    for id in &ids {
        session.lock().unwrap().set_script_mod(id, true).unwrap();
    }
    let ticked = session.enabled().clone();
    for id in &ids {
        session.lock().unwrap().set_script_mod(id, false).unwrap();
    }
    let files = |dir: &Path| {
        let mut files = Vec::new();
        store::walk(dir, "", &mut files).unwrap();
        files.sort();
        files
    };
    sync(&mut session);
    play("off", &ticked);
    let before = (files(&game), fs::read(game.join(OVERRIDE_FILE)).unwrap());
    for id in &ids {
        session.lock().unwrap().set_script_mod(id, true).unwrap();
    }
    assert_eq!(sync(&mut session).in_game, ids);
    println!("{}", fs::read_to_string(game.join(OVERRIDE_FILE)).unwrap());
    play("on", &ticked);
    assert!(!sync(&mut session).changed);
    for id in &ids {
        session.lock().unwrap().set_script_mod(id, false).unwrap();
    }
    sync(&mut session);
    play("off-again", &ticked);
    let after = (files(&game), fs::read(game.join(OVERRIDE_FILE)).unwrap());
    assert_eq!(before, after);
}
