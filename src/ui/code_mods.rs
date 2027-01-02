//! The rows and dialogs of mods that run code.

use eframe::egui::{
    self, Align, FontId, Layout, Popup, Rect, RectAlign, RichText, Sense, Shape, Stroke, pos2,
    text::LayoutJob, vec2,
};
use ndiv_mod_manager::script_mod::findings::{Finding, Group};
use ndiv_mod_manager::script_mod::{
    self,
    live::{Clashing, Winner},
};
use ndiv_mod_manager::text;

use super::export::{modal_frame, progress};
use super::theme::Palette;
use super::widgets::{
    cross_button, full_text_on_hover, paint_badge, paint_check, primary_button, truncated,
};
use super::{Action, MenuChoice, row_menu};
use crate::App;
use crate::code_mods::{Ask, CodeRow};

const ROW_H: f32 = 48.0;
const TEXT_X: f32 = 60.0;
/// The middle of the priority number, between the box and the name.
const NUMBER_X: f32 = 41.0;
const NUMBER_W: f32 = 22.0;
const VERSION_W: f32 = 84.0;
const DIALOG_W: f32 = 500.0;
/// The list of versions.
const LIST_W: f32 = 150.0;
/// Folders named under a mod before the rest are counted.
const FOLDERS_NAMED: usize = 2;
/// Findings of one group listed before the rest are counted.
const FINDINGS_NAMED: usize = 30;
/// Overridden settings named on hover before the rest are counted.
const OVERRIDDEN_NAMED: usize = 15;

/// What a mod that is on carries while it is dragged to another priority.
struct Dragged {
    id: String,
    priority: usize,
}

