//! The Mod Editor page: the guns and shields of the installed mods, and a form for the one
//! selected.

use std::collections::BTreeMap;
use std::path::Path;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::equipment::{
    self, BUILT_IN_SOUNDS, Backup, Backups, Document, Group, ItemRef, Kind, MAX_NAME, MAX_PLATES,
    MODES, SCOPE_LEVELS, SCOPE_RANGE, STATS, StatSpec,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::store::StoreMod;

use super::theme::Palette;
use super::widgets::{self, caps_label, paint_badge, section_header};
use super::{Action, keyed_row, paint_selected};
use crate::App;

/// An item file that has been read, with the changes not yet saved.
pub struct Open {
    /// The file as it was read; a save is refused if it no longer matches.
    pub bytes: Vec<u8>,
    disk: Document,
    pub doc: Document,
    pub backup: Backup,
    /// Sound files picked and not yet saved, by their path in the mod.
    pub sounds: BTreeMap<String, Vec<u8>>,
}

impl Open {
    pub fn dirty(&self) -> bool {
        self.doc != self.disk
    }
}

/// What the page remembers between frames.
#[derive(Default)]
pub struct EditorPane {
    items: Vec<ItemRef>,
    /// Each item's name as its file has it.
    names: BTreeMap<ItemRef, String>,
    /// Items that have been looked at, or why they can't be read. Unsaved changes live here.
    open: BTreeMap<ItemRef, Result<Open, String>>,
    pub selected: Option<ItemRef>,
    filter: String,
    /// Authors typed and not yet saved, by mod id. The author is the whole mod's, not one item's.
    authors: BTreeMap<String, String>,
    /// Scroll the list to the selected item, for a jump from another page.
    reveal: bool,
}

impl EditorPane {
    pub fn get(&self, item: &ItemRef) -> Option<&Open> {
        self.open.get(item)?.as_ref().ok()
    }

    pub fn get_mut(&mut self, item: &ItemRef) -> Option<&mut Open> {
        self.open.get_mut(item)?.as_mut().ok()
    }

    pub fn has_unsaved(&self) -> bool {
        !self.authors.is_empty() || self.open.values().flatten().any(Open::dirty)
    }

    pub fn author_draft(&self, mod_id: &str) -> Option<&str> {
        self.authors.get(mod_id).map(String::as_str)
    }

    pub fn discard_author(&mut self, mod_id: &str) {
        self.authors.remove(mod_id);
    }

    /// Whether the mod has anything for this page to show.
    pub fn has_items(&self, mod_id: &str) -> bool {
        self.items.iter().any(|i| i.mod_id == mod_id)
    }

    /// Selects one of the mod's items, keeping the selected one if it is the mod's, and brings it
    /// into view.
    pub fn show_mod(&mut self, mod_id: &str, mods: &[StoreMod], backups: &Backups) {
        let current = self.selected.as_ref().filter(|s| s.mod_id == mod_id);
        let item = current
            .or_else(|| self.items.iter().find(|i| i.mod_id == mod_id))
            .cloned();
        if let Some(item) = item {
            self.filter.clear();
            self.reveal = true;
            self.select(item, mods, backups);
        }
    }

    fn is_unsaved(&self, item: &ItemRef) -> bool {
        self.get(item).is_some_and(Open::dirty)
    }

    /// Forgets what was read and typed for `item`; the next `sync` reads it again.
    pub fn forget(&mut self, item: &ItemRef) {
        self.open.remove(item);
    }

    /// Drops everything remembered about a deleted mod.
    pub fn forget_mod(&mut self, id: &str) {
        self.open.retain(|item, _| item.mod_id != id);
        self.authors.remove(id);
        if self.selected.as_ref().is_some_and(|s| s.mod_id == id) {
            self.selected = None;
        }
    }

    /// Reads the mods again. Unsaved changes are kept, even while their mod is being rebuilt.
    pub fn sync(&mut self, mods: &[StoreMod], backups: &Backups) {
        self.items = mods
            .iter()
            .flat_map(|m| {
                equipment::items(m).unwrap_or_else(|e| {
                    log::warn!("editor: {e}");
                    Vec::new()
                })
            })
            .collect();
        self.names = self
            .items
            .iter()
            .filter_map(|item| {
                let m = mods.iter().find(|m| m.manifest.id == item.mod_id)?;
                let doc = Document::parse(&equipment::read(m, &item.rel).ok()?).ok()?;
                Some((item.clone(), doc.text("name").to_owned()))
            })
            .collect();
        self.authors.retain(|id, author| {
            !mods
                .iter()
                .any(|m| m.manifest.id == *id && m.manifest.author == *author)
        });
        self.open
            .retain(|item, open| match (open, self.items.contains(item)) {
                (Ok(open), _) if open.dirty() => true,
                (_, listed) => listed,
            });
        if let Some(selected) = &self.selected
            && !self.items.contains(selected)
            && !self.open.contains_key(selected)
        {
            self.selected = None;
        }
        let wanted: Vec<ItemRef> = self
            .open
            .keys()
            .chain(self.selected.as_ref())
            .cloned()
            .collect();
        for item in wanted {
            self.load(&item, mods, backups);
        }
    }

    pub fn select(&mut self, item: ItemRef, mods: &[StoreMod], backups: &Backups) {
        self.load(&item, mods, backups);
        self.selected = Some(item);
    }

    fn load(&mut self, item: &ItemRef, mods: &[StoreMod], backups: &Backups) {
        let Some(m) = mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return;
        };
        let bytes = match equipment::read(m, &item.rel) {
            Ok(bytes) => bytes,
            Err(e) => {
                if !self.is_unsaved(item) {
                    self.open.insert(item.clone(), Err(e.to_string()));
                }
                return;
            }
        };
        let backup = backups.state(item, &bytes);
        if let Some(Ok(open)) = self.open.get_mut(item)
            && (open.dirty() || open.bytes == bytes)
        {
            open.backup = backup;
            return;
        }
        let read = Document::parse(&bytes).map(|doc| Open {
            disk: doc.clone(),
            doc,
            bytes,
            backup,
            sounds: BTreeMap::new(),
        });
        self.open.insert(item.clone(), read);
    }
}

