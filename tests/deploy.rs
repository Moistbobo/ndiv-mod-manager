use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use ndiv_mod_manager::deploy::{
    Action, Deployment, DesiredLink, EntryState, Journal, JournalEntry, SyncReport, desired_for,
    missing_for, plan,
};
use ndiv_mod_manager::link::{self, LinkKind};
use ndiv_mod_manager::store::{Store, StoreMod};

fn make_zip(path: &Path, id: &str) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    z.start_file("mod.json", opts).unwrap();
    write!(z, r#"{{"id":"{id}","name":"{id}","version":"1"}}"#).unwrap();
    z.start_file("data/x.json", opts).unwrap();
    z.write_all(b"{}").unwrap();
    z.finish().unwrap();
}

struct Fixture {
    _tmp: tempfile::TempDir,
    store: Store,
    deployment: Deployment,
    mods_dir: std::path::PathBuf,
    mods: Vec<StoreMod>,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let store = Store::new(root.join("store"));
    let incoming = root.join("incoming");
    fs::create_dir_all(incoming.join("foldermod")).unwrap();
    make_zip(&incoming.join("zipmod.zip"), "zipmod");
    fs::write(
        incoming.join("foldermod/mod.json"),
        r#"{"id":"foldermod","name":"F","version":"1"}"#,
    )
    .unwrap();
    store.add(&incoming.join("zipmod.zip")).unwrap();
    store.add(&incoming.join("foldermod")).unwrap();
    let mods_dir = root.join("game/mods");
    fs::create_dir_all(mods_dir.join("MODDING_KIT")).unwrap();
    fs::write(mods_dir.join("game_files.txt"), "list").unwrap();
    let mods = store.scan().unwrap().mods;
    Fixture {
        deployment: Deployment::new(&mods_dir, root.join("deployed.json")),
        _tmp: tmp,
        store,
        mods_dir,
        mods,
    }
}

/// Rescans the store (it may have changed on disk) and syncs.
fn sync(f: &Fixture, ids: &[&str]) -> SyncReport {
    let mods = f.store.scan().unwrap().mods;
    f.deployment.sync_enabled(&mods, &enabled(ids)).unwrap()
}

