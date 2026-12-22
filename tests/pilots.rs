use std::fs;
use std::path::{Path, PathBuf};

use ndiv_mod_manager::Error;
use ndiv_mod_manager::pilots::{MAX_RECORD_BYTES, PilotState, Pilots};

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

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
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
    write(&incoming, "c");
    assert_eq!(f.pilots.add(&incoming).unwrap(), "c");
    assert_eq!(read(&f.library("c.glb")), "c");
    assert!(f.pilots.add(&incoming).is_err());
    let vrm = f.tmp.path().join("downloads/d.vrm");
    write(&vrm, "d");
    assert!(f.pilots.add(&vrm).is_err());
    assert!(f.pilots.add(&f.tmp.path().join("x.zip")).is_err());
}

#[test]
fn a_truncated_or_oversized_record_is_an_error() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(&f.library("a/pilot.json"), "{\"background\": \"cut");
    let pilot = f.pilots.list().unwrap().remove(0);
    assert!(matches!(pilot.background(), Err(Error::Json { .. })));

    let big = "x".repeat(MAX_RECORD_BYTES as usize + 1);
    write(&f.library("a/pilot.json"), &big);
    let pilot = f.pilots.list().unwrap().remove(0);
    assert!(matches!(
        pilot.background(),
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
    f.pilots.set_background("a", "line one\n\"two\"").unwrap();
    assert_eq!(
        read(&f.library("a/pilot.json")),
        "{\n\t\"name\": \"A\",\n\t\"picture\": \"face.png\",\n\t\"height\": 1.0,\n\t\"background\": \"line one\\n\\\"two\\\"\"\n}"
    );
    assert_eq!(
        f.pilots.list().unwrap()[0].background().unwrap(),
        "line one\n\"two\""
    );
}

#[test]
fn saving_a_background_wraps_a_loose_model() {
    let f = Fixture::new();
    write(&f.library("Shiroko.glb"), "model");
    assert_eq!(f.pilots.list().unwrap()[0].background().unwrap(), "");
    f.pilots.set_background("Shiroko", "hello").unwrap();
    assert_eq!(read(&f.library("Shiroko/Shiroko.glb")), "model");
    assert!(read(&f.library("Shiroko/pilot.json")).contains("\"SHIROKO\""));
    let pilot = f.pilots.list().unwrap().remove(0);
    assert_eq!(pilot.state, PilotState::Off);
    assert_eq!(pilot.background().unwrap(), "hello");
    assert_eq!(pilot.model().unwrap(), f.library("Shiroko/Shiroko.glb"));
}

#[test]
fn a_broken_record_is_left_alone() {
    let f = Fixture::new();
    write(&f.library("a/a.glb"), "a");
    write(&f.library("a/pilot.json"), "not json");
    assert!(f.pilots.list().unwrap()[0].background().is_err());
    assert!(f.pilots.set_background("a", "new").is_err());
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
