use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use ndiv_mod_manager::Error;
use ndiv_mod_manager::config;
use ndiv_mod_manager::deploy::{EntryState, Journal, JournalEntry};
use ndiv_mod_manager::link::{self, LinkKind};
use ndiv_mod_manager::pilot_style::Edits;
use ndiv_mod_manager::pilots::{MAX_RECORD_BYTES, Pilot, PilotState, Pilots};
use serde_json::{Value, json};

struct Fixture {
    tmp: tempfile::TempDir,
    pilots: Pilots,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("library")).unwrap();
        fs::create_dir_all(root.join("game")).unwrap();
        let pilots = Pilots::new(
            root.join("library"),
            &root.join("game"),
            root.join("deployed_pilots.json"),
        );
        Self { tmp, pilots }
    }

    fn library(&self, rel: &str) -> PathBuf {
        self.tmp.path().join("library").join(rel)
    }

    fn game(&self, rel: &str) -> PathBuf {
        self.tmp.path().join("game/custom_pilots").join(rel)
    }

    fn states(&self) -> Vec<(String, String, PilotState)> {
        self.pilots
            .list()
            .unwrap()
            .into_iter()
            .map(|p| (p.name, p.format, p.state))
            .collect()
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// The smallest `.glb` there is: a header and a JSON chunk.
fn glb() -> Vec<u8> {
    let json = br#"{"asset":{"version":"2.0"}} "#;
    let mut file = b"glTF".to_vec();
    file.extend(2u32.to_le_bytes());
    file.extend((20 + json.len() as u32).to_le_bytes());
    file.extend((json.len() as u32).to_le_bytes());
    file.extend(b"JSON");
    file.extend(json);
    file
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn background(text: &str) -> Edits {
    Edits::from([("background", Some(text.into()))])
}

fn saved_background(pilot: &Pilot) -> String {
    let record = pilot.record().unwrap();
    record
        .get("background")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn row(name: &str, format: &str, state: PilotState) -> (String, String, PilotState) {
    (name.into(), format.into(), state)
}

#[test]
fn a_loose_model_is_switched_on_and_off_without_losing_it() {
    let f = Fixture::new();
    write(&f.library("Shiroko.glb"), "model");
    write(&f.library("hoshino.glb"), "other");
    write(&f.library("notes.txt"), "not a pilot");
    assert_eq!(
        f.states(),
        [
            row("hoshino", "GLB", PilotState::Off),
            row("Shiroko", "GLB", PilotState::Off),
        ]
    );

    f.pilots.set("Shiroko", true).unwrap();
    assert_eq!(f.pilots.list().unwrap()[1].path, f.library("Shiroko"));
    assert_eq!(read(&f.game("Shiroko/Shiroko.glb")), "model");
    assert!(read(&f.game("Shiroko/pilot.json")).contains("\"SHIROKO\""));
    assert_eq!(f.states()[1], row("Shiroko", "GLB", PilotState::Linked));
    assert!(!f.game("hoshino").exists());

    // What the game writes into the pilot stays in the library.
    write(&f.game("Shiroko/pilot.json"), "edited by the game");
    f.pilots.set("Shiroko", false).unwrap();
    assert!(!f.game("Shiroko").exists());
    assert_eq!(read(&f.library("Shiroko/pilot.json")), "edited by the game");
    assert_eq!(read(&f.library("Shiroko/Shiroko.glb")), "model");
    assert_eq!(f.states()[1], row("Shiroko", "GLB", PilotState::Off));
}

/// The periodic check lists pilots on its own thread while the player switches them.
#[test]
fn a_pilot_can_be_switched_while_another_thread_lists() {
    let f = Fixture::new();
    write(&f.library("Aiko.glb"), "model");
    f.pilots.set("Aiko", true).unwrap();
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                let _ = f.pilots.list();
            }
        });
        let switched = (0..400).try_for_each(|i| f.pilots.set("Aiko", i % 2 == 1));
        done.store(true, Ordering::Relaxed);
        switched.unwrap();
    });
    assert_eq!(f.states(), [row("Aiko", "GLB", PilotState::Linked)]);
}

