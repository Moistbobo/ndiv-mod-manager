//! The window: top bar, mod list, side pane, status bar. Drawing only reads `App`; anything the
//! user does comes back as an `Action` for `App::act` to carry out.

pub mod icon;
pub mod theme;
mod widgets;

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
    OpenSettings,
    CloseSettings,
}

const ROW_H: f32 = 26.0;

pub fn draw(app: &mut App, root: &mut egui::Ui) -> Vec<Action> {
    let mut actions = Vec::new();
    top_bar(app, root, &mut actions);
    if app.settings_open {
        settings(app, root, &mut actions);
    }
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
                if let Some(icon) = &app.icon {
                    ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                        icon.id(),
                        vec2(18.0, 18.0),
                    )));
                }
                ui.label(
                    RichText::new("NDIV MOD MANAGER")
                        .extra_letter_spacing(2.2)
                        .size(11.5)
                        .strong(),
                );
                divider(ui);
                match &app.config.game_dir {
                    Some(dir) => {
                        let version = app.game_version.as_deref().unwrap_or("version unknown");
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label("Never Die in Vain");
                            ui.label(RichText::new(version).monospace().color(pal.dim));
                        })
                        .response
                        .on_hover_text(format!(
                            "{}\nGame version read from {}",
                            dir.display(),
                            game::CHANGELOG_FILE
                        ));
                    }
                    None => {
                        ui.label(RichText::new("Game folder not found").color(pal.warn));
                        if ui.button("Choose…").clicked() {
                            actions.push(Action::PickGameDir);
                        }
                    }
                }
                divider(ui);
                chip(ui, &format!("{} mods", app.mods.len()));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let launch =
                        widgets::primary_button(ui, "Launch", app.config.game_dir.is_some())
                            .on_hover_text("Deploy the ticked mods, then start the game");
                    if launch.clicked() {
                        actions.push(Action::Launch);
                    }
                    if widgets::gear_button(ui)
                        .on_hover_text("Settings: game folder, mods folder, theme")
                        .clicked()
                    {
                        actions.push(Action::OpenSettings);
                    }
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
                ui.label(RichText::new("Settings").size(17.0).strong());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("✕").on_hover_text("Close").clicked() {
                        actions.push(Action::CloseSettings);
                    }
                });
            });
            ui.add_space(6.0);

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

            caps_label(ui, "GAME FOLDER");
            match &app.config.game_dir {
                Some(dir) => path_label(ui, dir.display().to_string(), pal.text),
                None => path_label(ui, "Not found yet".into(), pal.warn),
            }
            ui.horizontal(|ui| {
                if ui
                    .button("Change…")
                    .on_hover_text("Choose the folder that contains NDIV.exe")
                    .clicked()
                {
                    actions.push(Action::PickGameDir);
                }
                if app.config.game_dir.is_some() {
                    let version = app.game_version.as_deref().unwrap_or("unknown");
                    ui.label(
                        RichText::new(format!(
                            "Game version {version}, from {}",
                            game::CHANGELOG_FILE
                        ))
                        .color(pal.dim),
                    );
                }
            });
            ui.add_space(10.0);

            caps_label(ui, "MODS FOLDER");
            path_label(ui, app.store.root().display().to_string(), pal.text);
            ui.horizontal(|ui| {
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
                        egui::Button::new("Use default"),
                    )
                    .on_hover_text("Use the store folder beside the manager")
                    .clicked()
                {
                    actions.push(Action::DefaultModsSource);
                }
                let note = if app.config.mods_source.is_some() {
                    "Your own folder. New builds here are deployed automatically."
                } else {
                    "Default: the store folder beside the manager."
                };
                ui.label(RichText::new(note).color(pal.dim));
            });
            ui.add_space(10.0);

            caps_label(ui, "THEME");
            ui.horizontal(|ui| {
                for (choice, label) in [
                    (ThemeChoice::System, "System"),
                    (ThemeChoice::Light, "Light"),
                    (ThemeChoice::Dark, "Dark"),
                ] {
                    if ui
                        .selectable_label(app.config.theme == choice, label)
                        .clicked()
                        && app.config.theme != choice
                    {
                        actions.push(Action::SetTheme(choice));
                    }
                }
                ui.label(RichText::new("System follows the Windows setting.").color(pal.dim));
            });
            ui.add_space(12.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::primary_button(ui, "Done", true).clicked() {
                    actions.push(Action::CloseSettings);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CloseSettings);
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
            FilterField::All => "All fields",
            FilterField::Name => "Name",
            FilterField::Version => "Version",
            FilterField::GameVersion => "Game version",
            FilterField::Author => "Author",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            FilterField::All => "Filter mods: name, version, game version, author…",
            FilterField::Name => "Filter by name…",
            FilterField::Version => "Filter by mod version…",
            FilterField::GameVersion => "Filter by game version, such as 0.7…",
            FilterField::Author => "Filter by author…",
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
    badge_right: f32,
    index_right: f32,
}

