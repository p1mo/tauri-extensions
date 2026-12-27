//! Software renderer. Taffy supplies rectangles; this module fills pixels.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::error::{Error, Result};
use crate::native::color::Color;
use crate::native::geom::Rect;
use crate::native::style::LayoutKind;
use crate::native::text::{self, TextLayout};
use crate::native::tree::Interface;

/// A rendered frame in straight RGBA8, top to bottom, left to right.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// `width * height * 4` bytes.
    pub pixels: Vec<u8>,
}

impl Frame {
    /// Pixel at integer coordinates, if in range.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = ((y * self.width + x) * 4) as usize;
        Some([
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ])
    }

    /// Write a PNG file.
    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let file = File::create(path)?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| Error::Native(err.to_string()))?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|err| Error::Native(err.to_string()))?;
        Ok(())
    }

    /// Encode this frame as PNG bytes.
    pub fn png_bytes(&self) -> Result<Vec<u8>> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        let mut encoder = png::Encoder::new(&mut cursor, self.width, self.height);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_filter(png::FilterType::Sub);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| Error::Native(err.to_string()))?;
        writer
            .write_image_data(&self.pixels)
            .map_err(|err| Error::Native(err.to_string()))?;
        drop(writer);
        Ok(cursor.into_inner())
    }
}

pub(crate) fn render(ui: &mut Interface) -> Result<Frame> {
    ui.ensure()?;
    let width = ui.width.round().max(1.0) as u32;
    let height = ui.height.round().max(1.0) as u32;
    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| Error::Native("failed to allocate pixmap".into()))?;
    pixmap.fill(sk_color(ui.background));
    paint(ui, ui_root(ui), &mut pixmap);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for pixel in pixmap.pixels() {
        pixels.extend_from_slice(&unpremultiply(*pixel));
    }
    Ok(Frame {
        width,
        height,
        pixels,
    })
}

fn ui_root(ui: &Interface) -> usize {
    // The root index is private. The first paint walks from the only node with no parent
    // if we stored it; Interface exposes nodes[root] via a method. Use the public accessor.
    ui.root_index()
}

fn paint(ui: &Interface, index: usize, pixmap: &mut Pixmap) {
    let node = &ui.nodes[index];
    let geom = ui.geoms[index];
    if geom.clip.width <= 0.0 || geom.clip.height <= 0.0 {
        return;
    }
    let mut fill = node.style.background;
    if matches!(node.kind, LayoutKind::Button) {
        if let Some(color) = fill {
            fill = Some(if ui.is_pressed(index) {
                color.darken(0.14)
            } else if ui.is_hover(index) {
                color.lighten(0.08)
            } else {
                color
            });
        }
    }
    if let Some(color) = fill {
        fill_round(
            pixmap,
            geom.border,
            node.style.radius,
            color,
            Some(geom.clip),
        );
    }
    if node.style.border.top > 0.0 {
        if let Some(color) = node.style.border_color {
            stroke_round(
                pixmap,
                geom.border,
                node.style.radius,
                node.style.border.top,
                color,
                Some(geom.clip),
            );
        }
    }
    if ui.is_focused(index) && (node.focusable || node.placeholder.is_some()) {
        stroke_round(
            pixmap,
            geom.border,
            node.style.radius,
            2.0,
            Color::rgb(232, 196, 122),
            Some(geom.clip),
        );
    }
    if node.image.is_none() {
        if let Some(content) = visible_text(node) {
            let style = &node.style;
            let inner = geom.border.inset(
                style.padding.left + style.border.left,
                style.padding.top + style.border.top,
                style.padding.right + style.border.right,
                style.padding.bottom + style.border.bottom,
            );
            let is_input = node.placeholder.is_some();
            let is_placeholder = is_input && node.text.as_deref().unwrap_or("").is_empty();
            // Fields stay on one line. The extra pixel absorbs Taffy's rounding.
            let wrap = (!is_input).then_some(inner.width + 1.0);
            let layout: TextLayout = ui.engine.layout(content, style.font_size, wrap, true);
            let color = if is_placeholder {
                style.color.mix(Color::rgb(120, 132, 136), 0.45)
            } else {
                style.color
            };
            // Keep the end of a long value, where typing happens, in view.
            let shift = if is_input && !is_placeholder {
                (layout.width - inner.width).max(0.0)
            } else {
                0.0
            };
            let clip = if is_input {
                Rect::new(inner.x, geom.border.y, inner.width, geom.border.height)
                    .intersect(geom.clip)
                    .unwrap_or(Rect::ZERO)
            } else {
                geom.clip
            };
            let width = pixmap.width();
            let height = pixmap.height();
            let mut target = text::BlitTarget {
                pixels: pixmap.data_mut(),
                width,
                height,
                origin_x: inner.x - shift,
                origin_y: inner.y,
                color,
                clip,
            };
            for glyph in &layout.glyphs {
                text::blit_glyph(&mut target, glyph);
            }
        }
    }
    if let Some(image) = &node.image {
        blit_image(
            pixmap,
            geom.border,
            geom.clip,
            image.width as u32,
            image.height as u32,
            &image.rgba,
        );
    }
    for child in &node.children {
        paint(ui, *child, pixmap);
    }
}