pub fn row(
    ui: &mut egui::Ui,
    index: usize,
    row: &CodeRow,
    // How many rows have a priority.
    numbered: usize,
    built_in: bool,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_H));
    let id = ui.scope_id().with(("code", &row.id));
    // Only a mod that is on has a priority to change.
    let sense = match row.priority {
        Some(_) => Sense::click_and_drag(),
        None => Sense::click(),
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, row.on, &row.name)
    });
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 0.0, pal.hover);
    } else if index % 2 == 1 {
        painter.rect_filled(rect, 0.0, pal.stripe);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, pal.line.gamma_multiply(0.5)),
    );
    paint_check(ui, pos2(rect.left() + 17.0, rect.center().y), row.on);
    if let Some(priority) = row.priority {
        let center = pos2(rect.left() + NUMBER_X, rect.center().y);
        let area = Rect::from_center_size(center, vec2(NUMBER_W, 18.0));
        painter.rect_stroke(
            area,
            3.0,
            Stroke::new(1.0, pal.line),
            egui::StrokeKind::Inside,
        );
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            priority,
            FontId::monospace(11.0),
            pal.text,
        );
        ui.interact(area, id.with("priority"), Sense::hover())
            .on_hover_text(text::code_priority_hover());
    }

    let (label, color) = if row.changed {
        (text::badge_changed(), pal.danger)
    } else if row.clashes {
        (text::badge_clash(), pal.danger)
    } else if built_in {
        (text::badge_built_in(), pal.danger)
    } else if !row.overridden.is_empty() {
        (text::badge_overridden(), pal.warn)
    } else if row.on {
        (text::badge_runs_code(), pal.warn)
    } else {
        (text::badge_off(), pal.faint)
    };
    // The badge beside the name and the version beside the folders, so both lines have room.
    let right = pos2(rect.right() - 10.0, rect.top() + 12.0);
    let badge_w = paint_badge(ui, right, label, color);
    let mut badges_w = badge_w;
    let mut overridden = Rect::from_min_max(right - vec2(badge_w, 9.0), right + vec2(0.0, 9.0));
    // Beside a badge that says something else, as that one is not to hide it.
    if !row.overridden.is_empty() && label != text::badge_overridden() {
        let end = right - vec2(badge_w + 4.0, 0.0);
        let width = paint_badge(ui, end, text::badge_overridden(), pal.warn);
        overridden = Rect::from_min_max(end - vec2(width, 9.0), end + vec2(0.0, 9.0));
        badges_w += 4.0 + width;
    }
    let version = Rect::from_min_max(
        pos2(rect.right() - 10.0 - VERSION_W, rect.top() + 21.0),
        pos2(rect.right() - 10.0, rect.bottom() - 3.0),
    );

    let name_color = if row.on { pal.text } else { pal.faint };
    let mut folders = row.folders[..row.folders.len().min(FOLDERS_NAMED)].join(", ");
    if row.folders.len() > FOLDERS_NAMED {
        folders = format!("{folders} +{}", row.folders.len() - FOLDERS_NAMED);
    }
    let left = rect.left() + TEXT_X;
    let mut response = response;
    for (words, y, size, color, end) in [
        (&row.name, 12.0, 13.0, name_color, right.x - badges_w),
        (&folders, 33.0, 11.0, pal.dim, version.left()),
    ] {
        let job = LayoutJob::simple_singleline(words.clone(), FontId::proportional(size), color);
        let galley = truncated(ui, job, end - 8.0 - left);
        response = full_text_on_hover(response, &galley);
        let pos = pos2(left, rect.top() + y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, color);
    }

    // Added after the row, so a click on either is not also a click on the box.
    if row.releases.len() > 1 {
        versions(ui, version, row, actions);
    } else {
        let job =
            LayoutJob::simple_singleline(row.release.clone(), FontId::monospace(11.0), pal.dim);
        let galley = truncated(ui, job, VERSION_W);
        let x = version.right() - galley.size().x;
        let pos = pos2(x, version.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, pal.dim);
    }
    if let Some(priority) = row.priority {
        if response.drag_started_by(egui::PointerButton::Primary) {
            let id = row.id.clone();
            response.dnd_set_drag_payload(Dragged { id, priority });
        }
        // The line is on the side of the row where the dragged one will land.
        if let Some(dragged) = response.dnd_hover_payload::<Dragged>()
            && dragged.id != row.id
        {
            let y = if dragged.priority < priority {
                rect.bottom() - 1.0
            } else {
                rect.top() + 1.0
            };
            let line = Stroke::new(2.0, pal.accent);
            ui.painter().hline(rect.x_range(), y, line);
        }
        if let Some(dragged) = response.dnd_release_payload::<Dragged>()
            && dragged.id != row.id
        {
            actions.push(Action::DragCodeMod(dragged.id.clone(), row.id.clone()));
        }
    }
    let area = Rect::from_min_max(right - vec2(badge_w, 9.0), right + vec2(0.0, 9.0));
    let badge = (row.changed || row.clashes).then(|| {
        ui.interact(area, id.with("badge"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    });

    if !row.overridden.is_empty() {
        ui.interact(overridden, id.with("overridden"), Sense::hover())
            .on_hover_text(overridden_hover(&row.overridden));
    }

    let can_move = row.priority.map(|n| (n > 1, n < numbered));
    let no_many = |_| String::new();
    match row_menu(&response, 1, no_many, None, None, None, None, can_move) {
        Some(MenuChoice::Open) => actions.push(Action::OpenLocation(row.files_dir.clone())),
        Some(MenuChoice::Shift(up)) => actions.push(Action::MoveCodeMod(row.id.clone(), up)),
        Some(MenuChoice::Delete) => actions.push(Action::AskCodeDelete(row.id.clone(), None)),
        _ => {}
    }
    if badge.is_some_and(|b| b.clicked()) {
        actions.push(if row.changed {
            Action::AskCodeAccept(row.id.clone())
        } else {
            Action::ShowCodeClashes(true)
        });
    } else if response.clicked() {
        actions.push(Action::ToggleCodeMod(row.id.clone(), !row.on));
    }
}

/// Names each setting, and which of the player's own set it.
fn overridden_hover(settings: &[(String, Winner)]) -> String {
    let mut lines = vec![text::overridden_hover().to_owned()];
    for (setting, by) in settings.iter().take(OVERRIDDEN_NAMED) {
        let by = match by {
            Winner::ByHand => text::overridden_by_hand(),
            Winner::Manual => text::overridden_by_manual(),
        };
        lines.push(format!("{setting}: {by}"));
    }
    if settings.len() > OVERRIDDEN_NAMED {
        lines.push(format!("+{}", settings.len() - OVERRIDDEN_NAMED));
    }
    lines.join("\n")
}

/// The button with the version in use, and the list it opens.
fn versions(ui: &mut egui::Ui, area: Rect, row: &CodeRow, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let label = RichText::new(&row.release).monospace().size(11.0);
    // Room is left at the right for the arrow, which the fonts have no letter for.
    let button = ui.place(
        area,
        egui::Button::new((label, egui::Atom::grow())).truncate(),
    );
    let tip = pos2(button.rect.right() - 8.0, button.rect.center().y + 2.0);
    let arrow = vec![tip + vec2(-3.5, -4.0), tip + vec2(3.5, -4.0), tip];
    ui.painter()
        .add(Shape::convex_polygon(arrow, pal.dim, Stroke::NONE));
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::ComboBox,
            true,
            text::version_of(&row.name),
        )
    });
    Popup::menu(&button)
        .align(RectAlign::BOTTOM_END)
        .show(|ui| {
            ui.set_width(LIST_W);
            for release in &row.releases {
                ui.horizontal(|ui| {
                    let used = *release == row.release;
                    let name = RichText::new(release).monospace();
                    if ui.selectable_label(used, name).clicked() {
                        actions.push(Action::UseCodeVersion(row.id.clone(), release.clone()));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cross_button(ui, 20.0, &text::delete_version(release)).clicked() {
                            actions
                                .push(Action::AskCodeDelete(row.id.clone(), Some(release.clone())));
                        }
                    });
                });
            }
        });
}

