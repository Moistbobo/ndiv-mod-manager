//! Xinba's mod, which game 0.8.0 has built in: the badge and the notes that say to turn it off.

use std::io::Write as _;
use std::time::{Duration, Instant};

use ndiv_mod_manager::text;

use super::gui::{Gui, write};
use super::{journey, ntfs_journey};

pub(super) const NAME: &str = "Research";
pub(super) const PACK: &str = "Xinba Tree";
/// A mod of his package that says someone else wrote it, as some in 3.5.1 do.
const OTHERS_PACK: &str = "Borrowed Gun";
const OTHERS_MANIFEST: &str =
    r#"{"id":"ndiv_gun","name":"Borrowed Gun","version":"3.5.1","author":"Ann"}"#;

const LOADER: &str = concat!(
    "extends Node\n",
    "const RESEARCH := \"res://NDIV_Research/Pilot.gd\"\n",
    "const FLEET := \"res://NDIV_Research/fleet.json\"\n",
    "const FLIGHT := \"res://NDIV_Performance/Flight.gd\"\n",
);

pub(super) fn game_is(gui: &mut Gui, version: &str) {
    write(&gui.dir.join("game/CHANGELOG.txt"), format!("{version}\n"));
    gui.restart();
}

/// Drops a package that loads through `XinbaModules.gd` and accepts it.
fn add(gui: &mut Gui, files: &[(&str, &str)]) {
    let path = gui.dir.join(format!("{NAME}_v4.1.8.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let loader = [
        (
            "override.cfg",
            "[autoload]\nXinbaModules=\"res://XinbaModules.gd\"\n",
        ),
        ("XinbaModules.gd", LOADER),
    ];
    for (name, contents) in loader.iter().chain(files) {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    gui.drop_file(&path);
    gui.click(text::i_understand());
    gui.click(text::code_add());
    wait_for_row(gui);
}

fn wait_for_row(gui: &mut Gui) {
    let started = Instant::now();
    while !gui.sees(NAME) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{}",
            gui.screen()
        );
        std::thread::sleep(Duration::from_millis(5));
        gui.settle();
    }
}

