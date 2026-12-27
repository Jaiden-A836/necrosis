//! Three CPU passes: box rasterizer (color, depth, normal), ASCII glyph mapper with
//! edge detection, and CRT post-processing.

use crate::gfx::Canvas;
use crate::scene::Cube;
use crate::ui;
use crate::{HEIGHT, WIDTH};
use std::num::NonZeroUsize;

const CW: usize = 8;
const CH: usize = 12;
const NEAR: f32 = 0.2;

pub const RAMPS: [(&str, &str); 5] = [
    ("CLASSIC DENSE", " .:-=+*#%@"),
    ("BLOCKS & SHADE", " ░▒▓█"),
    ("MATRIX / TECH", " .·:;+*01#"),
    ("MINIMAL DOT", " .oO0@"),
    ("BLUEPRINT", " .-=/+X#"),
];

pub const PALETTES: [&str; 5] = [
    "TRUE COLOR",
    "PHOSPHOR GREEN",
    "AMBER TERMINAL",
    "CYBER SYNTH",
    "BLUEPRINT CAD",
];

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub ramp: usize,
    pub palette: usize,
    pub curve: f32,
    pub scanlines: f32,
    pub chromatic: f32,
    pub bloom: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub ambient: f32,
    pub flashlight: bool,
}

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-5);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A vertex in view space that remembers its world position.
#[derive(Clone, Copy)]
struct Vert {
    view: V3,
    world: V3,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Renderer {
    /// Output size; the scene is rasterized at half of it.
    w: usize,
    h: usize,
    sw: usize,
    sh: usize,
    color: Vec<V3>,
    depth: Vec<f32>,
    normal: Vec<V3>,
    ascii: Vec<V3>,
    /// Coverage masks (CW x CH) for every glyph of every ramp, then the four edge glyphs.
    glyphs: Vec<(usize, Vec<Vec<u8>>)>,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    pub fn new() -> Self {
        let glyphs = RAMPS
            .iter()
            .map(|(_, ramp)| {
                let chars: Vec<char> = ramp.chars().chain("|/-\\".chars()).collect();
                let masks = chars.iter().map(|&c| ui::glyph_mask(c, CW, CH)).collect();
                (ramp.chars().count(), masks)
            })
            .collect();
        let mut renderer = Renderer {
            w: 0,
            h: 0,
            sw: 0,
            sh: 0,
            color: Vec::new(),
            depth: Vec::new(),
            normal: Vec::new(),
            ascii: Vec::new(),
            glyphs,
        };
        renderer.resize(WIDTH, HEIGHT);
        renderer
    }

    fn resize(&mut self, w: usize, h: usize) {
        if (w, h) == (self.w, self.h) {
            return;
        }
        (self.w, self.h) = (w, h);
        (self.sw, self.sh) = ((w / 2).max(1), (h / 2).max(1));
        let pixels = self.sw * self.sh;
        self.color.resize(pixels, [0.0; 3]);
        self.depth.resize(pixels, 0.0);
        self.normal.resize(pixels, [0.0; 3]);
        self.ascii.resize(w * h, [0.0; 3]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        cubes: &[Cube],
        background: V3,
        cam: &Camera,
        light: Light,
        style: &Style,
        time: f32,
    ) {
        self.resize(canvas.w, canvas.h);
        self.raster(cubes, background, cam, light);
        self.ascii_pass(style);
        self.post(canvas, style, time);
    }

    fn raster(&mut self, cubes: &[Cube], background: V3, cam: &Camera, light: Light) {
        self.color.fill(background);
        self.depth.fill(1000.0);
        self.normal.fill([0.0, 0.0, 1.0]);

        let fwd = norm(sub(cam.target, cam.eye));
        let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
        let up = cross(right, fwd);
        let focal = self.sh as f32 * 0.5 / (cam.fov.to_radians() * 0.5).tan();
        let to_view = |w: V3| {
            let d = sub(w, cam.eye);
            Vert {
                view: [dot(d, right), dot(d, up), dot(d, fwd)],
                world: w,
            }
        };

        // Nearest first, so hidden pixels are rejected before shading.
        let mut order: Vec<(f32, usize)> = cubes
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let d = sub(c.pos, cam.eye);
                (dot(d, d), i)
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (_, i) in order {
            let cube = &cubes[i];
            let (s, c) = cube.yaw.sin_cos();
            let h = [cube.size[0] * 0.5, cube.size[1] * 0.5, cube.size[2] * 0.5];
            let ax = [c, 0.0, s];
            let ay = [0.0, 1.0, 0.0];
            let az = [-s, 0.0, c];
            let axes = [ax, ay, az];
            for axis in 0..3 {
                for sign in [-1.0f32, 1.0] {
                    let n = [
                        axes[axis][0] * sign,
                        axes[axis][1] * sign,
                        axes[axis][2] * sign,
                    ];
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let center = [0, 1, 2].map(|k| cube.pos[k] + n[k] * h[axis]);
                    if dot(n, sub(center, cam.eye)) >= 0.0 {
                        continue;
                    }
                    let corners =
                        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(
                            |(a, b): (f32, f32)| {
                                to_view([0, 1, 2].map(|k| {
                                    center[k] + axes[u][k] * a * h[u] + axes[v][k] * b * h[v]
                                }))
                            },
                        );
                    let poly = clip_near(&corners);
                    for k in 1..poly.len().saturating_sub(1) {
                        self.triangle(
                            [poly[0], poly[k], poly[k + 1]],
                            focal,
                            n,
                            cube,
                            cam.eye,
                            fwd,
                            light,
                        );
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn triangle(
        &mut self,
        tri: [Vert; 3],
        focal: f32,
        n: V3,
        cube: &Cube,
        eye: V3,
        fwd: V3,
        light: Light,
    ) {
        let p = tri.map(|v| {
            let iz = 1.0 / v.view[2];
            [
                self.sw as f32 * 0.5 + v.view[0] * focal * iz,
                self.sh as f32 * 0.5 - v.view[1] * focal * iz,
                iz,
            ]
        });
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-6 {
            return;
        }
        let min_x = p[0][0].min(p[1][0]).min(p[2][0]).floor().max(0.0) as usize;
        let max_x = p[0][0].max(p[1][0]).max(p[2][0]).ceil().min(self.sw as f32) as usize;
        let min_y = p[0][1].min(p[1][1]).min(p[2][1]).floor().max(0.0) as usize;
        let max_y = p[0][1].max(p[1][1]).max(p[2][1]).ceil().min(self.sh as f32) as usize;

        let sun = norm([0.55, 0.82, 0.45]);
        let hemi = 0.5 + 0.5 * n[1];
        let base = (0.32 + 0.30 * hemi + 0.78 * dot(n, sun).max(0.0)) * light.ambient;
        let emit = cube.emissive * light.ambient.max(0.35);
        let wp = tri.map(|v| [0, 1, 2].map(|k| v.world[k] / v.view[2]));

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let edge = |a: [f32; 3], b: [f32; 3]| {
                    ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area
                };
                let w0 = edge(p[1], p[2]);
                let w1 = edge(p[2], p[0]);
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let z = 1.0 / (w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2]);
                let i = y * self.sw + x;
                if z >= self.depth[i] {
                    continue;
                }
                let mut spot = 0.0;
                if light.flashlight {
                    let world =
                        [0, 1, 2].map(|k| (w0 * wp[0][k] + w1 * wp[1][k] + w2 * wp[2][k]) * z);
                    let d = sub(world, eye);
                    let dist = dot(d, d).sqrt().max(1e-4);
                    let dir = [d[0] / dist, d[1] / dist, d[2] / dist];
                    let cone = smooth(0.76, 0.96, dot(dir, fwd));
                    if cone > 0.0 {
                        let atten = 1.0 / (1.0 + 0.075 * dist + 0.022 * dist * dist);
                        spot = cone * atten * (-dot(n, dir)).max(0.18) * 2.15;
                    }
                }
                let tint = [1.0, 0.96, 0.85];
                self.color[i] = [0, 1, 2]
                    .map(|k| (cube.color[k] * (base + tint[k] * spot + emit)).clamp(0.0, 1.0));
                self.depth[i] = z;
                self.normal[i] = n;
            }
        }
    }

    fn ascii_pass(&mut self, style: &Style) {
        let mut out = std::mem::take(&mut self.ascii);
        let (w, this) = (self.w, &*self);
        // Whole rows of glyph cells per band, so threads never share a cell.
        let cell_rows = this.h.div_ceil(CH).div_ceil(threads());
        std::thread::scope(|scope| {
            for (band, pixels) in out.chunks_mut(cell_rows * CH * w).enumerate() {
                scope.spawn(move || {
                    for (i, line) in pixels.chunks_mut(CH * w).enumerate() {
                        this.ascii_row(line, band * cell_rows + i, style);
                    }
                });
            }
        });
        self.ascii = out;
    }

    /// One row of glyph cells. The last row and column may be cut off.
    fn ascii_row(&self, out: &mut [[f32; 3]], row: usize, style: &Style) {
        let (ramp_len, masks) = &self.glyphs[style.ramp % RAMPS.len()];
        let ramp_len = *ramp_len;
        let (sw, sh) = (self.sw, self.sh);
        let scale = sw as f32 / self.w as f32;
        let (stx, sty) = (CW as f32 * 0.65 * scale, CH as f32 * 0.65 * scale);
        let at = |x: f32, y: f32| {
            (y.clamp(0.0, (sh - 1) as f32) as usize) * sw + x.clamp(0.0, (sw - 1) as f32) as usize
        };
        for col in 0..self.w.div_ceil(CW) {
            let cx = (col * CW + CW / 2) as f32 * scale;
            let cy = (row * CH + CH / 2) as f32 * scale;
            let mut avg = [0.0f32; 3];
            for dy in [-0.5, 0.0, 0.5] {
                for dx in [-0.5, 0.0, 0.5] {
                    let c = self.color[at(cx + dx * stx, cy + dy * sty)];
                    for k in 0..3 {
                        avg[k] += c[k] / 9.0;
                    }
                }
            }
            let lum = 0.299 * avg[0] + 0.587 * avg[1] + 0.114 * avg[2];

            let d =
                |dx: f32, dy: f32| (self.depth[at(cx + dx * stx, cy + dy * sty)] / 120.0).min(1.0);
            let gx = (-d(-1.0, -1.0) + d(1.0, -1.0) - 2.0 * d(-1.0, 0.0) + 2.0 * d(1.0, 0.0)
                - d(-1.0, 1.0)
                + d(1.0, 1.0))
                * 12.0;
            let gy = (-d(-1.0, -1.0) - 2.0 * d(0.0, -1.0) - d(1.0, -1.0)
                + d(-1.0, 1.0)
                + 2.0 * d(0.0, 1.0)
                + d(1.0, 1.0))
                * 12.0;
            let l = |a: usize, b: usize| {
                let (a, b) = (self.color[a], self.color[b]);
                (a[0] + a[1] + a[2] - b[0] - b[1] - b[2]) * 0.333
            };
            let right = at(cx + stx, cy);
            let left = at(cx - stx, cy);
            let down = at(cx, cy + sty);
            let up = at(cx, cy - sty);
            let nlen = |a: usize, b: usize| {
                let v = sub(self.normal[a], self.normal[b]);
                dot(v, v).sqrt()
            };
            let (ndx, ndy) = (nlen(right, left), nlen(down, up));
            let bump = |d: f32, n: f32| {
                if n > 0.35 {
                    (d + 0.001).signum() * n * 0.7
                } else {
                    0.0
                }
            };
            let ex = gx + l(right, left) * 1.6 + bump(gx, ndx);
            let ey = gy + l(down, up) * 1.6 + bump(gy, ndy);
            let edge = ex.hypot(ey) + (ndx + ndy) * 0.38 > 0.46;

            let glyph = if edge {
                let ang = ey.atan2(ex) + std::f32::consts::PI;
                let oct = (ang / std::f32::consts::FRAC_PI_4 + 0.5).floor() as usize % 4;
                ramp_len + oct
            } else {
                let m = (lum * 1.12).clamp(0.01, 1.0).powf(0.82);
                ((m * (ramp_len - 1) as f32 + 0.5) as usize).min(ramp_len - 1)
            };

            let gray = (avg[0] + avg[1] + avg[2]) * 0.333;
            let lift = if edge { 0.14 } else { 0.0 };
            let sat = avg.map(|c| ((gray + (c - gray) * 0.95) * 0.92 + lift).clamp(0.0, 1.4));
            let fg = palette(style.palette, sat, lum);
            let mask = &masks[glyph];
            for (y, line) in out.chunks_mut(self.w).enumerate() {
                for (x, px) in line.iter_mut().skip(col * CW).take(CW).enumerate() {
                    let m = f32::from(mask[y * CW + x]) / 255.0;
                    *px = fg.map(|c| c * (m * 1.15 + 0.16));
                }
            }
        }
    }

    fn post(&self, canvas: &mut Canvas, style: &Style, time: f32) {
        let flicker = 0.97 + 0.03 * (time * 7.3).sin() * (time * 13.1).sin();
        let (w, h) = (self.w, self.h);
        let shift = (style.chromatic * w as f32).round() as isize;
        let scan: Vec<f32> = (0..h)
            .map(|y| 1.0 - style.scanlines * (0.5 - 0.5 * (y as f32 * 2.1).sin()))
            .collect();
        // The most expensive pass, and every row is independent: share it out.
        let rows = h.div_ceil(threads());
        std::thread::scope(|scope| {
            for (band, pixels) in canvas.px.chunks_mut(rows * w).enumerate() {
                let scan = &scan;
                scope.spawn(move || {
                    for (row, line) in pixels.chunks_mut(w).enumerate() {
                        let y = band * rows + row;
                        let gain = scan[y] * flicker;
                        self.post_line(line, y, gain, shift, style);
                    }
                });
            }
        });
    }

    fn post_line(&self, line: &mut [u32], y: usize, line_gain: f32, shift: isize, style: &Style) {
        let (w, h) = (self.w, self.h);
        let cy = (y as f32 + 0.5) / h as f32 - 0.5;
        for (x, out) in line.iter_mut().enumerate() {
            let cx = (x as f32 + 0.5) / w as f32 - 0.5;
            let r2 = cx * cx + cy * cy;
            // Normalized so the picture reaches the edges of the window and only
            // the very corners bend away.
            let warp = (1.0 + style.curve * r2) / (1.0 + style.curve * 0.25);
            let (u, v) = (0.5 + cx * warp, 0.5 + cy * warp);
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                *out = 0x030305;
                continue;
            }
            let sx = (u * w as f32) as isize;
            let sy = (v * h as f32) as isize;
            let at = |dx: isize, dy: isize| {
                let x = (sx + dx).clamp(0, w as isize - 1) as usize;
                let y = (sy + dy).clamp(0, h as isize - 1) as usize;
                &self.ascii[y * w + x]
            };
            let mid = at(0, 0);
            let mut col = [at(shift, 0)[0], mid[1], at(-shift, 0)[2]];
            let around = [at(2, 0), at(-2, 0), at(0, 2), at(0, -2)];
            let vignette = 0.82 + 0.18 * smooth(0.98, 0.42, r2.sqrt());
            let gain = line_gain * vignette;
            for k in 0..3 {
                let glow = around.iter().map(|p| p[k]).sum::<f32>() * 0.25;
                col[k] += (glow - 0.52).max(0.0) * style.bloom;
                col[k] = (col[k] * gain).clamp(0.0, 1.0);
            }
            *out = (((col[0] * 255.0) as u32) << 16)
                | (((col[1] * 255.0) as u32) << 8)
                | (col[2] * 255.0) as u32;
        }
    }
}

fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(6)
}

fn palette(mode: usize, col: V3, lum: f32) -> V3 {
    let mix = |a: V3, b: V3, t: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0));
    match mode % PALETTES.len() {
        1 => [0.12, 1.0, 0.36].map(|c| c * (0.25 + lum * 1.15)),
        2 => [1.0, 0.68, 0.14].map(|c| c * (0.25 + lum * 1.15)),
        3 => mix([0.12, 0.92, 1.0], [1.0, 0.18, 0.72], lum * 1.3).map(|c| c * (0.35 + lum)),
        4 => mix([0.06, 0.22, 0.55], [0.78, 0.94, 1.0], lum * 1.35),
        _ => col,
    }
}

