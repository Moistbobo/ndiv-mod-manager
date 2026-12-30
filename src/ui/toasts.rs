//! Messages that pop up over the window's bottom right corner and go away by themselves.

use eframe::egui::{self, Align2, Id, Order, RichText, Sense, Stroke, vec2};

use super::theme::Palette;

/// Seconds a toast stays.
const LASTS: f64 = 6.0;
const FADE_IN: f64 = 0.15;
const FADE_OUT: f64 = 0.4;
const MAX: usize = 4;

struct Toast {
    text: String,
    /// When it was first drawn.
    born: Option<f64>,
}

#[derive(Default)]
pub struct Toasts {
    shown: Vec<Toast>,
    /// The top of this frame's bottom bar, whose buttons a toast must not cover.
    floor: Option<f32>,
}

impl Toasts {
    /// Said again, a message comes back as new, so that a repeated press is seen.
    pub fn push(&mut self, text: &str) {
        self.shown.retain(|t| t.text != text);
        self.shown.push(Toast {
            text: text.to_owned(),
            born: None,
        });
        if self.shown.len() > MAX {
            self.shown.remove(0);
        }
    }

    pub fn clear(&mut self) {
        self.shown.clear();
    }

    /// A page with a bar of buttons along its bottom calls this on every frame it draws it.
    pub fn keep_above(&mut self, y: f32) {
        self.floor = Some(y);
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Above the status bar, or above the page's own bar.
        let floor = self.floor.take();
        let lift = floor.map_or(-40.0, |y| {
            (y - ctx.content_rect().bottom() - 8.0).min(-40.0)
        });
        self.shown
            .retain(|t| t.born.is_none_or(|born| now - born < LASTS));
        if self.shown.is_empty() {
            return;
        }
        let mut closed = None;
        egui::Area::new(Id::unique("toasts"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, lift))
            .show(ctx, |ui| {
                let pal = Palette::of(ui);
                ui.spacing_mut().item_spacing.y = 8.0;
                for (n, toast) in self.shown.iter_mut().enumerate() {
                    let born = *toast.born.get_or_insert(now);
                    let age = now - born;
                    let left = LASTS - age;
                    // The first frame is already partly visible.
                    let alpha = (age / FADE_IN + 0.3).min(left / FADE_OUT).clamp(0.0, 1.0);
                    let shown = ui
                        .scope(|ui| {
                            ui.multiply_opacity(alpha as f32);
                            egui::Frame::new()
                                .fill(pal.panel)
                                .stroke(Stroke::new(1.5, pal.accent))
                                .corner_radius(6)
                                .inner_margin(egui::Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width(340.0);
                                    let text = RichText::new(&toast.text).color(pal.text);
                                    ui.add(egui::Label::new(text).wrap().selectable(false));
                                });
                        })
                        .response;
                    if shown.interact(Sense::click()).clicked() {
                        closed = Some(n);
                    }
                    let fading = age < FADE_IN || left < FADE_OUT;
                    let wait = if fading { 0.0 } else { left - FADE_OUT };
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
                }
            });
        if let Some(n) = closed {
            self.shown.remove(n);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn_at(toasts: &mut Toasts, ctx: &egui::Context, time: f64) -> Vec<String> {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| toasts.show(ui.ctx()));
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_toast_goes_away_and_comes_back_when_said_again() {
        let ctx = egui::Context::default();
        let mut toasts = Toasts::default();
        toasts.push("Copied");
        // An area is only measured on its first frame.
        drawn_at(&mut toasts, &ctx, 0.0);
        assert_eq!(drawn_at(&mut toasts, &ctx, 1.0), ["Copied"]);
        assert!(drawn_at(&mut toasts, &ctx, LASTS + 1.0).is_empty());

        toasts.push("Copied");
        drawn_at(&mut toasts, &ctx, 20.0);
        assert_eq!(drawn_at(&mut toasts, &ctx, 21.0), ["Copied"]);
    }
}
