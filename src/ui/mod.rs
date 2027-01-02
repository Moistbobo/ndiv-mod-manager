//! The window: top bar, mod list, side pane, status bar. Drawing only reads `App`; anything the
//! user does comes back as an `Action` for `App::act` to carry out.

mod bidi;
mod code_mods;
mod conflicts;
mod delete;
mod dropbox;
mod editor;
mod export;
mod folders;
pub mod fonts;
mod gizmo;
pub mod icon;
mod import;
mod model_window;
mod multiplayer;
mod pilot_pane;
mod pilot_style;
mod pilots;
mod player;
mod portrait;
mod preview;
mod profiles;
mod rows;
mod scripts;
mod selection;
mod sheet_queue;
mod telemetry;
pub mod theme;
pub mod toasts;
mod versions;
mod widgets;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Sense, Stroke, vec2};
use ndiv_mod_manager::added;
use ndiv_mod_manager::collection::Ticks;
use ndiv_mod_manager::config::{LanguageChoice, ThemeChoice};
use ndiv_mod_manager::conflict::{self, Conflict, ConflictKind};
use ndiv_mod_manager::deploy;
use ndiv_mod_manager::dropbox::{FileKind, FileState};
use ndiv_mod_manager::equipment::{ItemRef, Side};
use ndiv_mod_manager::game;
use ndiv_mod_manager::game::MusicPlace;
use ndiv_mod_manager::manifest::ModManifest;
use ndiv_mod_manager::pilots::PilotState;
use ndiv_mod_manager::removal::Level;
use ndiv_mod_manager::store::{StoreMod, mod_name, mod_names};
use ndiv_mod_manager::text;

use crate::{App, Breaks, FolderDialog, FolderKind, ProfileDialog, Tab, UNLOCK_PRESSES};
pub use delete::DeleteDialog;
pub(crate) use delete::dialog as delete_all_dialog;
pub use editor::EditorPane;
pub(crate) use editor::Turn;
#[cfg(test)]
pub use export::HOLD_MIDWAY;
pub use export::{ExportJob, Running as Job};
pub use import::{Asking as ImportQuestion, ImportJob};
pub use model_window::ModelWindow;
pub use multiplayer::MultiplayerPane;
pub use pilot_pane::PilotPane;
pub use player::{Player, Source as SoundSource};
pub use selection::Selection;
pub use sheet_queue::SheetQueue;
use theme::Palette;
use widgets::{
    badge_width, caps_label, cell, cross_button, paint_badge, paint_check, paint_fold,
    paint_partial, section_header, status_dot, truncated,
};

pub use ndiv_mod_manager::render::SheetKey;

pub enum Action {
    /// Mod ids to tick or untick. A collection takes all its members.
    SetMods(Vec<String>, bool),
    /// The same for the selected rows: their mods, and the members those rows stand for.
    SetSelected(Vec<String>, BTreeSet<String>, bool),
    /// The answers to the dialog about a dropped package folder.
    ConfirmPackage,
    CancelPackage,
    /// The answers to the dialog about a dropped mod that runs code.
    ConfirmCodeAdd {
        separate: bool,
    },
    CancelCodeAdd,
    CancelUnpack,
    ToggleCodeMod(String, bool),
    /// A mod's id, and whether it moves up or down.
    MoveCodeMod(String, bool),
    /// Puts the first mod where the second is in the priority order.
    DragCodeMod(String, String),
    /// A mod's id and the version to use.
    UseCodeVersion(String, String),
    /// A mod's id, and one version of it or `None` for all.
    AskCodeDelete(String, Option<String>),
    ConfirmCodeDelete,
    CancelCodeDelete,
    AskCodeAccept(String),
    ConfirmCodeAccept,
    CancelCodeAccept,
    ShowCodeClashes(bool),
    SelectProfile(String),
    AskProfile(ProfileDialog),
    /// Moves mods or pilot keys into a folder, or out of any.
    MoveToFolder(FolderKind, Vec<String>, Option<String>),
    AskFolder(FolderKind, FolderDialog),
    AskSort,
    ConfirmFolder,
    CancelFolder,
    /// The profile dialog's confirm button.
    ConfirmProfile,
    CancelProfile,
    ShowTab(Tab),
    /// The Multiplayer page's list, as text.
    /// Text for the clipboard, and the message that says it was copied.
    CopyText(String, &'static str),
    /// The random ID of shared reports, for the clipboard. Apart from `CopyText`, which is counted.
    CopyId(String),
    Refresh,
    PickGameDir,
    PickModsSource,
    DefaultModsSource,
    /// Pilot names to switch on or off.
    SetPilots(Vec<String>, bool),
    OpenLocation(PathBuf),
    /// Mod entry names, or pilot or translation keys, on the given page.
    AskDelete(Tab, Vec<String>),
    /// One version of the mod with this id, by its path.
    AskDeleteVersion(String, PathBuf),
    ConfirmDelete,
    CancelDelete,
    /// A mod's id, and which of its versions to use.
    UseVersion(String, String),
    SelectPilot(String),
    SelectItem(ItemRef),
    /// Add a patch of the game file to the mod with this id.
    AddPatch(String, String),
    /// Adds a research tree to the mod.
    AddResearch(String),
    /// Ask before taking a patch or research tree out of its mod.
    AskRemoveItem(ItemRef),
    RemoveItem,
    AskNewMod,
    /// The new mod dialog's Create button.
    ConfirmNewMod,
    CancelNewMod,
    /// Open the dialog that replaces a game texture or sound in the mod with this id.
    AskReplace(String),
    /// The dialog's Choose file button.
    PickReplacement,
    CancelReplace,
    /// The mod editor's page of the mod's replaced textures and sounds.
    ShowReplacements(String),
    /// Play a replacement: mod id, path in the mod.
    PlayReplacement(String, String),
    /// Open or close the window that shows the selected item's model.
    ShowModel(bool),
    /// Open the model preview with the alternate fire point tool active.
    AdjustCannonPoint,
    AdjustPylon,
    /// Open the model preview with a shoulder's rack mount on the F-4's body.
    AdjustRackMount(Side),
    /// Places the F-4's extra arm of a side in the 3D view.
    AdjustArm(Side),
    /// Opens the machine's model with the arrows on one jump unit's exhaust.
    AdjustNozzle(Side),
    /// Open the mod with this id in the mod editor.
    EditMod(String),
    /// The selected item in the mod editor.
    SaveItem,
    /// Browse for the selected gun's "fire" or "reload" sound.
    PickSound(&'static str),
    PickModel(ndiv_mod_manager::equipment::ModelSlot),
    TurnModel(
        ndiv_mod_manager::equipment::ModelSlot,
        ndiv_mod_manager::tscn::Nose,
    ),
    /// Play the selected gun's "fire" or "reload" sound.
    PlaySound(&'static str),
    StopSound,
    /// Fire rates in rounds a minute (`true`) or a second.
    SetRpm(bool),
    DiscardItem,
    /// Ctrl+Z and redo in the Mod Editor.
    Undo,
    Redo,
    /// Ask before restoring: it can't be undone.
    AskRestore,
    /// Ask before making the current values the ones a restore returns to.
    AskOverwrite,
    CancelConfirm,
    RestoreItem,
    OverwriteDefaults,
    SavePilot,
    RevertPilot,
    /// Open the contact sheet window and queue this pilot's sheet so it can be previewed.
    ContactSheet(String),
    /// Open the contact sheet window and queue this Mod Editor item's sheet.
    ItemContactSheet(ItemRef),
    SaveSheetJpg,
    SelectSheetJob(u64),
    CancelSheetJob(u64),
    RemoveSheetJob(u64),
    RetrySheetJob(u64),
    ClearSheetJobs,
    CloseContactSheet,
    PickPilotsSource,
    DefaultPilotsSource,
    /// A User files panel's files by key, to switch on or off in the game.
    SetFiles(FileKind, Vec<String>, bool),
    /// Songs by key, to move to the folder the game plays there.
    MoveMusic(Vec<String>, MusicPlace),
    PickDropboxSource,
    DefaultDropboxSource,
    Launch,
    /// Launch after the warning about unsaved changes.
    ConfirmLaunch,
    CancelLaunch,
    /// The answers to the warning about closing with unsaved changes.
    ConfirmClose,
    CancelClose,
    SetTheme(ThemeChoice),
    SetLanguage(LanguageChoice),
    DismissErrors,
    /// The box of an `override.cfg` script, by entry name.
    ToggleScript(String),
    /// The CHANGED badge of a script.
    ReallowScript(String),
    /// The answers to the dialog that lets a script run.
    ConfirmScript,
    CancelScript,
    OpenSettings,
    CloseSettings,
    /// Asks where to write the export, then starts it.
    AskExport,
    CancelExport,
    CloseExport,
    /// Asks which export to read, then shows what it holds.
    AskImport,
    StartImport,
    CancelImport,
    CloseImport,
    /// Opens the dialog that removes the manager from the game or deletes its data.
    AskDeleteAll,
    DeleteAll(Level),
    CloseDeleteAll,
    /// Closes the window once all of the manager's data is gone.
    CloseManager,
    /// A press on the version text in the settings, which counts towards the Mod Editor.
    PressVersion,
    /// The answers to the dialog that enables the Mod Editor.
    EnableModEditor,
    CancelModEditor,
    CompatDetails,
    CloseCompatNotice,
    /// Whether `ndivmm-cli` may be used here.
    SetAgentAccess(bool),
    /// Whether crash reports and usage statistics are shared.
    SetTelemetry(bool),
    /// The popup that shows what each conflict overwrites.
    OpenConflicts,
    CloseConflicts,
}

const ROW_H: f32 = 26.0;
/// How far a collection's name and its members' names start from the other names.
const INDENT: f32 = 16.0;
const LIST_MIN_W: f32 = 730.0;
const PILOT_LIST_MIN_W: f32 = 420.0;
const EDITOR_PAGE_MIN_W: f32 = 700.0;

pub fn draw(app: &mut App, root: &mut egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    if app.tab == Tab::Editor {
        app.visit_editor(root.ctx());
    }
    // Until the mods have been read for it, the page has nothing to show.
    let editor_unread = app.tab == Tab::Editor && !app.editor.opened();
    top_bar(app, root, &mut actions);
    if app.settings_open {
        settings(app, root, &mut actions);
    }
    // After the settings, so it opens over them.
    let config = &app.session.config;
    let unread = app.compatibility_mode && config.compat_notice_for != config.game_dir;
    if unread || app.compat_details {
        compat_notice(app, root, &mut actions);
    }
    if app.version_presses == UNLOCK_PRESSES {
        mod_editor_warning(root, &mut actions);
    }
    if app.conflicts_open {
        conflicts::dialog(app, root, &mut actions);
    }
    if app.pending_delete.is_some() {
        delete_dialog(app, root, &mut actions);
    }
    // An export started from the dialog is shown in its place.
    if app.export.is_none()
        && let Some(state) = &mut app.delete_all
    {
        delete_all_dialog(state, root, &mut actions);
    }
    package_dialog(app, root, &mut actions);
    code_mods::dialogs(app, root, &mut actions);
    if let Some(confirm) = app.pending_confirm {
        editor::confirm_dialog(app, confirm, root, &mut actions);
    }
    if app.pending_launch {
        launch_warning(root, &mut actions);
    }
    if let Some(asked) = &app.pending_script {
        scripts::dialog(asked, root, &mut actions);
    }
    profiles::dialog(app, root, &mut actions);
    folders::dialog(app, root, &mut actions);
    editor::new_mod_dialog(app, root, &mut actions);
    editor::replace::dialog(app, root, &mut actions);
    if let Some(job) = &app.export {
        export::dialog(job, root, &mut actions);
    }
    if let Some(job) = &mut app.import {
        import::dialog(job, app.session.profiles.as_ref(), root, &mut actions);
    }
    if app.pending_close {
        close_warning(root, &mut actions);
    }
    if app.asks_telemetry() {
        telemetry::dialog(root, &mut actions);
    }
    if let Some(busy) = &app.busy {
        busy_dialog(busy, root);
    }
    status_bar(app, root);
    let page = egui::Frame::new().fill(root.visuals().panel_fill);
    match app.tab {
        Tab::Mods => {
            // The list keeps the width its columns need.
            let widest = (root.available_width() - LIST_MIN_W).clamp(280.0, 700.0);
            egui::Panel::right("side")
                .resizable(true)
                .default_size(420.0)
                .size_range(280.0..=widest)
                .frame(page)
                .show(root, |ui| side_pane(app, ui, &mut actions));
        }
        Tab::Pilots => {
            let widest = (root.available_width() - PILOT_LIST_MIN_W).max(320.0);
            egui::Panel::right("pilot_pane")
                .resizable(true)
                .default_size(460.0)
                .size_range(320.0..=widest)
                .frame(page)
                .show(root, |ui| pilot_pane::show(app, ui, &mut actions));
        }
        Tab::Editor if editor_unread => {}
        Tab::Editor => {
            let widest = (root.available_width() - EDITOR_PAGE_MIN_W).max(240.0);
            egui::Panel::left("editor_list")
                .resizable(true)
                .default_size(300.0)
                .size_range(240.0..=widest)
                .frame(page)
                .show(root, |ui| editor::list(app, ui, &mut actions));
        }
        // The list has nothing to put beside it.
        Tab::UserFiles | Tab::Multiplayer => {}
    }
    egui::CentralPanel::default()
        .frame(page)
        .show(root, |ui| match app.tab {
            Tab::Mods => mod_list(app, ui, &mut actions),
            Tab::Pilots => pilots::page(app, ui, &mut actions),
            Tab::Editor if editor_unread => {
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    ui.spinner();
                    ui.label(RichText::new(text::mp_reading()).color(Palette::of(ui).dim));
                });
            }
            Tab::Editor => editor::page(app, ui, &mut actions),
            Tab::UserFiles => dropbox::page(app, ui, &mut actions),
            Tab::Multiplayer => multiplayer::page(app, ui, &mut actions),
        });
    if app.tab == Tab::Editor && !editor_unread {
        model_window::show(app, root, &mut actions);
    }
    sheet_queue::window(app, root.ctx(), &mut actions);
    // After the page, which says where its bottom bar is.
    app.toasts.show(root.ctx());
    actions
}

fn divider(ui: &mut egui::Ui) {
    let pal = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), Stroke::new(1.0, pal.line));
}