/// Labels and what they stand for. The labels take the width they need; in a language where that
/// is too much, each goes above its value.
fn facts(ui: &mut egui::Ui, rows: &[(&str, String)]) {
    let pal = Palette::of(ui);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let widest = rows
        .iter()
        .map(|(label, _)| {
            let galley = ui
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), pal.dim);
            galley.size().x
        })
        .fold(0.0, f32::max);
    let beside = widest <= ui.available_width() * 0.4;
    for (label_key, value) in rows {
        let label = RichText::new(*label_key).color(pal.dim);
        let value = egui::Label::new(value).wrap();
        if beside {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(widest, 0.0), Layout::top_down(Align::Min), |ui| {
                    ui.set_min_width(widest);
                    ui.label(label);
                });
                ui.add_space(6.0);
                ui.vertical(|ui| ui.add(value));
            });
        } else {
            ui.label(label);
            ui.indent(("fact", label_key), |ui| ui.add(value));
        }
    }
}

fn disclaimer(ui: &mut egui::Ui, ticked: &mut bool) {
    let pal = Palette::of(ui);
    egui::Frame::new()
        .stroke(Stroke::new(1.0, pal.warn))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    RichText::new(text::disclaimer_risk())
                        .color(pal.warn)
                        .strong(),
                )
                .wrap(),
            );
            ui.add(egui::Label::new(text::disclaimer_trust()).wrap());
            ui.add_space(4.0);
            ui.checkbox(ticked, text::i_understand());
        });
}

/// Says which parts of the game a mod stands in for, if any.
fn replaces_warning(ui: &mut egui::Ui, parts: &[&str]) {
    let words = match parts {
        [] => return,
        ["Mods"] => text::code_replaces_loader().to_owned(),
        _ => text::code_replaces_parts(&parts.join(", ")),
    };
    let words = RichText::new(words).color(Palette::of(ui).warn).strong();
    ui.add(egui::Label::new(words).wrap());
}

/// A bar that stays in view, so that what is below the fold is not taken for absent.
fn solid_scroll_bar(ui: &mut egui::Ui) {
    ui.spacing_mut().scroll = egui::style::ScrollStyle {
        foreground_color: true,
        bar_inner_margin: 14.0,
        ..egui::style::ScrollStyle::solid()
    };
}

