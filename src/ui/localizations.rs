//! The Localizations page: the user's `.po` translations, each ticked in or out of the game.

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Sense, vec2};
use ndiv_mod_manager::game;
use ndiv_mod_manager::localizations::LocalizationState;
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
    language_right: f32,
    added: f32,
    badge_right: f32,
}

impl Columns {
    fn new(rect: egui::Rect) -> Self {
        let badge_right = rect.right() - 10.0;
        let added = badge_right - 184.0;
        let language_right = added - 16.0;
        Self {
            check: rect.left() + 18.0,
            name: rect.left() + 34.0,
            name_end: language_right - 72.0,
            language_right,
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
                    .localization_list
                    .iter()
                    .filter(|l| l.state != LocalizationState::Off)
                    .count();
                let count = format!("{on}/{}", app.localization_list.len());
                ui.add(
                    egui::TextEdit::singleline(&mut app.localization_filter)
                        .hint_text(text::hint_name())
                        .desired_width(ui.available_width() - 48.0),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
            shown_switch(ui, &mut app.localization_shown);
            let old_game = app
                .game_version
                .as_deref()
                .filter(|v| game::is_older(v, game::TRANSLATIONS_SINCE));
            if let Some(v) = old_game {
                let warning = text::old_game_translations(v, game::TRANSLATIONS_SINCE);
                ui.label(RichText::new(warning).color(pal.warn).size(12.0));
            }
        });

    let filter = app.localization_filter.trim().to_lowercase();
    let shown: Vec<_> = app
        .localization_list
        .iter()
        .filter(|l| l.name.to_lowercase().contains(&filter))
        .filter(|l| {
            app.localization_shown
                .admits(l.state != LocalizationState::Off)
        })
        .collect();
    let keys: Vec<String> = shown.iter().map(|l| l.name.to_lowercase()).collect();
    if let Some(on) = selection_bar(ui, &mut app.localization_selection, &keys, !app.running) {
        let names = shown
            .iter()
            .filter(|l| app.localization_selection.contains(&l.name.to_lowercase()))
            .map(|l| l.name.clone())
            .collect();
        actions.push(Action::SetLocalizations(names, on));
    }
    column_titles(ui, |head| {
        let cols = Columns::new(head);
        vec![
            (cols.name, Align2::LEFT_CENTER, text::col_name()),
            (
                cols.language_right,
                Align2::RIGHT_CENTER,
                text::col_language(),
            ),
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
            if app.localization_list.is_empty() {
                note(ui, text::drop_translation());
            } else if shown.is_empty() {
                note(ui, text::no_translation_match());
            }
            for (i, (file, key)) in shown.iter().zip(&keys).enumerate() {
                let on = file.state != LocalizationState::Off;
                let (rect, resp) = keyed_row(ui, i, key);
                let cols = Columns::new(rect);
                if app.localization_selection.contains(key) {
                    paint_selected(ui, rect);
                }
                let y = rect.center().y;
                let color = if on { pal.text } else { pal.dim };
                paint_check(ui, egui::pos2(cols.check, y), on);
                let p = ui.painter();
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    rect.left()..=cols.name_end - 8.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.name, y),
                    Align2::LEFT_CENTER,
                    &file.name,
                    FontId::proportional(13.5),
                    color,
                );
                p.text(
                    egui::pos2(cols.language_right, y),
                    Align2::RIGHT_CENTER,
                    &file.language,
                    FontId::monospace(12.0),
                    color,
                );
                paint_added(
                    ui,
                    cols.added,
                    y,
                    app.added.as_ref().map(|a| &a.localizations),
                    key,
                    if on { pal.dim } else { pal.faint },
                );
                if file.state == LocalizationState::InGame {
                    let at = egui::pos2(cols.badge_right, y);
                    paint_badge(ui, at, text::badge_added_in_game(), pal.info);
                }
                let hover = match file.state {
                    LocalizationState::Off => text::translation_off(),
                    LocalizationState::Linked => text::translation_linked(),
                    LocalizationState::InGame => text::translation_in_game(),
                };
                let tick = tick_box(ui, rect, cols.name, key).on_hover_text(hover);
                if tick.clicked() {
                    actions.push(Action::SetLocalizations(vec![file.name.clone()], !on));
                }
                if resp.clicked() {
                    let held = ui.input(|i| i.modifiers);
                    app.localization_selection
                        .click(key, &keys, held.shift, held.command);
                }
                let resp = resp | tick;
                if resp.secondary_clicked() {
                    app.localization_selection.context(key);
                }
                match row_menu(
                    &resp,
                    app.localization_selection.len(),
                    text::delete_translations_menu,
                    None,
                    None,
                ) {
                    Some(MenuChoice::Open) => {
                        actions.push(Action::OpenLocation(file.path.clone()));
                    }
                    Some(MenuChoice::Delete) => {
                        actions.push(Action::AskDelete(
                            Tab::Localizations,
                            app.localization_selection.keys(),
                        ));
                    }
                    // There is nothing to edit here.
                    Some(MenuChoice::Edit) | Some(MenuChoice::ContactSheet) | None => {}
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
                            text::help_drop_translation(),
                            text::help_tick_translation(),
                            text::help_pick_language(),
                        ],
                    );
                });
        });
}
