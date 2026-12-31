//! The Mod Editor page: the files of the installed mods that it lists, and a page for the one
//! selected. Whole gun, shield, rack and machine files have a form there.

mod beta;
mod fcs;
mod hangar;
mod lock;
mod machine;
mod needs;
mod pilot_classes;
mod pylon;
mod rack;
mod research;
mod strain;
#[cfg(test)]
mod test_page;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{self, Align, Align2, FontId, Layout, RichText, Stroke, vec2};
use glam::Vec3;
use ndiv_mod_manager::body::{BodyFiles, F4_FILE};
use ndiv_mod_manager::equipment::{
    self, BETA_FILE, Backup, Backups, BetaRanges, CALIBRE_CHARS, Document, FCS_FILE, Group,
    HOLD_POINTS, ItemRef, Kind, Lockable, Locks, MODES, PILOT_RANKS_FILE, POINT_DECIMALS,
    PendingFiles, SERVO_STRAIN_FILE, STATS, STYLES, StatSpec, StrainKit, Tree,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::item_name;
use ndiv_mod_manager::manifest::{ManifestEdit, ModManifest};
use ndiv_mod_manager::model::Model;
use ndiv_mod_manager::model::{self, Source};
use ndiv_mod_manager::patch::Patch;
use ndiv_mod_manager::projectile::ProjectileKind;
use ndiv_mod_manager::pylon::KitFiles;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::store::{Stamp, StoreMod};
use ndiv_mod_manager::text;
use ndiv_mod_manager::tscn::Nose;
use serde_json::{Map, Value};

use ndiv_mod_manager::limits::Limits;
use ndiv_mod_manager::score::{self, Band};

mod projectile;
pub(super) mod replace;

use super::theme::Palette;
use super::widgets::{self, paint_badge};
use super::{
    Action, ROW_H, Shown, delete_pressed, keyed_row, list_keys, paint_selected, shown_switch,
    skip_row,
};
use crate::{App, Confirm};

pub(super) use machine::arm_range;
pub(super) use machine::nozzle_range;
pub(super) use machine::offset_range as mount_offset_range;
pub(super) use machine::rot_range as mount_rot_range;

/// A picked model that was converted, kept so that it can be turned until it is saved.
#[derive(Clone)]
pub(crate) struct Turn {
    /// The picked file's name.
    pub name: String,
    pub model: Arc<Model>,
    pub nose: Nose,
}

/// By the converted file's path in the mod.
pub(crate) type Turns = BTreeMap<String, Turn>;

/// The unsaved state Ctrl+Z returns to: the item's edits and those to the mod's mod.json.
#[derive(Clone)]
pub(crate) struct Draft {
    doc: Document,
    files: PendingFiles,
    turns: Turns,
    edit: ManifestEdit,
    locks: Locks,
}

impl Draft {
    /// Compares files by pointer first, so a frame without file changes doesn't walk the bytes.
    fn same(&self, other: &Draft) -> bool {
        self.doc == other.doc
            && self.edit == other.edit
            && self.locks == other.locks
            && self.files.len() == other.files.len()
            && self
                .files
                .iter()
                .zip(&other.files)
                .all(|((a, x), (b, y))| a == b && (Arc::ptr_eq(x, y) || x == y))
    }
}

/// The interaction that made the newest undo step, while it is still going on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gesture {
    Pointer,
    Text(egui::Id),
    Other,
}

/// Whether the item's page has a form. A patch has one only when it was read on the game's file,
/// as without that the form would show defaults where the patched item has its own values. The
/// pilot classes are the exception: their page shows no value it does not know.
fn has_form(item: &ItemRef, doc: &Document) -> bool {
    match item.kind {
        Kind::Research | Kind::Gun | Kind::Shield | Kind::Rack | Kind::Machine | Kind::Fcs => {
            item.is_patch() == doc.is_patch()
        }
        Kind::Pilots => item.is_patch() && doc.edits_classes(),
        Kind::Strain => item.is_patch() && doc.edits_strain(),
        // What a key left out of a whole file means is not documented.
        Kind::Beta => item.is_patch() && doc.is_patch(),
        Kind::Other => false,
    }
}

/// A rack whose model is a Godot scene, which the preview can't read.
fn has_scene_model(item: &ItemRef, doc: &Document) -> bool {
    item.kind == Kind::Rack && !doc.text("model").to_ascii_lowercase().ends_with(".glb")
}

/// How many edits one item's undo stack keeps.
const MAX_UNDO: usize = 50;

/// One item's undo and redo stacks. Every draft in them is unsaved.
#[derive(Default)]
struct History {
    undo: Vec<Draft>,
    redo: Vec<Draft>,
    /// The gesture whose step is already at the top of `undo`, so the rest of it is one step.
    active: Option<Gesture>,
}

impl History {
    fn record(&mut self, before: Draft, current: &Draft, ctx: &egui::Context) {
        let gesture = self.gesture(ctx);
        self.record_with(before, current, gesture);
    }

    fn record_discrete(&mut self, before: Draft, current: &Draft) {
        self.record_with(before, current, Gesture::Other);
    }

    fn record_with(&mut self, before: Draft, current: &Draft, gesture: Gesture) {
        // A text field's own undo can put the draft back where the last step started; then that
        // step has nothing left to do.
        if self.undone_by_hand(current) {
            return;
        }
        if gesture != Gesture::Other && self.active == Some(gesture) {
            return;
        }
        self.push(before, gesture);
    }

    fn undone_by_hand(&mut self, current: &Draft) -> bool {
        if self.undo.last().is_some_and(|top| top.same(current)) {
            self.undo.pop();
            self.active = None;
            true
        } else {
            false
        }
    }

    fn push(&mut self, before: Draft, gesture: Gesture) {
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.active = (gesture != Gesture::Other).then_some(gesture);
    }

    fn gesture(&self, ctx: &egui::Context) -> Gesture {
        if ctx.input(|i| i.pointer.any_down()) {
            return Gesture::Pointer;
        }
        if let Some(id) = ctx.memory(|m| m.focused())
            && ctx.text_edit_focused()
        {
            return Gesture::Text(id);
        }
        // The release frame still belongs to the drag that was just ending.
        if self.active == Some(Gesture::Pointer) && ctx.input(|i| i.pointer.any_released()) {
            return Gesture::Pointer;
        }
        Gesture::Other
    }

    fn finish(&mut self, ctx: &egui::Context) {
        let Some(active) = self.active else {
            return;
        };
        let still = match active {
            Gesture::Pointer => ctx.input(|i| i.pointer.any_down()),
            Gesture::Text(id) => ctx.memory(|m| m.focused()) == Some(id) && ctx.text_edit_focused(),
            Gesture::Other => false,
        };
        if !still {
            self.active = None;
        }
    }

    fn undo(&mut self, current: Draft) -> Option<Draft> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        self.active = None;
        Some(previous)
    }

    fn redo(&mut self, current: Draft) -> Option<Draft> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        self.active = None;
        Some(next)
    }
}

/// An item file that has been read, with the changes not yet saved.
pub struct Open {
    /// The file as it was read; a save is refused if it no longer matches.
    pub bytes: Vec<u8>,
    disk: Document,
    pub doc: Document,
    pub backup: Backup,
    /// Sound and model files picked and not yet saved, by their path in the mod.
    pub files: PendingFiles,
    pub(crate) turns: Turns,
    /// What a research tree's page unlocks or locks in other files, not yet saved.
    pub locks: Locks,
    history: History,
}

impl Open {
    pub fn dirty(&self) -> bool {
        self.doc != self.disk || !self.locks.is_empty()
    }

    fn draft(&self, edit: ManifestEdit) -> Draft {
        Draft {
            doc: self.doc.clone(),
            files: self.files.clone(),
            turns: self.turns.clone(),
            edit,
            locks: self.locks.clone(),
        }
    }

    fn restore(&mut self, draft: Draft) -> ManifestEdit {
        self.doc = draft.doc;
        self.files = draft.files;
        self.turns = draft.turns;
        self.locks = draft.locks;
        draft.edit
    }
}

/// What the last read of the mods was made from.
#[derive(Clone, PartialEq)]
pub struct ReadFrom {
    /// In scan order.
    mods: Vec<(PathBuf, Stamp)>,
    game: Option<(PathBuf, Stamp)>,
    /// Some of the names it reads are placeholders in the window's language.
    lang: text::Lang,
}

impl ReadFrom {
    /// `None` when a file cannot be looked at.
    fn of(mods: &[StoreMod], game_dir: Option<&Path>) -> Option<Self> {
        let mods = mods
            .iter()
            .map(|m| Some((m.path.clone(), m.stamp()?)))
            .collect::<Option<_>>()?;
        let game = match game_dir {
            Some(dir) => Some((dir.to_path_buf(), game::editor_stamp(dir)?)),
            None => None,
        };
        Some(Self {
            mods,
            game,
            lang: text::lang(),
        })
    }
}

/// What the page remembers between frames.
#[derive(Default)]
pub struct EditorPane {
    items: Vec<ItemRef>,
    /// Each item's name as its file has it, or for a patch the name of what it changes.
    names: BTreeMap<ItemRef, String>,
    /// Items that have been looked at, or why they can't be read. Unsaved changes live here.
    open: BTreeMap<ItemRef, Result<Open, String>>,
    pub selected: Option<ItemRef>,
    filter: String,
    shown: Shown,
    /// Changes to mod.json not yet saved, by mod id. They are the whole mod's, not one item's.
    edits: BTreeMap<String, ManifestEdit>,
    /// Scroll the list to the selected item, for a jump from another page.
    reveal: bool,
    /// The game's guns and shields, which a patch is read on.
    game_files: BTreeMap<String, Arc<Map<String, Value>>>,
    /// What the kit says of the servo strain numbers.
    strain: StrainKit,
    beta_ranges: BetaRanges,
    /// The mods that give a machine pauldron mounts, by id.
    mounting: BTreeSet<String>,
    /// The research every mod's trees give, by node and unlock id.
    research: BTreeSet<String>,
    /// The aim profiles every mod adds.
    profiles: BTreeSet<String>,
    /// Every mod's research tree files.
    trees: Vec<Tree>,
    /// What each mod can lock, by mod id.
    lockables: BTreeMap<String, Vec<Lockable>>,
    /// The nozzle joints of the custom TSFs that have been looked at.
    joints: BTreeMap<ItemRef, Option<[Vec3; 2]>>,
    /// The game's textures and sounds that mods replace. At most one of `selected` and its page
    /// is shown.
    pub replace: replace::State,
    /// `None` when the mods have to be read again.
    read_from: Option<ReadFrom>,
    /// The page has been asked for. Until then only what the mods list shows is read.
    opened: bool,
}

impl EditorPane {
    /// The item's display name: its saved or draft name, else its id. A `name` in a patch is a
    /// change to what it patches, so it does not name the patch.
    pub fn item_name<'a>(&'a self, item: &'a ItemRef) -> &'a str {
        if item.kind == Kind::Beta {
            return text::beta_classes();
        }
        if item.kind == Kind::Pilots {
            return text::pilot_classes();
        }
        if item.kind == Kind::Strain {
            return text::servo_strain();
        }
        if item.kind == Kind::Fcs {
            return text::fcs_profiles_title();
        }
        let name = match self.get(item) {
            Some(open) if !item.is_patch() => open.doc.text("name"),
            _ => self.names.get(item).map_or("", String::as_str),
        };
        if name.is_empty() { item.id() } else { name }
    }

    /// The model an item names, read from its open draft or from the file when it is not open.
    /// `None` for an item without a form, or when neither the mod nor the modding kit has the
    /// `.glb`.
    pub fn model_source(
        &self,
        item: &ItemRef,
        mods: &[StoreMod],
        game_dir: Option<&Path>,
    ) -> Result<Option<Source>, String> {
        let Some(m) = mods.iter().find(|m| m.manifest.id == item.mod_id) else {
            return Ok(None);
        };
        let custom = item.custom_tsf();
        if !matches!(item.kind, Kind::Gun | Kind::Shield | Kind::Rack) && custom.is_none() {
            return Ok(None);
        }
        let read;
        let doc = match self.get(item) {
            Some(open) => &open.doc,
            None => {
                let bytes = equipment::read(m, &item.rel).map_err(|e| e.to_string())?;
                read = self.read_doc(item, &bytes)?;
                &read
            }
        };
        if !has_form(item, doc) || has_scene_model(item, doc) {
            return Ok(None);
        }
        let model = doc.text("model");
        let found = match custom {
            // The game reads it from beside the tsf.json, never from its own files.
            Some(folder) => {
                let path = equipment::custom_model_path(folder, model);
                equipment::model_source(m, &path, None)
            }
            None => equipment::model_source(m, model, game_dir),
        };
        found.map_err(|e| e.to_string())
    }

    /// Where a custom TSF's model has its left and right nozzle joints. The model is read once
    /// until the mods are read again.
    pub fn nozzle_joints(&mut self, item: &ItemRef, mods: &[StoreMod]) -> Option<[Vec3; 2]> {
        item.custom_tsf()?;
        if let Some(joints) = self.joints.get(item) {
            return *joints;
        }
        let source = self.model_source(item, mods, None).ok().flatten();
        let joints = source.as_ref().and_then(model::nozzle_joints);
        self.joints.insert(item.clone(), joints);
        joints
    }

    /// The game file a patch is on, for a kind that has a patch form, when the modding kit has
    /// it.
    fn game_file(&self, item: &ItemRef) -> Option<&Arc<Map<String, Value>>> {
        let formed = matches!(
            item.kind,
            Kind::Gun | Kind::Shield | Kind::Machine | Kind::Fcs | Kind::Beta
        );
        (item.is_patch() && formed).then(|| self.game_files.get(item.target()))?
    }

    fn read_doc(&self, item: &ItemRef, bytes: &[u8]) -> Result<Document, String> {
        match self.game_file(item) {
            Some(game) => Document::patched(game.clone(), bytes),
            None if item.kind == Kind::Rack => Document::parse_rack(bytes),
            None => Document::parse(bytes),
        }
    }

    /// Whether one of the `ticked` mods gives a machine pauldron mounts.
    pub fn has_rack_mounts(&self, ticked: &BTreeSet<String>) -> bool {
        !self.mounting.is_disjoint(ticked)
    }

    pub fn get(&self, item: &ItemRef) -> Option<&Open> {
        self.open.get(item)?.as_ref().ok()
    }

    pub fn get_mut(&mut self, item: &ItemRef) -> Option<&mut Open> {
        self.open.get_mut(item)?.as_mut().ok()
    }

    pub fn has_unsaved(&self) -> bool {
        !self.edits.is_empty() || self.open.values().flatten().any(Open::dirty)
    }

    pub fn manifest_edit(&self, mod_id: &str) -> Option<&ManifestEdit> {
        self.edits.get(mod_id)
    }

