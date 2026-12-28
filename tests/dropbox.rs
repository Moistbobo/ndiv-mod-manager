use std::fs;
use std::path::{Path, PathBuf};

use ndiv_mod_manager::config;
use ndiv_mod_manager::deploy::{EntryState, Journal, JournalEntry};
use ndiv_mod_manager::dropbox::{
    AddOutcome, Dropbox, FileKind, FileState, carry_over_library, place_for_drop,
};
use ndiv_mod_manager::game::MusicPlace;
use ndiv_mod_manager::link::{self, LinkKind};

use FileKind::{Music, Translation};
use FileState::{InGame, Linked, Off};

struct Fixture {
    tmp: tempfile::TempDir,
    db: Dropbox,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let db = Dropbox::new(
            tmp.path().join("library"),
            &tmp.path().join("game"),
            tmp.path().join("journal.json"),
        );
        Self { tmp, db }
    }

    fn library(&self, name: &str) -> PathBuf {
        self.tmp.path().join("library").join(name)
    }

    fn game(&self, name: &str) -> PathBuf {
        self.tmp.path().join("game/user-dropbox").join(name)
    }

    fn states(&self) -> Vec<(String, FileKind, FileState)> {
        self.db
            .list()
            .unwrap()
            .into_iter()
            .map(|f| (f.name, f.kind, f.state))
            .collect()
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn write_bytes(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

fn row(name: &str, kind: FileKind, state: FileState) -> (String, FileKind, FileState) {
    (name.to_owned(), kind, state)
}

/// A mono 16 bit WAV holding `frames` samples of silence at 8 kHz: real audio for the checker.
fn wav(frames: u32) -> Vec<u8> {
    let data = frames * 2;
    let mut out = b"RIFF".to_vec();
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8000u32.to_le_bytes());
    out.extend(16000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out.resize(out.len() + data as usize, 0);
    out
}

#[test]
fn switching_on_and_off_leaves_the_library_and_other_files_alone() {
    let f = Fixture::new();
    write(
        &f.library("ja.po"),
        "msgid \"\"\nmsgstr \"\"\n\"Language: ja\\n\"\n",
    );
    write(&f.game("README.txt"), "read me");
    assert_eq!(f.states(), [row("ja.po", Translation, Off)]);
    assert_eq!(f.db.list().unwrap()[0].detail, "ja");

    f.db.set("ja.po", true).unwrap();
    assert_eq!(f.states(), [row("ja.po", Translation, Linked)]);
    assert_eq!(read(&f.game("ja.po")), read(&f.library("ja.po")));

    f.db.set("ja.po", false).unwrap();
    assert_eq!(f.states(), [row("ja.po", Translation, Off)]);
    assert!(!f.game("ja.po").exists());
    assert_eq!(read(&f.game("README.txt")), "read me");
}

#[test]
fn a_translation_already_in_the_game_is_moved_out_not_deleted() {
    let f = Fixture::new();
    write(&f.game("el.po"), "theirs");
    assert_eq!(f.states(), [row("el.po", Translation, InGame)]);
    f.db.set("el.po", false).unwrap();
    assert_eq!(f.states(), [row("el.po", Translation, Off)]);
    assert_eq!(read(&f.library("el.po")), "theirs");
}

#[test]
fn a_different_file_in_the_game_is_never_overwritten() {
    let f = Fixture::new();
    write(&f.library("fr.po"), "mine");
    write(&f.game("fr.po"), "theirs");
    assert!(f.db.set("fr.po", true).is_err());
    assert!(f.db.set("fr.po", false).is_err());
    assert_eq!(read(&f.game("fr.po")), "theirs");
    assert_eq!(read(&f.library("fr.po")), "mine");
}

#[test]
fn a_newer_file_of_the_same_name_reaches_the_game() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/de.po");
    write(&incoming, "one");
    let added = f.db.add(&incoming).unwrap();
    assert_eq!(
        (added.name.as_str(), added.kind, added.existed),
        ("de.po", Translation, false)
    );
    f.db.set("de.po", true).unwrap();
    write(&incoming, "two");
    let added = f.db.add(&incoming).unwrap();
    assert_eq!(
        (added.name.as_str(), added.kind, added.existed),
        ("de.po", Translation, true)
    );
    f.db.sync().unwrap();
    assert_eq!(read(&f.game("de.po")), "two");
    assert_eq!(f.states(), [row("de.po", Translation, Linked)]);
}

#[test]
fn switching_another_file_keeps_the_last_copy_of_a_removed_one() {
    let f = Fixture::new();
    write(&f.library("a.po"), "a");
    write(&f.library("b.po"), "b");
    f.db.set("a.po", true).unwrap();
    fs::remove_file(f.library("a.po")).unwrap();
    f.db.set("b.po", true).unwrap();
    assert_eq!(read(&f.game("a.po")), "a");
    assert_eq!(
        f.states(),
        [
            row("a.po", Translation, InGame),
            row("b.po", Translation, Linked)
        ]
    );
    f.db.set("a.po", false).unwrap();
    assert_eq!(read(&f.library("a.po")), "a");
}

#[test]
fn delete_removes_both_copies_and_nothing_else() {
    let f = Fixture::new();
    write(&f.library("a.po"), "a");
    write(&f.library("b.po"), "b");
    write(&f.game("c.po"), "c");
    f.db.set("a.po", true).unwrap();
    assert_eq!(f.db.files("a.po").unwrap(), [f.library("a.po")]);
    f.db.delete("a.po").unwrap();
    f.db.delete("c.po").unwrap();
    assert!(!f.game("a.po").exists());
    assert_eq!(f.states(), [row("b.po", Translation, Off)]);
}

#[test]
fn a_new_song_is_copied_into_the_library_and_links_like_a_translation() {
    let f = Fixture::new();
    let audio = wav(4000);
    let incoming = f.tmp.path().join("downloads/night_flight.wav");
    write_bytes(&incoming, &audio);
    let added = f.db.add(&incoming).unwrap();
    assert_eq!(
        (added.name.as_str(), added.kind, added.existed),
        ("night_flight.wav", Music, false)
    );
    assert_eq!(fs::read(f.library("night_flight.wav")).unwrap(), audio);

    let listed = f.db.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind, Music);
    assert_eq!(listed[0].state, Off);
    assert!(
        listed[0].detail.starts_with("WAV · "),
        "{}",
        listed[0].detail
    );

    f.db.set("night_flight.wav", true).unwrap();
    assert_eq!(f.states(), [row("night_flight.wav", Music, Linked)]);
    assert_eq!(fs::read(f.game("night_flight.wav")).unwrap(), audio);

    f.db.set("night_flight.wav", false).unwrap();
    assert_eq!(f.states(), [row("night_flight.wav", Music, Off)]);
    assert!(!f.game("night_flight.wav").exists());
}

