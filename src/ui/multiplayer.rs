//! The Multiplayer page: what other players must also have, and how a pasted list differs.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::conflict::ConflictKind;
use ndiv_mod_manager::game;
use ndiv_mod_manager::multiplayer::{
    self, Difference, Entry, Fingerprint, Installed, List, Prints, Row,
};
use ndiv_mod_manager::options;
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::store::{Stamp, StoreMod};
use ndiv_mod_manager::{Result, text};

use super::Action;
use super::theme::Palette;
use super::widgets::{self, caps_label};
use crate::App;

#[derive(Default)]
pub struct MultiplayerPane {
    read: Read,
    prints: Prints,
    comparing: bool,
    pasted: String,
}

impl MultiplayerPane {
    /// The mods or the game changed, so they are read again.
    pub fn forget(&mut self) {
        match &mut self.read {
            // The worker is left to finish, so what it has read is kept.
            Read::Reading(reading) => reading.outdated = true,
            read => *read = Read::Stale,
        }
    }

    #[cfg(test)]
    pub fn is_reading(&self) -> bool {
        matches!(self.read, Read::Reading(_))
    }
}

/// The mods' files, read when the page is first drawn after a change.
#[derive(Default)]
enum Read {
    #[default]
    Stale,
    Reading(Reading),
    Ready(Snapshot),
}

/// What the worker sends: first which mods changed, then one code for each of them.
enum Message {
    Changed {
        changed: Vec<(StoreMod, Option<Stamp>)>,
        unchanged: HashMap<PathBuf, Fingerprint>,
    },
    Code(Result<Fingerprint>),
}

struct Reading {
    rx: Receiver<Message>,
    /// Some mod has never been read, so there is something to wait for.
    unread: bool,
    /// The mods being read, in the order their codes arrive. `None` until the worker has looked.
    changed: Option<Vec<(StoreMod, Option<Stamp>)>>,
    received: usize,
    /// By the mod's path. A mod that could not be read has no entry.
    done: HashMap<PathBuf, Fingerprint>,
    /// The mods changed since the worker began.
    outdated: bool,
}

impl Reading {
    /// Takes what the worker has sent. True when it will send no more.
    fn receive(&mut self, prints: &mut Prints) -> bool {
        loop {
            let message = match self.rx.try_recv() {
                Ok(message) => message,
                Err(TryRecvError::Empty) => {
                    let all = |changed: &Vec<_>| changed.len() == self.received;
                    return self.changed.as_ref().is_some_and(all);
                }
                Err(TryRecvError::Disconnected) => return true,
            };
            match message {
                Message::Changed { changed, unchanged } => {
                    self.changed = Some(changed);
                    self.done = unchanged;
                }
                Message::Code(print) => {
                    let Some((m, stamp)) = self.changed.iter().flatten().nth(self.received) else {
                        continue;
                    };
                    self.received += 1;
                    match print {
                        Ok(print) => {
                            if let Some(stamp) = stamp {
                                prints.insert(m.path.clone(), stamp.clone(), print.clone());
                            }
                            self.done.insert(m.path.clone(), print);
                        }
                        Err(e) => log::warn!("{}: {e}", m.manifest.id),
                    }
                }
            }
        }
    }
}

struct Mod {
    installed: Installed,
    enabled: bool,
    print: Fingerprint,
}

struct Snapshot {
    /// Every installed mod, in the order the game loads them.
    mods: Vec<Mod>,
    /// Pairs of mods that change the same counting file, so their order matters.
    clashing: BTreeSet<(String, String)>,
    /// What is wrong whatever list is compared.
    warnings: Vec<String>,
    /// What is wrong with your own mods, shown only while no list is compared.
    own_warnings: Vec<String>,
}

impl Snapshot {
    /// The mods this player has to share with the others.
    fn list(&self, game_version: &str) -> List {
        List {
            game_version: game_version.to_owned(),
            mods: self.counting().map(|m| m.installed.entry.clone()).collect(),
        }
    }

