//! The side pane's list of the scripts `override.cfg` loads from outside `mods/`.

use eframe::egui::{
    self, Align, FontId, Layout, Rect, RichText, Sense, Stroke, pos2, text::LayoutJob, vec2,
};
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::widgets::{full_text_on_hover, paint_badge, paint_check, section_header, truncated};
use super::{Action, code_mods};
use crate::{App, Badge, PendingScript, ScriptRow};

const SCRIPT_ROW_H: f32 = 40.0;
const TEXT_X: f32 = 32.0;

/// The mods that run code: those in the library, then what `override.cfg` loads that was put in
/// the game by hand.
pub fn section(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let library = &app.code.rows;
    let rows = &app.scripts.rows;
    let on = library.iter().filter(|r| r.on).count() + rows.iter().filter(|r| r.entry.on).count();
    section_header(ui, text::script_mods(), &text::scripts_on(on));
    let built_in = app.has_xinba_built_in();
    for (index, row) in library.iter().enumerate() {
        let xinba = built_in && row.xinba;
        code_mods::row(ui, index, row, app.code.on_names.len(), xinba, actions);
        if xinba && row.on {
            note(ui, text::xinba_untick(), pal.warn);
        }
    }
    if !rows.is_empty() {
        note(ui, text::installed_by_hand(), pal.dim);
        for (index, row) in rows.iter().enumerate() {
            let xinba = built_in && row.xinba;
            script_row(ui, index, row, xinba, actions);
            if xinba && row.entry.on {
                let words = if row.entry.switchable {
                    text::xinba_untick()
                } else {
                    text::xinba_by_hand()
                };
                note(ui, words, pal.warn);
            }
        }
        if rows.iter().all(|r| !r.entry.on) {
            note(ui, text::hint_scripts_off(), pal.dim);
        }
    }
    if app.session.config.game_dir.is_some() {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                let button = ui.add(egui::Button::new(text::edit_overrides()).truncate());
                if button.on_hover_text(text::edit_overrides_hover()).clicked() {
                    actions.push(Action::EditOverrides);
                }
            });
    }
    if built_in && app.xinba_pack_ticked() {
        note(ui, text::xinba_packs(), pal.warn);
    }
    if app.running && !library.is_empty() {
        note(ui, text::code_mods_running(), pal.warn);
    }
    if library.is_empty() {
        note(ui, text::code_mods_drop(), pal.dim);
    }
    if on > 0 || library.is_empty() {
        note(ui, text::code_mods_note(), pal.dim);
    }
}

fn note(ui: &mut egui::Ui, words: &str, color: egui::Color32) {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(words).size(11.5).color(color)).wrap());
        });
}