fn top_bar(app: &App, root: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .stroke(Stroke::new(1.0, pal.line));
    egui::Panel::top("top")
        .resizable(false)
        .frame(frame)
        .show(root, |ui| {
            ui.horizontal(|ui| {
                let mods_on = app
                    .mods
                    .iter()
                    .filter(|m| app.session.enabled().contains(&m.manifest.id))
                    .count();
                let on = app
                    .pilot_list
                    .iter()
                    .filter(|p| p.state != PilotState::Off)
                    .count();
                let files_on = app
                    .translation_list
                    .iter()
                    .chain(&app.music_list)
                    .chain(&app.decal_list)
                    .filter(|l| l.state != FileState::Off)
                    .count();
                let files_total =
                    app.translation_list.len() + app.music_list.len() + app.decal_list.len();
                let editor = app.session.config.mod_editor.then(|| {
                    let label = if app.editor.has_unsaved() {
                        format!("{} •", text::tab_editor())
                    } else {
                        text::tab_editor().to_owned()
                    };
                    (Tab::Editor, label)
                });
                let multiplayer = app
                    .mp_reference
                    .is_some()
                    .then(|| (Tab::Multiplayer, text::tab_multiplayer().to_owned()));
                let tabs: Vec<(Tab, String)> = [
                    (Tab::Mods, text::tab_mods(mods_on, app.mods.len())),
                    (Tab::Pilots, text::tab_pilots(on, app.pilot_list.len())),
                    (Tab::UserFiles, text::tab_user_files(files_on, files_total)),
                ]
                .into_iter()
                .chain(multiplayer)
                .chain(editor)
                .collect();
                let room = game_room(ui, app, &tabs);
                match &app.session.config.game_dir {
                    Some(dir) => {
                        let version = app
                            .game_version
                            .as_deref()
                            .unwrap_or(text::version_unknown());
                        let named = text_width(ui, GAME_NAME, egui::TextStyle::Body)
                            + 6.0
                            + text_width(ui, version, egui::TextStyle::Monospace)
                            <= room;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if named {
                                ui.label(GAME_NAME);
                            }
                            ui.label(RichText::new(version).monospace().color(pal.dim));
                        })
                        .response
                        .on_hover_text(text::version_hover(&dir.display(), game::CHANGELOG_FILE));
                    }
                    None => {
                        let missing = text::game_folder_not_found();
                        let choose =
                            widgets::button_width(ui, text::choose()) + ui.spacing().item_spacing.x;
                        let width = text_width(ui, missing, egui::TextStyle::Body)
                            .min((room - choose).max(0.0));
                        let label = egui::Label::new(RichText::new(missing).color(pal.warn));
                        ui.add_sized(vec2(width, 18.0), label.truncate());
                        if ui.button(text::choose()).clicked() {
                            actions.push(Action::PickGameDir);
                        }
                    }
                }
                divider(ui);
                for (tab, label) in tabs {
                    if ui.selectable_label(app.tab == tab, label).clicked() {
                        actions.push(Action::ShowTab(tab));
                    }
                }
                divider(ui);
                if widgets::gear_button(ui)
                    .on_hover_text(text::settings_hover())
                    .clicked()
                {
                    actions.push(Action::OpenSettings);
                }
                if ui
                    .add(egui::Button::new(text::refresh()).min_size(vec2(0.0, 28.0)))
                    .on_hover_text(text::refresh_hover())
                    .clicked()
                {
                    actions.push(Action::Refresh);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.running {
                        game_running_mark(ui);
                        return;
                    }
                    let launch = widgets::primary_button(
                        ui,
                        text::launch(),
                        app.session.config.game_dir.is_some(),
                    )
                    .on_hover_text(text::launch_hover());
                    if launch.clicked() {
                        actions.push(Action::Launch);
                    }
                });
            });
        });

    if app.compatibility_mode || app.code_mods_off {
        let strip = egui::Frame::new()
            .fill(pal.info.gamma_multiply(0.16))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, pal.info.gamma_multiply(0.6)));
        egui::Panel::top("compat")
            .resizable(false)
            .frame(strip)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(text::compat_mode()).color(pal.info).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(text::details()).clicked() {
                            actions.push(Action::CompatDetails);
                        }
                    });
                });
            });
    }

    if !app.settings_open && app.problems_here().next().is_some() {
        let strip = egui::Frame::new()
            .fill(pal.danger.gamma_multiply(0.16))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.6)));
        egui::Panel::top("errors")
            .resizable(false)
            .frame(strip)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| problem_lines(app, ui, pal.danger));
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui.button(text::dismiss()).clicked() {
                            actions.push(Action::DismissErrors);
                        }
                    });
                });
            });
    }
}

const GAME_NAME: &str = "Never Die in Vain";

/// How wide the game's part of the top bar, before the tabs, can be. In some languages the tabs
/// and buttons leave little, and Launch would be drawn over Refresh.
fn game_room(ui: &egui::Ui, app: &App, tabs: &[(Tab, String)]) -> f32 {
    let launch = if app.running {
        text::launch_running()
    } else {
        text::launch()
    };
    let buttons: f32 = tabs
        .iter()
        .map(|(_, label)| label.as_str())
        .chain([text::refresh(), launch])
        .map(|label| widgets::button_width(ui, label))
        .sum();
    // Two dividers, the gear, and the gaps between all of these.
    let rest = 2.0 * 9.0 + 30.0 + (tabs.len() + 5) as f32 * ui.spacing().item_spacing.x;
    ui.available_width() - buttons - rest
}

fn text_width(ui: &egui::Ui, text: &str, style: egui::TextStyle) -> f32 {
    let font = style.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER);
    galley.size().x
}

/// The errors that belong to the page in front, each with its path and cause on hover.
fn problem_lines(app: &App, ui: &mut egui::Ui, color: egui::Color32) {
    for problem in app.problems_here() {
        let line = ui.label(RichText::new(&problem.message).color(color));
        if let Some(detail) = &problem.detail {
            line.on_hover_text(detail);
        }
    }
}

/// Stands where Launch is while the game runs. Not a disabled button, which would fade.
fn game_running_mark(ui: &mut egui::Ui) {
    let pal = Palette::of(ui);
    let text = RichText::new(text::launch_running())
        .color(pal.warn)
        .strong();
    ui.add(
        egui::Button::new(text)
            .fill(egui::Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, pal.warn))
            .sense(Sense::hover())
            .min_size(vec2(0.0, 28.0)),
    )
    .on_hover_text(text::launch_running_hover());
}

/// Says along the bottom of the mod list when ticks made during a game take effect. At the
/// bottom, so that showing it moves no row.
fn running_strip(app: &App, ui: &mut egui::Ui) -> Option<f32> {
    if !app.running || !app.ticks_waiting() {
        return None;
    }
    let pal = Palette::of(ui);
    let text = if app.waiting.is_empty() {
        text::running_apply_at_launch()
    } else {
        text::running_apply_at_close()
    };
    let frame = egui::Frame::new()
        .fill(pal.warn.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0, pal.warn.gamma_multiply(0.55)))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .outer_margin(egui::Margin::symmetric(10, 8));
    let strip = egui::Panel::bottom("game_running_strip")
        .resizable(false)
        .show_separator_line(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).color(pal.warn)).wrap());
        });
    Some(strip.response.rect.top())
}

/// Shown over everything while a long change is made. It closes by itself.
fn busy_dialog(busy: &crate::busy::Busy, root: &egui::Ui) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    egui::Modal::new(egui::Id::unique("busy"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(360.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(match busy.kind {
                    crate::busy::Kind::Pilots { on: true, total } => {
                        text::copying_pilots(busy.progress(), total)
                    }
                    crate::busy::Kind::Pilots { on: false, total } => {
                        text::removing_pilots(busy.progress(), total)
                    }
                    crate::busy::Kind::Launch | crate::busy::Kind::Sync => {
                        text::copying_mods().to_owned()
                    }
                });
            });
            if let Some(done) = busy.fraction() {
                ui.add(egui::ProgressBar::new(done).show_percentage());
            }
        });
}

/// Warns that unsaved edits won't be part of the launch; Escape or a click outside cancels.
fn launch_warning(root: &egui::Ui, actions: &mut Vec<Action>) {
    unsaved_warning(
        root,
        [
            text::unsaved_launch_q(),
            text::unsaved_launch_warning(),
            text::launch_anyway(),
        ],
        [Action::ConfirmLaunch, Action::CancelLaunch],
        actions,
    );
}

/// Asks before unsaved edits are lost with the window; Escape or a click outside cancels.
fn close_warning(root: &egui::Ui, actions: &mut Vec<Action>) {
    unsaved_warning(
        root,
        [
            text::close_unsaved_q(),
            text::close_unsaved_warning(),
            text::close_without_saving(),
        ],
        [Action::ConfirmClose, Action::CancelClose],
        actions,
    );
}

fn unsaved_warning(
    root: &egui::Ui,
    [title, warning, go_on]: [&str; 3],
    [confirm, cancel]: [Action; 2],
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let mut answer = None;
    let response = egui::Modal::new(egui::Id::unique(title))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(title).size(17.0).strong());
            ui.label(warning);
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirmed = egui::Button::new(RichText::new(go_on).color(pal.bg).strong())
                    .fill(pal.warn)
                    .min_size(vec2(0.0, 28.0));
                if ui.add(confirmed).clicked() {
                    answer = Some(true);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    answer = Some(false);
                }
            });
        });
    if answer == Some(true) {
        actions.push(confirm);
    } else if answer == Some(false) || response.should_close() {
        actions.push(cancel);
    }
}

/// What compatibility mode changes. It shows itself once for each game folder on a drive without
/// links.
fn compat_note(app: &App) -> &'static str {
    // With the game on NTFS, only the manager's drive is short of links.
    if app.compatibility_mode {
        text::compat_mode_note()
    } else {
        text::code_mods_need_ntfs()
    }
}

fn compat_notice(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("compat_notice"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(text::compat_mode()).size(17.0).strong());
            ui.label(compat_note(app));
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = egui::Button::new(text::close()).min_size(vec2(0.0, 28.0));
                if ui.add(close).clicked() {
                    actions.push(Action::CloseCompatNotice);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CloseCompatNotice);
    }
}

