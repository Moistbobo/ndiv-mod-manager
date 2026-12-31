//! Replacing a game texture or sound with a plain file: the dialog that picks the game's path,
//! and a mod's list and page of the files it replaces.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use eframe::egui::{
    self, Align, Align2, FontId, Layout, RichText, Sense, Stroke, TextureHandle, TextureOptions,
    vec2,
};
use ndiv_mod_manager::replacement::{self, LIST_COMMAND, Media};
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::{equipment, game, picture, text};

use super::note;
use crate::App;
use crate::ui::theme::Palette;
use crate::ui::{Action, keyed_row, paint_selected, widgets};

const THUMB: u32 = 96;
const PAGE_ROW_H: f32 = THUMB as f32 + 8.0;
const DIALOG_LIST_H: f32 = 320.0;

/// The open dialog.
pub struct Dialog {
    mod_id: String,
    filter: String,
    /// The game path to replace.
    picked: Option<String>,
}

/// Pictures decoded for the page, by mod id and path. `None` for one that can't be shown.
type Thumbs = BTreeMap<(String, String), Option<TextureHandle>>;

#[derive(Default)]
pub struct State {
    /// The paths a mod can replace; `None` when the game has not written its list.
    game_media: Option<BTreeSet<String>>,
    /// Each mod's files that replace one of those, by mod id.
    files: BTreeMap<String, Vec<String>>,
    /// The mod whose replacements page is shown.
    pub shown: Option<String>,
    pub dialog: Option<Dialog>,
    thumbs: Thumbs,
}

impl State {
    pub fn sync(&mut self, mods: &[StoreMod], game_dir: Option<&Path>) {
        self.game_media = game_dir.and_then(replacement::read_game_files);
        self.files.clear();
        self.thumbs.clear();
        if let Some(media) = &self.game_media {
            for m in mods {
                let mut found = m.list_files().unwrap_or_else(|e| {
                    log::warn!("editor: {e}");
                    Vec::new()
                });
                found.retain(|file| media.contains(file));
                found.sort();
                if !found.is_empty() {
                    self.files.insert(m.manifest.id.clone(), found);
                }
            }
        }
        if self
            .shown
            .as_ref()
            .is_some_and(|id| !self.files.contains_key(id))
        {
            self.shown = None;
        }
    }

    /// Takes over what another `State` read, as `sync` would have.
    pub fn adopt(&mut self, read: Self) {
        self.game_media = read.game_media;
        self.files = read.files;
        self.thumbs.clear();
        if self
            .shown
            .as_ref()
            .is_some_and(|id| !self.files.contains_key(id))
        {
            self.shown = None;
        }
    }

    pub fn forget_mod(&mut self, mod_id: &str) {
        self.files.remove(mod_id);
        self.thumbs.retain(|(id, _), _| id != mod_id);
        if self.shown.as_deref() == Some(mod_id) {
            self.shown = None;
        }
    }

    /// The files the mod replaces, when it replaces any.
    pub fn of(&self, mod_id: &str) -> Option<&[String]> {
        self.files.get(mod_id).map(Vec::as_slice)
    }

    /// `rel`, when the page on screen lists it for the mod.
    pub fn on_page(&self, mod_id: &str, rel: &str) -> Option<&str> {
        let shown = self.shown.as_deref().filter(|id| *id == mod_id)?;
        self.of(shown)?
            .iter()
            .find(|file| *file == rel)
            .map(String::as_str)
    }

    pub fn ask(&mut self, mod_id: String) {
        self.dialog = Some(Dialog {
            mod_id,
            filter: String::new(),
            picked: None,
        });
    }

    /// The mod id and game path the dialog has picked.
    pub fn picked(&self) -> Option<(String, String)> {
        let dialog = self.dialog.as_ref()?;
        Some((dialog.mod_id.clone(), dialog.picked.clone()?))
    }
}

/// Whether the list's filter, in lower case, finds the mod's replacements row.
pub fn matches(files: &[String], filter: &str) -> bool {
    text::replacements().to_lowercase().contains(filter)
        || files.iter().any(|f| f.to_lowercase().contains(filter))
}

