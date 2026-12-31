//! Small painted pieces shared by the panels.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, FontId, Galley, Key, Modifiers, Rect, Response, RichText, Sense, Stroke,
    WidgetInfo,
    accesskit::Role,
    text::{LayoutJob, TextWrapping},
    vec2,
};

use ndiv_mod_manager::text;

use super::theme::Palette;

/// Text laid out for painting, with its size.
fn galley(ui: &egui::Ui, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, color)
}

/// `job` on one line, ending in an ellipsis if it is wider than `width`.
pub fn truncated(ui: &egui::Ui, mut job: LayoutJob, width: f32) -> Arc<Galley> {
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
}

/// `text` on one line, held at `at` by `anchor` and ending in an ellipsis if it is wider than
/// `width`. Returns where it was painted and whether it was cut.
pub fn cell(
    ui: &egui::Ui,
    at: egui::Pos2,
    anchor: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> (Rect, bool) {
    let job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    let g = truncated(ui, job, width);
    let drawn = anchor.anchor_size(at, g.size());
    let cut = g.elided;
    ui.painter().galley(drawn.min, g, color);
    (drawn, cut)
}

/// Shows on hover what `truncated` had to cut.
pub fn full_text_on_hover(response: Response, galley: &Galley) -> Response {
    if galley.elided {
        response.on_hover_text(galley.text())
    } else {
        response
    }
}

/// A small outlined tag such as `CONFLICT`, drawn at the right edge of `rect`'s row.
pub fn paint_badge(ui: &egui::Ui, right_center: egui::Pos2, text: &str, color: Color32) -> f32 {
    let g = galley(ui, text, FontId::monospace(9.5), color);
    let size = g.size() + vec2(10.0, 4.0);
    let rect = Rect::from_center_size(right_center - vec2(size.x / 2.0, 0.0), size);
    let p = ui.painter();
    p.rect(
        rect,
        2.0,
        color.gamma_multiply(0.14),
        Stroke::new(1.0, color.gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.center() - g.size() / 2.0, g, color);
    size.x
}

/// `INSTALLED ........ 3/5` header across the full width.
pub fn section_header(ui: &mut egui::Ui, title: &str, right: &str) {
    header(ui, title, right, 0.0, 2);
}

/// The width of a button that shows `text`.
pub fn button_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_w = galley(ui, text, font, Color32::PLACEHOLDER).size().x;
    text_w + 2.0 * ui.spacing().button_padding.x
}

/// The height of a `header_with_room`.
pub fn header_height(ui: &egui::Ui) -> f32 {
    let job = caps_job("A", 10.5, Color32::PLACEHOLDER);
    (ui.painter().layout_job(job).size().y + 10.0).max(24.0)
}

/// Takes `height` of room if it is all out of view. Returns whether it did.
pub fn skip(ui: &mut egui::Ui, height: f32) -> bool {
    let size = egui::vec2(ui.available_width(), height);
    let out = !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size));
    if out {
        ui.allocate_space(size);
    }
    out
}

/// A section header on one line that keeps `room` free at its right end, and returns that area.
pub fn header_with_room(ui: &mut egui::Ui, title: &str, right: &str, room: f32) -> Rect {
    header(ui, title, right, room, 1)
}

fn header(ui: &mut egui::Ui, title: &str, right: &str, room: f32, rows: usize) -> Rect {
    let pal = Palette::of(ui);
    // Beside a title of one line, a long version must not take the title's place.
    let most = ui.available_width() * if rows == 1 { 0.25 } else { 0.5 };
    let mut job = LayoutJob::simple_singleline(right.to_owned(), FontId::monospace(11.0), pal.dim);
    job.wrap = TextWrapping::truncate_at_width(most);
    let right_g = ui.painter().layout_job(job);
    let right_w = right_g.size().x;
    let mut job = caps_job(title, 10.5, pal.dim);
    job.wrap = TextWrapping {
        max_rows: rows,
        break_anywhere: rows == 1,
        ..TextWrapping::wrap_at_width((ui.available_width() - room - right_w - 28.0).max(0.0))
    };
    let g = ui.painter().layout_job(job);
    let height = (g.size().y + 10.0).max(24.0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, pal.panel);
    p.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, pal.line),
    );
    let response = full_text_on_hover(response, &g);
    if right_g.elided {
        response.on_hover_text(right);
    }
    p.galley(
        rect.left_center() + vec2(10.0, -g.size().y / 2.0),
        g,
        pal.dim,
    );
    p.galley(
        rect.right_center() - vec2(10.0 + room + right_w, right_g.size().y / 2.0),
        right_g,
        pal.dim,
    );
    rect.with_min_x(rect.right() - room)
}

