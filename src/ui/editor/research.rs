//! A research tree's page (0.7.10): its points, what a sortie pays, and the nodes that unlock
//! things.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, RichText, TextWrapMode, vec2};
use ndiv_mod_manager::equipment::{
    self, DEFAULT_CAP, Document, ItemRef, Lockable, Locks, Problem, RESEARCH_DESC_CHARS,
    RESEARCH_MAX, RESEARCH_NAME_CHARS, Research, SHORT_NAME_CHARS, Tree, id_list,
};
use ndiv_mod_manager::game;
use ndiv_mod_manager::manifest::{ManifestEdit, ModManifest};
use ndiv_mod_manager::requires::{self, Refusal};
use ndiv_mod_manager::text;
use serde_json::{Map, Value};

use super::{Palette, TWO_COLUMNS_FROM, card, label_cell, note, one_of, row_label};

const POINTS: &str = "currencies";
const NODES: &str = "nodes";
const EARN: &str = "earn";
const OUTCOME: &str = "outcome";
const GRADE: &str = "grade";
const KILLS: &str = "kills";
const MISSIONS: &str = "missions";
const GRADES: [&str; 5] = ["S", "A", "B", "C", "D"];
/// The missions the kit names as examples; a file may name others.
const MISSION_IDS: [&str; 5] = [
    "seawall",
    "line_cull",
    "incursion",
    "hunt_laser_horde",
    "hive_landing_horde",
];
/// The places of a payment: the kit pays 0.05 a kill.
const PAY_DECIMALS: u8 = 3;
const SHORT_W: f32 = 80.0;
const NUMBER_W: f32 = 72.0;
/// The tallest a menu of things to pick gets before it scrolls.
const MENU_H: f32 = 320.0;

/// What the page reads beside the open file.
pub(super) struct Shared<'a> {
    pub item: &'a ItemRef,
    /// Every installed mod's trees.
    pub trees: &'a [Tree],
    /// What each mod can lock, by mod id.
    pub lockables: &'a BTreeMap<String, Vec<Lockable>>,
    pub mods: &'a [&'a ModManifest],
    /// The mod's mod.json as it is saved.
    pub saved: Option<&'a ModManifest>,
}

impl Shared<'_> {
    fn research(&self, doc: &Document) -> Research {
        let draft = (self.item.mod_id.as_str(), self.item.rel.as_str(), doc);
        let mut research = Research::of(self.trees, Some(draft));
        let locked = self.lockables.values().flatten();
        research.reserve(locked.filter_map(|l| l.tech.as_deref()));
        research
    }

    /// What the open file's mod can lock.
    fn own_lockables(&self) -> &[Lockable] {
        let own = self.lockables.get(&self.item.mod_id);
        own.map_or(&[], Vec::as_slice)
    }

    fn mod_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.mods
            .iter()
            .find(|m| m.id == id)
            .map_or(id, |m| m.name.as_str())
    }

    /// The points' full name, with the mod's when another one declares them.
    fn points_label(&self, research: &Research, id: &str) -> String {
        match research.points_mod(id) {
            Some(owner) if owner != self.item.mod_id => {
                text::from_mod(research.points_name(id), self.mod_name(owner))
            }
            _ => research.points_name(id).to_owned(),
        }
    }

    /// The node that unlocks `id`, with the mod's name when it is another one's.
    fn holder_label(&self, research: &Research, id: &str) -> String {
        match research.holder(id) {
            Some((node, owner)) if owner != self.item.mod_id => {
                text::from_mod(node, self.mod_name(owner))
            }
            Some((node, _)) => node.to_owned(),
            None => id.to_owned(),
        }
    }
}

/// The tree's title and the line under it.
pub(super) fn header(ui: &mut egui::Ui, doc: &mut Document) {
    super::text_row(ui, doc, "name", |edit| {
        edit.hint_text(text::node_name())
            .char_limit(RESEARCH_NAME_CHARS)
            .font(egui::FontId::proportional(20.0))
    });
    super::text_row(ui, doc, "desc", |edit| {
        edit.hint_text(text::node_desc())
            .char_limit(RESEARCH_DESC_CHARS)
    });
}