/// Asks before showing the Mod Editor; Escape or a click outside cancels.
fn mod_editor_warning(root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("confirm_mod_editor"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new(text::enable_mod_editor_q())
                    .size(17.0)
                    .strong(),
            );
            ui.label(text::enable_mod_editor_warning());
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirmed =
                    egui::Button::new(RichText::new(text::enable()).color(pal.bg).strong())
                        .fill(pal.warn)
                        .min_size(vec2(0.0, 28.0));
                if ui.add(confirmed).clicked() {
                    actions.push(Action::EnableModEditor);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelModEditor);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelModEditor);
    }
}

/// The settings dialog, over a backdrop; Escape or a click outside closes it.
fn settings(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let ctx = root.ctx();
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("settings"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(text::settings()).size(17.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if cross_button(ui, 24.0, text::close()).clicked() {
                        actions.push(Action::CloseSettings);
                    }
                });
            });
            ui.add_space(6.0);
            let top = ui.cursor().top();
            problem_lines(app, ui, pal.danger);
            let taken = ui.cursor().top() - top;

            // A short window scrolls the settings and keeps Done in view.
            let room = ui.ctx().content_rect().height() - 140.0 - taken;
            // The bar is always drawn and the fade is strong, or nothing shows there is more.
            ui.spacing_mut().scroll = egui::style::ScrollStyle {
                foreground_color: true,
                bar_inner_margin: 14.0,
                fade: egui::style::ScrollFadeStyle {
                    strength: 1.0,
                    size: 40.0,
                },
                ..egui::style::ScrollStyle::solid()
            };
            egui::ScrollArea::vertical()
                .max_height(room)
                // Else the dialog is measured short and stays short, whatever the window.
                .min_scrolled_height(room)
                .show(ui, |ui| {
                    let path_label = |ui: &mut egui::Ui, text: String, color| {
                        egui::Frame::new()
                            .fill(ui.visuals().panel_fill)
                            .stroke(Stroke::new(1.0, pal.line))
                            .corner_radius(3)
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(text).monospace().size(12.0).color(color),
                                    )
                                    .wrap(),
                                );
                            });
                    };

                    caps_label(ui, text::language());
                    let languages = [
                        (LanguageChoice::System, text::language_system()),
                        (LanguageChoice::En, "English"),
                        (LanguageChoice::ZhHans, "简体中文"),
                        (LanguageChoice::ZhHant, "繁體中文"),
                        (LanguageChoice::Ja, "日本語"),
                        (LanguageChoice::Ko, "한국어"),
                        (LanguageChoice::Es, "Español"),
                        (LanguageChoice::Ru, "Русский"),
                        (LanguageChoice::PtBr, "Português (Brasil)"),
                        (LanguageChoice::El, "Ελληνικά"),
                        (LanguageChoice::De, "Deutsch"),
                        (LanguageChoice::Fr, "Français"),
                        (LanguageChoice::FrCa, "Français (Canada)"),
                        (LanguageChoice::Pl, "Polski"),
                        (LanguageChoice::Uk, "Українська"),
                    ];
                    let current = languages
                        .iter()
                        .find(|(choice, _)| *choice == app.session.config.language)
                        .map_or("", |(_, label)| label);
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(current)
                        .width(180.0)
                        // All of them at once, without a scroll bar.
                        .height(440.0)
                        .show_ui(ui, |ui| {
                            for (choice, label) in languages {
                                if ui
                                    .selectable_label(app.session.config.language == choice, label)
                                    .clicked()
                                    && app.session.config.language != choice
                                {
                                    actions.push(Action::SetLanguage(choice));
                                }
                            }
                        });
                    ui.add_space(10.0);
                    caps_label(ui, text::theme());
                    ui.horizontal(|ui| {
                        for (choice, label) in [
                            (ThemeChoice::System, text::theme_system()),
                            (ThemeChoice::Light, text::theme_light()),
                            (ThemeChoice::Dark, text::theme_dark()),
                        ] {
                            if ui
                                .selectable_label(app.session.config.theme == choice, label)
                                .clicked()
                                && app.session.config.theme != choice
                            {
                                actions.push(Action::SetTheme(choice));
                            }
                        }
                    });
                    ui.add_space(10.0);

                    caps_label(ui, text::game_folder());
                    match &app.session.config.game_dir {
                        Some(dir) => path_label(ui, dir.display().to_string(), pal.text),
                        None => path_label(ui, text::not_found_yet().into(), pal.warn),
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .button(text::change())
                            .on_hover_text(text::game_folder_hover())
                            .clicked()
                        {
                            actions.push(Action::PickGameDir);
                        }
                        if app.session.config.game_dir.is_some() {
                            let version = app.game_version.as_deref().unwrap_or(text::unknown());
                            ui.label(RichText::new(text::game_version_is(version)).color(pal.dim));
                        }
                    });
                    if app.compatibility_mode || app.code_mods_off {
                        ui.label(RichText::new(text::compat_mode()).color(pal.info).strong());
                        ui.label(RichText::new(compat_note(app)).color(pal.dim));
                    }
                    ui.add_space(10.0);

                    caps_label(ui, text::mods_folder());
                    path_label(ui, app.session.store.root().display().to_string(), pal.text);
                    ui.horizontal(|ui| {
                        if ui
                            .button(text::change())
                            .on_hover_text(text::mods_folder_hover())
                            .clicked()
                        {
                            actions.push(Action::PickModsSource);
                        }
                        if ui
                            .add_enabled(
                                app.session.config.mods_source.is_some(),
                                egui::Button::new(text::use_default()),
                            )
                            .on_hover_text(text::default_mods_hover())
                            .clicked()
                        {
                            actions.push(Action::DefaultModsSource);
                        }
                    });
                    ui.add_space(10.0);

                    caps_label(ui, text::pilots_folder());
                    let pilots = app.session.config.pilots_dir(&app.session.paths);
                    path_label(ui, pilots.display().to_string(), pal.text);
                    ui.horizontal(|ui| {
                        if ui
                            .button(text::change())
                            .on_hover_text(text::pilots_folder_hover())
                            .clicked()
                        {
                            actions.push(Action::PickPilotsSource);
                        }
                        if ui
                            .add_enabled(
                                app.session.config.pilots_source.is_some(),
                                egui::Button::new(text::use_default()),
                            )
                            .on_hover_text(text::default_pilots_hover())
                            .clicked()
                        {
                            actions.push(Action::DefaultPilotsSource);
                        }
                    });
                    ui.add_space(10.0);

                    caps_label(ui, text::dropbox_folder());
                    let dropbox = app.session.config.user_dropbox_dir(&app.session.paths);
                    path_label(ui, dropbox.display().to_string(), pal.text);
                    ui.horizontal(|ui| {
                        if ui
                            .button(text::change())
                            .on_hover_text(text::dropbox_folder_hover())
                            .clicked()
                        {
                            actions.push(Action::PickDropboxSource);
                        }
                        if ui
                            .add_enabled(
                                app.session.config.user_dropbox_source.is_some(),
                                egui::Button::new(text::use_default()),
                            )
                            .on_hover_text(text::default_dropbox_hover())
                            .clicked()
                        {
                            actions.push(Action::DefaultDropboxSource);
                        }
                    });
                    ui.add_space(10.0);

                    // Wraps, as the labels are long in some languages.
                    ui.horizontal_wrapped(|ui| {
                        caps_label(ui, text::your_data());
                        if ui
                            .button(text::export_all())
                            .on_hover_text(text::export_note())
                            .clicked()
                        {
                            actions.push(Action::AskExport);
                        }
                        if ui.button(text::import_data()).clicked() {
                            actions.push(Action::AskImport);
                        }
                        let delete_all = RichText::new(text::delete_all_button()).color(pal.danger);
                        if ui.button(delete_all).clicked() {
                            actions.push(Action::AskDeleteAll);
                        }
                    });
                    let note = RichText::new(text::your_data_note())
                        .color(pal.dim)
                        .size(12.0);
                    ui.label(note);

                    if app.session.config.mod_editor {
                        let mut allowed = app.agents_allowed();
                        let can_change = app.session.config.game_dir.is_some();
                        let toggle = egui::Checkbox::new(&mut allowed, text::agent_access());
                        if ui.add_enabled(can_change, toggle).changed() {
                            actions.push(Action::SetAgentAccess(allowed));
                        }
                        let note = RichText::new(text::agent_access_note())
                            .color(pal.dim)
                            .size(12.0);
                        ui.label(note);
                        ui.add_space(4.0);
                        let warning = RichText::new(text::agent_access_warning())
                            .color(pal.dim)
                            .size(12.0);
                        ui.label(warning);
                        ui.add_space(10.0);
                    }
                    if app.telemetry.available() {
                        telemetry::setting(app, ui, actions);
                        ui.add_space(10.0);
                    }
                    let version = RichText::new(text::manager_version(env!("CARGO_PKG_VERSION")))
                        .color(pal.dim)
                        .size(12.0);
                    let version = egui::Label::new(version)
                        .selectable(false)
                        .sense(egui::Sense::click());
                    if ui.add(version).clicked() {
                        actions.push(Action::PressVersion);
                    }
                    if (1..UNLOCK_PRESSES).contains(&app.version_presses) {
                        let left = UNLOCK_PRESSES - app.version_presses;
                        let s = if left == 1 { "" } else { "s" };
                        ui.label(RichText::new(text::presses_left(left, s)).size(12.0));
                    }
                });
            ui.add_space(12.0);
            // A row of its own: the layout alone takes all the height left, and the dialog
            // then keeps the size it had in a taller window.
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::primary_button(ui, text::done(), true).clicked() {
                        actions.push(Action::CloseSettings);
                    }
                });
            });
        });
    if response.should_close() {
        actions.push(Action::CloseSettings);
    }
}

/// The "are you sure" dialog; Escape or a click outside cancels.
fn delete_dialog(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let Some(pending) = &app.pending_delete else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let title = match (pending.items.as_slice(), pending.tab) {
        ([one], _) => text::delete_one(&one.name),
        (many, Tab::Mods | Tab::Editor | Tab::Multiplayer) => text::delete_mods_q(many.len()),
        (many, Tab::Pilots) => text::delete_pilots_q(many.len()),
        (many, Tab::UserFiles) if pending.file_kind == Some(FileKind::Music) => {
            text::delete_music_q(many.len())
        }
        (many, Tab::UserFiles) if pending.file_kind == Some(FileKind::Decal) => {
            text::delete_decals_q(many.len())
        }
        (many, Tab::UserFiles) => text::delete_translations_q(many.len()),
    };
    let response = egui::Modal::new(egui::Id::unique("delete"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(title).size(17.0).strong());
            ui.label(RichText::new(text::delete_permanent()).color(pal.danger));
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let Breaks { needed, stops } = &pending.breaks;
                    if !stops.is_empty() {
                        let warning = text::delete_breaks(&needed.join(", "), &stops.join(", "));
                        ui.add(egui::Label::new(RichText::new(warning).color(pal.warn)).wrap());
                    }
                    for item in &pending.items {
                        let versions = item.paths.len();
                        let heading = if pending.tab == Tab::Mods && versions > 1 {
                            text::mod_versions(&item.name, versions)
                        } else {
                            item.name.clone()
                        };
                        ui.label(RichText::new(heading).strong());
                        for path in &item.paths {
                            let text = RichText::new(path.display().to_string())
                                .monospace()
                                .size(11.5)
                                .color(pal.dim);
                            ui.add(egui::Label::new(text).wrap());
                        }
                    }
                });
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let delete =
                    egui::Button::new(RichText::new(text::delete()).color(pal.panel).strong())
                        .fill(pal.danger)
                        .min_size(vec2(0.0, 28.0));
                if ui.add(delete).clicked() {
                    actions.push(Action::ConfirmDelete);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelDelete);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelDelete);
    }
}

