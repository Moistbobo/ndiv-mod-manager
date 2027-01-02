//! The dialog that removes the manager from the game or deletes all of its data.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::removal::{KeptWhy, Level, Preview, Report};
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::{Action, widgets};

/// What has to be typed before everything is deleted, the same in every language.
const CONFIRM_WORD: &str = "DELETE";

pub enum DeleteDialog {
    Asking {
        level: Level,
        typed: String,
        preview: Preview,
    },
    Done {
        level: Level,
        report: Report,
    },
}

impl DeleteDialog {
    pub fn ask(preview: Preview) -> Self {
        Self::Asking {
            level: Level::Game,
            typed: String::new(),
            preview,
        }
    }

    /// The manager's data is gone, so nothing may be written again.
    pub fn erased(&self) -> bool {
        matches!(
            self,
            Self::Done { level: Level::Everything, report } if report.left.is_empty()
        )
    }
}

/// Over a backdrop. Escape or a click outside cancels only before anything is done.
pub(crate) fn dialog(state: &mut DeleteDialog, root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("delete_all"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let title = match state {
                DeleteDialog::Asking { .. } => text::delete_all_title(),
                DeleteDialog::Done { report, .. } if !report.left.is_empty() => {
                    text::delete_left_title()
                }
                DeleteDialog::Done {
                    level: Level::Game, ..
                } => text::delete_done_game(),
                DeleteDialog::Done { .. } => text::delete_done_all(),
            };
            ui.label(RichText::new(title).size(17.0).strong());
            match state {
                DeleteDialog::Asking {
                    level,
                    typed,
                    preview,
                } => asking(level, typed, preview, ui, actions),
                DeleteDialog::Done { level, report } => done(*level, report, ui, actions),
            }
        });
    if matches!(state, DeleteDialog::Asking { .. }) && response.should_close() {
        actions.push(Action::CloseDeleteAll);
    }
}

/// Scrolls in a short window, so that the buttons under it stay in view.
fn body(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    let room = ui.ctx().content_rect().height() - 140.0;
    egui::ScrollArea::vertical()
        .max_height(room)
        .min_scrolled_height(room)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
    ui.add_space(6.0);
}

fn buttons(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), content));
}

fn plain_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(label).min_size(vec2(0.0, 28.0)))
        .clicked()
}

fn danger_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let pal = Palette::of(ui);
    let button = egui::Button::new(RichText::new(label).color(pal.panel).strong())
        .fill(pal.danger)
        .min_size(vec2(0.0, 28.0));
    ui.add_enabled(enabled, button).clicked()
}

fn path(ui: &mut egui::Ui, path: &Path) {
    let pal = Palette::of(ui);
    let text = RichText::new(path.display().to_string())
        .monospace()
        .size(11.5)
        .color(pal.dim);
    ui.add(egui::Label::new(text).wrap());
}

fn size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let n = bytes as f64;
    if n < MB {
        "< 1 MB".into()
    } else if n < MB * 1024.0 {
        format!("{:.0} MB", n / MB)
    } else {
        format!("{:.1} GB", n / (MB * 1024.0))
    }
}

fn kept(ui: &mut egui::Ui, kept: &[(PathBuf, KeptWhy)]) {
    let pal = Palette::of(ui);
    for (why, heading) in [
        (KeptWhy::ChosenFolder, text::delete_kept_chosen()),
        (KeptWhy::GameFolder, text::delete_kept_game()),
        (KeptWhy::Unproven, text::delete_kept_unproven()),
    ] {
        let mut folders = kept.iter().filter(|(_, w)| *w == why).peekable();
        if folders.peek().is_some() {
            ui.label(RichText::new(heading).color(pal.warn));
        }
        for (folder, _) in folders {
            path(ui, folder);
        }
    }
}

fn asking(
    level: &mut Level,
    typed: &mut String,
    preview: &Preview,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    body(ui, |ui| {
        for (choice, title, note) in [
            (
                Level::Game,
                text::delete_level_game(),
                text::delete_level_game_note(),
            ),
            (
                Level::Everything,
                text::delete_level_all(),
                text::delete_level_all_note(),
            ),
        ] {
            ui.radio_value(level, choice, title);
            ui.indent(title, |ui| {
                let note = RichText::new(note).color(pal.dim).size(12.0);
                ui.add(egui::Label::new(note).wrap());
            });
        }
        ui.add_space(6.0);
        match level {
            Level::Game => {
                widgets::caps_label(ui, text::delete_will_remove());
                ui.label(text::delete_counts(
                    preview.mods,
                    preview.pilots,
                    preview.files,
                    preview.decals,
                ));
                if preview.scripts > 0 {
                    ui.label(format!("{}: {}", text::script_mods(), preview.scripts));
                }
                if preview.settings > 0 {
                    let settings = text::delete_override_settings();
                    ui.label(format!("{settings}: {}", preview.settings));
                }
            }
            Level::Everything => {
                ui.label(RichText::new(text::delete_cannot_undo()).color(pal.danger));
                widgets::caps_label(ui, text::delete_will_delete());
                egui::Grid::new("delete_all_rows")
                    .num_columns(2)
                    .spacing(vec2(24.0, 4.0))
                    .show(ui, |ui| {
                        for (what, amount) in [
                            (text::delete_links_row(), preview.links().to_string()),
                            (text::delete_data_row(), size(preview.library_bytes)),
                            (text::delete_settings_row(), size(preview.settings_bytes)),
                        ] {
                            ui.label(what);
                            ui.label(amount);
                            ui.end_row();
                        }
                    });
                kept(ui, &preview.kept);
                ui.add_space(4.0);
                if plain_button(ui, text::delete_export_first()) {
                    actions.push(Action::AskExport);
                }
                ui.add_space(4.0);
                ui.label(text::delete_type_confirm());
                ui.add(egui::TextEdit::singleline(typed).desired_width(200.0));
            }
        }
    });
    buttons(ui, |ui| {
        let (label, enabled) = match level {
            Level::Game => (text::remove(), preview.in_game()),
            Level::Everything => (text::delete_everything(), typed.trim() == CONFIRM_WORD),
        };
        if danger_button(ui, label, enabled) {
            actions.push(Action::DeleteAll(*level));
        }
        if plain_button(ui, text::cancel()) {
            actions.push(Action::CloseDeleteAll);
        }
    });
}

fn done(level: Level, report: &Report, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    body(ui, |ui| {
        for (left, why) in &report.left {
            path(ui, left);
            ui.add(egui::Label::new(RichText::new(why).color(pal.danger)).wrap());
        }
        if !report.left.is_empty() {
            ui.add(egui::Label::new(text::delete_left_note()).wrap());
        }
        kept(ui, &report.kept);
        if !report.not_ours.is_empty() {
            ui.label(RichText::new(text::delete_not_ours()).color(pal.warn));
            for kept in &report.not_ours {
                path(ui, kept);
            }
        }
    });
    buttons(ui, |ui| {
        if !report.left.is_empty() {
            if widgets::primary_button(ui, text::try_again(), true).clicked() {
                actions.push(Action::DeleteAll(level));
            }
            if plain_button(ui, text::close()) {
                actions.push(Action::CloseDeleteAll);
            }
        } else if level == Level::Game {
            if widgets::primary_button(ui, text::done(), true).clicked() {
                actions.push(Action::CloseDeleteAll);
            }
        } else if widgets::primary_button(ui, text::close(), true).clicked() {
            actions.push(Action::CloseManager);
        }
    });
}