    fn counting(&self) -> impl Iterator<Item = &Mod> {
        self.mods
            .iter()
            .filter(|m| m.installed.loads && m.print.counts())
    }

    fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.mods
            .iter()
            .find(|m| m.installed.entry.id == id)
            .map_or(id, |m| &m.installed.entry.name)
    }
}

fn snapshot(
    app: &App,
    reference: &Reference,
    ticked: &[String],
    prints: &HashMap<PathBuf, Fingerprint>,
) -> Snapshot {
    let game_version = app.game_version.as_deref();
    let mut warnings = Vec::new();
    let mut own_warnings = Vec::new();
    let mut ordered: Vec<&StoreMod> = app.mods.iter().collect();
    ordered.sort_by_cached_key(|m| {
        let at = app.load_order.iter().position(|id| *id == m.manifest.id);
        (at.unwrap_or(usize::MAX), m.manifest.name.to_lowercase())
    });
    let mut mods = Vec::new();
    for m in ordered {
        let manifest = &m.manifest;
        let enabled = app.session.enabled().contains(&manifest.id);
        let Some(print) = prints.get(&m.path).cloned() else {
            warnings.push(text::mp_unreadable(&manifest.name));
            continue;
        };
        let right_game =
            game_version.is_none_or(|v| multiplayer::made_for(&manifest.game_version, v));
        if enabled && !right_game {
            let made = manifest.game_version.trim();
            warnings.push(text::mp_wrong_game(&manifest.name, made));
        }
        if let Some(needs) = app.unmet.get(&manifest.id) {
            warnings.push(text::mp_missing_need(&manifest.name, &app.mod_names(needs)));
        }
        if app.duplicates.contains(&manifest.id) {
            warnings.push(text::mp_duplicate(&manifest.id));
        }
        let loads = enabled && right_game && !app.unmet.contains_key(&manifest.id);
        if loads && print.counts() && !ticked.contains(&manifest.id) {
            own_warnings.push(text::mp_not_ticked(&manifest.name));
        }
        let entry = Entry {
            id: manifest.id.clone(),
            code: print.code.clone(),
            version: manifest.version.clone(),
            name: manifest.name.clone(),
        };
        mods.push(Mod {
            installed: Installed { entry, loads },
            enabled,
            print,
        });
    }
    for name in app
        .session
        .mods_added_by_hand(&app.deployed)
        .into_iter()
        .map(|m| m.name)
    {
        own_warnings.push(text::mp_added_by_hand(&name));
    }
    let counted = |id: &String, path: &str| {
        // A conflict names a sound by the path it replaces, without a Godot export's `.import`.
        let is_it = |file: &String| file.strip_suffix(".import").unwrap_or(file) == path;
        mods.iter()
            .any(|m| m.installed.entry.id == *id && m.print.files.iter().any(is_it))
    };
    let clashing = app
        .conflicts
        .iter()
        .filter(|c| c.kind != ConflictKind::ImportCache)
        .flat_map(|c| {
            let patched = c.kind == ConflictKind::Patch && !reference.is_local_only(&c.path);
            c.pairs
                .iter()
                .filter(move |(a, _)| patched || counted(a, &c.path))
        })
        .cloned()
        .collect();
    Snapshot {
        mods,
        clashing,
        warnings,
        own_warnings,
    }
}

fn ready(app: &App, reference: &Reference, prints: &HashMap<PathBuf, Fingerprint>) -> Read {
    let ticked = game::mods_list_ticked(&game::settings_text());
    Read::Ready(snapshot(app, reference, &ticked, prints))
}

