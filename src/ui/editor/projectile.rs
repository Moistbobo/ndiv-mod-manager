//! The card for what a gun or a pauldron rack fires.

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::{Document, ModelSlot};
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{
    Control, FIELDS, FieldSpec, Launcher, MISSILE_SPEED, MODEL_SCALE, MODEL_SCALE_RANGE,
    ProjectileKind, TRACER_COLOR,
};
use ndiv_mod_manager::render::commas;
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::Nose;
use serde_json::Value;

use super::{
    Palette, Turns, VALUE_W, game_shown, note, note_width, one_of, reset_or_default, row_end,
    row_label, trimmed,
};
use crate::ui::Action;

/// The most triangles a projectile's model can have without a warning. A rack keeps up to 48
/// missiles in the air, which at this size is about 1 million triangles.
const HEAVY_PROJECTILE_TRIANGLES: usize = 20_000;

/// What the model rows need besides the document they change.
pub(super) struct Models<'a> {
    /// The item as it is in the mod, which a rack's model goes back to.
    pub saved: &'a Document,
    /// The converted models picked and not yet saved.
    pub turns: &'a Turns,
    pub actions: &'a mut Vec<Action>,
}

/// What a row says about the row in the other card that acts on the same thing. `key` is a
/// stat's or a projectile field's.
pub(super) fn link_note(
    doc: &Document,
    group: Card,
    key: &str,
    limits: Option<&Limits>,
) -> Option<String> {
    // A rack has no stats.
    if doc.launcher() != Launcher::Gun {
        return None;
    }
    let kind = doc.projectile_kind()?;
    let field = |key| {
        let spec = FIELDS.iter().find(|spec| spec.key == key)?;
        doc.field_number(spec)
    };
    let flies = |own: Option<f64>| {
        let top = doc.projectile_top_speed(limits);
        own.map(|v| trimmed(v.min(top), 0))
    };
    match (group, key) {
        (Card::Firepower, "speed") => match kind {
            ProjectileKind::Missile => {
                let own = field("speed").unwrap_or(MISSILE_SPEED);
                flies(Some(own)).map(|v| text::link_missile_speed(&v))
            }
            ProjectileKind::Beam => None,
            _ => flies(field("speed")).map(|v| text::link_speed_replaced(&v)),
        },
        (Card::Projectile, "speed") => {
            let taken = matches!(kind, ProjectileKind::Round | ProjectileKind::Explosive);
            (taken && field("speed").is_none()).then(|| text::link_speed_taken().to_owned())
        }
        (Card::Firepower, "pen") => field("pierce")
            .filter(|v| *v > 0.0)
            .map(|v| text::link_also_pierce(&trimmed(v, 0))),
        (Card::Projectile, "pierce") => doc
            .effective("pen", limits)
            .filter(|v| *v > 0.0)
            .map(|v| text::link_also_penetration(&trimmed(v, 2))),
        _ => None,
    }
}

/// Which of the two cards a row is in: both have a `speed`.
#[derive(Clone, Copy)]
pub(super) enum Card {
    Firepower,
    Projectile,
}

/// Under its row, in line with the slider.
pub(super) fn link_row(ui: &mut egui::Ui, note: Option<String>) {
    let Some(note) = note else { return };
    let pal = Palette::of(ui);
    ui.horizontal(|ui| {
        row_label(ui, "", "");
        ui.add(egui::Label::new(RichText::new(note).color(pal.dim).size(12.0)).wrap());
    });
}