fn clip_near(poly: &[Vert]) -> Vec<Vert> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ina, inb) = (a.view[2] >= NEAR, b.view[2] >= NEAR);
        if ina {
            out.push(a);
        }
        if ina != inb {
            let t = (NEAR - a.view[2]) / (b.view[2] - a.view[2]);
            out.push(Vert {
                view: [0, 1, 2].map(|k| a.view[k] + (b.view[k] - a.view[k]) * t),
                world: [0, 1, 2].map(|k| a.world[k] + (b.world[k] - a.world[k]) * t),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::cube;

    #[test]
    fn a_box_in_front_of_the_camera_is_drawn() {
        let mut r = Renderer::new();
        let cam = Camera {
            eye: [0.0, 0.0, 5.0],
            target: [0.0, 0.0, 0.0],
            fov: 55.0,
        };
        let light = Light {
            ambient: 1.0,
            flashlight: false,
        };
        r.raster(
            &[cube([0.0; 3], [2.0; 3], [1.0, 0.0, 0.0])],
            [0.0; 3],
            &cam,
            light,
        );
        let mid = r.sh / 2 * r.sw + r.sw / 2;
        assert!(r.color[mid][0] > 0.2);
        assert!((r.depth[mid] - 4.0).abs() < 0.05);
        assert_eq!(r.color[0], [0.0; 3]);
    }
}