fn script_row(
    ui: &mut egui::Ui,
    index: usize,
    row: &ScriptRow,
    built_in: bool,
    actions: &mut Vec<Action>,
) {
    let pal = Palette::of(ui);
    let name = &row.entry.name;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), SCRIPT_ROW_H));
    // A file can name thousands of scripts.
    if !ui.is_rect_visible(rect) {
        return;
    }
    let id = ui.scope_id().with(("script", name));
    let response = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    if response.hovered() && row.entry.switchable {
        painter.rect_filled(rect, 0.0, pal.hover);
    } else if index % 2 == 1 {
        painter.rect_filled(rect, 0.0, pal.stripe);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, pal.line.gamma_multiply(0.5)),
    );

    let opacity = ui.opacity();
    if !row.entry.switchable {
        ui.multiply_opacity(0.35);
    }
    paint_check(ui, pos2(rect.left() + 17.0, rect.center().y), row.entry.on);
    ui.set_opacity(opacity);

    let (label, color) = match row.badge {
        Badge::RunsCode | Badge::Off if built_in => (text::badge_built_in(), pal.danger),
        Badge::RunsCode => (text::badge_runs_code(), pal.warn),
        Badge::Off => (text::badge_off(), pal.faint),
        Badge::Changed => (text::badge_changed(), pal.danger),
        Badge::Missing => (text::badge_missing(), pal.danger),
        Badge::ReplacesGame => (text::badge_replaces(), pal.danger),
    };
    let right = rect.right_center() - vec2(10.0, 0.0);
    let width = paint_badge(ui, right, label, color);

    let text_room = right.x - width - 8.0 - rect.left() - TEXT_X;
    let name_color = if row.entry.on { pal.text } else { pal.faint };
    let path = row.entry.targets.last().map_or("", String::as_str);
    let mut response = response;
    for (text, y, font, color) in [
        (name.as_str(), 12.0, FontId::proportional(13.0), name_color),
        (
            path.strip_prefix("res://").unwrap_or(path),
            29.0,
            FontId::monospace(11.0),
            pal.dim,
        ),
    ] {
        let job = LayoutJob::simple_singleline(one_line(text), font, color);
        let g = truncated(ui, job, text_room);
        response = full_text_on_hover(response, &g);
        let pos = pos2(rect.left() + TEXT_X, rect.top() + y - g.size().y / 2.0);
        ui.painter().galley(pos, g, color);
    }

    // Added after the row, so a click on the badge is not also a click on the box.
    let badge = (row.badge == Badge::Changed).then(|| {
        let area = Rect::from_min_max(right - vec2(width, 9.0), right + vec2(0.0, 9.0));
        ui.interact(area, id.with("changed"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    });
    if badge.is_some_and(|b| b.clicked()) {
        actions.push(Action::ReallowScript(name.clone()));
    } else if !row.entry.switchable {
        response.on_hover_text(text::script_unfollowable());
    } else if response.clicked() {
        actions.push(Action::ToggleScript(name.clone()));
    }
}

/// A name or path from the file, kept to the one line it is painted on.
fn one_line(text: &str) -> String {
    text.replace(
        |c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'),
        " ",
    )
}

/// Asks before a script may run; Escape or a click outside cancels.
pub fn dialog(asked: &PendingScript, root: &egui::Ui, actions: &mut Vec<Action>) {
    let pal = Palette::of(root);
    let frame = egui::Frame::new()
        .fill(pal.panel)
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(18));
    let response = egui::Modal::new(egui::Id::unique("confirm_script"))
        .frame(frame)
        .show(root.ctx(), |ui| {
            ui.set_width(420.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new(text::script_dialog_title(&one_line(&asked.label)))
                    .size(17.0)
                    .strong(),
            );
            ui.label(text::script_dialog_access());
            ui.label(text::script_dialog_trust());
            ui.label(
                RichText::new(one_line(&asked.path))
                    .monospace()
                    .color(pal.dim),
            );
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let confirmed =
                    egui::Button::new(RichText::new(text::turn_on()).color(pal.bg).strong())
                        .fill(pal.warn)
                        .min_size(vec2(0.0, 28.0));
                if ui.add(confirmed).clicked() {
                    actions.push(Action::ConfirmScript);
                }
                if ui
                    .add(egui::Button::new(text::cancel()).min_size(vec2(0.0, 28.0)))
                    .clicked()
                {
                    actions.push(Action::CancelScript);
                }
            });
        });
    if response.should_close() {
        actions.push(Action::CancelScript);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, PointerButton, Pos2, RawInput, epaint::Shape};
    use ndiv_mod_manager::config::AppPaths;

    #[test]
    fn a_click_on_the_box_asks_and_the_dialog_turns_the_script_on() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join("NDIV.exe"), b"").unwrap();
        let cfg = game.join("override.cfg");
        std::fs::write(&cfg, "[autoload]\n;ndivmm-off One=\"res://one/one.gd\"\n").unwrap();
        let mut app = App::new(AppPaths::in_dir(tmp.path()), tmp.path());
        app.session.config.game_dir = Some(game);
        app.refresh();

        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut frame = |app: &mut App, events: Vec<Event>| {
            time += 0.5;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 600.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut actions = Vec::new();
            let mut output = ctx.run_ui(input, |ui| {
                section(app, ui, &mut actions);
                if let Some(asked) = &app.pending_script {
                    dialog(asked, ui, &mut actions);
                }
            });
            output.textures_delta.clear();
            for action in actions {
                app.act(action, &ctx);
            }
            output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut click = |app: &mut App, label: &str| {
            // A new window is measured on one frame and drawn from the next.
            frame(app, Vec::new());
            let pos = frame(app, Vec::new())
                .iter()
                .find(|(t, _)| t == label)
                .unwrap_or_else(|| panic!("no {label}"))
                .1;
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(app, vec![Event::PointerMoved(pos), button(true)]);
            frame(app, vec![button(false)]);
        };

        click(&mut app, "One");
        assert!(app.pending_script.is_some());
        assert!(
            std::fs::read_to_string(&cfg)
                .unwrap()
                .contains(";ndivmm-off")
        );
        click(&mut app, text::turn_on());
        assert!(app.pending_script.is_none());
        assert_eq!(
            std::fs::read_to_string(&cfg).unwrap(),
            "[autoload]\nOne=\"res://one/one.gd\"\n"
        );
    }
}
