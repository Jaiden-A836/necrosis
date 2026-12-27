//! Anti-aliased scaling of the 8x8 font, panels and buttons.

use crate::gfx::{rgb, Canvas};
use font8x8::UnicodeFonts;

/// Text cell sizes (width, height).
pub const SMALL: (i32, i32) = (7, 14);
pub const LABEL: (i32, i32) = (8, 16);
pub const TITLE: (i32, i32) = (14, 24);
pub const HERO: (i32, i32) = (22, 36);

fn bitmap(c: char) -> [u8; 8] {
    font8x8::BASIC_FONTS
        .get(c)
        .or_else(|| font8x8::BLOCK_FONTS.get(c))
        .or_else(|| font8x8::LATIN_FONTS.get(c))
        .unwrap_or([0; 8])
}

/// Coverage mask of a glyph resampled to `w` x `h`.
pub fn glyph_mask(c: char, w: usize, h: usize) -> Vec<u8> {
    const N: usize = 4;
    let bits = bitmap(c);
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut hits = 0;
            for sy in 0..N {
                for sx in 0..N {
                    let gx = (x * N + sx) * 8 / (w * N);
                    let gy = (y * N + sy) * 8 / (h * N);
                    hits += usize::from(bits[gy] >> gx & 1);
                }
            }
            out[y * w + x] = (hits * 255 / (N * N)) as u8;
        }
    }
    out
}

pub fn width(s: &str, size: (i32, i32)) -> i32 {
    s.chars().count() as i32 * size.0
}

fn glyphs(canvas: &mut Canvas, x: i32, y: i32, s: &str, size: (i32, i32), color: u32) {
    for (i, ch) in s.chars().enumerate() {
        if ch == ' ' {
            continue;
        }
        let mask = glyph_mask(ch, size.0 as usize, size.1 as usize);
        let ox = x + i as i32 * size.0;
        for (j, &m) in mask.iter().enumerate() {
            if m > 0 {
                let j = j as i32;
                canvas.blend(ox + j % size.0, y + j / size.0, color, f32::from(m) / 255.0);
            }
        }
    }
}

/// Text with a drop shadow.
pub fn text(canvas: &mut Canvas, x: i32, y: i32, s: &str, size: (i32, i32), color: u32) {
    glyphs(canvas, x + 1, y + 1, s, size, 0);
    glyphs(canvas, x, y, s, size, color);
}

pub fn center(canvas: &mut Canvas, cx: i32, y: i32, s: &str, size: (i32, i32), color: u32) {
    text(canvas, cx - width(s, size) / 2, y, s, size, color);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub fn panel(canvas: &mut Canvas, r: Rect, fill: u32, alpha: f32, border: u32, thickness: i32) {
    canvas.rect_alpha(r.x, r.y, r.w, r.h, fill, alpha);
    for i in 0..thickness {
        canvas.frame(r.x + i, r.y + i, r.w - 2 * i, r.h - 2 * i, border);
    }
}

/// A menu row. A label of the form `NAME: VALUE` is split to both ends.
pub fn button(canvas: &mut Canvas, r: Rect, label: &str, selected: bool, danger: bool) {
    let accent = if danger {
        rgb(255, 105, 95)
    } else {
        rgb(190, 245, 140)
    };
    let color = if selected {
        rgb(255, 255, 235)
    } else {
        rgb(180, 205, 170)
    };
    if selected {
        canvas.rect_alpha(r.x, r.y, r.w, r.h, accent, 0.16);
        canvas.rect(r.x, r.y, 3, r.h, accent);
    }
    let y = r.y + (r.h - LABEL.1) / 2;
    match label.split_once(": ") {
        Some((name, value)) => {
            text(canvas, r.x + 14, y, name, LABEL, color);
            let x = r.x + r.w - 14 - width(value, LABEL);
            text(canvas, x, y, value, LABEL, accent);
        }
        None => text(canvas, r.x + 14, y, label, LABEL, color),
    }
}
