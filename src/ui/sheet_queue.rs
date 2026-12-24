//! The contact sheet queue and its window. At most one job runs: a job holds the single active
//! slot until its worker thread finishes, is cancelled, or fails, and only then does the next
//! queued job start. Finished sheets stay in memory as encoded JPG bytes until removed, so the
//! window can preview them before the user saves one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;

use eframe::egui::{self, Align, Layout, RichText, vec2};
use eframe::egui_wgpu::RenderState;
use eframe::wgpu;
use ndiv_mod_manager::model::Source;
use ndiv_mod_manager::render::{
    Fingerprint, GenerateError, Progress, SHEET_H, SHEET_W, SheetKey, SheetOutput, SheetRequest,
    generate,
};
use ndiv_mod_manager::text;

use super::Action;
use super::theme::Palette;
use crate::App;

pub type JobId = u64;

#[derive(Debug)]
pub enum Status {
    Queued,
    Running {
        progress: Progress,
        cancelling: bool,
    },
    Finished(SheetOutput),
    Failed(String),
    Cancelled,
}

pub struct Job {
    pub id: JobId,
    pub request: SheetRequest,
    pub status: Status,
}

impl Job {
    pub fn is_running(&self) -> bool {
        matches!(self.status, Status::Running { .. })
    }

    pub fn output(&self) -> Option<&SheetOutput> {
        match &self.status {
            Status::Finished(output) => Some(output),
            _ => None,
        }
    }

    /// True when the model on disk is no longer the one this job is generating or has generated.
    pub fn is_stale(&self) -> bool {
        match self.status {
            Status::Finished(_) | Status::Running { .. } => {
                Fingerprint::of(&self.request.source) != self.request.fingerprint
            }
            _ => false,
        }
    }
}

enum Event {
    Progress(Progress),
    Done(Result<SheetOutput, GenerateError>),
}

struct Active {
    id: JobId,
    rx: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    _thread: JoinHandle<()>,
}

pub struct SheetQueue {
    jobs: Vec<Job>,
    next_id: JobId,
    active: Option<Active>,
    gpu: Option<(wgpu::Device, wgpu::Queue)>,
    open: bool,
    /// The pilot or Mod Editor item whose sheet the window is showing.
    view_key: Option<SheetKey>,
    view_label: Option<String>,
    selected: Option<JobId>,
    preview: Option<(JobId, egui::TextureHandle)>,
    preview_error: Option<String>,
}

impl Default for SheetQueue {
    fn default() -> Self {
        Self {
            jobs: Vec::new(),
            next_id: 1,
            active: None,
            gpu: None,
            open: false,
            view_key: None,
            view_label: None,
            selected: None,
            preview: None,
            preview_error: None,
        }
    }
}

