//! The cards of a machine's page: armour, movement, drag, rack mounts and extra arms, and for a
//! custom TSF its nozzles, cockpit and research.

mod arms;
mod mounts;
mod nozzle;

use std::collections::BTreeSet;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::body::F4_FILE;
use ndiv_mod_manager::equipment::{
    ARMOUR, ARMOUR_PAIRS, DRAG, Document, ItemRef, MOVEMENT, MachineSpec,
};
use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::text;
use serde_json::{Map, Value};

use super::{Palette, TWO_COLUMNS_FROM, VALUE_W, card, either_or, label_cell, trimmed};
use crate::ui::Action;

pub(in crate::ui) use arms::arm_range;
pub(in crate::ui) use mounts::{offset_range, rot_range};
pub(in crate::ui) use nozzle::nozzle_range;

/// Wider than a gun's, for names such as "Right pylon mount".
const LABEL_W: f32 = 140.0;
/// What only a custom TSF's cards need.
#[derive(Clone, Copy)]
pub(super) struct Custom<'a> {
    pub research: &'a BTreeSet<String>,
    pub game_version: Option<&'a str>,
    /// Whether its model has the joints the 3D tool places the exhaust from.
    pub has_joints: bool,
}

/// What the page knows from outside the machine's file.
#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    pub has_body_kit: bool,
    /// Every mod's aim profiles.
    pub profiles: &'a BTreeSet<String>,
}

/// The baseline or the "uses" warning, and Reset, sized so that a row fits one of two columns.
const END_W: f32 = 150.0;

pub(super) fn cards(
    ui: &mut egui::Ui,
    item: &ItemRef,
    doc: &mut Document,
    limits: Option<&Limits>,
    around: Around,
    custom: Option<Custom>,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    ui.label(
        RichText::new(text::players_only())
            .color(pal.faint)
            .size(12.0),
    );
    let can_adjust = item
        .target()
        .eq_ignore_ascii_case(F4_FILE)
        .then_some(around.has_body_kit);
    if ui.available_width() < TWO_COLUMNS_FROM {
        card(ui, text::armour_card(), |ui| armour(ui, item, doc, limits));
        movement_card(ui, doc, limits);
        drag_card(ui, doc, limits);
        mounts::show(ui, doc, limits, can_adjust, actions);
        arms::show(ui, item, doc, limits, around.profiles, can_adjust, actions);
        if let Some(custom) = custom {
            nozzle::cards(ui, item, doc, limits, custom, actions);
        }
        return;
    }
    // Movement is about as tall as the other three together.
    ui.columns(2, |columns| {
        let left = &mut columns[0];
        card(left, text::armour_card(), |ui| {
            armour(ui, item, doc, limits)
        });
        drag_card(left, doc, limits);
        mounts::show(left, doc, limits, can_adjust, actions);
        arms::show(
            left,
            item,
            doc,
            limits,
            around.profiles,
            can_adjust,
            actions,
        );
        movement_card(&mut columns[1], doc, limits);
        if let Some(custom) = custom {
            nozzle::cards(&mut columns[1], item, doc, limits, custom, actions);
        }
    });
}

fn movement_card(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    let pal = Palette::of(ui);
    card(ui, text::movement_card(), |ui| {
        for (group, specs) in MOVEMENT {
            ui.label(RichText::new(group()).color(pal.dim).strong().size(12.0));
            for spec in specs {
                row(ui, doc, (spec.label)(), std::slice::from_ref(spec), limits);
            }
        }
    });
}

fn drag_card(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    let pal = Palette::of(ui);
    card(ui, text::drag_card(), |ui| {
        ui.label(RichText::new(text::drag_trial_note()).color(pal.warn));
        // Only a file the kit lacks is patched on an empty one.
        if doc.game().is_some_and(|game| Map::is_empty(game)) {
            ui.label(RichText::new(text::no_kit_drag()).color(pal.warn));
        }
        for spec in &DRAG {
            row(ui, doc, (spec.label)(), std::slice::from_ref(spec), limits);
        }
    });
}