fn enabled(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn sync_twice_changes_nothing_the_second_time() {
    let f = fixture();
    let desired = desired_for(&f.mods, &enabled(&["zipmod", "foldermod"]), &f.mods_dir);
    assert_eq!(desired.len(), 2);

    let first = sync(&f, &["zipmod", "foldermod"]);
    assert_eq!(first.planned.len(), 2);
    assert!(first.apply.failed.is_empty());
    assert!(f.mods_dir.join("zipmod.zip").is_file());
    assert!(f.mods_dir.join("foldermod/mod.json").is_file());

    let second = sync(&f, &["zipmod", "foldermod"]);
    assert!(second.planned.is_empty(), "{:?}", second.planned);

    let journal = f.deployment.load_journal().unwrap();
    assert!(
        journal
            .entries
            .values()
            .all(|e| e.state == EntryState::Done)
    );
    let on_disk = f.deployment.scan_disk(&journal).unwrap();
    assert!(
        plan(
            &desired,
            &missing_for(&f.mods, &enabled(&["zipmod", "foldermod"])),
            &journal,
            &on_disk
        )
        .is_empty()
    );
}

#[test]
fn switching_off_removes_only_our_links_and_keeps_the_store() {
    let f = fixture();
    sync(&f, &["zipmod", "foldermod"]);

    let r = sync(&f, &["foldermod"]);
    assert_eq!(
        r.planned,
        vec![Action::Remove {
            name: "zipmod.zip".into()
        }]
    );
    assert!(!f.mods_dir.join("zipmod.zip").exists());
    assert!(f.store.root().join("zipmod.zip").is_file());

    sync(&f, &[]);
    assert!(!f.mods_dir.join("foldermod").exists());
    assert!(f.store.root().join("foldermod/mod.json").is_file());
    assert!(f.mods_dir.join("MODDING_KIT").is_dir());
    assert!(f.mods_dir.join("game_files.txt").is_file());
    assert!(f.deployment.load_journal().unwrap().entries.is_empty());
}

#[test]
fn hand_placed_entry_with_a_store_name_is_refused_and_never_removed() {
    let f = fixture();
    let hand = f.mods_dir.join("zipmod.zip");
    fs::write(&hand, "the player's own file").unwrap();

    let r = sync(&f, &["zipmod"]);
    assert_eq!(r.apply.refused.len(), 1);
    assert_eq!(fs::read_to_string(&hand).unwrap(), "the player's own file");
    assert!(f.deployment.load_journal().unwrap().entries.is_empty());

    // Switching it off, and syncing again, must still leave it alone.
    sync(&f, &[]);
    assert_eq!(fs::read_to_string(&hand).unwrap(), "the player's own file");
}

#[test]
fn entry_we_made_but_someone_replaced_is_not_removed() {
    let f = fixture();
    sync(&f, &["zipmod"]);
    let path = f.mods_dir.join("zipmod.zip");
    fs::remove_file(&path).unwrap();
    fs::write(&path, "replacement").unwrap();

    sync(&f, &[]);
    assert_eq!(fs::read_to_string(&path).unwrap(), "replacement");
    assert!(f.deployment.load_journal().unwrap().entries.is_empty());
}

#[test]
fn crash_after_journal_write_before_link_is_rolled_back() {
    let f = fixture();
    let m = f.mods.iter().find(|m| m.manifest.id == "zipmod").unwrap();
    let mut journal = Journal::default();
    journal.entries.insert(
        m.entry_name(),
        JournalEntry {
            kind: LinkKind::Hardlink,
            src: m.path.clone(),
            state: EntryState::Pending,
            identity: Some(link::identity(LinkKind::Hardlink, &m.path).unwrap()),
        },
    );
    ndiv_mod_manager::config::save(&f.deployment.journal_path, &journal).unwrap();

    let rolled = f
        .deployment
        .recover(&mut f.deployment.load_journal().unwrap())
        .unwrap();
    assert_eq!(rolled, vec!["zipmod.zip".to_string()]);
    assert!(f.deployment.load_journal().unwrap().entries.is_empty());
    assert!(!f.mods_dir.join("zipmod.zip").exists());
}

#[test]
fn crash_after_link_before_done_is_rolled_back_and_store_survives() {
    let f = fixture();
    let m = f
        .mods
        .iter()
        .find(|m| m.manifest.id == "foldermod")
        .unwrap();
    let dst = f.mods_dir.join(m.entry_name());
    link::create(LinkKind::Junction, &m.path, &dst).unwrap();
    let mut journal = Journal::default();
    journal.entries.insert(
        m.entry_name(),
        JournalEntry {
            kind: LinkKind::Junction,
            src: m.path.clone(),
            state: EntryState::Pending,
            identity: Some(link::identity(LinkKind::Junction, &m.path).unwrap()),
        },
    );
    ndiv_mod_manager::config::save(&f.deployment.journal_path, &journal).unwrap();

    // sync starts with recover, so a normal Launch heals this and then re-links.
    let r = sync(&f, &["foldermod"]);
    assert_eq!(r.rolled_back, vec!["foldermod".to_string()]);
    assert!(dst.join("mod.json").is_file());
    assert!(m.path.join("mod.json").is_file());
    let journal = f.deployment.load_journal().unwrap();
    assert_eq!(journal.entries["foldermod"].state, EntryState::Done);
}

#[test]
fn reserved_entries_are_never_touched() {
    let f = fixture();
    sync(&f, &[]);
    assert!(f.mods_dir.join("MODDING_KIT").is_dir());
    assert!(f.mods_dir.join("game_files.txt").is_file());
}

/// What the build script does: delete `<id>.zip`, write a new one.
fn rebuild(f: &Fixture, id: &str, extra: &str) {
    let zip = f.store.root().join(format!("{id}.zip"));
    fs::remove_file(&zip).unwrap();
    let mut z = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    z.start_file("mod.json", opts).unwrap();
    write!(z, r#"{{"id":"{id}","name":"{id}","version":"2"}}"#).unwrap();
    z.start_file("data/new.json", opts).unwrap();
    z.write_all(extra.as_bytes()).unwrap();
    z.finish().unwrap();
}

#[test]
fn replaced_source_zip_replaces_the_hardlink() {
    let f = fixture();
    assert!(sync(&f, &["zipmod"]).redeployed().is_empty());
    let deployed = f.mods_dir.join("zipmod.zip");
    let old = fs::read(&deployed).unwrap();

    rebuild(&f, "zipmod", "second build");
    let r = sync(&f, &["zipmod"]);
    assert_eq!(r.created(), vec!["zipmod.zip"], "{:?}", r.planned);
    assert_eq!(r.redeployed(), vec!["zipmod.zip"], "{:?}", r.planned);
    assert!(r.apply.refused.is_empty() && r.apply.failed.is_empty());
    let new = fs::read(&deployed).unwrap();
    assert_ne!(old, new);
    assert_eq!(new, fs::read(f.store.root().join("zipmod.zip")).unwrap());

    assert!(sync(&f, &["zipmod"]).planned.is_empty());
}

#[test]
fn source_missing_mid_build_keeps_the_link_then_catches_up() {
    let f = fixture();
    sync(&f, &["zipmod"]);
    let old = fs::read(f.mods_dir.join("zipmod.zip")).unwrap();

    let zip = f.store.root().join("zipmod.zip");
    fs::remove_file(&zip).unwrap();
    let r = sync(&f, &["zipmod"]);
    assert_eq!(r.apply.source_missing, vec!["zipmod.zip".to_string()]);
    assert_eq!(fs::read(f.mods_dir.join("zipmod.zip")).unwrap(), old);
    assert!(
        f.deployment
            .load_journal()
            .unwrap()
            .entries
            .contains_key("zipmod.zip")
    );

    make_zip(&zip, "zipmod");
    let r = sync(&f, &["zipmod"]);
    assert_eq!(r.created(), vec!["zipmod.zip"]);
}

#[test]
fn hand_placed_entry_survives_a_rebuild_sync() {
    let f = fixture();
    let hand = f.mods_dir.join("zipmod.zip");
    fs::write(&hand, "mine").unwrap();
    rebuild(&f, "zipmod", "x");
    let r = sync(&f, &["zipmod"]);
    assert_eq!(r.apply.refused.len(), 1);
    assert_eq!(fs::read_to_string(&hand).unwrap(), "mine");
    sync(&f, &[]);
    assert_eq!(fs::read_to_string(&hand).unwrap(), "mine");
}

#[test]
fn version_1_journal_is_migrated_and_old_entries_keep_working() {
    let f = fixture();
    sync(&f, &["zipmod", "foldermod"]);
    // A second hardlink whose source was replaced before the upgrade: no longer provable.
    let stale_src = f.store.root().join("stale.zip");
    make_zip(&stale_src, "stale");
    fs::hard_link(&stale_src, f.mods_dir.join("stale.zip")).unwrap();
    fs::remove_file(&stale_src).unwrap();
    make_zip(&stale_src, "stale");

    let v1 = format!(
        r#"{{"version":1,"entries":{{
        "zipmod.zip":{{"kind":"hardlink","src":{},"state":"done"}},
        "foldermod":{{"kind":"junction","src":{},"state":"done"}},
        "stale.zip":{{"kind":"hardlink","src":{},"state":"done"}}}}}}"#,
        serde_json::to_string(&f.store.root().join("zipmod.zip")).unwrap(),
        serde_json::to_string(&f.store.root().join("foldermod")).unwrap(),
        serde_json::to_string(&stale_src).unwrap(),
    );
    fs::write(&f.deployment.journal_path, v1).unwrap();

    let j = f.deployment.load_journal().unwrap();
    assert_eq!(j.version, 2);
    assert!(j.entries["zipmod.zip"].identity.is_some());
    assert!(j.entries["foldermod"].identity.is_some());
    assert!(j.entries["stale.zip"].identity.is_none());
    // The upgraded journal was written back.
    let text = fs::read_to_string(&f.deployment.journal_path).unwrap();
    assert!(text.contains("\"version\": 2"));

    // Migrated entries behave: a rebuild is picked up, the unprovable one is never removed.
    rebuild(&f, "zipmod", "after migration");
    let r = sync(&f, &["zipmod", "foldermod"]);
    assert_eq!(r.created(), vec!["zipmod.zip"]);
    assert!(f.mods_dir.join("stale.zip").is_file());
}