impl Drop for SheetQueue {
    fn drop(&mut self) {
        if let Some(active) = &self.active {
            active.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl SheetQueue {
    pub fn set_gpu(&mut self, render_state: Option<&RenderState>) {
        self.gpu = render_state.map(|rs| (rs.device.clone(), rs.queue.clone()));
    }

    #[cfg(test)]
    fn set_gpu_for_test(&mut self, device: wgpu::Device, queue: wgpu::Queue) {
        self.gpu = Some((device, queue));
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    pub fn selected_id(&self) -> Option<JobId> {
        self.selected
    }

    pub fn texture(&self, id: JobId) -> Option<&egui::TextureHandle> {
        self.preview
            .as_ref()
            .filter(|(shown, _)| *shown == id)
            .map(|(_, texture)| texture)
    }

    pub fn preview_error(&self) -> Option<&str> {
        self.preview_error.as_deref()
    }

    /// The name shown in the window's header for the pilot or item it is following.
    pub fn view_label(&self) -> Option<&str> {
        self.view_label.as_deref()
    }

    /// The selected job, if it belongs to the pilot or item the window is showing.
    pub fn viewed(&self) -> Option<&Job> {
        let key = self.view_key.as_ref()?;
        self.jobs
            .iter()
            .find(|job| Some(job.id) == self.selected && &job.request.key == key)
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Follows a newly selected pilot or item without generating anything.
    pub fn follow(&mut self, key: &SheetKey, label: &str) {
        if !self.open {
            return;
        }
        self.view_key = Some(key.clone());
        self.view_label = Some(label.to_owned());
        self.selected = self
            .jobs
            .iter()
            .rev()
            .find(|job| &job.request.key == key)
            .map(|job| job.id);
        self.preview = None;
        self.preview_error = None;
    }

    /// Queues the current pilot's or item's fixed nine-view sheet, unless the same model already
    /// has a live or finished job. Returns the job that now represents it.
    pub fn generate(
        &mut self,
        key: &SheetKey,
        label: &str,
        source: Source,
        ctx: &egui::Context,
    ) -> JobId {
        self.open = true;
        self.view_key = Some(key.clone());
        self.view_label = Some(label.to_owned());
        let fingerprint = Fingerprint::of(&source);
        let existing = self
            .jobs
            .iter()
            .rev()
            .find(|job| {
                // A queued job takes a fresh fingerprint when it starts, so it covers files
                // changed while waiting. Running and finished work must already match it.
                let current = match job.status {
                    Status::Queued => job.request.fingerprint.path == fingerprint.path,
                    Status::Running { .. } | Status::Finished(_) => {
                        job.request.fingerprint == fingerprint
                    }
                    Status::Failed(_) | Status::Cancelled => false,
                };
                &job.request.key == key && current
            })
            .map(|job| job.id);
        if let Some(id) = existing {
            self.selected = Some(id);
            self.preview = None;
            self.preview_error = None;
            self.ensure_preview(ctx);
            return id;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.jobs.push(Job {
            id,
            request: SheetRequest {
                key: key.clone(),
                label: label.to_owned(),
                source,
                fingerprint,
            },
            status: Status::Queued,
        });
        self.selected = Some(id);
        self.preview = None;
        self.preview_error = None;
        self.start_next(ctx);
        self.ensure_preview(ctx);
        id
    }

    pub fn select(&mut self, id: JobId, ctx: &egui::Context) {
        if let Some(job) = self.jobs.iter().find(|job| job.id == id) {
            self.selected = Some(id);
            self.view_key = Some(job.request.key.clone());
            self.view_label = Some(job.request.label.clone());
            self.ensure_preview(ctx);
        }
    }

    pub fn cancel(&mut self, id: JobId) {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return;
        };
        match &mut job.status {
            Status::Queued => job.status = Status::Cancelled,
            Status::Running { cancelling, .. } => {
                *cancelling = true;
                if let Some(active) = &self.active
                    && active.id == id
                {
                    active.cancel.store(true, Ordering::Relaxed);
                }
            }
            _ => {}
        }
    }

    pub fn remove(&mut self, id: JobId, ctx: &egui::Context) {
        if self.jobs.iter().any(|job| job.id == id && job.is_running()) {
            return;
        }
        self.jobs.retain(|job| job.id != id);
        if self.selected == Some(id) {
            self.selected = None;
            self.preview = None;
            self.preview_error = None;
        }
        self.ensure_preview(ctx);
    }

    pub fn retry(&mut self, id: JobId, ctx: &egui::Context) {
        let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
            return;
        };
        if !matches!(job.status, Status::Failed(_) | Status::Cancelled) {
            return;
        }
        job.status = Status::Queued;
        self.selected = Some(id);
        self.view_key = Some(job.request.key.clone());
        self.view_label = Some(job.request.label.clone());
        self.preview = None;
        self.preview_error = None;
        self.start_next(ctx);
        self.ensure_preview(ctx);
    }

    pub fn clear_finished(&mut self, ctx: &egui::Context) {
        self.jobs.retain(|job| {
            !matches!(
                job.status,
                Status::Finished(_) | Status::Failed(_) | Status::Cancelled
            )
        });
        if self
            .selected
            .is_some_and(|id| !self.jobs.iter().any(|job| job.id == id))
        {
            self.selected = None;
            self.preview = None;
            self.preview_error = None;
        }
        self.ensure_preview(ctx);
    }

    /// The selected finished sheet's pilot name and JPG bytes, ready for a save dialog.
    pub fn selected_export(&self) -> Option<(String, Vec<u8>)> {
        let job = self.jobs.iter().find(|job| Some(job.id) == self.selected)?;
        let output = job.output()?;
        Some((safe_file_stem(&job.request.label), output.jpg.clone()))
    }

    fn start_next(&mut self, ctx: &egui::Context) {
        if self.active.is_some() {
            return;
        }
        let Some(index) = self
            .jobs
            .iter()
            .position(|job| matches!(job.status, Status::Queued))
        else {
            return;
        };
        let Some((device, queue)) = self.gpu.clone() else {
            for job in &mut self.jobs {
                if matches!(job.status, Status::Queued) {
                    job.status = Status::Failed(text::sheet_no_gpu().into());
                }
            }
            return;
        };
        // A model may have been rebuilt while this job waited. Its fingerprint describes what the
        // worker is about to read, not what was on disk when it was queued.
        self.jobs[index].request.fingerprint = Fingerprint::of(&self.jobs[index].request.source);
        let id = self.jobs[index].id;
        let request = self.jobs[index].request.clone();
        self.jobs[index].status = Status::Running {
            progress: Progress::Loading,
            cancelling: false,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (tx, rx) = channel();
        let progress_tx = tx.clone();
        let progress_ctx = ctx.clone();
        let done_ctx = ctx.clone();
        let thread = std::thread::Builder::new()
            .name("contact-sheet".into())
            .spawn(move || {
                let result = generate(
                    device,
                    queue,
                    &request,
                    |progress| {
                        let _ = progress_tx.send(Event::Progress(progress));
                        progress_ctx.request_repaint();
                    },
                    || worker_cancel.load(Ordering::Relaxed),
                );
                let _ = tx.send(Event::Done(result));
                done_ctx.request_repaint();
            });
        match thread {
            Ok(thread) => {
                self.active = Some(Active {
                    id,
                    rx,
                    cancel,
                    _thread: thread,
                });
            }
            Err(e) => {
                self.jobs[index].status = Status::Failed(text::sheet_preview_failed(e.to_string()));
            }
        }
    }

    /// Takes in worker progress and results, then starts the next queued job if the slot is free.
    pub fn pump(&mut self, ctx: &egui::Context) {
        let Some(active) = &self.active else {
            self.ensure_preview(ctx);
            return;
        };
        let id = active.id;
        let mut events = Vec::new();
        let mut done = false;
        loop {
            match active.rx.try_recv() {
                Ok(event) => {
                    done |= matches!(event, Event::Done(_));
                    events.push(event);
                    if done {
                        break;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    events.push(Event::Done(Err(GenerateError::Failed(
                        text::sheet_worker_stopped().into(),
                    ))));
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.active = None;
        }
        for event in events {
            let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) else {
                continue;
            };
            match event {
                Event::Progress(progress) => {
                    if let Status::Running {
                        progress: shown, ..
                    } = &mut job.status
                    {
                        *shown = progress;
                    }
                }
                Event::Done(result) => {
                    job.status = match result {
                        Ok(output) => Status::Finished(output),
                        Err(GenerateError::Cancelled) => Status::Cancelled,
                        Err(GenerateError::Failed(message)) => Status::Failed(message),
                    };
                }
            }
        }
        if done {
            self.start_next(ctx);
            self.ensure_preview(ctx);
        }
    }

    fn ensure_preview(&mut self, ctx: &egui::Context) {
        let selected = self
            .selected
            .and_then(|id| self.jobs.iter().find(|job| job.id == id));
        let Some(output) = selected.and_then(Job::output) else {
            self.preview = None;
            self.preview_error = None;
            return;
        };
        let id = selected.map(|job| job.id).unwrap_or_default();
        if self.preview.as_ref().is_some_and(|(shown, _)| *shown == id) {
            return;
        }
        match image::load_from_memory(&output.jpg) {
            Ok(image) => {
                let rgba = image.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let texture = ctx.load_texture(
                    format!("contact-sheet-{id}"),
                    color,
                    egui::TextureOptions::LINEAR,
                );
                self.preview = Some((id, texture));
                self.preview_error = None;
            }
            Err(e) => {
                self.preview = None;
                self.preview_error = Some(text::sheet_preview_failed(e.to_string()));
            }
        }
    }
}

pub fn safe_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim().to_owned();
    if trimmed.is_empty() {
        "model".into()
    } else {
        trimmed
    }
}

fn status_line(job: &Job) -> String {
    match &job.status {
        Status::Queued => text::sheet_queued().into(),
        Status::Running { cancelling, .. } if *cancelling => text::sheet_cancelling().into(),
        Status::Running { progress, .. } => match progress {
            Progress::Loading => text::sheet_loading_model().into(),
            Progress::Rendering { done, total } => text::sheet_status_rendering(*done, *total),
            Progress::Compositing => text::sheet_compositing().into(),
        },
        Status::Finished(_) => text::sheet_finished().into(),
        Status::Failed(message) => message.clone(),
        Status::Cancelled => text::sheet_cancelled().into(),
    }
}

/// Draws the contact sheet window while it is open. Queue activation happens through actions.
pub fn window(app: &App, ctx: &egui::Context, actions: &mut Vec<Action>) {
    if !app.sheets.is_open() {
        return;
    }
    let mut open = true;
    egui::Window::new(text::contact_sheet())
        .open(&mut open)
        .collapsible(false)
        .default_size([1200.0, 840.0])
        .min_size([760.0, 520.0])
        .show(ctx, |ui| {
            let can_save = app.sheets.viewed().and_then(Job::output).is_some();

            ui.horizontal(|ui| {
                let title = app.sheets.view_label().unwrap_or(text::contact_sheet());
                ui.label(RichText::new(title).size(18.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if super::widgets::primary_button(ui, text::sheet_save_jpg(), can_save)
                        .clicked()
                    {
                        actions.push(Action::SaveSheetJpg);
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();

            let total_w = ui.available_width();
            let queue_w = 280.0;
            let preview_w = (total_w - queue_w - 12.0).max(360.0);
            let height = ui.available_height().max(420.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(preview_w, height),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(preview_w);
                        preview_area(app, ui, actions);
                    },
                );
                ui.allocate_ui_with_layout(
                    vec2(queue_w, height),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(queue_w);
                        queue_area(app, ui, actions);
                    },
                );
            });
        });
    if !open {
        actions.push(Action::CloseContactSheet);
    }
}

fn preview_area(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let Some(job) = app.sheets.viewed() else {
        ui.add_space(70.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(text::sheet_no_sheet())
                    .color(pal.dim)
                    .size(15.0),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(text::sheet_no_sheet_hint()).color(pal.faint));
        });
        return;
    };
    let Some(output) = job.output() else {
        ui.add_space(70.0);
        ui.vertical_centered(|ui| {
            let status = status_line(job);
            let color = match job.status {
                Status::Failed(_) => pal.danger,
                Status::Cancelled => pal.warn,
                _ => pal.dim,
            };
            ui.label(RichText::new(status).color(color).size(14.0));
            ui.add_space(4.0);
            ui.label(RichText::new(&job.request.label).color(pal.faint));
            if matches!(job.status, Status::Failed(_) | Status::Cancelled) {
                if ui.button(text::sheet_retry()).clicked() {
                    actions.push(Action::RetrySheetJob(job.id));
                }
            } else if job.is_running() {
                let cancelling = matches!(
                    job.status,
                    Status::Running {
                        cancelling: true,
                        ..
                    }
                );
                if ui
                    .add_enabled(!cancelling, egui::Button::new(text::sheet_cancel()))
                    .clicked()
                {
                    actions.push(Action::CancelSheetJob(job.id));
                }
            }
        });
        return;
    };
    let _ = output;
    if job.is_stale() {
        ui.label(
            RichText::new(text::sheet_stale())
                .color(pal.warn)
                .size(12.0),
        );
        ui.add_space(4.0);
    }
    egui::ScrollArea::both()
        .id_salt("contact_sheet_preview")
        .auto_shrink(false)
        .show(ui, |ui| {
            let width = (ui.available_width() - 8.0).max(240.0);
            let height = width * SHEET_H as f32 / SHEET_W as f32;
            if let Some(texture) = app.sheets.texture(job.id) {
                ui.add(egui::Image::new(texture).fit_to_exact_size(vec2(width, height)));
            } else if let Some(error) = app.sheets.preview_error() {
                ui.label(RichText::new(error).color(pal.danger));
            } else {
                ui.label(RichText::new(text::sheet_no_sheet()).color(pal.dim));
            }
        });
}

fn queue_area(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let removable = app
        .sheets
        .jobs()
        .iter()
        .any(|job| !matches!(job.status, Status::Queued | Status::Running { .. }));
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(text::sheet_queue())
                .size(10.5)
                .color(pal.dim)
                .extra_letter_spacing(1.4),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    removable,
                    egui::Button::new(RichText::new(text::sheet_clear_finished()).size(11.0)),
                )
                .clicked()
            {
                actions.push(Action::ClearSheetJobs);
            }
        });
    });
    ui.separator();
    if app.sheets.jobs().is_empty() {
        ui.label(RichText::new(text::sheet_queue_empty()).color(pal.faint));
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("contact_sheet_jobs")
        .auto_shrink(false)
        .show(ui, |ui| {
            for job in app.sheets.jobs().iter().rev() {
                egui::Frame::group(ui.style())
                    .inner_margin(egui::Margin::symmetric(8, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let selected = app.sheets.selected_id() == Some(job.id);
                        if ui
                            .selectable_label(selected, RichText::new(&job.request.label).strong())
                            .clicked()
                        {
                            actions.push(Action::SelectSheetJob(job.id));
                        }
                        let color = match &job.status {
                            Status::Failed(_) => pal.danger,
                            Status::Cancelled => pal.warn,
                            Status::Running { .. } => pal.accent,
                            Status::Finished(_) => pal.dim,
                            Status::Queued => pal.faint,
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(status_line(job)).size(11.5).color(color),
                            )
                            .wrap(),
                        );
                        if job.is_stale() {
                            ui.label(
                                RichText::new(text::sheet_stale())
                                    .size(11.0)
                                    .color(pal.warn),
                            );
                        }
                        ui.horizontal(|ui| match job.status {
                            Status::Queued => {
                                if ui.small_button(text::sheet_remove()).clicked() {
                                    actions.push(Action::RemoveSheetJob(job.id));
                                }
                            }
                            Status::Running { cancelling, .. } => {
                                if ui
                                    .add_enabled(
                                        !cancelling,
                                        egui::Button::new(text::sheet_cancel()).small(),
                                    )
                                    .clicked()
                                {
                                    actions.push(Action::CancelSheetJob(job.id));
                                }
                            }
                            Status::Finished(_) => {
                                if ui.small_button(text::sheet_remove()).clicked() {
                                    actions.push(Action::RemoveSheetJob(job.id));
                                }
                            }
                            Status::Failed(_) | Status::Cancelled => {
                                if ui.small_button(text::sheet_retry()).clicked() {
                                    actions.push(Action::RetrySheetJob(job.id));
                                }
                                if ui.small_button(text::sheet_remove()).clicked() {
                                    actions.push(Action::RemoveSheetJob(job.id));
                                }
                            }
                        });
                    });
                ui.add_space(4.0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndiv_mod_manager::render::headless_gpu;
    use ndiv_mod_manager::render::test_models::*;

    #[test]
    fn export_names_are_safe_file_stems() {
        assert_eq!(safe_file_stem("Shiroko"), "Shiroko");
        assert_eq!(safe_file_stem("a/b:c?"), "a_b_c_");
        assert_eq!(safe_file_stem(" .. "), "model");
    }

    #[test]
    fn jobs_run_one_at_a_time_dedupe_preview_export_and_clear() {
        let Some((device, queue)) = headless_gpu() else {
            eprintln!("skipped: no headless wgpu adapter");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path_a = dir.path().join("a.glb");
        let path_b = dir.path().join("b.glb");
        std::fs::write(&path_a, triangle_glb()).unwrap();
        std::fs::write(&path_b, triangle_glb()).unwrap();
        let source_a = Source::File(path_a);
        let source_b = Source::File(path_b);
        let ctx = egui::Context::default();
        let mut sheets = SheetQueue::default();
        sheets.set_gpu_for_test(device, queue);

        let tester = SheetKey::Pilot("tester".into());
        let item = SheetKey::Item {
            mod_id: "m".into(),
            rel: "data/equipment/guns/other.json".into(),
        };
        let first = sheets.generate(&tester, "Tester", source_a.clone(), &ctx);
        // Same model and target: the live job is selected instead of duplicated.
        let again = sheets.generate(&tester, "Tester", source_a.clone(), &ctx);
        assert_eq!(first, again);
        assert_eq!(sheets.jobs().len(), 1);

        // An editor item is a new job, and it waits behind the active one.
        let second = sheets.generate(&item, "Other", source_b, &ctx);
        assert_ne!(first, second);
        assert_eq!(sheets.jobs().len(), 2);
        assert!(sheets.jobs()[0].is_running());
        assert!(matches!(sheets.jobs()[1].status, Status::Queued));

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        loop {
            sheets.pump(&ctx);
            if sheets.active.is_none()
                && sheets
                    .jobs()
                    .iter()
                    .all(|job| matches!(job.status, Status::Finished(_)))
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "jobs did not finish");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(sheets.texture(first).is_none());
        // The second job finished last and is selected, so only its preview is decoded.
        assert!(sheets.texture(second).is_some());
        let (pilot, jpg) = sheets.selected_export().unwrap();
        assert_eq!(pilot, "Other");
        assert_eq!(&jpg[..3], &[0xFF, 0xD8, 0xFF]);

        // A finished, up-to-date sheet is reused rather than rendered again.
        let third = sheets.generate(&tester, "Tester", source_a.clone(), &ctx);
        assert_eq!(first, third);
        assert_eq!(sheets.jobs().len(), 2);
        assert_eq!(sheets.selected_export().unwrap().0, "Tester");

        sheets.clear_finished(&ctx);
        assert!(sheets.jobs().is_empty());
        assert!(sheets.active.is_none());

        // A pilot and an item with the same key text and model still get separate jobs.
        let same_pilot = SheetKey::Pilot("same".into());
        let same_item = SheetKey::Item {
            mod_id: "same".into(),
            rel: "data/equipment/guns/same.json".into(),
        };
        let pilot_job = sheets.generate(&same_pilot, "Same", source_a.clone(), &ctx);
        let item_job = sheets.generate(&same_item, "Same", source_a, &ctx);
        assert_ne!(pilot_job, item_job);
        assert_eq!(sheets.jobs().len(), 2);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        loop {
            sheets.pump(&ctx);
            if sheets.active.is_none()
                && sheets
                    .jobs()
                    .iter()
                    .all(|job| matches!(job.status, Status::Finished(_)))
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "jobs did not finish");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(sheets.jobs()[0].request.key, same_pilot);
        assert_eq!(sheets.jobs()[1].request.key, same_item);
        assert_eq!(sheets.selected_export().unwrap().0, "Same");
    }
}
