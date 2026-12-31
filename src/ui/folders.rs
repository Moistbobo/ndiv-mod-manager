//! Folders in the mod list: their rows, and the dialogs that name, delete and fill them.

use std::collections::BTreeMap;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::collection::Ticks;
use ndiv_mod_manager::profiles::MAX_NAME;
use ndiv_mod_manager::text;

use super::rows::Folder;
use super::theme::Palette;
use super::widgets::{self, badge_width, paint_badge, paint_check, paint_fold, paint_partial};
use super::{Action, Columns, INDENT, keyed_row, tick_box};
use crate::{App, FolderDialog, FolderKind};

/// What a mod or pilot row carries while it is dragged onto a folder.
pub struct DraggedItems {
    pub kind: FolderKind,
    pub ids: Vec<String>,
}

/// Returns whether the row was clicked to fold or unfold it.
pub fn row(
    ui: &mut egui::Ui,
    index: usize,
    folder: &Folder,
    kind: FolderKind,
    actions: &mut Vec<Action>,
) -> bool {
    let pal = Palette::of(ui);
    let key = format!("folder:{}", folder.name);
    let (rect, resp) = keyed_row(ui, index, &key);
    let cols = Columns::new(rect);
    let y = rect.center().y;
    let drop_target = resp.container_contains_pointer()
        && egui::DragAndDrop::payload::<DraggedItems>(ui.ctx())
            .is_some_and(|items| items.kind == kind);
    if drop_target {
        ui.painter()
            .rect_filled(rect, 0.0, pal.accent.gamma_multiply(0.18));
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0, pal.accent),
            egui::StrokeKind::Inside,
        );
        if ui.input(|i| i.pointer.any_released())
            && let Some(items) = egui::DragAndDrop::take_payload::<DraggedItems>(ui.ctx())
        {
            actions.push(Action::MoveToFolder(
                items.kind,
                items.ids.to_vec(),
                Some(folder.name.to_owned()),
            ));
        }
    }
    let check = egui::pos2(cols.check, y);
    match folder.ticks {
        Ticks::Partly => paint_partial(ui, check),
        Ticks::On => paint_check(ui, check, true),
        Ticks::Off => paint_check(ui, check, false),
    }
    paint_fold(ui, egui::pos2(cols.name + 4.0, y), folder.open, pal.dim);
    let count = text::folder_on(folder.on, folder.total);
    let room = badge_width(ui, &count) + 6.0;
    let name_end = cols.name_end - 8.0 - room;
    let (name, cut) = widgets::cell(
        ui,
        egui::pos2(cols.name + INDENT, y),
        Align2::LEFT_CENTER,
        folder.name,
        FontId::proportional(13.5),
        pal.text,
        name_end - cols.name - INDENT,
    );
    let resp = if cut {
        resp.on_hover_text(folder.name)
    } else {
        resp
    };
    let right = name.right() + room;
    paint_badge(ui, egui::pos2(right, y), &count, pal.dim);

    let tick = tick_box(ui, rect, cols.name, &key);
    if tick.clicked() && folder.total > 0 {
        let own = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        match kind {
            FolderKind::Mods => actions.push(Action::SetSelected(
                own(&folder.ids),
                folder.members.iter().map(|id| id.to_string()).collect(),
                folder.ticks != Ticks::On,
            )),
            FolderKind::Pilots => actions.push(Action::SetPilots(
                own(&folder.ids),
                folder.ticks != Ticks::On,
            )),
        }
    }
    let clicked = resp.clicked();
    (resp | tick).context_menu(|ui| {
        if ui.button(text::rename_more()).clicked() {
            actions.push(Action::AskFolder(
                kind,
                FolderDialog::Rename {
                    from: folder.name.to_owned(),
                    to: folder.name.to_owned(),
                },
            ));
            ui.close();
        }
        if ui.button(text::delete_folder_more()).clicked() {
            actions.push(Action::AskFolder(
                kind,
                FolderDialog::Delete(folder.name.to_owned()),
            ));
            ui.close();
        }
    });
    clicked
}

/// The buttons at the right of the switch above a list.
pub fn buttons(ui: &mut egui::Ui, kind: FolderKind, actions: &mut Vec<Action>) {
    if kind == FolderKind::Mods
        && ui
            .add(egui::Button::new(text::auto_categorize()))
            .on_hover_text(text::auto_categorize_hover())
            .clicked()
    {
        actions.push(Action::AskSort);
    }
    let hover = match kind {
        FolderKind::Mods => text::new_folder_hover(),
        FolderKind::Pilots => text::new_pilot_folder_hover(),
    };
    if ui
        .add(egui::Button::new(text::new_folder()))
        .on_hover_text(hover)
        .clicked()
    {
        actions.push(Action::AskFolder(
            kind,
            FolderDialog::New {
                name: String::new(),
                ids: Vec::new(),
            },
        ));
    }
}

/// Escape or a click outside cancels.
pub fn dialog(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let Some((kind, dialog)) = &mut app.folder_dialog else {
        return;
    };
    let kind = *kind;
    let folders = match kind {
        FolderKind::Mods => app.session.folders.as_ref(),
        FolderKind::Pilots => app.session.pilot_folders.as_ref(),
    };
    let Some(folders) = folders else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("folder_dialog"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(380.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let title = |ui: &mut egui::Ui, text: String| {
                ui.add(egui::Label::new(RichText::new(text).size(17.0).strong()).wrap());
            };
            let (confirm, problem) = match dialog {
                FolderDialog::New { name, .. } => {
                    title(ui, text::new_folder().into());
                    name_box(ui, name);
                    // A name in use files the mods in that folder.
                    let problem = match folders.check_name(name, None) {
                        Err(e) if e != text::folder_exists() => Some(e),
                        _ => None,
                    };
                    (text::create(), problem)
                }
                FolderDialog::Rename { from, to } => {
                    title(ui, text::rename_folder(from));
                    name_box(ui, to);
                    (text::rename(), folders.check_name(to, Some(from)).err())
                }
                FolderDialog::Delete(name) => {
                    title(ui, text::delete_folder_q(name));
                    let stay = match kind {
                        FolderKind::Mods => text::folder_mods_stay(),
                        FolderKind::Pilots => text::folder_pilots_stay(),
                    };
                    ui.label(stay);
                    (text::delete(), None)
                }
                FolderDialog::Sort(plan) => {
                    title(ui, text::categorize_q(plan.len()));
                    let mut counts = BTreeMap::new();
                    for category in plan.values() {
                        *counts.entry(*category).or_insert(0) += 1;
                    }
                    for (category, n) in counts {
                        ui.label(text::folder_count(category.folder_name(), n));
                    }
                    ui.label(RichText::new(text::filed_stay()).color(pal.dim));
                    (text::move_(), None)
                }
            };
            if let Some(problem) = problem {
                ui.label(RichText::new(problem).color(pal.dim));
            }
            let named = matches!(
                dialog,
                FolderDialog::New { .. } | FolderDialog::Rename { .. }
            );
            let entered = named && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ok = widgets::primary_button(ui, confirm, problem.is_none()).clicked();
                if ok || (entered && problem.is_none()) {
                    actions.push(Action::ConfirmFolder);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelFolder);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelFolder);
    }
}

fn name_box(ui: &mut egui::Ui, draft: &mut String) {
    ui.add(
        egui::TextEdit::singleline(draft)
            .hint_text(text::folder_name())
            .char_limit(MAX_NAME)
            .desired_width(f32::INFINITY),
    )
    .request_focus();
}
