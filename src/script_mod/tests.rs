use zip::write::{SimpleFileOptions, ZipWriter};

use super::*;
use crate::package;
use crate::store::Store;
use crate::store::testutil::make_zip;

const TODAY: &str = "2026-12-29";

fn put(path: &Path, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn zip_of(path: &Path, files: &[(&str, &str)]) -> PathBuf {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    path.to_path_buf()
}

fn contents(path: &Path) -> Contents {
    inspect(path).unwrap().contents().unwrap().clone()
}

fn refusal(path: &Path) -> Refusal {
    match inspect(path).map(drop) {
        Err(Problem::Refused(refusal)) => refusal,
        other => panic!("{other:?}"),
    }
}

fn stage(path: &Path, library: &Library) -> Staged {
    let package = inspect(path).unwrap();
    package
        .stage(library, |_| None, |_, _| true)
        .unwrap()
        .unwrap()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    store::walk(dir, "", &mut files).unwrap();
    files.sort();
    files
}

const CFG: &str = "[autoload]\nBoot=\"*res://Pack/Boot.gd\"\n";

#[test]
fn a_package_is_read_whatever_wraps_it() {
    let t = tempfile::tempdir().unwrap();
    for (n, wrapper, usable) in [
        (0, "", true),
        (1, "a/", true),
        (2, "a/b/", true),
        (3, "a/b/c/", false),
    ] {
        let cfg = format!("{wrapper}override.cfg");
        let boot = format!("{wrapper}Pack/Boot.gd");
        let zip = zip_of(
            &t.path().join(format!("{n}.zip")),
            &[(&cfg, CFG), (&boot, "extends Node")],
        );
        if !usable {
            assert_eq!(refusal(&zip), Refusal::NoScript);
            continue;
        }
        let read = contents(&zip);
        assert_eq!(read.settings[0].path, "autoload/Boot");
        assert_eq!(read.linked.folders, BTreeSet::from(["Pack".to_owned()]));
        assert_eq!(read.scripts, ["Pack/Boot.gd"]);
        assert!(read.missing.is_empty() && read.found_in.is_none());
    }
}

#[test]
fn a_folder_reads_like_its_zip() {
    let t = tempfile::tempdir().unwrap();
    let files = [
        ("override.cfg", CFG),
        ("Pack/Boot.gd", "load(\"res://Pack/gone.gd\")"),
        ("Pack/run.bat", "x"),
        ("notes.txt", "x"),
    ];
    let zip = zip_of(&t.path().join("Pack 1.2.zip"), &files);
    let folder = t.path().join("Pack 1.2");
    for (name, body) in files {
        put(&folder.join(name), body);
    }
    assert_eq!(contents(&zip), contents(&folder));

    let zips = Library::new(t.path().join("zips"));
    let folders = Library::new(t.path().join("folders"));
    let from_zip = zips.add(&stage(&zip, &zips), None, TODAY).unwrap().0;
    let from_folder = folders
        .add(&stage(&folder, &folders), None, TODAY)
        .unwrap()
        .0;
    assert_eq!(
        from_zip.versions[0].record.files,
        from_folder.versions[0].record.files
    );
}

#[test]
fn without_an_override_file_the_line_comes_from_the_text_files() {
    let t = tempfile::tempdir().unwrap();
    let readme = "1. Run Install.bat, or add Cam=\"res://Cam/Main.gd\" under [autoload].\n\
                  Another mod has Other=\"res://Other/Main.gd\".\n";
    // The one folder is what the script's path starts with, so it is not a wrapper.
    let zip = zip_of(
        &t.path().join("cam.zip"),
        &[
            ("Cam/Main.gd", "x"),
            ("Cam/Install.bat", "Bat=\"res://Cam/Main.gd\""),
            ("Cam/README.txt", readme),
        ],
    );
    let read = contents(&zip);
    assert_eq!(
        read.settings,
        [Setting {
            path: "autoload/Cam".into(),
            value: "\"res://Cam/Main.gd\"".into()
        }]
    );
    assert_eq!(read.found_in.as_deref(), Some("Cam/README.txt"));
    assert_eq!(read.left_out, ["Cam/Install.bat"]);

    let only_bat = zip_of(
        &t.path().join("bat.zip"),
        &[
            ("Cam/Main.gd", "const Cam = \"res://Cam/Main.gd\""),
            ("Cam/Install.bat", "Cam=\"res://Cam/Main.gd\""),
        ],
    );
    assert_eq!(refusal(&only_bat), Refusal::NoScript);
}

#[test]
fn a_backslash_between_folders_is_read_as_a_slash() {
    let t = tempfile::tempdir().unwrap();
    let zip = zip_of(
        &t.path().join("a.zip"),
        &[("override.cfg", CFG), ("Pack/Boot.gd", "x")],
    );
    let swap = |from: &[u8], to: &[u8]| {
        let mut bytes = fs::read(&zip).unwrap();
        while let Some(at) = bytes.windows(from.len()).position(|w| w == from) {
            bytes[at..at + to.len()].copy_from_slice(to);
        }
        fs::write(&zip, bytes).unwrap();
    };
    swap(b"Pack/Boot.gd", b"Pack\\Boot.gd");
    assert_eq!(contents(&zip).scripts, ["Pack/Boot.gd"]);
    swap(b"Pack\\Boot.gd", b"..\\..\\Boo.gd");
    assert_eq!(refusal(&zip), Refusal::UnsafeName("../../Boo.gd".into()));
}

#[test]
fn names_that_can_not_be_written_are_refused() {
    let t = tempfile::tempdir().unwrap();
    for (n, name) in [
        "../a.gd",
        "C:/a.gd",
        "Pack/nul.gd",
        "pack/x.gd",
        "Pack/a?.gd",
    ]
    .into_iter()
    .enumerate()
    {
        let zip = zip_of(
            &t.path().join(format!("{n}.zip")),
            &[("override.cfg", CFG), ("Pack/Boot.gd", "x"), (name, "x")],
        );
        assert_eq!(refusal(&zip), Refusal::UnsafeName(name.into()));
    }
}

#[test]
fn programs_and_the_games_own_folders_are_left_out_and_named() {
    let t = tempfile::tempdir().unwrap();
    let zip = zip_of(
        &t.path().join("a.zip"),
        &[
            ("override.cfg", CFG),
            ("Pack/Boot.gd", "x"),
            ("Pack/tool.exe", "kept, as a script may need it"),
            ("Pack/deep/run.CMD", "x"),
            ("Loose.gd", "x"),
            ("Weapons.csv", "x"),
            ("NDIV.pck", "x"),
            ("hook.dll", "x"),
            ("Custom_Pilots/a.glb", "x"),
            ("Custom_Pilots/b.glb", "x"),
        ],
    );
    let read = contents(&zip);
    assert_eq!(
        read.left_out,
        ["Custom_Pilots", "NDIV.pck", "Pack/deep/run.CMD", "hook.dll"]
    );
    assert_eq!(read.linked.files, BTreeSet::from(["Loose.gd".to_owned()]));

    let library = Library::new(t.path().join("library"));
    let added = library.add(&stage(&zip, &library), None, TODAY).unwrap().0;
    assert_eq!(
        listing(&added.versions[0].files_dir()),
        [
            "Loose.gd",
            "Pack/Boot.gd",
            "Pack/tool.exe",
            "Weapons.csv",
            "override.cfg"
        ]
    );
    assert_eq!(added.versions[0].linked(), read.linked);
}

#[test]
fn scripts_are_followed_and_the_missing_ones_named() {
    let t = tempfile::tempdir().unwrap();
    let cfg = "[autoload]\nBoot=\"*res://Pack/Boot.gd\"\nGone=\"res://Pack/Gone.gd\"\n";
    let boot = "var a = load(\"res://Pack/ui/Panel.tscn\")\n\
                var b = preload('sub/Near.gd')\n\
                # load(\"res://Pack/old.gd\")\n\
                var c = load(\"res://Pack/%s.gd\" % name)\n\
                var d = load(\"res://scenes/game_own.tscn\")\n";
    let panel = "[ext_resource type=\"Script\" path=\"res://Pack/ui/panel.gd\" id=\"1\"]\n\
                 [ext_resource type=\"Script\" path=\"res://Pack/ui/lost.gd\" id=\"2\"]\n";
    let zip = zip_of(
        &t.path().join("a.zip"),
        &[
            ("override.cfg", cfg),
            ("Pack/Boot.gd", boot),
            ("Pack/sub/Near.gd", "load(\"../Up.gd\")"),
            ("Pack/Up.gd", "load(\"res://Pack/Boot.gd\")"),
            ("Pack/ui/Panel.tscn", panel),
            ("Pack/ui/Panel.gd", "x"),
            ("Pack/unused.gd", "x"),
        ],
    );
    let read = contents(&zip);
    assert_eq!(
        read.scripts,
        [
            "Pack/Boot.gd",
            "Pack/Up.gd",
            "Pack/sub/Near.gd",
            "Pack/ui/Panel.gd",
            "Pack/ui/Panel.tscn"
        ]
    );
    assert_eq!(
        read.missing,
        ["res://Pack/Gone.gd", "res://Pack/ui/lost.gd"]
    );
}

#[test]
fn settings_that_can_not_be_used_refuse_the_package() {
    let t = tempfile::tempdir().unwrap();
    for (n, cfg, want) in [
        (
            1,
            "[input]\nfire={\n}\n",
            Refusal::Settings(block::Refusal::NotPlain { line: 2 }),
        ),
        (2, "; nothing\n", Refusal::NoSettings),
    ] {
        let zip = zip_of(
            &t.path().join(format!("{n}.zip")),
            &[("override.cfg", cfg), ("Pack/Boot.gd", "x")],
        );
        assert_eq!(refusal(&zip), want);
    }
}

#[test]
fn bundled_mods_are_set_apart_for_the_mods_folder() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Pack");
    put(&dir.join("override.cfg"), CFG);
    put(&dir.join("Pack/Boot.gd"), "x");
    let json = r#"{"id":"loose","name":"Loose","version":"2.0"}"#;
    put(&dir.join("loose/mod.json"), json);
    fs::create_dir(dir.join("mods")).unwrap();
    make_zip(&dir.join("mods/gun.zip"), "gun", &[]);

    let library = Library::new(t.path().join("library"));
    let staged = stage(&dir, &library);
    let mods = package::read(&Store::new(t.path().join("store")), staged.bundled_dir());
    let mods = mods.unwrap().unwrap();
    assert_eq!(mods.new.len(), 2);
    assert!(!mods.has_scripts && mods.unreadable.is_empty());

    let added = library.add(&staged, None, TODAY).unwrap().0;
    let record = &added.versions[0].record;
    let ids: Vec<&str> = record.bundled.keys().map(String::as_str).collect();
    assert_eq!(ids, ["gun", "loose"]);
    assert_eq!(record.bundled["loose"], "2.0");
    let kept: Vec<&String> = record.files.keys().collect();
    assert_eq!(kept, ["Pack/Boot.gd", "override.cfg"]);
}

