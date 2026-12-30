//! The export job and the dialog that follows it. The job and its progress serve the import too.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::JoinHandle;

use eframe::egui::{self, Align, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::Result;
use ndiv_mod_manager::export::{Report, Section};
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::{Action, widgets};

pub enum ExportJob {
    Running(Running<Report>),
    Done(Report),
}

/// While set, a job stops midway, in the user files, until it is cancelled. A journey that cancels
/// one could otherwise find it already ended.
#[cfg(test)]
pub static HOLD_MIDWAY: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Shared {
    cancel: AtomicBool,
    /// The section being copied, and the bytes done and in all. `None` until the first file.
    progress: Mutex<Option<(Section, u64, u64)>>,
}

/// An export, or the unpacking of an import, on a thread of its own. Dropping it cancels and
/// waits, so that no part file is left.
pub struct Running<T> {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Result<Option<T>>>>,
}

/// Takes the section and the bytes done and in all, and returns false to cancel.
pub type Step<'a> = &'a mut dyn FnMut(Section, u64, u64) -> bool;

impl<T: Send + 'static> Running<T> {
    pub fn start(work: impl FnOnce(Step) -> Result<Option<T>> + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let worker = shared.clone();
        let thread = std::thread::spawn(move || {
            work(&mut |section, done, total| {
                *worker
                    .progress
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some((section, done, total));
                #[cfg(test)]
                while HOLD_MIDWAY.load(Ordering::Relaxed)
                    && section == Section::UserFiles
                    && done >= total / 2
                    && !worker.cancel.load(Ordering::Relaxed)
                {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                !worker.cancel.load(Ordering::Relaxed)
            })
        });
        Self {
            shared,
            thread: Some(thread),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for the job. `Ok(None)` is a cancelled one.
    pub fn finish(mut self) -> Result<Option<T>> {
        match self.thread.take().map(JoinHandle::join) {
            Some(Ok(result)) => result,
            Some(Err(panic)) => std::panic::resume_unwind(panic),
            None => Ok(None),
        }
    }
}

impl<T> Running<T> {
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
    }
}

impl<T> Drop for Running<T> {
    fn drop(&mut self) {
        self.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Over a backdrop. Escape or a click outside closes a finished export, and does nothing to a
/// running one.
pub(super) fn dialog(job: &ExportJob, root: &egui::Ui, actions: &mut Vec<Action>) {
    let response = egui::Modal::new(egui::Id::unique("export"))
        .frame(modal_frame(root))
        .show(root.ctx(), |ui| {
            ui.set_width(480.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let title = match job {
                ExportJob::Running(_) => text::exporting(),
                ExportJob::Done(_) => text::export_finished(),
            };
            ui.label(RichText::new(title).size(17.0).strong());
            match job {
                ExportJob::Running(running) => {
                    progress(running, ui, Action::CancelExport, actions);
                }
                ExportJob::Done(report) => finished(report, ui, actions),
            }
        });
    if matches!(job, ExportJob::Done(_)) && response.should_close() {
        actions.push(Action::CloseExport);
    }
}

pub(super) fn modal_frame(ui: &egui::Ui) -> egui::Frame {
    let pal = Palette::of(ui);
    egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18))
}

fn section_label(section: Section) -> &'static str {
    match section {
        Section::ScriptMods => text::export_code_mods(),
        Section::Mods => text::export_mods(),
        Section::Pilots => text::export_pilots(),
        Section::UserFiles => text::export_user_files(),
        Section::EditBackups => text::export_edit_backups(),
    }
}

pub(super) fn progress<T>(
    running: &Running<T>,
    ui: &mut egui::Ui,
    cancel: Action,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let progress = *running
        .shared
        .progress
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let fraction = progress.map_or(0.0, |(_, done, total)| done as f32 / total.max(1) as f32);
    ui.scope(|ui| {
        // The bar's track is otherwise too close to the dialog's own color to be seen.
        ui.visuals_mut().extreme_bg_color = pal.line;
        ui.add(egui::ProgressBar::new(fraction).desired_height(8.0));
    });
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                .clicked()
            {
                actions.push(cancel);
            }
            if let Some((section, done, total)) = progress {
                let line = text::export_progress(
                    section_label(section),
                    &text::size(done),
                    &text::size(total),
                );
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(line).color(pal.dim));
                });
            }
        });
    });
}

fn finished(report: &Report, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.label(text::export_written(&text::size(report.size)));
    egui::Frame::new()
        .fill(ui.visuals().panel_fill)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(3)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let path = RichText::new(report.path.display().to_string())
                .monospace()
                .size(12.0);
            ui.add(egui::Label::new(path).wrap());
        });
    if !report.left_out.is_empty() {
        ui.label(RichText::new(text::export_left_out()).color(pal.warn));
        egui::ScrollArea::vertical()
            .max_height(120.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for name in &report.left_out {
                    ui.label(RichText::new(name).monospace().size(12.0).color(pal.dim));
                }
            });
    }
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, text::done(), true).clicked() {
                actions.push(Action::CloseExport);
            }
            if ui
                .add(egui::Button::new(text::show_in_folder()).min_size(vec2(0.0, 28.0)))
                .clicked()
            {
                actions.push(Action::OpenLocation(report.path.clone()));
            }
        });
    });
}
