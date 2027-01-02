//! The question about crash reports and usage statistics, and all that is sent after a yes.

use std::sync::Arc;

use eframe::egui::{Key, Pos2, vec2};
use ndiv_mod_manager::config::{self, Config, Sharing};
use ndiv_mod_manager::guarded::guarded;
use ndiv_mod_manager::text;
use sentry::test::TestTransport;

use super::gui::{Gui, write};
use super::journey;
use super::tour::open_settings;
use crate::telemetry::Telemetry;

/// Gives the window an address, as a release build has, that keeps what is sent.
fn connect(gui: &mut Gui) -> Arc<TestTransport> {
    let transport = TestTransport::new();
    gui.app.telemetry = Telemetry::captured(transport.clone());
    let answer = gui.app.session.config.telemetry.clone();
    gui.app.telemetry.apply(answer.as_ref());
    gui.settle();
    transport
}

fn saved(gui: &Gui) -> Option<Sharing> {
    config::load::<Config>(&gui.dir.join("config.json"))
        .unwrap()
        .telemetry
}

fn saved_id(gui: &Gui) -> String {
    match saved(gui) {
        Some(Sharing::On { id }) => id,
        other => panic!("not on: {other:?}"),
    }
}

/// Everything sent so far, as the bytes that would leave the PC.
fn sent(transport: &TestTransport) -> String {
    let mut bytes = Vec::new();
    for envelope in transport.fetch_and_clear_envelopes() {
        envelope.to_writer(&mut bytes).unwrap();
    }
    String::from_utf8(bytes).unwrap()
}

#[test]
fn a_build_without_an_address_asks_and_offers_nothing() {
    journey(
        module_path!(),
        "a_build_without_an_address_asks_and_offers_nothing",
        |gui| {
            assert!(!gui.sees(text::telemetry_q()), "{}", gui.screen());
            gui.size = vec2(1280.0, 1400.0);
            gui.settle();
            open_settings(gui);
            assert!(!gui.sees(text::telemetry_setting()), "{}", gui.screen());
            assert!(!gui.sees(text::telemetry_policy()), "{}", gui.screen());
        },
    );
}

const POLICY: &str =
    "https://github.com/Moistbobo/ndiv-mod-manager/blob/master/docs/data-collection-policy.md";

#[test]
fn the_policy_can_be_read_before_answering() {
    journey(
        module_path!(),
        "the_policy_can_be_read_before_answering",
        |gui| {
            connect(gui);
            gui.click(text::telemetry_policy());
            assert_eq!(gui.opened, [POLICY]);
            assert!(gui.sees(text::telemetry_q()), "reading is no answer");
            assert_eq!(saved(gui), None);
        },
    );
}

#[test]
fn the_settings_show_the_id_only_while_sharing() {
    journey(
        module_path!(),
        "the_settings_show_the_id_only_while_sharing",
        |gui| {
            connect(gui);
            gui.click(text::telemetry_share());
            let first = saved_id(gui);
            gui.size = vec2(1280.0, 1400.0);
            gui.settle();
            open_settings(gui);
            assert!(gui.sees(&first), "{}", gui.screen());
            gui.click(text::telemetry_id_copy());
            assert_eq!(gui.copied, first);
            gui.click(text::telemetry_policy());
            assert_eq!(gui.opened, [POLICY]);

            gui.click(text::telemetry_setting());
            assert!(!gui.sees_part(&first), "{}", gui.screen());
            assert!(!gui.sees(text::telemetry_id_copy()), "{}", gui.screen());
            assert!(gui.sees(text::telemetry_policy()), "{}", gui.screen());

            gui.click(text::telemetry_setting());
            let second = saved_id(gui);
            assert!(gui.sees(&second), "{}", gui.screen());
            assert!(!gui.sees_part(&first), "{}", gui.screen());
        },
    );
}

