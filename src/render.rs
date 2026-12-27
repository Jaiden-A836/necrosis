//! Three CPU passes: box rasterizer (color, depth, normal), ASCII glyph mapper with
//! edge detection, and CRT post-processing.

use crate::gfx::Canvas;
use crate::scene::Cube;
use crate::ui;
use crate::{HEIGHT, WIDTH};
use std::num::NonZeroUsize;
use std::sync::Mutex;

const CW: usize = 8;
const CH: usize = 12;
const NEAR: f32 = 0.2;
/// Output pixels per rasterized pixel, each way.
const SHRINK: usize = 3;

pub const RAMPS: [(&str, &str); 5] = [
    ("CLASSIC DENSE", " .:-=+*#%@"),
    ("BLOCKS & SHADE", " ░▒▓█"),
    ("MATRIX / TECH", " .·:;+*01#"),
    ("MINIMAL DOT", " .oO0@"),
    ("BLUEPRINT", " .-=/+X#"),
];

pub const PALETTES: [&str; 6] = [
    "TRUE COLOR",
    "PHOSPHOR GREEN",
    "AMBER TERMINAL",
    "CYBER SYNTH",
    "BLUEPRINT CAD",
    "VISCERA",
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
    /// How quickly distance swallows things into the background; 0 is none.
    pub fog: f32,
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

/// A projected face, ready to fill.
struct Triangle {
    p: [V3; 3],
    weights: [V3; 2],
    /// World positions divided by depth, for perspective-correct lighting.
    world: [V3; 3],
    x: (usize, usize),
    y: (usize, usize),
    normal: V3,
    color: V3,
    /// Light falling on it before the flashlight.
    level: f32,
    haze: f32,
}

/// Everything the pixel loop needs, shared between threads.
struct Shade {
    triangles: Vec<Triangle>,
    background: V3,
    eye: V3,
    fwd: V3,
    light: Light,
}

impl Shade {
    /// Fills the rows starting at `top`.
    fn band(&self, top: usize, sw: usize, color: &mut [V3], depth: &mut [f32], normal: &mut [V3]) {
        color.fill(self.background);
        depth.fill(1000.0);
        normal.fill([0.0, 0.0, 1.0]);
        let bottom = top + color.len() / sw;
        for t in &self.triangles {
            let (from, to) = (t.y.0.max(top), t.y.1.min(bottom));
            let [u, v] = t.weights;
            for y in from..to {
                let py = y as f32 + 0.5;
                let px = t.x.0 as f32 + 0.5;
                let mut w0 = u[0] * px + u[1] * py + u[2];
                let mut w1 = v[0] * px + v[1] * py + v[2];
                let row = (y - top) * sw;
                for i in row + t.x.0..row + t.x.1 {
                    let (a, b) = (w0, w1);
                    (w0, w1) = (w0 + u[0], w1 + v[0]);
                    let c = 1.0 - a - b;
                    if a < -1e-4 || b < -1e-4 || c < -1e-4 {
                        continue;
                    }
                    let z = 1.0 / (a * t.p[0][2] + b * t.p[1][2] + c * t.p[2][2]);
                    if z >= depth[i] {
                        continue;
                    }
                    color[i] = self.pixel(t, [a, b, c], z);
                    depth[i] = z;
                    normal[i] = t.normal;
                }
            }
        }
    }

    fn pixel(&self, t: &Triangle, [a, b, c]: V3, z: f32) -> V3 {
        let mut spot = 0.0;
        if self.light.flashlight {
            let d = [0, 1, 2].map(|k| {
                (a * t.world[0][k] + b * t.world[1][k] + c * t.world[2][k]) * z - self.eye[k]
            });
            let dist = dot(d, d).sqrt().max(1e-4);
            let along = dot(d, self.fwd) / dist;
            if along > 0.76 {
                let atten = 1.0 / (1.0 + 0.075 * dist + 0.022 * dist * dist);
                let facing = (-dot(t.normal, d) / dist).max(0.18);
                spot = smooth(0.76, 0.96, along) * atten * facing * 2.15;
            }
        }
        let tint = [1.0, 0.96, 0.85];
        // Distance fades to the background.
        let thick = z * self.light.fog;
        let fog = if thick > 0.0 {
            (1.0 - (-thick * thick).exp()) * t.haze
        } else {
            0.0
        };
        [0, 1, 2].map(|k| {
            let lit = (t.color[k] * (t.level + tint[k] * spot)).clamp(0.0, 1.0);
            lit + (self.background[k] - lit) * fog
        })
    }
}

pub struct Renderer {
    /// Output size; the scene is rasterized at a third of it, which is still
    /// finer than the glyph grid can show.
    w: usize,
    h: usize,
    sw: usize,
    sh: usize,
    color: Vec<V3>,
    depth: Vec<f32>,
    normal: Vec<V3>,
    /// The glyph picture, one 0x00RRGGBB per output pixel.
    ascii: Vec<u32>,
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
        (self.sw, self.sh) = ((w / SHRINK).max(1), (h / SHRINK).max(1));
        let pixels = self.sw * self.sh;
        self.color.resize(pixels, [0.0; 3]);
        self.depth.resize(pixels, 0.0);
        self.normal.resize(pixels, [0.0; 3]);
        self.ascii.resize(w * h, 0);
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
        // Half extents of the view at unit distance, for culling.
        let (half_w, half_h) = (self.sw as f32 * 0.5 / focal, self.sh as f32 * 0.5 / focal);

        // Nearest first, so hidden pixels are rejected before shading.
        let mut order: Vec<(f32, usize)> = cubes
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                let radius = dot(c.size, c.size).sqrt() * 0.5;
                let v = to_view(c.pos).view;
                v[2] > NEAR - radius
                    && v[0].abs() < v[2] * half_w + radius * (1.0 + half_w)
                    && v[1].abs() < v[2] * half_h + radius * (1.0 + half_h)
            })
            .map(|(i, c)| {
                let d = sub(c.pos, cam.eye);
                (dot(d, d), i)
            })
            .collect();
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

        let sun = norm([0.55, 0.82, 0.45]);
        let mut triangles = Vec::with_capacity(order.len() * 6);
        for (_, i) in order {
            let cube = &cubes[i];
            let (s, c) = cube.yaw.sin_cos();
            let h = [cube.size[0] * 0.5, cube.size[1] * 0.5, cube.size[2] * 0.5];
            let axes = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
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
                    let hemi = 0.5 + 0.5 * n[1];
                    let base = (0.32 + 0.30 * hemi + 0.78 * dot(n, sun).max(0.0)) * light.ambient;
                    let emit = cube.emissive * light.ambient.max(0.35);
                    let poly = clip_near(&corners);
                    for k in 1..poly.len().saturating_sub(1) {
                        let tri = [poly[0], poly[k], poly[k + 1]];
                        triangles.extend(self.project(tri, focal).map(|mut t| {
                            t.normal = n;
                            t.color = cube.color;
                            t.level = base + emit;
                            // Lit things cut through the fog.
                            t.haze = 1.0 - (cube.emissive * 0.4).min(0.85);
                            t
                        }));
                    }
                }
            }
        }

        let shade = Shade {
            triangles,
            background,
            eye: cam.eye,
            fwd,
            light,
        };
        let sw = self.sw;
        let rows = self.sh.div_ceil(threads() * BANDS_PER_THREAD).max(1);
        let bands: Vec<_> = self
            .color
            .chunks_mut(rows * sw)
            .zip(self.depth.chunks_mut(rows * sw))
            .zip(self.normal.chunks_mut(rows * sw))
            .enumerate()
            .collect();
        share(bands, |(band, ((color, depth), normal))| {
            shade.band(band * rows, sw, color, depth, normal);
        });
    }

    /// Screen coordinates and bounds of a triangle, or `None` if it covers nothing.
    fn project(&self, tri: [Vert; 3], focal: f32) -> Option<Triangle> {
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
            return None;
        }
        let min_x = p[0][0].min(p[1][0]).min(p[2][0]).floor().max(0.0) as usize;
        let max_x = p[0][0].max(p[1][0]).max(p[2][0]).ceil().min(self.sw as f32) as usize;
        let min_y = p[0][1].min(p[1][1]).min(p[2][1]).floor().max(0.0) as usize;
        let max_y = p[0][1].max(p[1][1]).max(p[2][1]).ceil().min(self.sh as f32) as usize;
        if min_x >= max_x || min_y >= max_y {
            return None;
        }
        // Barycentric weight of each corner as `a * x + b * y + c`.
        let edge = |a: V3, b: V3| {
            let (dx, dy) = ((b[0] - a[0]) / area, (b[1] - a[1]) / area);
            [-dy, dx, dy * a[0] - dx * a[1]]
        };
        Some(Triangle {
            p,
            weights: [edge(p[1], p[2]), edge(p[2], p[0])],
            world: tri.map(|v| [0, 1, 2].map(|k| v.world[k] / v.view[2])),
            x: (min_x, max_x),
            y: (min_y, max_y),
            normal: [0.0; 3],
            color: [0.0; 3],
            level: 0.0,
            haze: 1.0,
        })
    }

    fn ascii_pass(&mut self, style: &Style) {
        let mut out = std::mem::take(&mut self.ascii);
        let (w, this) = (self.w, &*self);
        // Each job is a row of glyph cells, so threads never share a cell.
        let rows: Vec<_> = out.chunks_mut(CH * w).enumerate().collect();
        share(rows, |(row, pixels)| this.ascii_row(pixels, row, style));
        self.ascii = out;
    }

    /// One row of glyph cells. The last row and column may be cut off.
    fn ascii_row(&self, out: &mut [u32], row: usize, style: &Style) {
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
            // A glyph is mostly all-off or all-on, so remember the last shade.
            let mut last = (0u8, pack(fg.map(|c| c * 0.16)));
            let mask = &masks[glyph];
            for (y, line) in out.chunks_mut(self.w).enumerate() {
                for (x, px) in line.iter_mut().skip(col * CW).take(CW).enumerate() {
                    let m = mask[y * CW + x];
                    if m != last.0 {
                        let cover = f32::from(m) / 255.0 * 1.15 + 0.16;
                        last = (m, pack(fg.map(|c| c * cover)));
                    }
                    *px = last.1;
                }
            }
        }
    }

    fn post(&self, canvas: &mut Canvas, style: &Style, time: f32) {
        let flicker = 0.97 + 0.03 * (time * 7.3).sin() * (time * 13.1).sin();
        let (w, h) = (self.w, self.h);
        let shift = (style.chromatic * w as f32).round() as isize;
        // The vignette depends only on the distance from the middle: tabulate it.
        let vignette: Vec<f32> = (0..=VIGNETTE_STEPS)
            .map(|i| {
                let r = (i as f32 / VIGNETTE_STEPS as f32 * 0.5).sqrt();
                0.82 + 0.18 * smooth(0.98, 0.42, r)
            })
            .collect();
        let rows: Vec<_> = canvas.px.chunks_mut(w).enumerate().collect();
        share(rows, |(y, line)| {
            let scan = 1.0 - style.scanlines * (0.5 - 0.5 * (y as f32 * 2.1).sin());
            debug_assert!(y < h);
            self.post_line(line, y, scan * flicker, &vignette, shift, style);
        });
    }

    fn post_line(
        &self,
        line: &mut [u32],
        y: usize,
        line_gain: f32,
        vignette: &[f32],
        shift: isize,
        style: &Style,
    ) {
        let (w, h) = (self.w as isize, self.h as isize);
        let cy = (y as f32 + 0.5) / h as f32 - 0.5;
        // Normalized so the picture reaches the edges of the window and only
        // the very corners bend away.
        let inv = 1.0 / (1.0 + style.curve * 0.25);
        let (step, half_w) = (1.0 / w as f32, w as f32);
        let bloom = (style.bloom * 256.0) as u32;
        let ascii = &self.ascii[..];
        for (x, out) in line.iter_mut().enumerate() {
            let cx = (x as f32 + 0.5) * step - 0.5;
            let r2 = cx * cx + cy * cy;
            let warp = (1.0 + style.curve * r2) * inv;
            let (u, v) = (0.5 + cx * warp, 0.5 + cy * warp);
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                *out = 0x030305;
                continue;
            }
            let sx = (u * half_w) as isize;
            let sy = (v * h as f32) as isize;
            let row = sy.clamp(0, h - 1) * w;
            let at = |x: isize| ascii[(row + x.clamp(0, w - 1)) as usize];
            let mid = at(sx);
            // Red and blue are read a little to either side.
            let mut col = if shift == 0 {
                mid
            } else {
                (at(sx + shift) & 0xFF_0000) | (mid & 0x00_FF00) | (at(sx - shift) & 0x00_00FF)
            };
            if bloom > 0 {
                let up = ascii[((sy - 2).max(0) * w + sx) as usize];
                let down = ascii[((sy + 2).min(h - 1) * w + sx) as usize];
                let glow = average(average(at(sx - 2), at(sx + 2)), average(up, down));
                // Only bright surroundings spill over.
                if glow & 0x80_8080 != 0 {
                    col = add_glow(col, glow, bloom);
                }
            }
            let shade = vignette[(r2 * 2.0 * VIGNETTE_STEPS as f32) as usize];
            *out = scale(col, (line_gain * shade * 256.0) as u32);
        }
    }
}

