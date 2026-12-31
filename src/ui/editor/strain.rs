//! The page of a patch of `data/servo_strain.json`: the bar's numbers, and each move's cost and
//! the joints it wears.

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::{
    BarSpec, Document, KitMove, KitNumber, STRAIN_BAR, STRAIN_JOINTS, StrainKit, strain_number,
};
use ndiv_mod_manager::text;
use serde_json::Value;

use super::{VALUE_W, card, trimmed};
use crate::ui::theme::Palette;

const LABEL_W: f32 = 150.0;
/// Room after a bar row for the game's value and Reset.
const END_W: f32 = 210.0;

pub(super) fn cards(ui: &mut egui::Ui, doc: &mut Document, kit: &StrainKit) {
    card(ui, text::strain_bar_card(), |ui| {
        for (spec, said) in STRAIN_BAR.iter().zip(kit.bar) {
            if !spec.listed_only || said != KitNumber::default() {
                ui.push_id(spec.key, |ui| bar_row(ui, doc, spec, said));
            }
        }
    });
    card(ui, text::strain_moves_card(), |ui| {
        egui::Grid::new("strain_moves")
            .num_columns(4)
            .spacing(vec2(12.0, 6.0))
            .striped(true)
            .show(ui, |ui| {
                let faint = Palette::of(ui).faint;
                for head in [
                    text::strain_move(),
                    text::strain_cost(),
                    "",
                    text::strain_joints(),
                ] {
                    ui.label(RichText::new(head).size(12.0).color(faint));
                }
                ui.end_row();
                for kit_move in &kit.moves {
                    ui.push_id(&kit_move.id, |ui| name_cell(ui, doc, kit, &kit_move.id));
                    ui.push_id(&kit_move.id, |ui| cost_cell(ui, doc, kit_move, kit.cost));
                    ui.push_id(&kit_move.id, |ui| cost_end(ui, doc, kit_move, kit.cost));
                    ui.push_id(&kit_move.id, |ui| joints_cell(ui, doc, kit_move));
                    ui.end_row();
                }
            });
    });
    let faint = Palette::of(ui).faint;
    ui.label(RichText::new(text::strain_footer()).color(faint).size(12.0));
}

/// What the row shows: the patch's number, else the game's. `None` when neither is a number.
fn shown(set: Option<&Value>, game: Option<f64>) -> Option<f64> {
    match set {
        Some(set) => set.as_f64(),
        None => game,
    }
}

/// A box for a number that may be unknown, which shows a dash until it is typed.
fn number_box(value: &mut f64, known: bool, range: Option<(f64, f64)>) -> egui::DragValue<'_> {
    let (min, max) = range.unwrap_or((0.0, f64::MAX));
    let speed = range.map_or(0.05, |(min, max)| (max - min) / 400.0);
    egui::DragValue::new(value)
        .range(min..=max)
        .clamp_existing_to_range(false)
        .speed(speed)
        .custom_formatter(move |v, _| {
            if known {
                trimmed(v, 2)
            } else {
                "—".to_owned()
            }
        })
        .custom_parser(|typed| typed.trim().parse().ok())
}

/// The game's value, when the kit states one, and what the game makes of a value out of range.
fn game_note(ui: &mut egui::Ui, set: Option<&Value>, game: Option<f64>, said: KitNumber) {
    let pal = Palette::of(ui);
    if let Some(game) = game {
        let words = text::game_value(&trimmed(game, 2));
        ui.label(RichText::new(words).size(12.0).color(pal.faint));
    }
    if let Some(asked) = set.and_then(Value::as_f64)
        && let Some((min, max)) = said.range
        && asked.clamp(min, max) != asked
    {
        let words = text::uses(&trimmed(asked.clamp(min, max), 2));
        ui.label(RichText::new(words).size(12.0).color(pal.warn))
            .on_hover_text(text::outside_range());
    }
}

fn reset_button(ui: &mut egui::Ui) -> bool {
    ui.small_button(text::reset())
        .on_hover_text(text::reset_hover())
        .clicked()
}