    pub fn discard_manifest_edit(&mut self, mod_id: &str) {
        self.edits.remove(mod_id);
    }

    /// The mod's items. `items` is ordered by mod id.
    fn items_of(&self, mod_id: &str) -> &[ItemRef] {
        let from = self.items.partition_point(|i| i.mod_id.as_str() < mod_id);
        let rest = &self.items[from..];
        &rest[..rest.partition_point(|i| i.mod_id == mod_id)]
    }

    /// Whether the mod has the game file `target`, whole or patched.
    fn has_target(&self, mod_id: &str, target: &str) -> bool {
        self.items
            .iter()
            .any(|i| i.mod_id == mod_id && i.target().eq_ignore_ascii_case(target))
    }

    /// What gives the mod's F-4 rack mounts: its file or patch of the F-4, or a new patch when
    /// the modding kit has the game's file.
    fn mounts_target(&self, mod_id: &str) -> Option<Action> {
        let own = self
            .items
            .iter()
            .find(|i| i.mod_id == mod_id && i.target().eq_ignore_ascii_case(F4_FILE));
        if let Some(item) = own {
            return Some(Action::SelectItem(item.clone()));
        }
        self.game_files
            .contains_key(F4_FILE)
            .then(|| Action::AddPatch(mod_id.to_owned(), F4_FILE.to_owned()))
    }

    /// Whether the mod has anything for this page to show.
    pub fn has_items(&self, mod_id: &str) -> bool {
        !self.items_of(mod_id).is_empty() || self.replace.of(mod_id).is_some()
    }

    /// Selects one of the mod's items, keeping the selected one if it is the mod's, and brings it
    /// into view.
    pub fn show_mod(&mut self, mod_id: &str, mods: &[StoreMod], backups: &Backups) {
        let current = self.selected.as_ref().filter(|s| s.mod_id == mod_id);
        let item = current
            .or_else(|| self.items.iter().find(|i| i.mod_id == mod_id))
            .cloned();
        if let Some(item) = item {
            self.show(item, mods, backups);
        } else if self.replace.of(mod_id).is_some() {
            self.show_all();
            self.show_replacements(mod_id);
        }
    }

    /// Shows the page of the mod's replacements in place of an item's.
    pub fn show_replacements(&mut self, mod_id: &str) {
        self.selected = None;
        self.replace.shown = Some(mod_id.to_owned());
    }

    /// Selects the item and brings it into view.
    pub fn show(&mut self, item: ItemRef, mods: &[StoreMod], backups: &Backups) {
        self.show_all();
        self.reveal = true;
        self.select(item, mods, backups);
    }

    /// Clears what keeps mods out of the list.
    pub fn show_all(&mut self) {
        self.filter.clear();
        self.shown = Shown::All;
    }

    /// The listed items whose files `locks` writes to.
    pub(crate) fn items_at(&self, mod_id: &str, locks: &Locks) -> Vec<ItemRef> {
        self.items
            .iter()
            .filter(|i| i.mod_id == mod_id && locks.keys().any(|target| target.rel == i.rel))
            .cloned()
            .collect()
    }

    pub(crate) fn is_unsaved(&self, item: &ItemRef) -> bool {
        self.get(item).is_some_and(Open::dirty)
    }

    /// Forgets what was read and typed for `item`; the next `sync` reads it again.
    pub fn forget(&mut self, item: &ItemRef) {
        self.open.remove(item);
    }

    /// The item's unsaved state, for the undo history. `None` when it can't be edited.
    pub(crate) fn draft(&self, item: &ItemRef) -> Option<Draft> {
        Some(self.get(item)?.draft(self.edit_of(&item.mod_id)))
    }

    fn edit_of(&self, mod_id: &str) -> ManifestEdit {
        self.manifest_edit(mod_id).cloned().unwrap_or_default()
    }

    /// Records what the page just changed, if anything. A slider drag or one stay in a text field
    /// is one step.
    fn record_edit(&mut self, item: &ItemRef, before: Draft, ctx: &egui::Context) {
        let edit = self.edit_of(&item.mod_id);
        let Some(Ok(open)) = self.open.get_mut(item) else {
            return;
        };
        let current = open.draft(edit);
        if !before.same(&current) {
            open.history.record(before, &current, ctx);
        }
        open.history.finish(ctx);
    }

    /// Records a change made outside the page, such as picking a sound file.
    pub(crate) fn record_change(&mut self, item: &ItemRef, before: Draft) {
        let edit = self.edit_of(&item.mod_id);
        let Some(Ok(open)) = self.open.get_mut(item) else {
            return;
        };
        let current = open.draft(edit);
        if !before.same(&current) {
            open.history.record_discrete(before, &current);
        }
    }

    /// Steps the item's unsaved state back. Returns whether there was a step to undo.
    pub fn undo(&mut self, item: &ItemRef) -> bool {
        let edit = self.edit_of(&item.mod_id);
        let Some(Ok(open)) = self.open.get_mut(item) else {
            return false;
        };
        let current = open.draft(edit);
        let Some(previous) = open.history.undo(current) else {
            return false;
        };
        let edit = open.restore(previous);
        self.set_edit(&item.mod_id, edit);
        true
    }

    /// Steps the item's unsaved state forward again after an undo.
    pub fn redo(&mut self, item: &ItemRef) -> bool {
        let edit = self.edit_of(&item.mod_id);
        let Some(Ok(open)) = self.open.get_mut(item) else {
            return false;
        };
        let current = open.draft(edit);
        let Some(next) = open.history.redo(current) else {
            return false;
        };
        let edit = open.restore(next);
        self.set_edit(&item.mod_id, edit);
        true
    }

    pub fn clear_history(&mut self, item: &ItemRef) {
        if let Some(Ok(open)) = self.open.get_mut(item) {
            open.history = History::default();
        }
    }

    /// Keeps the edit, or forgets the mod's when it changes nothing.
    pub(crate) fn set_edit(&mut self, mod_id: &str, edit: ManifestEdit) {
        if edit == ManifestEdit::default() {
            self.edits.remove(mod_id);
        } else {
            self.edits.insert(mod_id.to_owned(), edit);
        }
    }

    /// Drops everything remembered about a deleted mod.
    pub fn forget_mod(&mut self, id: &str) {
        self.open.retain(|item, _| item.mod_id != id);
        self.edits.remove(id);
        self.replace.forget_mod(id);
        self.read_from = None;
        if self.selected.as_ref().is_some_and(|s| s.mod_id == id) {
            self.selected = None;
        }
    }

    /// Reads the mods again if a file changed since the last read. Unsaved changes are kept, even
    /// while their mod is being rebuilt.
    pub fn sync(&mut self, mods: &[StoreMod], backups: &Backups, game_dir: Option<&Path>) {
        self.opened = true;
        // Taken before reading, so a file written during the read is seen next time.
        let from = ReadFrom::of(mods, game_dir);
        if from.is_none() || from != self.read_from {
            let whole = self.read_mods(mods, game_dir);
            self.read_from = from.filter(|_| whole);
        }
        self.joints.clear();
        self.edits.retain(|id, edit| {
            if let Some(m) = mods.iter().find(|m| m.manifest.id == *id) {
                edit.author.take_if(|author| *author == m.manifest.author);
                edit.requires.take_if(|ids| *ids == m.manifest.requires);
            }
            *edit != ManifestEdit::default()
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

    /// Reads the rest of what the page shows, the first time it is asked for.
    pub fn open_page(&mut self, mods: &[StoreMod], backups: &Backups, game_dir: Option<&Path>) {
        if !self.opened {
            self.sync(mods, backups, game_dir);
        }
    }

    pub fn opened(&self) -> bool {
        self.opened
    }

    /// What `read_ahead` compares with, once the page has been opened.
    pub fn last_read(&self) -> Option<ReadFrom> {
        self.read_from.clone()
    }

    /// Reads what the page lists on a thread other than the window's. `None` when nothing
    /// changed since `last_read`.
    pub fn read_ahead(
        mods: &[StoreMod],
        game_dir: Option<&Path>,
        last_read: Option<ReadFrom>,
    ) -> Option<Self> {
        let from = ReadFrom::of(mods, game_dir);
        if from.is_some() && from == last_read {
            return None;
        }
        let mut read = Self::default();
        let whole = read.read_mods(mods, game_dir);
        read.read_from = from.filter(|_| whole);
        Some(read)
    }

    /// Takes over what `read_ahead` read. Unsaved changes stay, and a `sync` then only reads
    /// again what changed since.
    pub fn adopt(&mut self, read: Self) {
        self.items = read.items;
        self.names = read.names;
        self.game_files = read.game_files;
        self.strain = read.strain;
        self.beta_ranges = read.beta_ranges;
        self.mounting = read.mounting;
        self.research = read.research;
        self.profiles = read.profiles;
        self.trees = read.trees;
        self.lockables = read.lockables;
        self.replace.adopt(read.replace);
        self.read_from = read.read_from;
        self.opened = true;
    }

    /// Each mod's items and replaced files, which is all the mods list needs. `false` when a mod
    /// could not be read.
    pub fn list(&mut self, mods: &[StoreMod], game_dir: Option<&Path>) -> bool {
        let mut whole = true;
        self.items = mods
            .iter()
            .flat_map(|m| {
                equipment::items(m).unwrap_or_else(|e| {
                    log::warn!("editor: {e}");
                    whole = false;
                    Vec::new()
                })
            })
            .collect();
        // Stable, so each mod's items keep their order.
        self.items.sort_by(|a, b| a.mod_id.cmp(&b.mod_id));
        self.replace.sync(mods, game_dir);
        whole
    }

    /// What the page lists, from the mods and the modding kit. `false` when a mod could not be
    /// read.
    fn read_mods(&mut self, mods: &[StoreMod], game_dir: Option<&Path>) -> bool {
        self.game_files = game_dir.map(equipment::game_files).unwrap_or_default();
        self.strain = game_dir.map(StrainKit::load).unwrap_or_default();
        self.beta_ranges = game_dir
            .and_then(|dir| Reference::load(&game::modding_kit_reference(dir)))
            .map(|reference| equipment::beta_ranges(&reference))
            .unwrap_or_default();
        let mut whole = self.list(mods, game_dir);
        self.mounting = mods
            .iter()
            .filter(|m| equipment::gives_rack_mounts(m))
            .map(|m| m.manifest.id.clone())
            .collect();
        self.research = mods.iter().flat_map(equipment::research_unlocks).collect();
        self.profiles = mods.iter().flat_map(equipment::fcs_profiles).collect();
        let patched: Vec<&str> = self
            .items
            .iter()
            .filter(|item| item.is_patch())
            .map(ItemRef::target)
            .collect();
        let all: Vec<&StoreMod> = mods.iter().collect();
        let mut patch_names = item_name::names(&patched, &all, game_dir).into_iter();
        self.trees = mods.iter().flat_map(equipment::trees).collect();
        self.names = self
            .items
            .iter()
            .filter_map(|item| {
                if item.is_patch() {
                    return Some((item.clone(), patch_names.next()??));
                }
                let m = mods.iter().find(|m| m.manifest.id == item.mod_id)?;
                let doc = Document::parse(&equipment::read(m, &item.rel).ok()?).ok()?;
                Some((item.clone(), doc.text("name").to_owned()))
            })
            .collect();
        self.lockables = mods
            .iter()
            .map(|m| {
                let lockables = equipment::lockables(m, &self.names).unwrap_or_else(|e| {
                    log::warn!("editor: {e}");
                    whole = false;
                    Vec::new()
                });
                (m.manifest.id.clone(), lockables)
            })
            .collect();
        whole
    }

    pub fn select(&mut self, item: ItemRef, mods: &[StoreMod], backups: &Backups) {
        self.load(&item, mods, backups);
        self.replace.shown = None;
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
        let game = self.game_file(item).cloned();
        if let Some(Ok(open)) = self.open.get_mut(item)
            && (open.dirty() || (open.bytes == bytes && open.disk.game() == game.as_ref()))
        {
            open.backup = backup;
        } else {
            let read = self.read_doc(item, &bytes).map(|doc| Open {
                disk: doc.clone(),
                doc,
                bytes,
                backup,
                files: PendingFiles::new(),
                turns: Turns::new(),
                locks: Locks::new(),
                history: History::default(),
            });
            self.open.insert(item.clone(), read);
        }
        self.inherit(item, m);
    }

    /// Gives a custom TSF's draft the stat blocks it takes where it has none.
    fn inherit(&mut self, item: &ItemRef, m: &StoreMod) {
        let Some(folder) = item.custom_tsf() else {
            return;
        };
        let Some(Ok(open)) = self.open.get_mut(item) else {
            return;
        };
        let base = equipment::custom_base(&open.doc);
        let blocks = equipment::inherited_stats(m, folder, base, &self.game_files);
        let blocks = Arc::new(blocks);
        open.disk.inherit(Some(blocks.clone()));
        open.doc.inherit(Some(blocks));
    }
}

const ROW_LABEL_W: f32 = 120.0;
/// Wider, for names such as "Fires on a Destroyer within".
const SLIDER_LABEL_W: f32 = 170.0;
const VALUE_W: f32 = 76.0;
/// The least room kept after a stat's value, for what it "uses" and its Reset button.
const NOTE_W: f32 = 136.0;
const SLIDER_MIN_W: f32 = 80.0;
/// A patch's rows also show the game's value.
const PATCH_NOTE_W: f32 = 210.0;
/// The most characters of a game value that a row shows.
const GAME_VALUE_CHARS: usize = 18;
const POINT_W: f32 = 64.0;
/// The Positioning card is built but hidden: in 0.7.8 testing, changing the hold points did not
/// give the result the kit describes. Turn this on to try again with a later game version.
const SHOW_POSITIONING: bool = false;
const SOUND_NAME_CHARS: usize = 11;
/// A gun's or a rack's cards go side by side from this width, or a wider one if a gun's rows need
/// it; under it, each column would crush its sliders.
const TWO_COLUMNS_FROM: f32 = 900.0;
/// Wider than this, the sliders only get harder to use.
const PAGE_MAX_W: f32 = 1400.0;
/// The shield's one short card, and the pages without a form.
const SHORT_PAGE_MAX_W: f32 = 760.0;
/// Keeps `Add…` off the list's divider, like the padding of the rows.
const ADD_MARGIN: f32 = 10.0;

pub(super) fn item_name<'a>(app: &'a App, item: &'a ItemRef) -> &'a str {
    app.editor.item_name(item)
}

/// The left panel: every mod, its items, and what can be added to it.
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
            let takes_keys = list_keys(ui);
            ui.horizontal(|ui| {
                let (hint, width) = (text::editor_filter(), ui.available_width());
                widgets::filter_box(ui, &mut app.editor.filter, hint, width, takes_keys);
            });
            shown_switch(ui, &mut app.editor.shown, |_| {});
        });