#[test]
fn a_package_of_ordinary_mods_alone_has_no_scripts_to_add() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("Bundle/inner");
    fs::create_dir_all(dir.join("mods")).unwrap();
    make_zip(&dir.join("mods/gun.zip"), "gun", &[]);
    put(&dir.join("readme.txt"), "x");
    let package = inspect(&t.path().join("Bundle")).unwrap();
    assert!(package.contents().is_none());

    let library = Library::new(t.path().join("library"));
    let staged = package.stage(&library, |_| None, |_, _| true);
    let staged = staged.unwrap().unwrap();
    let store = Store::new(t.path().join("store"));
    let mods = package::read(&store, staged.bundled_dir()).unwrap();
    assert_eq!(mods.unwrap().new.len(), 1);
    drop(staged);
    assert!(!t.path().join("library").exists());

    put(&dir.join("Boot.gd"), "x");
    assert_eq!(refusal(&t.path().join("Bundle")), Refusal::NoScript);
}

fn version(dir: &Path, file: &str, names: &[&str], folders: &[&str]) -> PathBuf {
    let mut cfg = "[autoload]\n".to_owned();
    for name in names {
        cfg += &format!("{name}=\"res://{}/{name}.gd\"\n", folders[0]);
    }
    let mut files = vec![("override.cfg".to_owned(), cfg)];
    files.extend(
        names
            .iter()
            .map(|n| (format!("{}/{n}.gd", folders[0]), file.into())),
    );
    files.extend(folders.iter().map(|f| (format!("{f}/x.txt"), file.into())));
    files.push(("custom_pilots/a.txt".into(), "x".into()));
    let files: Vec<_> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    zip_of(&dir.join(file), &files)
}

