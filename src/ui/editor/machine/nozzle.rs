//! The cards only a custom TSF's page has: where its exhausts sit, its cockpit, and the research
//! that unlocks it.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::{Document, ItemRef, NOZZLE, NozzleSpec, Side};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;

use super::super::{
    Palette, VALUE_W, card, either_or, hangar, label_cell, note, reset_or_default, trimmed,
};
use super::Custom;
use crate::ui::Action;

const LABEL_W: f32 = 96.0;
/// The version a newer key needs, beside its name.
const SINCE_W: f32 = 40.0;
const END_W: f32 = 70.0;

pub(in crate::ui) fn nozzle_range(
    limits: Option<&Limits>,
    spec: &NozzleSpec,
) -> RangeInclusive<f64> {
    limits
        .and_then(|l| l.nozzle(spec.key))
        .cloned()
        .unwrap_or(spec.range.0..=spec.range.1)
}

pub(super) fn cards(
    ui: &mut egui::Ui,
    item: &ItemRef,
    doc: &mut Document,
    limits: Option<&Limits>,
    custom: Custom,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    card(ui, text::nozzle_card(), |ui| {
        nozzle(ui, item, doc, limits, custom, actions)
    });
    // Below 0.7.10 the page's own note covers the whole block.
    if let Some(v) = custom.game_version.filter(|v| {
        !game::is_older(v, game::NOZZLE_SINCE) && game::is_older(v, game::NOZZLE_SHAPE_SINCE)
    }) {
        note(
            ui,
            &text::old_nozzle_shape(v, game::NOZZLE_SHAPE_SINCE),
            pal.warn,
        );
    }
    card(ui, text::cockpit_card(), |ui| cockpit(ui, doc, limits));
    card(ui, text::hangar_card(), |ui| {
        hangar::research_row(ui, doc, custom.research)
    });
    hangar::missing_research(ui, doc, custom.research);
}

fn nozzle(
    ui: &mut egui::Ui,
    item: &ItemRef,
    doc: &mut Document,
    limits: Option<&Limits>,
    custom: Custom,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let id = egui::Id::unique((item, "nozzle unit"));
    let mut left = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    ui.horizontal(|ui| {
        label_cell(ui, LABEL_W + SINCE_W, text::nozzle_unit());
        if let Some(picked) = either_or(ui, left, [text::unit_right(), text::unit_left()]) {
            left = picked;
            ui.data_mut(|d| d.insert_temp(id, picked));
        }
    });
    let side = if left { Side::Left } else { Side::Right };
    let mut mirrored = doc.nozzle_mirrored();
    let label = match side {
        Side::Right => text::mirror_to_left(),
        Side::Left => text::mirror_to_right(),
    };
    if ui
        .checkbox(&mut mirrored, label)
        .on_hover_text(text::nozzle_mirror_help())
        .changed()
    {
        doc.set_nozzle_mirrored(side, mirrored);
    }
    for spec in NOZZLE {
        row(ui, doc, side, spec, limits);
    }
    ui.horizontal(|ui| {
        let button = ui
            .add_enabled(custom.has_joints, egui::Button::new(text::adjust_in_3d()))
            .on_hover_text(text::nozzle_adjust_help());
        if button.clicked() {
            actions.push(Action::AdjustNozzle(side));
        }
    });
    if !custom.has_joints {
        ui.label(
            RichText::new(text::nozzle_no_model())
                .color(pal.warn)
                .size(12.0),
        );
    }
}

fn row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    side: Side,
    spec: &NozzleSpec,
    limits: Option<&Limits>,
) {
    let pal = Palette::of(ui);
    let range = nozzle_range(limits, spec);
    let decimals = usize::from(spec.decimals);
    let asked = doc.nozzle(side, spec);
    let mut value = asked.unwrap_or(spec.default);
    ui.horizontal(|ui| {
        let help = format!(
            "{}\n{}",
            (spec.help)(),
            text::machine_range(*range.start(), *range.end())
        );
        label_cell(ui, LABEL_W, (spec.label)()).on_hover_text(help);
        let since = label_cell(ui, SINCE_W, "");
        if spec.since != game::NOZZLE_SINCE {
            ui.painter().text(
                since.rect.left_center(),
                egui::Align2::LEFT_CENTER,
                spec.since,
                egui::FontId::proportional(10.0),
                pal.faint,
            );
            since.on_hover_text(text::needs_version(spec.since));
        }
        ui.spacing_mut().slider_width = (ui.available_width() - VALUE_W - END_W - 24.0).max(60.0);
        let slider = egui::Slider::new(&mut value, range.clone())
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(decimals);
        let slid = ui.add(slider).changed();
        let drag = egui::DragValue::new(&mut value)
            .range(range.clone())
            .clamp_existing_to_range(false)
            .max_decimals(decimals)
            .speed((range.end() - range.start()) / 400.0)
            .custom_formatter(move |v, _| trimmed(v, decimals))
            .suffix(spec.unit);
        let typed = ui.add_sized(vec2(VALUE_W, 20.0), drag).changed();
        if slid || typed {
            doc.set_nozzle(side, spec, value);
        }
        let used = asked.map(|v| v.clamp(*range.start(), *range.end()));
        if used != asked {
            let used = used.unwrap_or(spec.default);
            ui.label(
                RichText::new(text::uses(&trimmed(used, decimals)))
                    .color(pal.warn)
                    .size(12.0),
            )
            .on_hover_text(text::outside_range());
        }
        if reset_or_default(ui, doc.nozzle_is_set(side, spec)) {
            doc.reset_nozzle(side, spec);
        }
    });
}