fn bar_row(ui: &mut egui::Ui, doc: &mut Document, spec: &BarSpec, said: KitNumber) {
    let path = [spec.key];
    let current = shown(doc.strain_value(&path), said.default);
    let mut value = current.unwrap_or(0.0);
    let (min, max) = said.range.unwrap_or(spec.slider);
    ui.horizontal(|ui| {
        ui.add_sized(
            vec2(LABEL_W, 20.0),
            egui::Label::new((spec.label)()).truncate(),
        )
        .on_hover_text((spec.help)());
        ui.spacing_mut().slider_width = (ui.available_width() - VALUE_W - END_W - 24.0).max(60.0);
        let slider = egui::Slider::new(&mut value, min..=max)
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(spec.decimals.into());
        let slid = ui.add(slider).changed();
        let drag = number_box(&mut value, current.is_some(), said.range).suffix(spec.suffix);
        let typed = ui.add_sized(vec2(VALUE_W, 20.0), drag).changed();
        if slid || typed {
            let game = said.default.map(strain_number);
            doc.set_strain(&path, strain_number(value), game.as_ref());
        }
        let set = doc.strain_value(&path);
        game_note(ui, set, said.default, said);
        if set.is_some() && reset_button(ui) {
            doc.reset(&path);
        }
    });
}

fn move_words(kit: &StrainKit, id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "lunge" => (text::move_lunge(), text::move_lunge_input()),
        "noe_pivot_cut" => (text::move_noe_pivot_cut(), text::move_noe_pivot_cut_input()),
        "slash_360" => (text::move_slash_360(), text::move_slash_360_input()),
        "vault_ground" => (text::move_vault_ground(), text::move_vault_ground_input()),
        "vault" if kit.lists("vault_ground") => (text::move_vault(), text::move_vault_air_input()),
        "vault" => (text::move_vault(), text::move_vault_input()),
        "flurry" => (text::move_flurry(), text::move_flurry_input()),
        "spin" if kit.lists("noe_spin") => (text::move_spin(), text::move_spin_air_input()),
        "spin" => (text::move_spin(), text::move_spin_input()),
        "plunge" => (text::move_plunge(), text::move_plunge_input()),
        "noe_spin" => (text::move_noe_spin(), text::move_noe_spin_input()),
        "drill" => (text::move_drill(), text::move_drill_input()),
        _ => return None,
    })
}

fn name_cell(ui: &mut egui::Ui, doc: &Document, kit: &StrainKit, id: &str) {
    let faint = Palette::of(ui).faint;
    let words = move_words(kit, id);
    ui.vertical(|ui| {
        // A cell's child layout wraps at the column's current width, which then never grows.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.label(words.map_or(id, |(name, _)| name));
        if let Some((_, input)) = words {
            ui.label(RichText::new(input).size(11.0).color(faint));
        }
        if let Some(leader) = doc.strain_follows(id) {
            let name = move_words(kit, leader).map_or(leader, |(name, _)| name);
            let note = text::strain_follows(name);
            ui.label(RichText::new(note).size(11.0).color(faint));
        }
    });
}

fn cost_cell(ui: &mut egui::Ui, doc: &mut Document, kit_move: &KitMove, said: KitNumber) {
    let current = shown(doc.move_value(&kit_move.id, "strain"), kit_move.strain);
    let mut value = current.unwrap_or(0.0);
    let drag = number_box(&mut value, current.is_some(), said.range)
        .max_decimals(0)
        .suffix(" %");
    if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
        let game = kit_move.strain.map(strain_number);
        let path = ["moves", &kit_move.id, "strain"];
        doc.set_strain(&path, strain_number(value), game.as_ref());
    }
}

fn cost_end(ui: &mut egui::Ui, doc: &mut Document, kit_move: &KitMove, said: KitNumber) {
    ui.horizontal(|ui| {
        let set = doc.move_value(&kit_move.id, "strain");
        game_note(ui, set, kit_move.strain, said);
        let own = ["moves", &kit_move.id, "strain"];
        if doc.strain_value(&own).is_some() && reset_button(ui) {
            doc.reset(&own);
        }
    });
}

fn joints_name(joints: &str) -> &'static str {
    match joints {
        "arms" => text::joints_arms(),
        "legs" => text::joints_legs(),
        "both" => text::joints_both(),
        _ => text::joints_none(),
    }
}