/// Reads the changed mods on a thread of its own.
fn start(app: &mut App, reference: &Reference, ctx: &egui::Context) -> Read {
    let dir = app.session.config.game_dir.clone().unwrap_or_default();
    let prints = &mut app.multiplayer.prints;
    prints.for_game(&dir, reference);
    let mods: Vec<(StoreMod, Option<(Stamp, Fingerprint)>)> = app
        .mods
        .iter()
        .map(|m| (m.clone(), prints.get(&m.path).cloned()))
        .collect();
    let unread = mods.iter().any(|(_, known)| known.is_none());
    let (tx, rx) = channel();
    let reference = reference.clone();
    let switches = app.switches.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let send = |message| {
            let sent = tx.send(message).is_ok();
            ctx.request_repaint();
            sent
        };
        let mut changed = Vec::new();
        let mut unchanged = HashMap::new();
        for (m, known) in mods {
            // Taken before the mod is read, so a file written meanwhile is read again next time.
            let stamp = m.stamp();
            match known {
                Some((made_from, print))
                    if stamp.as_ref() == Some(&made_from)
                        && print.switched_on == options::switched_on(&m.manifest, &switches) =>
                {
                    unchanged.insert(m.path, print);
                }
                _ => changed.push((m, stamp)),
            }
        }
        let to_read: Vec<StoreMod> = changed.iter().map(|(m, _)| m.clone()).collect();
        if !send(Message::Changed { changed, unchanged }) {
            return;
        }
        for m in to_read {
            if !send(Message::Code(multiplayer::fingerprint(
                &m, &reference, &switches,
            ))) {
                break;
            }
        }
    });
    Read::Reading(Reading {
        rx,
        unread,
        changed: None,
        received: 0,
        done: HashMap::new(),
        outdated: false,
    })
}

fn advance(app: &mut App, ctx: &egui::Context) {
    let Some(reference) = app.mp_reference.clone() else {
        return;
    };
    app.multiplayer.read = match std::mem::take(&mut app.multiplayer.read) {
        Read::Stale => start(app, &reference, ctx),
        Read::Reading(mut reading) => {
            if !reading.receive(&mut app.multiplayer.prints) {
                Read::Reading(reading)
            } else if reading.outdated {
                start(app, &reference, ctx)
            } else {
                ready(app, &reference, &reading.done)
            }
        }
        read @ Read::Ready(_) => read,
    };
}

pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    advance(app, ui.ctx());
    let game_version = app.game_version.clone().unwrap_or_default();
    let running = app.running;
    let on = app.session.enabled();
    let any_on = app.mods.iter().any(|m| on.contains(&m.manifest.id));
    let MultiplayerPane {
        read,
        comparing,
        pasted,
        ..
    } = &mut app.multiplayer;
    let snapshot = match read {
        Read::Ready(snapshot) => snapshot,
        Read::Reading(reading) => return progress(ui, reading),
        Read::Stale => return,
    };
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let mine = snapshot.list(&game_version);
                    let theirs = comparing.then(|| List::parse(pasted)).flatten();
                    let rows = theirs.as_ref().map(|theirs| {
                        let installed: Vec<Installed> =
                            snapshot.mods.iter().map(|m| m.installed.clone()).collect();
                        multiplayer::compare(&installed, theirs)
                    });
                    heading(ui, mine.mods.len(), any_on, rows.as_deref());
                    buttons(ui, &mine, comparing, pasted, actions);
                    let pal = Palette::of(ui);
                    if *comparing {
                        ui.add(
                            egui::TextEdit::multiline(pasted)
                                .hint_text(text::mp_paste_here())
                                .desired_rows(4)
                                .desired_width(f32::INFINITY),
                        );
                        if theirs.is_none() && !pasted.trim().is_empty() {
                            warning(ui, text::mp_not_a_list());
                        }
                    }
                    if let Some(theirs) = &theirs {
                        if theirs.game_version != game_version {
                            warning(
                                ui,
                                &text::mp_other_game(&theirs.game_version, &game_version),
                            );
                        }
                        let order = multiplayer::order_differs(
                            &mine.mods,
                            &theirs.mods,
                            &snapshot.clashing,
                        );
                        for (above, below) in &order {
                            warning(
                                ui,
                                &text::mp_order(snapshot.name(above), snapshot.name(below)),
                            );
                        }
                    }
                    if running {
                        warning(ui, text::mp_running());
                    }
                    for line in &snapshot.warnings {
                        warning(ui, line);
                    }
                    match &rows {
                        Some(rows) => recommended(ui, snapshot, rows, actions),
                        None => {
                            for line in &snapshot.own_warnings {
                                warning(ui, line);
                            }
                            own_mods(ui, snapshot);
                        }
                    }
                    ui.label(RichText::new(text::mp_tick_hint()).color(pal.dim));
                });
        });
}