/// The row under a mod that opens its replacements page.
pub fn list_row(
    app: &App,
    ui: &mut egui::Ui,
    mod_id: &str,
    count: usize,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let (rect, resp) = keyed_row(ui, 0, ("replacements", mod_id));
    if app.editor.replace.shown.as_deref() == Some(mod_id) {
        paint_selected(ui, rect);
    }
    let at = egui::pos2(rect.right() - 10.0, rect.center().y);
    let width = widgets::paint_badge(ui, at, &count.to_string(), pal.dim);
    ui.painter()
        .with_clip_rect(rect.with_max_x(at.x - width - 4.0))
        .text(
            rect.left_center() + vec2(18.0, 0.0),
            Align2::LEFT_CENTER,
            text::replacements(),
            FontId::proportional(13.0),
            pal.text,
        );
    if resp.clicked() {
        actions.push(Action::ShowReplacements(mod_id.to_owned()));
    }
}

/// The game's version, when it is too old to read a plain file.
fn old_game(app: &App) -> Option<&str> {
    app.game_version
        .as_deref()
        .filter(|v| game::is_older(v, game::REPLACEMENT_SINCE))
}

fn old_game_note(ui: &mut egui::Ui, version: Option<&str>) {
    if let Some(v) = version {
        let words = text::replacement_old_game(v, game::REPLACEMENT_SINCE);
        note(ui, &words, Palette::of(ui).warn);
    }
}

/// Escape or a click outside cancels.
pub fn dialog(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let version = old_game(app).map(str::to_owned);
    let state = &mut app.editor.replace;
    let Some(dialog) = &mut state.dialog else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("replace"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(text::replace_menu()).size(17.0).strong());
            old_game_note(ui, version.as_deref());
            dialog_body(ui, dialog, state.game_media.as_ref(), actions);
        });
    if response.should_close() {
        actions.push(Action::CancelReplace);
    }
}

fn dialog_body(
    ui: &mut egui::Ui,
    dialog: &mut Dialog,
    media: Option<&BTreeSet<String>>,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let Some(media) = media else {
        ui.label(text::replace_no_list());
        ui.label(RichText::new(LIST_COMMAND).monospace());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(text::close()).clicked() {
                actions.push(Action::CancelReplace);
            }
        });
        return;
    };
    ui.add(
        egui::TextEdit::singleline(&mut dialog.filter)
            .hint_text(text::replace_filter())
            .desired_width(f32::INFINITY),
    )
    .request_focus();
    let filter = dialog.filter.trim().to_lowercase();
    let found: Vec<&String> = media
        .iter()
        .filter(|path| path.to_lowercase().contains(&filter))
        .collect();
    if found.is_empty() {
        ui.label(RichText::new(text::nothing_matches()).color(pal.dim));
    }
    let row = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical()
        .max_height(DIALOG_LIST_H)
        .min_scrolled_height(DIALOG_LIST_H)
        .auto_shrink([false, false])
        .show_rows(ui, row, found.len(), |ui, range| {
            for path in &found[range] {
                let on = dialog.picked.as_ref() == Some(*path);
                if ui.selectable_label(on, path.as_str()).clicked() {
                    dialog.picked = Some((*path).clone());
                }
            }
        });
    let ready = dialog.picked.as_ref().is_some_and(|p| found.contains(&p));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if widgets::primary_button(ui, text::choose_file(), ready).clicked() {
            actions.push(Action::PickReplacement);
        }
        if ui
            .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
            .clicked()
        {
            actions.push(Action::CancelReplace);
        }
    });
}

/// The mod's replaced textures and sounds.
pub fn page(app: &mut App, ui: &mut egui::Ui, mod_id: &str, actions: &mut Vec<Action>) {
    let version = old_game(app).map(str::to_owned);
    let playing = app.player.playing_file(mod_id).map(str::to_owned);
    let Some(m) = app.mods.iter().find(|m| m.manifest.id == mod_id) else {
        return;
    };
    let state = &mut app.editor.replace;
    let Some(files) = state.files.get(mod_id) else {
        return;
    };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            let pal = Palette::of(ui);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(text::replacements()).size(20.0).strong());
            ui.label(RichText::new(&m.manifest.name).color(pal.dim));
            old_game_note(ui, version.as_deref());
            rows(ui, m, files, &mut state.thumbs, playing.as_deref(), actions);
        });
}

