use std::fs;
use std::path::{Path, PathBuf};

use ndiv_mod_manager::localizations::{LocalizationState, Localizations};

use LocalizationState::{InGame, Linked, Off};

struct Fixture {
    tmp: tempfile::TempDir,
    loc: Localizations,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let loc = Localizations::new(
            tmp.path().join("library"),
            &tmp.path().join("game"),
            tmp.path().join("journal.json"),
        );
        Self { tmp, loc }
    }

    fn library(&self, name: &str) -> PathBuf {
        self.tmp.path().join("library").join(name)
    }

    fn game(&self, name: &str) -> PathBuf {
        self.tmp.path().join("game/user-dropbox").join(name)
    }

    fn states(&self) -> Vec<(String, LocalizationState)> {
        let list = self.loc.list().unwrap();
        list.into_iter().map(|l| (l.name, l.state)).collect()
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn row(name: &str, state: LocalizationState) -> (String, LocalizationState) {
    (name.to_owned(), state)
}

#[test]
fn switching_on_and_off_leaves_the_library_and_the_music_alone() {
    let f = Fixture::new();
    write(
        &f.library("ja.po"),
        "msgid \"\"\nmsgstr \"\"\n\"Language: ja\\n\"\n",
    );
    write(&f.game("song.ogg"), "music");
    assert_eq!(f.states(), [row("ja.po", Off)]);
    assert_eq!(f.loc.list().unwrap()[0].language, "ja");

    f.loc.set("ja.po", true).unwrap();
    assert_eq!(f.states(), [row("ja.po", Linked)]);
    assert_eq!(read(&f.game("ja.po")), read(&f.library("ja.po")));

    f.loc.set("ja.po", false).unwrap();
    assert_eq!(f.states(), [row("ja.po", Off)]);
    assert!(!f.game("ja.po").exists());
    assert_eq!(read(&f.game("song.ogg")), "music");
}

#[test]
fn a_file_already_in_the_game_is_moved_out_not_deleted() {
    let f = Fixture::new();
    write(&f.game("el.po"), "theirs");
    assert_eq!(f.states(), [row("el.po", InGame)]);
    f.loc.set("el.po", false).unwrap();
    assert_eq!(f.states(), [row("el.po", Off)]);
    assert_eq!(read(&f.library("el.po")), "theirs");
}

#[test]
fn a_different_file_in_the_game_is_never_overwritten() {
    let f = Fixture::new();
    write(&f.library("fr.po"), "mine");
    write(&f.game("fr.po"), "theirs");
    assert!(f.loc.set("fr.po", true).is_err());
    assert!(f.loc.set("fr.po", false).is_err());
    assert_eq!(read(&f.game("fr.po")), "theirs");
    assert_eq!(read(&f.library("fr.po")), "mine");
}

#[test]
fn a_newer_file_of_the_same_name_reaches_the_game() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/de.po");
    write(&incoming, "one");
    assert_eq!(f.loc.add(&incoming).unwrap(), ("de.po".into(), false));
    f.loc.set("de.po", true).unwrap();
    write(&incoming, "two");
    assert_eq!(f.loc.add(&incoming).unwrap(), ("de.po".into(), true));
    f.loc.sync().unwrap();
    assert_eq!(read(&f.game("de.po")), "two");
    assert_eq!(f.states(), [row("de.po", Linked)]);
}

#[test]
fn switching_another_file_keeps_the_last_copy_of_a_removed_one() {
    let f = Fixture::new();
    write(&f.library("a.po"), "a");
    write(&f.library("b.po"), "b");
    f.loc.set("a.po", true).unwrap();
    fs::remove_file(f.library("a.po")).unwrap();
    f.loc.set("b.po", true).unwrap();
    assert_eq!(read(&f.game("a.po")), "a");
    assert_eq!(f.states(), [row("a.po", InGame), row("b.po", Linked)]);
    f.loc.set("a.po", false).unwrap();
    assert_eq!(read(&f.library("a.po")), "a");
}

#[test]
fn delete_removes_both_copies_and_nothing_else() {
    let f = Fixture::new();
    write(&f.library("a.po"), "a");
    write(&f.library("b.po"), "b");
    write(&f.game("c.po"), "c");
    f.loc.set("a.po", true).unwrap();
    assert_eq!(f.loc.files("a.po").unwrap(), [f.library("a.po")]);
    f.loc.delete("a.po").unwrap();
    f.loc.delete("c.po").unwrap();
    assert!(!f.game("a.po").exists());
    assert_eq!(f.states(), [row("b.po", Off)]);
}

#[test]
fn only_po_files_are_added() {
    let f = Fixture::new();
    let other = f.tmp.path().join("notes.txt");
    write(&other, "x");
    assert!(f.loc.add(&other).is_err());
}
