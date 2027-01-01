//! The User files page: the User Dropbox's translations or decals on the left and its music on the
//! right, each file ticked in or out of the game.

use std::collections::BTreeMap;

use eframe::egui::{
    self, Align, Align2, Atom, FontId, Layout, Popup, RectAlign, RichText, Sense, Shape, Stroke,
    TextWrapMode, text::LayoutJob, text::TextFormat, vec2,
};
use ndiv_mod_manager::dropbox::{FileKind, FileState, UserFile};
use ndiv_mod_manager::game::{self, MusicPlace};
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::widgets::{caps_label, cell, filter_box, paint_badge, paint_check, section_header};
use super::{
    Action, MenuChoice, Selection, Shown, column_titles, delete_pressed, help_lines, keyed_row,
    list_keys, paint_added, paint_selected, place_name, row_menu, selection_bar, shown_switch,
    tick_box,
};
use crate::{App, Tab};

/// A page to open in the browser: its label, the line under it, and its address.
type Link = (fn() -> &'static str, fn() -> &'static str, &'static str);

const TRANSLATION_LINKS: [Link; 2] = [
    (
        text::download_translations,
        text::download_translations_note,
        "https://github.com/Moistbobo/ndiv-localisation-automation/releases",
    ),
    (
        text::request_language,
        text::request_language_note,
        "https://github.com/Moistbobo/ndiv-localisation-automation/issues/new?template=request-language.yml",
    ),
];

/// Where each column sits in a row, shared by the header and the rows.
struct Columns {
    check: f32,
    name: f32,
    name_end: f32,
    detail_right: f32,
    added: f32,
    badge_right: f32,
}

impl Columns {
    fn new(rect: egui::Rect, kind: FileKind) -> Self {
        let badge_right = rect.right() - 10.0;
        let added = badge_right - 178.0;
        let detail_right = added - 14.0;
        // Music and decals show "WAV · 35.6 MB"; language codes are shorter.
        let detail_width = match kind {
            FileKind::Translation => 64.0,
            FileKind::Music | FileKind::Decal => 108.0,
        };
        Self {
            check: rect.left() + 16.0,
            name: rect.left() + 32.0,
            name_end: detail_right - detail_width - 8.0,
            detail_right,
            added,
            badge_right,
        }
    }
}

/// One panel's list and controls, borrowed out of `App` so both panels can draw on one page.
struct Panel<'a> {
    kind: FileKind,
    title: &'static str,
    files: &'a mut Vec<UserFile>,
    filter: &'a mut String,
    shown: &'a mut Shown,
    selection: &'a mut Selection,
    added: Option<&'a BTreeMap<String, u64>>,
    /// The game has a folder for each `MusicPlace`; `None` for translations.
    play_in: Option<bool>,
    /// For the left half, which of its two lists is in front.
    decals_in_front: Option<&'a mut bool>,
    /// Whether this is the panel that keyboard shortcuts act on.
    keys: bool,
}

pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;

    let old_game = app
        .game_version
        .as_deref()
        .filter(|v| game::is_older(v, game::USER_FILES_SINCE));
    if let Some(v) = old_game {
        let warning = text::old_game_user_files(v, game::USER_FILES_SINCE);
        egui::Frame::new()
            .fill(pal.panel)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.label(RichText::new(warning).color(pal.warn).size(12.0));
            });
    }

    let running = app.running;
    let has_folders = !app
        .game_version
        .as_deref()
        .is_some_and(|v| game::is_older(v, game::MUSIC_FOLDERS_SINCE));
    let App {
        translation_list,
        translation_filter,
        translation_shown,
        translation_selection,
        music_list,
        music_filter,
        music_shown,
        music_selection,
        decal_list,
        decal_filter,
        decal_shown,
        decal_selection,
        decals_in_front,
        session,
        music_keys,
        ..
    } = app;
    let takes_keys = list_keys(ui);
    let added = session.added.as_ref();
    let translation_dates = added.map(|a| &a.localizations);
    let music_dates = added.map(|a| &a.music);
    let mut left = if *decals_in_front {
        Panel {
            kind: FileKind::Decal,
            title: text::panel_decals(),
            files: decal_list,
            filter: decal_filter,
            shown: decal_shown,
            selection: decal_selection,
            added: added.map(|a| &a.decals),
            play_in: None,
            decals_in_front: Some(decals_in_front),
            keys: takes_keys && !*music_keys,
        }
    } else {
        Panel {
            kind: FileKind::Translation,
            title: text::panel_translations(),
            files: translation_list,
            filter: translation_filter,
            shown: translation_shown,
            selection: translation_selection,
            added: translation_dates,
            play_in: None,
            decals_in_front: Some(decals_in_front),
            keys: takes_keys && !*music_keys,
        }
    };
    let mut music = Panel {
        kind: FileKind::Music,
        title: text::panel_music(),
        files: music_list,
        filter: music_filter,
        shown: music_shown,
        selection: music_selection,
        added: music_dates,
        play_in: Some(has_folders),
        decals_in_front: None,
        keys: takes_keys && *music_keys,
    };

    // Translations or decals on the left, music on the right, split down the middle.
    let width = ui.available_width();
    let height = ui.available_height();
    let half = ((width - 1.0) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let first =
            ui.allocate_ui_with_layout(vec2(half, height), Layout::top_down(Align::Min), |ui| {
                ui.set_min_height(height);
                panel(ui, actions, running, &mut left);
            });
        let (rule, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
        ui.painter().vline(
            rule.center().x,
            rule.y_range(),
            egui::Stroke::new(1.0, pal.line),
        );
        let second = ui.allocate_ui_with_layout(
            vec2((width - 1.0 - half).max(0.0), height),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_min_height(height);
                panel(ui, actions, running, &mut music);
            },
        );
        // The keys go to the panel that was clicked last.
        if takes_keys
            && ui.input(|i| i.pointer.any_pressed())
            && let Some(at) = ui.input(|i| i.pointer.interact_pos())
        {
            if first.response.rect.contains(at) {
                *music_keys = false;
            } else if second.response.rect.contains(at) {
                *music_keys = true;
            }
        }
    });
}

