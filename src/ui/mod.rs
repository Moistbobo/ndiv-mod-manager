//! The window: top bar, mod list, side pane, status bar. Drawing only reads `App`; anything the
//! user does comes back as an `Action` for `App::act` to carry out.

pub mod theme;
mod widgets;

use std::path::Path;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Sense, Stroke, vec2};
use ndiv_mod_manager::config::ThemeChoice;
use ndiv_mod_manager::conflict::ConflictKind;
use ndiv_mod_manager::deploy;
use ndiv_mod_manager::game;
use ndiv_mod_manager::link::LinkKind;

use crate::App;
use theme::Palette;
use widgets::{caps_label, chip, paint_badge, paint_check, section_header, status_dot};

pub enum Action {
    Toggle(String, bool),
    PickGameDir,
    PickModsSource,
    DefaultModsSource,
    Launch,
    SetTheme(ThemeChoice),
    DismissErrors,
}

const ROW_H: f32 = 26.0;

pub fn draw(app: &mut App, root: &mut egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    top_bar(app, root, &mut actions);
    status_bar(app, root);
    egui::Panel::right("side")
        .resizable(true)
        .default_size(420.0)
        .size_range(280.0..=700.0)
        .frame(egui::Frame::new().fill(root.visuals().panel_fill))
        .show(root, |ui| side_pane(app, ui));
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(root.visuals().panel_fill))
        .show(root, |ui| mod_list(app, ui, &mut actions));
    actions
}

/// The last few parts of a path, which is what tells folders apart; the full path is on hover.
fn short_path(path: &Path) -> String {
    let parts: Vec<_> = path.components().collect();
    if parts.len() <= 3 {
        return path.display().to_string();
    }
    let tail: std::path::PathBuf = parts[parts.len() - 3..].iter().collect();
    format!("…\\{}", tail.display())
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
                let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                let c = rect.center();
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        c + vec2(0.0, -6.0),
                        c + vec2(6.0, 0.0),
                        c + vec2(0.0, 6.0),
                        c + vec2(-6.0, 0.0),
                    ],
                    pal.info,
                    Stroke::NONE,
                ));
                ui.label(
                    RichText::new("NDIV MOD MANAGER")
                        .extra_letter_spacing(2.2)
                        .size(11.5)
                        .strong(),
                );
                divider(ui);
                match &app.config.game_dir {
                    Some(dir) => {
                        ui.label("Never Die in Vain")
                            .on_hover_text(dir.display().to_string());
                    }
                    None => {
                        ui.label(RichText::new("Game folder not found").color(pal.warn));
                        if ui.button("Choose…").clicked() {
                            actions.push(Action::PickGameDir);
                        }
                    }
                }
                divider(ui);
                caps_label(ui, "MODS FOLDER");
                ui.label(
                    RichText::new(short_path(app.store.root()))
                        .monospace()
                        .size(12.0),
                )
                .on_hover_text(app.store.root().display().to_string());
                if ui
                    .button("Change…")
                    .on_hover_text("Choose the folder your mods are built into")
                    .clicked()
                {
                    actions.push(Action::PickModsSource);
                }
                if ui
                    .add_enabled(
                        app.config.mods_source.is_some(),
                        egui::Button::new("Default"),
                    )
                    .on_hover_text("Use the store folder beside the manager")
                    .clicked()
                {
                    actions.push(Action::DefaultModsSource);
                }
                chip(ui, &format!("{} mods", app.mods.len()));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let launch =
                        widgets::primary_button(ui, "Launch", app.config.game_dir.is_some())
                            .on_hover_text("Deploy the ticked mods, then start the game");
                    if launch.clicked() {
                        actions.push(Action::Launch);
                    }
                    ui.add_space(6.0);
                    for (choice, label) in [
                        (ThemeChoice::Dark, "Dark"),
                        (ThemeChoice::Light, "Light"),
                        (ThemeChoice::System, "System"),
                    ] {
                        if ui
                            .selectable_label(app.config.theme == choice, label)
                            .clicked()
                            && app.config.theme != choice
                        {
                            actions.push(Action::SetTheme(choice));
                        }
                    }
                    caps_label(ui, "THEME");
                });
            });
        });

    if !app.errors.is_empty() {
        let strip = egui::Frame::new()
            .fill(pal.danger.gamma_multiply(0.16))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.6)));
        egui::Panel::top("errors")
            .resizable(false)
            .frame(strip)
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        for e in &app.errors {
                            ui.label(RichText::new(e).color(pal.danger));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                        if ui.button("Dismiss").clicked() {
                            actions.push(Action::DismissErrors);
                        }
                    });
                });
            });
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
                let conflicts = app.game_conflicts().count();
                if conflicts > 0 {
                    let s = if conflicts == 1 { "" } else { "s" };
                    ui.label(
                        RichText::new(format!("⚠ {conflicts} file conflict{s}")).color(pal.warn),
                    );
                }
                ui.label(
                    RichText::new(format!("{} in the game's mods folder", app.deployed.len()))
                        .color(pal.dim),
                );
                if app.watcher.is_some() {
                    status_dot(
                        ui,
                        pal.accent,
                        RichText::new("watching for new builds").color(pal.dim),
                    );
                } else {
                    status_dot(
                        ui,
                        pal.danger,
                        RichText::new("not watching").color(pal.danger),
                    );
                }
                if app.running {
                    status_dot(ui, pal.warn, RichText::new("game running").color(pal.warn));
                }
                if !app.waiting.is_empty() {
                    ui.label(
                        RichText::new(format!("{} update(s) waiting", app.waiting.len()))
                            .color(pal.warn),
                    );
                }
                if let Some(m) = app.messages.last() {
                    divider(ui);
                    ui.add(egui::Label::new(RichText::new(m).color(pal.dim)).truncate())
                        .on_hover_text(app.messages.join("\n"));
                }
            });
        });
}