const VIGNETTE_STEPS: usize = 256;

fn pack(c: V3) -> u32 {
    let [r, g, b] = c.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u32);
    (r << 16) | (g << 8) | b
}

/// Per-channel mean of two packed colours.
fn average(a: u32, b: u32) -> u32 {
    (a & b) + (((a ^ b) & 0xFE_FEFE) >> 1)
}

/// Multiplies every channel by `gain / 256`, for gains up to one.
fn scale(c: u32, gain: u32) -> u32 {
    let gain = gain.min(256);
    ((((c & 0xFF_00FF) * gain) >> 8) & 0xFF_00FF) | ((((c & 0x00_FF00) * gain) >> 8) & 0x00_FF00)
}

fn add_glow(col: u32, glow: u32, bloom: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, at| {
        let spill = (((glow >> at) & 0xFF).saturating_sub(133) * bloom) >> 8;
        out | ((((col >> at) & 0xFF) + spill).min(255) << at)
    })
}

/// Bands handed out per thread, so a slow core does not hold the frame back.
const BANDS_PER_THREAD: usize = 3;

/// Runs `f` over every job, shared between this thread and its helpers.
fn share<T: Send>(jobs: Vec<T>, f: impl Fn(T) + Sync) {
    let jobs = Mutex::new(jobs.into_iter());
    let work = || loop {
        // The lock is only held to take the next job.
        let job = jobs.lock().unwrap_or_else(|e| e.into_inner()).next();
        let Some(job) = job else { break };
        f(job);
    };
    std::thread::scope(|scope| {
        for _ in 1..threads() {
            scope.spawn(work);
        }
        work();
    });
}

fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(6)
}

fn palette(mode: usize, col: V3, lum: f32) -> V3 {
    let mix = |a: V3, b: V3, t: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0));
    // Blood and raw flesh stay red whatever the phosphor.
    if col[0] > 0.04 && col[0] > col[1] * 2.6 && col[0] > col[2] * 2.6 {
        return [1.0, 0.06, 0.04].map(|c| c * (0.22 + lum * 2.2));
    }
    match mode % PALETTES.len() {
        1 => [0.12, 1.0, 0.36].map(|c| c * (0.25 + lum * 1.15)),
        2 => [1.0, 0.68, 0.14].map(|c| c * (0.25 + lum * 1.15)),
        3 => mix([0.12, 0.92, 1.0], [1.0, 0.18, 0.72], lum * 1.3).map(|c| c * (0.35 + lum)),
        4 => mix([0.06, 0.22, 0.55], [0.78, 0.94, 1.0], lum * 1.35),
        5 => mix([0.42, 0.02, 0.03], [1.0, 0.62, 0.50], lum * 1.5).map(|c| c * (0.3 + lum * 1.3)),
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
            fog: 0.0,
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