const ROW_LABEL_W: f32 = 120.0;
const VALUE_W: f32 = 76.0;
const NOTE_W: f32 = 108.0;
const SOUND_NAME_CHARS: usize = 11;
/// A gun's cards go side by side from this width; under it, each column would crush its sliders.
const TWO_COLUMNS_FROM: f32 = 900.0;
/// Wider than this, the sliders only get harder to use.
const PAGE_MAX_W: f32 = 1400.0;
/// The shield's one short card.
const SHIELD_MAX_W: f32 = 760.0;

fn item_name<'a>(app: &'a App, item: &'a ItemRef) -> &'a str {
    let name = match app.editor.get(item) {
        Some(open) => open.doc.text("name"),
        None => app.editor.names.get(item).map_or("", String::as_str),
    };
    if name.is_empty() { item.id() } else { name }
}

/// The left panel: every mod that has items, and its items.
pub fn list(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 0.0;
    let r = ui.max_rect();
    ui.painter()
        .vline(r.right() - 0.5, r.y_range(), Stroke::new(1.0, pal.line));
    egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.editor.filter)
                    .hint_text("Filter by mod or weapon…")
                    .desired_width(f32::INFINITY),
            );
        });

    let reveal = std::mem::take(&mut app.editor.reveal);
    let filter = app.editor.filter.trim().to_lowercase();
    let mut mods: Vec<&StoreMod> = app.mods.iter().collect();
    mods.sort_by_key(|m| m.manifest.name.to_lowercase());
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut any = false;
            for m in mods {
                let mod_matches = m.manifest.name.to_lowercase().contains(&filter)
                    || m.manifest.id.contains(&filter);
                let items: Vec<&ItemRef> = app
                    .editor
                    .items
                    .iter()
                    .filter(|i| i.mod_id == m.manifest.id)
                    .filter(|i| mod_matches || item_name(app, i).to_lowercase().contains(&filter))
                    .collect();
                if items.is_empty() {
                    continue;
                }
                any = true;
                section_header(ui, &m.manifest.name.to_uppercase(), &m.manifest.version);
                for (n, item) in items.into_iter().enumerate() {
                    let (rect, resp) = keyed_row(ui, n, item);
                    if app.editor.selected.as_ref() == Some(item) {
                        paint_selected(ui, rect);
                        if reveal {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                    }
                    ui.painter()
                        .with_clip_rect(rect.with_max_x(rect.right() - 74.0))
                        .text(
                            rect.left_center() + vec2(18.0, 0.0),
                            Align2::LEFT_CENTER,
                            item_name(app, item),
                            FontId::proportional(13.0),
                            pal.text,
                        );
                    let at = rect.right_center() - vec2(10.0, 0.0);
                    if app.editor.is_unsaved(item)
                        || app.editor.author_draft(&item.mod_id).is_some()
                    {
                        paint_badge(ui, at, "UNSAVED", pal.warn);
                    } else {
                        let kind = match item.kind {
                            Kind::Gun => "GUN",
                            Kind::Shield => "SHIELD",
                        };
                        paint_badge(ui, at, kind, pal.dim);
                    }
                    if resp.clicked() {
                        actions.push(Action::SelectItem(item.clone()));
                    }
                }
            }
            if !any {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    let text = if app.editor.items.is_empty() {
                        "No installed mod has a gun or a shield."
                    } else {
                        "Nothing matches the filter."
                    };
                    ui.label(RichText::new(text).color(pal.dim));
                });
            }
        });
}