/// Small caps label in the top bar, like `PROFILE`.
pub fn caps_label(ui: &mut egui::Ui, text: &str) {
    let pal = Palette::of(ui);
    ui.label(
        RichText::new(text)
            .size(10.5)
            .color(pal.dim)
            .extra_letter_spacing(1.6),
    );
}

/// Small caps text with wide letter spacing, for painted headers.
pub fn caps_job(text: &str, size: f32, color: Color32) -> LayoutJob {
    LayoutJob::single_section(
        text.to_owned(),
        egui::TextFormat {
            font_id: FontId::proportional(size),
            color,
            extra_letter_spacing: 1.6,
            ..Default::default()
        },
    )
}

/// A coloured dot followed by a label.
pub fn status_dot(ui: &mut egui::Ui, color: Color32, text: RichText) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
    ui.label(text);
}

/// The green call-to-action button.
pub fn primary_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> Response {
    // Faded white on faded green is unreadable on a light background.
    if !enabled && !ui.visuals().dark_mode {
        let button = egui::Button::new(RichText::new(text).strong()).min_size(vec2(0.0, 28.0));
        return ui.add_enabled(false, button);
    }
    let pal = Palette::of(ui);
    let usual = ui.visuals().widgets.clone();
    // Set per state, not on the button, so that hovering and pressing show.
    let w = &mut ui.visuals_mut().widgets;
    let lighter = pal.accent.lerp_to_gamma(Color32::WHITE, 0.18);
    let darker = pal.accent.lerp_to_gamma(Color32::BLACK, 0.3);
    for (state, fill) in [
        (&mut w.noninteractive, pal.accent),
        (&mut w.inactive, pal.accent),
        (&mut w.hovered, lighter),
        (&mut w.active, darker),
    ] {
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, pal.accent.gamma_multiply(1.3));
    }
    w.hovered.bg_stroke = Stroke::new(1.0, pal.accent_text);
    w.active.expansion = -1.5;
    let button = egui::Button::new(RichText::new(text).color(pal.accent_text).strong())
        .min_size(vec2(0.0, 28.0));
    let response = ui
        .add_enabled(enabled, button)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.visuals_mut().widgets = usual;
    response
}

/// A checkbox painted inside a row, so the whole row can be the click target.
pub fn paint_check(ui: &egui::Ui, center: egui::Pos2, on: bool) {
    let pal = Palette::of(ui);
    let rect = Rect::from_center_size(center, vec2(13.0, 13.0));
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 2.0, pal.accent);
        let pts = [
            rect.left_center() + vec2(3.0, 0.0),
            rect.center_bottom() + vec2(-1.0, -3.5),
            rect.right_top() + vec2(-3.0, 3.5),
        ];
        p.line(pts.to_vec(), Stroke::new(1.8, pal.accent_text));
    } else {
        p.rect_stroke(
            rect,
            2.0,
            Stroke::new(1.0, pal.faint),
            egui::StrokeKind::Inside,
        );
    }
}

/// The checkbox of a collection that is partly ticked: filled, with a dash.
pub fn paint_partial(ui: &egui::Ui, center: egui::Pos2) {
    let pal = Palette::of(ui);
    let p = ui.painter();
    p.rect_filled(
        Rect::from_center_size(center, vec2(13.0, 13.0)),
        2.0,
        pal.accent,
    );
    p.line_segment(
        [center - vec2(3.5, 0.0), center + vec2(3.5, 0.0)],
        Stroke::new(1.8, pal.accent_text),
    );
}

/// The triangle that folds and unfolds a collection, pointing down when it is open.
pub fn paint_fold(ui: &egui::Ui, center: egui::Pos2, open: bool, color: Color32) {
    let points = if open {
        [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)]
    } else {
        [vec2(-2.0, -4.0), vec2(3.0, 0.0), vec2(-2.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points.map(|at| center + at).to_vec(),
        color,
        Stroke::NONE,
    ));
}

/// How wide `paint_badge` draws `text`.
pub fn badge_width(ui: &egui::Ui, text: &str) -> f32 {
    galley(ui, text, FontId::monospace(9.5), Color32::PLACEHOLDER)
        .size()
        .x
        + 10.0
}

/// A square button with a painted gear, in the text colour like the other buttons.
pub fn gear_button(ui: &mut egui::Ui) -> Response {
    let resp = ui.add(egui::Button::new("").min_size(vec2(30.0, 28.0)));
    let color = ui.style().interact(&resp).fg_stroke.color;
    let c = resp.rect.center();
    let p = ui.painter();
    p.circle_stroke(c, 4.2, Stroke::new(2.0, color));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let d = vec2(a.cos(), a.sin());
        p.line_segment([c + d * 5.0, c + d * 7.6], Stroke::new(2.6, color));
    }
    resp
}