    egui::Panel::bottom("editor_new_mod")
        .resizable(false)
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 6)))
        .show(ui, |ui| {
            if ui.button(text::new_mod_more()).clicked() {
                actions.push(Action::AskNewMod);
            }
        });

    let reveal = std::mem::take(&mut app.editor.reveal);
    let filter = app.editor.filter.trim().to_lowercase();
    let mut mods: Vec<&StoreMod> = app.mods.iter().collect();
    mods.sort_by_cached_key(|m| m.manifest.name.to_lowercase());
    // Every header here has one line, so all are as tall.
    let header_height = widgets::header_height(ui);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut any = false;
            for m in mods {
                if !app
                    .editor
                    .shown
                    .admits(app.session.enabled().contains(&m.manifest.id))
                {
                    continue;
                }
                let mod_matches = filter.is_empty()
                    || m.manifest.name.to_lowercase().contains(&filter)
                    || m.manifest.id.contains(&filter);
                let items: Vec<&ItemRef> = app
                    .editor
                    .items_of(&m.manifest.id)
                    .iter()
                    .filter(|i| mod_matches || item_name(app, i).to_lowercase().contains(&filter))
                    .collect();
                let replaced = app
                    .editor
                    .replace
                    .of(&m.manifest.id)
                    .filter(|files| mod_matches || replace::matches(files, &filter))
                    .map(<[String]>::len);
                if items.is_empty() && replaced.is_none() && !mod_matches {
                    continue;
                }
                any = true;
                if !widgets::skip(ui, header_height) {
                    let slot = widgets::header_with_room(
                        ui,
                        &m.manifest.name.to_uppercase(),
                        &m.manifest.version,
                        widgets::button_width(ui, text::add_more()) + ADD_MARGIN,
                    );
                    add_menu(app, ui, slot, m, actions);
                }
                for (n, item) in items.into_iter().enumerate() {
                    let next = ui.cursor().min;
                    if skip_row(ui) {
                        if reveal && app.editor.selected.as_ref() == Some(item) {
                            let size = vec2(ui.available_width(), ROW_H);
                            let rect = egui::Rect::from_min_size(next, size);
                            ui.scroll_to_rect(rect, Some(Align::Center));
                        }
                        continue;
                    }
                    let (rect, resp) = keyed_row(ui, n, item);
                    if app.editor.selected.as_ref() == Some(item) {
                        paint_selected(ui, rect);
                        if reveal {
                            resp.scroll_to_me(Some(Align::Center));
                        }
                    }
                    let unsaved = app.editor.is_unsaved(item)
                        || app.editor.manifest_edit(&item.mod_id).is_some();
                    let state = if unsaved {
                        Some((text::badge_unsaved(), pal.warn))
                    } else {
                        kind_badge(item.kind).map(|kind| (kind, pal.dim))
                    };
                    let patch = item.is_patch().then(|| (text::badge_patch(), pal.accent));
                    let mut edge = rect.right() - 10.0;
                    for (badge, color) in state.into_iter().chain(patch) {
                        let at = egui::pos2(edge, rect.center().y);
                        edge -= paint_badge(ui, at, badge, color) + 4.0;
                    }
                    let left = rect.left_center() + vec2(18.0, 0.0);
                    let name = item_name(app, item);
                    let (_, cut) = widgets::cell(
                        ui,
                        left,
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(13.0),
                        pal.text,
                        edge - left.x,
                    );
                    let resp = if cut { resp.on_hover_text(name) } else { resp };
                    if resp.clicked() {
                        actions.push(Action::SelectItem(item.clone()));
                    }
                    let mut sheet_item = None;
                    let mut remove_item = app.editor.selected.as_ref() == Some(item)
                        && equipment::removable(item)
                        && !app.running
                        && list_keys(ui)
                        && delete_pressed(ui);
                    resp.context_menu(|ui| {
                        let can = app
                            .editor
                            .model_source(item, &app.mods, app.session.config.game_dir.as_deref())
                            .is_ok_and(|source| source.is_some());
                        if ui
                            .add_enabled(can, egui::Button::new(text::generate_contact_sheet()))
                            .on_hover_text(text::generate_contact_sheet_hover())
                            .on_disabled_hover_text(text::no_model_file())
                            .clicked()
                        {
                            sheet_item = Some(item.clone());
                            ui.close();
                        }
                        if equipment::removable(item)
                            && ui
                                .add_enabled(
                                    !app.running,
                                    egui::Button::new(
                                        RichText::new(text::remove_from_mod())
                                            .color(Palette::of(ui).danger),
                                    ),
                                )
                                .on_disabled_hover_text(text::close_before_mod())
                                .clicked()
                        {
                            remove_item = true;
                            ui.close();
                        }
                    });
                    if remove_item {
                        actions.push(Action::AskRemoveItem(item.clone()));
                    }
                    if let Some(item) = sheet_item {
                        actions.push(Action::ItemContactSheet(item));
                    }
                }
                if let Some(count) = replaced
                    && !skip_row(ui)
                {
                    replace::list_row(app, ui, &m.manifest.id, count, actions);
                }
            }
            if !any {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    let text = if app.mods.is_empty() {
                        text::no_items()
                    } else {
                        text::nothing_matches()
                    };
                    ui.label(RichText::new(text).color(pal.dim));
                });
            }
        });
}

/// The `Add…` menu on a mod's header: the game's guns, shields and machines that the mod has no
/// file for.
fn add_menu(
    app: &App,
    ui: &mut egui::Ui,
    slot: egui::Rect,
    m: &StoreMod,
    actions: &mut Vec<Action>,
) {
    let builder = egui::UiBuilder::new()
        .id_salt(("add", &m.manifest.id))
        .max_rect(slot.with_max_x(slot.right() - ADD_MARGIN))
        .layout(Layout::right_to_left(Align::Center));
    let mut ui = ui.new_child(builder);
    ui.spacing_mut().interact_size.y = slot.height() - 4.0;
    ui.menu_button(text::add_more(), |ui| {
        let pal = Palette::of(ui);
        let offered = equipment::patch_targets(&app.editor.game_files);
        if ui.button(text::replace_menu()).clicked() {
            actions.push(Action::AskReplace(m.manifest.id.clone()));
            ui.close();
        }
        let has_tree = app
            .editor
            .items
            .iter()
            .any(|i| i.kind == Kind::Research && i.mod_id == m.manifest.id);
        let tree = egui::Button::new(text::add_research());
        if ui.add_enabled(!has_tree, tree).clicked() {
            actions.push(Action::AddResearch(m.manifest.id.clone()));
            ui.close();
        }
        ui.separator();
        if let Some(v) = app
            .game_version
            .as_deref()
            .filter(|v| game::is_older(v, game::PATCHES_SINCE))
        {
            ui.set_max_width(260.0);
            let text = text::old_game_files(v, game::PATCHES_SINCE);
            ui.label(RichText::new(text).color(pal.warn));
        }
        let added = app.editor.has_target(&m.manifest.id, PILOT_RANKS_FILE);
        let classes = egui::Button::new(text::pilot_classes());
        if ui.add_enabled(!added, classes).clicked() {
            let id = m.manifest.id.clone();
            actions.push(Action::AddPatch(id, PILOT_RANKS_FILE.to_owned()));
            ui.close();
        }
        let added = app.editor.has_target(&m.manifest.id, SERVO_STRAIN_FILE);
        let strain = egui::Button::new(text::servo_strain());
        if ui.add_enabled(!added, strain).clicked() {
            let id = m.manifest.id.clone();
            actions.push(Action::AddPatch(id, SERVO_STRAIN_FILE.to_owned()));
            ui.close();
        }
        if offered.contains(BETA_FILE) {
            let added = app.editor.has_target(&m.manifest.id, BETA_FILE);
            let classes = egui::Button::new(text::beta_classes());
            if ui.add_enabled(!added, classes).clicked() {
                let id = m.manifest.id.clone();
                actions.push(Action::AddPatch(id, BETA_FILE.to_owned()));
                ui.close();
            }
        }
        if app.editor.game_files.is_empty() {
            ui.set_max_width(260.0);
            let dir = app.session.config.game_dir.clone().unwrap_or_default();
            let kit = game::modding_kit_files(&dir);
            ui.label(text::no_game_files(&kit.display()));
            return;
        }
        if offered.contains(FCS_FILE) {
            let added = app.editor.has_target(&m.manifest.id, FCS_FILE);
            let profiles = egui::Button::new(text::add_fcs());
            if ui.add_enabled(!added, profiles).clicked() {
                let id = m.manifest.id.clone();
                actions.push(Action::AddPatch(id, FCS_FILE.to_owned()));
                ui.close();
            }
        }
        for (label, folder) in [
            (text::add_guns(), "data/equipment/guns/"),
            (text::add_shields(), "data/equipment/shields/"),
            (text::add_machines(), "data/tsf_stats/"),
        ] {
            let mut missing: Vec<(&str, &String)> = offered
                .iter()
                .filter(|target| target.starts_with(folder))
                .filter(|target| !app.editor.has_target(&m.manifest.id, target))
                .map(|target| {
                    let file = app.editor.game_files.get(target);
                    let name = item_name::machine_name(target)
                        .or_else(|| file?.get("name").and_then(Value::as_str));
                    let id = target.trim_start_matches(folder).trim_end_matches(".json");
                    (name.filter(|n| !n.is_empty()).unwrap_or(id), target)
                })
                .collect();
            missing.sort();
            ui.add_enabled_ui(!missing.is_empty(), |ui| {
                ui.menu_button(label, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(360.0)
                        .show(ui, |ui| {
                            for (name, target) in missing {
                                if ui.button(name).clicked() {
                                    let id = m.manifest.id.clone();
                                    actions.push(Action::AddPatch(id, target.clone()));
                                    ui.close();
                                }
                            }
                        });
                });
            });
        }
    });
}

fn kind_badge(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Research => Some(text::badge_research()),
        Kind::Gun => Some(text::badge_gun()),
        Kind::Shield => Some(text::badge_shield()),
        Kind::Rack => Some(text::badge_rack()),
        Kind::Machine => Some(text::badge_machine()),
        Kind::Fcs => Some(text::badge_fcs()),
        Kind::Beta => Some(text::badge_beta()),
        Kind::Pilots => Some(text::badge_pilots()),
        Kind::Strain => Some(text::badge_strain()),
        Kind::Other => None,
    }
}

/// The centre: the page of the selected item, over its Save bar.
pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    if let Some(mod_id) = app.editor.replace.shown.clone() {
        return replace::page(app, ui, &mod_id, actions);
    }
    let Some(item) = app.editor.selected.clone() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new(text::pick_item()).color(pal.dim));
        });
        return;
    };
    let before = app.editor.draft(&item);
    item_scope(ui, &item, |ui| {
        form(app, ui, actions, &item);
        if let Some(before) = before {
            app.editor.record_edit(&item, before, ui.ctx());
        }
    });
}

/// Runs an item's page under widget ids of its own. Egui keeps focus, text undo history and
/// half-typed numbers by widget id; the ids inside a `ScrollArea::id_salt` are not salted, so
/// without this the next item picked would inherit them from the last one (for example Ctrl+Z
/// in the calibre field writing the previous gun's calibre into the new one).
fn item_scope<R>(ui: &mut egui::Ui, item: &ItemRef, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.push_id(item, add).inner
}