/// The centre: the form for the selected item, over its Save bar.
pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let Some(item) = app.editor.selected.clone() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Pick a gun or a shield on the left.").color(pal.dim));
        });
        return;
    };
    let found = app.mods.iter().find(|m| m.manifest.id == item.mod_id);
    let mod_name = found.map_or(item.mod_id.clone(), |m| m.manifest.name.clone());
    let saved_author = found.map(|m| m.manifest.author.clone());
    let mut author = match app.editor.author_draft(&item.mod_id) {
        Some(draft) => draft.to_owned(),
        None => saved_author.clone().unwrap_or_default(),
    };
    let author_dirty = app.editor.author_draft(&item.mod_id).is_some();
    let old_game = app
        .game_version
        .clone()
        .filter(|v| game::is_older(v, game::GUN_SETTINGS_SINCE));
    let rpm = app.config.rpm;
    let open = match app.editor.open.get_mut(&item) {
        Some(Ok(open)) => open,
        Some(Err(why)) => {
            let why = why.clone();
            ui.add_space(12.0);
            ui.label(RichText::new(format!("{}: {why}", item.rel)).color(pal.danger));
            return;
        }
        None => return,
    };

    bar(ui, open, author_dirty, actions);
    egui::ScrollArea::vertical()
        .id_salt(&item)
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    let room = match item.kind {
                        Kind::Gun => PAGE_MAX_W,
                        Kind::Shield => SHIELD_MAX_W,
                    };
                    ui.set_max_width(ui.available_width().min(room));
                    ui.spacing_mut().item_spacing.y = 8.0;
                    header(ui, open, &item, &mod_name);
                    // Without the mod there is no mod.json to put it in.
                    if let Some(saved) = &saved_author
                        && author_field(ui, &mut author)
                    {
                        if author == *saved {
                            app.editor.authors.remove(&item.mod_id);
                        } else {
                            app.editor
                                .authors
                                .insert(item.mod_id.clone(), author.clone());
                        }
                    }
                    if open.backup == Backup::Overwritten {
                        note(
                            ui,
                            "The mod was rebuilt or updated after your last save, so your changes \
                             are gone. Saving again keeps the new file as the original.",
                            pal.warn,
                        );
                    }
                    match item.kind {
                        Kind::Gun => {
                            if let Some(v) = &old_game {
                                let text = format!(
                                    "The game is {v}. Pellets, round speed, reload, sounds, scope \
                                     and the handling numbers need {} or newer.",
                                    game::GUN_SETTINGS_SINCE
                                );
                                note(ui, &text, pal.warn);
                            }
                            summary(ui, &open.doc);
                            hands(ui, &mut open.doc);
                            gun_cards(ui, open, rpm, actions);
                        }
                        Kind::Shield => card(ui, "SHIELD", |ui| shield(ui, &mut open.doc)),
                    }
                    ui.label(
                        RichText::new(
                            "In multiplayer everyone needs the same files, so share your edited \
                             mod with the people you play with.",
                        )
                        .color(pal.faint)
                        .size(12.0),
                    );
                });
        });
}

fn gun_cards(ui: &mut egui::Ui, open: &mut Open, rpm: bool, actions: &mut Vec<Action>) {
    if ui.available_width() < TWO_COLUMNS_FROM {
        firing_cards(ui, &mut open.doc, rpm, actions);
        feel_cards(ui, open, actions);
        return;
    }
    ui.columns(2, |columns| {
        firing_cards(&mut columns[0], &mut open.doc, rpm, actions);
        feel_cards(&mut columns[1], open, actions);
    });
}