#[test]
fn no_is_kept_and_sends_nothing() {
    journey(module_path!(), "no_is_kept_and_sends_nothing", |gui| {
        let transport = connect(gui);
        gui.send(eframe::egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        gui.click_at(Pos2::new(5.0, 5.0));
        assert!(gui.sees(text::telemetry_q()), "Escape is no answer");
        assert_eq!(saved(gui), None);

        gui.click(text::telemetry_decline());
        assert!(!gui.sees(text::telemetry_q()), "{}", gui.screen());
        assert_eq!(saved(gui), Some(Sharing::Off));

        gui.restart();
        let later = connect(gui);
        assert!(!gui.sees(text::telemetry_q()), "asked twice");
        gui.click_starting("User files");
        let _ = guarded(|| panic!("a crash"));
        std::thread::spawn(|| panic!("a crash")).join().unwrap_err();
        gui.app.telemetry.stop();
        assert_eq!(sent(&transport) + &sent(&later), "");
    });
}

#[test]
fn yes_sends_features_and_setup_and_no_names() {
    journey(
        module_path!(),
        "yes_sends_features_and_setup_and_no_names",
        |gui| {
            let transport = connect(gui);
            gui.click(text::telemetry_share());
            assert!(!gui.sees(text::telemetry_q()), "{}", gui.screen());
            let id = saved_id(gui);
            gui.click_starting("User files");
            gui.click_starting("Mods");
            gui.tick("Alpha Base");
            gui.app.telemetry.stop();

            let sent = sent(&transport);
            for wanted in [
                "\"feature.used\"",
                "\"tab_user_files\"",
                "\"switch_mods\"",
                "\"app.setup\"",
                "\"0.7.12\"",
                "\"library.mods\"",
                "\"exited\"",
                &id,
            ] {
                assert!(sent.contains(wanted), "{wanted} is not in {sent}");
            }
            refuse_private(gui, &sent);
        },
    );
}

#[test]
fn a_crash_is_sent_without_its_message() {
    journey(
        module_path!(),
        "a_crash_is_sent_without_its_message",
        |gui| {
            let transport = connect(gui);
            gui.click(text::telemetry_share());
            let secret = gui.dir.join("store/Alpha Base.zip");
            std::thread::spawn(move || panic!("cannot read {}", secret.display()))
                .join()
                .unwrap_err();
            std::thread::spawn(|| panic!("a fixed message"))
                .join()
                .unwrap_err();
            let sent = sent(&transport);
            assert!(sent.contains("panic at telemetry.rs:"), "{sent}");
            assert!(sent.contains("a fixed message"), "{sent}");
            assert!(sent.contains("\"crashed\""), "{sent}");
            assert!(sent.contains("\"debug_meta\""), "{sent}");
            assert!(sent.contains("\"ip_address\":\"0.0.0.0\""), "{sent}");
            refuse_private(gui, &sent);
            let exe = std::env::current_exe().unwrap();
            let folder = serde_json::to_string(exe.parent().unwrap()).unwrap();
            assert!(!sent.contains(folder.trim_matches('"')), "{sent}");
        },
    );
}

fn refuse_private(gui: &Gui, sent: &str) {
    let folder = gui.dir.file_name().unwrap().to_str().unwrap();
    let pc = std::env::var("COMPUTERNAME").unwrap();
    for private in ["Alpha Base", "alpha", folder, &pc] {
        assert!(!sent.contains(private), "{private} is in {sent}");
    }
}

#[test]
fn a_damaged_file_is_not_a_crash() {
    journey(module_path!(), "a_damaged_file_is_not_a_crash", |gui| {
        let transport = connect(gui);
        gui.click(text::telemetry_share());
        assert_eq!(guarded(|| -> u8 { panic!("damaged") }), None);
        gui.app.telemetry.stop();
        let sent = sent(&transport);
        assert!(!sent.contains("\"type\":\"event\""), "{sent}");
        assert!(!sent.contains("crashed"), "{sent}");
        assert!(sent.contains("\"exited\""), "{sent}");
    });
}

#[test]
fn the_setting_forgets_the_id_and_stops_at_once() {
    journey(
        module_path!(),
        "the_setting_forgets_the_id_and_stops_at_once",
        |gui| {
            let transport = connect(gui);
            gui.click(text::telemetry_share());
            let first = saved_id(gui);
            gui.size = vec2(1280.0, 1400.0);
            gui.settle();
            open_settings(gui);

            gui.click(text::telemetry_setting());
            assert_eq!(saved(gui), Some(Sharing::Off));
            sent(&transport);
            std::thread::spawn(|| {
                sentry::metrics::counter("late", 1).capture();
                panic!("late");
            })
            .join()
            .unwrap_err();
            gui.app.telemetry.used("late");
            assert_eq!(sent(&transport), "");

            gui.click(text::telemetry_setting());
            assert_ne!(saved_id(gui), first);
        },
    );
}

#[test]
fn an_unreadable_config_is_not_asked_over() {
    journey(
        module_path!(),
        "an_unreadable_config_is_not_asked_over",
        |gui| {
            write(&gui.dir.join("config.json"), "{");
            gui.restart();
            connect(gui);
            assert!(!gui.sees(text::telemetry_q()), "{}", gui.screen());
        },
    );
}

#[test]
fn the_question_fits_the_smallest_window_in_every_language() {
    journey(
        module_path!(),
        "the_question_fits_the_smallest_window_in_every_language",
        |gui| {
            connect(gui);
            gui.size = vec2(1060.0, 520.0);
            for lang in text::Lang::ALL {
                gui.set_lang(lang);
                for label in [
                    text::telemetry_q(),
                    text::telemetry_share(),
                    text::telemetry_decline(),
                    text::telemetry_policy(),
                ] {
                    assert!(gui.sees(label), "{lang:?}: {label}\n{}", gui.screen());
                    let at = gui.at(label);
                    assert!(at.top() >= 0.0 && at.bottom() <= 520.0, "{lang:?}: {at:?}");
                }
                gui.shot(&format!("telemetry-{}", lang.code()));
            }
        },
    );
}

/// Starts with no game folder and agrees to share. Gives what is sent from then on.
fn share_without_a_game(gui: &mut Gui) -> Arc<TestTransport> {
    std::fs::rename(gui.dir.join("game"), gui.dir.join("elsewhere")).unwrap();
    gui.restart();
    let transport = connect(gui);
    gui.click(text::telemetry_share());
    transport
}

/// Picks the game folder, as the folder dialog would.
fn pick_the_game(gui: &mut Gui) {
    gui.app.use_game_dir(gui.dir.join("elsewhere"));
    gui.settle();
}

/// The `app.setup` counts in `sent`.
fn setups(sent: &str) -> usize {
    sent.matches("\"app.setup\"").count()
}

#[test]
fn setup_waits_for_the_game_folder() {
    journey(module_path!(), "setup_waits_for_the_game_folder", |gui| {
        let transport = share_without_a_game(gui);
        pick_the_game(gui);
        // A second choice must not be counted again.
        pick_the_game(gui);
        eframe::App::on_exit(&mut gui.app);
        gui.app.telemetry.stop();
        let sent = sent(&transport);
        assert_eq!(setups(&sent), 1, "{sent}");
        assert!(sent.contains("\"0.7.12\""), "{sent}");
        assert!(!sent.contains("\"no_folder\""), "{sent}");
    });
}

#[test]
fn a_session_with_no_game_folder_is_counted_at_the_end() {
    journey(
        module_path!(),
        "a_session_with_no_game_folder_is_counted_at_the_end",
        |gui| {
            let transport = share_without_a_game(gui);
            eframe::App::on_exit(&mut gui.app);
            gui.app.telemetry.stop();
            let sent = sent(&transport);
            assert_eq!(setups(&sent), 1, "{sent}");
            assert!(sent.contains("\"no_folder\""), "{sent}");
        },
    );
}

#[test]
fn a_game_without_a_version_is_unknown() {
    journey(
        module_path!(),
        "a_game_without_a_version_is_unknown",
        |gui| {
            write(&gui.dir.join("game/CHANGELOG.txt"), "no version here");
            gui.restart();
            let transport = connect(gui);
            gui.click(text::telemetry_share());
            gui.app.telemetry.stop();
            let sent = sent(&transport);
            assert_eq!(setups(&sent), 1, "{sent}");
            assert!(sent.contains("\"unknown\""), "{sent}");
        },
    );
}
