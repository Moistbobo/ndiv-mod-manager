//! The CPU side of a contact sheet: an RGBA canvas and small text rasterizer. Text uses the
//! manager's built-in faces first, then the same Windows CJK faces the UI falls back to, so an
//! exported JPG keeps a pilot's name readable in every language the window speaks.

use std::path::PathBuf;

use ab_glyph::{Font, FontVec, GlyphId, PxScale, ScaleFont, point};
use ndiv_mod_manager::text::{self, Lang};

#[derive(Clone)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, fill: [u8; 3]) -> Self {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            rgba.extend(fill);
            rgba.push(255);
        }
        Self {
            width,
            height,
            rgba,
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
        let x0 = x.max(0).min(self.width as i32);
        let y0 = y.max(0).min(self.height as i32);
        let x1 = (x + w).max(0).min(self.width as i32);
        let y1 = (y + h).max(0).min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend(px, py, color, 1.0);
            }
        }
    }

    /// A vertical gradient inside `rect`, with optional rounded corners left square. The sheet
    /// uses it for the backed cards behind each rendered view.
    pub fn gradient_rect(&mut self, x: i32, y: i32, w: i32, h: i32, top: [u8; 3], bottom: [u8; 3]) {
        let x0 = x.max(0).min(self.width as i32);
        let y0 = y.max(0).min(self.height as i32);
        let x1 = (x + w).max(0).min(self.width as i32);
        let y1 = (y + h).max(0).min(self.height as i32);
        let span = (h.max(2) - 1) as f32;
        for py in y0..y1 {
            let t = ((py - y) as f32 / span).clamp(0.0, 1.0);
            let c = [
                lerp_u8(top[0], bottom[0], t),
                lerp_u8(top[1], bottom[1], t),
                lerp_u8(top[2], bottom[2], t),
                255,
            ];
            for px in x0..x1 {
                self.blend(px, py, c, 1.0);
            }
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
        self.fill_rect(x, y, w, 1, color);
        self.fill_rect(x, y + h - 1, w, 1, color);
        self.fill_rect(x, y, 1, h, color);
        self.fill_rect(x + w - 1, y, 1, h, color);
    }

    pub fn blit(&mut self, x: i32, y: i32, source: &[u8], sw: u32, sh: u32) {
        let x0 = x.max(0).min(self.width as i32);
        let y0 = y.max(0).min(self.height as i32);
        let x1 = (x + sw as i32).max(0).min(self.width as i32);
        let y1 = (y + sh as i32).max(0).min(self.height as i32);
        for py in y0..y1 {
            let sy = (py - y) as u32;
            for px in x0..x1 {
                let sx = (px - x) as u32;
                let s = ((sy * sw + sx) * 4) as usize;
                let alpha = source[s + 3] as f32 / 255.0;
                if alpha <= 0.0 {
                    continue;
                }
                self.blend(
                    px,
                    py,
                    [source[s], source[s + 1], source[s + 2], 255],
                    alpha,
                );
            }
        }
    }

    pub fn blend(&mut self, x: i32, y: i32, color: [u8; 4], coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let a = (coverage * color[3] as f32 / 255.0).clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        for c in 0..3 {
            let dst = self.rgba[i + c] as f32;
            self.rgba[i + c] = (color[c] as f32 * a + dst * (1.0 - a)).round() as u8;
        }
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

pub struct TextRenderer {
    proportional: Vec<FontVec>,
    mono: Vec<FontVec>,
}

impl TextRenderer {
    pub fn new() -> Self {
        let proportional = font_stack(false);
        let mono = font_stack(true);
        Self { proportional, mono }
    }

    fn fonts(&self, mono: bool) -> &[FontVec] {
        if mono { &self.mono } else { &self.proportional }
    }

    pub fn width(&self, text: &str, size: f32, mono: bool) -> f32 {
        let fonts = self.fonts(mono);
        let mut caret = 989.0_f32; // A non-zero start keeps kerning identical to draw().
        let start = caret;
        let mut previous: Option<(usize, GlyphId)> = None;
        for ch in text.chars() {
            let ch = if ch == '\t' { ' ' } else { ch };
            let Some((index, font, id)) = pick(fonts, ch) else {
                caret += size * 0.3;
                previous = None;
                continue;
            };
            let scaled = font.as_scaled(PxScale::from(size));
            if let Some((pi, pid)) = previous
                && pi == index
            {
                caret += scaled.kern(pid, id);
            }
            caret += scaled.h_advance(id);
            previous = Some((index, id));
        }
        caret - start
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        color: [u8; 4],
        mono: bool,
    ) -> f32 {
        let fonts = self.fonts(mono);
        let mut caret = x;
        let mut previous: Option<(usize, GlyphId)> = None;
        for ch in text.chars() {
            let ch = if ch == '\t' { ' ' } else { ch };
            let Some((index, font, id)) = pick(fonts, ch) else {
                caret += size * 0.3;
                previous = None;
                continue;
            };
            let scaled = font.as_scaled(PxScale::from(size));
            if let Some((pi, pid)) = previous
                && pi == index
            {
                caret += scaled.kern(pid, id);
            }
            let glyph = id.with_scale_and_position(size, point(caret, baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, coverage| {
                    canvas.blend(
                        bounds.min.x.round() as i32 + gx as i32,
                        bounds.min.y.round() as i32 + gy as i32,
                        color,
                        coverage,
                    );
                });
            }
            caret += scaled.h_advance(id);
            previous = Some((index, id));
        }
        caret - x
    }

    /// Draws uppercase with extra spacing between letters, as on the small section labels.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_spaced(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        spacing: f32,
        color: [u8; 4],
    ) -> f32 {
        let fonts = &self.proportional;
        let mut caret = x;
        for ch in text.chars() {
            let Some((_, font, id)) = pick(fonts, ch) else {
                caret += size * 0.3 + spacing;
                continue;
            };
            let scaled = font.as_scaled(PxScale::from(size));
            let glyph = id.with_scale_and_position(size, point(caret, baseline));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, coverage| {
                    canvas.blend(
                        bounds.min.x.round() as i32 + gx as i32,
                        bounds.min.y.round() as i32 + gy as i32,
                        color,
                        coverage,
                    );
                });
            }
            caret += scaled.h_advance(id) + spacing;
        }
        caret - x
    }

    /// Draws `text` if it fits; otherwise keeps a prefix and ends it with an ellipsis.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_fitted(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: f32,
        baseline: f32,
        size: f32,
        max_width: f32,
        color: [u8; 4],
        mono: bool,
    ) -> f32 {
        let shown = fit(self, text, size, max_width, mono);
        self.draw(canvas, &shown, x, baseline, size, color, mono)
    }
}