/// One row a pair while both sides are the same, so that no row hides a second value.
fn armour(ui: &mut egui::Ui, item: &ItemRef, doc: &mut Document, limits: Option<&Limits>) {
    let id = egui::Id::unique((item, "separate armour"));
    let separate = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let linked = !separate && doc.armour_sides_match(limits);
    let labels = [text::same_sides(), text::separate_sides()];
    let picked = ui.horizontal(|ui| either_or(ui, !linked, labels)).inner;
    if let Some(separate) = picked {
        ui.data_mut(|d| d.insert_temp(id, separate));
        if !separate && !doc.armour_sides_match(limits) {
            doc.copy_armour_to_right(limits);
        }
    }
    for spec in &ARMOUR {
        row(ui, doc, (spec.label)(), std::slice::from_ref(spec), limits);
    }
    for pair in &ARMOUR_PAIRS {
        if linked {
            row(ui, doc, (pair.label)(), &pair.sides, limits);
        } else {
            for spec in &pair.sides {
                row(ui, doc, (spec.label)(), std::slice::from_ref(spec), limits);
            }
        }
    }
}

/// Shows the first of `specs` and writes all of them.
fn row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    label: &str,
    specs: &[MachineSpec],
    limits: Option<&Limits>,
) {
    let pal = Palette::of(ui);
    let spec = &specs[0];
    let path = spec.path();
    let limit = limits.and_then(|l| l.machine(spec.key));
    let range = limit
        .and_then(|l| l.range.clone())
        .filter(|r| *r.start() > f64::MIN && *r.end() < f64::MAX);
    let standard = limit.and_then(|l| l.default.as_ref()?.as_f64());
    let decimals = usize::from(spec.decimals);
    let shown = doc
        .machine(spec)
        .or_else(|| doc.machine_fallback(spec, limits));
    let mut value = shown.unwrap_or(0.0);
    ui.horizontal(|ui| {
        let name = label_cell(ui, LABEL_W, label);
        if let Some(range) = &range {
            name.on_hover_text(text::machine_range(*range.start(), *range.end()));
        }
        ui.spacing_mut().slider_width = (ui.available_width() - VALUE_W - END_W - 24.0).max(60.0);
        let slid = range.clone().is_some_and(|range| {
            let slider = egui::Slider::new(&mut value, range)
                .show_value(false)
                .trailing_fill(true)
                .clamping(egui::SliderClamping::Edits)
                .max_decimals(decimals);
            ui.add(slider).changed()
        });
        let (typed_range, speed) = match &range {
            Some(r) => (r.clone(), (r.end() - r.start()) / 400.0),
            None => (0.0..=f64::MAX, 0.05),
        };
        let mut drag = egui::DragValue::new(&mut value)
            .range(typed_range)
            .clamp_existing_to_range(false)
            .max_decimals(decimals)
            .speed(speed);
        drag = drag
            .custom_formatter(move |v, _| match shown {
                Some(_) => trimmed(v, decimals),
                None => "—".to_owned(),
            })
            .custom_parser(|typed| typed.trim().parse().ok());
        let typed = ui.add_sized(vec2(VALUE_W, 20.0), drag).changed();
        if slid || typed {
            doc.set_machine(specs, value, limits);
        }
        // Reset returns a patch to the game's file, and everything else to the standard.
        let baseline = match doc.game_value(&path).and_then(Value::as_f64) {
            Some(games) => text::game_value(&trimmed(games, decimals)),
            None => match doc.inherited_machine(spec) {
                Some(inherited) => text::inherited_value(&trimmed(inherited, decimals)),
                None => {
                    let standard = standard.map(|v| trimmed(v, decimals));
                    text::standard_value(standard.as_deref().unwrap_or("—"))
                }
            },
        };
        let used = doc
            .machine(spec)
            .zip(range.as_ref())
            .and_then(|(asked, range)| {
                let used = asked.clamp(*range.start(), *range.end());
                (used != asked).then(|| text::uses(&trimmed(used, decimals)))
            });
        // One of the two, so that the row fits a column.
        match used {
            Some(used) => {
                ui.label(RichText::new(used).color(pal.warn).size(12.0))
                    .on_hover_text(format!("{}\n{baseline}", text::outside_range()));
            }
            None => {
                ui.label(RichText::new(baseline).color(pal.faint).size(12.0));
            }
        }
        if specs.iter().any(|spec| doc.is_set(&spec.path()))
            && ui
                .small_button(text::reset())
                .on_hover_text(text::reset_hover())
                .clicked()
        {
            doc.reset_machine(specs);
        }
    });
}
