//! The card for what a gun or a pauldron rack fires.

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::equipment::Document;
use ndiv_mod_manager::game;
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::projectile::{
    Control, FIELDS, FieldSpec, Launcher, MISSILE_SPEED, ProjectileKind, TRACER_COLOR,
};
use ndiv_mod_manager::text;
use serde_json::Value;

use super::{Palette, VALUE_W, game_shown, note, note_width, one_of, row_end, row_label, trimmed};

pub(super) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    game_version: Option<&str>,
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
    let min = range.map(|r| *r.start()).filter(|min| *min > f64::MIN);
    let max = if is_speed {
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
            (ui.available_width() - VALUE_W - note_width(doc) - 24.0).max(80.0);
        let slider = egui::Slider::new(&mut value, low..=high)
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(decimals);
        let slid = ui.add(slider).changed();
        let typed_low = min.unwrap_or(spec.slider.0.min(0.0)) * scale;
        let typed_range = typed_low..=max.map_or(f64::MAX, |v| v * scale);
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
