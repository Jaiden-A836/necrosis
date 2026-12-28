//! CPU picture with shapes and bitmap text, drawn over the 3D view, and PNG export.
//! Colors are 0x00RRGGBB. The top byte of a pixel is how see-through it is, so
//! plain colors are solid and `CLEAR` shows the 3D view behind.
#![allow(dead_code)]

use font8x8::UnicodeFonts;

/// Keys the game listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    A,
    C,
    D,
    E,
    F,
    G,
    H,
    V,
    M,
    Q,
    R,
    S,
    W,
    X,
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    F1,
    F11,
    Up,
    Down,
    Left,
    Right,
    Space,
    Enter,
    Escape,
    Tab,
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    LeftSuper,
    RightSuper,
}

/// A pixel that shows whatever is behind the canvas.
pub const CLEAR: u32 = 0xFF00_0000;

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let f = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        ((x + (y - x) * t) as u32) << s
    };
    f(16) | f(8) | f(0)
}

/// `c` at opacity `a` laid over a pixel that may itself be see-through.
fn over(under: u32, c: u32, a: f32) -> u32 {
    if under >> 24 == 0 {
        return mix(under, c, a);
    }
    let a = a.clamp(0.0, 1.0);
    let kept = (1.0 - (under >> 24) as f32 / 255.0) * (1.0 - a);
    let solid = a + kept;
    if solid <= 0.0 {
        return CLEAR;
    }
    let see_through = ((1.0 - solid) * 255.0).round() as u32;
    see_through << 24 | mix(under, c, a / solid)
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0; w * h],
        }
    }
    /// Width and height as signed layout coordinates.
    pub fn size(&self) -> (i32, i32) {
        (self.w as i32, self.h as i32)
    }
    pub fn clear(&mut self, c: u32) {
        self.px.fill(c);
    }
    pub fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    pub fn blend(&mut self, x: i32, y: i32, c: u32, a: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let p = &mut self.px[y as usize * self.w + x as usize];
            *p = over(*p, c, a);
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rows(x, y, w, h, |line| line.fill(c));
    }
    pub fn rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: f32) {
        // Whole-screen washes are common, so blend two channels at a time.
        let k = (a.clamp(0.0, 1.0) * 256.0) as u32;
        let (rb, g) = ((c & 0xFF_00FF) * k, (c & 0x00_FF00) * k);
        self.rows(x, y, w, h, |line| {
            for p in line {
                if *p >> 24 != 0 {
                    *p = over(*p, c, a);
                    continue;
                }
                let under = 256 - k;
                *p = ((((*p & 0xFF_00FF) * under + rb) >> 8) & 0xFF_00FF)
                    | ((((*p & 0x00_FF00) * under + g) >> 8) & 0x00_FF00);
            }
        });
    }

    /// Calls `f` with each visible row of a rectangle.
    fn rows(&mut self, x: i32, y: i32, w: i32, h: i32, mut f: impl FnMut(&mut [u32])) {
        let left = (x.max(0) as usize).min(self.w);
        let right = (x.saturating_add(w).max(0) as usize).min(self.w);
        let top = (y.max(0) as usize).min(self.h);
        let bottom = (y.saturating_add(h).max(0) as usize).min(self.h);
        if left >= right {
            return;
        }
        for yy in top..bottom {
            f(&mut self.px[yy * self.w + left..yy * self.w + right]);
        }
    }
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        let (mut x, mut y) = (x0, y0);
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
        let mut err = dx + dy;
        for _ in 0..20_000 {
            self.set(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        for y in -r..=r {
            let half = (((r * r - y * y) as f32).sqrt()) as i32;
            self.rect(cx - half, cy + y, half * 2 + 1, 1, c);
        }
    }
    pub fn ring(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        let n = (r.max(1) * 7) as usize;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            self.set(
                cx + (a.cos() * r as f32) as i32,
                cy + (a.sin() * r as f32) as i32,
                c,
            );
        }
    }
    /// Filled convex or concave polygon (even-odd scanline).
    pub fn poly(&mut self, pts: &[(i32, i32)], c: u32) {
        if pts.len() < 3 {
            return;
        }
        let min = pts.iter().map(|p| p.1).min().unwrap().max(0);
        let max = pts
            .iter()
            .map(|p| p.1)
            .max()
            .unwrap()
            .min(self.h as i32 - 1);
        let mut xs = Vec::with_capacity(pts.len());
        for y in min..=max {
            xs.clear();
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                    let t = (y - a.1) as f32 / (b.1 - a.1) as f32;
                    xs.push((a.0 as f32 + t * (b.0 - a.0) as f32) as i32);
                }
            }
            xs.sort_unstable();
            for &[a, b] in xs.as_chunks::<2>().0 {
                self.rect(a, y, b - a + 1, 1, c);
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, c: u32) {
        let mut cx = x;
        for ch in s.chars() {
            if let Some(g) = font8x8::BASIC_FONTS.get(ch) {
                for (row, bits) in g.iter().enumerate() {
                    for col in 0..8 {
                        if bits & (1 << col) != 0 {
                            self.rect(cx + col * scale, y + row as i32 * scale, scale, scale, c);
                        }
                    }
                }
            }
            cx += 8 * scale;
        }
    }
    pub fn text_width(s: &str, scale: i32) -> i32 {
        s.chars().count() as i32 * 8 * scale
    }
    pub fn text_center(&mut self, cx: i32, y: i32, s: &str, scale: i32, c: u32) {
        self.text(cx - Self::text_width(s, scale) / 2, y, s, scale, c);
    }
    pub fn save_png(&self, path: &str) -> std::io::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut enc = png::Encoder::new(file, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let data: Vec<u8> = self
            .px
            .iter()
            .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
            .collect();
        enc.write_header()?.write_image_data(&data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_on_a_clear_canvas_keeps_the_view_behind() {
        let mut cv = Canvas::new(2, 1);
        cv.clear(CLEAR);
        cv.blend(0, 0, rgb(200, 100, 50), 0.5);
        assert_eq!(cv.px[0] >> 24, 128);
        assert_eq!(cv.px[0] & 0xFF_FFFF, rgb(200, 100, 50));
        cv.rect_alpha(0, 0, 1, 1, rgb(0, 0, 0), 1.0);
        assert_eq!(cv.px, [0, CLEAR]);
    }
}
