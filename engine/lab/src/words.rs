//! The text in the shape as a picture of cover (0..255) at device pixels, as the web page draws it
//! with a canvas: Inter Medium, centred on the shape, as big as Text size or smaller when it
//! wouldn't fit across it. The engine holds the water over it shallow, and the compositor draws
//! the letters from the same picture, so what shows and what the liquid feels are one.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};

const FONT: &[u8] = include_bytes!("../assets/Inter-Medium.ttf");

/// The cover picture, `w` × `h`, for `text` in a shape `2 hx` × `2 hy` points, at `dpr` device
/// pixels a point and `size` points.
pub fn cover(text: &str, size: f32, hx: f32, hy: f32, dpr: f32) -> (u32, u32, Vec<u8>) {
    let font = FontRef::try_from_slice(FONT).expect("Inter Medium reads");
    let w = (2.0 * hx * dpr).ceil().max(1.0) as u32;
    let h = (2.0 * hy * dpr).ceil().max(1.0) as u32;
    let mut out = vec![0u8; (w * h) as usize];
    if text.is_empty() {
        return (w, h, out);
    }
    let width = |px: f32| {
        let f = font.as_scaled(PxScale::from(px));
        let mut x = 0.0;
        let mut last = None;
        for c in text.chars() {
            let g = f.glyph_id(c);
            if let Some(l) = last {
                x += f.kern(l, g);
            }
            x += f.h_advance(g);
            last = Some(g);
        }
        x
    };
    // As big as Text size, smaller when it wouldn't fit across the shape.
    let room = 2.0 * hx * 0.86;
    let wide = width(size);
    let size = if wide > room {
        (size * room / wide).max(6.0)
    } else {
        size
    };
    let px = size * dpr;
    let f = font.as_scaled(PxScale::from(px));
    let total = width(px);
    // On the box's baseline: the middle, moved by half the font's ascent less its descent.
    let base = h as f32 / 2.0 + (f.ascent() + f.descent()) / 2.0;
    let mut x = w as f32 / 2.0 - total / 2.0;
    let mut last = None;
    for c in text.chars() {
        let id = f.glyph_id(c);
        if let Some(l) = last {
            x += f.kern(l, id);
        }
        let g = id.with_scale_and_position(PxScale::from(px), point(x, base));
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, a| {
                let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                    let i = (py as u32 * w + px as u32) as usize;
                    out[i] = out[i].max((a.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            });
        }
        x += f.h_advance(id);
        last = Some(id);
    }
    (w, h, out)
}

/// How far the text's end (the caret) is right of the shape's middle, points: half its width at
/// the size [`cover`] draws it.
pub fn caret(text: &str, size: f32, hx: f32) -> f32 {
    let font = FontRef::try_from_slice(FONT).expect("Inter Medium reads");
    let f = font.as_scaled(PxScale::from(size));
    let mut x = 0.0;
    let mut last = None;
    for c in text.chars() {
        let g = f.glyph_id(c);
        if let Some(l) = last {
            x += f.kern(l, g);
        }
        x += f.h_advance(g);
        last = Some(g);
    }
    let room = 2.0 * hx * 0.86;
    x.min(room) / 2.0
}