#[test]
fn switching_one_pilot_leaves_the_others_on() {
    let f = Fixture::new();
    write(&f.library("a.glb"), "a");
    write(&f.library("b.glb"), "b");
    f.pilots.set("a", true).unwrap();
    f.pilots.set("b", true).unwrap();
    f.pilots.set("a", false).unwrap();
    assert_eq!(
        f.states(),
        [
            row("a", "GLB", PilotState::Off),
            row("b", "GLB", PilotState::Linked),
        ]
    );
}

#[test]
fn a_newer_loose_build_replaces_the_model_and_keeps_the_record() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "old");
    write(&f.library("a/pilot.json"), "my settings");
    write(&f.library("a.glb"), "new");
    f.pilots.set("a", true).unwrap();
    assert_eq!(read(&f.game("a/a.glb")), "new");
    assert_eq!(read(&f.game("a/pilot.json")), "my settings");
}

#[test]
fn a_pilot_added_in_game_is_moved_to_the_library_when_switched_off() {
    let f = Fixture::new();
    write(&f.game("shiroko/shiroko.glb"), "model");
    write(&f.game("shiroko/pilot.json"), "record");
    write(&f.library("shiroko.glb"), "model");
    assert_eq!(f.states(), [row("shiroko", "GLB", PilotState::InGame)]);

    f.pilots.set("shiroko", false).unwrap();
    assert!(!f.game("shiroko").exists());
    assert_eq!(read(&f.library("shiroko/pilot.json")), "record");
    assert_eq!(f.states(), [row("shiroko", "GLB", PilotState::Off)]);

    f.pilots.set("shiroko", true).unwrap();
    assert_eq!(f.states(), [row("shiroko", "GLB", PilotState::Linked)]);
    assert_eq!(read(&f.game("shiroko/pilot.json")), "record");
}

#[test]
fn nothing_is_overwritten_when_both_sides_have_a_folder() {
    let f = Fixture::new();
    write(&f.game("a/a.glb"), "game");
    write(&f.library("a/a.glb"), "library");
    assert!(f.pilots.set("a", false).is_err());
    assert!(f.pilots.set("a", true).is_err());
    assert_eq!(read(&f.game("a/a.glb")), "game");
    assert_eq!(read(&f.library("a/a.glb")), "library");
}

#[test]
fn added_models_are_copied_and_never_clobber() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/c.glb");
    fs::create_dir_all(incoming.parent().unwrap()).unwrap();
    fs::write(&incoming, glb()).unwrap();
    assert_eq!(f.pilots.add(&incoming).unwrap(), "c");
    assert_eq!(fs::read(f.library("c.glb")).unwrap(), glb());
    assert!(f.pilots.add(&incoming).is_err());
    let vrm = f.tmp.path().join("downloads/d.vrm");
    write(&vrm, "d");
    assert!(f.pilots.add(&vrm).is_err());
    assert!(f.pilots.add(&f.tmp.path().join("x.zip")).is_err());
}

#[test]
fn a_file_that_is_not_a_model_is_refused_and_not_copied() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/Alva.glb");
    write(&incoming, "just some text, long enough to fill a header");
    let why = f.pilots.add(&incoming).unwrap_err().to_string();
    assert!(why.contains("Alva.glb"), "{why}");
    assert!(why.contains("not a binary glTF file"), "{why}");
    assert!(!f.library("Alva.glb").exists());

    let whole = glb();
    for length in [8, 16, whole.len() - 1] {
        fs::write(&incoming, &whole[..length]).unwrap();
        assert!(f.pilots.add(&incoming).is_err(), "cut to {length} bytes");
        assert!(!f.library("Alva.glb").exists(), "cut to {length} bytes");
    }
}

#[test]
fn a_truncated_or_oversized_record_is_an_error() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(&f.library("a/pilot.json"), "{\"background\": \"cut");
    let pilot = f.pilots.list().unwrap().remove(0);
    assert!(matches!(pilot.record(), Err(Error::Json { .. })));

    let big = "x".repeat(MAX_RECORD_BYTES as usize + 1);
    write(&f.library("a/pilot.json"), &big);
    let pilot = f.pilots.list().unwrap().remove(0);
    assert!(matches!(
        pilot.record(),
        Err(Error::TooLarge { max_bytes, .. }) if max_bytes == MAX_RECORD_BYTES
    ));
}