fn joints_cell(ui: &mut egui::Ui, doc: &mut Document, kit_move: &KitMove) {
    let game = kit_move.joints.as_deref();
    let set = doc.move_value(&kit_move.id, "joints").cloned();
    let chosen = match &set {
        Some(set) => set.as_str(),
        None => game,
    };
    let own = ["moves", &kit_move.id, "joints"];
    ui.horizontal(|ui| {
        for joints in STRAIN_JOINTS {
            let clicked = ui
                .selectable_label(chosen == Some(joints), joints_name(joints))
                .clicked();
            if clicked {
                let game = game.map(Value::from);
                doc.set_strain(&own, joints.into(), game.as_ref());
            }
        }
        if let Some(other) = &set
            && !chosen.is_some_and(|c| STRAIN_JOINTS.contains(&c))
        {
            let warn = Palette::of(ui).warn;
            let word = other
                .as_str()
                .map_or_else(|| other.to_string(), str::to_owned);
            ui.label(RichText::new(word).color(warn));
        }
        if doc.strain_value(&own).is_some() && reset_button(ui) {
            doc.reset(&own);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::test_page::Page;
    use super::*;
    use crate::{App, Tab};
    use ndiv_mod_manager::config::AppPaths;
    use ndiv_mod_manager::equipment::{self, SERVO_STRAIN_FILE};
    use ndiv_mod_manager::game;
    use serde_json::json;
    use std::path::PathBuf;

    const EIGHT: [(&str, f64, &str); 8] = [
        ("lunge", 15.0, "arms"),
        ("noe_pivot_cut", 20.0, "arms"),
        ("slash_360", 20.0, "arms"),
        ("vault", 25.0, "both"),
        ("flurry", 30.0, "arms"),
        ("spin", 30.0, "arms"),
        ("plunge", 35.0, "both"),
        ("drill", 40.0, "arms"),
    ];

    fn kit(extra: &[&str]) -> StrainKit {
        let said = |default| KitNumber {
            default: Some(default),
            range: Some((0.0, 100.0)),
        };
        let factor = |default| KitNumber {
            default: Some(default),
            range: Some((0.0, 5.0)),
        };
        let moves = EIGHT
            .iter()
            .copied()
            .chain(extra.iter().map(|id| (*id, 20.0, "arms")));
        StrainKit {
            moves: moves
                .map(|(id, strain, joints)| KitMove {
                    id: id.to_owned(),
                    strain: Some(strain),
                    joints: Some(joints.to_owned()),
                })
                .collect(),
            bar: [
                said(1.5),
                said(10.0),
                said(75.0),
                factor(0.8),
                factor(1.3),
                said(4.0),
                said(0.2),
            ],
            cost: KitNumber {
                default: None,
                range: Some((0.0, 100.0)),
            },
        }
    }

    fn page(patch: Value, kit: StrainKit) -> Page {
        let doc = Document::parse(patch.to_string().as_bytes()).unwrap();
        Page::new(doc, move |ui, doc| cards(ui, doc, &kit))
    }

    fn texts(page: &mut Page) -> Vec<String> {
        page.frame(vec![]);
        page.frame(vec![]).into_iter().map(|(w, _)| w).collect()
    }

    fn saved(page: &Page) -> Value {
        serde_json::from_slice(&page.doc.to_bytes()).unwrap()
    }

    fn move_names() -> Vec<&'static str> {
        vec![
            text::move_lunge(),
            text::move_noe_pivot_cut(),
            text::move_slash_360(),
            text::move_vault(),
            text::move_flurry(),
            text::move_spin(),
            text::move_plunge(),
            text::move_drill(),
        ]
    }

    #[test]
    fn the_page_lists_the_bar_and_the_kits_moves_and_drawing_changes_nothing() {
        let before = json!({"about": "x", "rest_s": 199, "moves": {"spin": {"joints": "head", "strain": 12.5}}});
        let ten = ["vault_ground", "noe_spin"];
        for (extra, followers) in [(&[][..], 0), (&ten[..], 1)] {
            let mut page = page(before.clone(), kit(extra));
            let shown = texts(&mut page);
            let has = |words: &str| shown.iter().any(|w| w == words);
            for spec in &STRAIN_BAR {
                assert!(has((spec.label)()), "{}", spec.key);
            }
            for name in move_names() {
                assert!(has(name), "{name}");
            }
            assert_eq!(has(text::move_noe_spin()), !extra.is_empty());
            assert_eq!(has(text::move_vault_ground()), !extra.is_empty());
            assert_eq!(
                shown.iter().filter(|w| *w == text::joints_both()).count(),
                EIGHT.len() + extra.len()
            );
            let follows = text::strain_follows(text::move_spin());
            assert_eq!(shown.iter().filter(|w| **w == follows).count(), followers);
            assert!(has(&text::game_value("25")), "{shown:?}");
            assert!(has(&text::uses("100")));
            assert!(has("head"));
            assert_eq!(saved(&page), before);
        }
    }

    /// The number box on the row of `label`.
    fn bar_box(page: &mut Page, label: &str) -> (f64, egui::Pos2) {
        let at = |page: &mut Page| page.frame(vec![]).into_iter().find(|(w, _)| w == label);
        page.frame(vec![]);
        let (_, label) = at(page).expect(label);
        page.numbers()
            .into_iter()
            .find(|(_, pos)| (pos.y - label.y).abs() < 6.0)
            .unwrap()
    }

    fn type_into(page: &mut Page, label: &str, words: &str) {
        let (_, pos) = bar_box(page, label);
        page.click_at(pos);
        page.frame(vec![egui::Event::Text(words.into())]);
        page.frame(vec![enter()]);
        page.frame(vec![]);
    }

    fn enter() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn listed_multipliers_show_the_games_values() {
        let mut page = page(json!({}), kit(&[]));
        for (label, game) in [(text::strain_two_swords(), 0.8), (text::strain_noe(), 1.3)] {
            assert_eq!(bar_box(&mut page, label).0, game);
            assert!(page.shows(&text::game_value(&trimmed(game, 2))));
        }
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn multipliers_the_kit_does_not_list_are_hidden_and_kept() {
        let mut unlisted = kit(&[]);
        for (slot, spec) in unlisted.bar.iter_mut().zip(&STRAIN_BAR) {
            if spec.listed_only {
                *slot = KitNumber::default();
            }
        }
        let before = json!({"noe_k": 9});
        let mut page = page(before.clone(), unlisted);
        let shown = texts(&mut page);
        for spec in &STRAIN_BAR {
            let drawn = shown.iter().any(|w| w == (spec.label)());
            assert_eq!(drawn, !spec.listed_only, "{}", spec.key);
        }
        assert_eq!(saved(&page), before);
    }

    #[test]
    fn a_typed_multiplier_saves_only_itself_within_the_kits_range() {
        for (typed, kept) in [("2.25", json!(2.25)), ("9", json!(5))] {
            let mut page = page(json!({}), kit(&[]));
            type_into(&mut page, text::strain_noe(), typed);
            assert_eq!(saved(&page), json!({ "noe_k": kept }));
        }
    }

    #[test]
    fn a_patchs_multipliers_show() {
        let mut page = page(json!({"two_swords_k": 2, "noe_k": 0.5}), kit(&[]));
        assert_eq!(bar_box(&mut page, text::strain_two_swords()).0, 2.0);
        assert_eq!(bar_box(&mut page, text::strain_noe()).0, 0.5);
    }

    #[test]
    fn a_joints_choice_saves_only_itself_and_the_games_choice_takes_it_back() {
        let mut page = page(json!({}), kit(&[]));
        assert!(!page.shows(text::reset()));
        page.click(text::joints_legs());
        assert_eq!(
            saved(&page),
            json!({"moves": {"lunge": {"joints": "legs"}}})
        );
        assert!(page.shows(text::reset()));
        page.click(text::joints_arms());
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn a_typed_cost_saves_only_that_cost() {
        let mut page = page(json!({}), kit(&[]));
        // The lowest "%" is the suffix in the last move's cost box.
        page.click_lowest("%");
        page.frame(vec![egui::Event::Text("55".into())]);
        page.frame(vec![enter()]);
        page.frame(vec![]);
        assert_eq!(saved(&page), json!({"moves": {"drill": {"strain": 55}}}));
        assert!(page.shows(text::reset()));
        page.click(text::reset());
        assert_eq!(saved(&page), json!({}));
    }

    #[test]
    fn without_a_kit_nothing_is_called_the_games() {
        let mut page = page(
            json!({"moves": {"vault": {"strain": 40}}}),
            StrainKit::default(),
        );
        let shown = texts(&mut page);
        let game = text::game_value("");
        assert!(!shown.iter().any(|w| w.starts_with(&game)), "{shown:?}");
        assert!(shown.iter().any(|w| w == "—"), "{shown:?}");
        for name in move_names() {
            assert!(shown.iter().any(|w| w == name), "{name}");
        }
        assert!(page.chosen().is_empty());
        page.click(text::reset());
        assert_eq!(saved(&page), json!({}));
    }

    /// Draws the whole window on a servo strain patch, with every move and a follower, and gives
    /// each text painted.
    fn window(width: f32) -> Vec<std::sync::Arc<egui::Galley>> {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let game_dir = dir.join("game");
        let readme = game::modding_kit_readme(&game_dir);
        let write = |path: PathBuf, words: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, words).unwrap();
        };
        write(game_dir.join("NDIV.exe"), "");
        let rows: String = EIGHT
            .iter()
            .map(|(id, ..)| *id)
            .chain(["vault_ground", "noe_spin"])
            .map(|id| format!("| `{id}` | a move | 20 | both |\n"))
            .collect();
        let docs =
            format!("## Servo strain\n| Move | What it is | strain | joints |\n|---|\n{rows}");
        write(readme.with_file_name("MODDING.txt"), &docs);
        let keys: Vec<_> = STRAIN_BAR
            .iter()
            .filter(|spec| spec.listed_only)
            .map(|spec| json!({"key": spec.key, "default": 1, "min": 0, "max": 5}))
            .collect();
        let files = json!([{"path": SERVO_STRAIN_FILE, "title": "Servo strain", "keys": keys}]);
        let reference = json!({"format": 1, "files": files});
        write(
            game::modding_kit_reference(&game_dir),
            &reference.to_string(),
        );
        let store = dir.join("store/mine");
        let manifest = r#"{"id":"mine","name":"Mine","version":"1"}"#;
        write(store.join("mod.json"), manifest);
        write(
            store.join("patches/mine").join(SERVO_STRAIN_FILE),
            r#"{"moves":{"vault":{"strain":40}}}"#,
        );

        let mut app = App::new(AppPaths::in_dir(dir), dir);
        app.session.config.game_dir = Some(game_dir);
        app.refresh();
        app.tab = Tab::Editor;
        app.open_editor();
        let item = equipment::items(&app.mods[0]).unwrap().remove(0);
        app.editor.select(item, &app.mods, &app.session.backups());

        let ctx = egui::Context::default();
        crate::ui::theme::install(&ctx);
        let mut shapes = Vec::new();
        // The grid takes a few frames to settle its column widths.
        for _ in 0..4 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(width, 3000.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                crate::ui::draw(&mut app, ui);
            });
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Text(text) => Some(text.galley),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn no_word_is_split_at_the_smallest_or_the_default_window_width() {
        for width in [1060.0, 1280.0] {
            let painted = window(width);
            assert!(
                painted
                    .iter()
                    .any(|g| g.text() == text::move_vault_ground())
            );
            let split: Vec<&str> = painted
                .iter()
                .filter(|galley| {
                    galley.rows.windows(2).any(|pair| {
                        let end = pair[0].glyphs.last().map(|g| g.chr);
                        let start = pair[1].glyphs.first().map(|g| g.chr);
                        !pair[0].ends_with_newline
                            && end.is_some_and(char::is_alphanumeric)
                            && start.is_some_and(char::is_alphanumeric)
                    })
                })
                .map(|galley| galley.text())
                .collect();
            assert!(split.is_empty(), "at {width}: {split:?}");
            for label in [text::strain_two_swords(), text::strain_noe()] {
                let row = painted.iter().find(|g| g.text() == label);
                assert!(!row.expect(label).elided, "at {width}: {label}");
            }
        }
    }
}