fn panel(ui: &mut egui::Ui, actions: &mut Vec<Action>, running: bool, p: &mut Panel) {
    let pal = Palette::of(ui);
    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            // The page takes the gap away to set the two panels side by side.
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                match p.decals_in_front.as_deref_mut() {
                    Some(front) => {
                        for (decals, title) in [
                            (false, text::panel_translations()),
                            (true, text::panel_decals()),
                        ] {
                            ui.selectable_value(front, decals, RichText::new(title).size(11.0));
                        }
                    }
                    None => caps_label(ui, p.title),
                }
                let on = p.files.iter().filter(|l| l.state != FileState::Off).count();
                let count = format!("{on}/{}", p.files.len());
                let width = ui.available_width() - 48.0;
                filter_box(ui, p.filter, text::hint_name(), width, p.keys);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(count).monospace().color(pal.dim));
                });
            });
            shown_switch(ui, p.shown, |ui| {
                if p.kind == FileKind::Translation {
                    translation_links(ui);
                }
            });
        });

    let filter = p.filter.trim().to_lowercase();
    let shown: Vec<&UserFile> = p
        .files
        .iter()
        .filter(|l| l.name.to_lowercase().contains(&filter))
        .filter(|l| p.shown.admits(l.state != FileState::Off))
        .collect();
    let keys: Vec<String> = shown.iter().map(|l| l.key()).collect();
    let switch = selection_bar(ui, p.selection, &keys, &keys, !running, p.keys);
    if p.keys && !p.selection.is_empty() && delete_pressed(ui) {
        actions.push(Action::AskDelete(Tab::UserFiles, p.selection.keys()));
    }
    if let Some(on) = switch {
        let chosen = keys.iter().filter(|key| p.selection.contains(key));
        actions.push(Action::SetFiles(p.kind, chosen.cloned().collect(), on));
    }
    column_titles(ui, |head| {
        let cols = Columns::new(head, p.kind);
        let detail = match p.kind {
            FileKind::Translation => text::col_language(),
            FileKind::Music | FileKind::Decal => text::col_format(),
        };
        vec![
            (cols.name, Align2::LEFT_CENTER, text::col_name()),
            (cols.detail_right, Align2::RIGHT_CENTER, detail),
            (cols.added, Align2::LEFT_CENTER, text::col_added()),
        ]
    });

    egui::ScrollArea::vertical()
        .id_salt(("user_files", p.kind as u8))
        .auto_shrink(false)
        .show(ui, |ui| {
            let note = |ui: &mut egui::Ui, text: &str| {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(text).color(pal.dim));
                });
            };
            if p.files.is_empty() {
                note(
                    ui,
                    match p.kind {
                        FileKind::Translation => text::drop_translation(),
                        FileKind::Music => text::drop_music(),
                        FileKind::Decal => text::drop_decal(),
                    },
                );
            } else if shown.is_empty() {
                note(
                    ui,
                    match p.kind {
                        FileKind::Translation => text::no_translation_match(),
                        FileKind::Music => text::no_music_match(),
                        FileKind::Decal => text::no_decal_match(),
                    },
                );
            }
            let delete_many: fn(usize) -> String = match p.kind {
                FileKind::Translation => text::delete_translations_menu,
                FileKind::Music => text::delete_music_menu,
                FileKind::Decal => text::delete_decals_menu,
            };
            // Headings only once a song has a folder; until then every song plays anywhere.
            let grouped = p.files.iter().any(|f| f.place != MusicPlace::Anywhere);
            let mut heading = None;
            for (i, (file, key)) in shown.iter().zip(&keys).enumerate() {
                if grouped && heading != Some(file.place) {
                    heading = Some(file.place);
                    let count = shown.iter().filter(|f| f.place == file.place).count();
                    section_header(ui, place_name(file.place), &count.to_string());
                }
                let on = file.state != FileState::Off;
                let (rect, resp) = keyed_row(ui, i, key);
                let cols = Columns::new(rect, p.kind);
                if p.selection.contains(key) {
                    paint_selected(ui, rect);
                }
                let y = rect.center().y;
                let color = if on { pal.text } else { pal.dim };
                paint_check(ui, egui::pos2(cols.check, y), on);
                let (_, name_cut) = cell(
                    ui,
                    egui::pos2(cols.name, y),
                    Align2::LEFT_CENTER,
                    &file.name,
                    FontId::proportional(13.0),
                    color,
                    cols.name_end - cols.name,
                );
                let painter = ui.painter();
                painter.text(
                    egui::pos2(cols.detail_right, y),
                    Align2::RIGHT_CENTER,
                    &file.detail,
                    FontId::monospace(11.5),
                    color,
                );
                paint_added(
                    ui,
                    cols.added,
                    y,
                    p.added,
                    key,
                    if on { pal.dim } else { pal.faint },
                );
                if file.state == FileState::InGame {
                    let at = egui::pos2(cols.badge_right, y);
                    paint_badge(ui, at, text::badge_added_in_game(), pal.info);
                }
                let hover = match file.state {
                    FileState::Off => text::file_off(),
                    FileState::Linked => text::file_linked(),
                    FileState::InGame => text::file_in_game(),
                };
                let tick = tick_box(ui, rect, cols.name, key).on_hover_text(hover);
                if tick.clicked() {
                    actions.push(Action::SetFiles(p.kind, vec![key.clone()], !on));
                }
                if resp.clicked() {
                    let held = ui.input(|i| i.modifiers);
                    p.selection.click(key, &keys, held.shift, held.command);
                }
                let resp = if name_cut {
                    resp.on_hover_text(&file.name)
                } else {
                    resp
                };
                let resp = resp | tick;
                if resp.secondary_clicked() {
                    p.selection.context(key);
                }
                match row_menu(
                    &resp,
                    p.selection.len(),
                    delete_many,
                    None,
                    None,
                    p.play_in,
                    None,
                    None,
                ) {
                    Some(MenuChoice::Open) => {
                        actions.push(Action::OpenLocation(file.path.clone()));
                    }
                    Some(MenuChoice::Delete) => {
                        actions.push(Action::AskDelete(Tab::UserFiles, p.selection.keys()));
                    }
                    Some(MenuChoice::PlayIn(place)) => {
                        actions.push(Action::MoveMusic(p.selection.keys(), place));
                    }
                    // There is nothing to edit or render a sheet of here.
                    Some(
                        MenuChoice::Edit
                        | MenuChoice::ContactSheet
                        | MenuChoice::Move(_)
                        | MenuChoice::NewFolder
                        | MenuChoice::Shift(_),
                    )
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
                    let lines: &[&str] = match p.kind {
                        FileKind::Translation => &[
                            text::help_drop_translation(),
                            text::help_tick_translation(),
                            text::help_pick_language(),
                        ],
                        FileKind::Music => &[
                            text::help_drop_music(),
                            text::help_replace_music(),
                            text::help_place_music(),
                            text::help_play_music(),
                        ],
                        FileKind::Decal => &[
                            text::help_drop_decal(),
                            text::help_replace_music(),
                            text::help_pick_decal(),
                        ],
                    };
                    help_lines(ui, lines);
                });
        });
}