#[test]
fn saving_a_background_changes_nothing_else() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(
        &f.library("a/pilot.json"),
        "{\n\t\"name\": \"A\",\n\t\"picture\": \"face.png\",\n\t\"height\": 1.0,\n\t\"background\": \"old\"\n}",
    );
    f.pilots.set("a", true).unwrap();
    f.pilots
        .save("a", &background("line one\n\"two\""))
        .unwrap();
    assert_eq!(
        read(&f.library("a/pilot.json")),
        "{\n\t\"name\": \"A\",\n\t\"picture\": \"face.png\",\n\t\"height\": 1.0,\n\t\"background\": \"line one\\n\\\"two\\\"\"\n}"
    );
    assert_eq!(
        saved_background(&f.pilots.list().unwrap()[0]),
        "line one\n\"two\""
    );
}

#[test]
fn saving_a_background_wraps_a_loose_model() {
    let f = Fixture::new();
    write(&f.library("Shiroko.glb"), "model");
    assert!(f.pilots.list().unwrap()[0].record().unwrap().is_empty());
    f.pilots.save("Shiroko", &background("hello")).unwrap();
    assert_eq!(read(&f.library("Shiroko/Shiroko.glb")), "model");
    assert!(read(&f.library("Shiroko/pilot.json")).contains("\"SHIROKO\""));
    let pilot = f.pilots.list().unwrap().remove(0);
    assert_eq!(pilot.state, PilotState::Off);
    assert_eq!(saved_background(&pilot), "hello");
    assert_eq!(pilot.model().unwrap(), f.library("Shiroko/Shiroko.glb"));
}

#[test]
fn saving_writes_the_background_and_the_ai_values_together() {
    let f = Fixture::new();
    write(&f.library("a.glb"), "a");
    let edits = Edits::from([
        ("background", Some(json!("calm"))),
        ("skill.react", Some(json!(0.5))),
        ("melee.tempo", Some(json!([0.6, 1.2]))),
        ("style.range", Some(json!("close"))),
    ]);
    f.pilots.save("a", &edits).unwrap();
    let record: Value = serde_json::from_str(&read(&f.library("a/pilot.json"))).unwrap();
    assert_eq!(
        record,
        json!({
            "name": "A",
            "height": 1.0,
            "unlit": false,
            "background": "calm",
            "skill": {"react": 0.5},
            "melee": {"tempo": [0.6, 1.2]},
            "style": {"range": "close"},
        })
    );
}

#[test]
fn saving_keeps_unknown_keys_and_drops_an_emptied_group() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(
        &f.library("a/pilot.json"),
        r#"{"mine":[1],"skill":{"react":0.5},"melee":{"parry":0.8,"later":2},"style":{"later":"x"}}"#,
    );
    let edits = Edits::from([
        ("skill.react", None),
        ("melee.parry", None),
        ("style.blade", Some(json!(0.9))),
    ]);
    f.pilots.save("a", &edits).unwrap();
    let record: Value = serde_json::from_str(&read(&f.library("a/pilot.json"))).unwrap();
    assert_eq!(
        record,
        json!({"mine": [1], "melee": {"later": 2}, "style": {"later": "x", "blade": 0.9}})
    );
}

#[test]
fn a_broken_record_is_left_alone() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(&f.library("a/pilot.json"), "not json");
    assert!(f.pilots.list().unwrap()[0].record().is_err());
    assert!(f.pilots.save("a", &background("new")).is_err());
    assert_eq!(read(&f.library("a/pilot.json")), "not json");
}

#[test]
fn delete_removes_every_copy_and_nothing_else() {
    let f = Fixture::new();
    write(&f.library("Shiroko/Shiroko.glb"), "old build");
    write(&f.library("Shiroko.glb"), "new build");
    write(&f.library("Hoshino.glb"), "other");

    assert_eq!(
        f.pilots.files("shiroko").unwrap(),
        [f.library("Shiroko"), f.library("Shiroko.glb")]
    );
    f.pilots.delete("shiroko").unwrap();
    assert_eq!(f.states(), [row("Hoshino", "GLB", PilotState::Off)]);
    f.pilots.delete("Hoshino").unwrap();
    assert!(f.states().is_empty());
    assert!(f.library("").is_dir());
}