fn matches(filter: &str, fields: &[&str]) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || fields.iter().any(|s| s.to_lowercase().contains(&f))
}

/// One clickable list row. Returns the row rect and whether it was clicked.
fn row(ui: &mut egui::Ui, index: usize) -> (egui::Rect, egui::Response) {
    let pal = Palette::of(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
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

fn mod_list(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;

    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                caps_label(ui, "INSTALLED");
                let on = app
                    .mods
                    .iter()
                    .filter(|m| app.config.enabled.contains(&m.manifest.id))
                    .count();
                let count = format!("{on}/{}", app.mods.len());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.filter)
                            .hint_text("Filter mods — name, id, author…")
                            .desired_width(ui.available_width()),
                    );
                });
            });
        });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1.0, pal.line));

    let conflicted = app.conflicted_ids();
    let missing = deploy::missing_for(&app.mods, &app.config.enabled);

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            if !missing.is_empty() {
                section_header(ui, "NOT IN MODS FOLDER", &missing.len().to_string());
                for (i, id) in missing.iter().enumerate() {
                    let (rect, resp) = row(ui, i);
                    paint_check(ui, rect.left_center() + vec2(18.0, 0.0), true);
                    let p = ui.painter();
                    p.text(
                        rect.left_center() + vec2(34.0, 0.0),
                        Align2::LEFT_CENTER,
                        id,
                        FontId::proportional(13.0),
                        pal.dim,
                    );
                    paint_badge(
                        ui,
                        rect.right_center() - vec2(44.0, 0.0),
                        "MISSING",
                        pal.dim,
                    );
                    let resp = resp.on_hover_text(
                        "Ticked, but not in the mods folder right now. Click to untick it.",
                    );
                    if resp.clicked() {
                        actions.push(Action::Toggle(id.clone(), false));
                    }
                }
            }

            section_header(ui, "MODS", &app.mods.len().to_string());
            if app.mods.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No mods yet.").color(pal.dim));
                    ui.label(
                        RichText::new("Drop a .zip or mod folder onto this window to add one.")
                            .color(pal.dim),
                    );
                });
            }
            let mut sorted: Vec<_> = app.mods.iter().collect();
            sorted.sort_by_key(|m| m.manifest.name.to_lowercase());
            let mut shown = 0;
            for (n, m) in sorted.iter().enumerate() {
                let mf = &m.manifest;
                if !matches(
                    &app.filter,
                    &[&mf.name, &mf.id, &mf.author, &mf.description],
                ) {
                    continue;
                }
                let on = app.config.enabled.contains(&mf.id);
                let (rect, resp) = row(ui, shown);
                shown += 1;
                let text = if on { pal.text } else { pal.dim };
                let sub = if on { pal.dim } else { pal.faint };

                paint_check(ui, rect.left_center() + vec2(18.0, 0.0), on);
                let right = rect.right();
                let idx_x = right - 10.0;
                let badge_right = right - 44.0;
                let author_x = badge_right - 92.0 - 130.0;
                let version_right = author_x - 12.0;
                let p = ui.painter();
                p.text(
                    egui::pos2(idx_x, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{:02}", n + 1),
                    FontId::monospace(11.0),
                    pal.faint,
                );
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    author_x..=badge_right - 92.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(author_x, rect.center().y),
                    Align2::LEFT_CENTER,
                    &mf.author,
                    FontId::proportional(12.0),
                    sub,
                );
                let version = p.layout_no_wrap(mf.version.clone(), FontId::monospace(12.0), text);
                let version_left = version_right - version.size().x;
                p.galley(
                    egui::pos2(version_left, rect.center().y - version.size().y / 2.0),
                    version,
                    text,
                );
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    rect.left()..=version_left - 10.0,
                    rect.y_range(),
                ))
                .text(
                    rect.left_center() + vec2(34.0, 0.0),
                    Align2::LEFT_CENTER,
                    &mf.name,
                    FontId::proportional(13.5),
                    text,
                );
                if app.waiting.contains(&mf.id) {
                    paint_badge(
                        ui,
                        egui::pos2(badge_right, rect.center().y),
                        "WAITING",
                        pal.warn,
                    );
                } else if conflicted.contains(mf.id.as_str()) {
                    paint_badge(
                        ui,
                        egui::pos2(badge_right, rect.center().y),
                        "CONFLICT",
                        pal.danger,
                    );
                }

                let hover = format!(
                    "{}\n\nid: {}   game version: {}",
                    if mf.description.is_empty() {
                        "(no description)"
                    } else {
                        &mf.description
                    },
                    mf.id,
                    if mf.game_version.is_empty() {
                        "any"
                    } else {
                        &mf.game_version
                    },
                );
                if resp.on_hover_text(hover).clicked() {
                    actions.push(Action::Toggle(mf.id.clone(), !on));
                }
            }
            if shown == 0 && !app.mods.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No mods match the filter.").color(pal.dim));
                });
            }
        });
}

