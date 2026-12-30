//! Puts right-to-left words in their reading order. egui shapes each word, which reads right,
//! but places the words of a line left to right.

use std::sync::Arc;

use eframe::egui::epaint::text::{Glyph, Row};
use eframe::egui::{Context, FullOutput, Plugin, Shape};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

/// Reorders the laid-out text of each frame. Only what is drawn moves: the strings, and so
/// searching and truncating, stay as typed. A text field's caret still follows the unmoved text.
pub struct WordOrder;

impl Plugin for WordOrder {
    fn debug_name(&self) -> &'static str {
        "right-to-left word order"
    }

    fn output_hook(&mut self, _ctx: &Context, output: &mut FullOutput) {
        for clipped in &mut output.shapes {
            reorder(&mut clipped.shape);
        }
    }
}

fn reorder(shape: &mut Shape) {
    match shape {
        Shape::Vec(shapes) => shapes.iter_mut().for_each(reorder),
        Shape::Text(text) if text.galley.job.text.chars().any(is_rtl) => {
            let galley = Arc::make_mut(&mut text.galley);
            let pixels_per_point = galley.pixels_per_point;
            for placed in &mut galley.rows {
                reorder_row(Arc::make_mut(&mut placed.row), pixels_per_point);
            }
        }
        _ => {}
    }
}

fn is_rtl(c: char) -> bool {
    matches!(bidi_class(c), BidiClass::R | BidiClass::AL)
}

/// Whether the two glyphs belong to one right-to-left word, which egui has already put in order.
fn same_word(a: &Glyph, b: &Glyph) -> bool {
    let joins = |c| is_rtl(c) || bidi_class(c) == BidiClass::NSM;
    joins(a.chr) && joins(b.chr)
}

/// Moves whole words and the single characters between them, by the Unicode bidirectional
/// algorithm in a left-to-right line.
fn reorder_row(row: &mut Row, pixels_per_point: f32) {
    let words: Vec<&[Glyph]> = row.glyphs.chunk_by(same_word).collect();
    let line: String = words.iter().map(|word| word[0].chr).collect();
    let info = BidiInfo::new(&line, Some(Level::ltr()));
    let Some(paragraph) = info.paragraphs.first() else {
        return;
    };
    let by_byte = info.reordered_levels(paragraph, paragraph.range.clone());
    let levels: Vec<Level> = line.char_indices().map(|(at, _)| by_byte[at]).collect();

    let starts: Vec<f32> = words.iter().map(|word| word[0].pos.x).collect();
    let end = row
        .glyphs
        .iter()
        .map(|glyph| glyph.max_x())
        .fold(0.0, f32::max);
    let width = |i: usize| starts.get(i + 1).copied().unwrap_or(end) - starts[i];

    let mut shifts = vec![0.0; words.len()];
    let mut x = starts.first().copied().unwrap_or_default();
    for i in BidiInfo::reorder_visual(&levels) {
        shifts[i] = ((x - starts[i]) * pixels_per_point).round() / pixels_per_point;
        x += width(i);
    }

    let shifts: Vec<f32> = words
        .iter()
        .zip(shifts)
        .flat_map(|(word, shift)| std::iter::repeat_n(shift, word.len()))
        .collect();
    for (glyph, shift) in row.glyphs.iter_mut().zip(shifts) {
        glyph.pos.x += shift;
        if !glyph.uv_rect.is_nothing() {
            let first = glyph.first_vertex as usize;
            for vertex in &mut row.visuals.mesh.vertices[first..first + 4] {
                vertex.pos.x += shift;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    /// The words of `text` as drawn, from left to right, each spelled in its own reading order.
    fn drawn(text: &str) -> Vec<String> {
        let ctx = egui::Context::default();
        crate::ui::fonts::install(&ctx, ndiv_mod_manager::text::Lang::En);
        let frame = || {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label(text);
            });
            output.textures_delta.clear();
            output
        };
        frame();
        let output = frame();
        let mut glyphs: Vec<(f32, char)> = Vec::new();
        for clipped in &output.shapes {
            if let egui::Shape::Text(shape) = &clipped.shape {
                for row in &shape.galley.rows {
                    for glyph in &row.row.glyphs {
                        // egui pads a shaped word with glyphs that draw nothing and take no room.
                        if glyph.uv_rect.is_nothing() && glyph.advance_width == 0.0 {
                            continue;
                        }
                        let x = if glyph.uv_rect.is_nothing() {
                            glyph.pos.x
                        } else {
                            let first = glyph.first_vertex as usize;
                            row.row.visuals.mesh.vertices[first].pos.x - glyph.uv_rect.offset.x
                        };
                        glyphs.push((x, glyph.chr));
                    }
                }
            }
        }
        glyphs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let line: String = glyphs.into_iter().map(|(_, chr)| chr).collect();
        line.split(' ')
            .map(|word| {
                if word.chars().any(|c| ('\u{590}'..='\u{8ff}').contains(&c)) {
                    word.chars().rev().collect()
                } else {
                    word.to_owned()
                }
            })
            .collect()
    }

    #[test]
    fn arabic_words_read_right_to_left() {
        assert_eq!(drawn("مرحبا بالعالم"), ["بالعالم", "مرحبا"]);
    }

    #[test]
    fn hebrew_words_read_right_to_left() {
        assert_eq!(drawn("שלום עולם"), ["עולם", "שלום"]);
    }

    #[test]
    fn latin_around_arabic_stays_in_place() {
        assert_eq!(
            drawn("Wolf مرحبا بالعالم mk2"),
            ["Wolf", "بالعالم", "مرحبا", "mk2"]
        );
    }

    #[test]
    fn a_number_after_arabic_reads_left_of_it() {
        assert_eq!(drawn("مرحبا بالعالم 123"), ["123", "بالعالم", "مرحبا"]);
    }
}