#[test]
fn deleting_a_linked_mod_takes_only_that_mod_out_of_the_game() {
    let f = fixture();
    sync(&f, &["zipmod", "foldermod"]);

    let report = f
        .deployment
        .unlink(&enabled(&["zipmod.zip", "nothing"]))
        .unwrap();
    assert!(report.refused.is_empty() && report.failed.is_empty());
    for m in f.mods.iter().filter(|m| m.manifest.id == "zipmod") {
        f.store.delete(m).unwrap();
    }

    assert!(!f.mods_dir.join("zipmod.zip").exists());
    assert!(!f.store.root().join("zipmod.zip").exists());
    assert!(f.mods_dir.join("foldermod/mod.json").is_file());
    assert!(f.mods_dir.join("MODDING_KIT").is_dir());
    let journal = f.deployment.load_journal().unwrap();
    assert_eq!(journal.entries.keys().collect::<Vec<_>>(), ["foldermod"]);
}

#[test]
fn deleting_a_folder_mod_never_follows_a_junction() {
    let f = fixture();
    let elsewhere = f.store.root().parent().unwrap().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(
        elsewhere.join("mod.json"),
        r#"{"id":"linked","name":"L","version":"1"}"#,
    )
    .unwrap();
    // One mod that is itself a junction, and one with a junction inside.
    link::create(
        LinkKind::Junction,
        &elsewhere,
        &f.store.root().join("linked"),
    )
    .unwrap();
    let inside = f.store.root().join("foldermod/inside");
    link::create(LinkKind::Junction, &elsewhere, &inside).unwrap();

    let mods = f.store.scan().unwrap().mods;
    for m in mods.iter().filter(|m| m.manifest.id != "zipmod") {
        f.store.delete(m).unwrap();
    }
    assert!(!f.store.root().join("linked").exists());
    assert!(!f.store.root().join("foldermod").exists());
    assert!(elsewhere.join("mod.json").is_file());
}