impl Columns {
    fn new(rect: egui::Rect) -> Self {
        let index_right = rect.right() - 10.0;
        let badge_right = rect.right() - 44.0;
        let author_end = badge_right - 108.0;
        let author = author_end - 130.0;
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
            badge_right,
            index_right,
        }
    }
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
                egui::ComboBox::from_id_salt("filter_field")
                    .selected_text(app.filter_field.label())
                    .width(118.0)
                    .show_ui(ui, |ui| {
                        for f in FilterField::ALL {
                            ui.selectable_value(&mut app.filter_field, f, f.label());
                        }
                    })
                    .response
                    .on_hover_text("What the filter box searches");
                let on = app
                    .mods
                    .iter()
                    .filter(|m| app.config.enabled.contains(&m.manifest.id))
                    .count();
                let count = format!("{on}/{}", app.mods.len());
                ui.add(
                    egui::TextEdit::singleline(&mut app.filter)
                        .hint_text(app.filter_field.hint())
                        .desired_width(ui.available_width() - 48.0),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
        });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.center().y, Stroke::new(1.0, pal.line));

    // Column titles, on the same positions as the rows below.
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    let cols = Columns::new(head);
    let p = ui.painter();
    p.hline(
        head.x_range(),
        head.bottom() - 0.5,
        Stroke::new(1.0, pal.line),
    );
    let y = head.center().y;
    for (x, align, title) in [
        (cols.name, Align2::LEFT_CENTER, "NAME"),
        (cols.version_right, Align2::RIGHT_CENTER, "VERSION"),
        (cols.game, Align2::LEFT_CENTER, "GAME"),
        (cols.author, Align2::LEFT_CENTER, "AUTHOR"),
        (cols.index_right, Align2::RIGHT_CENTER, "#"),
    ] {
        let g = p.layout_job(widgets::caps_job(title, 9.5, pal.faint));
        let pos = align
            .align_size_within_rect(
                g.size(),
                egui::Rect::from_center_size(egui::pos2(x, y), egui::Vec2::ZERO),
            )
            .min;
        p.galley(pos, g, pal.faint);
    }

    let conflicted = app.conflicted_ids();
    let missing = deploy::missing_for(&app.mods, &app.config.enabled);
    let game_version = app.game_version.clone();

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            if !missing.is_empty() {
                section_header(ui, "NOT IN MODS FOLDER", &missing.len().to_string());
                for (i, id) in missing.iter().enumerate() {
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
                if !app.filter_field.matches(&app.filter, mf) {
                    continue;
                }
                let on = app.config.enabled.contains(&mf.id);
                let (rect, resp) = row(ui, shown);
                shown += 1;
                let cols = Columns::new(rect);
                let y = rect.center().y;
                let text = if on { pal.text } else { pal.dim };
                let sub = if on { pal.dim } else { pal.faint };
                let fits = game_version
                    .as_deref()
                    .and_then(|g| game::version_fits(&mf.game_version, g));

                paint_check(ui, egui::pos2(cols.check, y), on);
                let p = ui.painter();
                p.text(
                    egui::pos2(cols.index_right, y),
                    Align2::RIGHT_CENTER,
                    format!("{:02}", n + 1),
                    FontId::monospace(11.0),
                    pal.faint,
                );
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    cols.author..=cols.author_end,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.author, y),
                    Align2::LEFT_CENTER,
                    &mf.author,
                    FontId::proportional(12.0),
                    sub,
                );
                let (game_text, game_color) = match (mf.game_version.trim(), fits) {
                    ("", _) => ("any", pal.faint),
                    (v, Some(false)) => (v, pal.danger),
                    (v, _) => (v, sub),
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
                    game_color,
                );
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    cols.name_end..=cols.game - 8.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.version_right, y),
                    Align2::RIGHT_CENTER,
                    &mf.version,
                    FontId::monospace(12.0),
                    text,
                );
                p.with_clip_rect(egui::Rect::from_x_y_ranges(
                    rect.left()..=cols.name_end - 8.0,
                    rect.y_range(),
                ))
                .text(
                    egui::pos2(cols.name, y),
                    Align2::LEFT_CENTER,
                    &mf.name,
                    FontId::proportional(13.5),
                    text,
                );
                let badge_at = egui::pos2(cols.badge_right, y);
                if app.waiting.contains(&mf.id) {
                    paint_badge(ui, badge_at, "WAITING", pal.warn);
                } else if conflicted.contains(mf.id.as_str()) {
                    paint_badge(ui, badge_at, "CONFLICT", pal.danger);
                } else if fits == Some(false) {
                    paint_badge(ui, badge_at, "GAME VERSION", pal.danger);
                }

                let mut hover = format!(
                    "{}\n\nid: {}   version: {}   made for game version: {}",
                    if mf.description.is_empty() {
                        "(no description)"
                    } else {
                        &mf.description
                    },
                    mf.id,
                    mf.version,
                    game_text,
                );
                if fits == Some(false) {
                    hover.push_str(&format!(
                        "\n\nMade for {}. The game is {}, so the game will probably refuse it \
                         (its MODS menu shows why).",
                        mf.game_version.trim(),
                        game_version.as_deref().unwrap_or("?"),
                    ));
                }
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

#[cfg(test)]
mod tests {
    use super::FilterField;
    use ndiv_mod_manager::manifest::ModManifest;

    fn m(name: &str, version: &str, game: &str, author: &str) -> ModManifest {
        ModManifest {
            id: name.to_lowercase().replace(' ', "_"),
            name: name.into(),
            version: version.into(),
            author: author.into(),
            description: String::new(),
            game_version: game.into(),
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
}