/// Asks before adding the mods of a dropped folder; Escape or a click outside cancels.
fn package_dialog(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let Some(found) = app.pending_packages.first() else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let new = found.new.len();
    let s = if new == 1 { "" } else { "s" };
    let response = egui::Modal::new(egui::Id::unique("package"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(460.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let title = if new == 0 {
                text::no_new_mods().to_owned()
            } else {
                text::add_mods_q(new, s)
            };
            ui.label(RichText::new(title).size(17.0).strong());
            ui.label(text::package_counts(new, found.installed));
            if found.has_scripts {
                ui.label(RichText::new(text::package_scripts()).color(pal.warn));
            }
            if !found.unreadable.is_empty() {
                egui::ScrollArea::vertical()
                    .max_height(160.0)
                    .show(ui, |ui| {
                        let names = text::package_unreadable(&found.unreadable_names().join(", "));
                        ui.label(RichText::new(names).color(pal.danger));
                    });
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if new > 0 && widgets::primary_button(ui, &text::add_mods(new, s), true).clicked() {
                    actions.push(Action::ConfirmPackage);
                }
                let label = if new > 0 {
                    text::cancel()
                } else {
                    text::close()
                };
                if ui
                    .add(egui::Button::new(label).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelPackage);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelPackage);
    }
}

fn status_bar(app: &App, root: &mut egui::Ui) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(12, 4))
        .stroke(Stroke::new(1.0, pal.line));
    egui::Panel::bottom("status")
        .resizable(false)
        .frame(frame)
        .show(root, |ui| {
            ui.horizontal(|ui| {
                ui.style_mut().override_text_style = Some(egui::TextStyle::Body);
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Body, FontId::proportional(12.0));
                if app.reading.is_some() {
                    ui.add(egui::Spinner::new().size(12.0));
                    ui.label(RichText::new(text::mp_reading()).color(pal.dim));
                }
                let conflicts = app.game_conflicts().count();
                if conflicts > 0 {
                    let s = if conflicts == 1 { "" } else { "s" };
                    ui.label(RichText::new(text::file_conflicts(conflicts, s)).color(pal.warn));
                }
                ui.label(RichText::new(text::in_mods_folder(app.deployed.len())).color(pal.dim));
                // Without a game there is nothing that a new build would go into.
                if app.session.config.game_dir.is_some() {
                    let (dot, said, color) = if app.watcher.is_some() {
                        (pal.accent, text::watching(), pal.dim)
                    } else {
                        (pal.danger, text::not_watching(), pal.danger)
                    };
                    status_dot(ui, dot, RichText::new(said).color(color));
                }
                if app.running {
                    status_dot(
                        ui,
                        pal.warn,
                        RichText::new(text::game_running()).color(pal.warn),
                    );
                }
                if !app.waiting.is_empty() {
                    ui.label(
                        RichText::new(text::updates_waiting(app.waiting.len())).color(pal.warn),
                    );
                }
            });
        });
}

/// Which rows a list shows, by whether they are ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shown {
    #[default]
    All,
    Enabled,
    Disabled,
}

impl Shown {
    fn admits(self, on: bool) -> bool {
        match self {
            Shown::All => true,
            Shown::Enabled => on,
            Shown::Disabled => !on,
        }
    }
}

fn shown_switch(ui: &mut egui::Ui, shown: &mut Shown, trailing: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (choice, label) in [
            (Shown::All, text::show_all()),
            (Shown::Enabled, text::show_enabled()),
            (Shown::Disabled, text::show_disabled()),
        ] {
            ui.selectable_value(shown, choice, label);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), trailing);
    });
}

/// What the filter box searches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterField {
    #[default]
    All,
    Name,
    Version,
    GameVersion,
    Author,
}

impl FilterField {
    const ALL: [FilterField; 5] = [
        FilterField::All,
        FilterField::Name,
        FilterField::Version,
        FilterField::GameVersion,
        FilterField::Author,
    ];

    fn label(self) -> &'static str {
        match self {
            FilterField::All => text::all_fields(),
            FilterField::Name => text::field_name(),
            FilterField::Version => text::field_version(),
            FilterField::GameVersion => text::field_game_version(),
            FilterField::Author => text::field_author(),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            FilterField::All => text::hint_all(),
            FilterField::Name => text::hint_name(),
            FilterField::Version => text::hint_version(),
            FilterField::GameVersion => text::hint_game_version(),
            FilterField::Author => text::hint_author(),
        }
    }

    fn matches(self, filter: &str, m: &ndiv_mod_manager::manifest::ModManifest) -> bool {
        let f = filter.trim().to_lowercase();
        let has = |s: &str| s.to_lowercase().contains(&f);
        f.is_empty()
            || match self {
                FilterField::All => [
                    &m.name,
                    &m.id,
                    &m.version,
                    &m.game_version,
                    &m.author,
                    &m.description,
                ]
                .iter()
                .any(|s| has(s)),
                FilterField::Name => has(&m.name) || has(&m.id),
                FilterField::Version => has(&m.version),
                FilterField::GameVersion => has(&m.game_version),
                FilterField::Author => has(&m.author),
            }
    }
}

/// Where each column of the mod list sits in a row, shared by the header and the rows.
struct Columns {
    check: f32,
    name: f32,
    name_end: f32,
    version_right: f32,
    game: f32,
    author: f32,
    author_end: f32,
    added: f32,
    badge_right: f32,
    index_right: f32,
}

impl Columns {
    fn new(rect: egui::Rect) -> Self {
        let index_right = rect.right() - 10.0;
        let badge_right = rect.right() - 44.0;
        let added = badge_right - 190.0;
        let author_end = added - 10.0;
        let author = author_end - 110.0;
        let game = author - 64.0;
        let version_right = game - 18.0;
        Self {
            check: rect.left() + 18.0,
            name: rect.left() + 34.0,
            name_end: version_right - 64.0,
            version_right,
            game,
            author,
            author_end,
            added,
            badge_right,
            index_right,
        }
    }
}

/// One clickable list row. Returns the row rect and whether it was clicked.
/// Takes the room of a row that is out of view, so that a long list only draws the rows on
/// screen. Returns whether it did.
fn skip_row(ui: &mut egui::Ui) -> bool {
    widgets::skip(ui, ROW_H)
}

fn row(ui: &mut egui::Ui, index: usize) -> (egui::Rect, egui::Response) {
    keyed_row(ui, index, index)
}

/// A row whose clicks and menu belong to `key`, wherever in the list it moves to.
fn keyed_row(
    ui: &mut egui::Ui,
    index: usize,
    key: impl std::hash::Hash + std::fmt::Debug,
) -> (egui::Rect, egui::Response) {
    let pal = Palette::of(ui);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_H));
    let resp = ui.interact(
        rect,
        ui.scope_id().with(("row", key)),
        Sense::click_and_drag(),
    );
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 0.0, pal.hover);
    } else if index % 2 == 1 {
        p.rect_filled(rect, 0.0, pal.stripe);
    }
    p.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, pal.line.gamma_multiply(0.5)),
    );
    (rect, resp)
}

/// The tint of a selected row.
fn paint_selected(ui: &egui::Ui, rect: egui::Rect) {
    let pal = Palette::of(ui);
    ui.painter()
        .rect_filled(rect, 0.0, pal.accent.gamma_multiply(0.18));
}

/// The highlight of a row whose mod conflicts with the one under the mouse.
fn rival_tint(rect: egui::Rect, pal: Palette) -> egui::Shape {
    egui::epaint::RectShape::new(
        rect,
        0.0,
        pal.warn.gamma_multiply(0.18),
        Stroke::new(1.0, pal.warn.gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    )
    .into()
}

/// The checkbox's part of a row. Add it after the row, so a click on the box does not also select.
fn tick_box(ui: &mut egui::Ui, row: egui::Rect, name_x: f32, key: &str) -> egui::Response {
    let area = egui::Rect::from_min_max(row.min, egui::pos2(name_x - 4.0, row.max.y));
    ui.interact(area, ui.scope_id().with(("tick", key)), Sense::click())
}

enum MenuChoice {
    Edit,
    Open,
    Delete,
    ContactSheet,
    PlayIn(MusicPlace),
    Move(Option<String>),
    NewFolder,
    /// A mod's priority, up or down.
    Shift(bool),
}

pub fn place_name(place: MusicPlace) -> &'static str {
    match place {
        MusicPlace::Anywhere => text::place_anywhere(),
        MusicPlace::Menu => text::place_menu(),
        MusicPlace::Base => text::place_base(),
        MusicPlace::Combat => text::place_combat(),
    }
}

/// The right-click menu of a row. `selected` is how many rows Delete would take. `edit` adds Edit,
/// greyed out when `false`. `contact_sheet` adds Generate Contact Sheet, greyed out when `false`.
/// `play_in` adds the choice of a song's folder, greyed out when `false`.
#[allow(clippy::too_many_arguments)]
fn row_menu(
    response: &egui::Response,
    selected: usize,
    delete_many: fn(usize) -> String,
    edit: Option<bool>,
    contact_sheet: Option<bool>,
    play_in: Option<bool>,
    // The folders, and whether the selection can move.
    move_to: Option<(&[&str], bool)>,
    // Whether it can go up, and whether it can go down.
    priority: Option<(bool, bool)>,
) -> Option<MenuChoice> {
    let mut choice = None;
    response.context_menu(|ui| {
        if let Some(can) = edit
            && ui
                .add_enabled(can, egui::Button::new(text::edit()))
                .on_hover_text(text::edit_hover())
                .on_disabled_hover_text(text::edit_disabled_hover())
                .clicked()
        {
            choice = Some(MenuChoice::Edit);
            ui.close();
        }
        if let Some((up, down)) = priority {
            for (can, label, goes_up) in [
                (up, text::move_up(), true),
                (down, text::move_down(), false),
            ] {
                if ui.add_enabled(can, egui::Button::new(label)).clicked() {
                    choice = Some(MenuChoice::Shift(goes_up));
                    ui.close();
                }
            }
        }
        if ui.button(text::open_location()).clicked() {
            choice = Some(MenuChoice::Open);
            ui.close();
        }
        if let Some(can) = contact_sheet
            && ui
                .add_enabled(can, egui::Button::new(text::generate_contact_sheet()))
                .on_hover_text(text::generate_contact_sheet_hover())
                .on_disabled_hover_text(text::no_model_file())
                .clicked()
        {
            choice = Some(MenuChoice::ContactSheet);
            ui.close();
        }
        if let Some(can) = play_in {
            ui.add_enabled_ui(can, |ui| {
                ui.menu_button(text::play_in(), |ui| {
                    for place in MusicPlace::ALL {
                        if ui.button(place_name(place)).clicked() {
                            choice = Some(MenuChoice::PlayIn(place));
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text(text::play_in_old_game());
            });
        }
        if let Some((folders, can)) = move_to {
            ui.add_enabled_ui(can, |ui| {
                ui.menu_button(text::move_to_folder(), |ui| {
                    for name in folders {
                        if ui.button(*name).clicked() {
                            choice = Some(MenuChoice::Move(Some((*name).to_owned())));
                            ui.close();
                        }
                    }
                    if !folders.is_empty() {
                        ui.separator();
                        if ui.button(text::no_folder()).clicked() {
                            choice = Some(MenuChoice::Move(None));
                            ui.close();
                        }
                    }
                    if ui.button(text::new_folder_more()).clicked() {
                        choice = Some(MenuChoice::NewFolder);
                        ui.close();
                    }
                })
                .response
                .on_disabled_hover_text(text::member_follows());
            });
        }
        let delete = if selected > 1 {
            delete_many(selected)
        } else {
            text::delete_more().to_owned()
        };
        let danger = Palette::of(ui).danger;
        if ui.button(RichText::new(delete).color(danger)).clicked() {
            choice = Some(MenuChoice::Delete);
            ui.close();
        }
    });
    choice
}

/// Whether the list on screen takes keyboard shortcuts: not under a dialog, and not while a text
/// field has the keys.
fn list_keys(ui: &egui::Ui) -> bool {
    !ui.ctx().text_edit_focused() && ui.ctx().memory(|m| m.top_modal_layer().is_none())
}

fn delete_pressed(ui: &egui::Ui) -> bool {
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete))
}

/// Select All, Deselect All, and Enable or Disable for the selected rows. `shown` is the rows on
/// screen, and `all` those of them that Select All takes. Returns the choice of Enable (true) or
/// Disable.
fn selection_bar(
    ui: &mut egui::Ui,
    selection: &mut Selection,
    shown: &[String],
    all: &[String],
    can_switch: bool,
    keys: bool,
) -> Option<bool> {
    let pal = Palette::of(ui);
    selection.retain(shown);
    if keys && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
        selection.all(all);
    }
    let mut choice = None;
    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin {
            left: 10,
            right: 10,
            top: 0,
            bottom: 6,
        })
        .show(ui, |ui| {
            let count = text::selected(selection.len());
            let buttons: f32 = [
                text::select_all(),
                text::deselect_all(),
                text::enable(),
                text::disable(),
            ]
            .iter()
            .map(|label| widgets::button_width(ui, label))
            .sum();
            let font = egui::TextStyle::Body.resolve(ui.style());
            let count_width = ui
                .painter()
                .layout_no_wrap(count.clone(), font, pal.dim)
                .size()
                .x;
            // Below the buttons where one line cannot hold both.
            let below = buttons + count_width + 4.0 * 8.0 > ui.available_width();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui
                    .add_enabled(!shown.is_empty(), egui::Button::new(text::select_all()))
                    .clicked()
                {
                    selection.all(all);
                }
                if ui
                    .add_enabled(
                        !selection.is_empty(),
                        egui::Button::new(text::deselect_all()),
                    )
                    .clicked()
                {
                    selection.clear();
                }
                if !below {
                    ui.label(RichText::new(&count).color(pal.dim));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let any = !selection.is_empty() && can_switch;
                    if ui
                        .add_enabled(any, egui::Button::new(text::disable()))
                        .clicked()
                    {
                        choice = Some(false);
                    }
                    if ui
                        .add_enabled(any, egui::Button::new(text::enable()))
                        .clicked()
                    {
                        choice = Some(true);
                    }
                });
            });
            if below {
                ui.label(RichText::new(&count).color(pal.dim));
            }
        });
    choice
}