/// Nothing is drawn while the worker only looks at mods that were all read before, so a list that
/// turns out unchanged shows no reading state.
fn progress(ui: &mut egui::Ui, reading: &Reading) {
    let changed = reading.changed.as_deref().unwrap_or_default();
    if !reading.unread && changed.is_empty() {
        return;
    }
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let pal = Palette::of(ui);
            ui.label(RichText::new(text::mp_reading()).size(17.0).strong());
            ui.label(RichText::new(text::mp_reading_hint()).color(pal.dim));
            ui.horizontal(|ui| {
                ui.spinner();
                if let Some((m, _)) = changed.get(reading.received) {
                    let at = reading.received + 1;
                    ui.label(format!("{at} / {} · {}", changed.len(), m.manifest.name));
                }
            });
            if !changed.is_empty() {
                let part = reading.received as f32 / changed.len() as f32;
                ui.add(egui::ProgressBar::new(part).desired_width(360.0));
            }
        });
}

fn heading(ui: &mut egui::Ui, counting: usize, any_on: bool, rows: Option<&[Row]>) {
    let pal = Palette::of(ui);
    let (title, color, hint) = match rows {
        Some(rows) => {
            let n = rows
                .iter()
                .filter(|r| r.difference != Difference::Same)
                .count();
            let color = if n == 0 { pal.accent } else { pal.warn };
            (text::mp_differences(n), color, text::mp_compare_hint())
        }
        None if !any_on => (text::mp_no_mods_on().into(), pal.text, text::mp_rule()),
        None if counting == 0 => (text::mp_nothing().into(), pal.text, text::mp_rule()),
        None => (text::mp_must_match(counting), pal.text, text::mp_rule()),
    };
    ui.label(RichText::new(title).size(17.0).strong().color(color));
    ui.label(RichText::new(hint).color(pal.dim));
}

fn buttons(
    ui: &mut egui::Ui,
    mine: &List,
    comparing: &mut bool,
    pasted: &mut String,
    actions: &mut Vec<Action>,
) {
    ui.horizontal(|ui| {
        if widgets::primary_button(ui, text::mp_copy(), true).clicked() {
            actions.push(Action::CopyText(mine.to_text(), text::mp_copied()));
        }
        let label = if *comparing {
            text::mp_stop()
        } else {
            text::mp_compare()
        };
        if ui
            .add(egui::Button::new(label).min_size(vec2(0.0, 28.0)))
            .clicked()
        {
            *comparing = !*comparing;
            pasted.clear();
        }
    });
}

fn warning(ui: &mut egui::Ui, line: &str) {
    let pal = Palette::of(ui);
    ui.add(egui::Label::new(RichText::new(format!("⚠ {line}")).color(pal.warn)).wrap());
}