fn form(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>, item: &ItemRef) {
    let pal = Palette::of(ui);
    let found = app.mods.iter().find(|m| m.manifest.id == item.mod_id);
    let mod_name = found.map_or(item.mod_id.clone(), |m| m.manifest.name.clone());
    let saved = found.map(|m| &m.manifest);
    let manifests: Vec<&ModManifest> = app.mods.iter().map(|m| &m.manifest).collect();
    let mut edit = app.editor.edit_of(&item.mod_id);
    let mut edited = false;
    let manifest_dirty = app.editor.manifest_edit(&item.mod_id).is_some();
    let before_requires = app
        .game_version
        .clone()
        .filter(|v| game::is_older(v, game::REQUIRES_SINCE));
    let old_game = app
        .game_version
        .clone()
        .filter(|v| game::is_older(v, game::GUN_SETTINGS_SINCE));
    let before_patches = app
        .game_version
        .clone()
        .filter(|v| game::is_older(v, game::PATCHES_SINCE));
    let before_pylon = app
        .game_version
        .clone()
        .filter(|v| game::is_older(v, game::PYLON_SINCE));
    let mounted = app.editor.has_rack_mounts(app.session.enabled());
    let has_body_kit = app
        .session
        .config
        .game_dir
        .as_deref()
        .and_then(BodyFiles::find)
        .is_some();
    let add_mounts = app.editor.mounts_target(&item.mod_id);
    let has_pylon_kit = app
        .session
        .config
        .game_dir
        .as_deref()
        .and_then(KitFiles::find)
        .is_some();
    let formed = app
        .editor
        .get(item)
        .is_some_and(|open| has_form(item, &open.doc));
    let heading = app.editor.item_name(item).to_owned();
    let needs_hold_points = app
        .game_version
        .as_deref()
        .is_some_and(|v| game::is_older(v, game::TWO_HAND_HOLD_SINCE));
    let rpm = app.session.config.rpm;
    let limits = app.limits.as_ref();
    let game_version = app.game_version.clone();
    let playing = app.player.playing(item);
    let no_kit = limits.is_none().then(|| {
        let readme = app
            .session
            .config
            .game_dir
            .as_deref()
            .map(game::modding_kit_readme);
        let readme = readme.unwrap_or_else(|| game::modding_kit_readme(Path::new("")));
        text::no_kit(&readme.display())
    });
    let has_model = app
        .editor
        .model_source(item, &app.mods, app.session.config.game_dir.as_deref())
        .is_ok_and(|source| source.is_some());
    let has_joints = app.editor.nozzle_joints(item, &app.mods).is_some();
    let custom = item.custom_tsf().is_some();
    let open = match app.editor.open.get_mut(item) {
        Some(Ok(open)) => open,
        Some(Err(why)) => {
            let why = why.clone();
            ui.add_space(12.0);
            ui.label(RichText::new(format!("{}: {why}", item.rel)).color(pal.danger));
            return;
        }
        None => return,
    };

    let has_model_button = formed
        && !matches!(
            item.kind,
            Kind::Research | Kind::Pilots | Kind::Strain | Kind::Fcs | Kind::Beta
        )
        && (item.kind != Kind::Machine || custom);
    let preview = has_model_button.then(|| {
        if has_scene_model(item, &open.doc) {
            Preview::Scene
        } else {
            Preview::Model {
                shown: app.model_window.open,
            }
        }
    });
    let bar_top = bar(ui, open, manifest_dirty, preview, actions);
    app.toasts.keep_above(bar_top);
    egui::ScrollArea::vertical()
        .id_salt(item)
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    let wide = matches!(
                        item.kind,
                        Kind::Research
                            | Kind::Gun
                            | Kind::Rack
                            | Kind::Machine
                            | Kind::Strain
                            | Kind::Fcs
                            | Kind::Beta
                    );
                    let room = if formed && wide {
                        PAGE_MAX_W
                    } else {
                        SHORT_PAGE_MAX_W
                    };
                    ui.set_max_width(ui.available_width().min(room));
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(text) = &no_kit
                        && formed
                    {
                        note(ui, text, pal.warn);
                    }
                    if formed {
                        if item.is_patch() {
                            patch_form_notes(ui, &open.disk, before_patches.as_deref());
                        } else if custom {
                            let old = game_version.as_deref();
                            if let Some(v) = old.filter(|v| game::is_older(v, game::NOZZLE_SINCE)) {
                                let text = text::old_custom_tsf(v, game::NOZZLE_SINCE);
                                note(ui, &text, pal.warn);
                            }
                        } else if matches!(item.kind, Kind::Machine | Kind::Fcs)
                            && let Some(v) = &before_patches
                        {
                            let text = text::old_game_files(v, game::PATCHES_SINCE);
                            note(ui, &text, pal.warn);
                        }
                    }
                    // Machines, classes, aim profiles and strain have no name or description to type.
                    if formed && item.kind == Kind::Research {
                        research::header(ui, &mut open.doc);
                        file_line(ui, item, &mod_name);
                    } else if formed
                        && !matches!(
                            item.kind,
                            Kind::Machine | Kind::Pilots | Kind::Strain | Kind::Fcs | Kind::Beta
                        )
                    {
                        header(ui, open, item, &mod_name, limits);
                    } else {
                        ui.label(RichText::new(&heading).size(20.0).strong());
                        let base = equipment::custom_base(&open.doc).filter(|_| custom);
                        if let Some(base) = base {
                            let text = text::built_on(base_name(base));
                            ui.label(RichText::new(text).color(pal.dim));
                        }
                        file_line(ui, item, &mod_name);
                    }
                    // Without the mod there is no mod.json to put it in.
                    if let Some(saved) = saved {
                        edited = manifest_fields(ui, saved, &manifests, &mut edit);
                        if let Some(v) = &before_requires {
                            let text = text::needs_old_game(v, game::REQUIRES_SINCE);
                            note(ui, &text, pal.warn);
                        }
                    }
                    if open.backup == Backup::Overwritten {
                        note(ui, text::overwritten(), pal.warn);
                    }
                    match item.kind {
                        _ if !formed => {
                            file_notes(ui, item, &open.bytes, before_patches.as_deref())
                        }
                        Kind::Research => {
                            let shared = research::Shared {
                                item,
                                trees: &app.editor.trees,
                                lockables: &app.editor.lockables,
                                mods: &manifests,
                                saved,
                            };
                            let version = game_version.as_deref();
                            let (doc, locks) = (&mut open.doc, &mut open.locks);
                            edited |= research::cards(ui, &shared, doc, locks, &mut edit, version);
                        }
                        Kind::Gun => {
                            if let Some(v) = &old_game {
                                let text = text::old_game(v, game::GUN_SETTINGS_SINCE);
                                note(ui, &text, pal.warn);
                            }
                            summary(ui, &open.doc, limits);
                            hands(ui, &mut open.doc, needs_hold_points);
                            let firing = Firing {
                                rpm,
                                limits,
                                game_version: game_version.as_deref(),
                            };
                            gun_cards(ui, open, firing, playing, has_model, actions);
                            let can_adjust = pylon::Adjust {
                                has_model,
                                has_kit: has_pylon_kit,
                            };
                            let old = before_pylon.as_deref();
                            pylon::show(ui, &mut open.doc, limits, old, can_adjust, actions);
                        }
                        Kind::Shield => {
                            score_card(ui, &open.doc, Kind::Shield, limits);
                            card(ui, text::shield_card(), |ui| {
                                shield(ui, &mut open.doc, limits)
                            });
                        }
                        Kind::Rack => {
                            let game_version = game_version.as_deref();
                            let shoulders = rack::Shoulders {
                                mounted,
                                add: add_mounts,
                            };
                            let mut models = projectile::Models {
                                saved: &open.disk,
                                turns: &open.turns,
                                actions,
                            };
                            rack::cards(
                                ui,
                                &mut open.doc,
                                limits,
                                game_version,
                                shoulders,
                                &mut models,
                            );
                        }
                        Kind::Machine => {
                            let doc = &mut open.doc;
                            let custom = custom.then_some(machine::Custom {
                                research: &app.editor.research,
                                game_version: game_version.as_deref(),
                                has_joints,
                            });
                            let around = machine::Around {
                                has_body_kit,
                                profiles: &app.editor.profiles,
                            };
                            machine::cards(ui, item, doc, limits, around, custom, actions);
                        }
                        Kind::Fcs => fcs::cards(ui, item, &mut open.doc, limits),
                        Kind::Pilots => {
                            let kit = app.editor.game_files.get(PILOT_RANKS_FILE);
                            pilot_classes::cards(ui, &mut open.doc, kit.map(Arc::as_ref));
                        }
                        Kind::Strain => strain::cards(ui, &mut open.doc, &app.editor.strain),
                        Kind::Beta => {
                            beta::cards(ui, &mut open.doc, &app.editor.beta_ranges);
                        }
                        Kind::Other => {}
                    }
                    if formed && matches!(item.kind, Kind::Gun | Kind::Shield | Kind::Rack) {
                        // A rack's page has already named an old game.
                        let game_version =
                            game_version.as_deref().filter(|_| item.kind != Kind::Rack);
                        let research = &app.editor.research;
                        let doc = &mut open.doc;
                        hangar::card(ui, doc, item.kind, limits, game_version, research);
                    }
                    if formed && custom {
                        ui.label(
                            RichText::new(text::custom_tsf_footer())
                                .color(pal.faint)
                                .size(12.0),
                        );
                    }
                    // A tree is not part of the multiplayer check, and its page says so.
                    if !(formed && item.kind == Kind::Research) {
                        let hint = if formed && item.kind == Kind::Beta {
                            text::beta_multiplayer()
                        } else {
                            text::multiplayer()
                        };
                        ui.label(RichText::new(hint).color(pal.faint).size(12.0));
                    }
                });
        });
    if edited {
        app.editor.set_edit(&item.mod_id, edit);
    }
}

/// A base machine's short name.
fn base_name(base: &str) -> &str {
    match base {
        "f4" => "F-4",
        "f15" => "F-15",
        "t94" => "Type-94",
        other => other,
    }
}

/// What a patch's form says above itself. `saved` is the patch as it is in the mod.
fn patch_form_notes(ui: &mut egui::Ui, saved: &Document, before_patches: Option<&str>) {
    let pal = Palette::of(ui);
    if let Some(v) = before_patches {
        note(ui, &text::old_game_files(v, game::PATCHES_SINCE), pal.warn);
    }
    if saved.changes_nothing() {
        note(ui, text::empty_patch(), pal.accent);
    }
}

/// What the page of an item without a form says about its file.
fn file_notes(ui: &mut egui::Ui, item: &ItemRef, bytes: &[u8], before_patches: Option<&str>) {
    let pal = Palette::of(ui);
    let about = if item.is_patch() {
        text::patch_note(item.target())
    } else {
        text::no_form().to_owned()
    };
    ui.label(about);
    if let Some(v) = before_patches {
        note(ui, &text::old_game_files(v, game::PATCHES_SINCE), pal.warn);
    }
    if item.is_patch() && Patch::parse(bytes).is_none() {
        note(ui, text::skipped_patch(), pal.warn);
    }
}

/// What the cards about what a gun fires are drawn from, beside the file.
#[derive(Clone, Copy)]
struct Firing<'a> {
    rpm: bool,
    limits: Option<&'a Limits>,
    game_version: Option<&'a str>,
}

fn gun_cards(
    ui: &mut egui::Ui,
    open: &mut Open,
    firing: Firing,
    playing: Option<&str>,
    has_model: bool,
    actions: &mut Vec<Action>,
) {
    let limits = firing.limits;
    // A card's margins, then a row: the label, the slider, the value, the note and three gaps.
    let column = 28.0 + ROW_LABEL_W + SLIDER_MIN_W + VALUE_W + note_width(ui, &open.doc) + 24.0;
    let both = 2.0 * column + ui.spacing().item_spacing.x;
    if ui.available_width() < TWO_COLUMNS_FROM.max(both) {
        let mut models = projectile::Models {
            saved: &open.disk,
            turns: &open.turns,
            actions,
        };
        firing_cards(ui, &mut open.doc, firing, &mut models);
        feel_cards(ui, open, limits, playing, has_model, actions);
        return;
    }
    ui.columns(2, |columns| {
        let mut models = projectile::Models {
            saved: &open.disk,
            turns: &open.turns,
            actions,
        };
        firing_cards(&mut columns[0], &mut open.doc, firing, &mut models);
        feel_cards(&mut columns[1], open, limits, playing, has_model, actions);
    });
}

/// What the gun fires: the left column, or the top of the only one.
fn firing_cards(
    ui: &mut egui::Ui,
    doc: &mut Document,
    firing: Firing,
    models: &mut projectile::Models,
) {
    let Firing {
        rpm,
        limits,
        game_version,
    } = firing;
    card(ui, text::firepower(), |ui| {
        for spec in STATS.iter().filter(|s| s.group == Group::Firepower) {
            if spec.key == "rate" {
                // The file and the game count rounds a second; this only changes the form.
                let unit = if rpm { RPM } else { PER_SECOND };
                stat_row(ui, doc, spec, unit, limits);
                unit_switch(ui, rpm, models.actions);
            } else {
                stat_row(ui, doc, spec, PLAIN, limits);
            }
            let note = projectile::link_note(doc, projectile::Card::Firepower, spec.key, limits);
            projectile::link_row(ui, note);
        }
    });
    card(ui, text::projectile_card(), |ui| {
        projectile::rows(ui, doc, limits, game_version, models)
    });
    if doc.projectile_kind() == Some(ProjectileKind::Missile) {
        card(ui, text::lock_card(), |ui| {
            lock::rows(ui, doc, limits, game_version)
        });
    }
    card(ui, text::ammo(), |ui| {
        stat_rows(ui, doc, Group::Ammo, limits)
    });
    card(ui, text::calibre(), |ui| calibre_row(ui, doc));
}

/// How it handles and sounds.
fn feel_cards(
    ui: &mut egui::Ui,
    open: &mut Open,
    limits: Option<&Limits>,
    playing: Option<&str>,
    has_model: bool,
    actions: &mut Vec<Action>,
) {
    let doc = &mut open.doc;
    card(ui, text::handling(), |ui| {
        stat_rows(ui, doc, Group::Handling, limits)
    });
    card(ui, text::fire_control_card(), |ui| {
        fire_control(ui, doc, limits, has_model, actions)
    });
    if SHOW_POSITIONING && doc.two_hand() {
        card(ui, text::positioning_card(), |ui| positioning(ui, doc));
    }
    card(ui, text::sounds_card(), |ui| {
        sounds(ui, open, limits, playing, actions)
    });
}

/// The bar's model button, on a page with a form.
#[derive(Clone, Copy)]
enum Preview {
    Model { shown: bool },
    Scene,
}

fn bar(
    ui: &mut egui::Ui,
    open: &Open,
    manifest_dirty: bool,
    preview: Option<Preview>,
    actions: &mut Vec<Action>,
) -> f32 {
    let dirty = open.dirty() || manifest_dirty;
    let pal = Palette::of(ui);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .inner_margin(egui::Margin::symmetric(16, 8))
        .stroke(Stroke::new(1.0, pal.line));
    let bar = egui::Panel::bottom("editor_bar")
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if widgets::primary_button(ui, text::save(), dirty)
                    .on_hover_text(text::save_item_hover())
                    .clicked()
                {
                    actions.push(Action::SaveItem);
                }
                if ui
                    .add_enabled(dirty, egui::Button::new(text::discard()))
                    .clicked()
                {
                    actions.push(Action::DiscardItem);
                }
                if let Some(preview) = preview {
                    ui.separator();
                    match preview {
                        Preview::Model { shown } => {
                            if ui.selectable_label(shown, text::preview_model()).clicked() {
                                actions.push(Action::ShowModel(!shown));
                            }
                        }
                        Preview::Scene => {
                            let button = egui::Button::new(text::preview_model());
                            ui.add_enabled(false, button)
                                .on_disabled_hover_text(text::preview_glb_only());
                        }
                    }
                }
                let fits = ui.available_width() >= restore_buttons_width(ui, open);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if fits {
                        restore_buttons(ui, open, actions);
                    } else {
                        ui.menu_button("…", |ui| restore_buttons(ui, open, actions));
                    }
                });
            });
        });
    bar.response.rect.top()
}

/// The width `restore_buttons` takes.
fn restore_buttons_width(ui: &egui::Ui, open: &Open) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = |label: &str| {
        let galley =
            ui.painter()
                .layout_no_wrap(label.to_owned(), font.clone(), egui::Color32::WHITE);
        galley.size().x
    };
    let spacing = ui.spacing();
    let padding = spacing.button_padding.x * 2.0;
    let buttons = width(text::overwrite_defaults()) + width(text::restore()) + padding * 2.0;
    let note = if matches!(open.backup, Backup::Edited { .. }) {
        width(text::edited_by_you()) + spacing.item_spacing.x
    } else {
        0.0
    };
    buttons + spacing.item_spacing.x + note
}

/// Restore original and Overwrite defaults, in the caller's layout.
fn restore_buttons(ui: &mut egui::Ui, open: &Open, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let edited = matches!(open.backup, Backup::Edited { .. });
    if ui
        .add_enabled(
            edited || open.dirty(),
            egui::Button::new(text::overwrite_defaults()),
        )
        .on_hover_text(text::overwrite_hover())
        .clicked()
    {
        actions.push(Action::AskOverwrite);
    }
    if ui
        .add_enabled(edited, egui::Button::new(text::restore()))
        .on_hover_text(text::restore_hover())
        .clicked()
    {
        actions.push(Action::AskRestore);
    }
    if edited {
        ui.label(RichText::new(text::edited_by_you()).color(pal.dim));
    }
}