/// The rule under a list's toolbar, then its column titles on the same positions as the rows.
fn column_titles(
    ui: &mut egui::Ui,
    titles: impl FnOnce(egui::Rect) -> Vec<(f32, Align2, &'static str)>,
) {
    let pal = Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1.0, pal.line));
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let p = ui.painter();
    p.hline(
        head.x_range(),
        head.bottom() - 0.5,
        Stroke::new(1.0, pal.line),
    );
    let y = head.center().y;
    for (x, align, title) in titles(head) {
        let g = p.layout_job(widgets::caps_job(title, 9.5, pal.faint));
        let pos = align
            .align_size_within_rect(
                g.size(),
                egui::Rect::from_center_size(egui::pos2(x, y), egui::Vec2::ZERO),
            )
            .min;
        p.galley(pos, g, pal.faint);
    }
}

/// The ADDED cell; blank when the date isn't known.
fn paint_added(
    ui: &egui::Ui,
    x: f32,
    y: f32,
    dates: Option<&BTreeMap<String, u64>>,
    key: &str,
    color: egui::Color32,
) {
    if let Some(secs) = dates.and_then(|d| d.get(key)) {
        ui.painter().text(
            egui::pos2(x, y),
            Align2::LEFT_CENTER,
            added::date(*secs),
            FontId::monospace(12.0),
            color,
        );
    }
}

fn mod_list(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;

    conflicts::warning(app, ui, actions);
    let takes_keys = list_keys(ui);

    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            profiles::row(app, ui, actions);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                caps_label(ui, text::installed());
                egui::ComboBox::from_id_salt("filter_field")
                    .selected_text(app.filter_field.label())
                    .width(118.0)
                    .show_ui(ui, |ui| {
                        for f in FilterField::ALL {
                            ui.selectable_value(&mut app.filter_field, f, f.label());
                        }
                    })
                    .response
                    .on_hover_text(text::filter_field_hover());
                let on = app
                    .mods
                    .iter()
                    .filter(|m| app.session.enabled().contains(&m.manifest.id))
                    .count();
                let count = format!("{on}/{}", app.mods.len());
                let width = ui.available_width() - 48.0;
                let hint = app.filter_field.hint();
                widgets::filter_box(ui, &mut app.filter, hint, width, takes_keys);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
            shown_switch(ui, &mut app.mod_shown, |ui| {
                if app.session.folders.is_some() {
                    folders::buttons(ui, FolderKind::Mods, actions);
                }
            });
        });

    let shown = rows::rows(
        &app.mods,
        rows::View {
            collections: &app.collections,
            unfolded: &app.unfolded,
            folders: app.session.folders.as_ref(),
            unfolded_folders: &app.unfolded_folders,
            enabled: app.session.enabled(),
            matches: |m: &ModManifest| app.filter_field.matches(&app.filter, m),
            filtering: !app.filter.trim().is_empty(),
            admits: |on| app.mod_shown.admits(on),
        },
    );
    let mod_lines = || {
        shown.iter().filter_map(|row| match row {
            rows::Row::Mod(line) => Some(line),
            rows::Row::Folder(_) => None,
        })
    };
    let keys: Vec<String> = mod_lines().map(|l| l.m.entry_name()).collect();
    let matching: Vec<String> = mod_lines()
        .filter(|l| !matches!(l.kind, rows::Kind::Collection { heading: true, .. }))
        .map(|l| l.m.entry_name())
        .collect();
    let switch = selection_bar(
        ui,
        &mut app.mod_selection,
        &keys,
        &matching,
        true,
        takes_keys,
    );
    if takes_keys && !app.mod_selection.is_empty() && delete_pressed(ui) {
        actions.push(Action::AskDelete(Tab::Mods, app.mod_selection.keys()));
    }
    if let Some(on) = switch {
        let mut ids = Vec::new();
        let mut members = BTreeSet::new();
        for line in mod_lines() {
            if !app.mod_selection.contains(&line.m.entry_name()) {
                continue;
            }
            ids.push(line.m.manifest.id.clone());
            if let rows::Kind::Collection { stands_for, .. } = &line.kind {
                members.extend(stands_for.iter().map(|id| id.to_string()));
            }
        }
        actions.push(Action::SetSelected(ids, members, on));
    }
    column_titles(ui, |head| {
        let cols = Columns::new(head);
        vec![
            (cols.name, Align2::LEFT_CENTER, text::col_name()),
            (
                cols.version_right,
                Align2::RIGHT_CENTER,
                text::col_version(),
            ),
            (cols.game, Align2::LEFT_CENTER, text::col_game()),
            (cols.author, Align2::LEFT_CENTER, text::col_author()),
            (cols.added, Align2::LEFT_CENTER, text::col_added()),
            (cols.index_right, Align2::RIGHT_CENTER, "#"),
        ]
    });

    if let Some(top) = running_strip(app, ui) {
        app.toasts.keep_above(top);
    }

    let rivals = conflict::rivals(app.game_conflicts());
    // A copy, because the rows below also change the selection.
    let enabled = app.session.enabled().clone();
    let mut missing = deploy::missing_for(&app.mods, &enabled);
    // They are all ticked.
    missing.retain(|_| app.mod_shown.admits(true));

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            if !missing.is_empty() {
                section_header(ui, text::not_in_mods_folder(), &missing.len().to_string());
                for (i, id) in missing.iter().enumerate() {
                    if skip_row(ui) {
                        continue;
                    }
                    let (rect, resp) = row(ui, i);
                    let cols = Columns::new(rect);
                    paint_check(ui, egui::pos2(cols.check, rect.center().y), true);
                    ui.painter().text(
                        egui::pos2(cols.name, rect.center().y),
                        Align2::LEFT_CENTER,
                        id,
                        FontId::proportional(13.0),
                        pal.dim,
                    );
                    paint_badge(
                        ui,
                        egui::pos2(cols.badge_right, rect.center().y),
                        text::badge_missing(),
                        pal.dim,
                    );
                    let resp = resp.on_hover_text(text::missing_hover());
                    if resp.clicked() {
                        actions.push(Action::SetMods(vec![id.clone()], false));
                    }
                }
            }

            section_header(ui, text::mods_header(), &app.mods.len().to_string());
            if app.mods.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(text::no_mods()).color(pal.dim));
                    ui.label(RichText::new(text::drop_mod()).color(pal.dim));
                });
            }
            // The row under the mouse may come after a row to highlight, so each conflicting mod's
            // row keeps a place for the tint, filled in once every row is drawn.
            let mut tints = Vec::new();
            let mut hovered_rivals = None;
            let folder_names = app.session.folders.as_ref().map(|f| f.names());
            for (i, row) in shown.iter().enumerate() {
                if skip_row(ui) {
                    continue;
                }
                let line = match row {
                    rows::Row::Mod(line) => line,
                    rows::Row::Folder(folder) => {
                        if folders::row(ui, i, folder, FolderKind::Mods, actions)
                            && !app.unfolded_folders.remove(folder.name)
                        {
                            app.unfolded_folders.insert(folder.name.to_owned());
                        }
                        continue;
                    }
                };
                let key = &line.m.entry_name();
                let depth = if line.filed { INDENT } else { 0.0 };
                let m = line.m;
                let mf = &m.manifest;
                // What the row stands for: its mod, and the members folded under it.
                let mut ids = vec![mf.id.as_str()];
                let (number, ticks, collection) = match &line.kind {
                    rows::Kind::Plain { number } => (Some(number), None, None),
                    rows::Kind::Member => (None, None, None),
                    rows::Kind::Collection {
                        number,
                        ticks,
                        on,
                        total,
                        open,
                        folded,
                        ..
                    } => {
                        ids.extend(folded);
                        (Some(number), Some(*ticks), Some((*on, *total, *open)))
                    }
                };
                let ticks = ticks.unwrap_or(if enabled.contains(&mf.id) {
                    Ticks::On
                } else {
                    Ticks::Off
                });
                let on = ticks != Ticks::Off;
                let (rect, resp) = keyed_row(ui, i, key);
                if app.mod_selection.contains(key) {
                    paint_selected(ui, rect);
                }
                let clashes_with: BTreeSet<&str> = ids
                    .iter()
                    .filter_map(|id| rivals.get(*id))
                    .flatten()
                    .map(String::as_str)
                    .collect();
                if !clashes_with.is_empty() {
                    tints.push((ids.clone(), rect, ui.painter().add(egui::Shape::Noop)));
                }
                let cols = Columns::new(rect);
                let y = rect.center().y;
                let text = if on { pal.text } else { pal.dim };
                let sub = if on { pal.dim } else { pal.faint };

                let check = egui::pos2(cols.check + depth, y);
                match ticks {
                    Ticks::Partly => paint_partial(ui, check),
                    Ticks::On | Ticks::Off => paint_check(ui, check, on),
                }
                let p = ui.painter();
                if let Some(number) = number {
                    p.text(
                        egui::pos2(cols.index_right, y),
                        Align2::RIGHT_CENTER,
                        format!("{number:02}"),
                        FontId::monospace(11.0),
                        pal.faint,
                    );
                }
                let (_, author_cut) = cell(
                    ui,
                    egui::pos2(cols.author, y),
                    Align2::LEFT_CENTER,
                    &mf.author,
                    FontId::proportional(12.0),
                    sub,
                    cols.author_end - cols.author,
                );
                paint_added(
                    ui,
                    cols.added,
                    y,
                    app.session.added.as_ref().map(|a| &a.mods),
                    &mf.id,
                    sub,
                );
                let p = ui.painter();
                let game_text = match mf.game_version.trim() {
                    "" => "—",
                    v => v,
                };
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    cols.game..=cols.author - 8.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.game, y),
                    Align2::LEFT_CENTER,
                    game_text,
                    FontId::monospace(12.0),
                    if mf.game_version.trim().is_empty() {
                        pal.faint
                    } else {
                        sub
                    },
                );
                let several = app.versions.get(&mf.id);
                if several.is_none() {
                    cell(
                        ui,
                        egui::pos2(cols.version_right, y),
                        Align2::RIGHT_CENTER,
                        &mf.version,
                        FontId::monospace(12.0),
                        text,
                        cols.version_right - cols.name_end,
                    );
                }
                let name_x = depth
                    + match line.kind {
                        rows::Kind::Plain { .. } => cols.name,
                        rows::Kind::Collection { .. } | rows::Kind::Member => cols.name + INDENT,
                    };
                let packs = collection.map(|(on, total, _)| text::packs_on(on, total));
                // The count stays in view after a name too long for the column.
                let packs_room = packs
                    .as_ref()
                    .map_or(0.0, |packs| badge_width(ui, packs) + 6.0);
                let name_end = cols.name_end - 8.0 - packs_room;
                let (name, name_cut) = cell(
                    ui,
                    egui::pos2(name_x, y),
                    Align2::LEFT_CENTER,
                    &mf.name,
                    FontId::proportional(13.5),
                    text,
                    name_end - name_x,
                );
                if let Some(packs) = &packs {
                    let right = name.right() + packs_room;
                    paint_badge(ui, egui::pos2(right, y), packs, sub);
                }
                let badge_at = egui::pos2(cols.badge_right, y);
                if ids.iter().any(|id| app.waiting.contains(*id)) {
                    paint_badge(ui, badge_at, text::badge_waiting(), pal.warn);
                } else if ids.iter().any(|id| app.unmet.contains_key(*id)) {
                    paint_badge(ui, badge_at, text::badge_needs(), pal.danger);
                } else if !clashes_with.is_empty() {
                    paint_badge(ui, badge_at, text::badge_conflict(), pal.danger);
                }

                let mut hover = text::mod_hover(
                    if mf.description.is_empty() {
                        text::no_description()
                    } else {
                        &mf.description
                    },
                    &mf.id,
                    &mf.version,
                    game_text,
                );
                for (cut, full) in [(author_cut, &mf.author), (name_cut, &mf.name)] {
                    if cut {
                        hover.insert_str(0, &format!("{full}\n"));
                    }
                }
                if !mf.requires.is_empty() {
                    hover.push('\n');
                    hover.push_str(&text::mod_needs(&mod_names(
                        &app.mods,
                        &app.by_hand,
                        &mf.requires,
                    )));
                }
                let needs: BTreeSet<&str> = ids
                    .iter()
                    .filter_map(|id| app.unmet.get(*id))
                    .flatten()
                    .map(String::as_str)
                    .collect();
                if !needs.is_empty() {
                    hover.push_str("\n\n");
                    hover.push_str(&text::mod_unmet(&mod_names(&app.mods, &app.by_hand, needs)));
                }
                if !clashes_with.is_empty() {
                    let rivals = app
                        .mods
                        .iter()
                        .map(|other| &other.manifest.id)
                        .filter(|id| clashes_with.contains(id.as_str()));
                    hover.push_str("\n\n");
                    hover.push_str(&text::mod_rivals(&mod_names(
                        &app.mods,
                        &app.by_hand,
                        rivals,
                    )));
                }
                let tick = tick_box(ui, rect, cols.name + depth, key);
                let fold = collection.map(|(.., open)| {
                    let center = egui::pos2(cols.name + depth + 4.0, y);
                    paint_fold(ui, center, open, sub);
                    let area = egui::Rect::from_x_y_ranges(
                        cols.name + depth - 4.0..=cols.name + depth + INDENT - 2.0,
                        rect.y_range(),
                    );
                    let id = ui.scope_id().with(("fold", key));
                    let fold = ui.interact(area, id, Sense::click());
                    fold.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::accesskit::Role::Button,
                            true,
                            open,
                            text::packs_of(&mf.name),
                        )
                    });
                    if fold.clicked() && !app.unfolded.remove(&mf.id) {
                        app.unfolded.insert(mf.id.clone());
                    }
                    fold
                });
                let picker = several.map(|versions| {
                    let cell = egui::Rect::from_x_y_ranges(
                        cols.name_end - 6.0..=cols.version_right + 8.0,
                        rect.y_range(),
                    );
                    versions::picker(ui, cell, m, versions, text, actions)
                });
                if resp.hovered()
                    || tick.hovered()
                    || picker.as_ref().is_some_and(egui::Response::hovered)
                    || fold.as_ref().is_some_and(egui::Response::hovered)
                {
                    hovered_rivals = Some(clashes_with);
                }
                if tick.clicked() {
                    actions.push(Action::SetMods(vec![mf.id.clone()], ticks != Ticks::On));
                }
                let resp = resp.on_hover_text(hover);
                if resp.clicked() {
                    let held = ui.input(|i| i.modifiers);
                    app.mod_selection
                        .click(key, &keys, held.shift, held.command);
                }
                let mut resp = resp | tick;
                for other in [picker, fold].into_iter().flatten() {
                    resp |= other;
                }
                if resp.secondary_clicked() {
                    app.mod_selection.context(key);
                }
                let can_edit = app.editor.has_items(&mf.id);
                // Dragging a row files it, or the selected rows, into the folder it is dropped
                // on. A collection goes whole; a member moves only with its collection.
                if resp.drag_started_by(egui::PointerButton::Primary)
                    && !matches!(line.kind, rows::Kind::Member)
                {
                    let mut ids = Vec::new();
                    if app.mod_selection.contains(key) {
                        for picked in mod_lines() {
                            if matches!(picked.kind, rows::Kind::Member)
                                || !app.mod_selection.contains(&picked.m.entry_name())
                            {
                                continue;
                            }
                            ids.push(picked.m.manifest.id.clone());
                            ids.extend(
                                app.collections
                                    .get(&picked.m.manifest.id)
                                    .into_iter()
                                    .flatten()
                                    .cloned(),
                            );
                        }
                    } else {
                        ids.push(mf.id.clone());
                        ids.extend(app.collections.get(&mf.id).into_iter().flatten().cloned());
                    }
                    if !ids.is_empty() {
                        resp.dnd_set_drag_payload(folders::DraggedItems {
                            kind: FolderKind::Mods,
                            ids,
                        });
                    }
                }
                // What a move takes: the selected rows' own mods, with their collections'
                // members. A member moves only with its collection.
                let mut moving = Vec::new();
                if resp.context_menu_opened() || resp.secondary_clicked() {
                    for line in mod_lines() {
                        let id = &line.m.manifest.id;
                        if matches!(line.kind, rows::Kind::Member)
                            || !app.mod_selection.contains(&line.m.entry_name())
                        {
                            continue;
                        }
                        moving.push(id.clone());
                        moving.extend(app.collections.get(id).into_iter().flatten().cloned());
                    }
                }
                let move_to = folder_names
                    .as_deref()
                    .map(|names| (names, !moving.is_empty()));
                match row_menu(
                    &resp,
                    app.mod_selection.len(),
                    text::delete_mods_menu,
                    app.session.config.mod_editor.then_some(can_edit),
                    None,
                    None,
                    move_to,
                    None,
                ) {
                    Some(MenuChoice::Move(to)) => {
                        actions.push(Action::MoveToFolder(FolderKind::Mods, moving, to));
                    }
                    Some(MenuChoice::NewFolder) => {
                        actions.push(Action::AskFolder(
                            FolderKind::Mods,
                            FolderDialog::New {
                                name: String::new(),
                                ids: moving,
                            },
                        ));
                    }
                    Some(MenuChoice::Edit) => actions.push(Action::EditMod(mf.id.clone())),
                    Some(MenuChoice::Open) => {
                        actions.push(Action::OpenLocation(m.path.clone()));
                    }
                    Some(MenuChoice::Delete) => {
                        actions.push(Action::AskDelete(Tab::Mods, app.mod_selection.keys()));
                    }
                    Some(
                        MenuChoice::ContactSheet | MenuChoice::PlayIn(_) | MenuChoice::Shift(_),
                    )
                    | None => {}
                }
            }
            if let Some(rivals) = hovered_rivals {
                for (ids, rect, place) in tints {
                    if ids.iter().any(|id| rivals.contains(id)) {
                        ui.painter().set(place, rival_tint(rect, pal));
                    }
                }
            }
            if shown.is_empty() && !app.mods.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(text::no_mod_match()).color(pal.dim));
                });
            }
        });
}

