//! The FIGHTING STYLE section of the Custom Pilots side panel.

use eframe::egui::{self, Align, Layout, RichText};
use ndiv_mod_manager::equipment::number;
use ndiv_mod_manager::game;
use ndiv_mod_manager::pilot_style::{
    AiSpec, BLADE_START, Better, DECIMALS, Edits, HEIGHT_MAX, HEIGHT_MIN, NAME_CHARS, NUMBER_MAX,
    RANGES, SKILL, SPAN_MIN, SWORD, Start, Words, span_value, value,
};
use ndiv_mod_manager::text;
use serde_json::{Map, Value};

use super::editor::note;
use super::theme::Palette;
use super::widgets::section_header;

type Record = Map<String, Value>;

pub fn show(ui: &mut egui::Ui, record: &Record, edits: &mut Edits, game_version: Option<&str>) {
    let pal = Palette::of(ui);
    section_header(ui, text::fighting_style(), "pilot.json");
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
            if let Some(v) = game_version.filter(|v| game::is_older(v, game::PILOT_AI_SINCE)) {
                note(
                    ui,
                    &text::old_pilot_style(v, game::PILOT_AI_SINCE),
                    pal.warn,
                );
            }
            faint(ui, text::pilot_style_applies());
            name_row(ui, record, edits);
            height_row(ui, record, edits);
            range_row(ui, record, edits);
            blade_row(ui, record, edits);
            egui::CollapsingHeader::new(text::advanced())
                .id_salt("pilot_advanced")
                .show(ui, |ui| {
                    group(ui, text::flying_and_shooting(), &SKILL, record, edits);
                    group(ui, text::sword_values(), &SWORD, record, edits);
                });
        });
}

fn faint(ui: &mut egui::Ui, words: &str) {
    let color = Palette::of(ui).faint;
    ui.add(egui::Label::new(RichText::new(words).size(12.0).color(color)).wrap());
}

/// A label on the left, and `controls`, added from the right edge inwards.
fn row(ui: &mut egui::Ui, label: &str, controls: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            controls(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(label).truncate());
            });
        });
    });
}

/// What a value's controls offer beside its box.
#[derive(Clone, Copy)]
pub(super) struct Offer {
    /// The button that writes a first value where there is none to show.
    pub unset: Words,
    /// Whether there is a set value to take out.
    pub can_reset: bool,
    pub reset_hover: Option<Words>,
}

/// A pilot's own values: an unset one is left to the class.
const OWN: Offer = Offer {
    unset: text::class_default,
    can_reset: true,
    reset_hover: Some(text::leave_to_class),
};

/// What the controls ask for: a value to write, or `Some(None)` to take it out.
type Change = Option<Option<Value>>;

fn reset(ui: &mut egui::Ui, hover: Option<Words>) -> bool {
    let mut button = ui.button(text::reset());
    if let Some(hover) = hover {
        button = button.on_hover_text(hover());
    }
    button.clicked()
}

fn set(edits: &mut Edits, key: &'static str, x: f64) {
    edits.insert(key, Some(number(x, DECIMALS)));
}

/// A box that never rewrites a value just by showing it.
fn drag(x: &mut f64, min: f64, max: f64) -> egui::DragValue<'_> {
    egui::DragValue::new(x)
        .range(min..=max)
        .clamp_existing_to_range(false)
        .speed(0.01)
        .max_decimals(DECIMALS.into())
}

fn name_row(ui: &mut egui::Ui, record: &Record, edits: &mut Edits) {
    let mut name = value(record, edits, "name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    ui.horizontal(|ui| {
        ui.label(text::pilot_name());
        let changed = ui
            .add(
                egui::TextEdit::singleline(&mut name)
                    .id_salt("pilot_name")
                    .char_limit(NAME_CHARS)
                    .desired_width(f32::INFINITY),
            )
            .changed();
        if changed {
            let name = (!name.is_empty()).then(|| Value::from(name.as_str()));
            edits.insert("name", name);
        }
    });
}

fn height_row(ui: &mut egui::Ui, record: &Record, edits: &mut Edits) {
    let current = value(record, edits, "height").and_then(Value::as_f64);
    row(ui, text::pilot_height(), |ui| {
        if current.is_some() && reset(ui, OWN.reset_hover) {
            edits.insert("height", None);
        }
        let mut height = current.unwrap_or(1.0);
        let box_ = drag(&mut height, HEIGHT_MIN, HEIGHT_MAX)
            .speed(0.005)
            .min_decimals(2);
        if ui.add(box_).changed() {
            set(edits, "height", height);
        }
    });
}