fn rows(
    ui: &mut egui::Ui,
    m: &StoreMod,
    files: &[String],
    thumbs: &mut Thumbs,
    playing: Option<&str>,
    actions: &mut Vec<Action>,
) {
    egui::ScrollArea::vertical().auto_shrink(false).show_rows(
        ui,
        PAGE_ROW_H,
        files.len(),
        |ui, range| {
            for rel in &files[range] {
                let size = vec2(ui.available_width(), PAGE_ROW_H);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_size(size);
                    let slot = vec2(THUMB as f32, THUMB as f32);
                    match replacement::media(rel) {
                        Some(Media::Sound) => {
                            sound_button(ui, slot, m, rel, playing == Some(rel), actions)
                        }
                        _ => thumbnail(ui, slot, m, rel, thumbs),
                    }
                    ui.add(egui::Label::new(RichText::new(rel).monospace()).truncate());
                });
            }
        },
    );
}

fn sound_button(
    ui: &mut egui::Ui,
    slot: egui::Vec2,
    m: &StoreMod,
    rel: &str,
    on: bool,
    actions: &mut Vec<Action>,
) {
    let label = if on { text::stop() } else { text::play() };
    ui.allocate_ui_with_layout(slot, Layout::top_down(Align::Center), |ui| {
        ui.set_min_size(slot);
        ui.add_space((slot.y - ui.spacing().interact_size.y) / 2.0);
        if ui.button(label).clicked() {
            actions.push(if on {
                Action::StopSound
            } else {
                Action::PlayReplacement(m.manifest.id.clone(), rel.to_owned())
            });
        }
    });
}

fn thumbnail(ui: &mut egui::Ui, slot: egui::Vec2, m: &StoreMod, rel: &str, thumbs: &mut Thumbs) {
    let pal = Palette::of(ui);
    let texture = thumbs
        .entry((m.manifest.id.clone(), rel.to_owned()))
        .or_insert_with(|| {
            let image = decode_thumbnail(m, rel)?;
            let name = format!("replacement {} {rel}", m.manifest.id);
            Some(ui.ctx().load_texture(name, image, TextureOptions::LINEAR))
        });
    let (rect, _) = ui.allocate_exact_size(slot, Sense::hover());
    ui.painter().rect_filled(rect, 4.0, pal.stripe);
    match texture {
        Some(texture) => {
            let size = texture.resolution_vec2();
            let size = size * (slot.x / size.x.max(size.y)).min(1.0);
            egui::Image::new((texture.id(), size))
                .paint_at(ui, egui::Rect::from_center_size(rect.center(), size));
        }
        None => {
            let galley = ui.painter().layout(
                text::damaged_picture().to_owned(),
                FontId::proportional(11.0),
                pal.danger,
                slot.x - 8.0,
            );
            ui.painter()
                .galley(rect.center() - galley.size() / 2.0, galley, pal.danger);
        }
    }
}

