//! The Custom Pilots page: the user's models, each ticked in or out of the game.

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Sense, vec2};
use ndiv_mod_manager::pilots::PilotState;
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::widgets::{caps_label, paint_badge, paint_check};
use super::{
    Action, MenuChoice, column_titles, help_lines, keyed_row, paint_added, paint_selected,
    row_menu, selection_bar, shown_switch, tick_box,
};
use crate::{App, Tab};

/// Where each column sits in a row, shared by the header and the rows.
struct Columns {
    check: f32,
    name: f32,
    name_end: f32,
    format_right: f32,
    added: f32,
    badge_right: f32,
}

impl Columns {
    fn new(rect: egui::Rect) -> Self {
        let badge_right = rect.right() - 10.0;
        let added = badge_right - 184.0;
        let format_right = added - 16.0;
        Self {
            check: rect.left() + 18.0,
            name: rect.left() + 34.0,
            name_end: format_right - 34.0,
            format_right,
            added,
            badge_right,
        }
    }
}

pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;

    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                caps_label(ui, text::installed());
                let on = app
                    .pilot_list
                    .iter()
                    .filter(|p| p.state != PilotState::Off)
                    .count();
                let count = format!("{on}/{}", app.pilot_list.len());
                ui.add(
                    egui::TextEdit::singleline(&mut app.pilot_filter)
                        .hint_text(text::hint_name())
                        .desired_width(ui.available_width() - 48.0),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
            shown_switch(ui, &mut app.pilot_shown, |_| {});
        });

    let filter = app.pilot_filter.trim().to_lowercase();
    let shown: Vec<_> = app
        .pilot_list
        .iter()
        .filter(|p| p.name.to_lowercase().contains(&filter))
        .filter(|p| app.pilot_shown.admits(p.state != PilotState::Off))
        .collect();
    let keys: Vec<String> = shown.iter().map(|p| p.name.to_lowercase()).collect();
    if let Some(on) = selection_bar(ui, &mut app.pilot_selection, &keys, &keys, !app.running) {
        let names = shown
            .iter()
            .filter(|p| app.pilot_selection.contains(&p.name.to_lowercase()))
            .map(|p| p.name.clone())
            .collect();
        actions.push(Action::SetPilots(names, on));
    }
    column_titles(ui, |head| {
        let cols = Columns::new(head);
        vec![
            (cols.name, Align2::LEFT_CENTER, text::col_name()),
            (cols.format_right, Align2::RIGHT_CENTER, text::col_format()),
            (cols.added, Align2::LEFT_CENTER, text::col_added()),
        ]
    });

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let note = |ui: &mut egui::Ui, text: &str| {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(text).color(pal.dim));
                });
            };
            if app.pilot_list.is_empty() {
                note(ui, text::drop_pilot());
            }
            if shown.is_empty() && !app.pilot_list.is_empty() {
                note(ui, text::no_pilot_match());
            }
            for (i, (pilot, key)) in shown.iter().zip(&keys).enumerate() {
                let on = pilot.state != PilotState::Off;
                let (rect, resp) = keyed_row(ui, i, key);
                let cols = Columns::new(rect);
                if app.pilot_selection.contains(key) {
                    paint_selected(ui, rect);
                }
                // The bar marks the pilot in the preview.
                if app.pane.selected.as_ref() == Some(key) {
                    let bar = egui::Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
                    ui.painter().rect_filled(bar, 0.0, pal.accent);
                }
                let y = rect.center().y;
                let text = if on { pal.text } else { pal.dim };
                paint_check(ui, egui::pos2(cols.check, y), on);
                let p = ui.painter();
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    rect.left()..=cols.name_end - 8.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.name, y),
                    Align2::LEFT_CENTER,
                    &pilot.name,
                    FontId::proportional(13.5),
                    text,
                );
                p.text(
                    egui::pos2(cols.format_right, y),
                    Align2::RIGHT_CENTER,
                    &pilot.format,
                    FontId::monospace(12.0),
                    text,
                );
                paint_added(
                    ui,
                    cols.added,
                    y,
                    app.session.added.as_ref().map(|a| &a.pilots),
                    key,
                    if on { pal.dim } else { pal.faint },
                );
                let badge_at = egui::pos2(cols.badge_right, y);
                if app.pane.has_draft(key) {
                    paint_badge(ui, badge_at, text::badge_unsaved(), pal.warn);
                } else if pilot.state == PilotState::InGame {
                    paint_badge(ui, badge_at, text::badge_added_in_game(), pal.info);
                }
                let hover = match pilot.state {
                    PilotState::Off => text::pilot_off(),
                    PilotState::Linked => text::pilot_linked(),
                    PilotState::InGame => text::pilot_in_game(),
                };
                let tick = tick_box(ui, rect, cols.name, key).on_hover_text(hover);
                if tick.clicked() {
                    actions.push(Action::SetPilots(vec![pilot.name.clone()], !on));
                }
                if resp.clicked() {
                    let held = ui.input(|i| i.modifiers);
                    app.pilot_selection
                        .click(key, &keys, held.shift, held.command);
                    actions.push(Action::SelectPilot(key.clone()));
                }
                let resp = resp | tick;
                if resp.secondary_clicked() && app.pilot_selection.context(key) {
                    actions.push(Action::SelectPilot(key.clone()));
                }
                let has_model = !pilot.format.is_empty();
                match row_menu(
                    &resp,
                    app.pilot_selection.len(),
                    text::delete_pilots_menu,
                    None,
                    Some(has_model),
                    None,
                    None,
                ) {
                    Some(MenuChoice::ContactSheet) => {
                        actions.push(Action::ContactSheet(key.clone()));
                    }
                    Some(MenuChoice::Open) => {
                        actions.push(Action::OpenLocation(pilot.path.clone()));
                    }
                    Some(MenuChoice::Delete) => {
                        actions.push(Action::AskDelete(Tab::Pilots, app.pilot_selection.keys()));
                    }
                    // Pilots are not given an Edit entry.
                    Some(
                        MenuChoice::Edit
                        | MenuChoice::PlayIn(_)
                        | MenuChoice::Move(_)
                        | MenuChoice::NewFolder,
                    )
                    | None => {}
                }
            }

            let (gap, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
            ui.painter().hline(
                gap.x_range(),
                gap.center().y,
                egui::Stroke::new(1.0, pal.line),
            );
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    help_lines(
                        ui,
                        &[
                            text::help_drop_pilot(),
                            text::help_preview_pilot(),
                            text::help_tick_pilot(),
                            text::help_pick_character(),
                        ],
                    );
                });
        });
}