pub(super) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    game_version: Option<&str>,
    models: &mut Models,
) {
    let pal = Palette::of(ui);
    if let Some(v) = game_version.filter(|v| game::is_older(v, game::PROJECTILE_SINCE)) {
        note(
            ui,
            &text::old_projectile(v, game::PROJECTILE_SINCE),
            pal.warn,
        );
    }
    let launcher = doc.launcher();
    if launcher == Launcher::Gun {
        ui.label(
            RichText::new(text::ai_wing_note())
                .color(pal.faint)
                .size(12.0),
        );
    }
    if doc.projectile_kind().is_none() {
        let word = doc.projectile_kind_word();
        let message = match launcher {
            Launcher::Gun => text::unknown_projectile_kind(&word),
            Launcher::Rack => text::rack_cannot_fire(&word),
        };
        note(ui, &message, pal.warn);
    }
    kind_row(ui, doc);
    let Some(kind) = doc.projectile_kind() else {
        return;
    };
    for spec in FIELDS.iter().filter(|spec| spec.kinds.contains(&kind)) {
        if spec.key == "tracer.width" {
            color_row(ui, doc);
        }
        match spec.control {
            Control::Checkbox => flag_row(ui, doc, spec, limits),
            Control::Number(places) => number_row(ui, doc, spec, 1.0, places, limits),
            Control::Percent => number_row(ui, doc, spec, 100.0, 0, limits),
        }
        link_row(ui, link_note(doc, Card::Projectile, spec.key, limits));
    }
    if MODEL_SCALE[0].kinds.contains(&kind) {
        model_row(ui, doc, ModelSlot::Projectile, models);
        if doc.model(ModelSlot::Projectile).is_some() {
            number_row(ui, doc, &MODEL_SCALE[0], 1.0, 2, limits);
        }
    }
}

/// A model's file, and for one that was just converted, which way its nose points.
pub(super) fn model_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    slot: ModelSlot,
    models: &mut Models,
) {
    let (label, help) = match slot {
        ModelSlot::Projectile => (text::model_row(), text::projectile_model_help()),
        ModelSlot::Rack => (text::rack_card(), text::rack_model_help()),
    };
    let model = doc.model(slot).map(str::to_owned);
    let turn = model
        .as_deref()
        .and_then(|m| models.turns.get(m.strip_prefix("res://")?));
    ui.horizontal_wrapped(|ui| {
        row_label(ui, label, help);
        let shown = model.as_deref().map(|m| m.rsplit('/').next().unwrap_or(m));
        let name = ui.label(shown.unwrap_or(text::no_model()));
        if let Some(full) = &model {
            name.on_hover_text(full);
        }
        if ui.button(text::choose_file()).on_hover_text(help).clicked() {
            models.actions.push(Action::PickModel(slot));
        }
        let reset = if doc.is_patch() {
            row_end(ui, doc, slot.path(), game_shown(doc, slot.path()))
        } else if slot == ModelSlot::Rack {
            // A rack can't be without a model, so it goes back to the saved one.
            reset_or_default(ui, model.as_deref() != models.saved.model(slot))
        } else {
            reset_or_default(ui, model.is_some())
        };
        if reset {
            match models.saved.model(slot) {
                Some(saved) if slot == ModelSlot::Rack && !doc.is_patch() => {
                    doc.set_model(slot, saved);
                }
                _ => doc.reset_model(slot),
            }
        }
    });
    let Some(turn) = turn else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::nose_label(), text::nose_help());
        let mut nose = turn.nose;
        egui::ComboBox::from_id_salt(("nose", slot.path()))
            .selected_text(nose_name(nose))
            .show_ui(ui, |ui| {
                for option in Nose::ALL {
                    ui.selectable_value(&mut nose, option, nose_name(option));
                }
            })
            .response
            .on_hover_text(text::nose_help());
        if nose != turn.nose {
            models.actions.push(Action::TurnModel(slot, nose));
        }
    });
    let triangles = turn.model.info.triangles;
    if slot == ModelSlot::Projectile && triangles > HEAVY_PROJECTILE_TRIANGLES {
        note(
            ui,
            &text::model_heavy(&commas(triangles)),
            Palette::of(ui).warn,
        );
    }
}

fn nose_name(nose: Nose) -> &'static str {
    match nose {
        Nose::Forward => text::nose_forward(),
        Nose::Back => text::nose_back(),
        Nose::Right => text::nose_right(),
        Nose::Left => text::nose_left(),
        Nose::Up => text::nose_up(),
        Nose::Down => text::nose_down(),
    }
}