fn range_row(ui: &mut egui::Ui, record: &Record, edits: &mut Edits) {
    let pal = Palette::of(ui);
    let current = value(record, edits, "style.range").cloned();
    ui.horizontal_wrapped(|ui| {
        ui.label(text::fights_at());
        if ui
            .selectable_label(current.is_none(), text::range_class())
            .on_hover_text(text::leave_to_class())
            .clicked()
        {
            edits.insert("style.range", None);
        }
        let word = current.as_ref().and_then(Value::as_str);
        for (range, name) in RANGES {
            if ui.selectable_label(word == Some(range), name()).clicked() {
                edits.insert("style.range", Some(range.into()));
            }
        }
        if let Some(other) = &current
            && !RANGES.iter().any(|(range, _)| word == Some(range))
        {
            let shown = word.map_or_else(|| other.to_string(), str::to_owned);
            ui.label(RichText::new(text::unknown_target_class(&shown)).color(pal.warn));
        }
    });
}

fn blade_row(ui: &mut egui::Ui, record: &Record, edits: &mut Edits) {
    let current = value(record, edits, "style.blade").and_then(Value::as_f64);
    row(ui, text::takes_up_sword(), |ui| {
        if let Some(change) = number_controls(ui, Start::Chance(BLADE_START), current, OWN) {
            edits.insert("style.blade", change);
        }
    });
}

fn group(ui: &mut egui::Ui, title: &str, specs: &[AiSpec], record: &Record, edits: &mut Edits) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).strong());
    for spec in specs {
        ui.push_id(spec.key, |ui| {
            let current = value(record, edits, spec.key).cloned();
            if let Some(change) = spec_row(ui, spec, current.as_ref(), OWN) {
                edits.insert(spec.key, change);
            }
        });
    }
}

/// One flying or sword value: its controls, what it does, and which way is better.
pub(super) fn spec_row(
    ui: &mut egui::Ui,
    spec: &AiSpec,
    current: Option<&Value>,
    offer: Offer,
) -> Change {
    let change = match spec.start {
        Start::Span(min, max) => {
            let current = current.and_then(span);
            ui.label((spec.label)());
            ui.horizontal_wrapped(|ui| span_controls(ui, (min, max), current, offer))
                .inner
        }
        start => {
            let current = current.and_then(Value::as_f64);
            let mut change = None;
            row(ui, (spec.label)(), |ui| {
                change = number_controls(ui, start, current, offer);
            });
            change
        }
    };
    faint(ui, (spec.help)());
    match spec.better {
        Better::Lower => faint(ui, text::lower_is_better()),
        Better::Higher => faint(ui, text::higher_is_better()),
        Better::Neither => {}
    }
    change
}

fn span(value: &Value) -> Option<(f64, f64)> {
    match value.as_array()?.as_slice() {
        [min, max] => Some((min.as_f64()?, max.as_f64()?)),
        _ => None,
    }
}

/// A chance or a number: a button until there is one, then its box.
fn number_controls(ui: &mut egui::Ui, start: Start, current: Option<f64>, offer: Offer) -> Change {
    let (first, scale) = match start {
        Start::Chance(x) => (x, 100.0),
        Start::Number(x) => (x, 1.0),
        Start::Span(..) => return None,
    };
    let written = |x| Some(Some(number(x, DECIMALS)));
    let Some(current) = current else {
        return if ui.button((offer.unset)()).clicked() {
            written(first)
        } else {
            None
        };
    };
    let mut change = None;
    if !offer.can_reset {
        // The box keeps its id, so a drag or typing in it carries on, when Reset appears.
        ui.skip_ahead_auto_ids(1);
    } else if reset(ui, offer.reset_hover) {
        change = Some(None);
    }
    let mut shown = current * scale;
    let box_ = match start {
        Start::Chance(_) => drag(&mut shown, 0.0, scale)
            .speed(0.5)
            .max_decimals(1)
            .suffix("%"),
        _ => drag(&mut shown, 0.0, NUMBER_MAX),
    };
    if ui.add(box_).changed() {
        change = written(shown / scale);
    }
    change
}