#[test]
fn broken_or_other_music_is_refused_and_nothing_is_copied() {
    let f = Fixture::new();
    let audio = wav(4000);

    let notes = f.tmp.path().join("notes.txt");
    write(&notes, "x");
    assert!(f.db.add(&notes).is_err());

    let flac = f.tmp.path().join("song.flac");
    write_bytes(&flac, &audio);
    assert!(f.db.add(&flac).is_err());

    let fake = f.tmp.path().join("fake.ogg");
    write_bytes(&fake, &audio);
    let err = f.db.add(&fake).unwrap_err().to_string();
    assert!(err.contains("fake.ogg was not added"), "{err}");

    let cut = f.tmp.path().join("cut.wav");
    write_bytes(&cut, &audio[..20]);
    assert!(f.db.add(&cut).is_err());

    let junk = f.tmp.path().join("junk.mp3");
    write(&junk, "not mp3 at all");
    assert!(f.db.add(&junk).is_err());

    assert!(f.db.list().unwrap().is_empty());
    assert!(!f.library("fake.ogg").exists());
    assert!(!f.library("cut.wav").exists());
}

#[test]
fn a_song_in_the_game_by_hand_is_moved_out_not_deleted() {
    let f = Fixture::new();
    let audio = wav(4000);
    write_bytes(&f.game("hold.wav"), &audio);
    let listed = f.db.list().unwrap();
    assert_eq!(listed[0].kind, Music);
    assert_eq!(listed[0].state, InGame);
    assert!(
        listed[0].detail.starts_with("WAV · "),
        "{}",
        listed[0].detail
    );

    f.db.set("hold.wav", false).unwrap();
    assert_eq!(f.states(), [row("hold.wav", Music, Off)]);
    assert_eq!(fs::read(f.library("hold.wav")).unwrap(), audio);
    assert!(!f.game("hold.wav").exists());
}

