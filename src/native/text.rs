//! Text measurement and rasterization.
//!
//! Glyphs come from the bundled Liberation Sans font via `fontdue`. This is
//! real rasterization (coverage bitmaps and advances), not a placeholder
//! string width. It is not a full shaper: each codepoint is drawn on its own,
//! left to right.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};
use crate::native::color::Color;

const FONT_BYTES: &[u8] = include_bytes!("../../assets/LiberationSans-Regular.ttf");

#[derive(Clone)]
struct Glyph {
    advance: f32,
    width: i32,
    height: i32,
    xmin: i32,
    ymin: i32,
    bitmap: Vec<u8>,
}

struct EngineInner {
    font: fontdue::Font,
    cache: Mutex<HashMap<(char, u16), Glyph>>,
}

/// Shared font engine. Cloning is cheap (`Arc`).
#[derive(Clone)]
pub struct TextEngine {
    inner: Arc<EngineInner>,
}

/// Width constraint passed in from Taffy's measure function.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Constraint {
    /// Longest unwrapped line.
    Max,
    /// Longest single word.
    Min,
    /// Wrap to this width.
    Definite(f32),
}

/// A positioned coverage glyph.
#[derive(Clone, Debug)]
pub(crate) struct PaintedGlyph {
    /// Bitmap left, relative to the text box.
    pub x: f32,
    /// Bitmap top, relative to the text box.
    pub y: f32,
    /// Bitmap width.
    pub width: u32,
    /// Bitmap height.
    pub height: u32,
    /// Coverage samples, row-major, 0..=255.
    pub coverage: Vec<u8>,
}

/// Wrapped text ready to draw.
#[derive(Clone, Debug)]
pub(crate) struct TextLayout {
    /// Width of the widest line.
    pub width: f32,
    /// Total height.
    pub height: f32,
    /// Glyphs.
    pub glyphs: Vec<PaintedGlyph>,
}

impl TextEngine {
    /// Liberation Sans, bundled with the crate.
    pub fn bundled() -> Result<Self> {
        Self::from_bytes(FONT_BYTES)
    }

    /// Load a TTF or OTF font.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map_err(|err| Error::Native(format!("font: {err}")))?;
        Ok(Self {
            inner: Arc::new(EngineInner {
                font,
                cache: Mutex::new(HashMap::new()),
            }),
        })
    }

    pub(crate) fn measure(&self, text: &str, size: f32, constraint: Constraint) -> (f32, f32) {
        let size = size.max(1.0);
        let line = self.line_height(size);
        if text.is_empty() {
            return (0.0, line.ceil());
        }
        match constraint {
            Constraint::Max => {
                let layout = self.layout(text, size, None, false);
                (layout.width, layout.height)
            }
            Constraint::Min => {
                let longest = text
                    .split_whitespace()
                    .map(|word| self.line_width(word, size))
                    .fold(0.0, f32::max);
                let width = if longest == 0.0 {
                    self.line_width(text, size)
                } else {
                    longest
                };
                let height = self.layout(text, size, Some(width), false).height;
                (width.ceil(), height)
            }
            Constraint::Definite(max_width) => {
                let layout = self.layout(text, size, Some(max_width.max(0.0)), false);
                (layout.width, layout.height)
            }
        }
    }

    pub(crate) fn layout(
        &self,
        text: &str,
        size: f32,
        max_width: Option<f32>,
        paint: bool,
    ) -> TextLayout {
        let size = size.max(1.0);
        let line_height = self.line_height(size);
        let ascent = self.ascent(size);
        let mut glyphs = Vec::new();
        let mut line_width = 0.0f32;
        let mut max_line = 0.0f32;
        let mut y = 0.0f32;
        let mut pen_x = 0.0f32;
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0usize;
        while index < chars.len() {
            if chars[index] == '\n' {
                max_line = max_line.max(line_width);
                y += line_height;
                pen_x = 0.0;
                line_width = 0.0;
                index += 1;
                continue;
            }
            let is_space = chars[index].is_whitespace();
            let word_end = if is_space {
                index + 1
            } else {
                let mut end = index;
                while end < chars.len() && !chars[end].is_whitespace() {
                    end += 1;
                }
                end
            };
            let word: String = chars[index..word_end].iter().collect();
            let word_width = self.line_width(&word, size);
            if let Some(max_width) = max_width {
                if pen_x > 0.0 && pen_x + word_width > max_width && !is_space {
                    max_line = max_line.max(line_width);
                    y += line_height;
                    pen_x = 0.0;
                }
            }
            if paint {
                for ch in word.chars() {
                    let glyph = self.glyph(ch, size);
                    let top = y + ascent - glyph.height as f32 - glyph.ymin as f32;
                    glyphs.push(PaintedGlyph {
                        x: pen_x + glyph.xmin as f32,
                        y: top,
                        width: glyph.width.max(0) as u32,
                        height: glyph.height.max(0) as u32,
                        coverage: glyph.bitmap.clone(),
                    });
                    pen_x += glyph.advance;
                }
            } else {
                pen_x += word_width;
            }
            line_width = pen_x;
            index = word_end;
        }
        max_line = max_line.max(line_width);
        let height = if text.is_empty() {
            line_height
        } else {
            y + line_height
        };
        TextLayout {
            width: max_line.ceil().max(0.0),
            height: height.ceil().max(line_height),
            glyphs,
        }
    }

    fn line_width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|ch| self.glyph(ch, size).advance).sum()
    }

    fn line_height(&self, size: f32) -> f32 {
        self.inner
            .font
            .horizontal_line_metrics(size)
            .map(|metrics| metrics.new_line_size)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(size * 1.25)
    }

    fn ascent(&self, size: f32) -> f32 {
        self.inner
            .font
            .horizontal_line_metrics(size)
            .map(|metrics| metrics.ascent)
            .filter(|value| value.is_finite())
            .unwrap_or(size * 0.8)
    }

    fn glyph(&self, ch: char, size: f32) -> Glyph {
        let key = (ch, quantize(size));
        if let Ok(cache) = self.inner.cache.lock() {
            if let Some(glyph) = cache.get(&key) {
                return glyph.clone();
            }
        }
        let px = key.1 as f32 / 2.0;
        let (metrics, bitmap) = self.inner.font.rasterize(ch, px);
        let glyph = Glyph {
            advance: metrics.advance_width,
            width: metrics.width as i32,
            height: metrics.height as i32,
            xmin: metrics.xmin,
            ymin: metrics.ymin,
            bitmap,
        };
        if let Ok(mut cache) = self.inner.cache.lock() {
            cache.insert(key, glyph.clone());
        }
        glyph
    }
}

