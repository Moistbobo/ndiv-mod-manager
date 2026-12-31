use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

use ndiv_mod_manager::Error;
use ndiv_mod_manager::conflict;
use ndiv_mod_manager::deploy::Deployment;
use ndiv_mod_manager::equipment::{
    self, Backup, Backups, Document, ItemRef, Kind, ModelSlot, PendingFiles, STATS,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::{Limits, StatLimit};
use ndiv_mod_manager::manifest::ManifestEdit;
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::projectile::{
    FIELDS, FieldSpec, HANGAR_FIELDS, LOCK_FIELDS, PRIORITY, ProjectileKind, RACK_FIELDS,
    TARGET_CLASSES,
};
use ndiv_mod_manager::reference::MAX_REFERENCE_BYTES;
use ndiv_mod_manager::replacement;
use ndiv_mod_manager::score::score;
use ndiv_mod_manager::sound;
use ndiv_mod_manager::store::{ModKind, Store, StoreMod};

const GUN: &str = "data/equipment/guns/g.json";
const ORIGINAL: &[u8] = br#"{"name":"G","points":{"muzzle":[0,1.5,-18.98]},"future":{"x":1},"stats":{"rate":20,"dmg":8.0}}"#;

fn manifest(id: &str) -> String {
    format!(r#"{{"id":"{id}","name":"{id}","version":"1","game_version":"0.7.1"}}"#)
}

fn make_zip(path: &Path) {
    let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in [
        ("mod.json", manifest("zipmod").as_bytes()),
        (GUN, ORIGINAL),
        ("assets/model.glb", &[7u8; 4096][..]),
        ("data/equipment/shields/s.json", b"{}"),
        ("data/equipment/guns/readme.txt", b"no"),
        ("data/equipment/guns/deeper/x.json", b"{}"),
    ] {
        z.start_file(name, opts).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
}

struct Fixture {
    tmp: tempfile::TempDir,
    store: Store,
    backups: Backups,
}

fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(store_dir.join("foldermod/data/equipment/guns")).unwrap();
    fs::write(store_dir.join("foldermod/mod.json"), manifest("foldermod")).unwrap();
    fs::write(store_dir.join("foldermod").join(GUN), ORIGINAL).unwrap();
    make_zip(&store_dir.join("zipmod.zip"));
    Fixture {
        store: Store::new(store_dir),
        backups: Backups::new(tmp.path().join("backups")),
        tmp,
    }
}

impl Fixture {
    fn get(&self, id: &str) -> (StoreMod, ItemRef) {
        let m = self.store.scan().unwrap().mods;
        let m = m.into_iter().find(|m| m.manifest.id == id).unwrap();
        let item = equipment::items(&m).unwrap().remove(0);
        (m, item)
    }
}

fn none() -> PendingFiles {
    PendingFiles::new()
}

fn with_rate(bytes: &[u8], rate: f64) -> Vec<u8> {
    let mut doc = Document::parse(bytes).unwrap();
    doc.set_stat(&STATS[0], Some(rate));
    doc.to_bytes()
}

fn authored(author: &str) -> ManifestEdit {
    ManifestEdit {
        author: Some(author.into()),
        ..Default::default()
    }
}

#[test]
fn truncated_and_oversized_item_files_are_refused_without_panicking() {
    for bad in [
        &br#"{"name":"G","stats":{"rate":"#[..],
        &b"[]"[..],
        &br#"{"name":"G""#[..],
    ] {
        assert!(
            Document::parse(bad).is_err(),
            "{}",
            String::from_utf8_lossy(bad)
        );
    }
    let deep = format!(r#"{{"x":{}{}}}"#, "[".repeat(1000), "]".repeat(1000));
    assert!(Document::parse(deep.as_bytes()).is_err());

    let big = vec![b' '; equipment::MAX_ITEM_BYTES as usize + 1];
    assert!(Document::parse(&big).is_err());

    let f = fixture();
    let (folder, _) = f.get("foldermod");
    fs::write(folder.path.join(GUN), &big).unwrap();
    assert!(matches!(
        equipment::read(&folder, GUN),
        Err(Error::TooLarge { max_bytes, .. }) if max_bytes == equipment::MAX_ITEM_BYTES
    ));

    let (base, _) = f.get("zipmod");
    let path = f.tmp.path().join("bigitem.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    let manifest = manifest("bigitem");
    for (name, bytes) in [("mod.json", manifest.as_bytes()), (GUN, &big[..])] {
        z.start_file(name, opts).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
    let m = StoreMod {
        manifest: base.manifest,
        kind: ModKind::Zip,
        path,
    };
    assert!(matches!(
        equipment::read(&m, GUN),
        Err(Error::TooLarge { max_bytes, .. }) if max_bytes == equipment::MAX_ITEM_BYTES
    ));
    assert_eq!(equipment::items(&m).unwrap().len(), 1);
}

const RACK: &str = "data/equipment/racks/r.json";
const GUN_PATCH: &str = "patches/kinds/data/equipment/guns/g.json";

const KIND_FILES: &[(&str, &str)] = &[
    (GUN, r#"{"name":"G"}"#),
    (RACK, r#"{"name":"R","future":{"x":1}}"#),
    ("data/beta_kinds.json", "{}"),
    (GUN_PATCH, r#"{"future":{"x":1}}"#),
    ("patches/kinds/data/tsf_stats/f4.json", "{}"),
    ("patches/kinds/data/beta_kinds.json", "{}"),
    ("patches/kinds/data/wardrobe.json", "{}"),
    ("patches/kinds/data/broken.json", "not json"),
    // None of these is listed.
    ("patches/other/data/tsf_stats/f4.json", "{}"),
    ("data/wardrobe.json", "{}"),
    ("data/equipment/racks/deeper/x.json", "{}"),
    ("data/tsf_stats/deeper/x.json", "{}"),
];

/// A mod with a file of every kind, as a folder or a zip.
fn kinds_mod(root: &Path, zipped: bool, files: &[(&str, &str)]) -> StoreMod {
    let manifest = manifest("kinds");
    let files = [("mod.json", manifest.as_str())]
        .into_iter()
        .chain(files.iter().copied());
    if zipped {
        fs::create_dir_all(root).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(root.join("kinds.zip")).unwrap());
        for (name, text) in files {
            z.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    } else {
        for (name, text) in files {
            let path = root.join("kinds").join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }
    Store::new(root).scan().unwrap().mods.remove(0)
}

#[test]
fn lists_every_kind_and_patch_of_a_mod() {
    let t = tempfile::tempdir().unwrap();
    for zipped in [false, true] {
        let m = kinds_mod(&t.path().join(zipped.to_string()), zipped, KIND_FILES);
        let items = equipment::items(&m).unwrap();
        let found: Vec<(Kind, bool, &str, &str)> = items
            .iter()
            .map(|i| (i.kind, i.is_patch(), i.target(), i.id()))
            .collect();
        assert_eq!(
            found,
            [
                (Kind::Gun, false, GUN, "g"),
                (Kind::Gun, true, GUN, "g"),
                (Kind::Rack, false, RACK, "r"),
                (Kind::Machine, true, "data/tsf_stats/f4.json", "f4"),
                (Kind::Beta, false, "data/beta_kinds.json", "beta_kinds"),
                (Kind::Beta, true, "data/beta_kinds.json", "beta_kinds"),
                (Kind::Other, true, "data/broken.json", "broken"),
                (Kind::Other, true, "data/wardrobe.json", "wardrobe"),
            ],
            "zipped: {zipped}"
        );
    }
}

#[test]
fn a_rack_and_a_patch_save_restore_and_overwrite_as_a_gun_does() {
    let t = tempfile::tempdir().unwrap();
    for zipped in [false, true] {
        let root = t.path().join(zipped.to_string());
        let m = kinds_mod(&root.join("store"), zipped, KIND_FILES);
        let backups = Backups::new(root.join("backups"));
        for rel in [RACK, GUN_PATCH] {
            let item = equipment::items(&m)
                .unwrap()
                .into_iter()
                .find(|i| i.rel == rel)
                .unwrap();
            let original = equipment::read(&m, rel).unwrap();
            let mut doc = Document::parse(&original).unwrap();
            doc.set_text("name", "New");
            let edited = doc.to_bytes();
            assert!(String::from_utf8_lossy(&edited).contains("future"));

            backups
                .save(&m, &item, &original, &edited, &none())
                .unwrap();
            assert_eq!(equipment::read(&m, rel).unwrap(), edited);
            assert_eq!(
                backups.state(&item, &edited),
                Backup::Edited {
                    original: original.clone()
                }
            );

            backups
                .save(&m, &item, &edited, &original, &none())
                .unwrap();
            assert_eq!(equipment::read(&m, rel).unwrap(), original);
            assert_eq!(backups.state(&item, &original), Backup::Untouched);

            backups
                .save(&m, &item, &original, &edited, &none())
                .unwrap();
            backups.make_default(&item).unwrap();
            assert_eq!(backups.state(&item, &edited), Backup::Untouched);
        }
    }
}

#[test]
fn a_sound_named_only_by_a_patch_survives_a_save() {
    let t = tempfile::tempdir().unwrap();
    let sound = "assets/mods/kinds/editor_sounds/a.wav";
    let patch = format!(r#"{{"sounds":{{"fire":"res://{sound}"}}}}"#);
    let m = kinds_mod(
        &t.path().join("store"),
        false,
        &[(GUN, "{}"), (GUN_PATCH, &patch), (sound, "sound")],
    );
    let item = equipment::items(&m).unwrap().remove(0);
    Backups::new(t.path().join("backups"))
        .save(&m, &item, b"{}", br#"{"name":"G"}"#, &none())
        .unwrap();
    assert!(m.list_files().unwrap().contains(&sound.to_owned()));
}

#[test]
fn a_pilot_class_patch_is_listed_and_saved() {
    let t = tempfile::tempdir().unwrap();
    let rel = "patches/kinds/data/pilot_ranks.json";
    let m = kinds_mod(&t.path().join("store"), false, &[(rel, "{}")]);
    let item = equipment::items(&m).unwrap().remove(0);
    assert_eq!(item.kind, Kind::Pilots);

    let original = equipment::read(&m, rel).unwrap();
    let mut doc = Document::parse(&original).unwrap();
    doc.set_class_value("VETERAN", "melee.parry", Some(0.55.into()));
    Backups::new(t.path().join("backups"))
        .save(&m, &item, &original, &doc.to_bytes(), &none())
        .unwrap();
    assert_eq!(equipment::read(&m, rel).unwrap(), doc.to_bytes());
}

#[test]
fn lists_only_item_files_guns_first() {
    let f = fixture();
    let (m, _) = f.get("zipmod");
    let found: Vec<(Kind, String)> = equipment::items(&m)
        .unwrap()
        .iter()
        .map(|i| (i.kind, i.id().to_owned()))
        .collect();
    assert_eq!(found, [(Kind::Gun, "g".into()), (Kind::Shield, "s".into())]);
}

#[test]
fn an_edit_keeps_everything_it_did_not_touch() {
    let text = String::from_utf8(with_rate(ORIGINAL, 30.0)).unwrap();
    let after: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut before: serde_json::Value = serde_json::from_slice(ORIGINAL).unwrap();
    before["stats"]["rate"] = 30.0.into();
    assert_eq!(after, before);
    let order: Vec<_> = ["name", "points", "future", "stats"]
        .iter()
        .map(|k| text.find(&format!("\"{k}\"")).unwrap())
        .collect();
    assert!(order.is_sorted(), "{text}");
}

#[test]
fn resetting_every_stat_drops_the_block_and_matches_a_file_without_one() {
    let bare = Document::parse(br#"{"name":"G"}"#).unwrap();
    let mut doc = bare.clone();
    doc.set_stat(&STATS[0], Some(30.0));
    doc.set_sound("fire", "ac57");
    assert_ne!(doc, bare);
    doc.set_stat(&STATS[0], None);
    doc.set_sound("fire", "");
    assert_eq!(doc, bare);
}

/// Made-up numbers in the wording of the kit's README.
fn readme() -> String {
    let mut text = String::from(
        "shown in the hangar (24 characters at most)\n\
         charges (1-9), \"plates\" style only\n\
         two-handed guns: 1 to 3 zoom levels, 4 to 12 (Z steps through)\n\
         A gun's numbers (\"stats\"). Give only the ones you want.\n",
    );
    for spec in STATS {
        let row = match spec.key {
            "rate" => "1 - 50  10  10",
            "dmg" => "0.5 - 30  3  4.5",
            "pellets" => "1 - 6  1  1",
            _ => "0 - 100  5  5",
        };
        text.push_str(&format!("  {}   {row}   words\n", spec.key));
    }
    text.push_str(
        "* Pellets x rate can't be more than 60 a second for one gun.\n\
         * one of the game's own, by name: bang, boom ... (a sound)\n\
         * a file of yours. An .ogg, .wav or .mp3 up to 2 MB works.\n",
    );
    text
}

/// The same kit as 0.7.7 words it: the sounds are named in a file of their own.
fn readme_077() -> String {
    readme()
        .replace("by name: bang, boom ... (a sound)", "see 4f")
        .replace(".mp3 up to 2 MB works.", ".mp3, up to 2 MB each:")
}

fn gun_sounds() -> &'static str {
    "GUN SOUNDS: which weapon plays which file.\n\
     As a name, leave out the number and the ending: \"bang\", not \"bang_1.wav\".\n\
     YOUR HAND GUNS\n\
     \x20 bang_1.wav to _4       2.00 s   one whole shot\n\
     \x20 drop_1.mp3             0.80 s   reload\n\
     \x20 big_hit_1.wav to _2    1.10 s   the round going in\n\
     \x20 hum_loop_1.ogg         4.11 s   a loop\n\
     YOUR PYLON GUNS\n\
     \x20 bang_1.wav to _4       2.00 s   the same file again\n"
}

#[test]
fn sounds_are_read_from_their_own_file_when_the_readme_does_not_name_them() {
    let limits = Limits::parse(
        &readme_077().replace('\n', "\r\n"),
        Some(&gun_sounds().replace('\n', "\r\n")),
    )
    .unwrap();
    assert_eq!(limits.sounds, ["bang", "drop", "big_hit", "hum_loop"]);
    assert_eq!(limits.sound_megabytes, 2);
    let mut old = Limits::parse(&readme(), None).unwrap();
    old.sounds = limits.sounds.clone();
    assert_eq!(limits, old);
    assert_eq!(Limits::parse(&readme_077(), None), None);
    assert_eq!(Limits::parse(&readme_077(), Some("GUN SOUNDS")), None);
}

#[test]
fn limits_are_read_from_the_kits_wording() {
    let limits = Limits::parse(&readme().replace('\n', "\r\n"), None).unwrap();
    assert_eq!(
        limits.stat("dmg"),
        StatLimit {
            min: 0.5,
            max: 30.0,
            one_hand: 3.0,
            two_hand: 4.5
        }
    );
    assert_eq!(limits.projectiles_per_second, 60.0);
    assert_eq!(limits.plates, 1..=9);
    assert_eq!(limits.name_chars, 24);
    assert_eq!((limits.scope_levels, limits.scope), (3, 4.0..=12.0));
    assert_eq!(limits.sounds, ["bang", "boom"]);
    assert_eq!(limits.sound_megabytes, 2);
}

#[test]
fn a_readme_that_leaves_something_out_gives_no_limits() {
    assert_eq!(Limits::parse("An older kit.", None), None);
    for gone in ["  mag ", "by name: ", "charges ("] {
        assert_eq!(
            Limits::parse(&readme().replace(gone, ""), None),
            None,
            "{gone}"
        );
    }
    assert_eq!(Limits::load(Path::new("no/such/README.txt")), None);
}

#[test]
fn an_oversized_readme_or_sound_list_gives_no_limits() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("README.txt");
    let grow = |path: &Path| {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_len(MAX_REFERENCE_BYTES + 1).unwrap();
    };
    fs::write(&path, readme()).unwrap();
    assert!(Limits::load(&path).is_some());
    grow(&path);
    assert_eq!(Limits::load(&path), None);

    fs::write(&path, readme_077()).unwrap();
    let list = t.path().join("reference/gun_sounds.txt");
    fs::create_dir_all(list.parent().unwrap()).unwrap();
    fs::write(&list, "GUN SOUNDS\n").unwrap();
    grow(&list);
    assert_eq!(Limits::load(&path), None);
}

#[test]
fn a_backup_too_large_to_be_an_item_file_is_ignored() {
    let f = fixture();
    let (m, item) = f.get("foldermod");
    let current = equipment::read(&m, &item.rel).unwrap();
    let edited = [&current[..], b" "].concat();
    f.backups
        .save(&m, &item, &current, &edited, &none())
        .unwrap();
    assert!(matches!(
        f.backups.state(&item, &edited),
        Backup::Edited { .. }
    ));
    let original = f
        .tmp
        .path()
        .join(format!("backups/foldermod/{}.orig", item.rel));
    let file = fs::File::options().write(true).open(original).unwrap();
    file.set_len(2 * 1024 * 1024).unwrap();
    assert_eq!(f.backups.state(&item, &edited), Backup::Untouched);
}

#[test]
fn defaults_depend_on_the_hands_and_the_kits_limits_apply() {
    let limits = Limits::parse(&readme(), None).unwrap();
    let limits = Some(&limits);
    let one = Document::parse(b"{}").unwrap();
    let two = Document::parse(br#"{"points":{"two_hand":true}}"#).unwrap();
    assert_eq!(one.effective("dmg", limits), Some(3.0));
    assert_eq!(two.effective("dmg", limits), Some(4.5));
    let shotgun = Document::parse(br#"{"stats":{"pellets":6,"rate":30,"dmg":1000}}"#).unwrap();
    assert_eq!(shotgun.effective("rate", limits), Some(10.0));
    assert_eq!(shotgun.effective("dmg", limits), Some(30.0));
    // Without the kit only the file's own numbers are known, as they are.
    assert_eq!(shotgun.effective("dmg", None), Some(1000.0));
    assert_eq!(one.effective("dmg", None), None);
}

/// A game folder whose kit has `readme()` and, if given, this `mod_reference.json`.
fn kit(reference: Option<&str>) -> tempfile::TempDir {
    let game_dir = tempfile::tempdir().unwrap();
    let path = game::modding_kit_readme(game_dir.path());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, readme()).unwrap();
    if let Some(reference) = reference {
        fs::write(game::modding_kit_reference(game_dir.path()), reference).unwrap();
    }
    game_dir
}

fn reference(gun_keys: &str, shield_keys: &str) -> String {
    format!(
        r#"{{"format":1,"files":[
            {{"path":"data/equipment/guns/<id>.json","title":"Hand guns","keys":[{gun_keys}]}},
            {{"path":"data/equipment/shields/<id>.json","title":"Shields","keys":[{shield_keys}]}}
        ]}}"#
    )
}

#[test]
fn the_references_values_replace_the_readmes() {
    let json = reference(
        r#"{"key":"stats.dmg","default":2,"min":1,"max":40},
           {"key":"stats.mag","default":8,"min":null,"max":200},
           {"key":"scope","min":2,"max":30},
           {"key":"points.muzzle2","min":-20,"max":20},
           {"key":"modes","default":["SEMI"],"enum":["SEMI","PUMP"]}"#,
        r#"{"key":"plates","default":7,"min":0,"max":20},
           {"key":"block_lift","min":-3,"max":3},
           {"key":"style","enum":["plates","edged","spiked"]}"#,
    );
    let dir = kit(Some(&json));
    let limits = Limits::for_game(dir.path()).unwrap();
    assert_eq!(
        limits.stat("dmg"),
        StatLimit {
            min: 1.0,
            max: 40.0,
            one_hand: 2.0,
            two_hand: 4.5
        }
    );
    assert_eq!(
        limits.stat("mag"),
        StatLimit {
            min: 0.0,
            max: 200.0,
            one_hand: 8.0,
            two_hand: 8.0
        }
    );
    assert_eq!((limits.plates.clone(), limits.plates_default), (0..=20, 7));
    assert_eq!(limits.scope, 2.0..=30.0);
    assert_eq!(limits.point, Some(-20.0..=20.0));
    assert_eq!(limits.block_lift, Some(-3.0..=3.0));
    assert_eq!(limits.styles, ["plates", "edged", "spiked"]);
    assert_eq!(limits.modes, ["SEMI", "PUMP"]);
    let one = Document::parse(b"{}").unwrap();
    let two = Document::parse(br#"{"points":{"two_hand":true}}"#).unwrap();
    assert_eq!(one.default_modes(Some(&limits)), ["SEMI"]);
    assert_eq!(two.default_modes(Some(&limits)), ["AUTO", "SEMI"]);
    let shield = |limits: &Limits| score(&one, Kind::Shield, Some(limits));
    assert_eq!(shield(&limits), Some(5.0));
}

#[test]
fn the_references_hangar_ranges_and_defaults_are_read() {
    let json = reference(
        r#"{"key":"drag","default":0,"min":0,"max":0.3},
           {"key":"issued","default":true}"#,
        "",
    );
    let dir = kit(Some(&json));
    let limits = Limits::for_game(dir.path()).unwrap();
    let range = |key| limits.projectile(key).unwrap().range.clone();
    assert_eq!(range("drag"), Some(0.0..=0.3));
    let issued = limits.projectile("issued").unwrap().default.clone();
    assert_eq!(issued, Some(true.into()));
}

#[test]
fn research_ids_come_from_a_mods_trees_and_its_patch_of_the_games() {
    let files = [
        (
            "data/research/rnd.json",
            r#"{"nodes":[{"id":"a","unlocks":"a_one"},{"id":"b","unlocks":["b_one","b_two"]},{"name":"none"}]}"#,
        ),
        (
            "patches/kinds/data/research/base.json",
            "\u{feff}{\"nodes\":{\"__merge_by_id\":[{\"id\":\"c\"}]}}",
        ),
        ("data/research/broken.json", "not json"),
        ("data/research/deeper/x.json", r#"{"nodes":[{"id":"x"}]}"#),
        (
            "patches/other/data/research/base.json",
            r#"{"nodes":[{"id":"y"}]}"#,
        ),
    ];
    let t = tempfile::tempdir().unwrap();
    for zipped in [false, true] {
        let m = kinds_mod(&t.path().join(zipped.to_string()), zipped, &files);
        let found: BTreeSet<String> = equipment::research_unlocks(&m).into_iter().collect();
        let wanted = ["a", "a_one", "b", "b_one", "b_two", "c"].map(str::to_owned);
        assert_eq!(found, BTreeSet::from(wanted), "zipped: {zipped}");
    }
}

/// Sets all of the card's settings, as the page does.
fn set_hangar(doc: &mut Document, limits: &Limits) {
    doc.set_text("picker", "blade");
    doc.set_text("requires_tech", "ex_carbine");
    for spec in HANGAR_FIELDS {
        match spec.key {
            "drag" => doc.set_field_number(spec, 0.04, Some(limits)),
            _ => doc.set_field_flag(spec, false),
        }
    }
}

#[test]
fn hangar_settings_reach_a_whole_file_and_a_patch_and_reset_takes_them_out() {
    let dir = kit(None);
    let limits = Limits::for_game(dir.path()).unwrap();
    let set: serde_json::Value = serde_json::from_str(
        r#"{"picker":"blade","requires_tech":"ex_carbine","drag":0.04,"issued":false}"#,
    )
    .unwrap();
    let game = Arc::new(serde_json::from_str(r#"{"name":"G","order":10}"#).unwrap());
    let whole = Document::parse(br#"{"name":"G"}"#).unwrap();
    let patch = Document::patched(game, b"{}").unwrap();
    for (mut doc, kept) in [(whole, Some("G")), (patch, None)] {
        set_hangar(&mut doc, &limits);
        let mut wanted = set.clone();
        if let Some(name) = kept {
            wanted["name"] = name.into();
        }
        let saved: serde_json::Value = serde_json::from_slice(&doc.to_bytes()).unwrap();
        assert_eq!(saved, wanted);
        for key in ["picker", "requires_tech", "drag", "issued"] {
            doc.reset(&[key]);
        }
        let saved: serde_json::Value = serde_json::from_slice(&doc.to_bytes()).unwrap();
        for key in set.as_object().unwrap().keys() {
            assert!(saved.get(key).is_none(), "{key}");
        }
    }
}

#[test]
fn without_a_usable_reference_the_readmes_values_stand() {
    let readme_only = Limits::parse(&readme(), None).unwrap();
    for json in [None, Some(r#"{"format":1,"files":["#), Some("{}")] {
        let dir = kit(json);
        assert_eq!(Limits::for_game(dir.path()).as_ref(), Some(&readme_only));
    }
    let too_large = reference(r#"{"key":"stats.dmg","max":40}"#, "")
        + &" ".repeat(MAX_REFERENCE_BYTES as usize);
    let dir = kit(Some(&too_large));
    assert_eq!(Limits::for_game(dir.path()), Some(readme_only));
    let no_kit = tempfile::tempdir().unwrap();
    assert_eq!(Limits::for_game(no_kit.path()), None);
}

#[test]
fn a_range_that_is_missing_crossed_or_wrongly_typed_keeps_the_readmes() {
    let json = reference(
        r#"{"key":"stats.dmg","default":"lots","min":100,"max":null},
           {"key":"stats.rate","min":null,"max":"fast"},
           {"key":"modes","default":[],"enum":[1,2]}"#,
        r#"{"key":"plates","default":null,"min":30,"max":2},
           {"key":"block_lift","min":3,"max":-3}"#,
    );
    let dir = kit(Some(&json));
    assert_eq!(Limits::for_game(dir.path()), Limits::parse(&readme(), None));
}

#[test]
fn an_unknown_mode_and_style_survive_a_save() {
    let mut doc = Document::parse(br#"{"style":"spiked","modes":["PUMP"]}"#).unwrap();
    doc.set_integer("plates", 3);
    let saved = Document::parse(&doc.to_bytes()).unwrap();
    assert_eq!(saved.text("style"), "spiked");
    assert_eq!(saved.modes(), Some(vec!["PUMP".to_owned()]));
}

/// Set `NDIV_GAME_DIR` to check that the installed kit is still understood.
#[test]
#[ignore]
fn the_installed_kit_is_understood() {
    let dir = std::env::var("NDIV_GAME_DIR").unwrap();
    let limits = Limits::for_game(Path::new(&dir)).expect("the kit's wording has changed");
    for spec in STATS {
        let limit = limits.stat(spec.key);
        println!("{} {limit:?}", spec.key);
        assert_eq!(spec.slider, (limit.min, limit.max), "{}", spec.key);
    }
    println!("{limits:?}");
}

#[test]
fn save_and_restore_in_a_folder_and_in_a_zip() {
    let f = fixture();
    for id in ["foldermod", "zipmod"] {
        let (m, item) = f.get(id);
        let first = with_rate(ORIGINAL, 25.0);
        f.backups
            .save(&m, &item, ORIGINAL, &first, &none())
            .unwrap();
        assert_eq!(equipment::read(&m, GUN).unwrap(), first);
        let second = with_rate(&first, 30.0);
        f.backups.save(&m, &item, &first, &second, &none()).unwrap();
        // The original stays the one from before the first save.
        let Backup::Edited { original } = f.backups.state(&item, &second) else {
            panic!("{id}: not marked as edited");
        };
        assert_eq!(original, ORIGINAL);
        f.backups
            .save(&m, &item, &second, &original, &none())
            .unwrap();
        assert_eq!(equipment::read(&m, GUN).unwrap(), ORIGINAL);
        assert_eq!(f.backups.state(&item, ORIGINAL), Backup::Untouched);
    }
    assert!(!f.store.root().join("zipmod.zip.tmp").exists());
    let zip = fs::File::open(f.store.root().join("zipmod.zip")).unwrap();
    let mut zip = zip::ZipArchive::new(zip).unwrap();
    assert_eq!(zip.len(), 6);
    let mut model = Vec::new();
    zip.by_name("assets/model.glb")
        .unwrap()
        .read_to_end(&mut model)
        .unwrap();
    assert_eq!(model, [7u8; 4096]);
}

#[test]
fn a_rebuilt_mod_is_noticed_and_becomes_the_new_original() {
    let f = fixture();
    let (m, item) = f.get("foldermod");
    let edited = with_rate(ORIGINAL, 25.0);
    f.backups
        .save(&m, &item, ORIGINAL, &edited, &none())
        .unwrap();
    let rebuilt = with_rate(ORIGINAL, 1.0);
    fs::write(m.path.join(GUN), &rebuilt).unwrap();
    assert_eq!(f.backups.state(&item, &rebuilt), Backup::Overwritten);

    let stale = f
        .backups
        .save(&m, &item, &edited, &with_rate(&edited, 9.0), &none());
    assert!(matches!(stale, Err(Error::ChangedOnDisk { .. })));
    assert_eq!(equipment::read(&m, GUN).unwrap(), rebuilt);

    let again = with_rate(&rebuilt, 12.0);
    f.backups
        .save(&m, &item, &rebuilt, &again, &none())
        .unwrap();
    assert_eq!(
        f.backups.state(&item, &again),
        Backup::Edited { original: rebuilt }
    );
}

#[test]
fn a_hard_linked_zip_reaches_the_game_at_the_next_sync() {
    let f = fixture();
    let mods_dir = f.tmp.path().join("game/mods");
    let dep = Deployment::new(&mods_dir, f.tmp.path().join("deployed.json"));
    let on = BTreeSet::from(["zipmod".to_string()]);
    let (m, item) = f.get("zipmod");
    dep.sync_enabled(std::slice::from_ref(&m), &on).unwrap();

    let edited = with_rate(ORIGINAL, 25.0);
    f.backups
        .save(&m, &item, ORIGINAL, &edited, &none())
        .unwrap();
    let report = dep.sync_enabled(std::slice::from_ref(&m), &on).unwrap();
    assert!(report.apply.refused.is_empty() && report.apply.failed.is_empty());

    let mut in_game = m.clone();
    in_game.path = mods_dir.join("zipmod.zip");
    assert_eq!(equipment::read(&in_game, GUN).unwrap(), edited);
}

#[test]
fn a_picked_sound_goes_in_with_the_save_and_out_with_the_restore() {
    let f = fixture();
    for id in ["foldermod", "zipmod"] {
        let (m, item) = f.get(id);
        let sound = equipment::sound_path(&m, &none(), "Big Boom.ogg", b"one").unwrap();
        assert_eq!(
            sound,
            format!("assets/mods/{id}/editor_sounds/big_boom.ogg")
        );
        let mut doc = Document::parse(ORIGINAL).unwrap();
        doc.set_sound("fire", &format!("res://{sound}"));
        let edited = doc.to_bytes();
        // A second pick that was replaced before saving stays out.
        let picked = PendingFiles::from([
            (sound.clone(), Arc::new(b"one".to_vec())),
            (
                sound.replace("big_boom", "unused"),
                Arc::new(b"two".to_vec()),
            ),
        ]);
        f.backups
            .save(&m, &item, ORIGINAL, &edited, &picked)
            .unwrap();
        let added: Vec<String> = m
            .list_files()
            .unwrap()
            .into_iter()
            .filter(|p| p.contains("editor_sounds"))
            .collect();
        assert_eq!(added, std::slice::from_ref(&sound));
        assert_eq!(equipment::read(&m, &sound).unwrap(), b"one");
        // Another file of the same name gets a number; the same file is used again.
        let again = equipment::sound_path(&m, &none(), "big boom.ogg", b"one").unwrap();
        assert_eq!(again, sound);
        let other = equipment::sound_path(&m, &none(), "big boom.ogg", b"three").unwrap();
        assert!(other.ends_with("big_boom_2.ogg"), "{other}");

        f.backups
            .save(&m, &item, &edited, ORIGINAL, &none())
            .unwrap();
        assert!(!m.list_files().unwrap().contains(&sound), "{id}");
    }
}

#[test]
fn a_rate_given_in_rounds_a_minute_comes_back_the_same() {
    for rpm in [31, 550, 1000, 1100, 2399] {
        let mut doc = Document::parse(b"{}").unwrap();
        doc.set_stat(&STATS[0], Some(f64::from(rpm) / 60.0));
        let back = Document::parse(&doc.to_bytes()).unwrap();
        let rate = back.stat("rate").unwrap();
        assert_eq!((rate * 60.0).round(), f64::from(rpm), "{rate}");
    }
}

#[test]
fn hands_can_be_switched_without_disturbing_the_other_points() {
    let text = br#"{"points": {"muzzle": [0, 1, 2], "rake": 0.2}}"#;
    let original = Document::parse(text).unwrap();
    let mut doc = original.clone();
    doc.set_two_hand(true);
    let saved = Document::parse(&doc.to_bytes()).unwrap();
    assert!(saved.two_hand());
    assert!(!saved.places_second_hand());
    doc.set_two_hand(false);
    assert_eq!(doc.to_bytes(), original.to_bytes());
}

#[test]
fn the_author_is_written_into_mod_json_and_nothing_else_changes() {
    let f = fixture();
    for id in ["zipmod", "foldermod"] {
        let (m, item) = f.get(id);
        f.backups.set_manifest(&m, &authored("Someone")).unwrap();
        let (m, _) = f.get(id);
        assert_eq!(m.manifest.author, "Someone");
        assert_eq!(m.manifest.game_version, "0.7.1");
        assert_eq!(m.manifest.version, "1");
        assert_eq!(equipment::read(&m, &item.rel).unwrap(), ORIGINAL);
        let kept = f.tmp.path().join("backups").join(id).join("mod.json.orig");
        assert_eq!(fs::read_to_string(kept).unwrap(), manifest(id));

        let written = fs::read(&m.path).ok();
        let modified = fs::metadata(&m.path).unwrap().modified().unwrap();
        f.backups.set_manifest(&m, &authored("Someone")).unwrap();
        assert_eq!(fs::read(&m.path).ok(), written);
        assert_eq!(fs::metadata(&m.path).unwrap().modified().unwrap(), modified);
    }
}

#[test]
fn needs_are_written_into_mod_json_beside_the_author_and_unknown_keys_stay() {
    let f = fixture();
    for id in ["zipmod", "foldermod"] {
        let (m, _) = f.get(id);
        let needs = |ids: &[&str]| ManifestEdit {
            requires: Some(ids.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        };
        let edit = ManifestEdit {
            author: Some(" Someone ".into()),
            ..needs(&["core", "Not Installed"])
        };
        f.backups.set_manifest(&m, &edit).unwrap();
        let (m, _) = f.get(id);
        assert_eq!(m.manifest.author, "Someone");
        assert_eq!(m.manifest.requires, ["core", "Not Installed"]);
        assert_eq!(m.manifest.game_version, "0.7.1");
        let kept = f.tmp.path().join("backups").join(id).join("mod.json.orig");
        assert_eq!(fs::read_to_string(&kept).unwrap(), manifest(id));

        let written = fs::read(&m.path).ok();
        f.backups.set_manifest(&m, &edit).unwrap();
        f.backups
            .set_manifest(&m, &ManifestEdit::default())
            .unwrap();
        assert_eq!(fs::read(&m.path).ok(), written);

        f.backups.set_manifest(&m, &needs(&[])).unwrap();
        let (m, _) = f.get(id);
        assert_eq!(m.manifest.requires, Vec::<String>::new());
        assert_eq!(m.manifest.author, "Someone");
        let json = equipment::read(&m, "mod.json").unwrap();
        let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert!(json.get("requires").is_none(), "{json}");
        assert_eq!(fs::read_to_string(&kept).unwrap(), manifest(id));
    }
}

#[test]
fn a_model_is_found_in_the_mod_then_in_the_modding_kit() {
    let f = fixture();
    let game = f.tmp.path().join("game");
    let kit = game.join("mods/MODDING_KIT/game_files/assets");
    fs::create_dir_all(&kit).unwrap();
    fs::write(kit.join("base.glb"), b"glTF").unwrap();
    for id in ["zipmod", "foldermod"] {
        let (m, item) = f.get(id);
        let find = |model: &str| equipment::model_source(&m, model, Some(&game)).unwrap();
        let own = find(&format!("res://{}", item.rel)).unwrap();
        assert!(own.file().starts_with(&m.path), "{id}: {own:?}");
        let games = find("res://assets/base.glb").unwrap();
        assert_eq!(games, Source::File(kit.join("base.glb")));
        for none in [
            "",
            "res://assets/missing.glb",
            "res://../base.glb",
            "res:///assets/base.glb",
            "res://C:/base.glb",
            "res://assets\\..\\base.glb",
        ] {
            assert_eq!(find(none), None, "{id}: {none}");
        }
    }
}

#[test]
fn a_sound_is_read_from_the_unsaved_picks_then_the_mod_then_the_kit() {
    let f = fixture();
    let game = f.tmp.path().join("game");
    let kit = game.join("mods/MODDING_KIT/game_files/audio");
    fs::create_dir_all(&kit).unwrap();
    fs::write(kit.join("base.wav"), b"kit").unwrap();
    for id in ["zipmod", "foldermod"] {
        let (m, item) = f.get(id);
        let pending = PendingFiles::from([(item.rel.clone(), Arc::new(b"picked".to_vec()))]);
        let find = |sound: &str, pending| {
            equipment::sound_bytes(&m, sound, pending, Some(&game), None).unwrap()
        };
        let own = format!("res://{}", item.rel);
        let saved = PendingFiles::new();
        assert_eq!(find(&own, &pending), Some(b"picked".to_vec()));
        assert_eq!(find(&own, &saved), Some(ORIGINAL.to_vec()));
        let games = find("res://audio/base.wav", &pending);
        assert_eq!(games, Some(b"kit".to_vec()));
        for none in [
            "ac57",
            "res://audio/missing.wav",
            "res://../base.wav",
            "res:///audio/base.wav",
            "res://C:/audio/base.wav",
            "res://audio\\..\\base.wav",
        ] {
            assert_eq!(find(none, &pending), None, "{id}: {none}");
        }
    }
}

#[test]
fn an_oversized_sound_in_the_mod_or_picks_is_refused_before_it_is_read() {
    let f = fixture();
    for id in ["zipmod", "foldermod"] {
        let (m, _) = f.get(id);
        let rel = format!("res://{GUN}");
        let pending = PendingFiles::from([(GUN.to_owned(), Arc::new(b"one".to_vec()))]);
        assert!(matches!(
            equipment::sound_bytes(&m, &rel, &pending, None, Some(0)),
            Err(Error::UserFile(why)) if why == sound::too_big_message(3, Some(0))
        ));
        assert!(matches!(
            equipment::sound_bytes(&m, &rel, &none(), None, Some(0)),
            Err(Error::UserFile(_))
        ));
        assert_eq!(
            equipment::sound_bytes(&m, &rel, &pending, None, None).unwrap(),
            Some(b"one".to_vec())
        );
    }
}

#[test]
fn an_oversized_kit_sound_is_refused_before_it_is_read() {
    let f = fixture();
    let game = f.tmp.path().join("game");
    let kit = game.join("mods/MODDING_KIT/game_files/audio");
    fs::create_dir_all(&kit).unwrap();
    let size = replacement::MAX_FILE_BYTES + 1;
    fs::File::create(kit.join("huge.wav"))
        .unwrap()
        .set_len(size)
        .unwrap();
    let (m, _) = f.get("foldermod");
    let found = equipment::sound_bytes(&m, "res://audio/huge.wav", &none(), Some(&game), None);
    assert!(matches!(
        found,
        Err(Error::UserFile(why)) if why == sound::too_big_message(size, Some(64))
    ));
}

#[test]
fn a_new_default_is_what_a_restore_returns_to_and_keeps_its_sounds() {
    let f = fixture();
    for id in ["zipmod", "foldermod"] {
        let save = |sound: &str| {
            let (m, item) = f.get(id);
            let rel = format!("assets/mods/{id}/editor_sounds/{sound}.wav");
            let opened = equipment::read(&m, &item.rel).unwrap();
            let mut doc = Document::parse(&opened).unwrap();
            doc.set_sound("fire", &format!("res://{rel}"));
            let new = doc.to_bytes();
            let sounds = PendingFiles::from([(rel.clone(), Arc::new(b"sound".to_vec()))]);
            f.backups.save(&m, &item, &opened, &new, &sounds).unwrap();
            (new, rel)
        };
        let (default, kept) = save("a");
        let (_, item) = f.get(id);
        f.backups.make_default(&item).unwrap();
        assert_eq!(f.backups.state(&item, &default), Backup::Untouched);
        let (edited, dropped) = save("b");
        let Backup::Edited { original } = f.backups.state(&item, &edited) else {
            panic!("{id}: not marked as edited");
        };
        assert_eq!(original, default);
        let (m, _) = f.get(id);
        assert!(m.list_files().unwrap().contains(&kept), "{id}");
        f.backups
            .save(&m, &item, &edited, &original, &PendingFiles::new())
            .unwrap();
        let (m, _) = f.get(id);
        let files = m.list_files().unwrap();
        assert!(files.contains(&kept) && !files.contains(&dropped), "{id}");
    }
}

#[test]
fn the_078_kits_higher_limits_are_read() {
    let rows = [
        ("rate", "0.5 - 40 18 18"),
        ("dmg", "0.1 - 50 1.5 2.5"),
        ("spread", "0 - 0.05 0.004 0.0025"),
        ("mag", "10 - 5000 2000 2000"),
        ("pellets", "1 - 18 1 1"),
        ("speed", "200 - 1600 1100 1400"),
        ("pen", "0 - 1 0 0"),
        ("reload", "0.8 - 18 2.8 2.8"),
        ("spares", "0 - 3 1 1"),
        ("sway", "0 - 3 0 0"),
        ("kick", "0 - 6 1 1"),
        ("bloom_rounds", "1 - 300 24 30"),
        ("bloom", "1 - 15 4 2"),
    ];
    let mut readme = String::from(
        "(32 characters at most)\ncharges (0-20), \"plates\" style only\n\
         two-handed guns: 1 to 4 zoom levels, 2 to 30 (Z steps through)\n\
         A gun's numbers (\"stats\"). Give only the ones you want.\n",
    );
    for (key, row) in rows {
        readme.push_str(&format!("  {key} {row} words\n"));
    }
    readme.push_str(
        "Pellets x rate can't be more than 40 a second for one gun.\n\
         by name: bang ...\nAn .ogg, .wav or .mp3 up to 4 MB works.\n",
    );
    let limits = Limits::parse(&readme, None).unwrap();
    let max = |key| limits.stat(key).max;
    assert_eq!(
        [max("dmg"), max("mag"), max("pellets"), max("reload")],
        [50.0, 5000.0, 18.0, 18.0]
    );
    assert_eq!(
        [max("sway"), max("kick"), max("bloom_rounds"), max("bloom")],
        [3.0, 6.0, 300.0, 15.0]
    );
}

#[test]
fn a_two_handed_guns_hand_is_placed_by_two_support_or_two_palm_with_a_butt() {
    let placed = |points: &str| {
        let json = format!(r#"{{"points":{{"two_hand":true,{points}}}}}"#);
        Document::parse(json.as_bytes())
            .unwrap()
            .places_second_hand()
    };
    assert!(placed(r#""two_support":[0,0,0],"two_butt":[0,0,0]"#));
    assert!(placed(r#""two_palm":[0,0,0],"two_butt":[0,0,0]"#));
    assert!(!placed(r#""two_palm":[0,0,0]"#));
    assert!(!placed(r#""two_butt":[0,0,0]"#));
    assert!(!placed(r#""muzzle":[0,0,0]"#));
}

#[test]
fn hold_points_are_written_into_points_and_removed_cleanly() {
    let text = br#"{"points": {"muzzle": [0, 1, 2], "two_hand": true}}"#;
    let original = Document::parse(text).unwrap();
    let mut doc = original.clone();
    assert_eq!(doc.point("two_palm"), None);
    doc.set_point("two_palm", Some([0.0, -0.3, -3.3]));
    doc.set_point("two_butt", Some([0.0, 0.625, 6.2]));
    let saved = Document::parse(&doc.to_bytes()).unwrap();
    assert_eq!(saved.point("two_palm"), Some([0.0, -0.3, -3.3]));
    assert_eq!(saved.point("two_butt"), Some([0.0, 0.63, 6.2]));
    assert!(saved.two_hand());
    assert!(saved.places_second_hand());
    doc.set_point("two_palm", None);
    doc.set_point("two_butt", None);
    assert_eq!(doc.to_bytes(), original.to_bytes());
}

#[test]
fn a_malformed_hold_point_is_read_as_not_set() {
    let doc = Document::parse(br#"{"points": {"two_butt": [1, 2]}}"#).unwrap();
    assert_eq!(doc.point("two_butt"), None);
}

#[test]
fn alternate_fire_starts_at_the_muzzle_and_removes_cleanly() {
    let original = Document::parse(br#"{"points": {"muzzle": [0, 1.5, -18.98]}}"#).unwrap();
    let mut doc = original.clone();
    assert!(!doc.has_cannon());
    assert_eq!(doc.default_muzzle2(), [0.0, 1.5, -18.98]);
    let start = doc.default_muzzle2();
    doc.set_point(equipment::MUZZLE2, Some(start));
    let saved = Document::parse(&doc.to_bytes()).unwrap();
    assert!(saved.has_cannon());
    assert_eq!(saved.point(equipment::MUZZLE2), Some([0.0, 1.5, -18.98]));
    // The main muzzle is untouched and the alternate-fire point keeps its two decimals.
    assert_eq!(saved.point("muzzle"), Some([0.0, 1.5, -18.98]));
    doc.set_point(equipment::MUZZLE2, Some([1.234, -0.004, 3.0]));
    let saved = Document::parse(&doc.to_bytes()).unwrap();
    assert_eq!(saved.point(equipment::MUZZLE2), Some([1.23, 0.0, 3.0]));
    doc.set_point(equipment::MUZZLE2, None);
    assert_eq!(doc.to_bytes(), original.to_bytes());

    // A gun without a usable main muzzle starts at the fallback, and the last point drops
    // the whole empty `points` object.
    let bare = Document::parse(b"{}").unwrap();
    assert_eq!(bare.default_muzzle2(), equipment::MUZZLE2_FALLBACK);
    let malformed = Document::parse(br#"{"points": {"muzzle": [1, 2]}}"#).unwrap();
    assert_eq!(malformed.default_muzzle2(), equipment::MUZZLE2_FALLBACK);
    let only = Document::parse(br#"{"points": {"muzzle2": [0, 1, -4]}}"#).unwrap();
    let mut doc = only.clone();
    assert!(doc.has_cannon());
    doc.set_point(equipment::MUZZLE2, None);
    assert_eq!(doc.to_bytes(), Document::parse(b"{}").unwrap().to_bytes());
}

#[test]
fn toggling_alternate_fire_changes_the_balance_score() {
    let limits = Limits::parse(&readme(), None).unwrap();
    let mut doc = Document::parse(br#"{"stats": {"dmg": 1.5}}"#).unwrap();
    let off = score(&doc, Kind::Gun, Some(&limits)).unwrap();
    doc.set_point("muzzle2", Some(doc.default_muzzle2()));
    let on = score(&doc, Kind::Gun, Some(&limits)).unwrap();
    assert!(on > off, "on {on} off {off}");
    doc.set_point("muzzle2", None);
    assert_eq!(score(&doc, Kind::Gun, Some(&limits)).unwrap(), off);
}

#[test]
fn calibre_is_a_number_for_digits_and_text_otherwise() {
    let original = Document::parse(br#"{"stats": {"dmg": 2}}"#).unwrap();
    let mut doc = original.clone();
    assert_eq!(doc.calibre(), None);
    doc.set_calibre(" 57 ");
    assert!(
        String::from_utf8(doc.to_bytes())
            .unwrap()
            .contains("\"calibre\": 57")
    );
    assert_eq!(doc.calibre().as_deref(), Some("57"));
    doc.set_calibre(".50 CALIBRE");
    assert_eq!(doc.calibre().as_deref(), Some(".50 CALI"));
    doc.set_calibre("");
    assert_eq!(doc.to_bytes(), original.to_bytes());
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
fn a_zip_entry_with_a_backslash_traversal_is_not_listed_or_readable() {
    let tmp = tempfile::tempdir().unwrap();
    let store_dir = tmp.path().join("store");
    fs::create_dir_all(&store_dir).unwrap();
    let zip_path = store_dir.join("evil.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, bytes) in [
        ("mod.json", manifest("evil").as_bytes()),
        ("data/equipment/guns/g.json", ORIGINAL),
        (
            "data/equipment/guns/..\\..\\evil.json",
            br#"{"name":"EVIL"}"# as &[u8],
        ),
    ] {
        z.start_file(name, opts).unwrap();
        z.write_all(bytes).unwrap();
    }
    z.finish().unwrap();
    let store = Store::new(&store_dir);
    let m = store
        .scan()
        .unwrap()
        .mods
        .into_iter()
        .find(|m| m.manifest.id == "evil")
        .unwrap();
    let found = equipment::items(&m).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].rel, GUN);

    let evil_rel = "data/equipment/guns/..\\..\\evil.json";
    let err = equipment::read(&m, evil_rel).unwrap_err();
    assert!(matches!(err, Error::UnsafePath { .. }), "{err}");

    let backups = Backups::new(tmp.path().join("backups"));
    let crafted = ItemRef {
        mod_id: "evil".into(),
        kind: Kind::Gun,
        rel: evil_rel.into(),
    };
    let err = backups
        .save(&m, &crafted, ORIGINAL, &with_rate(ORIGINAL, 2.0), &none())
        .unwrap_err();
    assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
    assert!(!tmp.path().join("evil.json").exists());
    assert_eq!(equipment::read(&m, GUN).unwrap(), ORIGINAL);
}

#[test]
fn folder_read_refuses_relative_paths_that_escape() {
    let f = fixture();
    let (m, _) = f.get("foldermod");
    for rel in [
        "../mod.json",
        "/etc/passwd",
        "C:\\outside.json",
        "data/../../x.json",
        "data\\\\x.json",
    ] {
        let err = equipment::read(&m, rel).unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{rel}: {err}");
    }
}

#[test]
fn a_junction_inside_a_folder_mod_is_not_followed_for_items_reads_or_saves() {
    let f = fixture();
    let outside = f.tmp.path().join("outside");
    fs::create_dir_all(outside.join("g")).unwrap();
    fs::write(outside.join("g/g.json"), r#"{"name":"OUTSIDE"}"#).unwrap();
    let folder = f.store.root().join("foldermod");
    fs::remove_dir_all(folder.join("data")).unwrap();
    junction::create(&outside, folder.join("data")).unwrap();
    let m = f
        .store
        .scan()
        .unwrap()
        .mods
        .into_iter()
        .find(|m| m.manifest.id == "foldermod")
        .unwrap();
    assert!(equipment::items(&m).unwrap().is_empty());
    let item = ItemRef {
        mod_id: "foldermod".into(),
        kind: Kind::Gun,
        rel: GUN.into(),
    };
    let err = f
        .backups
        .save(&m, &item, ORIGINAL, &with_rate(ORIGINAL, 9.0), &none())
        .unwrap_err();
    assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
    assert_eq!(
        fs::read_to_string(outside.join("g/g.json")).unwrap(),
        r#"{"name":"OUTSIDE"}"#
    );
}

#[test]
fn a_junction_at_the_guns_folder_is_not_followed() {
    let f = fixture();
    let outside = f.tmp.path().join("outside_guns");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("g.json"), r#"{"name":"OUTSIDE"}"#).unwrap();
    let guns = f.store.root().join("foldermod/data/equipment/guns");
    fs::remove_dir_all(&guns).unwrap();
    junction::create(&outside, &guns).unwrap();
    let m = f
        .store
        .scan()
        .unwrap()
        .mods
        .into_iter()
        .find(|m| m.manifest.id == "foldermod")
        .unwrap();
    assert!(equipment::items(&m).unwrap().is_empty());
    let err = equipment::read(&m, GUN).unwrap_err();
    assert!(matches!(err, Error::UnsafePath { .. }), "{err}");
    assert_eq!(
        fs::read_to_string(outside.join("g.json")).unwrap(),
        r#"{"name":"OUTSIDE"}"#
    );
}

#[test]
fn store_walk_skips_outside_files_behind_a_junction() {
    let f = fixture();
    let outside = f.tmp.path().join("outside_store");
    fs::create_dir_all(outside.join("nested")).unwrap();
    fs::write(outside.join("nested/secret.json"), "secret").unwrap();
    let folder = f.store.root().join("foldermod");
    junction::create(&outside, folder.join("data/outside")).unwrap();
    let m = f
        .store
        .scan()
        .unwrap()
        .mods
        .into_iter()
        .find(|m| m.manifest.id == "foldermod")
        .unwrap();
    let files = m.list_files().unwrap();
    assert!(
        !files.iter().any(|p| p.contains("secret.json")),
        "{files:?}"
    );
    assert!(files.contains(&GUN.to_string()), "{files:?}");
    assert_eq!(
        fs::read_to_string(outside.join("nested/secret.json")).unwrap(),
        "secret"
    );
}

#[test]
fn backup_writes_and_deletes_never_pass_through_a_junction() {
    let f = fixture();
    let (m, item) = f.get("foldermod");
    let outside = f.tmp.path().join("outside_backups");
    fs::create_dir_all(outside.join("data/equipment/guns")).unwrap();
    fs::write(
        outside.join("data/equipment/guns/g.json.orig"),
        "outside orig",
    )
    .unwrap();
    fs::write(outside.join("mod.json.orig"), "outside mod orig").unwrap();

    let backups_root = f.tmp.path().join("backups_junction");
    fs::create_dir_all(&backups_root).unwrap();
    junction::create(&outside, backups_root.join("foldermod")).unwrap();
    let backups = Backups::new(&backups_root);
    let edited = with_rate(ORIGINAL, 21.0);
    assert!(backups.save(&m, &item, ORIGINAL, &edited, &none()).is_err());
    assert!(backups.make_default(&item).is_err());
    assert!(backups.set_manifest(&m, &authored("Someone")).is_err());
    assert_eq!(
        fs::read_to_string(outside.join("data/equipment/guns/g.json.orig")).unwrap(),
        "outside orig"
    );
    assert_eq!(
        fs::read_to_string(outside.join("mod.json.orig")).unwrap(),
        "outside mod orig"
    );
    assert_eq!(equipment::read(&m, GUN).unwrap(), ORIGINAL);

    let root_link = f.tmp.path().join("backups_root_link");
    junction::create(&outside, &root_link).unwrap();
    let backups = Backups::new(&root_link);
    assert!(backups.save(&m, &item, ORIGINAL, &edited, &none()).is_err());
    assert!(backups.make_default(&item).is_err());
    assert!(backups.set_manifest(&m, &authored("Someone")).is_err());
    assert_eq!(
        fs::read_to_string(outside.join("data/equipment/guns/g.json.orig")).unwrap(),
        "outside orig"
    );
    assert_eq!(
        fs::read_to_string(outside.join("mod.json.orig")).unwrap(),
        "outside mod orig"
    );
}

#[test]
fn a_link_at_a_tmp_target_is_refused_and_outside_stays() {
    let f = fixture();
    let outside = f.tmp.path().join("outside_target");
    fs::write(&outside, "outside sentinel").unwrap();
    for id in ["foldermod", "zipmod"] {
        let (m, item) = f.get(id);
        let target = if m.is_dir() {
            m.path.join(GUN)
        } else {
            m.path.clone()
        };
        let mut tmp_os = target.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp_os);
        symlink_file(&outside, &tmp).unwrap();
        let edited = with_rate(ORIGINAL, 33.0);
        let err = f
            .backups
            .save(&m, &item, ORIGINAL, &edited, &none())
            .unwrap_err();
        assert!(matches!(err, Error::UnsafePath { .. }), "{id}: {err}");
        assert_eq!(fs::read_to_string(&outside).unwrap(), "outside sentinel");
        assert_eq!(equipment::read(&m, GUN).unwrap(), ORIGINAL);
        fs::remove_file(&tmp).unwrap();
    }
}

#[test]
fn unsafe_pending_sound_paths_are_not_written() {
    let f = fixture();
    let (m, item) = f.get("foldermod");
    let mut doc = Document::parse(ORIGINAL).unwrap();
    doc.set_sound("fire", "res://../escaped.wav");
    let edited = doc.to_bytes();
    let picked = PendingFiles::from([("../escaped.wav".to_string(), Arc::new(b"bad".to_vec()))]);
    f.backups
        .save(&m, &item, ORIGINAL, &edited, &picked)
        .unwrap();
    assert!(!f.tmp.path().join("escaped.wav").exists());
    assert!(!f.store.root().join("escaped.wav").exists());
    assert_eq!(equipment::read(&m, GUN).unwrap(), edited);
}

const GAME_GUN: &str = "data/equipment/guns/ak.json";
const GAME_GUN_PATCH: &str = "patches/foldermod/data/equipment/guns/ak.json";

/// A game folder whose modding kit has one gun.
fn game_with_kit(f: &Fixture, gun: &str) -> std::path::PathBuf {
    let game_dir = f.tmp.path().join("game");
    let file = game::modding_kit_files(&game_dir).join(GAME_GUN);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, gun).unwrap();
    game_dir
}

const KIT_GUN: &str = r#"{"name":"AK","model":"res://a.glb","points":{"muzzle":[0,1,-6],"muzzle2":[0,0,-5],"two_hand":true},"stats":{"rate":10}}"#;

fn open_patch(game_dir: &Path, m: &StoreMod, item: &ItemRef) -> (Vec<u8>, Document) {
    let game = equipment::game_files(game_dir)[item.target()].clone();
    let bytes = equipment::read(m, &item.rel).unwrap();
    let doc = Document::patched(game, &bytes).unwrap();
    (bytes, doc)
}

fn saved_json(f: &Fixture, m: &StoreMod, item: &ItemRef, opened: &[u8], doc: &Document) -> String {
    f.backups
        .save(m, item, opened, &doc.to_bytes(), &none())
        .unwrap();
    let bytes = equipment::read(m, &item.rel).unwrap();
    serde_json::from_slice::<serde_json::Value>(&bytes)
        .unwrap()
        .to_string()
}

fn stat(key: &str) -> &'static equipment::StatSpec {
    STATS.iter().find(|s| s.key == key).unwrap()
}

#[test]
fn a_patch_holds_only_what_differs_from_the_games_file_on_folder_and_zip_mods() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    for id in ["foldermod", "zipmod"] {
        let (m, _) = f.get(id);
        let item = equipment::add_patch(&m, GAME_GUN).unwrap();
        assert!(item.is_patch());
        assert_eq!(item.kind, Kind::Gun);
        let (opened, mut doc) = open_patch(&game_dir, &m, &item);
        assert!(doc.changes_nothing());
        assert_eq!(doc.text("name"), "AK");

        doc.set_stat(stat("dmg"), Some(1.8));
        assert_eq!(
            saved_json(&f, &m, &item, &opened, &doc),
            r#"{"stats":{"dmg":1.8}}"#
        );

        let (opened, mut doc) = open_patch(&game_dir, &m, &item);
        assert!(doc.is_set(&["stats", "dmg"]));
        assert_eq!(doc.stat("rate"), Some(10.0));
        doc.reset(&["stats", "dmg"]);
        assert_eq!(saved_json(&f, &m, &item, &opened, &doc), "{}");
    }
}

#[test]
fn a_value_set_back_to_the_games_leaves_the_patch() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    let (m, _) = f.get("foldermod");
    let item = equipment::add_patch(&m, GAME_GUN).unwrap();
    let (_, mut doc) = open_patch(&game_dir, &m, &item);

    doc.set_stat(stat("rate"), Some(12.0));
    doc.set_stat(stat("rate"), Some(10.0));
    doc.set_two_hand(false);
    doc.set_two_hand(true);
    doc.set_point("muzzle2", Some([1.0, 0.0, 0.0]));
    doc.set_point("muzzle2", Some([0.0, 0.0, -5.0]));
    assert!(doc.changes_nothing());

    // The game's file leaves `dmg` out, so the game's value is the default of the kit.
    doc.set_stat(stat("dmg"), Some(1.8));
    doc.drop_default(&["stats", "dmg"], |_| 2.0);
    assert!(doc.is_set(&["stats", "dmg"]));
    doc.set_stat(stat("dmg"), Some(2.0));
    doc.drop_default(&["stats", "dmg"], |_| 2.0);
    assert!(doc.changes_nothing());
}

#[test]
fn switching_off_what_the_games_file_has_writes_null_and_reset_takes_it_back() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    let (m, _) = f.get("foldermod");
    let item = equipment::add_patch(&m, GAME_GUN).unwrap();
    let (opened, mut doc) = open_patch(&game_dir, &m, &item);

    doc.set_point("muzzle2", None);
    doc.set_two_hand(false);
    assert!(!doc.has_cannon());
    assert!(!doc.two_hand());
    assert_eq!(
        saved_json(&f, &m, &item, &opened, &doc),
        r#"{"points":{"muzzle2":null,"two_hand":false}}"#
    );

    doc.reset(&["points", "muzzle2"]);
    doc.reset(&["points", "two_hand"]);
    assert!(doc.has_cannon());
    assert!(doc.changes_nothing());
}

#[test]
fn a_patch_keeps_the_keys_the_editor_does_not_know() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    let (m, _) = f.get("foldermod");
    let file = m.path.join(GAME_GUN_PATCH);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        r#"{"future":{"x":null},"about":null,"stats":{"new":3}}"#,
    )
    .unwrap();
    let item = equipment::add_patch(&m, GAME_GUN).unwrap();
    let (opened, mut doc) = open_patch(&game_dir, &m, &item);

    doc.set_stat(stat("dmg"), Some(3.0));
    assert_eq!(
        saved_json(&f, &m, &item, &opened, &doc),
        r#"{"future":{"x":null},"about":null,"stats":{"new":3,"dmg":3.0}}"#
    );
}

#[test]
fn adding_a_patch_the_mod_has_keeps_it() {
    let f = fixture();
    let (m, _) = f.get("foldermod");
    let file = m.path.join(GAME_GUN_PATCH);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, r#"{"name":"mine"}"#).unwrap();
    for target in [GAME_GUN, "data/equipment/guns/AK.json"] {
        let item = equipment::add_patch(&m, target).unwrap();
        assert_eq!(item.rel, GAME_GUN_PATCH);
    }
    assert_eq!(fs::read_to_string(file).unwrap(), r#"{"name":"mine"}"#);
    assert!(equipment::add_patch(&m, "data/../../x.json").is_err());
}

#[test]
fn a_patch_that_merges_records_by_id_is_read_as_a_plain_file() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    let game = equipment::game_files(&game_dir)[GAME_GUN].clone();
    let doc = Document::patched(game, br#"{"x":{"__merge_by_id":[]}}"#).unwrap();
    assert!(!doc.is_patch());
}

#[test]
fn only_the_guns_and_shields_in_the_kit_are_listed() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    let kit = game::modding_kit_files(&game_dir);
    for (rel, text) in [
        ("data/equipment/shields/s.json", "{}"),
        ("data/equipment/guns/broken.json", "not json"),
        ("data/equipment/guns/notes.txt", "{}"),
        ("data/equipment/racks/r.json", "{}"),
    ] {
        fs::create_dir_all(kit.join(rel).parent().unwrap()).unwrap();
        fs::write(kit.join(rel), text).unwrap();
    }
    let listed: Vec<String> = equipment::game_files(&game_dir).into_keys().collect();
    assert_eq!(listed, [GAME_GUN, "data/equipment/shields/s.json"]);
}

#[test]
fn a_new_mod_is_listed_and_a_taken_name_is_refused() {
    let f = fixture();
    let made = f.store.create(" My Gun! ").unwrap();
    assert_eq!(made.manifest.id, "my_gun");
    assert_eq!(made.manifest.name, "My Gun!");
    assert_eq!(made.manifest.game_version, "0.7");
    let listed = f.store.scan().unwrap().mods;
    assert!(listed.iter().any(|m| m.manifest.id == "my_gun"));

    for taken in ["my gun", "zipmod", "Modding_Kit", "  "] {
        assert!(f.store.create(taken).is_err(), "{taken:?}");
    }
    assert_eq!(f.store.create("銃").unwrap().manifest.id, "mod");
    assert_eq!(f.store.create("총").unwrap().manifest.id, "mod_2");
}

#[test]
fn two_mods_that_patch_the_same_key_are_reported_as_a_conflict() {
    let f = fixture();
    let game_dir = game_with_kit(&f, KIT_GUN);
    for (id, dmg) in [("foldermod", 1.8), ("zipmod", 3.0)] {
        let (m, _) = f.get(id);
        let item = equipment::add_patch(&m, GAME_GUN).unwrap();
        let (opened, mut doc) = open_patch(&game_dir, &m, &item);
        doc.set_stat(stat("dmg"), Some(dmg));
        saved_json(&f, &m, &item, &opened, &doc);
    }
    let mods = f.store.scan().unwrap().mods;
    let on: Vec<&StoreMod> = mods.iter().collect();
    let found = conflict::analyze(&on, &Default::default()).unwrap();
    let shown = format!("{found:?}");
    assert!(
        shown.contains("dmg") && shown.contains("ak.json"),
        "{shown}"
    );
}

#[test]
fn a_default_that_depends_on_the_hands_stays_in_the_patch() {
    let f = fixture();
    let game_dir = game_with_kit(&f, r#"{"name":"AK"}"#);
    let (m, _) = f.get("foldermod");
    let item = equipment::add_patch(&m, GAME_GUN).unwrap();
    let (_, mut doc) = open_patch(&game_dir, &m, &item);

    // The kit's default is 1.5 in one hand and 2.0 in two.
    let dmg = |two_hand: bool| if two_hand { 2.0 } else { 1.5 };
    doc.set_stat(stat("dmg"), Some(1.5));
    doc.drop_default(&["stats", "dmg"], dmg);
    let modes = equipment::Document::default_modes_for(false, None);
    doc.set_modes(Some(modes.clone()));
    doc.drop_default(&["modes"], |two_hand| {
        equipment::Document::default_modes_for(two_hand, None)
    });
    doc.set_two_hand(true);
    assert_eq!(doc.stat("dmg"), Some(1.5));
    assert_eq!(doc.modes(), Some(modes));
}

fn field(key: &str) -> &'static FieldSpec {
    FIELDS.iter().find(|spec| spec.key == key).unwrap()
}

fn gun(json: &str) -> Document {
    Document::parse(json.as_bytes()).unwrap()
}

fn gun_patch(game: &str, patch: &str) -> Document {
    let game: serde_json::Value = serde_json::from_str(game).unwrap();
    let game = Arc::new(game.as_object().unwrap().clone());
    Document::patched(game, patch.as_bytes()).unwrap()
}

fn written(doc: &Document) -> serde_json::Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

#[test]
fn picking_a_kind_writes_the_block_and_round_with_nothing_set_leaves_none() {
    for mut doc in [gun("{}"), gun_patch(r#"{"name":"G"}"#, "{}")] {
        let opened = doc.clone();
        doc.set_projectile_kind(ProjectileKind::Missile);
        assert_eq!(
            written(&doc),
            serde_json::json!({"projectile":{"kind":"missile"}})
        );
        doc.set_projectile_kind(ProjectileKind::Round);
        assert_eq!(written(&doc), serde_json::json!({}));
        assert!(doc == opened);
    }
}

#[test]
fn settings_of_another_kind_leave_the_save_and_come_back_with_their_kind() {
    for mut doc in [gun("{}"), gun_patch(r#"{"name":"G"}"#, "{}")] {
        doc.set_projectile_kind(ProjectileKind::Explosive);
        doc.set_field_number(field("radius"), 12.0, None);
        let typed = written(&doc);
        for away in [ProjectileKind::Beam, ProjectileKind::Round] {
            doc.set_projectile_kind(away);
            assert_eq!(written(&doc)["projectile"].get("radius"), None);
            doc.set_projectile_kind(ProjectileKind::Explosive);
            assert_eq!(written(&doc), typed);
        }
    }
}

#[test]
fn a_typed_speed_is_held_to_the_kinds_top_and_a_carried_one_is_kept() {
    let mut doc = gun("{}");
    for (kind, held) in [
        (ProjectileKind::Missile, 600),
        (ProjectileKind::Explosive, 1600),
    ] {
        doc.set_projectile_kind(kind);
        doc.set_field_number(field("speed"), 2000.0, None);
        assert_eq!(written(&doc)["projectile"]["speed"], held);
    }
    doc.set_field_number(field("speed"), 1200.0, None);
    doc.set_projectile_kind(ProjectileKind::Missile);
    assert_eq!(written(&doc)["projectile"]["speed"], 1200);
}

#[test]
fn an_unknown_kind_and_unknown_projectile_keys_survive_other_edits() {
    let block = r#"{"kind":"plasma","model":"res://p.glb","radius":3,"lock":{"x":1}}"#;
    let mut doc = gun(&format!(r#"{{"projectile":{block}}}"#));
    assert_eq!(doc.projectile_kind(), None);
    assert_eq!(doc.projectile_kind_word(), "plasma");
    doc.set_text("name", "New");
    let kept: serde_json::Value = serde_json::from_str(block).unwrap();
    assert_eq!(written(&doc)["projectile"], kept);
    doc.set_projectile_kind(ProjectileKind::Beam);
    assert_eq!(
        written(&doc)["projectile"],
        serde_json::json!({"kind":"beam","model":"res://p.glb","lock":{"x":1}})
    );
}

#[test]
fn a_block_that_is_not_an_object_is_replaced_once_a_kind_is_picked() {
    let mut doc = gun(r#"{"projectile":5}"#);
    assert_eq!(doc.projectile_kind(), None);
    doc.set_projectile_kind(ProjectileKind::Round);
    assert_eq!(written(&doc), serde_json::json!({}));
}

#[test]
fn a_tracer_colour_is_read_in_each_form_and_keeps_its_alpha() {
    for (color, read) in [
        ("[1.0,0.0,0.2]", Some([255, 0, 51])),
        ("[1.0,0.0,0.2,0.5]", Some([255, 0, 51])),
        ("\"#ff0033\"", Some([255, 0, 51])),
        ("\"red\"", None),
        ("[1.0]", None),
    ] {
        let doc = gun(&format!(
            r#"{{"projectile":{{"tracer":{{"color":{color}}}}}}}"#
        ));
        assert_eq!(doc.tracer_color(), read, "{color}");
    }
    let mut doc = gun(r#"{"projectile":{"tracer":{"color":[0,0,0,0.5]}}}"#);
    doc.set_tracer_color([255, 0, 51]);
    assert_eq!(
        written(&doc)["projectile"]["tracer"]["color"],
        serde_json::json!([1.0, 0.0, 0.2, 0.5])
    );
}

#[test]
fn a_patch_writes_only_the_picked_tracer_colour_and_reset_empties_it() {
    let game = r#"{"projectile":{"tracer":{"width":2}}}"#;
    let mut doc = gun_patch(game, "{}");
    let color = ["projectile", "tracer", "color"];
    doc.set_tracer_color([255, 255, 255]);
    assert!(doc.is_set(&color));
    assert_eq!(
        written(&doc),
        serde_json::json!({"projectile":{"tracer":{"color":[1.0,1.0,1.0]}}})
    );
    doc.reset(&color);
    assert!(!doc.is_set(&color));
    assert_eq!(written(&doc), serde_json::json!({}));
}

#[test]
fn resetting_a_patched_projectile_model_returns_it_and_its_size_to_the_game() {
    let game = r#"{"projectile":{"model":"res://game.tscn","model_scale":2}}"#;
    let patch = r#"{"projectile":{"model":"res://mine.tscn","model_scale":3}}"#;
    let mut doc = gun_patch(game, patch);
    doc.reset_model(ModelSlot::Projectile);
    assert_eq!(written(&doc), serde_json::json!({}));
}

#[test]
fn a_patch_that_removes_an_outer_key_counts_as_setting_what_was_in_it() {
    let game = r#"{"projectile":{"tracer":{"width":2}}}"#;
    let mut doc = gun_patch(game, r#"{"projectile":{"tracer":null}}"#);
    let width = ["projectile", "tracer", "width"];
    assert!(doc.is_set(&width));
    doc.reset(&width);
    assert_eq!(written(&doc), serde_json::json!({}));
}

#[test]
fn a_patch_over_a_games_kind_writes_null_for_round_and_reset_returns_the_games() {
    let mut doc = gun_patch(r#"{"projectile":{"kind":"beam"}}"#, "{}");
    doc.set_projectile_kind(ProjectileKind::Round);
    assert_eq!(
        written(&doc),
        serde_json::json!({"projectile":{"kind":null}})
    );
    assert_eq!(doc.projectile_kind(), Some(ProjectileKind::Round));
    doc.reset_projectile_kind();
    assert_eq!(written(&doc), serde_json::json!({}));
    assert_eq!(doc.projectile_kind(), Some(ProjectileKind::Beam));
}

fn lock_field(key: &str) -> &'static FieldSpec {
    LOCK_FIELDS.iter().find(|spec| spec.key == key).unwrap()
}

fn set_every_lock_setting(doc: &mut Document) {
    for (key, value) in [
        ("time_s", 0.75),
        ("lock_range", 2000.0),
        ("lock_cone", 20.0),
        ("max_locks", 8.0),
        ("per_target", 3.0),
        ("drop_s", 1.5),
    ] {
        doc.set_field_number(lock_field(key), value, None);
    }
    doc.set_field_flag(lock_field("tones"), false);
    doc.move_target(0, 1);
}

#[test]
fn lock_settings_are_saved_in_the_lock_block_and_range_and_cone_in_projectile() {
    let mut doc = gun(r#"{"projectile":{"kind":"missile"}}"#);
    set_every_lock_setting(&mut doc);
    let saved = String::from_utf8(doc.to_bytes()).unwrap();
    assert!(saved.contains("\"max_locks\": 8,"), "{saved}");
    assert_eq!(
        written(&doc),
        serde_json::json!({
            "projectile": {"kind": "missile", "lock_range": 2000, "lock_cone": 20.0},
            "lock": {
                "time_s": 0.75, "max_locks": 8, "per_target": 3, "drop_s": 1.5, "tones": false,
                "priority": ["destroyer", "tsf", "grappler", "laser", "tank", "warrior"]
            }
        })
    );
}

#[test]
fn moving_a_target_writes_the_whole_order_and_keeps_an_unknown_class() {
    let mut doc = gun(r#"{"lock":{"priority":["fort","laser"]}}"#);
    doc.move_target(0, 1);
    assert_eq!(
        written(&doc)["lock"]["priority"],
        serde_json::json!([
            "laser",
            "fort",
            "tsf",
            "destroyer",
            "grappler",
            "tank",
            "warrior"
        ])
    );
}

#[test]
fn lock_settings_leave_the_save_of_another_kind_and_come_back_with_missile() {
    let missile = r#"{"projectile":{"kind":"missile"}}"#;
    for mut doc in [gun(missile), gun_patch(missile, "{}")] {
        set_every_lock_setting(&mut doc);
        let typed = doc.to_bytes();
        doc.set_projectile_kind(ProjectileKind::Explosive);
        let away = written(&doc);
        assert_eq!(away.get("lock"), None);
        assert_eq!(away["projectile"], serde_json::json!({"kind":"explosive"}));
        doc.set_projectile_kind(ProjectileKind::Missile);
        assert_eq!(doc.to_bytes(), typed);
    }
}

#[test]
fn an_unknown_lock_key_survives_a_save_and_a_kind_switch() {
    let mut doc = gun(r#"{"projectile":{"kind":"missile"},"lock":{"time_s":1,"future":2}}"#);
    doc.set_projectile_kind(ProjectileKind::Round);
    assert_eq!(written(&doc)["lock"], serde_json::json!({"future":2}));
    doc.set_projectile_kind(ProjectileKind::Missile);
    assert_eq!(
        written(&doc)["lock"],
        serde_json::json!({"future":2,"time_s":1})
    );
}

#[test]
fn a_patch_writes_only_the_changed_lock_key_and_the_default_order_leaves_it() {
    let game = r#"{"projectile":{"kind":"missile"}}"#;
    let mut doc = gun_patch(game, "{}");
    doc.set_field_number(lock_field("drop_s"), 2.0, None);
    assert_eq!(written(&doc), serde_json::json!({"lock":{"drop_s":2.0}}));
    doc.reset(&lock_field("drop_s").path());
    assert_eq!(written(&doc), serde_json::json!({}));
    doc.move_target(0, 1);
    assert!(doc.is_set(PRIORITY));
    doc.move_target(0, 1);
    assert_eq!(doc.target_order(), TARGET_CLASSES);
    assert_eq!(written(&doc), serde_json::json!({}));
}

#[test]
fn the_references_lock_ranges_and_defaults_are_used() {
    let stated = reference(
        r#"{"key":"lock.time_s","min":0.05,"max":5,"default":0.4},
           {"key":"projectile.lock_range","min":100,"max":3000,"default":1500}"#,
        "",
    );
    let game_dir = kit(Some(&stated));
    let limits = Limits::for_game(game_dir.path()).unwrap();
    let time = limits.projectile("time_s").unwrap();
    assert_eq!(time.range, Some(0.05..=5.0));
    assert_eq!(time.default, Some(0.4.into()));
    let range = limits.projectile("lock_range").unwrap();
    assert_eq!(range.range, Some(100.0..=3000.0));
}

#[test]
fn the_references_projectile_ranges_and_defaults_are_used() {
    let stated = reference(
        r#"{"key":"projectile.speed","min":30,"max":900},
           {"key":"projectile.tracer.width","min":0.2,"max":5,"default":1}"#,
        "",
    );
    let game_dir = kit(Some(&stated));
    let limits = Limits::for_game(game_dir.path()).unwrap();
    let width = limits.projectile("tracer.width").unwrap();
    assert_eq!(width.range, Some(0.2..=5.0));
    assert_eq!(width.default, Some(1.into()));
    let mut doc = gun("{}");
    doc.set_field_number(field("speed"), 2000.0, Some(&limits));
    assert_eq!(written(&doc)["projectile"]["speed"], 900);
}

#[test]
fn a_replacement_goes_into_folder_and_zip_mods_and_keeps_the_first_original() {
    let f = fixture();
    for id in ["foldermod", "zipmod"] {
        let (m, item) = f.get(id);
        let rel = "assets/textures/a.png";
        for bytes in [&b"first"[..], b"second", b"third"] {
            equipment::replace_file(&m, rel, bytes.to_vec(), &f.backups).unwrap();
        }
        assert_eq!(equipment::read_media(&m, rel).unwrap(), b"third", "{id}");
        assert_eq!(equipment::read(&m, &item.rel).unwrap(), ORIGINAL, "{id}");
        let original = f.tmp.path().join(format!("backups/{id}/{rel}.orig"));
        assert_eq!(fs::read(original).unwrap(), b"first", "{id}");
    }
}

#[test]
fn a_plain_file_is_refused_where_the_mod_has_a_godot_export() {
    let f = fixture();
    let (m, _) = f.get("foldermod");
    let export = m.path.join("assets/a.png.import");
    fs::create_dir_all(export.parent().unwrap()).unwrap();
    fs::write(export, b"[remap]").unwrap();
    let refused = equipment::replace_file(&m, "assets/a.png", b"png".to_vec(), &f.backups);
    assert!(refused.is_err());
    assert!(!m.path.join("assets/a.png").exists());
}

fn spec(fields: &'static [FieldSpec], key: &str) -> &'static FieldSpec {
    fields.iter().find(|spec| spec.key == key).unwrap()
}

fn saved(doc: &Document) -> serde_json::Value {
    serde_json::from_slice(&doc.to_bytes()).unwrap()
}

#[test]
fn a_racks_values_land_at_their_keys_and_unknown_keys_stay() {
    let file = br#"{"name":"R","future":{"x":1},"projectile":{"trail":2},"lock":{"tones":true}}"#;
    let mut doc = Document::parse_rack(file).unwrap();
    for (key, value) in [("missiles", 8.0), ("salvo", 3.0), ("salvo_gap", 0.5)] {
        doc.set_field_number(spec(RACK_FIELDS, key), value, None);
    }
    doc.set_muzzle(Some([0.0, 0.25, -1.7]));
    doc.set_field_number(spec(FIELDS, "turn"), 90.0, None);
    doc.set_field_number(spec(LOCK_FIELDS, "time_s"), 0.8, None);

    assert_eq!(
        saved(&doc),
        serde_json::json!({
            "name": "R",
            "future": {"x": 1},
            "missiles": 8,
            "salvo": 3,
            "salvo_gap": 0.5,
            "muzzle": [0.0, 0.25, -1.7],
            "projectile": {"trail": 2, "turn": 90},
            "lock": {"tones": true, "time_s": 0.8},
        })
    );
    assert_eq!(doc.muzzle(), Some([0.0, 0.25, -1.7]));
}

#[test]
fn a_rack_that_names_no_kind_fires_missiles_and_gets_its_lock_back_from_rockets() {
    let file = br#"{"name":"R","lock":{"time_s":0.8}}"#;
    let mut doc = Document::parse_rack(file).unwrap();
    doc.set_field_number(spec(LOCK_FIELDS, "lock_range"), 900.0, None);
    doc.set_field_number(spec(LOCK_FIELDS, "lock_cone"), 5.0, None);
    assert_eq!(doc.projectile_kind(), Some(ProjectileKind::Missile));
    let missile = doc.to_bytes();

    doc.set_projectile_kind(ProjectileKind::Explosive);
    assert_eq!(
        saved(&doc),
        serde_json::json!({"name": "R", "projectile": {"kind": "explosive"}})
    );
    doc.set_projectile_kind(ProjectileKind::Missile);
    assert_eq!(
        saved(&doc),
        serde_json::from_slice::<serde_json::Value>(&missile).unwrap()
    );
    assert!(!String::from_utf8(doc.to_bytes()).unwrap().contains("kind"));
}

#[test]
fn a_kind_a_rack_cannot_fire_is_unknown_until_one_is_picked() {
    let mut doc = Document::parse_rack(br#"{"projectile":{"kind":"beam"}}"#).unwrap();
    assert_eq!(doc.projectile_kind(), None);
    assert_eq!(doc.projectile_kind_word(), "beam");
    doc.set_projectile_kind(ProjectileKind::Missile);
    assert_eq!(saved(&doc), serde_json::json!({}));
}

#[test]
fn a_racks_limits_come_from_the_reference() {
    let json = r#"{"format":1,"files":[{"path":"data/equipment/racks/<id>.json","title":"Racks","keys":[
        {"key":"missiles","default":4,"min":1,"max":24},
        {"key":"muzzle","min":-50,"max":50}]}]}"#;
    let dir = kit(Some(json));
    let limits = Limits::for_game(dir.path()).unwrap();
    let missiles = limits.projectile("missiles").unwrap();
    assert_eq!(missiles.range, Some(1.0..=24.0));
    assert_eq!(missiles.default, Some(4.into()));
    assert_eq!(limits.muzzle, Some(-50.0..=50.0));
}

#[test]
fn rack_mounts_come_from_a_machine_file_a_patch_or_a_custom_machine() {
    let mounts = r#"{"pauldron_mounts":[{"side":"right","offset":[0.9,1.3,0.4]}]}"#;
    for rel in [
        "data/tsf_stats/f4.json",
        "patches/kinds/data/tsf_stats/f4.json",
        "tsf/mine/tsf.json",
    ] {
        for zipped in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let m = kinds_mod(t.path(), zipped, &[(rel, mounts)]);
            assert!(equipment::gives_rack_mounts(&m), "{rel} zipped={zipped}");
        }
    }
    let t = tempfile::tempdir().unwrap();
    let none = kinds_mod(
        t.path(),
        false,
        &[
            ("data/tsf_stats/a.json", r#"{"pauldron_mounts":[]}"#),
            (
                "data/tsf_stats/b.json",
                r#"{"pauldron_mounts":[{"side":"top"}]}"#,
            ),
            ("data/tsf_stats/c.json", "not json"),
            // Mounts the game leaves out.
            (
                "data/tsf_stats/d.json",
                r#"{"pauldron_mounts":[{"side":"left","offset":[10.5,0,0]}]}"#,
            ),
            (
                "data/tsf_stats/e.json",
                r#"{"pauldron_mounts":[{"side":"left","rot":[0,0]}]}"#,
            ),
            ("data/equipment/racks/r.json", mounts),
            ("tsf/tsf.json", mounts),
        ],
    );
    assert!(!equipment::gives_rack_mounts(&none));
}