#[test]
fn a_mod_outside_the_mods_folder_is_not_deleted() {
    let f = fixture();
    let other = Store::new(f.store.root().join("somewhere_else"));
    assert!(other.delete(&f.mods[0]).is_err());
    assert!(f.mods[0].path.exists());
}

#[test]
fn a_folder_mod_is_linked_under_its_id_and_follows_a_rename() {
    let f = fixture();
    let first = f.store.root().join("foldermod");
    let odd = f.store.root().join("my test build");
    fs::rename(&first, &odd).unwrap();
    sync(&f, &["foldermod"]);
    let link = f.mods_dir.join("foldermod");
    assert!(link.join("mod.json").is_file());
    assert!(!f.mods_dir.join("my test build").exists());

    // Edits show through the link with nothing to redeploy.
    fs::write(odd.join("new.json"), "{}").unwrap();
    assert!(link.join("new.json").is_file());

    let renamed = f.store.root().join("renamed");
    fs::rename(&odd, &renamed).unwrap();
    let report = sync(&f, &["foldermod"]);
    assert!(
        report.apply.refused.is_empty(),
        "{:?}",
        report.apply.refused
    );
    assert!(report.apply.failed.is_empty(), "{:?}", report.apply.failed);
    assert!(link.join("new.json").is_file());
}

#[test]
fn journal_names_that_escape_the_mods_folder_are_dropped_and_never_touched() {
    let f = fixture();
    let root = f.deployment.journal_path.parent().unwrap().to_path_buf();
    let outside_file = root.join("outside.bin");
    fs::write(&outside_file, "outside sentinel").unwrap();
    let outside_dir = root.join("outside_dir");
    fs::create_dir(&outside_dir).unwrap();
    fs::write(outside_dir.join("keep.txt"), "keep").unwrap();

    let copy_id = link::identity(LinkKind::Copy, &outside_file).unwrap();
    let mut journal = Journal::default();
    for name in ["../outside_dir", "..\\outside_dir", "../outside.bin"] {
        journal.entries.insert(
            name.into(),
            JournalEntry {
                kind: LinkKind::Copy,
                src: outside_file.clone(),
                state: EntryState::Pending,
                identity: Some(copy_id.clone()),
            },
        );
    }
    ndiv_mod_manager::config::save(&f.deployment.journal_path, &journal).unwrap();

    let loaded = f.deployment.load_journal().unwrap();
    assert!(loaded.entries.is_empty());
    let r = sync(&f, &[]);
    assert!(r.rolled_back.is_empty());
    assert_eq!(
        fs::read_to_string(&outside_file).unwrap(),
        "outside sentinel"
    );
    assert_eq!(
        fs::read_to_string(outside_dir.join("keep.txt")).unwrap(),
        "keep"
    );

    let mut direct = journal.clone();
    f.deployment.recover(&mut direct).unwrap();
    assert!(direct.entries.is_empty());
    assert_eq!(
        fs::read_to_string(&outside_file).unwrap(),
        "outside sentinel"
    );
    assert_eq!(
        fs::read_to_string(outside_dir.join("keep.txt")).unwrap(),
        "keep"
    );
}