fn kind_row(ui: &mut egui::Ui, doc: &mut Document) {
    let path = ["projectile", "kind"];
    let kinds = doc.launcher().kinds();
    let help = match doc.launcher() {
        Launcher::Gun => text::projectile_kind_help(),
        Launcher::Rack => text::rack_kind_help(),
    };
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::projectile_kind(), help);
        let kind = doc.projectile_kind();
        let on = kinds.iter().position(|k| Some(*k) == kind);
        if let Some(picked) = one_of(ui, on, kinds.iter().map(|k| k.label())) {
            doc.set_projectile_kind(kinds[picked]);
        }
        let games = game_shown(doc, &path)
            .map(|word| ProjectileKind::parse(&word).map_or(word, |kind| kind.label().to_owned()));
        if row_end(ui, doc, &path, games) {
            doc.reset_projectile_kind();
        }
    });
}

/// `scale` is what one of the file's units is in the shown one.
pub(super) fn number_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    spec: &FieldSpec,
    scale: f64,
    places: u8,
    limits: Option<&Limits>,
) {
    let pal = Palette::of(ui);
    let is_speed = spec.key == "speed";
    let limit = limits.and_then(|l| l.projectile(spec.key));
    let range = limit.and_then(|l| l.range.as_ref());
    let default = limit.and_then(|l| l.default.as_ref()?.as_f64());
    let is_scale = spec.key == "model_scale";
    let default = default.or(is_scale.then_some(1.0));
    let min = range.map(|r| *r.start()).filter(|min| *min > f64::MIN);
    let min = min.or(is_scale.then_some(*MODEL_SCALE_RANGE.start()));
    let max = if is_scale {
        Some(*MODEL_SCALE_RANGE.end())
    } else if is_speed {
        Some(doc.projectile_top_speed(limits))
    } else {
        range.map(|r| *r.end()).filter(|max| *max < f64::MAX)
    };
    let unset = match (is_speed, doc.launcher(), doc.projectile_kind()) {
        (true, Launcher::Rack, _) | (true, _, Some(ProjectileKind::Missile)) => Some(MISSILE_SPEED),
        (true, Launcher::Gun, _) => doc.effective("speed", limits),
        (false, ..) => default,
    };
    let help = match (doc.launcher(), spec.key) {
        (Launcher::Rack, "speed") => text::rack_speed_help(),
        (Launcher::Rack, "damage") => text::rack_burst_damage_help(),
        _ => (spec.help)(),
    };
    let set = doc.field_number(spec);
    let shown = set.or(unset);
    let mut value = shown.map_or(0.0, |v| v * scale);
    let decimals = if scale == 1.0 { usize::from(places) } else { 0 };
    let low = min.unwrap_or(spec.slider.0) * scale;
    let high = max.unwrap_or(spec.slider.1) * scale;
    let path = spec.path();
    ui.horizontal(|ui| {
        row_label(ui, (spec.label)(), help);
        ui.spacing_mut().slider_width =
            (ui.available_width() - VALUE_W - note_width(ui, doc) - 24.0).max(80.0);
        let slider = egui::Slider::new(&mut value, low..=high)
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(decimals);
        let slid = ui.add(slider).changed();
        let typed_range = min.map_or(0.0, |v| v * scale)..=max.map_or(f64::MAX, |v| v * scale);
        let mut drag = egui::DragValue::new(&mut value)
            .range(typed_range)
            .clamp_existing_to_range(false)
            .max_decimals(decimals)
            .speed((high - low) / 400.0)
            .suffix(match (shown, scale == 1.0) {
                (None, _) => "",
                (Some(_), true) => spec.unit,
                (Some(_), false) => " %",
            });
        if shown.is_none() {
            drag = drag
                .custom_formatter(|_, _| "—".to_owned())
                .custom_parser(|typed| typed.trim().parse().ok());
        }
        let typed = ui
            .add_sized(vec2(VALUE_W, 20.0), drag)
            .on_hover_text(help)
            .changed();
        if slid || typed {
            doc.set_field_number(spec, value / scale, limits);
            if let Some(default) = default {
                doc.drop_default(&path, |_| default);
            }
        }
        if let Some(asked) = doc.field_number(spec) {
            let used = asked.max(min.unwrap_or(f64::MIN));
            let used = used.min(if is_speed {
                doc.projectile_top_speed(limits)
            } else {
                max.unwrap_or(f64::MAX)
            });
            if used != asked {
                let used = trimmed(used * scale, decimals);
                ui.label(RichText::new(text::uses(&used)).color(pal.warn).size(12.0))
                    .on_hover_text(text::outside_range());
            }
        }
        let games = doc.game_value(&path).and_then(Value::as_f64).or(default);
        let games = games.map(|v| trimmed(v * scale, decimals));
        if row_end(ui, doc, &path, games) {
            doc.reset(&path);
        }
    });
}