/// The "are you sure" dialog for Restore original, Overwrite defaults and Remove; Escape or a
/// click outside cancels.
pub fn confirm_dialog(app: &App, confirm: Confirm, root: &egui::Ui, actions: &mut Vec<Action>) {
    let Some(item) = &app.editor.selected else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("confirm_item"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let name = item_name(app, item);
            let (title, warning, yes, action) = match confirm {
                Confirm::Restore => (
                    text::restore_item_q(name),
                    text::restore_warning(),
                    text::restore(),
                    Action::RestoreItem,
                ),
                Confirm::Remove => (
                    text::remove_file_q(&item.rel),
                    text::remove_file_warning(),
                    text::remove(),
                    Action::RemoveItem,
                ),
                Confirm::Overwrite => (
                    text::overwrite_q(name),
                    text::overwrite_warning(),
                    text::overwrite_defaults(),
                    Action::OverwriteDefaults,
                ),
            };
            ui.label(RichText::new(title).size(17.0).strong());
            ui.label(warning);
            ui.label(RichText::new(text::cannot_be_undone()).color(pal.danger));
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirmed = egui::Button::new(RichText::new(yes).color(pal.panel).strong())
                    .fill(pal.danger)
                    .min_size(vec2(0.0, 28.0));
                if ui.add(confirmed).clicked() {
                    actions.push(action);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelConfirm);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelConfirm);
    }
}

/// The dialog that names a new mod; Escape or a click outside cancels.
pub fn new_mod_dialog(app: &mut App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let Some(name) = &mut app.new_mod else {
        return;
    };
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("new_mod"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(380.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(text::new_mod_title()).size(17.0).strong());
            ui.add(
                egui::TextEdit::singleline(name)
                    .hint_text(text::mod_name())
                    .char_limit(MOD_NAME_CHARS)
                    .desired_width(f32::INFINITY),
            )
            .request_focus();
            let id = app.session.store.new_id(name, &app.mods);
            let line = match &id {
                Ok(id) => text::mod_id(id),
                Err(why) => why.to_string(),
            };
            ui.label(RichText::new(line).color(pal.dim));
            let entered = ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let ok = widgets::primary_button(ui, text::create(), id.is_ok()).clicked();
                if ok || (entered && id.is_ok()) {
                    actions.push(Action::ConfirmNewMod);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelNewMod);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelNewMod);
    }
}

const MOD_NAME_CHARS: usize = 64;

pub(super) fn note(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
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
            // The cards sit in justified columns, which would stretch the title.
            let title = RichText::new(title)
                .size(10.5)
                .color(pal.dim)
                .extra_letter_spacing(1.6);
            ui.vertical(|ui| ui.add(egui::Label::new(title).truncate()));
            contents(ui);
        });
}

fn header(
    ui: &mut egui::Ui,
    open: &mut Open,
    item: &ItemRef,
    mod_name: &str,
    limits: Option<&Limits>,
) {
    let name_chars = limits.map_or(usize::MAX, |l| l.name_chars);
    text_row(ui, &mut open.doc, "name", |edit| {
        edit.hint_text(text::name_hint())
            .char_limit(name_chars)
            .font(FontId::proportional(20.0))
    });
    text_row(ui, &mut open.doc, "about", |edit| {
        edit.hint_text(text::about_hint())
    });
    file_line(ui, item, mod_name);
}

/// A text box for `key`, as wide as the page leaves it.
fn text_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    key: &str,
    style: impl FnOnce(egui::TextEdit) -> egui::TextEdit,
) {
    ui.horizontal(|ui| {
        let mut typed = doc.text(key).to_owned();
        let width = if doc.is_patch() {
            (ui.available_width() - PATCH_NOTE_W).max(120.0)
        } else {
            f32::INFINITY
        };
        let edit = style(egui::TextEdit::singleline(&mut typed)).desired_width(width);
        if ui.add(edit).changed() {
            doc.set_text(key, &typed);
        }
        if !doc.is_patch() {
            return;
        }
        let games = doc.game_value(&[key]).and_then(Value::as_str);
        if row_end(ui, doc, &[key], games.map(str::to_owned)) {
            doc.reset(&[key]);
        }
    });
}

/// Which mod the item is in, and where in it.
fn file_line(ui: &mut egui::Ui, item: &ItemRef, mod_name: &str) {
    let pal = Palette::of(ui);
    ui.label(
        RichText::new(format!("{mod_name}  ·  {}", item.rel))
            .monospace()
            .size(11.5)
            .color(pal.dim),
    );
}

/// The fields of mod.json, over what is saved in it. Returns whether `edit` changed.
fn manifest_fields(
    ui: &mut egui::Ui,
    saved: &ModManifest,
    mods: &[&ModManifest],
    edit: &mut ManifestEdit,
) -> bool {
    ui.horizontal_wrapped(|ui| {
        let mut author = edit.author.as_ref().unwrap_or(&saved.author).clone();
        let authored = author_field(ui, &mut author);
        if authored {
            edit.author = (author != saved.author).then_some(author);
        }
        ui.add_space(8.0);
        let mut listed = edit.requires.as_ref().unwrap_or(&saved.requires).clone();
        let needed = needs::show(ui, &saved.id, mods, &mut listed);
        if needed {
            edit.requires = (listed != saved.requires).then_some(listed);
        }
        authored || needed
    })
    .inner
}

/// Returns whether the author was typed in.
fn author_field(ui: &mut egui::Ui, author: &mut String) -> bool {
    ui.label(text::author());
    let edit = egui::TextEdit::singleline(author)
        .hint_text(text::author_hint())
        .desired_width(260.0);
    ui.add(edit).on_hover_text(text::author_hover()).changed()
}

/// What the numbers add up to, with the game's limits applied.
fn summary(ui: &mut egui::Ui, doc: &Document, limits: Option<&Limits>) {
    let pal = Palette::of(ui);
    let value = |key| doc.effective(key, limits);
    let shot = value("dmg").zip(value("pellets")).map(|(d, p)| d * p);
    let rate = value("rate");
    let per_second = shot.zip(rate).map(|(s, r)| s * r);
    let or_dash = |v: Option<String>| v.unwrap_or_else(|| "—".to_owned());
    ui.columns(4, |columns| {
        score_card(&mut columns[3], doc, Kind::Gun, limits);
        for (ui, (label, value)) in columns.iter_mut().zip([
            (
                text::rounds_a_minute(),
                or_dash(rate.map(|r| trimmed(r * 60.0, 0))),
            ),
            (
                text::damage_per_shot(),
                or_dash(shot.map(|s| format!("{s:.1}"))),
            ),
            (
                text::damage_per_second(),
                or_dash(per_second.map(|d| format!("{d:.0}"))),
            ),
        ]) {
            card(ui, label, |ui| {
                ui.label(RichText::new(value).monospace().size(20.0).color(pal.text));
            });
        }
    });
}

/// Grey for weak and green for stock-like, then through orange to red at overpowered.
fn score_color(score: f64, pal: Palette) -> egui::Color32 {
    let along = |from: f64, to: f64| ((score - from) / (to - from)).clamp(0.0, 1.0) as f32;
    match Band::of(score) {
        Band::Weak => pal.dim,
        _ if score <= 7.5 => pal.accent.lerp_to_gamma(pal.warn, along(6.0, 7.5)),
        _ => pal.warn.lerp_to_gamma(pal.danger, along(7.5, 9.0)),
    }
}

/// The balance score, coloured by how strong it is, with its band's name on hover.
fn score_card(ui: &mut egui::Ui, doc: &Document, kind: Kind, limits: Option<&Limits>) {
    let pal = Palette::of(ui);
    let score = score::score(doc, kind, limits);
    let (value, color, hover) = match score {
        Some(score) => {
            let band = match Band::of(score) {
                Band::Weak => text::band_weak(),
                Band::Stock => text::band_stock(),
                Band::Strong => text::band_strong(),
                Band::VeryStrong => text::band_very_strong(),
                Band::Overpowered => text::band_overpowered(),
            };
            let color = score_color(score, pal);
            let hover = format!("{band}. {}", text::score_help());
            (format!("{score:.1}"), color, hover)
        }
        None => ("—".to_owned(), pal.text, text::score_help().to_owned()),
    };
    card(ui, text::balance_score(), |ui| {
        ui.label(RichText::new(value).monospace().size(20.0).color(color))
            .on_hover_text(hover);
    });
}

/// A slider and a box for one number, then Reset or "default".
struct SliderRow {
    label: &'static str,
    help: &'static str,
    range: RangeInclusive<f64>,
    decimals: usize,
    suffix: &'static str,
}

impl SliderRow {
    /// Returns a newly picked value, and whether Reset was clicked. A value out of range stays
    /// as it is until it is changed.
    fn show(self, ui: &mut egui::Ui, mut value: f64, set: bool) -> (Option<f64>, bool) {
        ui.horizontal(|ui| {
            label_cell(ui, SLIDER_LABEL_W, self.label).on_hover_text(self.help);
            ui.spacing_mut().slider_width =
                (ui.available_width() - VALUE_W - NOTE_W / 2.0 - 24.0).max(60.0);
            let slider = egui::Slider::new(&mut value, self.range.clone())
                .show_value(false)
                .trailing_fill(true)
                .clamping(egui::SliderClamping::Edits)
                .max_decimals(self.decimals);
            let slid = ui.add(slider).changed();
            let span = self.range.end() - self.range.start();
            let drag = egui::DragValue::new(&mut value)
                .range(self.range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(self.decimals)
                .speed(span / 400.0)
                .suffix(self.suffix);
            let typed = ui
                .add_sized(vec2(VALUE_W, 20.0), drag)
                .on_hover_text(self.help)
                .changed();
            let reset = reset_or_default(ui, set);
            ((slid || typed).then_some(value), reset)
        })
        .inner
    }
}

fn row_label(ui: &mut egui::Ui, text: &str, help: &str) {
    label_cell(ui, ROW_LABEL_W, text).on_hover_text(help);
}

fn label_cell(ui: &mut egui::Ui, width: f32, text: &str) -> egui::Response {
    let pal = Palette::of(ui);
    column_label(ui, width, text, 13.0, pal.text, 0.0)
}

/// Text in the label column of the stat rows. A long one takes a second line.
fn column_label(
    ui: &mut egui::Ui,
    width: f32,
    text: &str,
    size: f32,
    color: egui::Color32,
    indent: f32,
) -> egui::Response {
    let galley = ui.painter().layout(
        text.to_owned(),
        FontId::proportional(size),
        color,
        width - indent,
    );
    let height = galley.size().y.max(20.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(rect.left() + indent, top), galley, color);
    // Painted text is not otherwise known to screen readers.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    resp
}

/// The room to keep after a stat's value. Some languages need more than `NOTE_W` for the widest
/// "uses" note and the Reset button.
fn note_width(ui: &egui::Ui, doc: &Document) -> f32 {
    let width = |text: String, size: f32| {
        let font = FontId::proportional(size);
        let galley = ui
            .painter()
            .layout_no_wrap(text, font, egui::Color32::WHITE);
        galley.size().x
    };
    let button = egui::TextStyle::Button.resolve(ui.style()).size;
    let reset = width(text::reset().to_owned(), button) + 2.0 * ui.spacing().button_padding.x;
    let least = if doc.is_patch() { PATCH_NOTE_W } else { NOTE_W };
    (width(text::uses("5000"), 12.0) + ui.spacing().item_spacing.x + reset).max(least)
}

/// The end of a row: a Reset button when the file sets the value, else "default".
/// Returns whether Reset was clicked.
fn reset_or_default(ui: &mut egui::Ui, set: bool) -> bool {
    let pal = Palette::of(ui);
    if set {
        return ui
            .small_button(text::reset())
            .on_hover_text(text::reset_hover())
            .clicked();
    }
    ui.label(
        RichText::new(text::default_value())
            .color(pal.faint)
            .size(12.0),
    );
    false
}

/// The end of a row. A whole file's row has Reset or "default"; a patch's row has the game's
/// value, with `None` for one the game's file leaves out, and Reset once the patch changes it.
/// Returns whether Reset was clicked.
fn row_end(ui: &mut egui::Ui, doc: &Document, path: &[&str], games: Option<String>) -> bool {
    let set = doc.is_set(path);
    if !doc.is_patch() {
        return reset_or_default(ui, set);
    }
    let pal = Palette::of(ui);
    let full = games.unwrap_or_else(|| text::default_value().to_owned());
    let short = match full.char_indices().nth(GAME_VALUE_CHARS) {
        Some((end, _)) => format!("{}…", &full[..end]),
        None => full.clone(),
    };
    let shown = RichText::new(text::game_value(&short))
        .color(pal.faint)
        .size(12.0);
    ui.label(shown).on_hover_text(full);
    set && ui
        .small_button(text::reset())
        .on_hover_text(text::reset_hover())
        .clicked()
}

/// A number or a word of a game file, as a row shows it.
fn shown_value(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => n
            .as_f64()
            .map(|n| trimmed(n, usize::from(POINT_DECIMALS) + 2)),
        Value::Array(list) => Some(
            list.iter()
                .filter_map(shown_value)
                .collect::<Vec<_>>()
                .join(", "),
        ),
        _ => None,
    }
}

fn game_shown(doc: &Document, path: &[&str]) -> Option<String> {
    doc.game_value(path).and_then(shown_value)
}