/// What the mod's files reach for, by group, with what is new first. `new` has a flag for each
/// finding, or is empty when there is nothing to compare with.
fn findings_list(ui: &mut egui::Ui, findings: &[Finding], new: &[bool]) {
    let pal = Palette::of(ui);
    if findings.is_empty() {
        ui.add(egui::Label::new(text::findings_none()).wrap());
        return;
    }
    ui.add(egui::Label::new(RichText::new(text::findings_intro()).color(pal.dim)).wrap());
    for group in Group::ALL {
        let mut listed: Vec<(&Finding, bool)> = findings
            .iter()
            .enumerate()
            .filter(|(_, f)| f.group == group)
            .map(|(at, f)| (f, new.get(at).copied().unwrap_or_default()))
            .collect();
        if listed.is_empty() {
            continue;
        }
        listed.sort_by_key(|(_, new)| !new);
        let title = match group {
            Group::Programs => text::findings_programs(),
            Group::Native => text::findings_native(),
            Group::Network => text::findings_network(),
            Group::Dynamic => text::findings_dynamic(),
            Group::Packs => text::findings_packs(),
            Group::Unchecked => text::findings_unchecked(),
        };
        let title = RichText::new(title).color(pal.warn).strong();
        ui.add(egui::Label::new(title).wrap());
        ui.indent(("findings", group), |ui| {
            for (finding, new) in listed.iter().take(FINDINGS_NAMED) {
                let mut words = finding.file.clone();
                if let Some(line) = finding.line {
                    words = format!("{words}:{line}");
                }
                if let Some(what) = &finding.what {
                    words = format!("{words} · {what}");
                }
                ui.horizontal_top(|ui| {
                    if *new {
                        let mark = RichText::new(text::finding_new()).color(pal.accent);
                        ui.label(mark.size(11.0).strong());
                    }
                    ui.add(egui::Label::new(RichText::new(words).monospace().size(11.0)).wrap());
                });
            }
            if listed.len() > FINDINGS_NAMED {
                let more = text::findings_more(listed.len() - FINDINGS_NAMED);
                ui.label(RichText::new(more).color(pal.dim));
            }
        });
    }
    ui.separator();
}

/// The two versions of an update, the new one set apart.
fn version_boxes(ui: &mut egui::Ui, from: &str, to: &str) {
    let pal = Palette::of(ui);
    let width = (ui.available_width() - 44.0) / 2.0;
    let one = |ui: &mut egui::Ui, title: &str, version: &str, new: bool| {
        let (stroke, fill, color) = if new {
            (
                Stroke::new(2.0, pal.accent),
                pal.accent.gamma_multiply(0.18),
                pal.text,
            )
        } else {
            (
                Stroke::new(1.0, pal.line),
                egui::Color32::TRANSPARENT,
                pal.dim,
            )
        };
        egui::Frame::new()
            .stroke(stroke)
            .fill(fill)
            .corner_radius(4)
            .inner_margin(egui::Margin::symmetric(8, 8))
            .show(ui, |ui| {
                ui.set_width(width - 20.0);
                ui.vertical_centered(|ui| {
                    let title = RichText::new(title).size(11.0);
                    ui.label(if new {
                        title.color(pal.accent).strong()
                    } else {
                        title.color(pal.dim)
                    });
                    ui.label(RichText::new(version).monospace().size(22.0).color(color));
                });
            });
    };
    ui.horizontal(|ui| {
        one(ui, text::version_in_use_now(), from, false);
        ui.label(RichText::new("→").size(20.0).color(pal.accent));
        one(ui, text::version_new(), to, true);
    });
}

fn heading(ui: &mut egui::Ui, title: String) {
    ui.add(egui::Label::new(RichText::new(title).size(17.0).strong()).wrap());
}