/// Returns whether `edit`, the changes to mod.json, changed.
pub(super) fn cards(
    ui: &mut egui::Ui,
    shared: &Shared,
    doc: &mut Document,
    locks: &mut Locks,
    edit: &mut ManifestEdit,
    game_version: Option<&str>,
) -> bool {
    let pal = Palette::of(ui);
    if let Some(v) = game_version.filter(|v| game::is_older(v, game::RESEARCH_SINCE)) {
        note(ui, &text::old_research(v, game::RESEARCH_SINCE), pal.warn);
    }
    if ui.available_width() < TWO_COLUMNS_FROM {
        points_card(ui, shared, doc);
        earn_card(ui, shared, doc);
    } else {
        ui.columns(2, |columns| {
            points_card(&mut columns[0], shared, doc);
            earn_card(&mut columns[1], shared, doc);
        });
    }
    let edited = problem_notes(ui, shared, doc, edit);
    nodes_card(ui, shared, doc, locks);
    ui.label(
        RichText::new(text::research_multiplayer())
            .color(pal.faint)
            .size(12.0),
    );
    edited
}

fn entry_text<'a>(doc: &'a Document, list: &str, at: usize, key: &str) -> &'a str {
    let entry = doc.entries(list).get(at);
    entry
        .and_then(|e| e.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// Sets a key of an entry, or with `None` removes it.
fn set_entry(doc: &mut Document, list: &str, at: usize, key: &str, value: Option<Value>) {
    if let Some(entry) = doc.entry_mut(list, at) {
        match value {
            Some(value) => entry.insert(key.into(), value),
            None => entry.shift_remove(key),
        };
    }
}

fn text_field(
    ui: &mut egui::Ui,
    doc: &mut Document,
    (list, at, key): (&str, usize, &str),
    hint: &str,
    chars: usize,
    width: f32,
) {
    let mut typed = entry_text(doc, list, at, key).to_owned();
    let field = egui::TextEdit::singleline(&mut typed)
        .hint_text(hint)
        .char_limit(chars)
        .desired_width(width);
    if ui.add(field).changed() {
        let value = (!typed.is_empty()).then(|| typed.into());
        set_entry(doc, list, at, key, value);
    }
}

/// A number box over what the file holds, or `unset` when it holds none. Returns a new number.
fn number_box(ui: &mut egui::Ui, value: Option<f64>, unset: u64, decimals: u8) -> Option<f64> {
    let mut number = value.unwrap_or(unset as f64);
    let speed = if decimals == 0 { 1.0 } else { 0.05 };
    let field = egui::DragValue::new(&mut number)
        .range(0.0..=RESEARCH_MAX as f64)
        .speed(speed)
        .max_decimals(decimals.into())
        // As the file writes it: 4, not 4.00.
        .custom_formatter(move |n, _| {
            let scale = 10f64.powi(decimals.into());
            ((n * scale).round() / scale).to_string()
        });
    ui.add_sized(vec2(NUMBER_W, 20.0), field)
        .changed()
        .then_some(number)
}

/// Whole numbers are written as such, as the kit's example does.
fn written(number: f64) -> Value {
    if number.fract() == 0.0 {
        Value::from(number as u64)
    } else {
        equipment::number(number, PAY_DECIMALS)
    }
}

fn points_card(ui: &mut egui::Ui, shared: &Shared, doc: &mut Document) {
    let pal = Palette::of(ui);
    card(ui, text::points_card(), |ui| {
        ui.label(
            RichText::new(text::points_own())
                .color(pal.faint)
                .size(12.0),
        );
        let mut removed = None;
        let name_w = (ui.available_width() - SHORT_W - 2.0 * NUMBER_W - 80.0).max(100.0);
        if !doc.entries(POINTS).is_empty() {
            ui.horizontal(|ui| {
                label_cell(ui, name_w, text::points_name());
                label_cell(ui, SHORT_W, text::short_name()).on_hover_text(text::short_name_help());
                label_cell(ui, NUMBER_W, text::points_start())
                    .on_hover_text(text::points_start_help());
                label_cell(ui, NUMBER_W, text::points_cap());
            });
        }
        for at in 0..doc.entries(POINTS).len() {
            ui.horizontal(|ui| {
                ui.push_id(at, |ui| {
                    let id = entry_text(doc, POINTS, at, "id").to_uppercase();
                    let field = (POINTS, at, "name");
                    // The box's margins come on top of the width it is given.
                    let width = name_w - 8.0;
                    text_field(ui, doc, field, &id, RESEARCH_NAME_CHARS, width);
                    let field = (POINTS, at, "short");
                    text_field(ui, doc, field, "", SHORT_NAME_CHARS, SHORT_W - 8.0);
                    for (key, unset) in [("start", 0), ("cap", DEFAULT_CAP)] {
                        let value = doc.entries(POINTS)[at].get(key).and_then(Value::as_f64);
                        ui.push_id(key, |ui| {
                            if let Some(number) = number_box(ui, value, unset, 0) {
                                set_entry(doc, POINTS, at, key, Some(written(number)));
                            }
                        });
                    }
                    if ui.button("×").on_hover_text(text::remove()).clicked() {
                        removed = Some(at);
                    }
                });
            });
        }
        if let Some(at) = removed {
            let id = entry_text(doc, POINTS, at, "id").to_owned();
            doc.remove_entry(POINTS, at);
            doc.set_value(&[EARN, &id], None);
        }
        if ui.button(text::add_points()).clicked() {
            let id = shared.research(doc).fresh_id(&shared.item.mod_id, "points");
            doc.push_entry(POINTS, Map::from_iter([("id".to_owned(), id.into())]));
        }
    });
}

/// A mission's id as words.
fn mission_name(id: &str) -> String {
    let mut words = id.replace('_', " ");
    if let Some(first) = words.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    words
}

fn pay_row(ui: &mut egui::Ui, doc: &mut Document, label: &str, help: &str, path: &[&str]) {
    ui.horizontal(|ui| {
        row_label(ui, label, help);
        let value = doc.value_at(path).and_then(Value::as_f64);
        let whole = path.last() == Some(&"max");
        let decimals = if whole { 0 } else { PAY_DECIMALS };
        ui.push_id(path, |ui| {
            if let Some(number) = number_box(ui, value, 0, decimals) {
                doc.set_value(path, (number > 0.0).then(|| written(number)));
            }
        });
    });
}

fn earn_card(ui: &mut egui::Ui, shared: &Shared, doc: &mut Document) {
    let pal = Palette::of(ui);
    card(ui, text::earn_card(), |ui| {
        let mut ids: Vec<String> = (0..doc.entries(POINTS).len())
            .map(|at| entry_text(doc, POINTS, at, "id").to_owned())
            .filter(|id| !id.is_empty())
            .collect();
        if let Some(rows) = doc.value_at(&[EARN]).and_then(Value::as_object) {
            let others: Vec<String> = rows.keys().filter(|k| !ids.contains(k)).cloned().collect();
            ids.extend(others);
        }
        if ids.is_empty() {
            ui.label(RichText::new(text::earn_none()).color(pal.dim));
            return;
        }
        let research = shared.research(doc);
        let memory = egui::Id::unique(("research_earn", shared.item));
        let chosen: Option<String> = ui.data(|d| d.get_temp(memory));
        let on = chosen
            .and_then(|c| ids.iter().position(|id| *id == c))
            .unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            row_label(ui, text::points_name(), text::points_own());
            let labels: Vec<String> = ids
                .iter()
                .map(|id| shared.points_label(&research, id))
                .collect();
            if let Some(picked) = one_of(ui, Some(on), labels.iter().map(String::as_str)) {
                ui.data_mut(|d| d.insert_temp(memory, ids[picked].clone()));
            }
        });
        let id = ids[on].as_str();
        ui.push_id(id, |ui| pay_rows(ui, doc, id));
    });
}

