//! The Multiplayer page: what other players must also have, and how a pasted list differs.

use std::collections::BTreeSet;

use eframe::egui::{self, RichText, vec2};
use ndiv_mod_manager::conflict::ConflictKind;
use ndiv_mod_manager::game;
use ndiv_mod_manager::multiplayer::{self, Difference, Entry, Fingerprint, Installed, List, Row};
use ndiv_mod_manager::reference::Reference;
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::text;

use super::Action;
use super::theme::Palette;
use super::widgets::{self, caps_label};
use crate::App;

#[derive(Default)]
pub struct MultiplayerPane {
    /// Read from the mods' files when the page is first drawn after a change.
    snapshot: Option<Snapshot>,
    comparing: bool,
    pasted: String,
}

impl MultiplayerPane {
    /// The mods or the game changed, so they are read again.
    pub fn forget(&mut self) {
        self.snapshot = None;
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

fn snapshot(app: &App, reference: &Reference, ticked: &[String]) -> Snapshot {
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
        let print = match multiplayer::fingerprint(m, reference) {
            Ok(print) => print,
            Err(e) => {
                log::warn!("{}: {e}", manifest.id);
                warnings.push(text::mp_unreadable(&manifest.name));
                continue;
            }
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

fn read(app: &App) -> Option<Snapshot> {
    let reference = app.mp_reference.as_ref()?;
    let settings = game::settings_file().and_then(|path| std::fs::read_to_string(path).ok());
    let ticked = game::mods_list_ticked(&settings.unwrap_or_default());
    Some(snapshot(app, reference, &ticked))
}

pub fn page(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    if app.multiplayer.snapshot.is_none() {
        app.multiplayer.snapshot = read(app);
    }
    let game_version = app.game_version.clone().unwrap_or_default();
    let running = app.running;
    let MultiplayerPane {
        snapshot,
        comparing,
        pasted,
    } = &mut app.multiplayer;
    let Some(snapshot) = snapshot else {
        return;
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
                    heading(ui, mine.mods.len(), rows.as_deref());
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

fn heading(ui: &mut egui::Ui, counting: usize, rows: Option<&[Row]>) {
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

    fn drawn(app: &mut App) -> String {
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
        let ctx = egui::Context::default();
        let mut found = String::new();
        // The second frame has the grid's column widths.
        for _ in 0..2 {
            found.clear();
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                crate::ui::draw(app, ui);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .for_each(|s| collect(&s.shape, &mut found));
        }
        found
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
    fn a_pasted_list_is_compared_and_changes_no_ticks() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(tmp.path(), "0.7.12");
        app.tab = Tab::Multiplayer;
        drawn(&mut app);
        let mut theirs = app.multiplayer.snapshot.as_ref().unwrap().list("0.7.11");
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
        let snapshot = app.multiplayer.snapshot.as_ref().unwrap();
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
}