#[test]
fn translations_and_music_share_one_library_and_journal() {
    let f = Fixture::new();
    write(&f.library("hold.po"), "po");
    write_bytes(&f.library("hold.wav"), &wav(4000));
    assert_eq!(
        f.states(),
        [
            row("hold.po", Translation, Off),
            row("hold.wav", Music, Off)
        ]
    );

    f.db.set("hold.po", true).unwrap();
    f.db.set("hold.wav", true).unwrap();
    assert_eq!(
        f.states(),
        [
            row("hold.po", Translation, Linked),
            row("hold.wav", Music, Linked)
        ]
    );

    f.db.set("hold.po", false).unwrap();
    assert_eq!(
        f.states(),
        [
            row("hold.po", Translation, Off),
            row("hold.wav", Music, Linked)
        ]
    );
    assert!(f.game("hold.wav").exists());

    f.db.delete("hold.wav").unwrap();
    assert!(!f.game("hold.wav").exists());
    assert!(!f.library("hold.wav").exists());
    assert_eq!(read(&f.library("hold.po")), "po");
}

#[test]
fn the_old_localizations_folder_is_carried_over_with_its_links() {
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path().join("game");
    let journal = tmp.path().join("journal.json");
    let old = tmp.path().join("localizations");
    let new = tmp.path().join("user_dropbox");
    write(&old.join("ja.po"), "po");
    let before = Dropbox::new(&old, &game, &journal);
    before.set("ja.po", true).unwrap();
    assert!(game.join("user-dropbox/ja.po").is_file());

    assert!(carry_over_library(&old, &new, &journal).unwrap());
    assert!(!old.exists());
    assert_eq!(read(&new.join("ja.po")), "po");

    let after = Dropbox::new(&new, &game, &journal);
    let states: Vec<_> = after
        .list()
        .unwrap()
        .into_iter()
        .map(|f| (f.name, f.kind, f.state))
        .collect();
    assert_eq!(states, [row("ja.po", Translation, Linked)]);
    after.set("ja.po", false).unwrap();
    assert!(!game.join("user-dropbox/ja.po").exists());
    assert!(new.join("ja.po").is_file());

    // Already carried over: nothing left to move.
    assert!(!carry_over_library(&old, &new, &journal).unwrap());
}

#[test]
fn an_existing_user_dropbox_folder_is_never_moved_over() {
    let tmp = tempfile::tempdir().unwrap();
    let journal = tmp.path().join("journal.json");
    let old = tmp.path().join("localizations");
    let new = tmp.path().join("user_dropbox");
    write(&old.join("old.po"), "old");
    write(&new.join("new.po"), "new");
    assert!(!carry_over_library(&old, &new, &journal).unwrap());
    assert_eq!(read(&old.join("old.po")), "old");
    assert_eq!(read(&new.join("new.po")), "new");
}

#[test]
fn a_new_song_dropped_with_the_game_closed_switches_on_at_once() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/first.wav");
    write_bytes(&incoming, &wav(4000));
    match f.db.add_for_drop(&incoming, false).unwrap() {
        AddOutcome::AddedAndOn(added) => assert_eq!(added.name, "first.wav"),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(f.states(), [row("first.wav", Music, Linked)]);
    assert!(f.game("first.wav").is_file());
}

#[test]
fn a_new_song_dropped_while_the_game_runs_waits_to_be_switched_on() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/first.wav");
    write_bytes(&incoming, &wav(4000));
    match f.db.add_for_drop(&incoming, true).unwrap() {
        AddOutcome::AddedWaiting(added) => assert_eq!(added.name, "first.wav"),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(f.states(), [row("first.wav", Music, Off)]);
    assert!(!f.game("first.wav").exists());
    // What the poll does once the game has closed.
    f.db.set("first.wav", true).unwrap();
    assert_eq!(f.states(), [row("first.wav", Music, Linked)]);
}