#[test]
fn delete_takes_a_linked_pilot_out_of_the_game_and_keeps_the_others() {
    let f = Fixture::new();
    write(&f.library("Shiroko.glb"), "model");
    write(&f.library("Hoshino.glb"), "other");
    f.pilots.set("Shiroko", true).unwrap();
    f.pilots.set("Hoshino", true).unwrap();

    f.pilots.delete("Shiroko").unwrap();
    assert!(!f.game("Shiroko").exists());
    assert!(!f.library("Shiroko").exists());
    assert_eq!(f.states(), [row("Hoshino", "GLB", PilotState::Linked)]);
    assert_eq!(read(&f.game("Hoshino/Hoshino.glb")), "other");
}

#[test]
fn delete_removes_a_pilot_the_game_added() {
    let f = Fixture::new();
    write(&f.game("Mine/mine.glb"), "model");
    write(&f.library("mine.glb"), "older");

    assert_eq!(f.pilots.files("Mine").unwrap().len(), 2);
    f.pilots.delete("Mine").unwrap();
    assert!(f.states().is_empty());
    assert!(!f.game("Mine").exists());
}

#[test]
fn a_portrait_is_looked_up_in_a_pilot_folder_only() {
    let f = Fixture::new();
    write(&f.library("Shiroko/Shiroko.glb"), "model");
    write(&f.library("Shiroko/portrait.png"), "image");
    write(&f.library("Aru.glb"), "loose");
    write(&f.library("Aru/portrait.png"), "image");
    write(&f.game("Mine/mine.glb"), "model");

    let pilots = f.pilots.list().unwrap();
    let by_name = |name: &str| pilots.iter().find(|p| p.name == name).unwrap();
    assert_eq!(
        by_name("Shiroko").portrait_path(),
        Some(f.library("Shiroko/portrait.png"))
    );
    assert_eq!(
        by_name("Mine").portrait_path(),
        Some(f.game("Mine/portrait.png"))
    );
    assert_eq!(by_name("Aru").portrait_path(), None);

    f.pilots.set("Aru", true).unwrap();
    let pilots = f.pilots.list().unwrap();
    let aru = pilots.iter().find(|p| p.name == "Aru").unwrap();
    assert_eq!(aru.portrait_path(), Some(f.library("Aru/portrait.png")));
}

#[test]
fn a_link_the_manager_did_not_make_stops_the_delete() {
    let f = Fixture::new();
    let theirs = f.tmp.path().join("theirs");
    write(&theirs.join("m.glb"), "model");
    write(&f.library("Theirs.glb"), "library copy");
    fs::create_dir_all(f.game("")).unwrap();
    junction::create(&theirs, f.game("Theirs")).unwrap();

    assert!(f.pilots.delete("Theirs").is_err());
    assert!(f.game("Theirs/m.glb").is_file());
    assert!(f.library("Theirs.glb").is_file());
}

#[cfg(unix)]
fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(src, dst)
}

#[cfg(windows)]
fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(src, dst)
}

#[test]
fn names_and_stems_that_escape_the_library_are_refused() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside");
    write(&outside.join("m.glb"), "outside model");
    write(&outside.join("pilot.json"), "outside record");
    let escaped_record = f.tmp.path().join("pilot.json");

    for name in ["../outside", "sub/outside", "C:\\outside"] {
        assert!(f.pilots.set(name, true).is_err(), "{name}");
        assert!(f.pilots.set(name, false).is_err(), "{name}");
        assert!(f.pilots.delete(name).is_err(), "{name}");
        assert!(f.pilots.save(name, &background("x")).is_err(), "{name}");
        assert!(f.pilots.files(name).is_err(), "{name}");
    }
    assert_eq!(read(&outside.join("m.glb")), "outside model");
    assert_eq!(read(&outside.join("pilot.json")), "outside record");

    let incoming = f.tmp.path().join("downloads/...glb");
    write(&incoming, "model");
    assert!(f.pilots.add(&incoming).is_err());
    assert!(!f.library("...glb").exists());
    write(&f.library("...glb"), "model");
    assert!(f.pilots.set("..", true).is_err());
    assert!(!escaped_record.exists());
    assert!(!f.game("../pilot.json").exists());
    assert!(f.pilots.list().unwrap().is_empty());
}