#[test]
fn an_update_shares_an_autoload_name_or_half_of_the_folders() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    let old = version(t.path(), "Tree v1.0.zip", &["Tree"], &["A", "B"]);
    library.add(&stage(&old, &library), None, TODAY).unwrap();
    let mods = library.scan().unwrap().0;
    for (n, names, folders, update) in [
        (0, ["Tree"], &["New"][..], true),
        (1, ["Other"], &["a", "C"], true),
        (2, ["Other"], &["A", "C", "D"], false),
        (3, ["Other"], &["C"], false),
    ] {
        let new = version(t.path(), &format!("{n}.zip"), &names, folders);
        assert_eq!(updated_by(&mods, &contents(&new)).is_some(), update, "{n}");
    }
    let bare = zip_of(
        &t.path().join("bare.zip"),
        &[
            ("override.cfg", "[autoload]\nBare=\"res://Bare.gd\"\n"),
            ("Bare.gd", "x"),
        ],
    );
    assert!(updated_by(&mods, &contents(&bare)).is_none());
}

fn loader_package(dir: &Path, file: &str, folder: &str) -> PathBuf {
    let boot = format!("{folder}/boot.gd");
    zip_of(
        &dir.join(file),
        &[
            (
                "override.cfg",
                "[autoload]\nXinbaModules=\"res://XinbaModules.gd\"\n",
            ),
            ("XinbaModules.gd", file),
            (&boot, "x"),
        ],
    )
}