#[test]
fn replacing_a_song_relinks_it_only_when_it_was_on() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/hit.wav");
    write_bytes(&incoming, &wav(4000));
    f.db.add_for_drop(&incoming, false).unwrap();

    // A ticked song: the newer file replaces the old one and reaches the game.
    let newer = wav(8000);
    write_bytes(&incoming, &newer);
    match f.db.add_for_drop(&incoming, false).unwrap() {
        AddOutcome::UpdatedRelinked(added) => assert!(added.existed && added.was_on),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(fs::read(f.game("hit.wav")).unwrap(), newer);

    // While the game runs it keeps the old file until the switch-on waits for exit.
    let newest = wav(12000);
    write_bytes(&incoming, &newest);
    match f.db.add_for_drop(&incoming, true).unwrap() {
        AddOutcome::UpdatedWaiting(added) => assert!(added.was_on),
        other => panic!("unexpected {other:?}"),
    }
    assert_ne!(fs::read(f.game("hit.wav")).unwrap(), newest);
    f.db.set("hit.wav", true).unwrap();
    assert_eq!(fs::read(f.game("hit.wav")).unwrap(), newest);

    // A song the user unticked stays off when a newer file is dropped.
    f.db.set("hit.wav", false).unwrap();
    let off = wav(16000);
    write_bytes(&incoming, &off);
    match f.db.add_for_drop(&incoming, false).unwrap() {
        AddOutcome::UpdatedOff(added) => assert!(added.existed && !added.was_on),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(f.states(), [row("hit.wav", Music, Off)]);
    assert_eq!(fs::read(f.library("hit.wav")).unwrap(), off);
}

#[test]
fn a_dropped_translation_still_waits_unticked() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/de.po");
    write(&incoming, "one");
    match f.db.add_for_drop(&incoming, false).unwrap() {
        AddOutcome::TranslationAdded(added) => assert!(!added.existed),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(f.states(), [row("de.po", Translation, Off)]);
    assert!(!f.game("de.po").exists());
    f.db.set("de.po", true).unwrap();

    write(&incoming, "two");
    let outcome = f.db.add_for_drop(&incoming, false).unwrap();
    assert!(matches!(
        outcome,
        AddOutcome::TranslationUpdated { relinked: true, .. }
    ));
    assert_eq!(read(&f.game("de.po")), "two");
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
fn unsafe_names_are_refused_without_touching_outside_files() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("victim.ogg");
    write(&outside, "sentinel");
    for name in ["../victim.ogg", "sub/victim.ogg", "C:\\victim.ogg"] {
        assert!(f.db.files(name).is_err(), "{name}");
        assert!(f.db.delete(name).is_err(), "{name}");
        assert!(f.db.set(name, true).is_err(), "{name}");
        assert!(f.db.set(name, false).is_err(), "{name}");
        assert_eq!(read(&outside), "sentinel", "{name}");
    }
    assert!(f.db.list().unwrap().is_empty());
}

#[test]
fn a_journal_name_that_escapes_is_dropped_and_outside_stays() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("victim.po");
    write(&outside, "sentinel");
    write(&f.library("a.po"), "library");
    let id = link::identity(LinkKind::Copy, &outside).unwrap();
    let mut journal = Journal::default();
    for name in ["../victim.po", "..\\victim.po"] {
        journal.entries.insert(
            name.into(),
            JournalEntry {
                kind: LinkKind::Copy,
                src: outside.clone(),
                state: EntryState::Pending,
                identity: Some(id.clone()),
            },
        );
    }
    config::save(&f.tmp.path().join("journal.json"), &journal).unwrap();
    f.db.sync().unwrap();
    assert_eq!(read(&outside), "sentinel");
    assert!(f.db.deployment().load_journal().unwrap().entries.is_empty());
    f.db.set("a.po", true).unwrap();
    assert_eq!(read(&outside), "sentinel");
}

#[test]
fn a_journal_source_outside_the_library_is_not_trusted() {
    let f = Fixture::new();
    write(&f.library("a.po"), "library");
    f.db.set("a.po", true).unwrap();
    let outside = f.tmp.path().join("victim.po");
    write(&outside, "outside");
    let journal_path = f.tmp.path().join("journal.json");
    let mut journal: Journal = config::load(&journal_path).unwrap();
    journal.entries.get_mut("a.po").unwrap().src = outside.clone();
    config::save(&journal_path, &journal).unwrap();

    let listed = f.db.list().unwrap();
    let a = listed.iter().find(|f| f.name == "a.po").unwrap();
    assert_eq!(a.state, InGame);
    assert_ne!(a.state, Linked);

    f.db.sync().unwrap();
    assert_eq!(read(&outside), "outside");
    assert!(f.game("a.po").exists());
    let after = f.db.list().unwrap();
    assert_eq!(
        after.iter().find(|f| f.name == "a.po").unwrap().state,
        InGame
    );
}