/// The game takes any of its picture formats under any of the endings, so the contents decide.
fn decode_thumbnail(m: &StoreMod, rel: &str) -> Option<egui::ColorImage> {
    let bytes = equipment::read_media(m, rel).ok()?;
    let format = image::guess_format(&bytes).ok()?;
    let image = picture::decode_within(
        &bytes,
        format,
        replacement::MAX_PICTURE_SIDE,
        replacement::MAX_PICTURE_ALLOC,
    )
    .ok()?
    .thumbnail(THUMB, THUMB)
    .to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use ndiv_mod_manager::store::Store;

    use super::*;

    /// Draws one frame and returns where each piece of text is.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        draw: &mut dyn FnMut(&mut egui::Ui),
    ) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, draw);
        out.textures_delta.clear();
        let update = out.platform_output.accesskit_update.unwrap();
        update
            .nodes
            .iter()
            .filter_map(|(_, node)| {
                let words = node.label().or_else(|| node.value())?;
                let at = node.bounds()?;
                let middle = egui::pos2((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
                Some((words.to_owned(), middle))
            })
            .collect()
    }

    fn click(ctx: &egui::Context, words: &str, draw: &mut dyn FnMut(&mut egui::Ui)) {
        frame(ctx, vec![], draw);
        let found = frame(ctx, vec![], draw);
        let (_, pos) = found.iter().find(|(w, _)| w == words).expect(words);
        let button = |pressed| egui::Event::PointerButton {
            pos: *pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            ctx,
            vec![egui::Event::PointerMoved(*pos), button(true)],
            draw,
        );
        frame(ctx, vec![button(false)], draw);
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx
    }

    #[test]
    fn a_path_is_filtered_for_and_picked_before_a_file_is_chosen() {
        let ctx = context();
        let media = BTreeSet::from(["assets/a.png".to_owned(), "audio/b.wav".to_owned()]);
        let mut state = State::default();
        state.ask("m".into());
        let mut actions = Vec::new();
        let mut draw = |ui: &mut egui::Ui| {
            dialog_body(
                ui,
                state.dialog.as_mut().unwrap(),
                Some(&media),
                &mut actions,
            )
        };
        click(&ctx, text::choose_file(), &mut draw);
        frame(&ctx, vec![egui::Event::Text("wav".into())], &mut draw);
        let shown = frame(&ctx, vec![], &mut draw);
        assert!(!shown.iter().any(|(w, _)| w == "assets/a.png"));
        click(&ctx, "audio/b.wav", &mut draw);
        click(&ctx, text::choose_file(), &mut draw);
        assert!(matches!(actions.as_slice(), [Action::PickReplacement]));
        assert_eq!(
            state.picked(),
            Some(("m".to_owned(), "audio/b.wav".to_owned()))
        );
    }

    #[test]
    fn without_the_games_list_the_dialog_says_how_to_get_it() {
        let ctx = context();
        let mut state = State::default();
        state.ask("m".into());
        let mut actions = Vec::new();
        let mut draw =
            |ui: &mut egui::Ui| dialog_body(ui, state.dialog.as_mut().unwrap(), None, &mut actions);
        frame(&ctx, vec![], &mut draw);
        let shown = frame(&ctx, vec![], &mut draw);
        for words in [text::replace_no_list(), LIST_COMMAND] {
            assert!(shown.iter().any(|(w, _)| w == words), "{words}");
        }
        assert!(!shown.iter().any(|(w, _)| w == text::choose_file()));
        click(&ctx, text::close(), &mut draw);
        assert!(matches!(actions.as_slice(), [Action::CancelReplace]));
    }

    #[test]
    fn the_page_lists_a_mods_replacements_and_plays_its_sounds() {
        let tmp = tempfile::tempdir().unwrap();
        let mods_dir = tmp.path().join("mods");
        let game_dir = tmp.path().join("game");
        for (path, bytes) in [
            (
                mods_dir.join("m/mod.json"),
                r#"{"id":"m","name":"m","version":"1"}"#,
            ),
            (mods_dir.join("m/audio/b.wav"), "sound"),
            (mods_dir.join("m/audio/new.wav"), "not a game path"),
            (game_dir.join("mods/game_files.txt"), "res://audio/b.wav\n"),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let mods = Store::new(mods_dir).scan().unwrap().mods;
        let mut state = State::default();
        state.sync(&mods, Some(&game_dir));
        let files = state.of("m").unwrap().to_vec();
        assert_eq!(files, ["audio/b.wav"]);

        let ctx = context();
        let mut actions = Vec::new();
        let mut thumbs = Thumbs::new();
        let mut draw =
            |ui: &mut egui::Ui| rows(ui, &mods[0], &files, &mut thumbs, None, &mut actions);
        click(&ctx, text::play(), &mut draw);
        assert!(matches!(
            actions.as_slice(),
            [Action::PlayReplacement(id, rel)] if id == "m" && rel == "audio/b.wav"
        ));
    }
}