fn voice_label(word: &str) -> &str {
    match word {
        "japanese" => text::voice_japanese(),
        "american" => text::voice_american(),
        "russian" => text::voice_russian(),
        "german" => text::voice_german(),
        "chinese" => text::voice_chinese(),
        other => other,
    }
}

fn cockpit(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    ui.horizontal(|ui| {
        label_cell(ui, LABEL_W + SINCE_W, text::system_voice())
            .on_hover_text(text::system_voice_help());
        let shown = voice_label(doc.cockpit_voice()).to_owned();
        ui.menu_button(shown, |ui| {
            let voices = limits.map_or_else(
                || {
                    ndiv_mod_manager::equipment::COCKPIT_VOICES
                        .map(str::to_owned)
                        .to_vec()
                },
                |l| l.cockpit_voices.clone(),
            );
            for voice in voices {
                if ui.button(voice_label(&voice)).clicked() {
                    doc.set_cockpit_voice(&voice);
                    ui.close();
                }
            }
        });
        if reset_or_default(ui, doc.is_set(&["cockpit_voice"])) {
            doc.reset(&["cockpit_voice"]);
        }
    });
    ui.horizontal(|ui| {
        label_cell(ui, LABEL_W + SINCE_W, text::cockpit_block())
            .on_hover_text(text::cockpit_block_help());
        let mut hidden = doc.cockpit_hidden();
        if ui.checkbox(&mut hidden, text::cockpit_hide()).changed() {
            doc.set_cockpit_hidden(hidden);
        }
        if reset_or_default(ui, doc.is_set(&["cockpit"])) {
            doc.reset(&["cockpit"]);
        }
    });
    ui.horizontal(|ui| {
        label_cell(ui, LABEL_W + SINCE_W, text::cockpit_move())
            .on_hover_text(text::cockpit_move_help());
        let range = limits.map_or(ndiv_mod_manager::equipment::COCKPIT_OFFSET_RANGE, |l| {
            l.cockpit_offset.clone()
        });
        let mut offset = doc.cockpit_offset().unwrap_or_default();
        let mut changed = false;
        for axis in &mut offset {
            let drag = egui::DragValue::new(axis)
                .range(range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(2)
                .speed(0.02);
            changed |= ui.add_sized(vec2(56.0, 20.0), drag).changed();
        }
        if changed {
            doc.set_cockpit_offset(offset);
        }
        if reset_or_default(ui, doc.is_set(&["cockpit_offset"])) {
            doc.reset(&["cockpit_offset"]);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::rc::Rc;

    use super::super::super::test_page::Page;
    use super::*;

    fn page(
        json: &str,
        version: &'static str,
        has_joints: bool,
        actions: Rc<RefCell<Vec<Action>>>,
    ) -> Page {
        let doc = Document::parse(json.as_bytes()).unwrap();
        let item = ItemRef {
            mod_id: "m".into(),
            kind: ndiv_mod_manager::equipment::Kind::Machine,
            rel: "tsf/x/tsf.json".into(),
        };
        let research = BTreeSet::from(["ex_carbine".to_owned()]);
        Page::new(doc, move |ui, doc| {
            let custom = Custom {
                research: &research,
                game_version: Some(version),
                has_joints,
            };
            cards(ui, &item, doc, None, custom, &mut actions.borrow_mut());
        })
    }

    fn saved(page: &Page) -> serde_json::Value {
        serde_json::from_slice(&page.doc.to_bytes()).unwrap()
    }

    #[test]
    fn adjust_in_3d_asks_for_the_picked_unit() {
        let actions = Rc::default();
        let mut with_joints = page("{}", "0.7.11", true, Rc::clone(&actions));
        with_joints.click(text::unit_left());
        with_joints.click(text::adjust_in_3d());
        assert!(matches!(
            actions.borrow().as_slice(),
            [Action::AdjustNozzle(Side::Left)]
        ));
        assert!(!with_joints.shows(text::nozzle_no_model()));

        let actions = Rc::default();
        let mut without = page("{}", "0.7.11", false, Rc::clone(&actions));
        without.click(text::adjust_in_3d());
        assert!(actions.borrow().is_empty());
        assert!(without.shows(text::nozzle_no_model()));
    }

    #[test]
    fn voice_cockpit_and_research_are_picked_on_the_page() {
        let mut page = page("{}", "0.7.11", false, Rc::default());
        page.click(text::voice_japanese());
        page.click(text::voice_russian());
        page.click(text::cockpit_hide());
        page.click(text::unlock_nothing());
        page.click("ex_carbine");
        assert_eq!(
            saved(&page),
            serde_json::json!({
                "cockpit_voice": "russian", "cockpit": "hide", "requires_tech": "ex_carbine"
            })
        );
    }

    #[test]
    fn unchecking_the_mirror_gives_each_unit_its_own() {
        let mut page = page(
            r#"{"nozzle":{"r":{"z":1}}}"#,
            "0.7.11",
            false,
            Rc::default(),
        );
        page.click(text::mirror_to_left());
        assert_eq!(
            saved(&page)["nozzle"],
            serde_json::json!({"r": {"z": 1}, "l": {"z": 1}})
        );
    }

    #[test]
    fn only_a_game_without_the_newer_keys_is_told_so() {
        let shape = |v| text::old_nozzle_shape(v, game::NOZZLE_SHAPE_SINCE);
        for (version, told) in [("0.7.9", false), ("0.7.10", true), ("0.7.11", false)] {
            let mut page = page("{}", version, false, Rc::default());
            assert_eq!(page.shows(&shape(version)), told, "{version}");
        }
    }
}