fn pay_rows(ui: &mut egui::Ui, doc: &mut Document, id: &str) {
    pay_row(ui, doc, text::earn_sortie(), "", &[EARN, id, "sortie"]);
    for (word, label) in [
        ("victory", text::earn_victory()),
        ("pyrrhic", text::earn_pyrrhic()),
    ] {
        let help = text::earn_outcome_help();
        pay_row(ui, doc, label, help, &[EARN, id, OUTCOME, word]);
    }
    for grade in GRADES {
        let label = text::grade_row(grade);
        let help = text::earn_grade_help();
        pay_row(ui, doc, &label, help, &[EARN, id, GRADE, grade]);
    }
    pay_row(ui, doc, text::earn_kill(), "", &[EARN, id, "kill"]);
    let help = text::earn_max_help();
    pay_row(ui, doc, text::earn_max(), help, &[EARN, id, "max"]);
    egui::CollapsingHeader::new(text::earn_more())
        .id_salt("earn_more")
        .show(ui, |ui| {
            for (word, label) in [
                ("withdrawn", text::earn_withdrawn()),
                ("total_loss", text::earn_total_loss()),
            ] {
                let help = text::earn_outcome_help();
                pay_row(ui, doc, label, help, &[EARN, id, OUTCOME, word]);
            }
            for (word, label) in [
                ("tank", text::class_tank()),
                ("warrior", text::class_soldier()),
                ("grappler", text::class_grappler()),
                ("destroyer", text::class_destroyer()),
                ("laser", text::class_laser()),
                ("fort", text::class_fort()),
                ("heavy_laser", text::class_heavy_laser()),
                ("blade", text::blade_kills()),
            ] {
                pay_row(ui, doc, label, "", &[EARN, id, KILLS, word]);
            }
            let mut missions: Vec<String> = MISSION_IDS.map(str::to_owned).into();
            if let Some(paid) = doc
                .value_at(&[EARN, id, MISSIONS])
                .and_then(Value::as_object)
            {
                let others: Vec<String> = paid
                    .keys()
                    .filter(|k| !missions.contains(k))
                    .cloned()
                    .collect();
                missions.extend(others);
            }
            for mission in &missions {
                let label = mission_name(mission);
                pay_row(ui, doc, &label, "", &[EARN, id, MISSIONS, mission]);
            }
        });
}