/// `main` is the green button, `other` a second way to confirm. Both wait for `enabled`.
fn buttons(
    ui: &mut egui::Ui,
    main: (&str, Action),
    other: Option<(&str, Action)>,
    enabled: bool,
    no: Action,
    actions: &mut Vec<Action>,
) {
    ui.add_space(6.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if primary_button(ui, main.0, enabled).clicked() {
            actions.push(main.1);
        }
        if let Some((label, yes)) = other {
            let button = egui::Button::new(label).min_size(vec2(0.0, 28.0));
            if ui.add_enabled(enabled, button).clicked() {
                actions.push(yes);
            }
        }
        if ui
            .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
            .clicked()
        {
            actions.push(no);
        }
    });
}

/// A modal that Escape or a click outside closes with `close`.
fn modal(
    root: &egui::Ui,
    id: &'static str,
    close: Option<Action>,
    actions: &mut Vec<Action>,
    contents: impl FnOnce(&mut egui::Ui, &mut Vec<Action>),
) {
    let response = egui::Modal::new(egui::Id::unique(id))
        .frame(modal_frame(root))
        .show(root.ctx(), |ui| {
            ui.set_width(DIALOG_W);
            ui.spacing_mut().item_spacing.y = 6.0;
            contents(ui, actions);
        });
    if let Some(close) = close
        && response.should_close()
    {
        actions.push(close);
    }
}

pub fn dialogs(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    if let Some(unpack) = &app.code.unpack {
        modal(root, "code_unpack", None, actions, |ui, actions| {
            heading(ui, text::code_unpacking().to_owned());
            progress(&unpack.job, ui, Action::CancelUnpack, actions);
        });
    }
    if let Some(ask) = &mut app.code.ask {
        modal(
            root,
            "code_add",
            Some(Action::CancelCodeAdd),
            actions,
            |ui, actions| add_dialog(ui, ask, actions),
        );
    }
    if let Some(asked) = &mut app.code.accept {
        let close = Some(Action::CancelCodeAccept);
        modal(root, "code_accept", close, actions, |ui, actions| {
            heading(
                ui,
                if asked.unaccepted {
                    text::code_turn_on_title(&asked.name)
                } else {
                    text::code_changed_title(&asked.name)
                },
            );
            let top = ui.cursor().top();
            replaces_warning(ui, &asked.replaces);
            let warning = ui.cursor().top() - top;
            let room = (ui.ctx().content_rect().height() - 320.0).max(120.0) - warning;
            solid_scroll_bar(ui);
            egui::ScrollArea::vertical()
                .max_height(room)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    findings_list(ui, &asked.findings, &[]);
                });
            disclaimer(ui, &mut asked.ticked);
            buttons(
                ui,
                (text::code_accept(), Action::ConfirmCodeAccept),
                None,
                asked.ticked,
                Action::CancelCodeAccept,
                actions,
            );
        });
    }
    if let Some(asked) = &app.code.delete {
        let close = Some(Action::CancelCodeDelete);
        modal(root, "code_delete", close, actions, |ui, actions| {
            let pal = Palette::of(ui);
            heading(ui, text::delete_one(&asked.label));
            ui.label(RichText::new(text::delete_permanent()).color(pal.danger));
            let (count, bytes) = asked.added;
            if count > 0 {
                let words = text::code_delete_added(count, &text::size(bytes));
                ui.add(egui::Label::new(RichText::new(words).color(pal.warn)).wrap());
            }
            let keeps = RichText::new(text::code_delete_keeps()).color(pal.dim);
            ui.add(egui::Label::new(keeps).wrap());
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let delete =
                    egui::Button::new(RichText::new(text::delete()).color(pal.panel).strong())
                        .fill(pal.danger)
                        .min_size(vec2(0.0, 28.0));
                if ui.add(delete).clicked() {
                    actions.push(Action::ConfirmCodeDelete);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelCodeDelete);
                }
            });
        });
    }
    if app.code.clashes_open {
        clashes(app, root, actions);
    }
}

