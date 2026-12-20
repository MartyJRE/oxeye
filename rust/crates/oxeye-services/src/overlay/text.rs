//! Glyph rendering with `ab_glyph`, blended straight into a `tiny_skia::Pixmap`.

use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use tiny_skia::Pixmap;

use crate::theme::Rgba;

const OPEN_SANS: &[u8] = include_bytes!("../../assets/OpenSans-Regular.ttf");

#[derive(Clone)]
pub struct Fonts {
    primary: FontArc,
    fallback: Option<FontArc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub size: i32,
    pub bold: bool,
    pub color: Rgba,
}

/// A run of text in one colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub color: Rgba,
}

impl Span {
    pub fn new(text: impl Into<String>, color: Rgba) -> Self {
        Self { text: text.into(), color }
    }
}

impl Fonts {
    pub fn bundled() -> Self {
        Self { primary: FontArc::try_from_slice(OPEN_SANS).expect("bundled font is valid"), fallback: None }
    }

    /// Glyphs missing from Open Sans (CJK, Cyrillic variants, ...) are taken from this font.
    pub fn with_fallback(mut self, font_data: Vec<u8>) -> Result<Self, ab_glyph::InvalidFont> {
        self.fallback = Some(FontArc::try_from_vec(font_data)?);
        Ok(self)
    }

    fn scale(&self, size: i32) -> PxScale {
        self.scale_for(&self.primary, size)
    }

    fn pick(&self, c: char) -> &FontArc {
        match &self.fallback {
            Some(fallback) if self.primary.glyph_id(c).0 == 0 && fallback.glyph_id(c).0 != 0 => fallback,
            _ => &self.primary,
        }
    }

    /// Height of a line of text at this size, rounded up like Swing's font metrics.
    pub fn line_height(&self, size: i32) -> i32 {
        let scaled = self.primary.as_scaled(self.scale(size));
        (scaled.height() + scaled.line_gap()).ceil() as i32
    }

    pub fn width(&self, text: &str, size: i32) -> f32 {
        let mut width = 0.0;
        let mut previous: Option<(&FontArc, ab_glyph::GlyphId)> = None;
        for c in text.chars() {
            let font = self.pick(c);
            let scaled = font.as_scaled(self.scale_for(font, size));
            let id = scaled.glyph_id(c);
            if let Some((prev_font, prev_id)) = previous {
                if std::ptr::eq(prev_font, font) {
                    width += scaled.kern(prev_id, id);
                }
            }
            width += scaled.h_advance(id);
            previous = Some((font, id));
        }
        width
    }

    /// Java font sizes are em sizes in pixels; ab_glyph scales by the ascent+descent height instead.
    fn scale_for(&self, font: &FontArc, size: i32) -> PxScale {
        let units_per_em = font.units_per_em().unwrap_or(1000.0);
        PxScale::from(size as f32 * font.height_unscaled() / units_per_em)
    }

    /// Draws `text` with its left edge at `x`, vertically centred in `y..y + height`. Returns the advance.
    pub fn draw(&self, pixmap: &mut Pixmap, text: &str, style: TextStyle, x: f32, y: i32, height: i32) -> f32 {
        let TextStyle { size, bold, color } = style;
        let primary = self.primary.as_scaled(self.scale(size));
        let baseline = y as f32 + (height as f32 - primary.height()) / 2.0 + primary.ascent();
        let mut cursor = x;
        let mut previous: Option<(&FontArc, ab_glyph::GlyphId)> = None;
        for c in text.chars() {
            let font = self.pick(c);
            let scaled = font.as_scaled(self.scale_for(font, size));
            let id = scaled.glyph_id(c);
            if let Some((prev_font, prev_id)) = previous {
                if std::ptr::eq(prev_font, font) {
                    cursor += scaled.kern(prev_id, id);
                }
            }
            // Open Sans is only bundled in the regular weight; Java emboldens it synthetically too.
            let offsets: &[f32] = if bold { &[0.0, size as f32 / 28.0] } else { &[0.0] };
            for dx in offsets {
                let shifted = id.with_scale_and_position(scaled.scale(), point(cursor + dx, baseline));
                if let Some(outlined) = font.outline_glyph(shifted) {
                    let bounds = outlined.px_bounds();
                    outlined.draw(|gx, gy, coverage| {
                        blend(
                            pixmap,
                            bounds.min.x as i32 + gx as i32,
                            bounds.min.y as i32 + gy as i32,
                            color,
                            coverage,
                        );
                    });
                }
            }
            cursor += scaled.h_advance(id);
            previous = Some((font, id));
        }
        cursor - x
    }
}

/// Source-over blend of `color` at `coverage` onto a premultiplied pixel.
pub fn blend(pixmap: &mut Pixmap, x: i32, y: i32, color: Rgba, coverage: f32) {
    if x < 0 || y < 0 || x >= pixmap.width() as i32 || y >= pixmap.height() as i32 {
        return;
    }
    let alpha = coverage.clamp(0.0, 1.0) * color.a as f32 / 255.0;
    if alpha <= 0.0 {
        return;
    }
    let index = (y as usize * pixmap.width() as usize + x as usize) * 4;
    let data = pixmap.data_mut();
    let inverse = 1.0 - alpha;
    let channels = [color.r, color.g, color.b];
    for (i, c) in channels.iter().enumerate() {
        data[index + i] = (*c as f32 * alpha + data[index + i] as f32 * inverse).round().min(255.0) as u8;
    }
    data[index + 3] = (255.0 * alpha + data[index + 3] as f32 * inverse).round().min(255.0) as u8;
}