/// What the gun fires: the left column, or the top of the only one.
fn firing_cards(ui: &mut egui::Ui, doc: &mut Document, rpm: bool, actions: &mut Vec<Action>) {
    card(ui, "FIREPOWER", |ui| {
        for spec in STATS.iter().filter(|s| s.group == Group::Firepower) {
            if spec.key == "rate" {
                // The file and the game count rounds a second; this only changes the form.
                let unit = if rpm { RPM } else { PER_SECOND };
                stat_row(ui, doc, spec, unit);
                unit_switch(ui, rpm, actions);
            } else {
                stat_row(ui, doc, spec, PLAIN);
            }
        }
    });
    card(ui, "AMMO", |ui| stat_rows(ui, doc, Group::Ammo));
}

/// How it handles and sounds.
fn feel_cards(ui: &mut egui::Ui, open: &mut Open, actions: &mut Vec<Action>) {
    let doc = &mut open.doc;
    card(ui, "HANDLING", |ui| stat_rows(ui, doc, Group::Handling));
    card(ui, "FIRE CONTROL", |ui| fire_control(ui, doc));
    card(ui, "SOUNDS", |ui| sounds(ui, open, actions));
}

fn bar(ui: &mut egui::Ui, open: &Open, author_dirty: bool, actions: &mut Vec<Action>) {
    let dirty = open.dirty() || author_dirty;
    let pal = Palette::of(ui);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(16, 8))
        .stroke(Stroke::new(1.0, pal.line));
    egui::Panel::bottom("editor_bar")
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, "Save", dirty)
                    .on_hover_text("Write the changes into the mod")
                    .clicked()
                {
                    actions.push(Action::SaveItem);
                }
                if ui
                    .add_enabled(dirty, egui::Button::new("Discard changes"))
                    .clicked()
                {
                    actions.push(Action::DiscardItem);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let edited = matches!(open.backup, Backup::Edited { .. });
                    if ui
                        .add_enabled(edited, egui::Button::new("Restore original"))
                        .on_hover_text("Put the file back as it was before your first save")
                        .clicked()
                    {
                        actions.push(Action::RestoreItem);
                    }
                    if edited {
                        ui.label(RichText::new("edited by you").color(pal.dim));
                    }
                });
            });
        });
}

fn note(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.12))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.6)))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
        });
}

fn card(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui)) {
    let pal = Palette::of(ui);
    egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            // Text boxes and slider rails sit on a panel, so they need other fills.
            let fill = ui.visuals().panel_fill;
            ui.visuals_mut().text_edit_bg_color = Some(fill);
            ui.visuals_mut().widgets.inactive.bg_fill = pal.line;
            caps_label(ui, title);
            contents(ui);
        });
}

fn header(ui: &mut egui::Ui, open: &mut Open, item: &ItemRef, mod_name: &str) {
    let pal = Palette::of(ui);
    let mut name = open.doc.text("name").to_owned();
    let edit = egui::TextEdit::singleline(&mut name)
        .hint_text("Name shown in the hangar")
        .char_limit(MAX_NAME)
        .font(FontId::proportional(20.0))
        .desired_width(f32::INFINITY);
    if ui.add(edit).changed() {
        open.doc.set_text("name", &name);
    }
    let mut about = open.doc.text("about").to_owned();
    let edit = egui::TextEdit::singleline(&mut about)
        .hint_text("One line for the hangar")
        .desired_width(f32::INFINITY);
    if ui.add(edit).changed() {
        open.doc.set_text("about", &about);
    }
    ui.label(
        RichText::new(format!("{mod_name}  ·  {}", item.rel))
            .monospace()
            .size(11.5)
            .color(pal.dim),
    );
}

/// Returns whether the author was typed in.
fn author_field(ui: &mut egui::Ui, author: &mut String) -> bool {
    ui.horizontal(|ui| {
        ui.label("Author");
        let edit = egui::TextEdit::singleline(author)
            .hint_text("Who made the mod")
            .desired_width(260.0);
        ui.add(edit)
            .on_hover_text("For the whole mod. Saved into its mod.json.")
            .changed()
    })
    .inner
}