fn add_dialog(ui: &mut egui::Ui, ask: &mut Ask, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let contents = &ask.contents;
    match &ask.update {
        Some(update) if update.weak => {
            heading(ui, text::code_add_title().to_owned());
            let body = text::code_weak_match(&update.name);
            ui.add(egui::Label::new(body).wrap());
        }
        Some(update) => {
            heading(ui, text::code_update_title(&update.name, &ask.release));
            version_boxes(ui, &update.from, &ask.release);
            let body = text::code_update_body(&ask.release, &update.from);
            ui.add(egui::Label::new(body).wrap());
        }
        None => heading(ui, text::code_add_title().to_owned()),
    }
    ui.add(egui::Label::new(RichText::new(&ask.file).monospace().size(12.0)).wrap());
    if let Some(file) = &contents.found_in {
        let words = RichText::new(text::code_found_in(file)).color(pal.warn);
        ui.add(egui::Label::new(words).wrap());
    }
    let top = ui.cursor().top();
    replaces_warning(ui, &script_mod::replaced_parts(&contents.settings));
    let warning = ui.cursor().top() - top;

    let mut rows = Vec::new();
    let runs: Vec<String> = contents
        .settings
        .iter()
        .map(|s| {
            let name = s.path.split_once('/').map_or(&*s.path, |(_, name)| name);
            let value = s.value.trim_matches('"').trim_start_matches('*');
            format!("{name}: {}", value.strip_prefix("res://").unwrap_or(value))
        })
        .collect();
    rows.push((text::fact_runs(), runs.join("\n")));
    let linked = &contents.linked;
    let adds: Vec<&str> = linked
        .folders
        .iter()
        .chain(&linked.files)
        .map(String::as_str)
        .collect();
    rows.push((text::fact_adds(), adds.join(", ")));
    if contents.bundled > 0 {
        rows.push((text::fact_also(), text::code_bundled(contents.bundled)));
    }
    let clashes = if ask.clashes.is_empty() {
        text::fact_none().to_owned()
    } else {
        ask.clashes.join(", ")
    };
    rows.push((text::fact_clashes(), clashes));
    if let Some(name) = &ask.separate_clash {
        rows.push((text::fact_separate_clash(), name.clone()));
    }
    if let Some(update) = ask.update.as_ref().filter(|u| u.added > 0 && !u.weak) {
        rows.push((text::fact_moved(), text::code_files(update.added)));
    }
    rows.push((text::fact_multiplayer(), text::fact_code_mod().to_owned()));
    for (label, list) in [
        (text::fact_left_out(), &contents.left_out),
        (text::fact_settings_left_out(), &contents.settings_left_out),
        (text::fact_missing(), &contents.missing),
    ] {
        if !list.is_empty() {
            rows.push((label, list.join(", ")));
        }
    }
    // The warning takes its room from the list, so the buttons stay where they are.
    let room = (ui.ctx().content_rect().height() - 420.0).max(120.0) - warning;
    solid_scroll_bar(ui);
    egui::ScrollArea::vertical()
        .max_height(room)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            findings_list(ui, &contents.findings, &ask.new);
            facts(ui, &rows);
        });

    disclaimer(ui, &mut ask.ticked);
    let add = |separate| Action::ConfirmCodeAdd { separate };
    let update = (text::code_update(), add(false));
    let separate = (text::code_add_separate(), add(true));
    let (main, other) = match &ask.update {
        Some(found) if found.weak => (separate, Some(update)),
        Some(_) => (update, Some(separate)),
        None => ((text::code_add(), add(false)), None),
    };
    buttons(ui, main, other, ask.ticked, Action::CancelCodeAdd, actions);
}

