//! The yellow warning above the mod list, and the popup it opens: which mod's changes are used and
//! which are overwritten.

use eframe::egui::{self, Align, Layout, RichText, Stroke, vec2};
use ndiv_mod_manager::conflict::{Conflict, Outcome, outcomes};
use ndiv_mod_manager::patch::Change;
use ndiv_mod_manager::text;

use super::Action;
use super::theme::Palette;
use crate::App;

/// Nothing while the ticked mods agree.
pub fn warning(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let count = app.game_conflicts().count();
    if count == 0 {
        return;
    }
    let pal = Palette::of(ui);
    let s = if count == 1 { "" } else { "s" };
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let button =
                egui::Button::new(RichText::new(text::conflicts_warning(count, s)).color(pal.warn))
                    .right_text(
                        RichText::new(text::conflicts_details())
                            .color(pal.warn)
                            .strong(),
                    )
                    .fill(pal.warn.gamma_multiply(0.10))
                    .stroke(Stroke::new(1.0, pal.warn.gamma_multiply(0.55)))
                    .corner_radius(4)
                    .min_size(vec2(ui.available_width(), 36.0));
            if ui
                .add(button)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(Action::OpenConflicts);
            }
        });
}

pub fn dialog(app: &App, root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let conflicts: Vec<&Conflict> = app.game_conflicts().collect();
    let ordered = conflicts
        .iter()
        .flat_map(|c| &c.mod_ids)
        .all(|id| app.load_order.contains(id));
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("conflicts"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(640.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new(text::conflicts_header()).size(17.0).strong());
            let note = if ordered {
                text::conflicts_order_known()
            } else {
                text::conflicts_order_unknown()
            };
            ui.label(RichText::new(note).color(pal.dim));
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if conflicts.is_empty() {
                        ui.label(RichText::new(text::no_conflicts().trim()).color(pal.dim));
                    }
                    for c in &conflicts {
                        conflict(app, ui, c);
                    }
                });
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = egui::Button::new(text::close()).min_size(vec2(0.0, 28.0));
                if ui.add(close).clicked() {
                    actions.push(Action::CloseConflicts);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CloseConflicts);
    }
}

fn conflict(app: &App, ui: &mut egui::Ui, c: &Conflict) {
    let pal = Palette::of(ui);
    let path = RichText::new(&c.path).monospace().size(11.5).color(pal.dim);
    ui.add(egui::Label::new(path).wrap());
    if c.keys.is_empty() {
        sides(app, ui, c.mod_ids.iter().map(|id| (id.as_str(), None)));
    }
    for clash in &c.keys {
        ui.label(RichText::new(&clash.key).monospace().strong());
        let changes = clash.changes.iter();
        sides(
            app,
            ui,
            changes.map(|(id, change)| (id.as_str(), Some(change))),
        );
    }
    ui.add_space(8.0);
}

/// A row for each mod: its name, what it sets, and whether the game uses it.
fn sides<'a>(
    app: &App,
    ui: &mut egui::Ui,
    changes: impl Iterator<Item = (&'a str, Option<&'a Change>)>,
) {
    let pal = Palette::of(ui);
    for (id, change, outcome) in outcomes(changes, &app.load_order) {
        let name = app
            .mods
            .iter()
            .find(|m| m.manifest.id == id)
            .map_or(id, |m| &m.manifest.name);
        let value = match change {
            None => text::whole_file(),
            Some(Change::Remove) => text::patch_removed(),
            Some(Change::Set(value) | Change::Part(value)) => value,
        };
        let badge = outcome.map(|outcome| match outcome {
            Outcome::Used => (text::badge_used(), pal.accent),
            Outcome::Overwritten => (text::badge_overwritten(), pal.warn),
            Outcome::PartlyOverwritten => (text::badge_partly_overwritten(), pal.warn),
        });
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((label, color)) = badge {
                    ui.label(RichText::new(label).monospace().size(10.5).color(color));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(230.0, ui.available_height()),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_min_width(230.0);
                            ui.add(egui::Label::new(name).truncate()).on_hover_text(id);
                        },
                    );
                    let mut value = RichText::new(value).monospace();
                    if outcome == Some(Outcome::Overwritten) {
                        value = value.strikethrough().color(pal.dim);
                    }
                    ui.add(egui::Label::new(value).truncate());
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, epaint::Shape};
    use ndiv_mod_manager::config::AppPaths;
    use ndiv_mod_manager::conflict::{ConflictKind, KeyClash};

    #[test]
    fn a_click_on_the_warning_opens_a_popup_with_each_mods_value() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |app: &App, events: Vec<Event>| {
            time += 0.5;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                warning(app, ui, &mut actions);
                if app.conflicts_open {
                    dialog(app, ui, &mut actions);
                }
            });
            output.textures_delta.clear();
            let texts: Vec<(String, Pos2)> = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
                    }
                    _ => None,
                })
                .collect();
            (actions, texts)
        };
        assert!(frame(&app, Vec::new()).1.is_empty(), "no conflict, no box");

        app.conflicts = vec![Conflict {
            path: "data/x.json".into(),
            kind: ConflictKind::Patch,
            mod_ids: vec!["a".into(), "b".into()],
            keys: vec![KeyClash {
                key: "stats.dmg".into(),
                changes: vec![
                    ("a".into(), Change::Set("1.8".into())),
                    ("b".into(), Change::Set("3".into())),
                ],
            }],
        }];
        app.load_order = vec!["b".into(), "a".into()];
        let (_, texts) = frame(&app, Vec::new());
        let pos = texts
            .iter()
            .find(|(t, _)| t.contains("1 conflict "))
            .unwrap()
            .1;
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&app, vec![Event::PointerMoved(pos)]);
        frame(&app, vec![button(true)]);
        let (actions, _) = frame(&app, vec![button(false)]);
        assert!(matches!(actions[..], [Action::OpenConflicts]));

        app.conflicts_open = true;
        frame(&app, Vec::new());
        let (_, texts) = frame(&app, Vec::new());
        // The texts on the line of `value`, left to right.
        let line = |value: &str| {
            let y = texts.iter().find(|(t, _)| t == value).unwrap().1.y;
            let mut line: Vec<_> = texts
                .iter()
                .filter(|(_, p)| (p.y - y).abs() < 6.0)
                .collect();
            line.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            line.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(line("1.8"), ["a", "1.8", "USED"]);
        assert_eq!(line("3"), ["b", "3", "OVERWRITTEN"]);
    }
}