fn own_mods(ui: &mut egui::Ui, snapshot: &Snapshot) {
    let pal = Palette::of(ui);
    if snapshot.counting().next().is_some() {
        egui::Grid::new("mp_mods")
            .num_columns(4)
            .striped(true)
            .spacing(vec2(16.0, 6.0))
            .show(ui, |ui| {
                for title in [
                    text::mp_name(),
                    text::mp_version(),
                    text::mp_code(),
                    text::mp_files(),
                ] {
                    caps_label(ui, title);
                }
                ui.end_row();
                for m in snapshot.counting() {
                    let entry = &m.installed.entry;
                    ui.label(&entry.name);
                    ui.label(RichText::new(&entry.version).color(pal.dim));
                    ui.label(RichText::new(&entry.code).monospace().color(pal.dim));
                    let first = m.print.files.first().map_or("", String::as_str);
                    let more = m.print.files.len().saturating_sub(1);
                    let shown = if more == 0 {
                        first.to_owned()
                    } else {
                        text::mp_and_more(first, more)
                    };
                    ui.label(RichText::new(shown).color(pal.dim))
                        .on_hover_text(m.print.files.join("\n"));
                    ui.end_row();
                }
            });
    }
    let own: Vec<&Mod> = snapshot
        .mods
        .iter()
        .filter(|m| m.installed.loads && !m.print.counts())
        .collect();
    fold(ui, "mp_own", &own, text::mp_only_yours_group);
    let off: Vec<&Mod> = snapshot.mods.iter().filter(|m| !m.enabled).collect();
    fold(ui, "mp_off", &off, text::mp_off_group);
}

fn fold(ui: &mut egui::Ui, id: &str, mods: &[&Mod], title: fn(usize) -> String) {
    if mods.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(title(mods.len()))
        .id_salt(id)
        .show(ui, |ui| {
            for m in mods {
                ui.label(&m.installed.entry.name);
            }
        });
}

fn differences(ui: &mut egui::Ui, snapshot: &Snapshot, rows: &[Row]) {
    let pal = Palette::of(ui);
    egui::Grid::new("mp_differences")
        .num_columns(6)
        .min_col_width(0.0)
        .striped(true)
        .spacing(vec2(16.0, 6.0))
        .show(ui, |ui| {
            ui.label("");
            for title in [
                text::mp_name(),
                text::mp_yours(),
                text::mp_theirs(),
                text::mp_difference(),
                text::mp_to_do(),
            ] {
                caps_label(ui, title);
            }
            ui.end_row();
            for row in rows {
                let (badge, color) = match row.difference {
                    Difference::Same => (text::mp_same(), pal.accent),
                    _ => (text::mp_mismatch(), pal.warn),
                };
                if row.difference == Difference::Same {
                    ui.label("");
                } else {
                    ui.label(RichText::new("⚠").color(pal.warn))
                        .on_hover_text(text::mp_mismatch());
                }
                ui.label(&row.name);
                let yours = row.yours.as_deref().unwrap_or(text::mp_not_installed());
                ui.label(RichText::new(yours).color(pal.dim));
                let theirs = row.theirs.as_deref().unwrap_or(text::mp_not_listed());
                ui.label(RichText::new(theirs).color(pal.dim));
                ui.label(RichText::new(badge).color(color).strong());
                ui.label(to_do(snapshot, row));
                ui.end_row();
            }
        });
}

/// Empty when the mod already matches.
fn to_do(snapshot: &Snapshot, row: &Row) -> String {
    let off = snapshot
        .mods
        .iter()
        .any(|m| m.installed.entry.id == row.id && !m.enabled);
    match row.difference {
        Difference::Same => String::new(),
        Difference::OtherVersion if row.yours == row.theirs => text::mp_get_their_copy().into(),
        Difference::OtherVersion => text::mp_get_version(row.theirs.as_deref().unwrap_or_default()),
        Difference::Needed => text::mp_get_file().into(),
        Difference::TurnOn if off => text::mp_tick_it().into(),
        Difference::TurnOn => text::mp_see_warnings().into(),
        Difference::OnlyYours => text::mp_send_or_untick().into(),
    }
}

/// The recommended actions as text to paste into a chat or a note.
fn actions_text(snapshot: &Snapshot, rows: &[Row]) -> String {
    let mut out = format!("{}\n", text::mp_actions());
    for row in rows.iter().filter(|r| r.difference != Difference::Same) {
        out += &format!("- {}: {}\n", row.name, to_do(snapshot, row));
    }
    out + text::mp_no_guarantee() + "\n"
}