fn stat_rows(ui: &mut egui::Ui, doc: &mut Document, group: Group, limits: Option<&Limits>) {
    for spec in STATS.iter().filter(|s| s.group == group) {
        stat_row(ui, doc, spec, PLAIN, limits);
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

fn stat_row(
    ui: &mut egui::Ui,
    doc: &mut Document,
    spec: &StatSpec,
    unit: Unit,
    limits: Option<&Limits>,
) {
    let Some(limit) = limits.map(|l| l.stat(spec.key)) else {
        return unchecked_row(ui, doc, spec, unit);
    };
    let pal = Palette::of(ui);
    let set = doc.stat(spec.key);
    let default = limit.default_for(doc.two_hand()) * unit.scale;
    let (min, max) = (limit.min * unit.scale, limit.max * unit.scale);
    let mut value = set.map_or(default, |v| v * unit.scale);
    let range = min..=max;
    // In rounds a minute a whole number is exact enough; otherwise the box shows all it holds.
    let decimals = if unit.scale == 1.0 {
        usize::from(spec.decimals)
    } else {
        0
    };
    let games = doc.game_value(&["stats", spec.key]).and_then(Value::as_f64);
    let games = trimmed(
        games.map_or(default, |v| v * unit.scale),
        usize::from(spec.decimals),
    );
    let help = text::stat_help(
        if unit.scale == 1.0 {
            (spec.help)()
        } else {
            text::rounds_a_minute_help()
        },
        min,
        max,
        default,
    );
    ui.horizontal(|ui| {
        row_label(ui, (spec.label)(), &help);
        ui.spacing_mut().slider_width =
            (ui.available_width() - VALUE_W - note_width(ui, doc) - 24.0).max(SLIDER_MIN_W);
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
            doc.drop_default(&["stats", spec.key], |two_hand| limit.default_for(two_hand));
        }
        // Said in the row, so that nothing moves when it appears.
        let asked = doc
            .stat(spec.key)
            .unwrap_or(limit.default_for(doc.two_hand()));
        if let Some(used) = doc.effective(spec.key, limits)
            && used != asked
        {
            let places = match (spec.key, unit.scale == 1.0) {
                ("rate", true) => 1,
                (_, true) => usize::from(spec.decimals),
                (_, false) => 0,
            };
            ui.label(
                RichText::new(text::uses(&trimmed(used * unit.scale, places)))
                    .color(pal.warn)
                    .size(12.0),
            )
            .on_hover_text(limit_reason(spec, unit, limits));
        }
        if row_end(ui, doc, &["stats", spec.key], Some(games)) {
            doc.reset(&["stats", spec.key]);
        }
    });
}

/// A stat without the kit: any number can be typed, and nothing is said about ranges or defaults.
fn unchecked_row(ui: &mut egui::Ui, doc: &mut Document, spec: &StatSpec, unit: Unit) {
    let set = doc.stat(spec.key);
    let help = if unit.scale == 1.0 {
        (spec.help)()
    } else {
        text::rounds_a_minute_help()
    };
    let decimals = if unit.scale == 1.0 {
        usize::from(spec.decimals)
    } else {
        0
    };
    ui.horizontal(|ui| {
        row_label(ui, (spec.label)(), help);
        let mut value = set.map_or(0.0, |v| v * unit.scale);
        let speed = (value * 0.01).max(0.1f64.powi(spec.decimals.into()));
        ui.spacing_mut().slider_width =
            (ui.available_width() - VALUE_W - note_width(ui, doc) - 24.0).max(SLIDER_MIN_W);
        let (min, max) = spec.slider;
        let slider = egui::Slider::new(&mut value, min * unit.scale..=max * unit.scale)
            .show_value(false)
            .trailing_fill(true)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(unit.step.map_or(decimals, usize::from));
        let slid = ui.add(slider).changed();
        let mut drag = egui::DragValue::new(&mut value)
            .range(0.0..=f64::MAX)
            .clamp_existing_to_range(false)
            .max_decimals(decimals)
            .speed(speed)
            .suffix(unit.suffix);
        if set.is_none() {
            drag = drag
                .custom_formatter(|_, _| "—".to_owned())
                .custom_parser(|typed| typed.trim().parse().ok());
        }
        let typed = ui
            .add_sized(vec2(VALUE_W, 20.0), drag)
            .on_hover_text(help)
            .changed();
        if slid || typed {
            doc.set_stat(spec, Some(value / unit.scale));
        }
        let games = doc.game_value(&["stats", spec.key]).and_then(Value::as_f64);
        let games = games.map(|v| trimmed(v * unit.scale, usize::from(spec.decimals)));
        if row_end(ui, doc, &["stats", spec.key], games) {
            doc.reset(&["stats", spec.key]);
        }
    });
}

/// Why the game will use another number than the file's.
fn limit_reason(spec: &StatSpec, unit: Unit, limits: Option<&Limits>) -> String {
    match (spec.key, limits) {
        ("rate", Some(l)) => {
            let rate = l.stat("rate");
            let text = if unit.scale == 1.0 {
                text::limit_rate
            } else {
                text::limit_rpm
            };
            text(
                rate.min * unit.scale,
                rate.max * unit.scale,
                l.projectiles_per_second * unit.scale,
            )
        }
        _ => text::outside_range().to_owned(),
    }
}

/// Under the fire rate: which unit its slider and box take.
fn unit_switch(ui: &mut egui::Ui, rpm: bool, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let help = text::input_unit_hover();
    ui.horizontal(|ui| {
        column_label(ui, ROW_LABEL_W, text::input_unit(), 12.0, pal.dim, 12.0).on_hover_text(help);
        if let Some(choice) = either_or(ui, rpm, [text::per_second(), "RPM"]) {
            actions.push(Action::SetRpm(choice));
        }
    });
}

/// Two choices inside one outline, so they read as a single either-or control. Returns the
/// newly picked one, where `true` is the second.
fn either_or(ui: &mut egui::Ui, second: bool, labels: [&str; 2]) -> Option<bool> {
    one_of(ui, Some(usize::from(second)), labels).map(|picked| picked == 1)
}

/// `either_or` for any number of choices, with `None` for none of them on.
fn one_of<'a>(
    ui: &mut egui::Ui,
    on: Option<usize>,
    labels: impl IntoIterator<Item = &'a str>,
) -> Option<usize> {
    let pal = Palette::of(ui);
    let mut picked = None;
    egui::Frame::new()
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(4)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (choice, label) in labels.into_iter().enumerate() {
                let text = RichText::new(label).size(12.0);
                if ui.selectable_label(on == Some(choice), text).clicked() && on != Some(choice) {
                    picked = Some(choice);
                }
            }
        });
    picked
}

/// Above the cards, since it changes what every number left alone defaults to.
fn hands(ui: &mut egui::Ui, doc: &mut Document, needs_hold_points: bool) {
    let pal = Palette::of(ui);
    ui.horizontal_wrapped(|ui| {
        ui.label(text::held_with());
        if let Some(two) = either_or(ui, doc.two_hand(), [text::one_hand(), text::two_hands()]) {
            doc.set_two_hand(two);
        }
        let note = if doc.two_hand() {
            text::two_hand_note()
        } else {
            text::one_hand_note()
        };
        ui.label(RichText::new(note).color(pal.faint).size(12.0));
        if doc.is_patch() {
            let path = ["points", "two_hand"];
            let games = doc.game_value(&path).and_then(Value::as_bool);
            let games = if games.unwrap_or(false) {
                text::two_hands()
            } else {
                text::one_hand()
            };
            if row_end(ui, doc, &path, Some(games.to_owned())) {
                doc.reset(&path);
            }
        }
    });
    if needs_hold_points && doc.two_hand() && !doc.places_second_hand() {
        let text = text::no_second_hand();
        ui.label(RichText::new(text).color(pal.warn).size(12.0));
    }
}

/// The calibre the LORE HUD shows for the gun.
fn calibre_row(ui: &mut egui::Ui, doc: &mut Document) {
    let set = doc.calibre();
    ui.horizontal(|ui| {
        row_label(ui, text::calibre(), text::calibre_help());
        let mut typed = set.clone().unwrap_or_default();
        let edit = egui::TextEdit::singleline(&mut typed)
            .char_limit(CALIBRE_CHARS)
            .hint_text("36")
            .desired_width(VALUE_W);
        if ui.add(edit).on_hover_text(text::calibre_help()).changed() {
            doc.set_calibre(&typed);
        }
        if row_end(ui, doc, &["calibre"], game_shown(doc, &["calibre"])) {
            doc.reset(&["calibre"]);
        }
    });
}

/// The hold points of a two-handed gun, a row of x, y and z each.
fn positioning(ui: &mut egui::Ui, doc: &mut Document) {
    let pal = Palette::of(ui);
    ui.label(
        RichText::new(text::positioning_note())
            .color(pal.faint)
            .size(12.0),
    );
    for spec in HOLD_POINTS {
        let set = doc.point(spec.key);
        ui.horizontal_wrapped(|ui| {
            row_label(ui, (spec.label)(), (spec.help)());
            let mut point = set.unwrap_or(spec.start);
            let mut changed = false;
            for (axis, name) in point.iter_mut().zip(["x ", "y ", "z "]) {
                let mut drag = egui::DragValue::new(axis)
                    .range(-50.0..=50.0)
                    .max_decimals(usize::from(POINT_DECIMALS))
                    .speed(0.02)
                    .prefix(name);
                if set.is_none() {
                    drag = drag
                        .custom_formatter(|_, _| "—".to_owned())
                        .custom_parser(|typed| typed.trim().parse().ok());
                }
                changed |= ui
                    .add_sized(vec2(POINT_W, 20.0), drag)
                    .on_hover_text((spec.help)())
                    .changed();
            }
            if changed {
                doc.set_point(spec.key, Some(point));
            }
            let path = ["points", spec.key];
            if row_end(ui, doc, &path, game_shown(doc, &path)) {
                doc.reset(&path);
            }
        });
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

fn fire_control(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    has_model: bool,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        row_label(ui, text::fire_selector(), text::fire_selector_help());
        let set = doc.modes();
        let mut on = set.clone().unwrap_or_else(|| doc.default_modes(limits));
        let known = limits.map_or_else(|| MODES.map(str::to_owned).to_vec(), |l| l.modes.clone());
        for mode in &known {
            let had = on.contains(mode);
            if ui.selectable_label(had, mode).clicked() {
                if !had {
                    on.push(mode.clone());
                } else if on.len() > 1 {
                    on.retain(|m| m != mode);
                }
                on.sort_by_key(|m| known.iter().position(|k| k == m));
                doc.set_modes(Some(on.clone()));
                doc.drop_default(&["modes"], |two_hand| {
                    Document::default_modes_for(two_hand, limits)
                });
            }
        }
        let games =
            game_shown(doc, &["modes"]).unwrap_or_else(|| doc.default_modes(limits).join(", "));
        if row_end(ui, doc, &["modes"], Some(games)) {
            doc.reset(&["modes"]);
        }
    });
    if doc.two_hand() {
        ui.horizontal_wrapped(|ui| {
            row_label(ui, text::scope_zoom(), text::scope_help());
            let set = doc.scope();
            let mut levels = set.clone().unwrap_or_default();
            let mut changed = false;
            let mut remove = None;
            let range = limits.map_or(0.0..=f64::MAX, |l| l.scope.clone());
            let most = limits.map_or(usize::MAX, |l| l.scope_levels);
            for (i, level) in levels.iter_mut().enumerate() {
                let drag = egui::DragValue::new(level)
                    .range(range.clone())
                    .clamp_existing_to_range(false)
                    .max_decimals(1)
                    .speed(0.1)
                    .suffix("×");
                changed |= ui.add(drag).changed();
                if widgets::cross_button(ui, 20.0, text::remove()).clicked() {
                    remove = Some(i);
                }
            }
            if let Some(i) = remove {
                levels.remove(i);
                changed = true;
            }
            if levels.len() < most && ui.button(text::add_level()).clicked() {
                let next = levels.last().map_or(5.0, |l| l * 2.0);
                levels.push(next.min(*range.end()));
                changed = true;
            }
            if changed {
                doc.set_scope((!levels.is_empty()).then_some(levels));
            }
            if row_end(ui, doc, &["scope"], game_shown(doc, &["scope"])) {
                doc.reset(&["scope"]);
            }
        });
    }
    alternate_fire(ui, doc, limits, has_model, actions);
}

/// Alternate fire on G. The game gives it to a gun only when `points.muzzle2` exists.
fn alternate_fire(
    ui: &mut egui::Ui,
    doc: &mut Document,
    limits: Option<&Limits>,
    has_model: bool,
    actions: &mut Vec<Action>,
) {
    let set = doc.point(equipment::MUZZLE2);
    ui.horizontal_wrapped(|ui| {
        let mut on = set.is_some();
        if ui
            .checkbox(&mut on, text::alternate_fire())
            .on_hover_text(text::alternate_fire_help())
            .changed()
        {
            if on {
                let point = doc.default_muzzle2();
                doc.set_point(equipment::MUZZLE2, Some(point));
            } else {
                doc.set_point(equipment::MUZZLE2, None);
            }
        }
        let path = ["points", equipment::MUZZLE2];
        if row_end(ui, doc, &path, game_shown(doc, &path)) {
            doc.reset(&path);
        }
    });
    let Some(set) = doc.point(equipment::MUZZLE2) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        row_label(
            ui,
            text::alternate_fire_point(),
            text::alternate_fire_point_help(),
        );
        let mut point = set;
        let mut changed = false;
        let height = ui.spacing().interact_size.y;
        let range = Limits::point_range(limits);
        for (i, axis) in point.iter_mut().enumerate() {
            let drag = egui::DragValue::new(axis)
                .range(range.clone())
                .clamp_existing_to_range(false)
                .max_decimals(usize::from(POINT_DECIMALS))
                .speed(0.02)
                .prefix(["x ", "y ", "z "][i]);
            changed |= ui.add_sized(vec2(POINT_W, height), drag).changed();
        }
        if changed {
            doc.set_point(equipment::MUZZLE2, Some(point));
        }
        if ui
            .add_enabled(has_model, egui::Button::new(text::adjust_in_3d()))
            .on_hover_text(text::adjust_in_3d_help())
            .on_disabled_hover_text(text::no_model_file())
            .clicked()
        {
            actions.push(Action::AdjustCannonPoint);
        }
    });
}