#[test]
fn the_best_match_wins_over_the_first() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    for (file, folder) in [
        ("DIV_0713_TECH TREE_v4.2.0.zip", "NDIV_Loadouts"),
        ("LASER REWORK_v24.zip", "NDIV_Optics"),
    ] {
        let zip = loader_package(t.path(), file, folder);
        library.add(&stage(&zip, &library), None, TODAY).unwrap();
    }
    let mods = library.scan().unwrap().0;
    let later = loader_package(t.path(), "LASER REWORK_v25.zip", "NDIV_Optics");
    let found = updated_by(&mods, &contents(&later)).map(|m| m.installed.id.as_str());
    assert_eq!(found, Some("laser_rework"));
}

#[test]
fn a_shared_loader_alone_is_a_weak_match() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    let tree = loader_package(
        t.path(),
        "DIV_0713_TECH TREE_v4.1.8_Full.zip",
        "NDIV_Loadouts",
    );
    library.add(&stage(&tree, &library), None, TODAY).unwrap();
    let mods = library.scan().unwrap().0;
    for (file, folder, strength) in [
        ("LASER REWORK_v24.zip", "NDIV_Optics", Strength::LoaderOnly),
        // The title alone, and a folder alone, are enough.
        (
            "NDIV_0714_Tech-Tree_v4.2.0_R3.zip",
            "Other",
            Strength::Strong,
        ),
        ("Else_v1.0.zip", "NDIV_Loadouts", Strength::Strong),
    ] {
        let new = loader_package(t.path(), file, folder);
        let found = updated_by(&mods, &contents(&new)).map(|m| m.strength);
        assert_eq!(found, Some(strength), "{file}");
    }
}