/// His package as 4.1.8 ships it, with two of its ordinary mods, turned on.
pub(super) fn add_research(gui: &mut Gui) {
    let manifest =
        format!(r#"{{"id":"ndiv_tree","name":"{PACK}","version":"4.1.8","author":"Xinba"}}"#);
    add(
        gui,
        &[
            ("NDIV_Research/Pilot.gd", "extends Node\n"),
            ("NDIV_Research/fleet.json", "{}"),
            ("mods/ndiv_tree/mod.json", &manifest),
            ("mods/ndiv_gun/mod.json", OTHERS_MANIFEST),
        ],
    );
    gui.click(NAME);
}

/// His package as 4.1.7 is put in the game by hand.
pub(super) fn put_by_hand(gui: &mut Gui, prefix: &str) {
    let game = gui.dir.join("game");
    write(&game.join("NDIV_Research/Pilot.gd"), "extends Node\n");
    write(
        &game.join("override.cfg"),
        format!("{prefix}[autoload]\nXinbaResearch=\"res://NDIV_Research/Pilot.gd\"\n"),
    );
    gui.restart();
}

#[track_caller]
fn assert_shows(gui: &Gui, badge: bool, untick: bool, by_hand: bool, packs: bool) {
    let shown = [
        text::badge_built_in(),
        text::xinba_untick(),
        text::xinba_by_hand(),
        text::xinba_packs(),
    ]
    .map(|words| gui.sees(words));
    assert_eq!(shown, [badge, untick, by_hand, packs], "{}", gui.screen());
}

#[test]
fn the_library_copy_is_marked_until_it_and_its_packs_are_off() {
    ntfs_journey(
        module_path!(),
        "the_library_copy_is_marked_until_it_and_its_packs_are_off",
        |gui| {
            game_is(gui, "0.8.0");
            add_research(gui);
            assert_shows(gui, true, true, false, true);

            gui.click(NAME);
            assert_shows(gui, true, false, false, true);

            gui.tick(PACK);
            assert_shows(gui, true, false, false, true);

            let filter = gui.at(text::hint_all()).center();
            gui.type_at(filter, "ndiv_");
            gui.click(text::select_all());
            gui.click(text::disable());
            assert_shows(gui, true, false, false, false);
        },
    );
}

/// The layout of Tech Tree 4.2.0: his loader, but none of the old scripts it could start.
fn drop_4_2_0(gui: &mut Gui) {
    let path = gui.dir.join(format!("{NAME}_v4.2.0.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    for (name, contents) in [
        (
            "override.cfg",
            "[autoload]\nXinbaModules=\"res://XinbaModules.gd\"\nMods=\"*res://Xinba420/Start.gd\"\n",
        ),
        ("XinbaModules.gd", LOADER),
        ("Xinba420/Start.gd", "extends \"res://scripts/mods.gd\"\n"),
        ("NDIV_Loadouts/Entry.gd", "extends Node\n"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    gui.drop_file(&path);
}

#[test]
fn tech_tree_4_2_0_alone_is_not_marked_built_in() {
    ntfs_journey(
        module_path!(),
        "tech_tree_4_2_0_alone_is_not_marked_built_in",
        |gui| {
            game_is(gui, "0.8.0");
            drop_4_2_0(gui);
            assert!(gui.sees(text::code_replaces_loader()), "{}", gui.screen());
            gui.click(text::i_understand());
            gui.click(text::code_add());
            wait_for_row(gui);
            gui.click(NAME);
            assert!(gui.sees(text::badge_runs_code()), "{}", gui.screen());
            assert_shows(gui, false, false, false, false);
        },
    );
}

#[test]
fn tech_tree_4_2_0_updates_4_1_8_without_the_built_in_mark() {
    ntfs_journey(
        module_path!(),
        "tech_tree_4_2_0_updates_4_1_8_without_the_built_in_mark",
        |gui| {
            game_is(gui, "0.8.0");
            add_research(gui);
            assert_shows(gui, true, true, false, true);
            drop_4_2_0(gui);
            assert!(gui.sees(text::code_update()), "{}", gui.screen());
            gui.click(text::i_understand());
            gui.click(text::code_update());
            let started = Instant::now();
            while gui.app.code.rows[0].release != "4.2.0" {
                assert!(
                    started.elapsed() < Duration::from_secs(30),
                    "{}",
                    gui.screen()
                );
                std::thread::sleep(Duration::from_millis(5));
                gui.settle();
            }
            gui.settle();
            // The ordinary mods of 4.1.8 are still ticked, which the packs note is about.
            assert_shows(gui, false, false, false, true);
            gui.tick(PACK);
            gui.tick(OTHERS_PACK);
            assert_shows(gui, false, false, false, false);

            let id = gui.app.code.rows[0].id.clone();
            gui.app.use_code_version(&id, "4.1.8");
            gui.app.session.lock().unwrap().sync_scripts().unwrap();
            let cfg = std::fs::read_to_string(gui.dir.join("game/override.cfg")).unwrap();
            assert!(
                cfg.contains("XinbaModules.gd") && !cfg.contains("Mods="),
                "{cfg}"
            );
        },
    );
}

#[test]
fn a_copy_put_in_by_hand_is_marked() {
    journey(module_path!(), "a_copy_put_in_by_hand_is_marked", |gui| {
        game_is(gui, "0.8.0");
        put_by_hand(gui, "");
        assert_shows(gui, true, true, false, false);

        gui.click("XinbaResearch");
        assert_shows(gui, true, false, false, false);

        put_by_hand(gui, "\u{feff}");
        assert_shows(gui, true, false, true, false);
    });
}

#[test]
fn an_older_game_warns_about_nothing() {
    ntfs_journey(module_path!(), "an_older_game_warns_about_nothing", |gui| {
        game_is(gui, "0.7.13");
        add_research(gui);
        assert_shows(gui, false, false, false, false);
        put_by_hand(gui, "");
        assert!(gui.sees("XinbaResearch"), "{}", gui.screen());
        assert_shows(gui, false, false, false, false);
    });
}

#[test]
fn another_module_on_his_loader_is_not_marked() {
    ntfs_journey(
        module_path!(),
        "another_module_on_his_loader_is_not_marked",
        |gui| {
            game_is(gui, "0.8.0");
            add(
                gui,
                &[
                    ("NDIV_Optics/Optics.gd", "extends Node\n"),
                    ("mods/ndiv_gun/mod.json", OTHERS_MANIFEST),
                ],
            );
            gui.click(NAME);
            assert!(gui.sees(OTHERS_PACK), "{}", gui.screen());
            assert!(gui.sees(text::badge_runs_code()), "{}", gui.screen());
            assert_shows(gui, false, false, false, false);
        },
    );
}