fn recommended(ui: &mut egui::Ui, snapshot: &Snapshot, rows: &[Row], actions: &mut Vec<Action>) {
    widgets::section_header(ui, text::mp_actions(), "");
    if rows.iter().any(|r| r.difference != Difference::Same)
        && ui.button(text::mp_copy_actions()).clicked()
    {
        actions.push(Action::CopyText(
            actions_text(snapshot, rows),
            text::mp_actions_copied(),
        ));
    }
    differences(ui, snapshot, rows);
    warning(ui, text::mp_no_guarantee());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppPaths, Tab};
    use eframe::egui::{Pos2, RawInput, Rect, epaint::Shape};
    use std::time::{Duration, Instant};

    fn write(path: &std::path::Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn app(dir: &std::path::Path, version: &str) -> App {
        write(&dir.join("game/NDIV.exe"), "");
        write(&dir.join("game/CHANGELOG.txt"), &format!("{version}\n"));
        write(
            &dir.join("game/mods/MODDING_KIT/mod_reference.json"),
            r#"{"format":1,"files":[{"path":"data/wardrobe.json","title":"W","local_only":true}]}"#,
        );
        write(
            &dir.join("game/mods/byhand/mod.json"),
            r#"{"id":"byhand","name":"Old tank pack","version":"1"}"#,
        );
        let paths = AppPaths::in_dir(dir);
        for (id, more, file) in [
            ("guns", "", "data/a.json"),
            ("old", r#","game_version":"0.6""#, "data/b.json"),
            ("looks", "", "assets/a.png"),
            ("off", "", "data/c.json"),
        ] {
            let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1"{more}}}"#);
            write(&paths.store.join(id).join("mod.json"), &manifest);
            write(&paths.store.join(id).join(file), "{}");
        }
        let mut app = App::new(paths, dir);
        app.session.config.game_dir = Some(dir.join("game"));
        app.read_game_version();
        app.set_mods(vec!["guns".into(), "old".into(), "looks".into()], true);
        app
    }

    fn collect(shape: &Shape, found: &mut String) {
        match shape {
            Shape::Text(t) => {
                found.push_str(t.galley.text());
                found.push('\n');
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, found)),
            _ => {}
        }
    }

    fn frame(ctx: &egui::Context, app: &mut App) -> String {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            crate::ui::draw(app, ui);
        });
        output.textures_delta.clear();
        let mut found = String::new();
        output
            .shapes
            .iter()
            .for_each(|s| collect(&s.shape, &mut found));
        found
    }

    fn drawn(app: &mut App) -> String {
        let ctx = egui::Context::default();
        let started = Instant::now();
        loop {
            frame(&ctx, app);
            if !app.multiplayer.is_reading() {
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(30), "still reading");
            std::thread::sleep(Duration::from_millis(1));
        }
        // The second frame has the grid's column widths.
        frame(&ctx, app)
    }

    #[test]
    fn the_page_lists_what_must_match_and_warns() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        app.tab = Tab::Multiplayer;
        let page = drawn(&mut app);
        for line in [
            text::mp_must_match(1),
            "data/a.json".into(),
            text::mp_wrong_game("old", "0.6"),
            text::mp_added_by_hand("Old tank pack"),
            text::mp_only_yours_group(1),
            text::mp_off_group(1),
        ] {
            assert!(page.contains(&line), "{line}\n---\n{page}");
        }
        assert!(!page.contains("data/b.json"), "{page}");
    }

    #[test]
    fn game_0_8_counts_a_mod_made_for_0_7_and_skips_one_made_for_0_6() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.8.0");
        let guns = app.mods.iter_mut().find(|m| m.manifest.id == "guns");
        guns.unwrap().manifest.game_version = "0.7".into();
        app.tab = Tab::Multiplayer;
        let page = drawn(&mut app);
        for line in [
            text::mp_must_match(1),
            "data/a.json".into(),
            text::mp_wrong_game("old", "0.6"),
        ] {
            assert!(page.contains(&line), "{line}\n---\n{page}");
        }
        assert!(
            !page.contains(&text::mp_wrong_game("guns", "0.7")),
            "{page}"
        );
    }

    #[test]
    fn a_changed_switch_is_read_again() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.8.0");
        let guns = app.session.paths.store.join("guns");
        write(
            &guns.join("mod.json"),
            r#"{"id":"guns","name":"guns","version":"1","settings":[{"id":"s"}]}"#,
        );
        write(&guns.join("options/s/data/extra.json"), "{}");
        app.refresh();
        app.tab = Tab::Multiplayer;
        drawn(&mut app);
        let off = code_of(&app, "guns");
        app.switches.insert("guns/s".into(), true);
        app.multiplayer.forget();
        drawn(&mut app);
        assert_ne!(code_of(&app, "guns"), off);
    }

    #[test]
    fn a_pasted_list_is_compared_and_changes_no_ticks() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        app.tab = Tab::Multiplayer;
        drawn(&mut app);
        let mut theirs = snapshot_of(&app).list("0.7.11");
        theirs.mods[0].id = "gone".into();
        theirs.mods[0].name = "Shield rework".into();
        app.multiplayer.comparing = true;
        app.multiplayer.pasted = theirs.to_text();
        let ticks = app.session.enabled().clone();
        let page = drawn(&mut app);
        for line in [
            text::mp_differences(2),
            text::mp_actions().into(),
            text::mp_copy_actions().into(),
            text::mp_no_guarantee().into(),
            "Shield rework".into(),
            text::mp_mismatch().into(),
            text::mp_send_or_untick().into(),
            text::mp_other_game("0.7.11", "0.7.12"),
        ] {
            assert!(page.contains(&line), "{line}\n---\n{page}");
        }
        assert_eq!(*app.session.enabled(), ticks);
        let snapshot = snapshot_of(&app);
        let installed: Vec<Installed> = snapshot.mods.iter().map(|m| m.installed.clone()).collect();
        let copied = actions_text(snapshot, &multiplayer::compare(&installed, &theirs));
        let want = [
            text::mp_actions().to_owned(),
            format!("- Shield rework: {}", text::mp_get_file()),
            format!("- guns: {}", text::mp_send_or_untick()),
            text::mp_no_guarantee().to_owned(),
        ];
        assert_eq!(copied.lines().collect::<Vec<_>>(), want);
        app.multiplayer.pasted = "hello".into();
        assert!(drawn(&mut app).contains(text::mp_not_a_list()));
    }

    #[test]
    fn the_tab_is_there_only_with_a_kit_and_a_new_enough_game() {
        for (version, shown) in [("0.7.9", false), ("0.7.10", true)] {
            let tmp = tempfile::tempdir().unwrap();
            let mut app = app(tmp.path(), version);
            assert_eq!(
                drawn(&mut app).contains(text::tab_multiplayer()),
                shown,
                "{version}"
            );
        }
    }

    fn snapshot_of(app: &App) -> &Snapshot {
        match &app.multiplayer.read {
            Read::Ready(snapshot) => snapshot,
            _ => panic!("the mods are not read"),
        }
    }

    fn code_of(app: &App, id: &str) -> String {
        let of = |m: &&Mod| m.installed.entry.id == id;
        snapshot_of(app)
            .mods
            .iter()
            .find(of)
            .unwrap()
            .print
            .code
            .clone()
    }

    /// Writes `text` over a file and leaves it `seconds` newer than it was.
    fn rebuild(path: &std::path::Path, text: &str, seconds: u64) {
        let was = std::fs::metadata(path).unwrap().modified().unwrap();
        std::fs::write(path, text).unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(was + Duration::from_secs(seconds))
            .unwrap();
    }

    fn packed(path: &std::path::Path, file: &str) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, text) in [
            (
                "mod.json",
                r#"{"id":"packed","name":"packed","version":"1"}"#,
            ),
            (file, "{}"),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            std::io::Write::write_all(&mut zip, text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn opened(dir: &std::path::Path) -> App {
        let mut app = app(dir, "0.7.12");
        app.tab = Tab::Multiplayer;
        drawn(&mut app);
        app
    }

    #[test]
    fn the_first_frame_after_a_change_says_it_is_reading() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        app.tab = Tab::Multiplayer;
        let first = frame(&egui::Context::default(), &mut app);
        assert!(first.contains(text::mp_reading()), "{first}");
        assert!(!first.contains(text::mp_copy()), "{first}");
        assert!(drawn(&mut app).contains(&text::mp_must_match(1)));
    }

    #[test]
    fn a_mod_holding_only_an_imported_map_is_not_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.8.1");
        let island = tmp.path().join("store/island");
        write(
            &island.join("mod.json"),
            r#"{"id":"island","name":"island","version":"1"}"#,
        );
        for file in [
            "data/zones/map_island.json",
            "data/missions/open_map_island.json",
            "data/sorties/zones/map_island.json",
        ] {
            write(&island.join(file), "{}");
        }
        app.refresh();
        app.set_mods(vec!["island".into()], true);
        app.tab = Tab::Multiplayer;
        let page = drawn(&mut app);
        assert!(page.contains(&text::mp_must_match(1)), "{page}");
        assert!(!page.contains("island"), "{page}");
    }

    #[test]
    fn a_mod_whose_size_and_time_are_unchanged_is_not_read_again() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = opened(tmp.path());
        let code = code_of(&app, "guns");
        rebuild(&tmp.path().join("store/guns/data/a.json"), "[]", 0);
        app.multiplayer.forget();
        let ctx = egui::Context::default();
        loop {
            let page = frame(&ctx, &mut app);
            assert!(!page.contains(text::mp_reading()), "{page}");
            if !app.multiplayer.is_reading() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(code_of(&app, "guns"), code);
    }

    #[test]
    fn a_mod_rebuilt_in_place_gets_a_new_code() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        let zip = tmp.path().join("store/packed.zip");
        packed(&zip, "data/z.json");
        app.refresh();
        app.tab = Tab::Multiplayer;
        drawn(&mut app);
        let codes = [code_of(&app, "guns"), code_of(&app, "packed")];
        rebuild(&tmp.path().join("store/guns/data/a.json"), "[]", 2);
        let was = std::fs::metadata(&zip).unwrap().modified().unwrap();
        packed(&zip, "data/other.json");
        let file = std::fs::File::options().write(true).open(&zip).unwrap();
        file.set_modified(was + Duration::from_secs(2)).unwrap();
        app.multiplayer.forget();
        drawn(&mut app);
        assert_ne!(code_of(&app, "guns"), codes[0]);
        assert_ne!(code_of(&app, "packed"), codes[1]);
    }

    #[test]
    fn another_reference_drops_the_codes_already_made() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = opened(tmp.path());
        assert!(drawn(&mut app).contains("data/a.json"));
        write(
            &tmp.path().join("game/mods/MODDING_KIT/mod_reference.json"),
            r#"{"format":1,"files":[{"path":"data/a.json","title":"A","local_only":true}]}"#,
        );
        app.read_game_version();
        let page = drawn(&mut app);
        assert!(!page.contains("data/a.json"), "{page}");
    }

    #[test]
    fn a_change_while_reading_is_in_the_list_that_follows() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        app.tab = Tab::Multiplayer;
        frame(&egui::Context::default(), &mut app);
        let extra = tmp.path().join("store/extra");
        write(
            &extra.join("mod.json"),
            r#"{"id":"extra","name":"extra","version":"1"}"#,
        );
        write(&extra.join("data/e.json"), "{}");
        app.refresh();
        app.set_mods(vec!["extra".into()], true);
        let page = drawn(&mut app);
        assert!(page.contains(&text::mp_must_match(2)), "{page}");
        assert!(!page.contains(&text::mp_unreadable("extra")), "{page}");
    }
}