fn link_badge(pal: &Palette, kind: LinkKind) -> (&'static str, egui::Color32) {
    match kind {
        LinkKind::Junction => ("JUNCTION", pal.info),
        LinkKind::Hardlink => ("HARDLINK", pal.accent),
        LinkKind::Copy => ("COPY", pal.warn),
    }
}

fn side_pane(app: &App, ui: &mut egui::Ui) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    // Separate the pane from the list.
    let r = ui.max_rect();
    ui.painter()
        .vline(r.left() + 0.5, r.y_range(), Stroke::new(1.0, pal.line));

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let linked: std::collections::BTreeSet<&str> =
                app.deployed.iter().map(|(n, _)| game::entry_id(n)).collect();
            let to_add: Vec<_> = app
                .mods
                .iter()
                .filter(|m| {
                    app.config.enabled.contains(&m.manifest.id)
                        && !linked.contains(m.manifest.id.as_str())
                })
                .collect();
            let live = app
                .deployed
                .iter()
                .filter(|(n, _)| app.config.enabled.contains(game::entry_id(n)))
                .count();
            section_header(ui, "IN GAME MODS FOLDER", &format!("{live} linked"));
            if app.deployed.is_empty() && to_add.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("   Nothing linked yet. Tick mods and press Launch.").color(pal.dim),
                );
                ui.add_space(8.0);
            }
            let mut i = 0;
            let mut linked_no = 0;
            for (name, kind) in &app.deployed {
                let on = app.config.enabled.contains(game::entry_id(name));
                let (rect, resp) = row(ui, i);
                i += 1;
                let p = ui.painter();
                let num = if on {
                    linked_no += 1;
                    format!("{linked_no:02}")
                } else {
                    "–".into()
                };
                p.text(
                    rect.left_center() + vec2(30.0, 0.0),
                    Align2::RIGHT_CENTER,
                    num,
                    FontId::monospace(11.0),
                    pal.faint,
                );
                paint_check(ui, rect.left_center() + vec2(46.0, 0.0), on);
                let color = if on { pal.text } else { pal.faint };
                let g = p.layout_no_wrap(name.clone(), FontId::monospace(12.5), color);
                let pos = rect.left_center() + vec2(62.0, -g.size().y / 2.0);
                let width = g.size().x;
                p.galley(pos, g, color);
                if !on {
                    let y = rect.center().y;
                    p.hline(pos.x..=pos.x + width, y, Stroke::new(1.0, color));
                }
                let (label, c) = link_badge(&pal, *kind);
                paint_badge(ui, rect.right_center() - vec2(10.0, 0.0), label, if on { c } else { pal.faint });
                if !on {
                    resp.on_hover_text("Ticked off: removed from the game's mods folder on Launch.");
                }
            }
            for m in &to_add {
                let (rect, resp) = row(ui, i);
                i += 1;
                let p = ui.painter();
                p.text(
                    rect.left_center() + vec2(30.0, 0.0),
                    Align2::RIGHT_CENTER,
                    "+",
                    FontId::monospace(11.0),
                    pal.accent,
                );
                p.text(
                    rect.left_center() + vec2(62.0, 0.0),
                    Align2::LEFT_CENTER,
                    m.entry_name(),
                    FontId::monospace(12.5),
                    pal.dim,
                );
                paint_badge(ui, rect.right_center() - vec2(10.0, 0.0), "ON LAUNCH", pal.dim);
                resp.on_hover_text(
                    "Linked when you press Launch. The first time, tick it in the game's MODS menu and restart.",
                );
            }

            let conflicts: Vec<_> = app.game_conflicts().collect();
            section_header(ui, "CONFLICTS", &conflicts.len().to_string());
            if conflicts.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("   No conflicts between the mods that are on.").color(pal.dim));
                ui.add_space(8.0);
            } else {
                for (i, c) in conflicts.iter().enumerate() {
                    let (rect, resp) = row(ui, i);
                    let p = ui.painter();
                    let ids = c.mod_ids.join(", ");
                    let ids_g = p.layout_no_wrap(ids, FontId::proportional(11.5), pal.danger);
                    let ids_w = ids_g.size().x;
                    p.galley(
                        rect.right_center() - vec2(10.0 + ids_w, ids_g.size().y / 2.0),
                        ids_g,
                        pal.danger,
                    );
                    p.with_clip_rect(egui::Rect::from_x_y_ranges(
                        rect.left()..=rect.right() - ids_w - 20.0,
                        rect.y_range(),
                    ))
                    .text(
                        rect.left_center() + vec2(10.0, 0.0),
                        Align2::LEFT_CENTER,
                        &c.path,
                        FontId::monospace(11.5),
                        pal.text,
                    );
                    resp.on_hover_text(format!(
                        "{}\nThe mod lower in the game's MODS list wins this file.",
                        c.path
                    ));
                }
            }

            section_header(ui, "HOW IT WORKS", "");
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for line in [
                        "Drop a .zip or mod folder onto this window to add it to the mods folder.",
                        "Tick a mod and press Launch to link it into the game.",
                        "A mod linked for the first time must be ticked once in the game's MODS menu, then restart the game.",
                        "Load order is set in the game's MODS menu: the mod lower in that list wins a conflict.",
                    ] {
                        ui.label(RichText::new(format!("•  {line}")).color(pal.dim).size(12.0));
                    }
                });
        });
}

impl App {
    pub(crate) fn game_conflicts(
        &self,
    ) -> impl Iterator<Item = &ndiv_mod_manager::conflict::Conflict> {
        self.conflicts
            .iter()
            .filter(|c| c.kind == ConflictKind::GameFile)
    }

    fn conflicted_ids(&self) -> std::collections::BTreeSet<&str> {
        self.game_conflicts()
            .flat_map(|c| c.mod_ids.iter().map(String::as_str))
            .collect()
    }
}