#[test]
fn versions_are_kept_side_by_side_and_only_once() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    let add = |file: &str, of: Option<&str>| {
        let zip = version(t.path(), file, &["Tree"], &["A"]);
        let added = library.add(&stage(&zip, &library), of, TODAY);
        added.map(|(m, _)| m)
    };
    assert_eq!(
        add("Tech Tree v1.9 Full.zip", None).unwrap().id,
        "tech_tree_full"
    );
    let id = Some("tech_tree_full");
    let releases = |m: &ScriptMod| -> Vec<String> {
        m.versions
            .iter()
            .map(|v| v.record.release.clone())
            .collect()
    };
    let both = add("Tree v1.10.zip", id).unwrap();
    assert_eq!(releases(&both), ["1.10", "1.9"]);
    for v in &both.versions {
        let body = fs::read_to_string(v.files_dir().join("A/x.txt")).unwrap();
        assert_eq!(body, v.record.source);
    }
    let there = |added: Result<ScriptMod>| {
        matches!(added, Err(Problem::Failed(Error::AlreadyInStore { .. })))
    };
    assert!(there(add("Again 1.10.0.zip", id)));

    // Without a version in the name, the date tells them apart and the files tell if it is new.
    let dated = add("Tree.zip", id).unwrap();
    assert_eq!(releases(&dated), ["2026.12.29", "1.10", "1.9"]);
    assert!(there(add("Tree.zip", id)));
    let dated = add("Tree new.zip", id).unwrap();
    assert_eq!(releases(&dated)[..2], ["2026.12.29.2", "2026.12.29"]);

    // Another mod of the same name gets a folder of its own.
    assert_eq!(
        add("Tech Tree v1.9 Full.zip", None).unwrap().id,
        "tech_tree_full_2"
    );
    assert_eq!(library.scan().unwrap().1, Vec::<String>::new());
}

#[test]
fn nothing_is_left_behind_when_unpacking_stops() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("library");
    let library = Library::new(&root);
    let zip = version(t.path(), "Tree.zip", &["Tree"], &["A", "B"]);
    let mut steps = 0;
    let cancelled = inspect(&zip).unwrap().stage(
        &library,
        |_| None,
        |_, _| {
            steps += 1;
            steps < 2
        },
    );
    assert!(cancelled.unwrap().is_none());
    assert!(!root.exists());
    let full = inspect(&zip)
        .unwrap()
        .stage(&library, |_| Some(1), |_, _| true);
    assert!(matches!(full, Err(Problem::Failed(Error::Import(_)))));
    assert!(!root.exists());

    let staged = stage(&zip, &library);
    assert!(
        library.scan().unwrap().0.is_empty(),
        "not before it is added"
    );
    drop(staged);
    assert!(!root.exists());
}

#[test]
fn a_damaged_record_is_reported_and_the_other_versions_stay() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    let one = version(t.path(), "Tree 1.0.zip", &["Tree"], &["A"]);
    let two = version(t.path(), "Tree 2.0.zip", &["Tree"], &["A"]);
    let id = library
        .add(&stage(&one, &library), None, TODAY)
        .unwrap()
        .0
        .id;
    library
        .add(&stage(&two, &library), Some(&id), TODAY)
        .unwrap();
    let file = |release: &str| {
        t.path()
            .join("library/tree")
            .join(release)
            .join(RECORD_FILE)
    };
    fs::write(file("2.0"), "{").unwrap();
    let (mods, problems) = library.scan().unwrap();
    assert_eq!(mods[0].versions[0].record.release, "1.0");
    assert_eq!(problems.len(), 1);
    fs::remove_file(file("1.0")).unwrap();
    let (mods, problems) = library.scan().unwrap();
    assert!(mods.is_empty());
    assert_eq!(problems.len(), 2);
}