/// What is wrong with the nodes, and whose points they need.
fn problem_notes(
    ui: &mut egui::Ui,
    shared: &Shared,
    doc: &Document,
    edit: &mut ManifestEdit,
) -> bool {
    let pal = Palette::of(ui);
    let research = shared.research(doc);
    let me = shared.item.mod_id.as_str();
    let mut edited = false;
    for problem in research.problems(me, doc) {
        let node = |id: &str| research.node_name(id).to_owned();
        match problem {
            Problem::UnknownPoints { node: id, points } => {
                let text = text::points_unknown(&points, &node(&id));
                note(ui, &text, pal.danger);
            }
            Problem::MissingNode { node: id, wanted } => {
                let text = text::node_missing(&node(&id), &wanted);
                note(ui, &text, pal.danger);
            }
            Problem::Loop(ids) => {
                let text = match ids.as_slice() {
                    [id] => text::node_needs_itself(&node(id)),
                    ids => {
                        let names: Vec<String> = ids.iter().map(|id| node(id)).collect();
                        text::nodes_loop(&names.join(", "))
                    }
                };
                note(ui, &text, pal.danger);
            }
            Problem::OtherModsPoints { points, mod_id } => {
                let Some(saved) = shared.saved else {
                    continue;
                };
                let listed = edit.requires.as_ref().unwrap_or(&saved.requires).clone();
                let set: BTreeSet<String> = listed.iter().cloned().collect();
                if set.contains(&mod_id) || requires::needs_of(shared.mods, &set).contains(&mod_id)
                {
                    continue;
                }
                let name = research.points_name(&points);
                let text = text::points_from(name, shared.mod_name(&mod_id));
                note(ui, &text, pal.warn);
                let mut after = listed.clone();
                after.push(mod_id);
                let why_not =
                    requires::refusal(shared.mods, me, &listed, &after).map(|r| match r {
                        Refusal::Loop => text::needs_loop().to_owned(),
                        Refusal::Full => text::needs_full(requires::MAX_REQUIRES),
                    });
                let button = egui::Button::new(text::add_to_needs());
                let response = ui.add_enabled(why_not.is_none(), button);
                if response.clicked() {
                    edit.requires = (after != saved.requires).then_some(after);
                    edited = true;
                }
                if let Some(why_not) = why_not {
                    response.on_disabled_hover_text(why_not);
                }
            }
        }
    }
    edited
}