fn sounds(
    ui: &mut egui::Ui,
    open: &mut Open,
    limits: Option<&Limits>,
    playing: Option<&str>,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    for (key, label, help) in [
        ("fire", text::sound_fire(), text::sound_fire_help()),
        ("reload", text::sound_reload(), text::sound_reload_help()),
    ] {
        let sound = open.doc.sound(key).map(str::to_owned);
        let unsaved = sound
            .as_deref()
            .and_then(|s| s.strip_prefix("res://"))
            .is_some_and(|rel| open.files.contains_key(rel));
        ui.horizontal_wrapped(|ui| {
            row_label(ui, label, help);
            let shown = match sound.as_deref() {
                None => text::games_own(),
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
            let menu = ui.menu_button(short.to_string(), |ui| {
                if ui.button(text::games_own()).clicked() {
                    open.doc.set_sound(key, "");
                    ui.close();
                }
                // The kit is what names them.
                let built_in = limits.map_or(&[][..], |l| &l.sounds);
                if !built_in.is_empty() {
                    ui.separator();
                }
                for name in built_in {
                    if ui.button(name).clicked() {
                        open.doc.set_sound(key, name);
                        ui.close();
                    }
                }
            });
            if let Some(full) = &sound {
                let when = if unsaved { text::copied_on_save() } else { "" };
                menu.response.on_hover_text(format!("{full}{when}"));
            }
            let on = playing == Some(key);
            let file = sound.as_deref().is_some_and(|s| s.starts_with("res://"));
            let label = if on { text::stop() } else { text::play() };
            if ui
                .add_enabled(file, egui::Button::new(label))
                .on_disabled_hover_text(text::cant_play_games_own())
                .clicked()
            {
                actions.push(if on {
                    Action::StopSound
                } else {
                    Action::PlaySound(key)
                });
            }
            if ui
                .button(text::choose_file())
                .on_hover_text(text::choose_file_hover())
                .clicked()
            {
                actions.push(Action::PickSound(key));
            }
            let path = ["sounds", key];
            let games = open.doc.game_value(&path).and_then(Value::as_str);
            let games = games.map_or(text::games_own(), |s| s.rsplit('/').next().unwrap_or(s));
            if row_end(ui, &open.doc, &path, Some(games.to_owned())) {
                open.doc.reset(&path);
            }
        });
    }
    ui.label(
        RichText::new(if limits.is_some() {
            text::sounds_note()
        } else {
            text::sounds_note_own()
        })
        .color(pal.faint)
        .size(12.0),
    );
}

fn style_label(style: &str) -> &str {
    match style {
        "plates" => text::style_plates(),
        "edged" => text::style_edged(),
        other => other,
    }
}

fn shield(ui: &mut egui::Ui, doc: &mut Document, limits: Option<&Limits>) {
    let style = doc.text("style").to_owned();
    ui.horizontal(|ui| {
        row_label(ui, text::style(), text::style_help());
        let choices =
            limits.map_or_else(|| STYLES.map(str::to_owned).to_vec(), |l| l.styles.clone());
        for choice in &choices {
            let label = style_label(choice);
            if ui.selectable_label(&style == choice, label).clicked() {
                doc.set_text("style", choice);
            }
        }
        if doc.is_patch() {
            let games = game_shown(doc, &["style"]).map(|s| style_label(&s).to_owned());
            if row_end(ui, doc, &["style"], games) {
                doc.reset(&["style"]);
            }
        }
    });
    ui.add_enabled_ui(style != "edged", |ui| {
        ui.horizontal(|ui| {
            let help = limits.map_or(text::plates_help().to_owned(), |l| {
                text::plates_range(*l.plates.start(), *l.plates.end())
            });
            row_label(ui, text::plates(), &help);
            let default = limits.map_or(0, |l| l.plates_default);
            let mut plates = doc.integer("plates").unwrap_or(default);
            let drag = egui::DragValue::new(&mut plates)
                .range(limits.map_or(0..=i64::MAX, |l| l.plates.clone()))
                .clamp_existing_to_range(false)
                .speed(0.1);
            if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
                doc.set_integer("plates", plates);
                if let Some(l) = limits {
                    doc.drop_default(&["plates"], |_| l.plates_default);
                }
            }
            if doc.is_patch() {
                let games = game_shown(doc, &["plates"])
                    .or_else(|| limits.map(|l| l.plates_default.to_string()));
                if row_end(ui, doc, &["plates"], games) {
                    doc.reset(&["plates"]);
                }
            }
        });
    });
    ui.horizontal(|ui| {
        row_label(ui, text::block_lift(), text::block_lift_help());
        let mut lift = doc.float("block_lift").unwrap_or(0.0);
        let range = limits
            .and_then(|l| l.block_lift.clone())
            .unwrap_or(f64::MIN..=f64::MAX);
        let drag = egui::DragValue::new(&mut lift)
            .range(range)
            .clamp_existing_to_range(false)
            .max_decimals(2)
            .speed(0.02)
            .suffix(" m");
        if ui.add_sized(vec2(VALUE_W, 20.0), drag).changed() {
            doc.set_float("block_lift", lift);
        }
        if doc.is_patch() {
            let games = game_shown(doc, &["block_lift"]);
            if row_end(ui, doc, &["block_lift"], games) {
                doc.reset(&["block_lift"]);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndiv_mod_manager::store::Store;

    fn doc(name: &str) -> Document {
        Document::parse(format!(r#"{{"name":"{name}"}}"#).as_bytes()).unwrap()
    }

    fn draft(name: &str) -> Draft {
        Draft {
            doc: doc(name),
            files: PendingFiles::new(),
            turns: Turns::new(),
            edit: ManifestEdit::default(),
            locks: Locks::new(),
        }
    }

    fn authored(author: &str) -> ManifestEdit {
        ManifestEdit {
            author: Some(author.into()),
            ..Default::default()
        }
    }

    fn item() -> ItemRef {
        ItemRef {
            mod_id: "m".into(),
            kind: Kind::Gun,
            rel: "data/equipment/guns/g.json".into(),
        }
    }

    fn scanned(root: &Path, files: &[(&str, &str)]) -> Vec<StoreMod> {
        for (rel, text) in files {
            let path = root.join("m").join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let manifest = r#"{"id":"m","name":"M","version":"1"}"#;
        std::fs::write(root.join("m/mod.json"), manifest).unwrap();
        Store::new(root).scan().unwrap().mods
    }

    const RACK: &str = "data/equipment/racks/r.json";
    const F4_PATCH: &str = "patches/m/data/tsf_stats/f4.json";

    #[test]
    fn a_patch_is_named_after_what_it_changes() {
        let t = tempfile::tempdir().unwrap();
        let mods = scanned(
            t.path(),
            &[
                (RACK, r#"{"name":"MSL RACK","model":"res://a.glb"}"#),
                (F4_PATCH, r#"{"name":"Not the machine"}"#),
                ("patches/m/data/wardrobe.json", "{}"),
                ("patches/m/data/beta_kinds.json", "{}"),
            ],
        );
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);
        let items = pane.items.clone();
        for item in &items {
            pane.select(item.clone(), &mods, &backups);
        }

        let names: Vec<&str> = items.iter().map(|i| pane.item_name(i)).collect();
        assert_eq!(
            names,
            [
                "MSL RACK",
                "TYPE-77 / F-4J GEKISHIN",
                text::beta_classes(),
                "wardrobe"
            ]
        );
    }

    #[test]
    fn a_saved_profile_is_offered_and_its_patch_has_a_form() {
        let t = tempfile::tempdir().unwrap();
        let patch = "patches/m/data/pylon_fcs.json";
        let mods = scanned(t.path(), &[(patch, r#"{"profiles":{"mk2_fcs":{}}}"#)]);
        let kit = game::modding_kit_files(t.path()).join("data/tsf_stats");
        std::fs::create_dir_all(&kit).unwrap();
        std::fs::write(kit.join("f4.json"), "{}").unwrap();
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, Some(t.path()));
        let item = pane.items[0].clone();
        pane.select(item.clone(), &mods, &backups);

        assert_eq!(pane.profiles, BTreeSet::from(["mk2_fcs".to_owned()]));
        assert_eq!(pane.item_name(&item), text::fcs_profiles_title());
        assert!(has_form(&item, &pane.get(&item).unwrap().doc));
    }

    #[test]
    fn only_a_ticked_mod_with_mounts_offers_the_racks_a_place() {
        let t = tempfile::tempdir().unwrap();
        let mounts = r#"{"pauldron_mounts":[{"side":"left"}]}"#;
        let mods = scanned(t.path(), &[(RACK, "{}"), (F4_PATCH, mounts)]);
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);

        assert!(pane.has_rack_mounts(&BTreeSet::from(["m".to_owned()])));
        assert!(!pane.has_rack_mounts(&BTreeSet::from(["other".to_owned()])));
        assert!(!pane.has_rack_mounts(&BTreeSet::new()));
    }

    #[test]
    fn a_racks_scene_model_is_not_previewed() {
        let t = tempfile::tempdir().unwrap();
        let glb = "data/equipment/racks/g.json";
        let mods = scanned(
            t.path(),
            &[
                (RACK, r#"{"model":"res://assets/a.tscn"}"#),
                (glb, r#"{"model":"res://assets/a.glb"}"#),
                ("assets/a.tscn", "x"),
                ("assets/a.glb", "x"),
            ],
        );
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);

        for item in pane.items.clone() {
            pane.select(item.clone(), &mods, &backups);
            let found = pane.model_source(&item, &mods, None).unwrap();
            assert_eq!(found.is_some(), item.rel == glb, "{}", item.rel);
        }
    }

    #[test]
    fn an_item_without_a_form_undoes_the_author_and_has_no_model() {
        let t = tempfile::tempdir().unwrap();
        let gun_patch = "patches/m/data/equipment/guns/g.json";
        let model = r#"{"model":"res://assets/a.glb"}"#;
        let mods = scanned(
            t.path(),
            &[
                ("data/tsf_stats/m.json", model),
                (gun_patch, model),
                ("assets/a.glb", "x"),
            ],
        );
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);

        for item in pane.items.clone() {
            pane.select(item.clone(), &mods, &backups);
            assert!(matches!(pane.model_source(&item, &mods, None), Ok(None)));

            let before = pane.draft(&item).unwrap();
            pane.set_edit("m", authored("me"));
            pane.record_change(&item, before);
            assert!(pane.undo(&item));
            assert_eq!(pane.manifest_edit("m"), None);
            assert!(pane.redo(&item));
            assert_eq!(pane.manifest_edit("m"), Some(&authored("me")));
            pane.discard_manifest_edit("m");
        }
    }

    #[test]
    fn a_gun_patch_has_a_form_once_the_kit_has_the_games_file() {
        let t = tempfile::tempdir().unwrap();
        let gun_patch = "patches/m/data/equipment/guns/g.json";
        let mods = scanned(t.path(), &[(gun_patch, "{}")]);
        let backups = Backups::new(t.path().join("backups"));
        let game_dir = t.path().join("game");
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, Some(&game_dir));
        let item = pane.items[0].clone();
        pane.select(item.clone(), &mods, &backups);
        assert!(!has_form(&item, &pane.get(&item).unwrap().doc));

        let kit = game::modding_kit_files(&game_dir);
        std::fs::create_dir_all(kit.join("data/equipment/guns")).unwrap();
        std::fs::create_dir_all(kit.join("assets")).unwrap();
        std::fs::write(kit.join("assets/g.glb"), "x").unwrap();
        let games = r#"{"name":"G","model":"res://assets/g.glb"}"#;
        std::fs::write(kit.join(item.target()), games).unwrap();
        pane.sync(&mods, &backups, Some(&game_dir));
        let open = pane.get(&item).unwrap();
        assert!(has_form(&item, &open.doc));
        assert_eq!(open.doc.text("name"), "G");
        assert!(!open.dirty());
        let model = pane.model_source(&item, &mods, Some(&game_dir));
        assert!(matches!(model, Ok(Some(_))));
    }

    #[test]
    fn a_custom_tsfs_model_comes_from_the_mod_and_never_the_kit() {
        let t = tempfile::tempdir().unwrap();
        let tsf = r#"{"name":"T","model":"res://assets/kit.glb"}"#;
        let mods = scanned(
            t.path(),
            &[("tsf/x/tsf.json", tsf), ("assets/kit.glb", "x")],
        );
        let game_dir = t.path().join("game");
        let kit = game::modding_kit_files(&game_dir);
        std::fs::create_dir_all(kit.join("tsf/x")).unwrap();
        std::fs::write(kit.join("tsf/x/kit.glb"), "x").unwrap();
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, Some(&game_dir));
        let item = pane.items[0].clone();
        pane.select(item.clone(), &mods, &backups);

        assert_eq!(pane.item_name(&item), "T");
        let found = pane.model_source(&item, &mods, Some(&game_dir)).unwrap();
        assert_eq!(found, None);
        std::fs::write(mods[0].path.join("tsf/x/kit.glb"), "x").unwrap();
        let found = pane.model_source(&item, &mods, Some(&game_dir)).unwrap();
        assert_eq!(
            found,
            Some(Source::File(mods[0].path.join("tsf/x/kit.glb")))
        );
    }

    #[test]
    fn a_broken_tsf_json_is_reported_and_cannot_be_edited() {
        let t = tempfile::tempdir().unwrap();
        let mods = scanned(t.path(), &[("tsf/x/tsf.json", "{")]);
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);
        let item = pane.items[0].clone();
        pane.select(item.clone(), &mods, &backups);
        assert_eq!(item.kind, Kind::Machine);
        assert!(pane.draft(&item).is_none());
    }

    #[test]
    fn undo_and_redo_walk_the_steps_and_a_new_edit_clears_redo() {
        let mut h = History::default();
        let (a, b, c) = (draft("a"), draft("b"), draft("c"));
        h.record_with(a.clone(), &b, Gesture::Other);
        h.record_with(b.clone(), &c, Gesture::Other);

        let previous = h.undo(c.clone()).unwrap();
        assert!(previous.same(&b));
        let previous = h.undo(b.clone()).unwrap();
        assert!(previous.same(&a));
        assert!(h.undo(a.clone()).is_none());

        let next = h.redo(a.clone()).unwrap();
        assert!(next.same(&b));
        let next = h.redo(b.clone()).unwrap();
        assert!(next.same(&c));

        h.undo(c.clone()).unwrap();
        let d = draft("d");
        h.record_with(b.clone(), &d, Gesture::Other);
        assert!(h.redo.is_empty());
    }

    #[test]
    fn a_drag_or_one_stay_in_a_text_field_is_one_step() {
        let mut h = History::default();
        let (a, b, c, d) = (draft("a"), draft("b"), draft("c"), draft("d"));

        h.record_with(a.clone(), &b, Gesture::Pointer);
        h.record_with(b.clone(), &c, Gesture::Pointer);
        let previous = h.undo(c.clone()).unwrap();
        assert!(previous.same(&a), "the whole drag is undone at once");

        let field = egui::Id::unique("name");
        h.record_with(a.clone(), &b, Gesture::Text(field));
        h.record_with(b.clone(), &c, Gesture::Text(field));
        let previous = h.undo(c.clone()).unwrap();
        assert!(previous.same(&a), "typing in one field is one step");

        // A second drag after the first ended is its own step.
        h.record_with(a.clone(), &b, Gesture::Pointer);
        h.active = None;
        h.record_with(b.clone(), &d, Gesture::Pointer);
        let previous = h.undo(d).unwrap();
        assert!(previous.same(&b));
    }

    #[test]
    fn the_oldest_steps_fall_off_a_full_stack() {
        let mut h = History::default();
        let mut before = draft("0");
        for n in 1..=MAX_UNDO + 10 {
            let current = draft(&n.to_string());
            h.record_with(before, &current, Gesture::Other);
            before = current;
        }
        let mut current = before;
        let mut steps = 0;
        while let Some(previous) = h.undo(current.clone()) {
            current = previous;
            steps += 1;
        }
        assert_eq!(steps, MAX_UNDO);
        assert_eq!(current.doc.text("name"), "10");
    }

    #[test]
    fn returning_to_the_step_start_leaves_no_dead_step() {
        let mut h = History::default();
        let (a, b) = (draft("a"), draft("b"));
        h.record_with(a.clone(), &b, Gesture::Other);
        h.record_with(b, &a, Gesture::Other);
        assert!(h.undo(a).is_none());
    }

    #[test]
    fn undo_reverts_an_unlock_pick() {
        let item = item();
        let mut pane = EditorPane::default();
        pane.open.insert(
            item.clone(),
            Ok(Open {
                bytes: b"{}".to_vec(),
                disk: doc("a"),
                doc: doc("a"),
                backup: Backup::Untouched,
                files: PendingFiles::new(),
                turns: Turns::new(),
                locks: Locks::new(),
                history: History::default(),
            }),
        );
        let before = pane.draft(&item).unwrap();
        let target = equipment::LockTarget {
            rel: "data/equipment/guns/g.json".into(),
            key: vec!["requires_tech".into()],
        };
        pane.get_mut(&item)
            .unwrap()
            .locks
            .insert(target.clone(), Some("n".into()));
        pane.record_change(&item, before);
        assert!(pane.get(&item).unwrap().dirty());

        assert!(pane.undo(&item));
        assert!(!pane.get(&item).unwrap().dirty());
        assert!(pane.redo(&item));
        assert_eq!(
            pane.get(&item).unwrap().locks.get(&target),
            Some(&Some("n".into()))
        );
    }

    #[test]
    fn undo_restores_the_document_sounds_and_mod_json() {
        let item = item();
        let before = Draft {
            doc: doc("a"),
            turns: Turns::new(),
            files: PendingFiles::from([("a.wav".into(), Arc::new(vec![1, 2, 3]))]),
            edit: ManifestEdit::default(),
            locks: Locks::new(),
        };
        let edit = ManifestEdit {
            requires: Some(vec!["core".into()]),
            ..authored("me")
        };
        let after = Draft {
            doc: doc("b"),
            files: PendingFiles::new(),
            turns: Turns::new(),
            edit: edit.clone(),
            locks: Locks::new(),
        };
        let mut history = History::default();
        history.record_with(before.clone(), &after, Gesture::Other);

        let mut pane = EditorPane::default();
        pane.open.insert(
            item.clone(),
            Ok(Open {
                bytes: b"{}".to_vec(),
                disk: doc("a"),
                doc: after.doc.clone(),
                backup: Backup::Untouched,
                files: after.files.clone(),
                turns: Turns::new(),
                locks: Locks::new(),
                history,
            }),
        );
        pane.set_edit("m", edit.clone());

        assert!(pane.undo(&item));
        let open = pane.get(&item).unwrap();
        assert_eq!(open.doc.text("name"), "a");
        assert_eq!(open.files.len(), 1);
        assert!(pane.manifest_edit("m").is_none());
        assert!(!open.dirty());

        assert!(pane.redo(&item));
        let open = pane.get(&item).unwrap();
        assert_eq!(open.doc.text("name"), "b");
        assert!(open.files.is_empty());
        assert_eq!(pane.manifest_edit("m"), Some(&edit));
        assert!(open.dirty());
    }

    #[test]
    fn what_locks_an_item_is_read_from_mods_without_a_tree() {
        let t = tempfile::tempdir().unwrap();
        let mods = scanned(t.path(), &[(RACK, r#"{"requires_tech":"gone_node1"}"#)]);
        let mut pane = EditorPane::default();
        pane.sync(&mods, &Backups::new(t.path().join("backups")), None);
        let held = pane.lockables.values().flatten();
        assert!(held.filter_map(|l| l.tech.as_deref()).eq(["gone_node1"]));
    }

    #[test]
    fn reading_the_mods_again_drops_the_edits_already_saved() {
        let t = tempfile::tempdir().unwrap();
        let mods = scanned(t.path(), &[(RACK, "{}")]);
        let mut pane = EditorPane::default();
        let backups = Backups::new(t.path().join("backups"));
        pane.set_edit(
            "m",
            ManifestEdit {
                requires: Some(Vec::new()),
                ..authored("me")
            },
        );
        pane.sync(&mods, &backups, None);
        assert_eq!(pane.manifest_edit("m"), Some(&authored("me")));
        pane.set_edit("m", authored(""));
        pane.sync(&mods, &backups, None);
        assert_eq!(pane.manifest_edit("m"), None);
        assert!(!pane.has_unsaved());
    }

    const GUN: &str = "data/equipment/guns/g.json";

    /// A mod of each kind, with `guns` as its gun files by id and name.
    fn packed(root: &Path, zipped: bool, guns: &[(&str, &str)]) -> Vec<StoreMod> {
        let manifest = r#"{"id":"m","name":"M","version":"1"}"#.to_owned();
        let mut files = vec![("mod.json".to_owned(), manifest)];
        files.extend(guns.iter().map(|(id, name)| {
            let rel = format!("data/equipment/guns/{id}.json");
            (rel, format!(r#"{{"name":"{name}"}}"#))
        }));
        if zipped {
            let file = std::fs::File::create(root.join("m.zip")).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            for (rel, text) in files {
                zip.start_file(rel, zip::write::SimpleFileOptions::default())
                    .unwrap();
                std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        } else {
            for (rel, text) in files {
                let path = root.join("m").join(rel);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }
        Store::new(root).scan().unwrap().mods
    }

    fn listed(pane: &EditorPane) -> Vec<&str> {
        pane.items.iter().map(|i| pane.item_name(i)).collect()
    }

    /// Writes `bytes` over `path` and puts its modified time back.
    fn overwrite_unseen(path: &Path, bytes: &[u8]) {
        let modified = std::fs::metadata(path).unwrap().modified().unwrap();
        std::fs::write(path, bytes).unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(modified).unwrap();
    }

    #[test]
    fn a_rebuilt_mod_shows_its_new_items_and_names() {
        for zipped in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let backups = Backups::new(t.path().join("backups"));
            let mut pane = EditorPane::default();
            pane.sync(&packed(t.path(), zipped, &[("g", "Old")]), &backups, None);
            assert_eq!(listed(&pane), ["Old"]);

            let mods = packed(t.path(), zipped, &[("g", "Renamed"), ("h", "New")]);
            pane.sync(&mods, &backups, None);
            assert_eq!(listed(&pane), ["Renamed", "New"], "zipped: {zipped}");
        }
    }

    #[test]
    fn a_mod_whose_size_and_time_are_the_same_is_not_read_again() {
        let t = tempfile::tempdir().unwrap();
        let mods = packed(t.path(), true, &[("g", "Kept")]);
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);

        let len = std::fs::metadata(&mods[0].path).unwrap().len();
        overwrite_unseen(&mods[0].path, &vec![0; len as usize]);
        pane.sync(&mods, &backups, None);

        assert_eq!(listed(&pane), ["Kept"]);
    }

    #[test]
    fn a_mod_that_could_not_be_read_is_read_again() {
        let t = tempfile::tempdir().unwrap();
        let mods = packed(t.path(), true, &[("g", "Late")]);
        let backups = Backups::new(t.path().join("backups"));
        let whole = std::fs::read(&mods[0].path).unwrap();
        overwrite_unseen(&mods[0].path, &vec![0; whole.len()]);
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);
        assert!(pane.items.is_empty());

        overwrite_unseen(&mods[0].path, &whole);
        pane.sync(&mods, &backups, None);

        assert_eq!(listed(&pane), ["Late"]);
    }

    #[test]
    fn a_patch_follows_a_name_the_kit_changes() {
        let t = tempfile::tempdir().unwrap();
        let mods = scanned(t.path(), &[("patches/m/data/equipment/guns/g.json", "{}")]);
        let backups = Backups::new(t.path().join("backups"));
        let game_dir = t.path().join("game");
        let kit = game::modding_kit_files(&game_dir).join(GUN);
        std::fs::create_dir_all(kit.parent().unwrap()).unwrap();
        std::fs::write(&kit, r#"{"name":"Before"}"#).unwrap();
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, Some(&game_dir));
        assert_eq!(listed(&pane), ["Before"]);

        std::fs::write(&kit, r#"{"name":"Afterwards"}"#).unwrap();
        pane.sync(&mods, &backups, Some(&game_dir));

        assert_eq!(listed(&pane), ["Afterwards"]);
    }

    #[test]
    fn an_unsaved_change_is_kept_when_its_mod_is_rebuilt() {
        let t = tempfile::tempdir().unwrap();
        let mods = packed(t.path(), false, &[("g", "Old")]);
        let backups = Backups::new(t.path().join("backups"));
        let mut pane = EditorPane::default();
        pane.sync(&mods, &backups, None);
        let item = pane.items[0].clone();
        pane.select(item.clone(), &mods, &backups);
        pane.get_mut(&item).unwrap().doc = doc("Typed");

        let mods = packed(t.path(), false, &[("g", "Rebuilt")]);
        pane.sync(&mods, &backups, None);

        assert_eq!(pane.item_name(&item), "Typed");
        assert!(pane.is_unsaved(&item));
    }

    /// Draws one item's calibre field the way the page does: inside `item_scope` and a ScrollArea.
    fn calibre_page(
        ctx: &egui::Context,
        item: &ItemRef,
        focus: bool,
        text: &mut String,
        time: f64,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            item_scope(ui, item, |ui| {
                egui::ScrollArea::vertical().id_salt(item).show(ui, |ui| {
                    let edit = egui::TextEdit::singleline(text)
                        .char_limit(CALIBRE_CHARS)
                        .hint_text("36");
                    let response = ui.add(edit);
                    if focus {
                        response.request_focus();
                    }
                });
            });
        });
        out.textures_delta.clear();
    }

    #[test]
    fn picking_another_item_drops_the_last_ones_text_undo() {
        let first_item = item();
        let second_item = ItemRef {
            rel: "data/equipment/guns/other.json".into(),
            ..item()
        };
        let ctx = egui::Context::default();
        let (mut first, mut second) = (String::new(), String::new());
        // Focus the first item's calibre field, type 57 and let egui's text undo settle.
        calibre_page(&ctx, &first_item, true, &mut first, 0.0, vec![]);
        calibre_page(&ctx, &first_item, true, &mut first, 0.1, vec![]);
        calibre_page(
            &ctx,
            &first_item,
            false,
            &mut first,
            0.2,
            vec![egui::Event::Text("57".into())],
        );
        calibre_page(&ctx, &first_item, false, &mut first, 2.0, vec![]);
        // Pick the second item, whose field is empty, and press Ctrl+Z.
        let undo = egui::Event::Key {
            key: egui::Key::Z,
            physical_key: Some(egui::Key::Z),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        calibre_page(&ctx, &second_item, false, &mut second, 2.1, vec![undo]);
        assert_eq!(first, "57");
        assert_eq!(second, "", "the second item took the first item's calibre");
    }

    use ndiv_mod_manager::config::AppPaths;

    /// The kit's wording, with every stat capped low so that a high value says what is used.
    fn limits() -> Limits {
        let mut readme = String::from(
            "(32 characters at most)\n\
             charges (0-20), \"plates\" style only\n\
             two-handed guns: 1 to 4 zoom levels, 2 to 30 (Z steps through)\n\
             A gun's numbers (\"stats\"). Give only the ones you want.\n",
        );
        for spec in ndiv_mod_manager::equipment::STATS {
            readme.push_str(&format!("  {} 0 - 5000 1 1 words\n", spec.key));
        }
        readme.push_str(
            "Pellets x rate can't be more than 40 a second for one gun.\n\
             by name: bang ...\n\
             An .ogg, .wav or .mp3 up to 4 MB works.\n",
        );
        Limits::parse(&readme, None).unwrap()
    }

    /// The language is one setting for the whole process, so this runs in a process of its own.
    #[test]
    fn a_mods_version_stays_clear_of_add_in_every_language() {
        const ALONE: &str = "NDIV_HEADER_ALONE";
        const NAME: &str = "ui::editor::tests::a_mods_version_stays_clear_of_add_in_every_language";
        if std::env::var_os(ALONE).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture"])
                .env(ALONE, "1")
                .status()
                .unwrap();
            assert!(status.success(), "see the output above");
            return;
        }

        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("store").join("m");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("mod.json"),
            r#"{"id":"m","name":"M","version":"9.9.9"}"#,
        )
        .unwrap();
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());

        let mut broken = Vec::new();
        for lang in text::Lang::ALL {
            text::set_lang(lang);
            let ctx = egui::Context::default();
            crate::ui::fonts::install(&ctx, lang);
            crate::ui::theme::install(&ctx);
            let mut shapes = Vec::new();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(300.0, 600.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    list(&mut app, ui, &mut Vec::new());
                });
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            let find = |wanted: &str| {
                shapes
                    .iter()
                    .find_map(|c| match &c.shape {
                        egui::epaint::Shape::Text(t) if t.galley.text() == wanted => {
                            Some(t.visual_bounding_rect())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("{wanted:?} is not drawn"))
            };
            let version = find("9.9.9");
            let add = find(text::add_more());
            let padding = ctx.global_style().spacing.button_padding.x;
            if version.right() > add.left() - padding {
                broken.push(format!("{lang:?}"));
            }
        }
        assert!(
            broken.is_empty(),
            "the button covers the version: {broken:?}"
        );
    }

    /// The language is one setting for the whole process, so this runs in a process of its own.
    #[test]
    fn a_guns_two_columns_keep_apart_in_every_language() {
        const ALONE: &str = "NDIV_LAYOUT_ALONE";
        const NAME: &str = "ui::editor::tests::a_guns_two_columns_keep_apart_in_every_language";
        if std::env::var_os(ALONE).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", NAME, "--nocapture"])
                .env(ALONE, "1")
                .status()
                .unwrap();
            assert!(status.success(), "see the output above");
            return;
        }

        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("store").join("m");
        std::fs::create_dir_all(dir.join("data/equipment/guns")).unwrap();
        std::fs::write(
            dir.join("mod.json"),
            r#"{"id":"m","name":"M","version":"1"}"#,
        )
        .unwrap();
        // Values over what the game uses, so that every note and Reset button shows.
        std::fs::write(
            dir.join("data/equipment/guns/g.json"),
            r#"{"name":"G","stats":{"rate":1000,"dmg":1000,"mag":1000000,"pellets":18,"spread":0.01}}"#,
        )
        .unwrap();
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        app.limits = Some(limits());
        let backups = app.session.backups();
        app.editor.select(
            ItemRef {
                mod_id: "m".into(),
                kind: Kind::Gun,
                rel: "data/equipment/guns/g.json".into(),
            },
            &app.mods,
            &backups,
        );

        let mut broken = Vec::new();
        for lang in text::Lang::ALL {
            text::set_lang(lang);
            // The window's narrowest page with two columns, the usual one, and the widest.
            for width in [TWO_COLUMNS_FROM + 40.0, 1280.0, 1600.0] {
                let ctx = egui::Context::default();
                crate::ui::fonts::install(&ctx, lang);
                crate::ui::theme::install(&ctx);
                let mut shapes = Vec::new();
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 1000.0),
                        )),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        page(&mut app, ui, &mut Vec::new());
                    });
                    output.textures_delta.clear();
                    shapes = output.shapes;
                }
                let cards: Vec<egui::Rect> = shapes
                    .iter()
                    .filter_map(|c| match &c.shape {
                        egui::epaint::Shape::Rect(r)
                            if r.stroke.width == 1.0 && r.rect.width() > 300.0 =>
                        {
                            // Only what is seen: cards scroll under the save bar.
                            Some(r.rect.intersect(c.clip_rect))
                        }
                        _ => None,
                    })
                    .collect();
                // Two cards that share a row of pixels and each other's width have run together.
                let overlap = cards.iter().enumerate().any(|(i, a)| {
                    cards[i + 1..].iter().any(|b| {
                        let both = a.intersect(*b);
                        both.width() > 1.0
                            && both.height() > 1.0
                            && !a.contains_rect(*b)
                            && !b.contains_rect(*a)
                    })
                });
                if overlap {
                    broken.push(format!("{lang:?} at {width}"));
                }
            }
        }
        assert!(broken.is_empty(), "columns overlap: {broken:?}");
    }
}