#[test]
fn a_link_at_the_tmp_or_destination_is_refused() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/de.po");
    write(&incoming, "new translation");
    let outside = f.tmp.path().join("outside.txt");
    write(&outside, "outside sentinel");

    fs::create_dir_all(f.tmp.path().join("library")).unwrap();
    let tmp = f.library("de.po.tmp");
    symlink_file(&outside, &tmp).unwrap();
    assert!(f.db.add(&incoming).is_err());
    assert_eq!(read(&outside), "outside sentinel");
    assert!(!f.library("de.po").exists());
    fs::remove_file(&tmp).unwrap();

    symlink_file(&outside, &f.library("de.po")).unwrap();
    assert!(f.db.add(&incoming).is_err());
    assert_eq!(read(&outside), "outside sentinel");
}

#[test]
fn move_to_library_refuses_a_link_in_the_game() {
    let f = Fixture::new();
    let outside = f.tmp.path().join("outside.po");
    write(&outside, "outside");
    fs::create_dir_all(f.tmp.path().join("game/user-dropbox")).unwrap();
    symlink_file(&outside, &f.game("el.po")).unwrap();
    assert!(f.db.set("el.po", false).is_err());
    assert_eq!(read(&outside), "outside");
}

impl Fixture {
    fn at(&self, place: MusicPlace) -> Dropbox {
        Dropbox::new(
            self.tmp.path().join("library"),
            &self.tmp.path().join("game"),
            self.tmp.path().join("journal.json"),
        )
        .at(place)
    }
}

#[test]
fn a_song_follows_its_folder_in_the_library_and_the_game() {
    let f = Fixture::new();
    let menu = f.at(MusicPlace::Menu);
    let combat = f.at(MusicPlace::Combat);
    write_bytes(&f.library("on.wav"), &wav(10));
    write_bytes(&f.library("off.wav"), &wav(20));
    write(&f.library("ja.po"), "x");
    f.db.set("on.wav", true).unwrap();
    f.db.set("ja.po", true).unwrap();

    f.db.move_song("on.wav", &menu).unwrap();
    f.db.move_song("off.wav", &menu).unwrap();
    assert!(f.library("menu/on.wav").is_file() && f.game("menu/on.wav").is_file());
    assert!(!f.library("on.wav").exists() && !f.game("on.wav").exists());
    assert!(f.library("menu/off.wav").is_file() && !f.game("menu/off.wav").exists());
    // Linked, not copied, though the game's folder did not exist before.
    let journal: Journal = config::load(&f.tmp.path().join("deployed_music_menu.json")).unwrap();
    assert_eq!(journal.entries["on.wav"].kind, LinkKind::Hardlink);
    // The translation's link is untouched, and the root list no longer has the songs.
    assert_eq!(f.states(), [row("ja.po", Translation, Linked)]);
    let listed = menu.list().unwrap();
    let keys: Vec<_> = listed.iter().map(|s| (s.key(), s.state)).collect();
    assert_eq!(
        keys,
        [("menu/off.wav".into(), Off), ("menu/on.wav".into(), Linked)]
    );
    // A new version of a song replaces it where it is; a new song plays anywhere.
    assert_eq!(
        place_for_drop(&listed, Path::new("C:/x/ON.wav")),
        MusicPlace::Menu
    );
    assert_eq!(
        place_for_drop(&listed, Path::new("C:/x/new.wav")),
        MusicPlace::Anywhere
    );

    menu.move_song("on.wav", &combat).unwrap();
    assert!(f.game("combat/on.wav").is_file() && !f.game("menu/on.wav").exists());
    combat.set("on.wav", false).unwrap();
    assert!(!f.game("combat/on.wav").exists() && f.library("combat/on.wav").is_file());
    combat.set("on.wav", true).unwrap();
    combat.delete("on.wav").unwrap();
    assert!(!f.game("combat/on.wav").exists() && !f.library("combat/on.wav").exists());
}

#[test]
fn a_song_put_in_a_music_folder_by_hand_is_listed_and_can_move() {
    let f = Fixture::new();
    let base = f.at(MusicPlace::Base);
    write_bytes(&f.game("base/hand.wav"), &wav(10));
    write(&f.game("base/ja.po"), "not music");
    let listed = base.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, InGame);
    base.move_song("hand.wav", &f.db).unwrap();
    assert!(!f.game("base/hand.wav").exists());
    assert_eq!(f.states(), [row("hand.wav", Music, Linked)]);
    assert!(f.game("base/ja.po").is_file());
}