#[test]
fn any_change_to_code_asks_again_until_it_is_accepted() {
    let t = tempfile::tempdir().unwrap();
    let code = [
        "gd",
        "gdshader",
        "tscn",
        "tres",
        "gdc",
        "gdextension",
        "dll",
        "exe",
        "pck",
        "zip",
        "scn",
        "res",
    ]
    .map(|kind| format!("Pack/a.{kind}"));
    let own = ["Pack/a.json", "Pack/a.cfg", "Pack/a.txt"];
    let mut files = vec![("override.cfg", CFG), ("Pack/Boot.gd", "x")];
    files.extend(code.iter().map(|file| (file.as_str(), "x")));
    files.extend(own.map(|file| (file, "x")));
    let zip = zip_of(&t.path().join("a.zip"), &files);
    let library = Library::new(t.path().join("library"));
    let added = library.add(&stage(&zip, &library), None, TODAY).unwrap().0;
    let mut version = added.versions[0].clone();
    let dir = version.files_dir();

    let edits_mark = |version: &Version, from: &str| {
        for file in &code {
            put(&dir.join(file), "y");
            assert!(version.changed(), "{file} edited");
            fs::remove_file(dir.join(file)).unwrap();
            assert!(version.changed(), "{file} deleted");
            put(&dir.join(file), from);
            assert!(!version.changed(), "{file} put back");
        }
    };
    assert!(!version.changed());
    edits_mark(&version, "x");

    for file in own {
        put(&dir.join(file), "y");
        assert!(!version.changed(), "{file}");
    }

    for file in &code {
        put(&dir.join(file), "z");
    }
    assert!(version.changed());
    version.accept().unwrap();
    assert!(!version.changed());
    let reread = library.scan().unwrap().0;
    assert!(!reread[0].versions[0].changed());
    edits_mark(&version, "z");
    for file in own {
        put(&dir.join(file), "w");
        assert!(!version.changed(), "{file} after accepting");
    }
}

#[test]
fn a_file_name_gives_the_name_and_the_version() {
    for (file, name, version) in [
        (
            "DIV_0713_TECH TREE_Xinba_v4.1.8_Full.zip",
            "DIV_0713_TECH TREE_Xinba_Full",
            Some("4.1.8"),
        ),
        ("Cam_0.7.13_v14.8.zip", "Cam_0.7.13", Some("14.8")),
        ("Cam_v2_for_0.7.13.zip", "Cam_for_0.7.13", Some("2")),
        ("Cam-0.7.13-1.2.zip", "Cam-0.7.13", Some("1.2")),
        ("Cam 1.2 (1).zip", "Cam", Some("1.2")),
        ("v3.ZIP", "v3", Some("3")),
        ("Rev2 pack 0713.zip", "Rev2 pack 0713", None),
        ("研发 v1..zip", "研发", Some("1")),
        ("Folder v1.2", "Folder", Some("1.2")),
    ] {
        let (n, v) = name_and_version(Path::new(file));
        assert_eq!((n.as_str(), v.as_deref()), (name, version), "{file}");
    }
}

#[test]
fn any_name_gives_an_id_that_can_be_a_folder() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path());
    for (name, id) in [
        ("Tech Tree!", "tech_tree"),
        ("研发", "mod"),
        ("CON", "mod_con"),
    ] {
        assert_eq!(library.new_id(name), id);
    }
}

/// Reads real packages, whose files can't be kept here: `NDIVMM_SCRIPT_MODS` lists them, split
/// by `;`, versions of one mod in a row.
#[test]
#[ignore = "needs real packages"]
fn real_packages_are_read_and_stored() {
    let t = tempfile::tempdir().unwrap();
    let library = Library::new(t.path().join("library"));
    for path in std::env::var("NDIVMM_SCRIPT_MODS").unwrap().split(';') {
        let started = std::time::Instant::now();
        let package = inspect(Path::new(path));
        let package = match package {
            Ok(package) => package,
            Err(e) => {
                println!("{path}\n  refused: {e:?}");
                continue;
            }
        };
        let read = package.contents().unwrap().clone();
        println!("{path}\n  read in {:?}: {read:#?}", started.elapsed());
        let mods = library.scan().unwrap().0;
        let of = updated_by(&mods, &read).map(|m| m.installed.id.clone());
        let started = std::time::Instant::now();
        let staged = package.stage(&library, import::free_space, |_, _| true);
        let added = library
            .add(&staged.unwrap().unwrap(), of.as_deref(), TODAY)
            .unwrap()
            .0;
        let v = &added.versions[0];
        println!(
            "  stored in {:?} as {} {} ({} versions, update of {of:?}), {} files, {} bundled",
            started.elapsed(),
            added.id,
            v.record.release,
            added.versions.len(),
            v.record.files.len(),
            v.record.bundled.len()
        );
        assert_eq!(listing(&v.files_dir()).len(), v.record.files.len());
    }
}
