//! The two colour sets and the switch between them. egui keeps one `Style` per theme, so both
//! are installed once and `apply` only chooses which one is shown.

use eframe::egui::{
    self, Color32, CornerRadius, Stroke, Theme, ThemePreference, Visuals, style::Selection,
};
use ndiv_mod_manager::config::ThemeChoice;

/// Colours the UI code paints with directly, beyond what `Visuals` covers.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub stripe: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub info: Color32,
}

const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x1a, 0x1d, 0x21),
    panel: Color32::from_rgb(0x20, 0x23, 0x28),
    stripe: Color32::from_rgb(0x1e, 0x21, 0x25),
    hover: Color32::from_rgb(0x2a, 0x2e, 0x34),
    line: Color32::from_rgb(0x30, 0x34, 0x3a),
    text: Color32::from_rgb(0xd7, 0xda, 0xde),
    dim: Color32::from_rgb(0x7d, 0x83, 0x8b),
    faint: Color32::from_rgb(0x55, 0x5a, 0x61),
    accent: Color32::from_rgb(0x2e, 0x8b, 0x4e),
    accent_text: Color32::from_rgb(0xf2, 0xfb, 0xf4),
    danger: Color32::from_rgb(0xe0, 0x5a, 0x4f),
    warn: Color32::from_rgb(0xe0, 0xa8, 0x3c),
    info: Color32::from_rgb(0x5a, 0xa9, 0xe6),
};

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xf6, 0xf7, 0xf8),
    panel: Color32::from_rgb(0xec, 0xee, 0xf0),
    stripe: Color32::from_rgb(0xef, 0xf1, 0xf3),
    hover: Color32::from_rgb(0xe2, 0xe6, 0xea),
    line: Color32::from_rgb(0xd5, 0xd9, 0xde),
    text: Color32::from_rgb(0x1f, 0x23, 0x28),
    dim: Color32::from_rgb(0x4d, 0x54, 0x5c),
    faint: Color32::from_rgb(0x5f, 0x66, 0x6e),
    accent: Color32::from_rgb(0x23, 0x7a, 0x41),
    accent_text: Color32::from_rgb(0xff, 0xff, 0xff),
    danger: Color32::from_rgb(0xc2, 0x3b, 0x30),
    warn: Color32::from_rgb(0xa8, 0x6e, 0x00),
    info: Color32::from_rgb(0x1f, 0x6f, 0xb5),
};

impl Palette {
    pub fn of(ui: &egui::Ui) -> Self {
        if ui.visuals().dark_mode { DARK } else { LIGHT }
    }
}

fn visuals(p: Palette, mut v: Visuals) -> Visuals {
    let radius = CornerRadius::same(3);
    v.override_text_color = Some(p.text);
    v.weak_text_color = Some(p.dim);
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.extreme_bg_color = p.panel;
    v.text_edit_bg_color = Some(p.panel);
    v.faint_bg_color = p.stripe;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;
    v.hyperlink_color = p.info;
    v.selection = Selection {
        bg_fill: p.accent.gamma_multiply(0.45),
        stroke: Stroke::new(1.0, p.accent),
    };
    if !v.dark_mode {
        v.disabled_alpha = 0.65;
        // The stroke colours selected text too, so it has to change with the fill.
        v.selection = Selection {
            bg_fill: p.accent.gamma_multiply(0.7),
            stroke: Stroke::new(1.0, p.text),
        };
    }
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.bg_fill = p.bg;
    for (state, fill) in [
        (&mut w.inactive, p.panel),
        (&mut w.hovered, p.hover),
        (&mut w.active, p.hover),
        (&mut w.open, p.hover),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, p.line);
        state.fg_stroke = Stroke::new(1.0, p.text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.dim);
    v
}

/// Installs both themes' looks and spacing. Call once at startup.
pub fn install(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, Visuals::dark()));
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, Visuals::light()));
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 4.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.spacing.interact_size.y = 24.0;
        // A new popup is measured inside this, and the language list is taller than 400.
        s.spacing.default_area_size.y = 500.0;
    });
}

pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::Dark => ThemePreference::Dark,
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The WCAG contrast of `text` on `fill`, both opaque.
    pub(crate) fn contrast(text: Color32, fill: Color32) -> f32 {
        let luminance = |c: Color32| {
            let [r, g, b] = [c.r(), c.g(), c.b()].map(|byte| {
                let v = f32::from(byte) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(text), luminance(fill));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn light_theme_text_is_readable_on_every_background() {
        let ctx = egui::Context::default();
        install(&ctx);
        let v = ctx.style_of(Theme::Light).visuals.clone();
        let text = v.override_text_color.unwrap();
        for fill in [LIGHT.bg, LIGHT.panel, LIGHT.stripe, LIGHT.hover] {
            let disabled = fill.blend(text.gamma_multiply(v.disabled_alpha));
            for (name, color) in [
                ("faint", LIGHT.faint),
                ("dim", LIGHT.dim),
                ("disabled", disabled),
            ] {
                let ratio = contrast(color, fill);
                assert!(ratio >= 4.5, "{name} on {fill:?} is {ratio:.2}:1");
            }
        }
        let selected = LIGHT.panel.blend(v.selection.bg_fill);
        for color in [text, v.selection.stroke.color] {
            let ratio = contrast(color, selected);
            assert!(ratio >= 4.5, "selected {color:?} is {ratio:.2}:1");
        }
    }
}