fn visible_text(node: &crate::native::tree::Node) -> Option<&str> {
    if node.image.is_some() {
        return None;
    }
    if node.placeholder.is_some() && node.text.as_deref().unwrap_or("").is_empty() {
        return node.placeholder.as_deref();
    }
    node.text.as_deref()
}

fn fill_round(pixmap: &mut Pixmap, rect: Rect, radius: f32, color: Color, clip: Option<Rect>) {
    let Some(rect) = clip_rect(rect, clip) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(sk_color(color));
    paint.anti_alias = radius > 0.0;
    if radius <= 0.0 {
        if let Some(sk_rect) = tiny_skia::Rect::from_xywh(rect.x, rect.y, rect.width, rect.height) {
            pixmap.fill_rect(sk_rect, &paint, Transform::identity(), None);
        }
        return;
    }
    if let Some(path) = rounded_path(rect, radius) {
        pixmap.fill_path(
            &path,
            &paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn stroke_round(
    pixmap: &mut Pixmap,
    rect: Rect,
    radius: f32,
    width: f32,
    color: Color,
    clip: Option<Rect>,
) {
    let Some(rect) = clip_rect(rect, clip) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(sk_color(color));
    paint.anti_alias = true;
    let stroke = Stroke {
        width: width.max(1.0),
        ..Stroke::default()
    };
    if let Some(path) = rounded_path(rect, radius) {
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn clip_rect(rect: Rect, clip: Option<Rect>) -> Option<Rect> {
    match clip {
        Some(clip) => rect.intersect(clip),
        None => Some(rect),
    }
}

fn rounded_path(rect: Rect, radius: f32) -> Option<tiny_skia::Path> {
    let radius = radius.max(0.0).min(rect.width / 2.0).min(rect.height / 2.0);
    let (x, y, w, h) = (rect.x, rect.y, rect.width, rect.height);
    let mut path = PathBuilder::new();
    if radius <= 0.0 {
        path.move_to(x, y);
        path.line_to(x + w, y);
        path.line_to(x + w, y + h);
        path.line_to(x, y + h);
        path.close();
        return path.finish();
    }
    path.move_to(x + radius, y);
    path.line_to(x + w - radius, y);
    path.quad_to(x + w, y, x + w, y + radius);
    path.line_to(x + w, y + h - radius);
    path.quad_to(x + w, y + h, x + w - radius, y + h);
    path.line_to(x + radius, y + h);
    path.quad_to(x, y + h, x, y + h - radius);
    path.line_to(x, y + radius);
    path.quad_to(x, y, x + radius, y);
    path.close();
    path.finish()
}

fn blit_image(pixmap: &mut Pixmap, dest: Rect, clip: Rect, width: u32, height: u32, rgba: &[u8]) {
    let buffer_width = pixmap.width();
    let buffer_height = pixmap.height();
    let data = pixmap.data_mut();
    for y in 0..height {
        for x in 0..width {
            let src = ((y * width + x) * 4) as usize;
            if src + 3 >= rgba.len() {
                return;
            }
            let px = dest.x + x as f32;
            let py = dest.y + y as f32;
            if !clip.contains(px + 0.5, py + 0.5) {
                continue;
            }
            let dx = px.floor() as i32;
            let dy = py.floor() as i32;
            if dx < 0 || dy < 0 || dx as u32 >= buffer_width || dy as u32 >= buffer_height {
                continue;
            }
            let index = ((dy as u32 * buffer_width + dx as u32) * 4) as usize;
            // The source is straight alpha, the pixmap is premultiplied.
            let alpha = u16::from(rgba[src + 3]);
            let over = |s: u8, d: u8| {
                ((u16::from(s) * alpha + u16::from(d) * (255 - alpha) + 127) / 255) as u8
            };
            for channel in 0..3 {
                data[index + channel] = over(rgba[src + channel], data[index + channel]);
            }
            data[index + 3] = over(255, data[index + 3]);
        }
    }
}

fn sk_color(color: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(color.r, color.g, color.b, color.a)
}

fn unpremultiply(pixel: tiny_skia::PremultipliedColorU8) -> [u8; 4] {
    if pixel.alpha() == 0 {
        return [0, 0, 0, 0];
    }
    if pixel.alpha() == 255 {
        return [pixel.red(), pixel.green(), pixel.blue(), 255];
    }
    let restore = |c: u8| ((c as u16 * 255) / pixel.alpha() as u16).min(255) as u8;
    [
        restore(pixel.red()),
        restore(pixel.green()),
        restore(pixel.blue()),
        pixel.alpha(),
    ]
}