pub(super) fn flag_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    spec: &FieldSpec,
    limits: Option<&Limits>,
) {
    let default = limits
        .and_then(|l| l.projectile(spec.key)?.default.as_ref()?.as_bool())
        .unwrap_or(true);
    let path = spec.path();
    ui.horizontal(|ui| {
        row_label(ui, (spec.label)(), (spec.help)());
        let mut on = doc.field_flag(spec).unwrap_or(default);
        if ui
            .checkbox(&mut on, "")
            .on_hover_text((spec.help)())
            .changed()
        {
            doc.set_field_flag(spec, on);
            doc.drop_default(&path, |_| default);
        }
        if row_end(ui, doc, &path, game_shown(doc, &path)) {
            doc.reset(&path);
        }
    });
}

/// An unset colour starts the picker at white, and is written only once one is picked.
fn color_row(ui: &mut egui::Ui, doc: &mut Document) {
    ui.horizontal(|ui| {
        row_label(ui, text::tracer_color(), text::tracer_color_help());
        let set = doc.tracer_color();
        let mut color = set.unwrap_or([255; 3]);
        if ui.color_edit_button_srgb(&mut color).changed() {
            doc.set_tracer_color(color);
        }
        if set.is_none() {
            let pal = Palette::of(ui);
            ui.label(RichText::new("—").color(pal.faint));
        }
        if row_end(ui, doc, TRACER_COLOR, game_shown(doc, TRACER_COLOR)) {
            doc.reset(TRACER_COLOR);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(json: &str) -> [Option<String>; 4] {
        let doc = Document::parse(json.as_bytes()).unwrap();
        [
            (Card::Firepower, "speed"),
            (Card::Projectile, "speed"),
            (Card::Firepower, "pen"),
            (Card::Projectile, "pierce"),
        ]
        .map(|(card, key)| link_note(&doc, card, key, None))
    }

    #[test]
    fn a_row_says_what_the_other_card_does_to_it() {
        let taken = Some(text::link_speed_taken().to_owned());
        assert_eq!(notes("{}"), [None, taken.clone(), None, None]);
        assert_eq!(
            notes(r#"{"projectile":{"speed":450}}"#),
            [Some(text::link_speed_replaced("450")), None, None, None]
        );
        assert_eq!(
            notes(r#"{"projectile":{"kind":"missile"}}"#),
            [Some(text::link_missile_speed("250")), None, None, None]
        );
        assert_eq!(
            notes(r#"{"projectile":{"kind":"beam"}}"#),
            [None, None, None, None]
        );
        assert_eq!(
            notes(r#"{"stats":{"pen":0.7},"projectile":{"pierce":3}}"#),
            [
                None,
                taken,
                Some(text::link_also_pierce("3")),
                Some(text::link_also_penetration("0.7")),
            ]
        );
    }
}