fn fit(renderer: &TextRenderer, text: &str, size: f32, max_width: f32, mono: bool) -> String {
    if renderer.width(text, size, mono) <= max_width {
        return text.to_owned();
    }
    let mut chars: Vec<char> = text.chars().collect();
    let mut cut = String::new();
    while !chars.is_empty() {
        chars.pop();
        while chars.last().is_some_and(|c| c.is_whitespace()) {
            chars.pop();
        }
        cut.clear();
        cut.extend(chars.iter());
        cut.push('…');
        if renderer.width(&cut, size, mono) <= max_width {
            return cut;
        }
    }
    "…".to_owned()
}

fn pick(fonts: &[FontVec], ch: char) -> Option<(usize, &FontVec, GlyphId)> {
    for (index, font) in fonts.iter().enumerate() {
        let id = font.glyph_id(ch);
        if id.0 != 0 {
            return Some((index, font, id));
        }
    }
    None
}

fn font_stack(mono: bool) -> Vec<FontVec> {
    let mut fonts = Vec::new();
    if mono {
        push_font(&mut fonts, epaint_default_fonts::HACK_REGULAR.to_vec());
    } else {
        push_font(&mut fonts, epaint_default_fonts::UBUNTU_LIGHT.to_vec());
    }
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()))
        .join("Fonts");
    let names: &[&str] = match text::lang() {
        Lang::Ko => &[
            "malgun.ttf",
            "gulim.ttc",
            "batang.ttc",
            "msyh.ttc",
            "msjh.ttc",
            "YuGothM.ttc",
        ],
        Lang::Ja => &[
            "YuGothM.ttc",
            "meiryo.ttc",
            "msgothic.ttc",
            "msyh.ttc",
            "msjh.ttc",
            "malgun.ttf",
        ],
        Lang::ZhHant => &[
            "msjh.ttc",
            "mingliu.ttc",
            "msyh.ttc",
            "YuGothM.ttc",
            "malgun.ttf",
        ],
        Lang::ZhHans
        | Lang::En
        | Lang::Es
        | Lang::Ru
        | Lang::PtBr
        | Lang::El
        | Lang::De
        | Lang::Fr
        | Lang::FrCa
        | Lang::Pl
        | Lang::Uk => &[
            "msyh.ttc",
            "simsun.ttc",
            "msjh.ttc",
            "YuGothM.ttc",
            "malgun.ttf",
        ],
    };
    for name in names {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            push_font(&mut fonts, bytes);
        }
    }
    fonts
}

fn push_font(fonts: &mut Vec<FontVec>, bytes: Vec<u8>) {
    if let Ok(font) = FontVec::try_from_vec_and_index(bytes, 0) {
        fonts.push(font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_clipped_by_drawing_a_shorter_prefix() {
        let renderer = TextRenderer::new();
        let shown = fit(
            &renderer,
            "a pilot name that is much too long",
            32.0,
            120.0,
            false,
        );
        assert!(shown.ends_with('…'));
        assert!(renderer.width(&shown, 32.0, false) <= 120.0);
    }

    #[test]
    fn drawing_text_marks_the_canvas() {
        let renderer = TextRenderer::new();
        let mut canvas = Canvas::new(160, 60, [0, 0, 0]);
        renderer.draw(
            &mut canvas,
            "NDIV",
            10.0,
            40.0,
            30.0,
            [255, 255, 255, 255],
            false,
        );
        assert!(canvas.rgba.as_chunks::<4>().0.iter().any(|p| p[0] > 0));
    }
}