#[test]
fn unlink_rejects_an_entry_name_that_escapes() {
    let f = fixture();
    let root = f.deployment.journal_path.parent().unwrap().to_path_buf();
    let victim = root.join("victim.txt");
    fs::write(&victim, "victim").unwrap();
    let err = f
        .deployment
        .unlink(&BTreeSet::from(["../victim.txt".to_string()]))
        .unwrap_err();
    assert!(
        matches!(err, ndiv_mod_manager::Error::UnsafePath { .. }),
        "{err}"
    );
    assert_eq!(fs::read_to_string(&victim).unwrap(), "victim");
}

#[test]
fn apply_refuses_a_desired_name_that_escapes_the_mods_folder() {
    let f = fixture();
    let root = f.deployment.journal_path.parent().unwrap().to_path_buf();
    let src = f
        .mods
        .iter()
        .find(|m| m.manifest.id == "foldermod")
        .unwrap()
        .path
        .clone();
    let escaped = root.join("escaped");

    let mut journal = Journal::default();
    let report = f
        .deployment
        .apply(
            &mut journal,
            &[Action::Create(DesiredLink {
                name: "../escaped".into(),
                src: src.clone(),
                kind: LinkKind::Junction,
            })],
        )
        .unwrap();
    assert_eq!(report.failed.len(), 1);
    assert!(report.refused.is_empty());
    assert!(!escaped.exists());
    assert!(journal.entries.is_empty());

    let r = f
        .deployment
        .sync(
            &[DesiredLink {
                name: "../escaped".into(),
                src,
                kind: LinkKind::Junction,
            }],
            &BTreeSet::new(),
        )
        .unwrap();
    assert!(!escaped.exists());
    assert!(
        r.apply.refused.iter().any(|(n, _)| n == "../escaped"),
        "{:?}",
        r.apply
    );
}

#[test]
fn a_junction_destination_to_outside_is_refused_for_create_remove_and_overwrite() {
    let f = fixture();
    let root = f.deployment.journal_path.parent().unwrap().to_path_buf();
    let outside = root.join("outside_target");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("marker.txt"), "outside marker").unwrap();
    let dst = f.mods_dir.join("foldermod");
    junction::create(&outside, &dst).unwrap();

    let r = sync(&f, &["foldermod"]);
    assert!(!r.apply.refused.is_empty(), "{:?}", r.planned);
    assert_eq!(
        fs::read_to_string(outside.join("marker.txt")).unwrap(),
        "outside marker"
    );
    assert!(f.deployment.load_journal().unwrap().entries.is_empty());

    junction::delete(&dst).unwrap();
    fs::remove_dir(&dst).unwrap();
    sync(&f, &["foldermod"]);
    assert!(dst.join("mod.json").is_file());

    junction::delete(&dst).unwrap();
    fs::remove_dir(&dst).unwrap();
    junction::create(&outside, &dst).unwrap();
    let report = f
        .deployment
        .unlink(&BTreeSet::from(["foldermod".to_string()]))
        .unwrap();
    assert!(!report.refused.is_empty(), "{report:?}");
    assert_eq!(
        fs::read_to_string(outside.join("marker.txt")).unwrap(),
        "outside marker"
    );

    let r = sync(&f, &["foldermod"]);
    assert!(!r.apply.refused.is_empty(), "{:?}", r.planned);
    assert_eq!(
        fs::read_to_string(outside.join("marker.txt")).unwrap(),
        "outside marker"
    );
    assert!(dst.join("marker.txt").is_file());
}

#[test]
fn store_delete_rejects_a_path_that_leaves_the_store_root() {
    let f = fixture();
    let root = f.store.root().parent().unwrap().to_path_buf();
    let victim = root.join("victim.txt");
    fs::write(&victim, "victim").unwrap();

    let mut traversal = f.mods[0].clone();
    traversal.path = f.store.root().join("..").join("victim.txt");
    assert!(f.store.delete(&traversal).is_err());
    assert_eq!(fs::read_to_string(&victim).unwrap(), "victim");

    let mut dotdot = f.mods[0].clone();
    dotdot.path = f.store.root().join("..");
    assert!(f.store.delete(&dotdot).is_err());
    assert!(root.exists());
}