/// A mod's name in a side pane row, cut short of the row's right end.
fn side_name(ui: &egui::Ui, rect: egui::Rect, name: &str, color: egui::Color32) {
    let left = rect.left() + 10.0;
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_owned(),
        FontId::proportional(13.0),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.right() - 10.0 - left);
    let g = ui.painter().layout_job(job);
    let at = egui::pos2(left, rect.center().y - g.size().y / 2.0);
    ui.painter().galley(at, g, color);
}

fn side_pane(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    // Separate the pane from the list.
    let r = ui.max_rect();
    ui.painter()
        .vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, pal.line));

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            scripts::section(app, ui, actions);
            let conflicts: Vec<_> = app.game_conflicts().collect();
            section_header(ui, text::conflicts_header(), &conflicts.len().to_string());
            if conflicts.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new(text::no_conflicts()).color(pal.dim));
                ui.add_space(8.0);
            } else {
                for (i, c) in conflicts.iter().enumerate() {
                    // By name: the rows of the list above are keyed by number.
                    let (rect, resp) = keyed_row(ui, i, (&c.path, c.keys.is_empty()));
                    let p = ui.painter();
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        app.mod_names(&c.mod_ids),
                        FontId::proportional(11.5),
                        pal.danger,
                    );
                    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() * 0.5);
                    let ids_g = p.layout_job(job);
                    let ids_w = ids_g.size().x;
                    p.galley(
                        rect.right_center() - vec2(10.0 + ids_w, ids_g.size().y / 2.0),
                        ids_g,
                        pal.danger,
                    );
                    let title_g = truncated(
                        ui,
                        egui::text::LayoutJob::simple_singleline(
                            conflict_title(c),
                            FontId::monospace(11.5),
                            pal.text,
                        ),
                        rect.width() - ids_w - 30.0,
                    );
                    p.galley(
                        rect.left_center() + vec2(10.0, -title_g.size().y / 2.0),
                        title_g,
                        pal.text,
                    );
                    resp.on_hover_text(conflict_hover(app, c));
                }
            }

            // Below the conflicts: this list has no limit.
            if !app.by_hand.is_empty() {
                let count = app.by_hand.len().to_string();
                section_header(ui, text::badge_added_in_game(), &count);
                for (i, m) in app.by_hand.iter().enumerate() {
                    let (rect, resp) = keyed_row(ui, i, ("by hand", &m.id));
                    let full = app.mod_name(&m.id);
                    side_name(ui, rect, &full, pal.text);
                    resp.on_hover_text(format!("{full}\n{}", text::added_by_hand_hover()));
                }
            }

            section_header(ui, text::how_it_works(), "");
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    help_lines(
                        ui,
                        &[
                            text::help_drop_mod(),
                            text::help_tick(),
                            text::help_select(),
                            text::help_first_tick(),
                            text::help_load_order(),
                        ],
                    );
                });
        });
}

/// The file, or for patches its name and what in it they both set. The hover has the whole path.
fn conflict_title(c: &Conflict) -> String {
    let file = c.path.rsplit('/').next().unwrap_or(&c.path);
    let name = c.name.as_deref().unwrap_or(file);
    match c.keys.as_slice() {
        [] => c.name.clone().unwrap_or_else(|| c.path.clone()),
        [only] => format!("{name} › {}", only.key),
        [first, more @ ..] => format!("{name} › {} +{}", first.key, more.len()),
    }
}

fn conflict_hover(app: &App, c: &Conflict) -> String {
    const MOST: usize = 12;
    if c.keys.is_empty() {
        // The row has room for only the first of long names.
        let names = app.mod_names(&c.mod_ids);
        return format!("{}\n\n{names}", text::lower_wins(&c.path));
    }
    let mut keys: Vec<String> = c
        .keys
        .iter()
        .take(MOST)
        .map(|k| {
            let ids = k.changes.iter().map(|(id, _)| id);
            format!("{}: {}", k.key, app.mod_names(ids))
        })
        .collect();
    if c.keys.len() > MOST {
        keys.push(format!("+{}", c.keys.len() - MOST));
    }
    text::lower_patch_wins(&c.path, &keys.join("\n"))
}

fn help_lines(ui: &mut egui::Ui, lines: &[&str]) {
    let pal = Palette::of(ui);
    for line in lines {
        ui.label(
            RichText::new(format!("•  {line}"))
                .color(pal.dim)
                .size(12.0),
        );
    }
}

impl App {
    pub(crate) fn mod_name<'a>(&'a self, id: &'a str) -> Cow<'a, str> {
        mod_name(&self.mods, &self.by_hand, id)
    }

    pub(crate) fn mod_names(&self, ids: impl IntoIterator<Item = impl AsRef<str>>) -> String {
        mod_names(&self.mods, &self.by_hand, ids)
    }

