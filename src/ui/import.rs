//! The import dialogs: what the file holds, the progress, and what was done.

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{self, Align, Layout, RichText, vec2};
use ndiv_mod_manager::import::{Archive, Kind, Report, Staged, Target};
use ndiv_mod_manager::profiles::{MAX_NAME, Profiles};
use ndiv_mod_manager::text;

use super::export::{Running, modal_frame, progress};
use super::theme::Palette;
use super::{Action, widgets};

pub enum ImportJob {
    Asking(Box<Asking>),
    /// Unpacking. The library changes only once this has ended.
    Running(Running<Staged>, Target),
    Done(Report),
}

/// A file that has been checked, and where the player wants it to go.
pub struct Asking {
    pub archive: Archive,
    pub new_profile: bool,
    pub name: String,
}

impl Asking {
    pub fn target(&self) -> Target {
        if self.new_profile {
            Target::NewProfile(self.name.clone())
        } else {
            Target::Merge
        }
    }
}

/// Over a backdrop. Escape or a click outside closes the question and the result, and does
/// nothing to a running import.
pub(super) fn dialog(
    job: &mut ImportJob,
    profiles: Option<&Profiles>,
    root: &egui::Ui,
    actions: &mut Vec<Action>,
) {
    let response = egui::Modal::new(egui::Id::unique("import"))
        .frame(modal_frame(root))
        .show(root.ctx(), |ui| {
            ui.set_width(480.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let title = match job {
                ImportJob::Asking(_) => text::import_title(),
                ImportJob::Running(..) => text::importing(),
                ImportJob::Done(_) => text::import_finished(),
            };
            ui.label(RichText::new(title).size(17.0).strong());
            match job {
                ImportJob::Asking(asking) => question(asking, profiles, ui, actions),
                ImportJob::Running(running, _) => {
                    progress(running, ui, Action::CancelImport, actions);
                }
                ImportJob::Done(report) => finished(report, ui, actions),
            }
        });
    if !matches!(job, ImportJob::Running(..)) && response.should_close() {
        actions.push(Action::CloseImport);
    }
}

fn counts(
    mods: usize,
    script_mods: usize,
    pilots: usize,
    user_files: usize,
    profiles: usize,
) -> String {
    [
        (text::export_mods(), mods),
        (text::export_code_mods(), script_mods),
        (text::export_pilots(), pilots),
        (text::export_user_files(), user_files),
        (text::import_profiles(), profiles),
    ]
    .map(|(label, count)| format!("{label}: {count}"))
    .join("  ·  ")
}

fn question(
    asking: &mut Asking,
    profiles: Option<&Profiles>,
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let archive = &asking.archive;
    let file = archive.path().file_name().unwrap_or_default();
    let file = format!(
        "{} · {}",
        file.to_string_lossy(),
        text::size(archive.size())
    );
    ui.add(egui::Label::new(RichText::new(file).color(pal.dim)).wrap());
    let held = archive.contents();
    ui.label(counts(
        held.mods,
        held.script_mods,
        held.pilots,
        held.user_files,
        held.profiles,
    ));
    ui.label(text::import_adds());
    ui.radio_value(&mut asking.new_profile, false, text::import_merge());
    ui.radio_value(&mut asking.new_profile, true, text::import_into_profile());
    let mut problem = None;
    if asking.new_profile {
        ui.add(
            egui::TextEdit::singleline(&mut asking.name)
                .hint_text(text::profile_name())
                .char_limit(MAX_NAME)
                .desired_width(f32::INFINITY),
        );
        problem = profiles.and_then(|p| p.check_name(&asking.name, None).err());
        if let Some(problem) = problem {
            ui.label(RichText::new(problem).color(pal.dim));
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::primary_button(ui, text::import_button(), problem.is_none()).clicked() {
            actions.push(Action::StartImport);
        }
        if ui
            .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
            .clicked()
        {
            actions.push(Action::CancelImport);
        }
    });
}

fn finished(report: &Report, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.label(text::import_added());
    ui.label(counts(
        report.mods,
        report.script_mods,
        report.pilots,
        report.user_files,
        report.profiles,
    ));
    let skipped: Vec<String> = report
        .skipped
        .iter()
        .map(|(kind, name)| {
            let label = match kind {
                Kind::Mod => text::export_mods(),
                Kind::Pilot => text::export_pilots(),
                Kind::UserFile => text::export_user_files(),
                Kind::Profile => text::import_profiles(),
                Kind::CodeMod => text::export_code_mods(),
            };
            format!("{label}: {name}")
        })
        .collect();
    let kept: Vec<String> = report
        .kept
        .iter()
        .map(|(name, version)| format!("{name} {version}"))
        .collect();
    let groups = [
        (text::import_skipped(), &skipped),
        (text::import_kept(), &kept),
        (text::import_not_on(), &report.not_on),
    ];
    if groups.iter().any(|(_, names)| !names.is_empty()) {
        egui::ScrollArea::vertical()
            .max_height(200.0)
            // Always drawn, so that a list with more below does not look complete.
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (title, names) in groups {
                    if names.is_empty() {
                        continue;
                    }
                    let title = title.trim_end_matches([':', '：']).trim_end();
                    let title = format!("{title} ({})", names.len());
                    ui.label(RichText::new(title).color(pal.warn));
                    for name in names {
                        ui.label(RichText::new(name).monospace().size(12.0).color(pal.dim));
                    }
                }
            });
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::primary_button(ui, text::done(), true).clicked() {
            actions.push(Action::CloseImport);
        }
    });
}