/// What unlocks a lockable, with the changes not yet saved.
fn tech<'a>(locks: &'a Locks, lockable: &'a Lockable) -> Option<&'a str> {
    match locks.get(&lockable.target) {
        Some(changed) => changed.as_deref(),
        None => lockable.tech.as_deref(),
    }
}

fn set_tech(locks: &mut Locks, lockable: &Lockable, tech: Option<String>) {
    if tech == lockable.tech {
        locks.remove(&lockable.target);
    } else {
        locks.insert(lockable.target.clone(), tech);
    }
}

/// A chip that is clicked to take it away.
fn chip(ui: &mut egui::Ui, label: &str) -> bool {
    let button = egui::Button::new(format!("{label}  ×")).wrap_mode(TextWrapMode::Extend);
    ui.add(button).on_hover_text(text::remove()).clicked()
}

/// A menu of `choices` by id and name. Returns the picked id.
fn pick(ui: &mut egui::Ui, title: &str, choices: &[(String, String)]) -> Option<String> {
    let mut picked = None;
    ui.add_enabled_ui(!choices.is_empty(), |ui| {
        ui.menu_button(title, |ui| {
            egui::ScrollArea::vertical()
                .max_height(MENU_H)
                .show(ui, |ui| {
                    for (id, name) in choices {
                        if ui.button(name).clicked() {
                            picked = Some(id.clone());
                            ui.close();
                        }
                    }
                });
        });
    });
    picked
}

fn set_requires(doc: &mut Document, at: usize, requires: Vec<String>) {
    let value = (!requires.is_empty()).then(|| requires.into());
    set_entry(doc, NODES, at, "requires", value);
}

fn nodes_card(ui: &mut egui::Ui, shared: &Shared, doc: &mut Document, locks: &mut Locks) {
    let pal = Palette::of(ui);
    card(ui, text::nodes_card(), |ui| {
        let research = shared.research(doc);
        let mut removed = None;
        for at in 0..doc.entries(NODES).len() {
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, pal.line))
                .corner_radius(4)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.push_id(("node", at), |ui| {
                        if node_rows(ui, shared, &research, doc, locks, at) {
                            removed = Some(at);
                        }
                    });
                });
        }
        if let Some(at) = removed {
            remove_node(doc, shared.own_lockables(), locks, at);
        }
        if ui.button(text::add_node()).clicked() {
            let id = research.fresh_id(&shared.item.mod_id, "node");
            doc.push_entry(NODES, Map::from_iter([("id".to_owned(), id.into())]));
        }
    });
}

/// Returns whether the node is to be removed.
fn node_rows(
    ui: &mut egui::Ui,
    shared: &Shared,
    research: &Research,
    doc: &mut Document,
    locks: &mut Locks,
    at: usize,
) -> bool {
    let mut removed = false;
    let id = entry_text(doc, NODES, at, "id").to_owned();
    ui.horizontal(|ui| {
        row_label(ui, text::node_name(), "");
        let width = ui.available_width() - 40.0;
        let hint = id.to_uppercase();
        let field = (NODES, at, "name");
        text_field(ui, doc, field, &hint, RESEARCH_NAME_CHARS, width);
        removed = ui.button("×").on_hover_text(text::remove()).clicked();
    });
    ui.horizontal(|ui| {
        row_label(ui, text::node_desc(), "");
        let field = (NODES, at, "desc");
        text_field(ui, doc, field, "", RESEARCH_DESC_CHARS, f32::INFINITY);
    });
    cost_row(ui, shared, research, doc, at);
    needs_row(ui, research, doc, at, &id);
    unlocks_row(ui, shared, research, doc, locks, at);
    removed
}

fn cost_row(
    ui: &mut egui::Ui,
    shared: &Shared,
    research: &Research,
    doc: &mut Document,
    at: usize,
) {
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::node_cost(), "");
        let mut cost = doc.entries(NODES)[at]
            .get("cost")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let before = cost.clone();
        let mut removed = None;
        for (points, amount) in &mut cost {
            ui.push_id(points, |ui| {
                if let Some(number) = number_box(ui, amount.as_f64(), 0, 0) {
                    *amount = written(number);
                }
                ui.label(shared.points_label(research, points));
                if ui.button("×").on_hover_text(text::remove()).clicked() {
                    removed = Some(points.clone());
                }
                ui.add_space(8.0);
            });
        }
        if let Some(points) = removed {
            cost.shift_remove(&points);
        }
        let choices: Vec<(String, String)> = research
            .points()
            .filter(|(id, ..)| !cost.contains_key(*id))
            .map(|(id, ..)| (id.to_owned(), shared.points_label(research, id)))
            .collect();
        if let Some(points) = pick(ui, text::add_cost(), &choices) {
            cost.insert(points, 1.into());
        }
        if cost != before {
            let value = (!cost.is_empty()).then(|| cost.into());
            set_entry(doc, NODES, at, "cost", value);
        }
    });
}