#[test]
fn a_journal_source_outside_the_library_is_not_trusted() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside");
    write(&outside.join("m.glb"), "outside model");
    write(
        &outside.join("pilot.json"),
        r#"{"name":"OUT","background":"keep"}"#,
    );
    fs::create_dir_all(f.game("")).unwrap();
    junction::create(&outside, f.game("Shiroko")).unwrap();
    let mut journal = Journal::default();
    journal.entries.insert(
        "Shiroko".into(),
        JournalEntry {
            kind: LinkKind::Junction,
            src: outside.clone(),
            state: EntryState::Done,
            identity: Some(link::identity(LinkKind::Junction, &outside).unwrap()),
        },
    );
    config::save(&f.tmp.path().join("deployed_pilots.json"), &journal).unwrap();

    assert!(f.pilots.list().unwrap().is_empty());
    assert!(f.pilots.files("Shiroko").is_err());
    assert!(f.pilots.delete("Shiroko").is_err());
    assert!(f.pilots.save("Shiroko", &background("new")).is_err());
    assert_eq!(read(&outside.join("m.glb")), "outside model");
    assert_eq!(
        read(&outside.join("pilot.json")),
        r#"{"name":"OUT","background":"keep"}"#
    );
    assert!(f.game("Shiroko/m.glb").is_file());
}

#[test]
fn a_linked_pilot_record_or_folder_is_refused() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside");
    write(&outside.join("pilot.json"), "outside record");
    write(&f.library("a/a.glb"), "model");
    let record = f.library("a/pilot.json");
    symlink_file(&outside.join("pilot.json"), &record).unwrap();
    assert!(f.pilots.save("a", &background("new")).is_err());
    assert!(f.pilots.set("a", true).is_err());
    assert_eq!(read(&outside.join("pilot.json")), "outside record");
    assert!(!f.game("a").exists());

    let dangling_target = f.tmp.path().join("created.json");
    fs::remove_file(&record).unwrap();
    symlink_file(&dangling_target, &record).unwrap();
    assert!(f.pilots.save("a", &background("new")).is_err());
    assert!(!dangling_target.exists());
    assert_eq!(read(&outside.join("pilot.json")), "outside record");
}

#[test]
fn a_junction_folder_in_the_game_gets_no_background_write() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside");
    write(&outside.join("mine.glb"), "model");
    write(&outside.join("pilot.json"), "outside record");
    fs::create_dir_all(f.game("")).unwrap();
    junction::create(&outside, f.game("Mine")).unwrap();

    assert!(f.pilots.list().unwrap().is_empty());
    assert!(f.pilots.save("Mine", &background("new")).is_err());
    assert!(f.pilots.set("Mine", false).is_err());
    assert_eq!(read(&outside.join("pilot.json")), "outside record");
    assert_eq!(read(&outside.join("mine.glb")), "model");
}

#[test]
fn a_junction_folder_in_the_library_is_ignored_and_not_written_through() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside");
    write(&outside.join("a.glb"), "outside model");
    write(&outside.join("pilot.json"), "outside record");
    junction::create(&outside, f.library("a")).unwrap();

    assert!(f.pilots.list().unwrap().is_empty());
    assert!(f.pilots.save("a", &background("new")).is_err());
    assert!(f.pilots.set("a", true).is_err());
    assert_eq!(read(&outside.join("pilot.json")), "outside record");
    assert_eq!(read(&outside.join("a.glb")), "outside model");
}

#[test]
fn a_journal_name_that_escapes_is_dropped_and_outside_stays() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("victim");
    write(&outside.join("keep.txt"), "keep");
    write(&f.library("a.glb"), "model");
    let id = link::identity(LinkKind::Junction, &outside).unwrap();
    let mut journal = Journal::default();
    for name in ["../victim", "..\\victim"] {
        journal.entries.insert(
            name.into(),
            JournalEntry {
                kind: LinkKind::Junction,
                src: outside.clone(),
                state: EntryState::Pending,
                identity: Some(id.clone()),
            },
        );
    }
    config::save(&f.tmp.path().join("deployed_pilots.json"), &journal).unwrap();
    f.pilots.set("a", true).unwrap();
    assert_eq!(read(&outside.join("keep.txt")), "keep");
    let loaded = f.pilots.deployment().load_journal().unwrap();
    assert_eq!(loaded.entries.keys().collect::<Vec<_>>(), ["a"]);
    assert_eq!(f.states(), [row("a", "GLB", PilotState::Linked)]);
}