    /// A journal entry as a mod's name. Pilots and user files keep their own.
    pub(crate) fn entry_label<'a>(&'a self, entry: &'a str) -> Cow<'a, str> {
        match self.mods.iter().find(|m| m.entry_name() == entry) {
            Some(m) => self.mod_name(&m.manifest.id),
            None => entry.into(),
        }
    }

    /// Ticked mods the game folder does not link yet.
    fn to_add(&self) -> impl Iterator<Item = &StoreMod> {
        let linked: BTreeSet<&str> = self
            .deployed
            .iter()
            .map(|(n, _)| game::entry_id(n))
            .collect();
        self.mods.iter().filter(move |m| {
            self.session.enabled().contains(&m.manifest.id)
                && !linked.contains(m.manifest.id.as_str())
        })
    }

    /// Whether the ticks differ from what the game folder links.
    fn ticks_waiting(&self) -> bool {
        self.to_add().next().is_some()
            || self
                .deployed
                .iter()
                .any(|(n, _)| !self.session.enabled().contains(game::entry_id(n)))
    }

    pub(crate) fn game_conflicts(&self) -> impl Iterator<Item = &Conflict> {
        self.conflicts
            .iter()
            .filter(|c| c.kind != ConflictKind::ImportCache)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Action, App, FilterField, INDENT, Palette, Shown, mod_list, mod_names, package_dialog,
        pilots, rival_tint, text,
    };
    use eframe::egui::{
        self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, epaint::Shape, pos2, vec2,
    };
    use ndiv_mod_manager::config::AppPaths;
    use ndiv_mod_manager::error::Error;
    use ndiv_mod_manager::manifest::ModManifest;
    use ndiv_mod_manager::package::Package;
    use ndiv_mod_manager::pilots::PilotState;
    use std::path::Path;

    fn m(name: &str, version: &str, game: &str, author: &str) -> ModManifest {
        ModManifest {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.into(),
            version: version.into(),
            author: author.into(),
            description: String::new(),
            game_version: game.into(),
            requires: Vec::new(),
            settings: Vec::new(),
        }
    }

