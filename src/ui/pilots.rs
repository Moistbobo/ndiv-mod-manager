//! The Custom Pilots page: the user's models, each ticked in or out of the game.

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Sense, vec2};
use ndiv_mod_manager::collection::Ticks;
use ndiv_mod_manager::folders::Folders;
use ndiv_mod_manager::pilots::{Pilot, PilotState};
use ndiv_mod_manager::text;

use super::folders;
use super::rows::Folder as FolderRow;
use super::theme::Palette;
use super::widgets::{caps_label, cell, filter_box, paint_badge, paint_check};
use super::{
    Action, INDENT, MenuChoice, column_titles, delete_pressed, help_lines, keyed_row, list_keys,
    paint_added, paint_selected, row_menu, selection_bar, shown_switch, skip_row, tick_box,
};
use crate::{App, FolderDialog, FolderKind, Tab};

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

enum Row<'a> {
    Folder(FolderRow<'a>),
    Pilot { pilot: &'a Pilot, filed: bool },
}

pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let takes_keys = list_keys(ui);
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
                let width = ui.available_width() - 48.0;
                let hint = text::hint_name();
                filter_box(ui, &mut app.pilot_filter, hint, width, takes_keys);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
            shown_switch(ui, &mut app.pilot_shown, |ui| {
                if app.session.pilot_folders.is_some() {
                    folders::buttons(ui, FolderKind::Pilots, actions);
                }
            });
        });

    let filter = app.pilot_filter.trim().to_lowercase();
    let filtering = !filter.is_empty();
    let folders = app.session.pilot_folders.as_ref();
    let names = folders.map(Folders::names).unwrap_or_default();
    let everything = app.pilot_shown.admits(true) && app.pilot_shown.admits(false);
    let matches = |p: &Pilot| p.name.to_lowercase().contains(&filter);
    let admits = |p: &Pilot| app.pilot_shown.admits(p.state != PilotState::Off);
    let mut rows = Vec::new();
    for name in names.into_iter().map(Some).chain([None]) {
        let members: Vec<&Pilot> = app
            .pilot_list
            .iter()
            .filter(|p| folders.and_then(|f| f.of(&p.name.to_lowercase())) == name)
            .collect();
        let visible: Vec<&Pilot> = members
            .iter()
            .copied()
            .filter(|p| matches(p) && admits(p))
            .collect();
        let Some(name) = name else {
            rows.extend(visible.into_iter().map(|pilot| Row::Pilot {
                pilot,
                filed: false,
            }));
            continue;
        };
        // An empty folder is there to be filled.
        let empty = members.is_empty() && !filtering && everything;
        if visible.is_empty() && !empty {
            continue;
        }
        let total = members.len();
        let on = members
            .iter()
            .filter(|p| p.state != PilotState::Off)
            .count();
        let ticks = match on {
            0 => Ticks::Off,
            on if on == total => Ticks::On,
            _ => Ticks::Partly,
        };
        let open = app.pilot_unfolded_folders.contains(name) || filtering;
        rows.push(Row::Folder(FolderRow {
            name,
            open,
            ticks,
            on,
            total,
            ids: members.iter().map(|p| p.name.as_str()).collect(),
            members: Vec::new(),
        }));
        if open {
            rows.extend(
                visible
                    .into_iter()
                    .map(|pilot| Row::Pilot { pilot, filed: true }),
            );
        }
    }
    let pilot_lines = || {
        rows.iter().filter_map(|row| match row {
            Row::Pilot { pilot, filed } => Some((*pilot, *filed)),
            Row::Folder(_) => None,
        })
    };
    let keys: Vec<String> = pilot_lines()
        .map(|(pilot, _)| pilot.name.to_lowercase())
        .collect();
    let switch = selection_bar(
        ui,
        &mut app.pilot_selection,
        &keys,
        &keys,
        !app.running,
        takes_keys,
    );
    if takes_keys && !app.pilot_selection.is_empty() && delete_pressed(ui) {
        actions.push(Action::AskDelete(Tab::Pilots, app.pilot_selection.keys()));
    }
    if let Some(on) = switch {
        let names = pilot_lines()
            .filter(|(pilot, _)| app.pilot_selection.contains(&pilot.name.to_lowercase()))
            .map(|(pilot, _)| pilot.name.clone())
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

    let folder_names = app.session.pilot_folders.as_ref().map(Folders::names);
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
            if rows.is_empty() && !app.pilot_list.is_empty() {
                note(ui, text::no_pilot_match());
            }
            for (i, row) in rows.iter().enumerate() {
                if skip_row(ui) {
                    continue;
                }
                let (pilot, filed) = match row {
                    Row::Folder(folder) => {
                        if folders::row(ui, i, folder, FolderKind::Pilots, actions)
                            && !app.pilot_unfolded_folders.remove(folder.name)
                        {
                            app.pilot_unfolded_folders.insert(folder.name.to_owned());
                        }
                        continue;
                    }
                    Row::Pilot { pilot, filed } => (*pilot, *filed),
                };
                let depth = if filed { INDENT } else { 0.0 };
                let key = &pilot.name.to_lowercase();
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
                paint_check(ui, egui::pos2(cols.check + depth, y), on);
                let name_x = cols.name + depth;
                let (_, name_cut) = cell(
                    ui,
                    egui::pos2(name_x, y),
                    Align2::LEFT_CENTER,
                    &pilot.name,
                    FontId::proportional(13.5),
                    text,
                    cols.name_end - 8.0 - name_x,
                );
                let p = ui.painter();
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
                let tick = tick_box(ui, rect, cols.name + depth, key).on_hover_text(hover);
                if tick.clicked() {
                    actions.push(Action::SetPilots(vec![pilot.name.clone()], !on));
                }
                if resp.clicked() {
                    let held = ui.input(|i| i.modifiers);
                    app.pilot_selection
                        .click(key, &keys, held.shift, held.command);
                    actions.push(Action::SelectPilot(key.clone()));
                }
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    let ids: Vec<String> = if app.pilot_selection.contains(key) {
                        pilot_lines()
                            .filter(|(p, _)| app.pilot_selection.contains(&p.name.to_lowercase()))
                            .map(|(p, _)| p.name.to_lowercase())
                            .collect()
                    } else {
                        vec![key.clone()]
                    };
                    if !ids.is_empty() {
                        resp.dnd_set_drag_payload(folders::DraggedItems {
                            kind: FolderKind::Pilots,
                            ids,
                        });
                    }
                }
                let resp = if name_cut {
                    resp.on_hover_text(&pilot.name)
                } else {
                    resp
                };
                let resp = resp | tick;
                if resp.secondary_clicked() && app.pilot_selection.context(key) {
                    actions.push(Action::SelectPilot(key.clone()));
                }
                let has_model = !pilot.format.is_empty();
                let mut moving = Vec::new();
                if resp.context_menu_opened() || resp.secondary_clicked() {
                    for (p, _) in pilot_lines() {
                        let k = p.name.to_lowercase();
                        if app.pilot_selection.contains(&k) {
                            moving.push(k);
                        }
                    }
                }
                let move_to = folder_names
                    .as_deref()
                    .map(|names| (names, !moving.is_empty()));
                match row_menu(
                    &resp,
                    app.pilot_selection.len(),
                    text::delete_pilots_menu,
                    None,
                    Some(has_model),
                    None,
                    move_to,
                    None,
                ) {
                    Some(MenuChoice::Move(to)) => {
                        actions.push(Action::MoveToFolder(FolderKind::Pilots, moving, to));
                    }
                    Some(MenuChoice::NewFolder) => {
                        actions.push(Action::AskFolder(
                            FolderKind::Pilots,
                            FolderDialog::New {
                                name: String::new(),
                                ids: moving,
                            },
                        ));
                    }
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
                    Some(MenuChoice::Edit | MenuChoice::PlayIn(_) | MenuChoice::Shift(_))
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