/// What the numbers add up to, with the game's limits applied.
fn summary(ui: &mut egui::Ui, doc: &Document) {
    let pal = Palette::of(ui);
    let shot = doc.effective("dmg") * doc.effective("pellets");
    let rate = doc.effective("rate");
    let seconds = doc.effective("mag") / rate;
    ui.columns(4, |columns| {
        for (ui, (label, value)) in columns.iter_mut().zip([
            ("ROUNDS A MINUTE", trimmed(rate * 60.0, 0)),
            ("DAMAGE PER SHOT", format!("{shot:.1}")),
            ("DAMAGE PER SECOND", format!("{:.0}", shot * rate)),
            ("MAGAZINE LASTS", format!("{seconds:.1} s")),
        ]) {
            card(ui, label, |ui| {
                ui.label(RichText::new(value).monospace().size(20.0).color(pal.text));
            });
        }
    });
}

fn row_label(ui: &mut egui::Ui, text: &str, help: &str) {
    let pal = Palette::of(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ROW_LABEL_W, 20.0), egui::Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.0),
        pal.text,
    );
    resp.on_hover_text(help);
}

/// The end of a row: a Reset button when the file sets the value, else "default".
/// Returns whether Reset was clicked.
fn reset_or_default(ui: &mut egui::Ui, set: bool) -> bool {
    let pal = Palette::of(ui);
    if set {
        return ui
            .small_button("Reset")
            .on_hover_text("Leave this to the game")
            .clicked();
    }
    ui.label(RichText::new("default").color(pal.faint).size(12.0));
    false
}

fn stat_rows(ui: &mut egui::Ui, doc: &mut Document, group: Group) {
    for spec in STATS.iter().filter(|s| s.group == group) {
        stat_row(ui, doc, spec, PLAIN);
    }
}

/// How a row shows a number that the file holds in another unit.
#[derive(Clone, Copy)]
struct Unit {
    /// What one of the file's units is in the shown one.
    scale: f64,
    /// Decimal places the slider stops at, if not the stat's own.
    step: Option<u8>,
    /// Written after the number in its box.
    suffix: &'static str,
}

const PLAIN: Unit = Unit {
    scale: 1.0,
    step: None,
    suffix: "",
};
const PER_SECOND: Unit = Unit {
    scale: 1.0,
    step: Some(1),
    suffix: " /s",
};
const RPM: Unit = Unit {
    scale: 60.0,
    step: Some(0),
    suffix: " RPM",
};

fn stat_row(ui: &mut egui::Ui, doc: &mut Document, spec: &StatSpec, unit: Unit) {
    let pal = Palette::of(ui);
    let set = doc.stat(spec.key);
    let default = spec.default_for(doc.two_hand()) * unit.scale;
    let (min, max) = (spec.min * unit.scale, spec.max * unit.scale);
    let mut value = set.map_or(default, |v| v * unit.scale);
    let range = min..=max;
    // In rounds a minute a whole number is exact enough; otherwise the box shows all it holds.
    let decimals = if unit.scale == 1.0 {
        usize::from(spec.decimals)
    } else {
        0
    };
    let help = format!(
        "{}\n{min} to {max}. The game's own: {default}.",
        if unit.scale == 1.0 {
            spec.help
        } else {
            "Rounds a minute."
        }
    );
    ui.horizontal(|ui| {
        row_label(ui, spec.label, &help);
        ui.spacing_mut().slider_width = (ui.available_width() - VALUE_W - NOTE_W - 24.0).max(80.0);
        let slider = egui::Slider::new(&mut value, range.clone())
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(unit.step.map_or(decimals, usize::from));
        let slid = ui.add(slider).changed();
        let drag = egui::DragValue::new(&mut value)
            .range(range.clone())
            .clamp_existing_to_range(false)
            .max_decimals(decimals)
            .speed((max - min) / 400.0)
            .suffix(unit.suffix);
        let typed = ui
            .add_sized(vec2(VALUE_W, 20.0), drag)
            .on_hover_text(&help)
            .changed();
        if slid || typed {
            doc.set_stat(spec, Some(value / unit.scale));
        }
        // Said in the row, so that nothing moves when it appears.
        let asked = doc
            .stat(spec.key)
            .unwrap_or(spec.default_for(doc.two_hand()));
        let used = doc.effective(spec.key);
        if used != asked {
            let places = match (spec.key, unit.scale == 1.0) {
                ("rate", true) => 1,
                (_, true) => usize::from(spec.decimals),
                (_, false) => 0,
            };
            ui.label(
                RichText::new(format!("uses {}", trimmed(used * unit.scale, places)))
                    .color(pal.warn)
                    .size(12.0),
            )
            .on_hover_text(limit_reason(spec, unit));
        }
        if reset_or_default(ui, set.is_some()) {
            doc.set_stat(spec, None);
        }
    });
}