    #[test]
    fn pointing_at_a_mod_highlights_only_the_mods_it_conflicts_with() {
        let tmp = tempfile::tempdir().unwrap();
        // b clashes with a and with c. d clashes with none.
        for (id, files) in [
            ("a", &["x"][..]),
            ("b", &["x", "y"]),
            ("c", &["y"]),
            ("d", &["z"]),
        ] {
            let dir = tmp.path().join("store").join(id);
            std::fs::create_dir_all(dir.join("data")).unwrap();
            let manifest = format!(r#"{{"id":"{id}","name":"Mod {id}","version":"1"}}"#);
            std::fs::write(dir.join("mod.json"), manifest).unwrap();
            for file in files {
                std::fs::write(dir.join(format!("data/{file}.json")), "{}").unwrap();
            }
        }
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        let ids: Vec<String> = ["a", "b", "c", "d"].map(String::from).into();
        for id in &ids {
            app.session.profiles.as_mut().unwrap().set(id, true);
        }
        app.refresh();

        let ctx = egui::Context::default();
        let mut frame = |events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            };
            let mut tint = None;
            let mut output = ctx.run_ui(input, |ui| {
                tint = Some(rival_tint(Rect::NOTHING, Palette::of(ui)));
                mod_list(&mut app, ui, &mut Vec::new());
            });
            output.textures_delta.clear();
            let Some(Shape::Rect(tint)) = tint else {
                panic!("the highlight is a rectangle")
            };
            let mut names = Vec::new();
            let mut tinted = Vec::new();
            for clipped in output.shapes {
                match clipped.shape {
                    Shape::Text(t) if t.galley.text().starts_with("Mod ") => {
                        let at = t.pos + t.galley.size() / 2.0;
                        names.push((t.galley.text().to_owned(), at));
                    }
                    Shape::Rect(r) if r.fill == tint.fill && r.stroke == tint.stroke => {
                        tinted.push(r.rect);
                    }
                    _ => {}
                }
            }
            let lit: Vec<String> = names
                .iter()
                .filter(|(_, at)| tinted.iter().any(|r| r.contains(*at)))
                .map(|(name, _)| name.clone())
                .collect();
            (names, lit)
        };
        let (names, lit) = frame(Vec::new());
        assert!(lit.is_empty());
        for (name, want) in [
            ("Mod a", &["Mod b"][..]),
            ("Mod b", &["Mod a", "Mod c"]),
            ("Mod c", &["Mod b"]),
            ("Mod d", &[]),
        ] {
            let at = names.iter().find(|(n, _)| n == name).unwrap().1;
            frame(vec![Event::PointerMoved(at)]);
            assert_eq!(frame(Vec::new()).1, want, "over {name}");
        }
        frame(vec![Event::PointerGone]);
        assert!(frame(Vec::new()).1.is_empty(), "the mouse has left");
    }

    /// The mod list on screen: a collection `Pack` with two members, one with a name too long
    /// for its column, and the ordinary mod `Lone`.
    struct Screen {
        app: App,
        ctx: egui::Context,
    }

    /// What one frame painted.
    struct Painted {
        actions: Vec<Action>,
        /// Each text, where it was painted, and what it was clipped to.
        texts: Vec<(String, Rect, Rect)>,
        boxes: Vec<Rect>,
        dashes: Vec<Pos2>,
    }

    impl Painted {
        fn find(&self, text: &str) -> Option<(Rect, Rect)> {
            let found = self.texts.iter().find(|(t, ..)| t == text);
            found.map(|(_, at, clip)| (*at, *clip))
        }

        fn at(&self, text: &str) -> Rect {
            let found = self.find(text);
            found
                .unwrap_or_else(|| panic!("{text} in {:?}", self.texts))
                .0
        }

        fn has(&self, text: &str) -> bool {
            self.find(text).is_some()
        }

        /// The x of the tick box on the row of `text`.
        fn tick_x(&self, text: &str) -> f32 {
            let y = self.at(text).center().y;
            let on_row = |r: &&Rect| (r.center().y - y).abs() < 2.0;
            self.boxes.iter().find(on_row).unwrap().center().x
        }
    }

    const LONG: &str = "Pack B with a name far too long to fit in the name column of the list, \
                        so long that it has to be cut off";

    impl Screen {
        fn new(dir: &Path) -> Self {
            for (id, name, author, requires) in [
                ("pack", "Pack", "Ann", r#"["a","b"]"#),
                ("a", "Pack A", "Ann", "[]"),
                ("b", LONG, "Ann", "[]"),
                ("lone", "Lone", "Bo", "[]"),
            ] {
                let folder = dir.join("store").join(id);
                std::fs::create_dir_all(&folder).unwrap();
                let manifest = format!(
                    r#"{{"id":"{id}","name":"{name}","version":"7.{id}","author":"{author}","requires":{requires}}}"#
                );
                std::fs::write(folder.join("mod.json"), manifest).unwrap();
            }
            let app = App::new(AppPaths::in_dir(dir), dir);
            let ctx = egui::Context::default();
            Self { app, ctx }
        }

        fn frame(&mut self, events: Vec<Event>) -> Painted {
            self.frame_kind(events, false)
        }

        fn frame_pilots(&mut self, events: Vec<Event>) -> Painted {
            self.frame_kind(events, true)
        }

        fn frame_kind(&mut self, events: Vec<Event>, pilots: bool) -> Painted {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 800.0))),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut output = self.ctx.run_ui(input, |ui| {
                if pilots {
                    pilots::page(&mut self.app, ui, &mut actions);
                } else {
                    mod_list(&mut self.app, ui, &mut actions);
                }
            });
            output.textures_delta.clear();
            let mut painted = Painted {
                actions,
                texts: Vec::new(),
                boxes: Vec::new(),
                dashes: Vec::new(),
            };
            for clipped in output.shapes {
                match clipped.shape {
                    Shape::Text(t) => {
                        let at = Rect::from_min_size(t.pos, t.galley.size());
                        let text = t.galley.text().to_owned();
                        painted.texts.push((text, at, clipped.clip_rect));
                    }
                    Shape::Rect(r) if r.rect.size() == vec2(13.0, 13.0) => {
                        painted.boxes.push(r.rect);
                    }
                    Shape::LineSegment {
                        points: [from, to], ..
                    } if from.y == to.y && to.x - from.x == 7.0 => {
                        painted.dashes.push(from);
                    }
                    _ => {}
                }
            }
            painted
        }

        fn click(&mut self, pos: Pos2) -> Vec<Action> {
            self.click_kind(pos, false)
        }

        fn click_pilots(&mut self, pos: Pos2) -> Vec<Action> {
            self.click_kind(pos, true)
        }

        fn click_kind(&mut self, pos: Pos2, pilots: bool) -> Vec<Action> {
            let frame = |screen: &mut Self, events| {
                if pilots {
                    screen.frame_pilots(events)
                } else {
                    screen.frame(events)
                }
            };
            frame(self, vec![Event::PointerMoved(pos)]);
            let mut actions = Vec::new();
            for pressed in [true, false] {
                let press = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                actions.extend(frame(self, vec![press]).actions);
            }
            actions
        }

        /// Clicks the triangle before the collection's name.
        fn fold(&mut self) {
            let name = self.frame(Vec::new()).at("Pack");
            let actions = self.click(pos2(name.left() - INDENT + 4.0, name.center().y));
            assert!(actions.is_empty());
        }
    }

    #[test]
    fn a_click_on_the_triangle_unfolds_a_collection_without_selecting_it() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        let folded = screen.frame(Vec::new());
        assert!(!folded.has("Pack A") && !folded.has(LONG));
        assert!(folded.has(&text::packs_on(0, 2)));
        screen.fold();
        let open = screen.frame(Vec::new());
        assert!(open.has("Pack A") && open.has(LONG));
        assert!(screen.app.mod_selection.is_empty());
        screen.fold();
        assert!(!screen.frame(Vec::new()).has("Pack A"));
    }

    #[test]
    fn members_are_indented_and_the_other_columns_do_not_move() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.fold();
        let open = screen.frame(Vec::new());
        let left = |text| open.at(text).left();
        assert_eq!(left("Pack"), left("Lone") + INDENT);
        assert_eq!(left("Pack A"), left("Lone") + INDENT);
        for name in ["Pack", "Pack A", LONG] {
            assert_eq!(open.tick_x(name), open.tick_x("Lone"), "{name}");
        }
        assert_eq!(open.at("7.a").right(), open.at("7.lone").right());
        assert!(open.at(LONG).right() < open.at("7.b").left());
        // Numbers count the top-level rows only.
        assert!(open.has("01") && open.has("02") && !open.has("03"));
    }

    #[test]
    fn the_count_stays_before_the_version_after_a_long_collection_name() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        let pack = screen.app.mods.iter_mut().find(|m| m.manifest.id == "pack");
        pack.unwrap().manifest.name = LONG.into();
        let painted = screen.frame(Vec::new());
        let count = painted.at(&text::packs_on(0, 2));
        assert!(painted.at(LONG).right() < count.left());
        assert!(count.right() < painted.at("7.pack").left());
    }

    #[test]
    fn a_filter_that_matches_only_a_member_unfolds_for_as_long() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.filter = "pack a".into();
        let painted = screen.frame(Vec::new());
        assert!(painted.has("Pack") && painted.has("Pack A"));
        assert!(!painted.has(LONG) && !painted.has("Lone"));
        assert!(screen.app.unfolded.is_empty());
        screen.app.filter = "pack".into();
        assert!(!screen.frame(Vec::new()).has("Pack A"), "the entry matches");
    }

    #[test]
    fn a_folded_row_speaks_for_its_members() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.waiting.insert("b".into());
        let folded = screen.frame(Vec::new());
        let row = folded.at("Pack").center().y;
        assert!((folded.at(text::badge_waiting()).center().y - row).abs() < 2.0);
        screen.fold();
        let open = screen.frame(Vec::new());
        let row = open.at(LONG).center().y;
        assert!((open.at(text::badge_waiting()).center().y - row).abs() < 2.0);
    }

    #[test]
    fn a_partly_ticked_collection_has_a_dash_and_its_tick_turns_everything_on() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.session.profiles.as_mut().unwrap().set("a", true);
        let painted = screen.frame(Vec::new());
        let row = painted.at("Pack").center().y;
        assert!(matches!(painted.dashes[..], [at] if (at.y - row).abs() < 2.0));
        assert!(painted.has(&text::packs_on(1, 2)));
        let at = pos2(painted.tick_x("Pack"), row);
        let actions = screen.click(at);
        assert!(matches!(&actions[..], [Action::SetMods(ids, true)] if ids[..] == ["pack"]));
    }

    impl Screen {
        /// Files these mods in a folder called Box.
        fn file(&mut self, ids: &[&str]) {
            let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
            self.app.change_folders(|f| f.file(&ids, Some("Box")));
        }

        /// Clicks the tick box of the row of `text` and does what the click asks for.
        fn tick_row(&mut self, text: &str) {
            let painted = self.frame(Vec::new());
            let at = pos2(painted.tick_x(text), painted.at(text).center().y);
            let ctx = self.ctx.clone();
            for action in self.click(at) {
                self.app.act(action, &ctx);
            }
        }

        /// Clicks `text` and does what the click asks for.
        fn press(&mut self, text: &str) {
            let at = self.frame(Vec::new()).at(text).center();
            let ctx = self.ctx.clone();
            for action in self.click(at) {
                self.app.act(action, &ctx);
            }
        }

        fn tick(&mut self, ids: &[&str]) {
            let profiles = self.app.session.profiles.as_mut().unwrap();
            for id in ["pack", "a", "b", "lone"] {
                profiles.set(id, ids.contains(&id));
            }
        }

        fn ticked(&self) -> Vec<&str> {
            let enabled = self.app.session.enabled();
            enabled.iter().map(String::as_str).collect()
        }

        /// Select All, then the bar's `button`, with `ticked` on beforehand.
        fn bulk(&mut self, ticked: &[&str], button: &str) -> Vec<&str> {
            self.tick(ticked);
            self.app.mod_selection.clear();
            self.press(text::select_all());
            self.press(button);
            self.ticked()
        }
    }

    const EVERY: [&str; 4] = ["a", "b", "lone", "pack"];

    #[test]
    fn a_folder_folds_its_mods_and_heads_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.file(&["pack", "a", "b"]);
        let folded = screen.frame(Vec::new());
        assert!(folded.has("Box") && folded.has(&text::folder_on(0, 3)));
        assert!(!folded.has("Pack"));
        assert!(folded.at("Box").bottom() < folded.at("Lone").top());
        screen.press("Box");
        let open = screen.frame(Vec::new());
        assert_eq!(
            open.at("Pack").left(),
            open.at("Lone").left() + 2.0 * INDENT
        );
        assert!(!open.has("Pack A"), "the collection stays folded");
        screen.press("Box");
        assert!(!screen.frame(Vec::new()).has("Pack"));
    }

    #[test]
    fn a_mod_in_a_folder_is_indented_with_its_tick_box() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.file(&["lone"]);
        screen.press("Box");
        let open = screen.frame(Vec::new());
        assert_eq!(open.at("Lone").left(), open.at("Box").left());
        assert_eq!(open.tick_x("Lone"), open.tick_x("Pack") + INDENT);
    }

    #[test]
    fn a_folders_tick_turns_its_mods_on_and_then_off() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.file(&["pack"]);
        screen.tick_row("Box");
        assert_eq!(screen.ticked(), ["a", "b", "pack"]);
        screen.tick_row("Box");
        assert!(screen.ticked().is_empty());
    }

    #[test]
    fn a_filter_match_opens_its_folder_for_as_long() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.file(&["pack"]);
        screen.app.filter = "pack a".into();
        let painted = screen.frame(Vec::new());
        assert!(painted.has("Box") && painted.has("Pack A"));
        screen.app.filter = "lone".into();
        assert!(!screen.frame(Vec::new()).has("Box"), "no match inside");
        screen.app.filter = String::new();
        assert!(!screen.frame(Vec::new()).has("Pack"));
    }

    impl Screen {
        /// Adds three pilot models and a game folder to the screen.
        fn with_pilots(&mut self) {
            let dir = self
                .app
                .session
                .paths
                .config
                .parent()
                .unwrap()
                .to_path_buf();
            for name in ["Aiko", "Beni", "Cara"] {
                let model = dir.join("custom_pilots").join(format!("{name}.glb"));
                std::fs::create_dir_all(model.parent().unwrap()).unwrap();
                std::fs::write(model, b"glb").unwrap();
            }
            std::fs::create_dir_all(dir.join("game")).unwrap();
            std::fs::write(dir.join("game/NDIV.exe"), b"").unwrap();
            self.app.session.config.game_dir = Some(dir.join("game"));
            self.app.refresh_pilots();
        }

        /// Files these pilots in a folder called Box.
        fn file_pilots(&mut self, names: &[&str]) {
            let keys: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
            self.app
                .change_pilot_folders(|f| f.file(&keys, Some("Box")));
        }

        fn press_pilots(&mut self, text: &str) {
            let at = self.frame_pilots(Vec::new()).at(text).center();
            let ctx = self.ctx.clone();
            for action in self.click_pilots(at) {
                self.app.act(action, &ctx);
            }
            self.app.wait_until_idle();
        }

        fn tick_pilots_row(&mut self, text: &str) {
            let painted = self.frame_pilots(Vec::new());
            let at = pos2(painted.tick_x(text), painted.at(text).center().y);
            let ctx = self.ctx.clone();
            for action in self.click_pilots(at) {
                self.app.act(action, &ctx);
            }
            self.app.wait_until_idle();
        }

        fn pilots_on(&self) -> Vec<&str> {
            self.app
                .pilot_list
                .iter()
                .filter(|p| p.state != PilotState::Off)
                .map(|p| p.name.as_str())
                .collect()
        }
    }

    #[test]
    fn a_pilot_folder_folds_its_pilots_and_its_tick_turns_them_on_and_off() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.with_pilots();
        screen.file_pilots(&["Aiko", "Beni"]);
        let folded = screen.frame_pilots(Vec::new());
        assert!(folded.has("Box") && folded.has(&text::folder_on(0, 2)));
        assert!(!folded.has("Aiko") && folded.has("Cara"));
        assert!(folded.at("Box").bottom() < folded.at("Cara").top());
        screen.press_pilots("Box");
        let open = screen.frame_pilots(Vec::new());
        assert_eq!(open.at("Aiko").left(), open.at("Cara").left() + INDENT);
        assert_eq!(open.tick_x("Aiko"), open.tick_x("Cara") + INDENT);
        screen.tick_pilots_row("Box");
        assert_eq!(screen.pilots_on(), ["Aiko", "Beni"]);
        screen.tick_pilots_row("Box");
        assert!(screen.pilots_on().is_empty());
        assert!(screen.app.errors.is_empty(), "{:?}", screen.app.errors);
    }

    #[test]
    fn a_pilot_filter_match_opens_its_folder_for_as_long() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.with_pilots();
        screen.file_pilots(&["Aiko"]);
        screen.app.pilot_filter = "aik".into();
        let painted = screen.frame_pilots(Vec::new());
        assert!(painted.has("Box") && painted.has("Aiko"));
        screen.app.pilot_filter = "cara".into();
        assert!(
            !screen.frame_pilots(Vec::new()).has("Box"),
            "no match inside"
        );
        screen.app.pilot_filter = String::new();
        assert!(!screen.frame_pilots(Vec::new()).has("Aiko"));
    }

    #[test]
    fn a_bulk_action_under_the_filter_leaves_hidden_members_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.filter = "pack a".into();
        // The entry needs `a`, so it goes off with it.
        assert_eq!(screen.bulk(&EVERY, text::disable()), ["b", "lone"]);
        assert_eq!(screen.bulk(&[], text::enable()), ["a"]);
    }

    #[test]
    fn a_bulk_action_under_the_switch_leaves_hidden_members_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.fold();
        screen.app.mod_shown = Shown::Disabled;
        // `a` is ticked and hidden. The entry and `b` are on screen.
        assert_eq!(screen.bulk(&["a", "lone"], text::disable()), ["a", "lone"]);
        assert_eq!(screen.bulk(&["a", "lone"], text::enable()), EVERY);
        screen.app.mod_shown = Shown::Enabled;
        // Only `b` is ticked. The entry is its heading, and `a` is off and hidden.
        assert_eq!(screen.bulk(&["b"], text::disable()), [""; 0]);
        assert_eq!(screen.bulk(&["b"], text::enable()), ["b"]);
    }

    #[test]
    fn a_row_that_shows_or_folds_all_its_members_acts_on_the_package() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        assert_eq!(screen.bulk(&EVERY, text::disable()), [""; 0]);
        assert_eq!(screen.bulk(&[], text::enable()), EVERY);
        // The entry's row alone, with every member under it.
        screen.fold();
        screen.tick(&EVERY);
        screen.press("Pack");
        screen.press(text::disable());
        assert_eq!(screen.ticked(), ["lone"]);
    }

    #[test]
    fn a_context_entry_selected_by_hand_takes_no_hidden_member() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.filter = "pack a".into();
        screen.tick(&EVERY);
        screen.press("Pack");
        screen.press(text::disable());
        assert_eq!(screen.ticked(), ["a", "b", "lone"]);
    }

    #[test]
    fn the_tick_of_a_filtered_collection_still_takes_the_package() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.filter = "pack a".into();
        screen.tick(&EVERY);
        let painted = screen.frame(Vec::new());
        let at = pos2(painted.tick_x("Pack"), painted.at("Pack").center().y);
        let ctx = screen.ctx.clone();
        for action in screen.click(at) {
            screen.app.act(action, &ctx);
        }
        assert_eq!(screen.ticked(), ["lone"]);
    }

    #[test]
    fn the_package_dialog_shows_both_counts_and_the_scripts_note() {
        let tmp = tempfile::tempdir().unwrap();
        let mut screen = Screen::new(tmp.path());
        screen.app.pending_packages.push(Package {
            new: vec!["one".into(), "two".into()],
            installed: 5,
            unreadable: vec![("broken.zip".into(), Error::OverrideChanged)],
            has_scripts: true,
        });
        let ctx = screen.ctx.clone();
        let mut texts = Vec::new();
        // A dialog is measured in its first frame and shown from its second.
        for _ in 0..3 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 800.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                package_dialog(&screen.app, ui, &mut Vec::new());
            });
            output.textures_delta.clear();
            texts = output
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        for want in [
            text::add_mods_q(2, "s"),
            text::package_counts(2, 5),
            text::package_scripts().to_owned(),
            text::package_unreadable("broken.zip"),
            text::add_mods(2, "s"),
            text::cancel().to_owned(),
        ] {
            assert!(texts.contains(&want), "{want} in {texts:?}");
        }
    }

    #[test]
    fn each_filter_field_searches_only_its_field() {
        let hail = m("Hailstorm", "1.2", "0.7", "moistbobo");
        let old = m("Old Gun", "0.7", "0.6", "someone");
        let pick = |f: FilterField, q: &str| {
            [&hail, &old]
                .into_iter()
                .filter(|x| f.matches(q, x))
                .map(|x| x.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(pick(FilterField::All, ""), ["Hailstorm", "Old Gun"]);
        assert_eq!(pick(FilterField::All, "0.7"), ["Hailstorm", "Old Gun"]);
        assert_eq!(pick(FilterField::Version, "0.7"), ["Old Gun"]);
        assert_eq!(pick(FilterField::GameVersion, "0.7"), ["Hailstorm"]);
        assert_eq!(pick(FilterField::GameVersion, "0.6"), ["Old Gun"]);
        assert_eq!(pick(FilterField::Author, "MOIST"), ["Hailstorm"]);
        assert_eq!(pick(FilterField::Name, "gun"), ["Old Gun"]);
        assert_eq!(pick(FilterField::Name, "moist"), Vec::<&str>::new());
    }

    #[test]
    fn a_mod_is_called_by_its_name_and_by_the_id_too_when_two_share_one() {
        let manifest = |id: &str, name: &str| ModManifest {
            id: id.into(),
            ..m(name, "1.0", "", "")
        };
        let known = [
            manifest("alpha", "Skins"),
            manifest("bravo", "Skins"),
            manifest("delta", "Sounds"),
        ];
        let said = mod_names(&[], &known, ["alpha", "delta", "missing"]);
        assert_eq!(said, "Skins (alpha), Sounds, missing");
    }
}
