//! The FCS PROFILES page: how well pylon guns aim by themselves, one profile at a time.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::{
    AIMING, CHOOSING, CLASSES, ClassSpec, ClassValue, Document, FcsSpec, IdProblem, ItemRef,
    PROFILE_ID_CHARS, STANDARD_PROFILE,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;

use super::{
    Palette, ROW_LABEL_W, SliderRow, TWO_COLUMNS_FROM, VALUE_W, card, label_cell, note,
    reset_or_default, row_label, trimmed,
};

/// Room for a box and its Reset, under one heading.
const CLASS_COLUMN_W: f32 = VALUE_W + 64.0;

pub(super) fn cards(
    ui: &mut egui::Ui,
    item: &ItemRef,
    doc: &mut Document,
    limits: Option<&Limits>,
) {
    let id = picker(ui, item, doc);
    if ui.available_width() < TWO_COLUMNS_FROM {
        aiming(ui, doc, &id, limits);
        choosing(ui, doc, &id, limits);
        classes(ui, doc, &id, limits);
        return;
    }
    ui.columns(2, |columns| {
        aiming(&mut columns[0], doc, &id, limits);
        choosing(&mut columns[1], doc, &id, limits);
        classes(&mut columns[1], doc, &id, limits);
    });
}

/// Picks, adds and removes profiles. Returns the one the cards show.
fn picker(ui: &mut egui::Ui, item: &ItemRef, doc: &mut Document) -> String {
    let pal = Palette::of(ui);
    let selected_at = egui::Id::unique((item, "profile"));
    let typed_at = egui::Id::unique((item, "new profile"));
    let problem_at = egui::Id::unique((item, "new profile problem"));
    let own = doc.profile_ids();
    let mut selected = ui
        .data(|d| d.get_temp::<String>(selected_at))
        .filter(|id| own.contains(id))
        .unwrap_or_else(|| STANDARD_PROFILE.to_owned());
    ui.horizontal_wrapped(|ui| {
        ui.label(text::fcs_profile());
        for id in std::iter::once(STANDARD_PROFILE).chain(own.iter().map(String::as_str)) {
            if ui.selectable_label(selected == id, id).clicked() {
                selected = id.to_owned();
            }
        }
    });
    let mut typed = ui
        .data(|d| d.get_temp::<String>(typed_at))
        .unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        let edit = egui::TextEdit::singleline(&mut typed)
            .hint_text(text::fcs_new_hint())
            .char_limit(PROFILE_ID_CHARS)
            .desired_width(240.0);
        let edit = ui.add(edit);
        if edit.changed() {
            ui.data_mut(|d| d.remove::<IdProblem>(problem_at));
        }
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.button(text::fcs_new()).clicked() || entered {
            let name = typed.trim().to_owned();
            match doc.add_profile(&name) {
                Ok(()) => {
                    selected = name;
                    typed.clear();
                }
                Err(problem) => {
                    ui.data_mut(|d| d.insert_temp(problem_at, problem));
                }
            }
        }
        if selected != STANDARD_PROFILE && ui.button(text::fcs_remove()).clicked() {
            doc.remove_profile(&selected);
            selected = STANDARD_PROFILE.to_owned();
        }
    });
    if let Some(problem) = ui.data(|d| d.get_temp::<IdProblem>(problem_at)) {
        let words = match problem {
            IdProblem::Empty => text::fcs_id_empty(),
            IdProblem::TooLong => text::fcs_id_too_long(),
            IdProblem::Note => text::fcs_id_note(),
            IdProblem::Taken => text::fcs_id_taken(),
        };
        note(ui, words, pal.warn);
    }
    if selected == STANDARD_PROFILE {
        note(ui, text::fcs_standard_note(), pal.accent);
    }
    ui.data_mut(|d| {
        d.insert_temp(typed_at, typed);
        d.insert_temp(selected_at, selected.clone());
    });
    selected
}

fn aiming(ui: &mut egui::Ui, doc: &mut Document, id: &str, limits: Option<&Limits>) {
    card(ui, text::fcs_aiming_card(), |ui| {
        for spec in &AIMING {
            number(ui, doc, id, spec, limits);
        }
    });
}

fn choosing(ui: &mut egui::Ui, doc: &mut Document, id: &str, limits: Option<&Limits>) {
    card(ui, text::fcs_choosing_card(), |ui| {
        for spec in &CHOOSING {
            number(ui, doc, id, spec, limits);
        }
    });
}

fn range_of(limits: Option<&Limits>, key: &str, kit: (f64, f64)) -> RangeInclusive<f64> {
    let stated = limits.and_then(|l| l.fcs(key).cloned());
    stated.unwrap_or(kit.0..=kit.1)
}

fn number(
    ui: &mut egui::Ui,
    doc: &mut Document,
    id: &str,
    spec: &FcsSpec,
    limits: Option<&Limits>,
) {
    let path = [spec.key];
    let row = SliderRow {
        label: (spec.label)(),
        help: (spec.help)(),
        range: range_of(limits, spec.key, spec.range),
        decimals: usize::from(spec.decimals),
        suffix: spec.unit,
    };
    let shown = doc.profile_value(id, &path).unwrap_or(spec.default);
    let (typed, reset) = row.show(ui, shown, doc.profile_is_set(id, &path));
    if let Some(value) = typed {
        doc.set_profile_value(id, &path, value, spec.decimals);
    }
    if reset {
        doc.reset_profile_value(id, &path);
    }
}