/// Why the game will use another number than the file's.
fn limit_reason(spec: &StatSpec, unit: Unit) -> &'static str {
    match (spec.key, unit.scale == 1.0) {
        ("rate", true) => {
            "The game's limit: the range is 0.5 to 40, and pellets times rate can't pass 40."
        }
        ("rate", false) => {
            "The game's limit: the range is 30 to 2400, and pellets times rate can't pass 2400."
        }
        _ => "Outside the allowed range",
    }
}

/// Under the fire rate: which unit its slider and box take.
fn unit_switch(ui: &mut egui::Ui, rpm: bool, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let help = "The unit you type the fire rate in. The file always holds rounds a second.";
    ui.horizontal(|ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(ROW_LABEL_W, 20.0), egui::Sense::hover());
        ui.painter().text(
            rect.left_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            "Input unit",
            FontId::proportional(12.0),
            pal.dim,
        );
        resp.on_hover_text(help);
        if let Some(choice) = either_or(ui, rpm, ["per second", "RPM"]) {
            actions.push(Action::SetRpm(choice));
        }
    });
}

/// Two choices inside one outline, so they read as a single either-or control. Returns the
/// newly picked one, where `true` is the second.
fn either_or(ui: &mut egui::Ui, second: bool, labels: [&str; 2]) -> Option<bool> {
    let pal = Palette::of(ui);
    let mut picked = None;
    egui::Frame::new()
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(4)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (label, choice) in labels.into_iter().zip([false, true]) {
                let text = RichText::new(label).size(12.0);
                if ui.selectable_label(second == choice, text).clicked() && second != choice {
                    picked = Some(choice);
                }
            }
        });
    picked
}

/// Above the cards, since it changes what every number left alone defaults to.
fn hands(ui: &mut egui::Ui, doc: &mut Document) {
    let pal = Palette::of(ui);
    ui.horizontal_wrapped(|ui| {
        ui.label("Held with");
        if let Some(two) = either_or(ui, doc.two_hand(), ["One hand", "Two hands"]) {
            doc.set_two_hand(two);
        }
        let note = if doc.two_hand() {
            "Scope on the right mouse button. Numbers you haven't set take the two-handed defaults."
        } else {
            "Numbers you haven't set take the one-handed defaults."
        };
        ui.label(RichText::new(note).color(pal.faint).size(12.0));
    });
    if doc.two_hand() && !doc.places_second_hand() {
        let text = "This mod doesn't say where the left hand and the shoulder butt go. Check how it \
                    looks in the game.";
        ui.label(RichText::new(text).color(pal.warn).size(12.0));
    }
}

/// `value` to at most `decimals` places, without trailing zeros.
fn trimmed(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn fire_control(ui: &mut egui::Ui, doc: &mut Document) {
    ui.horizontal(|ui| {
        row_label(
            ui,
            "Fire selector",
            "The positions the gun's fire selector has.",
        );
        let set = doc.modes();
        let mut on: Vec<String> = set.clone().unwrap_or_else(|| {
            doc.default_modes()
                .iter()
                .map(|m| (*m).to_owned())
                .collect()
        });
        for mode in MODES {
            let had = on.iter().any(|m| m == mode);
            if ui.selectable_label(had, mode).clicked() {
                if !had {
                    on.push(mode.to_owned());
                } else if on.len() > 1 {
                    on.retain(|m| m != mode);
                }
                on.sort_by_key(|m| MODES.iter().position(|k| *k == m.as_str()));
                doc.set_modes(Some(on.clone()));
            }
        }
        if reset_or_default(ui, set.is_some()) {
            doc.set_modes(None);
        }
    });
    if !doc.two_hand() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        row_label(
            ui,
            "Scope zoom",
            "1 to 4 zoom levels, 2 to 30. Z steps through them.",
        );
        let set = doc.scope();
        let mut levels = set.clone().unwrap_or_default();
        let mut changed = false;
        let mut remove = None;
        for (i, level) in levels.iter_mut().enumerate() {
            let drag = egui::DragValue::new(level)
                .range(SCOPE_RANGE)
                .clamp_existing_to_range(false)
                .max_decimals(1)
                .speed(0.1)
                .suffix("×");
            changed |= ui.add(drag).changed();
            if ui.small_button("✕").on_hover_text("Remove").clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            levels.remove(i);
            changed = true;
        }
        if levels.len() < SCOPE_LEVELS && ui.button("Add level").clicked() {
            let next = levels.last().map_or(5.0, |l| l * 2.0);
            levels.push(next.min(*SCOPE_RANGE.end()));
            changed = true;
        }
        if changed {
            doc.set_scope((!levels.is_empty()).then_some(levels));
        }
        if reset_or_default(ui, set.is_some()) {
            doc.set_scope(None);
        }
    });
}