fn quantize(size: f32) -> u16 {
    (size.clamp(1.0, 512.0) * 2.0).round() as u16
}

/// Blend a coverage glyph onto an RGBA buffer.
pub(crate) fn blit_glyph(target: &mut BlitTarget<'_>, glyph: &PaintedGlyph) {
    if target.color.a == 0 || glyph.width == 0 || glyph.height == 0 {
        return;
    }
    for row in 0..glyph.height {
        for col in 0..glyph.width {
            let coverage = glyph.coverage[(row * glyph.width + col) as usize];
            if coverage == 0 {
                continue;
            }
            let x = (target.origin_x + glyph.x + col as f32).floor() as i32;
            let y = (target.origin_y + glyph.y + row as f32).floor() as i32;
            if x < 0 || y < 0 || x as u32 >= target.width || y as u32 >= target.height {
                continue;
            }
            if !target.clip.contains(x as f32 + 0.5, y as f32 + 0.5) {
                continue;
            }
            let index = ((y as u32 * target.width + x as u32) * 4) as usize;
            blend(&mut target.pixels[index..index + 4], target.color, coverage);
        }
    }
}

/// Pixel buffer a glyph is stamped into.
pub(crate) struct BlitTarget<'a> {
    /// Straight or premultiplied RGBA, row-major.
    pub pixels: &'a mut [u8],
    /// Buffer width in pixels.
    pub width: u32,
    /// Buffer height in pixels.
    pub height: u32,
    /// Glyph origin, window coordinates.
    pub origin_x: f32,
    /// Glyph origin, window coordinates.
    pub origin_y: f32,
    /// Text color.
    pub color: Color,
    /// Pixels outside this rectangle are skipped.
    pub clip: crate::native::geom::Rect,
}

fn blend(dst: &mut [u8], src: Color, coverage: u8) {
    let alpha = (src.a as u16 * coverage as u16 / 255) as u8;
    if alpha == 255 {
        dst[0] = src.r;
        dst[1] = src.g;
        dst[2] = src.b;
        dst[3] = 255;
        return;
    }
    let inv = 255 - alpha as u16;
    let mix = |s: u8, d: u8| ((s as u16 * alpha as u16 + d as u16 * inv) / 255) as u8;
    dst[0] = mix(src.r, dst[0]);
    dst[1] = mix(src.g, dst[1]);
    dst[2] = mix(src.b, dst[2]);
    // Source-over: coverage is already part of `alpha`.
    dst[3] = mix(255, dst[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_measures() {
        let engine = TextEngine::bundled().unwrap();
        let (wide, short_h) = engine.measure("hello world", 16.0, Constraint::Max);
        let (narrow, tall_h) = engine.measure("hello world", 16.0, Constraint::Definite(20.0));
        assert!(wide > narrow);
        assert!(tall_h > short_h);
        let (min_w, _) = engine.measure("hello world", 16.0, Constraint::Min);
        assert!(min_w < wide);
        assert!(min_w > 0.0);
    }
}