fn needs_row(ui: &mut egui::Ui, research: &Research, doc: &mut Document, at: usize, id: &str) {
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::node_needs(), "");
        let mut requires = id_list(doc.entries(NODES)[at].get("requires"));
        let before = requires.len();
        let mut removed = None;
        for (n, need) in requires.iter().enumerate() {
            if chip(ui, research.node_name(need)) {
                removed = Some(n);
            }
        }
        if let Some(n) = removed {
            requires.remove(n);
        }
        let choices: Vec<(String, String)> = research
            .nodes()
            .filter(|(other, _)| *other != id && !requires.iter().any(|r| r == other))
            .map(|(other, name)| (other.to_owned(), name.to_owned()))
            .collect();
        let added = pick(ui, text::add_more(), &choices);
        let changed = added.is_some() || requires.len() != before;
        requires.extend(added);
        if changed {
            set_requires(doc, at, requires);
        }
    });
}

fn unlocks_row(
    ui: &mut egui::Ui,
    shared: &Shared,
    research: &Research,
    doc: &Document,
    locks: &mut Locks,
    at: usize,
) {
    let lockables = shared.own_lockables();
    let id = entry_text(doc, NODES, at, "id");
    ui.horizontal_wrapped(|ui| {
        row_label(ui, text::node_unlocks(), "");
        let mut opens = id_list(doc.entries(NODES)[at].get("unlocks"));
        opens.push(id.to_owned());
        let unlocked = |locks: &Locks, l: &Lockable| {
            tech(locks, l).is_some_and(|t| opens.iter().any(|o| o == t))
        };
        for lockable in lockables {
            if unlocked(locks, lockable) && chip(ui, &lockable.name) {
                set_tech(locks, lockable, None);
            }
        }
        let choices: Vec<(String, String)> = lockables
            .iter()
            .enumerate()
            .filter(|(_, l)| !unlocked(locks, l))
            .map(|(n, l)| {
                // Picking a locked item takes it from the node that has it.
                let label = tech(locks, l).map_or_else(
                    || l.name.clone(),
                    |held| text::locked_by(&l.name, &shared.holder_label(research, held)),
                );
                (n.to_string(), label)
            })
            .collect();
        let picked = pick(ui, text::add_more(), &choices).and_then(|n| n.parse::<usize>().ok());
        if let Some(lockable) = picked.and_then(|n| lockables.get(n)) {
            set_tech(locks, lockable, Some(id.to_owned()));
        }
    });
}

/// Removes the node, takes it out of what the file's other nodes need, and unlocks what only it
/// opened.
fn remove_node(doc: &mut Document, lockables: &[Lockable], locks: &mut Locks, at: usize) {
    let id = entry_text(doc, NODES, at, "id").to_owned();
    let mut opened = id_list(doc.entries(NODES)[at].get("unlocks"));
    doc.remove_entry(NODES, at);
    let kept: Vec<String> = doc
        .entries(NODES)
        .iter()
        .flat_map(|node| id_list(node.get("unlocks")))
        .collect();
    opened.retain(|o| !kept.contains(o));
    opened.push(id.clone());
    for lockable in lockables {
        if tech(locks, lockable).is_some_and(|t| opened.iter().any(|o| o == t)) {
            set_tech(locks, lockable, None);
        }
    }
    for at in 0..doc.entries(NODES).len() {
        let mut requires = id_list(doc.entries(NODES)[at].get("requires"));
        if requires.contains(&id) {
            requires.retain(|r| *r != id);
            set_requires(doc, at, requires);
        }
    }
}

#[cfg(test)]
mod tests;