fn sounds(ui: &mut egui::Ui, open: &mut Open, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    for (key, label, help) in [
        ("fire", "Fire", "Heard once a shot."),
        ("reload", "Reload", "Heard as the magazine change starts."),
    ] {
        let sound = open.doc.sound(key).map(str::to_owned);
        let unsaved = sound
            .as_deref()
            .and_then(|s| s.strip_prefix("res://"))
            .is_some_and(|rel| open.sounds.contains_key(rel));
        ui.horizontal_wrapped(|ui| {
            row_label(ui, label, help);
            let shown = match sound.as_deref() {
                None => "Game's own",
                Some(s) => Path::new(s)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(s),
            };
            // A long file name would push the buttons off the row; the hover has all of it.
            let short = match shown.char_indices().nth(SOUND_NAME_CHARS) {
                Some((end, _)) => format!("{}…", &shown[..end]),
                None => shown.to_owned(),
            };
            let menu = ui.menu_button(format!("{short}  ▾"), |ui| {
                if ui.button("Game's own").clicked() {
                    open.doc.set_sound(key, "");
                    ui.close();
                }
                ui.separator();
                for name in BUILT_IN_SOUNDS {
                    if ui.button(name).clicked() {
                        open.doc.set_sound(key, name);
                        ui.close();
                    }
                }
            });
            if let Some(full) = &sound {
                let when = if unsaved {
                    "\nCopied into the mod when you save."
                } else {
                    ""
                };
                menu.response.on_hover_text(format!("{full}{when}"));
            }
            if ui
                .button("Choose file…")
                .on_hover_text("An .ogg, .wav or .mp3 of your own, up to 4 MB")
                .clicked()
            {
                actions.push(Action::PickSound(key));
            }
            if reset_or_default(ui, sound.is_some()) {
                open.doc.set_sound(key, "");
            }
        });
    }
    ui.label(
        RichText::new(
            "The menu has the game's sounds that the modding kit names. A file you choose is \
             checked, then copied into the mod when you save.",
        )
        .color(pal.faint)
        .size(12.0),
    );
}

fn shield(ui: &mut egui::Ui, doc: &mut Document) {
    let style = doc.text("style").to_owned();
    ui.horizontal(|ui| {
        row_label(
            ui,
            "Style",
            "plates: reactive plates fire when a block would break.\nedged: the bash cuts.",
        );
        for choice in ["plates", "edged"] {
            if ui.selectable_label(style == choice, choice).clicked() {
                doc.set_text("style", choice);
            }
        }
    });
    ui.add_enabled_ui(style != "edged", |ui| {
        ui.horizontal(|ui| {
            row_label(ui, "Plates", "Charges, 0 to 20. Only for the plates style.");
            let mut plates = doc.integer("plates").unwrap_or(0);
            let drag = egui::DragValue::new(&mut plates)
                .range(0..=MAX_PLATES)
                .clamp_existing_to_range(false)
                .speed(0.1);
            if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
                doc.set_integer("plates", plates);
            }
        });
    });
    ui.horizontal(|ui| {
        row_label(
            ui,
            "Block lift",
            "Metres the block pose lifts the shield. The Jian's is 1.4.",
        );
        let mut lift = doc.float("block_lift").unwrap_or(0.0);
        let drag = egui::DragValue::new(&mut lift)
            .max_decimals(2)
            .speed(0.02)
            .suffix(" m");
        if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
            doc.set_float("block_lift", lift);
        }
    });
}