/// A cross of two lines centred on `center`.
pub fn paint_cross(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    for arm in [vec2(4.5, 4.5), vec2(4.5, -4.5)] {
        painter.line_segment([center - arm, center + arm], Stroke::new(1.6, color));
    }
}

/// A filter's text field, `width` wide with the button that empties it, which is there once
/// something is typed. `find` lets Ctrl+F put the cursor in it.
pub fn filter_box(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32, find: bool) {
    let side = 20.0;
    let room = if value.is_empty() {
        width
    } else {
        width - side - ui.spacing().item_spacing.x
    };
    let edit = egui::TextEdit::singleline(value).hint_text(hint);
    let field = ui.add(edit.desired_width(room));
    if find && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
        field.request_focus();
    }
    if !value.is_empty() && cross_button(ui, side, text::clear_filter()).clicked() {
        value.clear();
    }
}

/// A square button with a painted cross. `name` is its tooltip and what a screen reader says.
pub fn cross_button(ui: &mut egui::Ui, side: f32, name: &str) -> Response {
    let resp = ui.add(
        egui::Button::new("")
            .small()
            .min_size(egui::Vec2::splat(side)),
    );
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    let color = ui.style().interact(&resp).fg_stroke.color;
    paint_cross(ui.painter(), resp.rect.center(), color);
    resp.on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::tests::contrast;

    #[test]
    fn a_cross_button_is_square_with_its_mark_in_the_middle_and_no_text() {
        for side in [24.0, 20.0] {
            let ctx = egui::Context::default();
            crate::ui::theme::install(&ctx);
            let mut at = Rect::NOTHING;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                at = cross_button(ui, side, "Close").rect;
            });
            output.textures_delta.clear();

            let mut mark = Rect::NOTHING;
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::epaint::Shape::LineSegment { points, .. } => {
                        points.iter().for_each(|p| mark.extend_with(*p));
                    }
                    egui::epaint::Shape::Text(text) => assert_eq!(text.galley.text(), ""),
                    _ => {}
                }
            }
            assert_eq!(at.size(), egui::Vec2::splat(side));
            assert!(at.contains_rect(mark), "{mark:?} in {at:?}");
            assert!((mark.center() - at.center()).length() < 0.5);
        }
    }

    #[test]
    fn a_disabled_primary_button_is_readable_in_the_light_theme() {
        let ctx = egui::Context::default();
        crate::ui::theme::install(&ctx);
        ctx.set_theme(egui::Theme::Light);
        let mut behind = Color32::TRANSPARENT;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            behind = ui.visuals().panel_fill;
            primary_button(ui, "Save", false);
        });
        output.textures_delta.clear();

        let mut fill = behind;
        let mut label = None;
        for clipped in &output.shapes {
            match &clipped.shape {
                egui::epaint::Shape::Rect(r) => fill = fill.blend(r.fill),
                egui::epaint::Shape::Text(t) => {
                    let color = t.override_text_color.unwrap_or_else(|| {
                        match t.galley.job.sections[0].format.color {
                            Color32::PLACEHOLDER => t.fallback_color,
                            color => color,
                        }
                    });
                    label = Some(color.gamma_multiply(t.opacity_factor));
                }
                _ => {}
            }
        }
        let ratio = contrast(fill.blend(label.unwrap()), fill);
        assert!(ratio >= 4.5, "{ratio:.2}:1");
    }

    #[test]
    fn a_primary_button_looks_different_when_hovered_and_pressed() {
        let ctx = egui::Context::default();
        let mut at = egui::Rect::NOTHING;
        let mut fill_with = |events: Vec<egui::Event>| {
            let mut shapes = Vec::new();
            // The hit test uses the widgets of the frame before.
            for events in [events, Vec::new()] {
                let input = egui::RawInput {
                    events,
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    at = primary_button(ui, "Go", true).rect;
                });
                output.textures_delta.clear();
                shapes = output.shapes;
            }
            let fill = shapes
                .iter()
                .find_map(|c| match &c.shape {
                    egui::epaint::Shape::Rect(r) if r.fill != Color32::TRANSPARENT => Some(r.fill),
                    _ => None,
                })
                .unwrap();
            (fill, at.center())
        };

        let (idle, center) = fill_with(Vec::new());
        let (hovered, _) = fill_with(vec![egui::Event::PointerMoved(center)]);
        let (pressed, _) = fill_with(vec![egui::Event::PointerButton {
            pos: center,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(idle != hovered && hovered != pressed && idle != pressed);
    }
}