fn classes(ui: &mut egui::Ui, doc: &mut Document, id: &str, limits: Option<&Limits>) {
    let pal = Palette::of(ui);
    card(ui, text::fcs_classes_card(), |ui| {
        ui.horizontal(|ui| {
            label_cell(ui, ROW_LABEL_W, text::fcs_class());
            for heading in [text::fcs_score(), text::fcs_range()] {
                label_cell(ui, CLASS_COLUMN_W, heading);
            }
        });
        for class in &CLASSES {
            class_row(ui, doc, id, class, limits);
        }
        ui.label(
            RichText::new(text::fcs_classes_note())
                .color(pal.faint)
                .size(12.0),
        );
    });
}

fn class_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    id: &str,
    class: &ClassSpec,
    limits: Option<&Limits>,
) {
    ui.horizontal(|ui| {
        row_label(ui, (class.label)(), text::fcs_classes_note());
        for value in ClassValue::ALL {
            let path = [value.key(), class.class];
            let shown = doc.profile_value(id, &path);
            let (unset, suffix) = match value {
                ClassValue::Score => (text::fcs_never(), ""),
                ClassValue::Range => ("—", " m"),
            };
            let column = vec2(CLASS_COLUMN_W, 20.0);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(column, layout, |ui| {
                ui.set_min_width(CLASS_COLUMN_W);
                let mut typed = shown.unwrap_or(0.0);
                let mut drag = egui::DragValue::new(&mut typed)
                    .range(range_of(limits, value.key(), value.kit_range()))
                    .clamp_existing_to_range(false)
                    .max_decimals(0)
                    .speed(1.0)
                    .custom_formatter(move |v, _| match shown {
                        Some(_) => trimmed(v, 0),
                        None => unset.to_owned(),
                    })
                    .custom_parser(|typed| typed.trim().parse().ok());
                if shown.is_some() {
                    drag = drag.suffix(suffix);
                }
                if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
                    doc.set_profile_value(id, &path, typed, 0);
                }
                if reset_or_default(ui, doc.profile_is_set(id, &path)) {
                    doc.reset_profile_value(id, &path);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Key, Modifiers};
    use ndiv_mod_manager::equipment::Kind;

    use super::super::test_page::Page;
    use super::*;

    fn page(json: &str) -> Page {
        let item = ItemRef {
            mod_id: "m".into(),
            kind: Kind::Fcs,
            rel: "data/pylon_fcs.json".into(),
        };
        let doc = Document::parse(json.as_bytes()).unwrap();
        Page::new(doc, move |ui, doc| cards(ui, &item, doc, None))
    }

    fn typed(page: &mut Page, words: &str) {
        let enter = |pressed| Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for event in [Event::Text(words.into()), enter(true), enter(false)] {
            page.frame(vec![event]);
        }
    }

    fn count(page: &mut Page, words: &str) -> usize {
        let shown = page.frame(vec![]);
        shown.iter().filter(|(w, _)| w == words).count()
    }

    #[test]
    fn every_beta_class_has_a_score_and_a_range() {
        let mut page = page("{}");
        for class in &CLASSES {
            assert!(page.shows((class.label)()), "{}", class.class);
        }
        for score in ["100", "95", "80", "60", "45", "40", "30", "20", "8"] {
            assert!(page.shows(score), "{score}");
        }
        // A range's box is known by its unit.
        assert_eq!(
            count(&mut page, "m"),
            9 + 1,
            "nine ranges and the close range"
        );
        assert!(!page.shows(text::fcs_never()));
    }

    #[test]
    fn a_class_a_profile_nulls_is_never_fired_on() {
        let mut page = page(
            r#"{"profiles": {"standard": {"score": {"warrior": null}, "range": {"warrior": null}}}}"#,
        );
        assert!(page.shows(text::fcs_never()));
        assert!(page.shows("—"));
    }

    #[test]
    fn a_new_profile_is_picked_and_can_be_removed() {
        let mut page = page("{}");
        assert!(page.shows(text::fcs_standard_note()));
        assert!(!page.shows(text::fcs_remove()));
        // The name box is the one empty piece of text.
        page.click("");
        typed(&mut page, "mk2_fcs");
        assert_eq!(page.doc.profile_ids(), ["mk2_fcs"]);
        assert!(!page.shows(text::fcs_standard_note()));
        page.click(text::fcs_remove());
        assert_eq!(page.doc, Document::parse(b"{}").unwrap());
    }

    #[test]
    fn a_name_that_cannot_be_used_says_why() {
        let mut page = page("{}");
        page.click(text::fcs_new());
        assert!(page.shows(text::fcs_id_empty()));
        assert!(page.doc.profile_ids().is_empty());
    }

    #[test]
    fn a_typed_number_is_held_in_range() {
        let mut page = page("{}");
        // Fires within is the highest box in degrees.
        page.click("°");
        typed(&mut page, "99");
        assert_eq!(
            page.doc.profile_value(STANDARD_PROFILE, &["fire_deg"]),
            Some(30.0)
        );
    }
}