#[test]
fn moving_never_overwrites_a_song_of_the_same_name() {
    let f = Fixture::new();
    let menu = f.at(MusicPlace::Menu);
    write_bytes(&f.library("a.wav"), &wav(10));
    f.db.set("a.wav", true).unwrap();
    for taken in [f.library("menu/a.wav"), f.game("menu/a.wav")] {
        write_bytes(&taken, &wav(30));
        assert!(f.db.move_song("a.wav", &menu).is_err());
        assert_eq!(fs::read(&taken).unwrap(), wav(30));
        assert_eq!(f.states(), [row("a.wav", Music, Linked)]);
        fs::remove_file(&taken).unwrap();
    }
}

#[cfg(windows)]
#[test]
fn a_music_folder_that_leads_elsewhere_is_refused() {
    let f = Fixture::new();
    let menu = f.at(MusicPlace::Menu);
    write_bytes(&f.library("a.wav"), &wav(10));
    let outside = f.tmp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(f.game("")).unwrap();
    link::create(LinkKind::Junction, &outside, &f.game("menu")).unwrap();
    assert!(f.db.move_song("a.wav", &menu).is_err());
    assert!(f.library("a.wav").is_file());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

/// The 8 byte PNG signature and an `IHDR` for a 3000 by 2 picture: a header the game can read.
fn png() -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::new(3000, 2)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn decals(f: &Fixture) -> Dropbox {
    Dropbox::decals(
        &f.tmp.path().join("library"),
        &f.tmp.path().join("game"),
        &f.tmp.path().join("journal.json"),
    )
}

#[test]
fn a_dropped_decal_goes_into_the_games_decals_folder_and_nowhere_else() {
    let f = Fixture::new();
    let incoming = f.tmp.path().join("downloads/Skull.PNG");
    write_bytes(&incoming, &png());
    let shelf = decals(&f);
    match shelf.add_for_drop(&incoming, false).unwrap() {
        AddOutcome::AddedAndOn(added) => assert_eq!(added.kind, FileKind::Decal),
        other => panic!("unexpected {other:?}"),
    }
    assert!(f.tmp.path().join("game/decals/Skull.PNG").is_file());
    assert!(f.library("decals/Skull.PNG").is_file());
    assert_eq!(shelf.list().unwrap()[0].state, Linked);
    assert_eq!(f.states(), []);

    shelf.set("Skull.PNG", false).unwrap();
    assert!(!f.tmp.path().join("game/decals/Skull.PNG").exists());
    assert_eq!(shelf.list().unwrap()[0].state, Off);
}

#[test]
fn a_file_that_is_not_the_picture_it_says_is_refused_and_not_kept() {
    let f = Fixture::new();
    let shelf = decals(&f);
    for (name, bytes) in [("notes.png", b"hello".to_vec()), ("png.jpg", png())] {
        let incoming = f.tmp.path().join("downloads").join(name);
        write_bytes(&incoming, &bytes);
        assert!(shelf.add(&incoming).is_err(), "{name}");
        assert!(!f.library("decals").join(name).exists(), "{name}");
    }
}

#[test]
fn a_decal_the_player_put_in_the_game_is_kept_when_unticked() {
    let f = Fixture::new();
    let theirs = f.tmp.path().join("game/decals/mine.png");
    write_bytes(&theirs, &png());
    let shelf = decals(&f);
    assert_eq!(shelf.list().unwrap()[0].state, InGame);
    shelf.set("mine.png", false).unwrap();
    assert!(!theirs.exists());
    assert_eq!(fs::read(f.library("decals/mine.png")).unwrap(), png());
}

#[test]
fn switching_another_file_keeps_a_record_whose_source_is_away() {
    let f = Fixture::new();
    write(&f.library("el.po"), "el");
    write(&f.library("fr.po"), "fr");
    f.db.set("el.po", true).unwrap();
    fs::remove_file(f.game("el.po")).unwrap();
    let away = f.tmp.path().join("away.po");
    fs::rename(f.library("el.po"), &away).unwrap();

    f.db.set("fr.po", true).unwrap();
    fs::rename(&away, f.library("el.po")).unwrap();
    f.db.restore().unwrap();

    assert_eq!(read(&f.game("el.po")), "el");
}

#[test]
fn a_dropped_wav_that_overflows_the_decoder_is_refused_and_not_copied() {
    let f = Fixture::new();
    let mut bytes = wav(4);
    bytes[22..24].copy_from_slice(&32777_u16.to_le_bytes());
    let dropped = f.tmp.path().join("loud.wav");
    write_bytes(&dropped, &bytes);
    assert!(f.db.add(&dropped).is_err());
    assert!(!f.library("loud.wav").exists());
}