fn clashes(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let close = Some(Action::ShowCodeClashes(false));
    modal(root, "code_clashes", close, actions, |ui, actions| {
        let pal = Palette::of(ui);
        heading(ui, text::code_clashes_title(app.code.clashes.len()));
        ui.add(egui::Label::new(text::clash_intro()).wrap());
        let room = (ui.ctx().content_rect().height() - 260.0).max(120.0);
        egui::ScrollArea::vertical()
            .max_height(room)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for clash in &app.code.clashes {
                    let (Clashing::File(what) | Clashing::Setting(what)) = &clash.what;
                    ui.separator();
                    ui.add(egui::Label::new(RichText::new(what).monospace().size(12.0)).wrap());
                    let name = |at: &usize| app.code.on_names[*at].clone();
                    let Some((winner, others)) = clash.mods.split_last() else {
                        continue;
                    };
                    let others: Vec<String> = others.iter().map(name).collect();
                    facts(
                        ui,
                        &[
                            (text::clash_used(), name(winner)),
                            (text::clash_over(), others.join(", ")),
                        ],
                    );
                }
            });
        let warning = RichText::new(text::clash_warning()).color(pal.warn);
        ui.add(egui::Label::new(warning).wrap());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(egui::Button::new(text::close()).min_size(vec2(0.0, 28.0)))
                .clicked()
            {
                actions.push(Action::ShowCodeClashes(false));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Role;

    use super::*;

    fn code_row(name: &str, releases: &[&str]) -> CodeRow {
        CodeRow {
            unaccepted: false,
            id: name.to_owned(),
            name: name.to_owned(),
            release: releases[0].to_owned(),
            releases: releases.iter().map(|&r| r.to_owned()).collect(),
            folders: vec![format!("{name} folder")],
            files_dir: std::path::PathBuf::new(),
            on: true,
            priority: None,
            changed: false,
            clashes: false,
            overridden: Vec::new(),
            xinba: false,
            replaces: Vec::new(),
        }
    }

    #[test]
    fn a_card_holds_its_version_button_and_its_texts_do_not_overlap() {
        let ctx = egui::Context::default();
        crate::ui::theme::install(&ctx);
        ctx.enable_accesskit();
        let rows = [
            code_row("First", &["1.2.0", "1.1.0"]),
            code_row("Second", &["3.0.0"]),
            code_row("Third", &["2.1.0", "2.0.0"]),
        ];
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, shown) in rows.iter().enumerate() {
                row(ui, index, shown, 0, false, &mut Vec::new());
            }
        });
        output.textures_delta.clear();

        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        let bounds = |role: Role, label: &str| {
            let named = |n: &egui::accesskit::Node| n.role() == role && n.label() == Some(label);
            let node = nodes.iter().find(|(_, n)| named(n));
            let at = node.and_then(|(_, n)| n.bounds()).expect(label);
            Rect::from_min_max(
                pos2(at.x0 as f32, at.y0 as f32),
                pos2(at.x1 as f32, at.y1 as f32),
            )
        };
        let drawn: Vec<(&str, Rect)> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                Shape::Text(t) => Some((t.galley.text(), t.visual_bounding_rect())),
                _ => None,
            })
            .collect();

        let cards = rows.each_ref().map(|r| bounds(Role::CheckBox, &r.name));
        for pair in cards.windows(2) {
            assert_eq!(pair[0].bottom(), pair[1].top(), "{cards:?}");
        }
        for (shown, card) in rows.iter().zip(cards) {
            let inside: Vec<_> = drawn.iter().filter(|(_, at)| at.intersects(card)).collect();
            assert_eq!(
                inside.len(),
                4,
                "name, badge, folder and version: {inside:?}"
            );
            for (n, (text, at)) in inside.iter().enumerate() {
                assert!(card.contains_rect(*at), "{text} at {at:?} in {card:?}");
                for (other, beside) in &inside[n + 1..] {
                    assert!(!at.intersects(*beside), "{text} is over {other}");
                }
            }
            if shown.releases.len() > 1 {
                let button = bounds(Role::ComboBox, &text::version_of(&shown.name));
                assert!(
                    card.shrink(1.0).contains_rect(button),
                    "button {button:?} in card {card:?}"
                );
                let (_, badge) = inside
                    .iter()
                    .find(|(t, _)| *t == text::badge_runs_code())
                    .unwrap();
                assert!(!button.intersects(*badge), "{button:?} over {badge:?}");
            }
        }
    }
}