fn translation_links(ui: &mut egui::Ui) {
    let pal = Palette::of(ui);
    // Painted, as the fonts have no letter for it.
    let arrow = Atom::paint(vec2(7.0, 4.0), |ui, args| {
        let at = args.rect;
        let corners = vec![at.left_top(), at.right_top(), at.center_bottom()];
        ui.painter()
            .add(Shape::convex_polygon(corners, pal.info, Stroke::NONE));
    });
    let label = RichText::new(text::get_translations()).color(pal.info);
    let button = ui.add(egui::Button::new((label, arrow)).frame_when_inactive(false));
    Popup::menu(&button)
        .align(RectAlign::BOTTOM_END)
        .show(|ui| {
            ui.set_min_width(240.0);
            let font = egui::TextStyle::Button.resolve(ui.style());
            for (i, (label, note, url)) in TRANSLATION_LINKS.into_iter().enumerate() {
                if i > 0 {
                    let (_, gap) = ui.allocate_space(vec2(0.0, 5.0));
                    let line = gap.shrink2(vec2(gap.width() * 0.075, 0.0));
                    ui.painter()
                        .hline(line.x_range(), line.center().y, Stroke::new(1.0, pal.line));
                }
                // The label takes the button's color.
                let plain = TextFormat::simple(font.clone(), egui::Color32::PLACEHOLDER);
                let mut words = LayoutJob::default();
                words.append(label(), 0.0, plain.clone());
                words.append("\n", 0.0, plain);
                let small = TextFormat::simple(FontId::proportional(11.0), pal.dim);
                words.append(note(), 0.0, small);
                let item = egui::Button::new(words).wrap_mode(TextWrapMode::Extend);
                if ui.add(item).on_hover_text(url).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    ui.close();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use ndiv_mod_manager::config::AppPaths;

    #[test]
    fn the_page_draws_both_panels_with_rows_in_a_window() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = AppPaths::in_dir(tmp.path());
        let mut app = App::new(paths, tmp.path());
        app.translation_list = vec![UserFile {
            name: "ja.po".into(),
            kind: FileKind::Translation,
            place: MusicPlace::Anywhere,
            detail: "ja".into(),
            state: FileState::InGame,
            path: tmp.path().join("game/user-dropbox/ja.po"),
        }];
        app.music_list = vec![UserFile {
            name: "Hold the Line ver2 - Sunohara Otoha.wav".into(),
            kind: FileKind::Music,
            place: MusicPlace::Menu,
            detail: "WAV · 37.9 MB".into(),
            state: FileState::Linked,
            path: tmp
                .path()
                .join("user_dropbox/Hold the Line ver2 - Sunohara Otoha.wav"),
        }];
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut actions = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                page(&mut app, ui, &mut actions);
            });
        });
        output.textures_delta.clear();
        assert!(actions.is_empty());

        // The two panels sit side by side: Translations on the left, Music on the right, and each
        // row is drawn inside its own half.
        let texts: Vec<(String, egui::Pos2, egui::Vec2)> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::epaint::Shape::Text(text) => {
                    Some((text.galley.text().to_owned(), text.pos, text.galley.size()))
                }
                _ => None,
            })
            .collect();
        let at = |needle: &str| {
            texts
                .iter()
                .find(|(text, _, _)| text == needle)
                .map(|(_, pos, size)| (*pos, *size))
                .unwrap_or_else(|| panic!("no text {needle:?} in {texts:?}"))
        };
        let (translations, _) = at("TRANSLATIONS");
        let (music, _) = at("MUSIC");
        assert!(translations.x < 640.0, "{translations:?}");
        assert!(music.x > 640.0, "{music:?}");
        assert!((translations.y - music.y).abs() < 2.0);
        // The song is under the heading of the folder it plays in.
        let (heading, _) = at("Title screen");
        let (song, _) = at("Hold the Line ver2 - Sunohara Otoha.wav");
        assert!(heading.x > 640.0 && heading.y > music.y && heading.y < song.y);

        let (translation_row, _) = at("ja.po");
        assert!(translation_row.x < 640.0 && translation_row.y > translations.y);

        // The longest sample name fits its column and stops before the format, which in turn
        // stays inside the right half of the window.
        let (name, name_size) = at("Hold the Line ver2 - Sunohara Otoha.wav");
        let (detail, detail_size) = at("WAV · 37.9 MB");
        assert!(name.x > 640.0 && name.y > music.y, "{name:?}");
        assert!(
            name.x + name_size.x <= detail.x - 4.0,
            "name ends at {}, format starts at {}",
            name.x + name_size.x,
            detail.x
        );
        assert!(detail.x + detail_size.x <= 1270.0, "{detail:?}");
    }

    #[test]
    fn a_song_is_moved_from_the_right_click_menu() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        app.music_list = vec![UserFile {
            name: "Song.wav".into(),
            kind: FileKind::Music,
            place: MusicPlace::Anywhere,
            detail: "WAV".into(),
            state: FileState::Linked,
            path: tmp.path().join("user_dropbox/Song.wav"),
        }];
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |app: &mut App, events: Vec<egui::Event>| {
            time += 0.5;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(1280.0, 800.0),
                )),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| page(app, ui, &mut actions));
            });
            output.textures_delta.clear();
            let texts: Vec<(String, egui::Pos2)> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
                    }
                    _ => None,
                })
                .collect();
            (actions, texts)
        };
        let mut click = |app: &mut App, on: &str, button| {
            frame(app, Vec::new());
            let (_, texts) = frame(app, Vec::new());
            let pos = texts
                .iter()
                .find(|(text, _)| text.starts_with(on))
                .unwrap_or_else(|| panic!("no {on:?} in {texts:?}"))
                .1;
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            frame(app, vec![egui::Event::PointerMoved(pos)]);
            let (mut actions, _) = frame(app, vec![press(true)]);
            actions.extend(frame(app, vec![press(false)]).0);
            actions
        };
        click(&mut app, "Song.wav", egui::PointerButton::Secondary);
        click(&mut app, "Play in", egui::PointerButton::Primary);
        let actions = click(&mut app, "Title screen", egui::PointerButton::Primary);
        assert!(
            matches!(&actions[..], [Action::MoveMusic(keys, MusicPlace::Menu)] if keys == &["song.wav"])
        );
    }
}
