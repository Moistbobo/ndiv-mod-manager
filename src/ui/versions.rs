//! The VERSION cell of a mod that has several versions: a button with the one in use, and the
//! list it opens, to use another or delete one.

use eframe::egui::{
    self, FontId, Popup, Rect, RectAlign, Response, Sense, Shape, Stroke, WidgetInfo,
    accesskit::Role, pos2, text::LayoutJob, text::TextWrapping, vec2,
};
use ndiv_mod_manager::store::StoreMod;
use ndiv_mod_manager::text;

use super::theme::Palette;
use super::widgets::paint_cross;
use super::{Action, ROW_H};

const BUTTON_H: f32 = 20.0;
const PADDING: f32 = 6.0;
const ARROW_W: f32 = 10.0;
/// The parts of a line in the list, from the left. The version takes what it needs, within limits.
const TICK_W: f32 = 20.0;
const VERSION_W: std::ops::RangeInclusive<f32> = 46.0..=130.0;
const GAME_W: f32 = 100.0;
const DELETE_W: f32 = 26.0;
/// Lines shown before the list scrolls.
const MOST_LINES: f32 = 10.0;

fn mono(text: &str, color: egui::Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), FontId::monospace(12.0), color);
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// The button, at the right end of `cell`. Add it after the row, so a click on it does not also
/// select. `used` is the one of `versions` in use.
pub fn picker(
    ui: &mut egui::Ui,
    cell: Rect,
    used: &StoreMod,
    versions: &[StoreMod],
    color: egui::Color32,
    actions: &mut Vec<Action>,
) -> Response {
    let mf = &used.manifest;
    let room = cell.width() - 2.0 * PADDING - ARROW_W;
    let galley = ui
        .painter()
        .layout_job(mono(&mf.version, color, room.max(0.0)));
    let width = galley.size().x + 2.0 * PADDING + ARROW_W;
    let rect = Rect::from_min_max(
        pos2(cell.right() - width, cell.center().y - BUTTON_H / 2.0),
        pos2(cell.right(), cell.center().y + BUTTON_H / 2.0),
    );
    let id = ui.scope_id().with(("versions", &mf.id));
    let button = ui.interact(rect, id, Sense::click());
    button.widget_info(|| WidgetInfo {
        current_text_value: Some(mf.version.clone()),
        ..WidgetInfo::labeled(Role::ComboBox, true, text::version_of(&mf.name))
    });

    let popup = Popup::menu(&button).align(RectAlign::BOTTOM_END);
    let look = if popup.is_open() {
        ui.visuals().widgets.open
    } else {
        *ui.style().interact(&button)
    };
    let p = ui.painter();
    p.rect(
        rect,
        look.corner_radius,
        look.weak_bg_fill,
        look.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let text_at = pos2(
        rect.left() + PADDING,
        rect.center().y - galley.size().y / 2.0,
    );
    p.galley(text_at, galley, color);
    let tip = pos2(rect.right() - PADDING - 3.0, rect.center().y + 2.0);
    let arrow = vec![tip + vec2(-3.5, -4.0), tip + vec2(3.5, -4.0), tip];
    p.add(Shape::convex_polygon(
        arrow,
        Palette::of(ui).dim,
        Stroke::NONE,
    ));

    popup.show(|ui| list(ui, used, versions, actions));
    button
}

fn list(ui: &mut egui::Ui, used: &StoreMod, versions: &[StoreMod], actions: &mut Vec<Action>) {
    let color = Palette::of(ui).text;
    let widest = versions
        .iter()
        .map(|v| {
            let job = mono(&v.manifest.version, color, *VERSION_W.end());
            ui.painter().layout_job(job).size().x
        })
        .fold(*VERSION_W.start(), f32::max);
    ui.set_width(TICK_W + widest + 8.0 + GAME_W + DELETE_W);
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .max_height(ROW_H * MOST_LINES)
        .show(ui, |ui| {
            for v in versions {
                line(ui, v, v.path == used.path, widest, actions);
            }
        });
}

fn line(ui: &mut egui::Ui, v: &StoreMod, in_use: bool, version_w: f32, actions: &mut Vec<Action>) {
    let pal = Palette::of(ui);
    let mf = &v.manifest;
    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_H));
    let split = rect.right() - DELETE_W;
    let id = ui.scope_id().with(&v.path);
    let pick = ui.interact(rect.with_max_x(split), id.with("use"), Sense::click());
    pick.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, in_use, &mf.version));
    let delete = ui.interact(rect.with_min_x(split), id.with("delete"), Sense::click());
    delete
        .widget_info(|| WidgetInfo::labeled(Role::Button, true, text::delete_version(&mf.version)));

    let p = ui.painter();
    if pick.hovered() || pick.has_focus() {
        p.rect_filled(rect, 3.0, pal.hover);
    }
    if in_use {
        p.rect_filled(rect, 3.0, pal.accent.gamma_multiply(0.25));
        let c = pos2(rect.left() + TICK_W / 2.0, rect.center().y);
        let tick = [vec2(-4.0, 0.0), vec2(-1.0, 3.0), vec2(4.0, -3.5)];
        p.line(tick.map(|d| c + d).to_vec(), Stroke::new(1.8, pal.accent));
    }
    let paint = |x: f32, job: LayoutJob| {
        let galley = p.layout_job(job);
        let y = rect.center().y - galley.size().y / 2.0;
        p.galley(pos2(x, y), galley, pal.text);
    };
    let x = rect.left() + TICK_W;
    paint(x, mono(&mf.version, pal.text, version_w));
    let game = match mf.game_version.trim() {
        "" => "—".to_owned(),
        version => text::for_game(version),
    };
    paint(x + version_w + 8.0, mono(&game, pal.dim, GAME_W));
    if delete.hovered() || delete.has_focus() {
        p.rect_filled(rect.with_min_x(split), 3.0, pal.danger.gamma_multiply(0.2));
    }
    paint_cross(p, pos2(split + DELETE_W / 2.0, rect.center().y), pal.danger);

    if pick.clicked() {
        actions.push(Action::UseVersion(mf.id.clone(), mf.version.clone()));
    }
    if delete
        .on_hover_text(text::delete_version(&mf.version))
        .clicked()
    {
        actions.push(Action::AskDeleteVersion(mf.id.clone(), v.path.clone()));
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, epaint::Shape};
    use ndiv_mod_manager::config::AppPaths;

    use super::*;
    use crate::App;
    use crate::ui::mod_list;

    /// The mod list on screen, driven with the mouse.
    struct Screen {
        app: App,
        ctx: egui::Context,
    }

    impl Screen {
        fn new(dir: &Path, mods: &[(&str, &str, &str)]) -> Self {
            for (folder, id, version) in mods {
                let folder = dir.join("store").join(folder);
                std::fs::create_dir_all(&folder).unwrap();
                let manifest = format!(
                    r#"{{"id":"{id}","name":"Mod {id}","version":"{version}","game_version":"0.7"}}"#
                );
                std::fs::write(folder.join("mod.json"), manifest).unwrap();
            }
            let app = App::new(AppPaths::in_dir(dir), dir);
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            Self { app, ctx }
        }

        fn input(events: Vec<Event>) -> RawInput {
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                events,
                ..Default::default()
            }
        }

        /// One frame: what was asked for, the texts painted, and the names of the controls.
        fn frame(&mut self, events: Vec<Event>) -> (Vec<Action>, Vec<(String, Pos2)>, Vec<String>) {
            let input = Self::input(events);
            let mut actions = Vec::new();
            let mut output = self
                .ctx
                .run_ui(input, |ui| mod_list(&mut self.app, ui, &mut actions));
            output.textures_delta.clear();
            let texts = output.shapes.into_iter().filter_map(|s| match s.shape {
                Shape::Text(t) => {
                    let at = t.pos + t.galley.size() / 2.0;
                    Some((t.galley.text().to_owned(), at))
                }
                _ => None,
            });
            let nodes = output.platform_output.accesskit_update.unwrap().nodes;
            let names = nodes
                .iter()
                .filter_map(|(_, n)| n.label().map(str::to_owned));
            (actions, texts.collect(), names.collect())
        }

        /// Clicks the last painted `text`, which is the topmost.
        fn click(&mut self, text: &str) -> Vec<Action> {
            let (_, texts, _) = self.frame(Vec::new());
            let found = texts.iter().rev().find(|(t, _)| t == text);
            let at = found.unwrap_or_else(|| panic!("{text} in {texts:?}")).1;
            self.click_at(at)
        }

        /// Clicks the middle of the control a screen reader calls `name`.
        fn click_named(&mut self, name: &str) -> Vec<Action> {
            let mut output = self.ctx.run_ui(Self::input(Vec::new()), |ui| {
                mod_list(&mut self.app, ui, &mut Vec::new())
            });
            output.textures_delta.clear();
            let nodes = output.platform_output.accesskit_update.unwrap().nodes;
            let found = nodes.iter().find(|(_, n)| n.label() == Some(name));
            let at = found.and_then(|(_, n)| n.bounds()).expect(name);
            let x = (at.x0 + at.x1) / 2.0;
            let y = (at.y0 + at.y1) / 2.0;
            self.click_at(pos2(x as f32, y as f32))
        }

        fn click_at(&mut self, pos: Pos2) -> Vec<Action> {
            self.frame(vec![Event::PointerMoved(pos)]);
            let mut actions = Vec::new();
            for pressed in [true, false] {
                let press = Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                actions.extend(self.frame(vec![press]).0);
            }
            // A popup is measured in its first frame and shown from its second.
            self.frame(Vec::new());
            actions
        }
    }

    #[test]
    fn a_version_is_picked_or_deleted_without_touching_the_row() {
        let tmp = tempfile::tempdir().unwrap();
        let mods = [("a", "a", "0.2.0"), ("a1", "a", "0.1.0"), ("b", "b", "3")];
        let mut screen = Screen::new(tmp.path(), &mods);
        let names = screen.frame(Vec::new()).2;
        assert!(names.contains(&text::version_of("Mod a")), "{names:?}");
        assert!(!names.contains(&text::version_of("Mod b")), "{names:?}");

        assert!(screen.click("0.2.0").is_empty());
        let (_, texts, names) = screen.frame(Vec::new());
        assert!(texts.iter().any(|(t, _)| *t == text::for_game("0.7")));
        for version in ["0.1.0", "0.2.0"] {
            assert!(names.iter().any(|n| n == version), "{names:?}");
            assert!(names.contains(&text::delete_version(version)), "{names:?}");
        }
        let actions = screen.click("0.1.0");
        assert!(
            matches!(&actions[..], [Action::UseVersion(id, v)] if id == "a" && v == "0.1.0"),
            "one action"
        );
        let texts = screen.frame(Vec::new()).1;
        assert!(!texts.iter().any(|(t, _)| t == "0.1.0"), "the list closes");

        screen.click("0.2.0");
        let actions = screen.click_named(&text::delete_version("0.1.0"));
        let lower = tmp.path().join("store").join("a1");
        assert!(
            matches!(&actions[..], [Action::AskDeleteVersion(id, p)] if id == "a" && *p == lower),
            "the last line is the lowest version"
        );
        assert!(screen.app.mod_selection.is_empty());
        // A plain version is still part of the row.
        assert!(screen.click("3").is_empty());
        assert!(screen.app.mod_selection.contains("b"));
    }
}