fn span_controls(
    ui: &mut egui::Ui,
    start: (f64, f64),
    current: Option<(f64, f64)>,
    offer: Offer,
) -> Change {
    let Some((mut min, mut max)) = current else {
        return ui
            .button((offer.unset)())
            .clicked()
            .then(|| Some(span_value(start.0, start.1)));
    };
    ui.label(text::span_shortest());
    let mut changed = ui.add(drag(&mut min, SPAN_MIN, NUMBER_MAX)).changed();
    ui.label(text::span_longest());
    let floor = min.clamp(SPAN_MIN, NUMBER_MAX);
    changed |= ui.add(drag(&mut max, floor, NUMBER_MAX)).changed();
    let mut change = changed.then(|| Some(span_value(min, max)));
    if offer.can_reset && reset(ui, offer.reset_hover) {
        change = Some(None);
    }
    change
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The section drawn without a window, at the panel's default width.
    struct Section {
        ctx: egui::Context,
        record: Record,
        edits: Edits,
        game_version: Option<&'static str>,
    }

    impl Section {
        fn new(record: Value, game_version: Option<&'static str>) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Self {
                ctx,
                record: record.as_object().unwrap().clone(),
                edits: Edits::new(),
                game_version,
            }
        }

        /// Each piece of text in the section, and where it is.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(460.0, 8000.0),
                )),
                ..Default::default()
            };
            let mut out = self.ctx.run_ui(input, |ui| {
                show(ui, &self.record, &mut self.edits, self.game_version);
            });
            out.textures_delta.clear();
            let update = out.platform_output.accesskit_update.unwrap();
            let mut found: Vec<_> = update
                .nodes
                .iter()
                // A label's rows of text repeat what the label itself says.
                .filter(|(_, node)| node.role() != egui::accesskit::Role::TextRun)
                .filter_map(|(_, node)| {
                    let words = node.label().or_else(|| node.value())?;
                    let at = node.bounds()?;
                    let middle =
                        egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                    Some((words.to_owned(), middle))
                })
                .collect();
            found.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
            found
        }

        fn settled(&mut self) -> Vec<(String, egui::Pos2)> {
            for _ in 0..30 {
                self.frame(vec![]);
            }
            self.frame(vec![])
        }

        fn count(&mut self, words: &str) -> usize {
            self.settled().iter().filter(|(w, _)| w == words).count()
        }

        /// Clicks the first piece of text that reads `words`.
        fn click(&mut self, words: &str) {
            let found = self.settled();
            let (_, pos) = found.iter().find(|(w, _)| w == words).expect(words);
            let button = |pressed| egui::Event::PointerButton {
                pos: *pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![egui::Event::PointerMoved(*pos), button(true)]);
            self.frame(vec![button(false)]);
        }
    }

    #[test]
    fn each_advanced_value_says_which_way_is_better() {
        let mut section = Section::new(json!({}), None);
        section.click(text::advanced());
        let specs = || SKILL.iter().chain(&SWORD);
        let saying = |better| specs().filter(|s| s.better == better).count();
        assert_eq!(
            section.count(text::lower_is_better()),
            saying(Better::Lower)
        );
        assert_eq!(
            section.count(text::higher_is_better()),
            saying(Better::Higher)
        );
        for spec in specs() {
            assert_eq!(section.count((spec.help)()), 1, "{}", spec.key);
        }
    }

    #[test]
    fn showing_a_record_changes_nothing() {
        for record in [
            json!({}),
            json!({
                "name": "a name longer than twenty four characters",
                "height": 9.5,
                "skill": {"react": 50, "dash": -1, "hd": "high"},
                "melee": {"tempo": [30, 0]},
                "style": {"range": "far", "blade": 2},
            }),
        ] {
            let mut section = Section::new(record, None);
            section.click(text::advanced());
            section.settled();
            assert!(section.edits.is_empty(), "{:?}", section.edits);
        }
    }

    #[test]
    fn an_unset_value_is_written_when_the_user_asks_for_it() {
        let mut section = Section::new(json!({}), None);
        section.click(text::advanced());
        section.click(text::class_default());
        section.click(text::range_close());
        assert_eq!(
            section.edits,
            Edits::from([
                ("style.blade", Some(json!(0.3))),
                ("style.range", Some(json!("close"))),
            ])
        );
        section.click(text::range_class());
        section.click(text::reset());
        assert_eq!(
            section.edits,
            Edits::from([("style.blade", None), ("style.range", None)])
        );
    }

    #[test]
    fn an_old_game_is_named() {
        let note = text::old_pilot_style("0.7.9", game::PILOT_AI_SINCE);
        assert_eq!(Section::new(json!({}), Some("0.7.9")).count(&note), 1);
        let newer = text::old_pilot_style("0.7.10", game::PILOT_AI_SINCE);
        assert_eq!(Section::new(json!({}), Some("0.7.10")).count(&newer), 0);
    }
}
