//! Every surface texture, painted in code at start-up. All of them tile.

use crate::ui;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Texels along each side.
pub const SIZE: usize = 128;

/// Layers of the texture array. From `Blood` on, alpha is opacity; before that it
/// scales how glossy the surface is.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tex {
    Plain,
    WallTile,
    FloorTile,
    Plaster,
    Ceiling,
    Metal,
    Wood,
    Flesh,
    Muscle,
    Cloth,
    Gown,
    Hair,
    Vinyl,
    Graft,
    Paper,
    Sign,
    Blood,
    Splatter,
    Smear,
    Grime,
    Hand,
}

pub const LAYERS: [Tex; 21] = [
    Tex::Plain,
    Tex::WallTile,
    Tex::FloorTile,
    Tex::Plaster,
    Tex::Ceiling,
    Tex::Metal,
    Tex::Wood,
    Tex::Flesh,
    Tex::Muscle,
    Tex::Cloth,
    Tex::Gown,
    Tex::Hair,
    Tex::Vinyl,
    Tex::Graft,
    Tex::Paper,
    Tex::Sign,
    Tex::Blood,
    Tex::Splatter,
    Tex::Smear,
    Tex::Grime,
    Tex::Hand,
];

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ salt.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 16;
    h as f32 / u32::MAX as f32
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Value noise that repeats every `cells` over the unit square.
fn noise(p: Vec2, cells: i32, salt: u32) -> f32 {
    let q = p * cells as f32;
    let (i, f) = (q.floor(), q - q.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let at = |dx: i32, dy: i32| {
        hash(
            (i.x as i32 + dx).rem_euclid(cells),
            (i.y as i32 + dy).rem_euclid(cells),
            salt,
        )
    };
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    top + (low - top) * f.y
}

/// Layered noise, 0 to 1 and centred on a half.
fn cloud(p: Vec2, cells: i32, salt: u32) -> f32 {
    (0..4).fold(0.0, |sum, o| {
        sum + noise(p, cells << o, salt + o as u32) * 0.5f32.powi(o + 1)
    }) / 0.9375
}

/// Thin branching lines: 1 on a line, 0 away from it.
fn veins(p: Vec2, cells: i32, thin: f32, salt: u32) -> f32 {
    1.0 - smooth(0.0, thin, (cloud(p, cells, salt) - 0.5).abs())
}

/// Distance to the nearest edge of a square tile, 0 at the joint.
fn joint(p: Vec2, tiles: f32) -> (f32, i32, i32) {
    let q = p * tiles;
    let f = q - q.floor();
    let edge = f.min(1.0 - f).min_element();
    (edge, q.x.floor() as i32, q.y.floor() as i32)
}

fn grey(v: f32) -> Vec3 {
    Vec3::splat(v)
}

/// Colour and alpha of one texel.
fn texel(tex: Tex, p: Vec2) -> (Vec3, f32) {
    let grain = hash((p.x * 1024.0) as i32, (p.y * 1024.0) as i32, 99) - 0.5;
    let dirt = cloud(p, 3, 7);
    match tex {
        Tex::Plain => (grey(0.92 + grain * 0.08), 1.0),
        Tex::WallTile => {
            let (edge, c, r) = joint(p, 8.0);
            let shade = 0.80 + hash(c, r, 1) * 0.14;
            let chipped = hash(c, r, 2) < 0.05 && cloud(p, 16, 3) > 0.45;
            let grout = edge < 0.07;
            let base = if grout {
                Vec3::new(0.30, 0.28, 0.22)
            } else if chipped {
                Vec3::new(0.46, 0.41, 0.34)
            } else {
                Vec3::new(0.86, 0.93, 0.86) * shade
            };
            let grime = 1.0 - smooth(0.45, 0.85, dirt) * 0.5;
            let shine = if grout || chipped { 0.1 } else { 1.0 };
            (base * grime + grey(grain * 0.03), shine)
        }
        Tex::FloorTile => {
            let (edge, c, r) = joint(p, 4.0);
            let dark = (c + r).rem_euclid(2) == 0;
            let base = if dark {
                Vec3::new(0.24, 0.29, 0.27)
            } else {
                Vec3::new(0.66, 0.64, 0.55)
            };
            let speck = 0.9 + hash((p.x * 128.0) as i32, (p.y * 128.0) as i32, 5) * 0.16;
            let scuff = 1.0 - smooth(0.42, 0.8, cloud(p, 5, 11)) * 0.45;
            let crack = veins(p, 3, 0.012, 21) * smooth(0.5, 0.6, cloud(p, 2, 8));
            let line = if edge < 0.025 { 0.45 } else { 1.0 };
            (
                base * speck * scuff * line * (1.0 - crack * 0.6),
                scuff * scuff,
            )
        }
        Tex::Plaster => {
            let tone = 0.86 + (cloud(p, 6, 31) - 0.5) * 0.18;
            let gone = cloud(p, 3, 33) + (cloud(p, 14, 34) - 0.5) * 0.25;
            let paint = Vec3::new(0.80, 0.80, 0.66) * tone;
            let under = Vec3::new(0.52, 0.47, 0.40) * (0.7 + cloud(p, 20, 35) * 0.5);
            // Paint curls away with a dark lip.
            let lip = smooth(0.60, 0.625, gone) * (1.0 - smooth(0.625, 0.65, gone));
            let c = paint.lerp(under, smooth(0.62, 0.63, gone)) * (1.0 - lip * 0.55);
            let streak = noise(Vec2::new(p.x, p.y * 0.12), 24, 36);
            let run = 1.0 - smooth(0.62, 0.95, streak) * 0.3;
            (c * run + grey(grain * 0.05), 0.3)
        }
        Tex::Ceiling => {
            let (edge, c, r) = joint(p, 2.0);
            let holes = noise(p, 48, 41) > 0.78;
            let stain = smooth(0.56, 0.72, cloud(p, 3, 43));
            let ring = stain * (1.0 - smooth(0.72, 0.80, cloud(p, 3, 43)));
            let base = Vec3::new(0.78, 0.76, 0.68) * (0.92 + hash(c, r, 42) * 0.1);
            let c = base.lerp(Vec3::new(0.44, 0.33, 0.18), stain * 0.5 + ring * 0.3);
            let c = c * if holes { 0.72 } else { 1.0 };
            (c * if edge < 0.02 { 0.45 } else { 1.0 }, 0.1)
        }
        Tex::Metal => {
            let brushed = noise(Vec2::new(p.x * 0.06, p.y), 96, 51);
            let rust = smooth(0.55, 0.72, cloud(p, 4, 52));
            let steel = grey(0.62 + brushed * 0.18);
            let c = steel.lerp(
                Vec3::new(0.36, 0.18, 0.09) * (0.7 + cloud(p, 18, 53) * 0.6),
                rust,
            );
            (c, 1.0 - rust * 0.85)
        }
        Tex::Wood => {
            let warp = cloud(p, 3, 61) * 0.3;
            let rings = ((p.x + warp) * TAU * 7.0).sin() * 0.5 + 0.5;
            let fibre = noise(Vec2::new(p.x, p.y * 0.08), 90, 62);
            let c = Vec3::new(0.42, 0.27, 0.15) * (0.62 + rings * 0.22 + fibre * 0.34);
            (c * (1.0 - smooth(0.6, 0.9, dirt) * 0.4), 0.5)
        }
        Tex::Flesh => {
            let blotch = cloud(p, 4, 71);
            let pale = Vec3::new(0.74, 0.68, 0.56)
                .lerp(Vec3::new(0.50, 0.44, 0.40), smooth(0.35, 0.75, blotch));
            let bruise = smooth(0.54, 0.74, cloud(p, 3, 72));
            let c = pale.lerp(Vec3::new(0.38, 0.24, 0.30), bruise * 0.65);
            let c = c.lerp(Vec3::new(0.22, 0.14, 0.24), veins(p, 5, 0.022, 73) * 0.6);
            let sore = smooth(0.70, 0.76, cloud(p, 9, 74));
            let c = c.lerp(Vec3::new(0.42, 0.07, 0.05), sore);
            (c + grey(grain * 0.06), 0.35 + sore * 0.6)
        }
        Tex::Muscle => {
            let bend = cloud(p, 3, 81) * 0.22;
            let strand = noise(Vec2::new(p.x + bend, p.y * 0.12), 44, 82);
            let c = Vec3::new(0.56, 0.08, 0.06) * (0.45 + strand * 0.8);
            let fat = smooth(0.66, 0.74, cloud(p, 8, 83));
            let c = c.lerp(Vec3::new(0.72, 0.56, 0.36), fat * 0.75);
            let c = c.lerp(Vec3::new(0.10, 0.01, 0.02), veins(p, 6, 0.02, 84) * 0.7);
            (c, 1.0)
        }
        Tex::Cloth => {
            let (x, y) = ((p.x * 64.0) as i32, (p.y * 64.0) as i32);
            let weave = if (x + y) % 2 == 0 { 0.92 } else { 0.80 };
            let fold = (((p.x + cloud(p, 3, 91) * 0.35) * TAU * 3.0).sin() * 0.5 + 0.5) * 0.25;
            let stain = smooth(0.50, 0.78, dirt);
            let c = grey(weave - fold + grain * 0.05) * (1.0 - stain * 0.4);
            let blood = smooth(0.60, 0.68, cloud(p, 5, 92));
            (
                c.lerp(Vec3::new(0.30, 0.02, 0.02), blood * 0.85),
                0.2 + blood * 0.4,
            )
        }
        Tex::Gown => {
            let (cloth, _) = texel(Tex::Cloth, p);
            let q = p * 12.0;
            let row = q.y.floor() as i32;
            let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
            let f = Vec2::new(q.x + shift, q.y);
            let dot = (f - f.floor() - 0.5).abs().element_sum() < 0.2;
            let print = if dot {
                Vec3::new(0.32, 0.44, 0.56)
            } else {
                Vec3::new(0.74, 0.82, 0.82)
            };
            let c = print * cloth * 1.15;
            let blood = smooth(0.50, 0.60, cloud(p, 3, 95) + (cloud(p, 14, 96) - 0.5) * 0.2);
            let c = c.lerp(Vec3::new(0.24, 0.025, 0.02), blood * 0.94);
            (c, 0.2 + blood * 0.8)
        }
        Tex::Hair => {
            let strand = noise(Vec2::new(p.x, p.y * 0.06), 64, 101);
            (Vec3::new(0.26, 0.20, 0.15) * (0.35 + strand * 0.9), 0.5)
        }
        Tex::Vinyl => {
            let crease = veins(p, 5, 0.02, 111);
            let split = smooth(0.70, 0.73, cloud(p, 4, 112));
            let c = grey(0.80 - crease * 0.3 + grain * 0.04);
            (
                c.lerp(Vec3::new(0.70, 0.58, 0.32), split),
                0.8 - split * 0.7,
            )
        }
        Tex::Graft => {
            let lumps = cloud(p, 7, 121);
            let c = Vec3::new(0.30, 0.03, 0.05).lerp(Vec3::new(0.78, 0.20, 0.12), lumps * lumps);
            let c = c.lerp(Vec3::new(0.05, 0.0, 0.03), veins(p, 5, 0.03, 122));
            (c, 1.0)
        }
        Tex::Paper => {
            let line = p.y * 18.0;
            let row = line.floor() as i32;
            let inside = p.x > 0.12 && p.x < 0.88 && (2..16).contains(&row);
            let ends = 0.55 + hash(row, 0, 131) * 0.33;
            let word = noise(Vec2::new(p.x, row as f32 / 18.0), 36, 132) > 0.3;
            let ink = inside && line.fract() < 0.45 && p.x < ends && word;
            let sheet = Vec3::new(0.82, 0.78, 0.66) * (1.0 - smooth(0.55, 0.9, dirt) * 0.35);
            (if ink { sheet * 0.35 } else { sheet }, 0.1)
        }
        Tex::Sign => (Vec3::new(0.07, 0.16, 0.13) * (0.8 + dirt * 0.4), 0.5),
        Tex::Blood => {
            let d = (p - 0.5).length() * 2.0;
            let edge = 0.60 + (cloud(p, 5, 141) - 0.5) * 1.1;
            let mut body = 1.0 - smooth(edge - 0.05, edge, d);
            // Drops thrown clear of the pool.
            for i in 0..28 {
                let dir = Vec2::from_angle(hash(i, 1, 143) * TAU);
                let at = dir * (0.30 + hash(i, 2, 143) * 0.16);
                let r = 0.005 + hash(i, 3, 143).powi(3) * 0.03;
                body = body.max(1.0 - smooth(r * 0.7, r, (p - 0.5 - at).length()));
            }
            // Dried rim, clotted and wet middle.
            let rim = smooth(edge - 0.22, edge - 0.04, d);
            let clot = smooth(0.45, 0.75, cloud(p, 9, 142));
            let c =
                Vec3::new(0.26, 0.010, 0.010).lerp(Vec3::new(0.10, 0.004, 0.004), rim.max(clot));
            (c, body * 0.96)
        }
        Tex::Splatter => {
            // The blot where it struck.
            let centre = p - Vec2::new(0.5, 0.4);
            let edge = 0.13 + (cloud(p, 7, 152) - 0.5) * 0.28;
            let mut hit = 1.0 - smooth(edge - 0.02, edge, centre.length());
            for i in 0..110 {
                let (a, b) = (hash(i, 1, 151), hash(i, 2, 151));
                let out = 0.08 + b * b * 0.36;
                let dir = Vec2::from_angle(a * TAU);
                let r = (0.040 - out * 0.07).max(0.005) * (0.4 + hash(i, 3, 151));
                // Drops stretch the way they flew.
                let q = centre - dir * out;
                let along = q.dot(dir) / (1.0 + out * 8.0);
                let across = q.dot(dir.perp());
                hit = hit.max(1.0 - smooth(r * 0.7, r, along.hypot(across)));
            }
            // Runs that crept down from it.
            for i in 0..9 {
                let x = 0.5 + (hash(i, 4, 153) - 0.5) * 0.3;
                let end = 0.45 + hash(i, 5, 153) * 0.5;
                let wide = 0.004 + hash(i, 6, 153) * 0.008;
                let wobble = (noise(Vec2::new(0.0, p.y), 12, 154 + i as u32) - 0.5) * 0.02;
                if p.y > 0.4 && p.y < end {
                    hit = hit.max(1.0 - smooth(wide * 0.6, wide, (p.x - x - wobble).abs()));
                }
                let bead = (p - Vec2::new(x, end)).length();
                hit = hit.max(1.0 - smooth(wide * 1.3, wide * 1.8, bead));
            }
            let c =
                Vec3::new(0.24, 0.010, 0.010).lerp(Vec3::new(0.11, 0.004, 0.004), cloud(p, 6, 155));
            (c, hit * 0.95)
        }
        Tex::Smear => {
            let streak = noise(Vec2::new(p.x, p.y * 0.05), 30, 161);
            let sides = smooth(0.0, 0.2, p.x) * smooth(1.0, 0.8, p.x);
            let ends = smooth(0.0, 0.05, p.y) * smooth(1.0, 0.55, p.y);
            let a = smooth(0.25, 0.65, streak * 0.7 + sides * 0.35) * sides * ends;
            (Vec3::new(0.21, 0.010, 0.010), a * 0.9)
        }
        Tex::Grime => {
            let d = (p - 0.5).length() * 2.0;
            let a = (1.0 - smooth(0.1, 1.0, d)) * (0.35 + cloud(p, 4, 171) * 0.6);
            (Vec3::new(0.035, 0.030, 0.020), a * 0.9)
        }
        Tex::Hand => {
            let q = (p - Vec2::new(0.5, 0.36)) * Vec2::new(1.0, -1.0);
            let mut hit = 1.0 - smooth(0.13, 0.15, (q * Vec2::new(1.0, 0.85)).length());
            for (i, (x, long)) in [(-0.13, 0.20), (-0.045, 0.26), (0.045, 0.25), (0.13, 0.19)]
                .into_iter()
                .enumerate()
            {
                let lean = x * 0.35 * (q.y - 0.1).max(0.0) * 4.0;
                let inside = (q.x - x - lean).abs() < 0.03 && q.y > 0.0 && q.y < 0.11 + long;
                if inside && i != 2 || inside && q.y < 0.24 {
                    hit = 1.0;
                }
            }
            let thumb = (q - Vec2::new(-0.19, 0.03)).rotate(Vec2::from_angle(-0.8));
            if thumb.x.abs() < 0.032 && thumb.y.abs() < 0.09 {
                hit = 1.0;
            }
            // Fingers dragged down the wall.
            let drag = noise(Vec2::new(p.x, 0.0), 40, 181) * smooth(0.36, 0.5, p.y);
            let run = drag * smooth(1.0, 0.5, p.y) * f32::from((p.x - 0.5).abs() < 0.15);
            let patchy = 0.55 + cloud(p, 9, 182) * 0.6;
            (
                Vec3::new(0.25, 0.012, 0.010),
                (hit.max(run) * patchy).min(0.95),
            )
        }
    }
}

fn pack(c: Vec3, a: f32) -> [u8; 4] {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    [b(c.x), b(c.y), b(c.z), b(a)]
}

/// Letters across the middle of a sign.
fn letter(pixels: &mut [[u8; 4]], text: &str) {
    let (w, h) = (SIZE / text.len().max(1), 34);
    for (i, ch) in text.chars().enumerate() {
        for (j, &m) in ui::glyph_mask(ch, w, h).iter().enumerate() {
            if m > 90 {
                let (x, y) = (i * w + j % w, SIZE / 2 - h / 2 + j / w);
                pixels[y * SIZE + x] = pack(Vec3::new(0.86, 0.88, 0.78), 0.4);
            }
        }
    }
}

/// Smaller copies of a layer, each half the size of the one before.
fn shrink(pixels: &[[u8; 4]], size: usize) -> Vec<[u8; 4]> {
    let half = size / 2;
    (0..half * half)
        .map(|i| {
            let (x, y) = (i % half * 2, i / half * 2);
            let four =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| pixels[(y + b) * size + x + a]);
            [0, 1, 2, 3].map(|k| (four.iter().map(|p| u32::from(p[k])).sum::<u32>() / 4) as u8)
        })
        .collect()
}

/// Every mip level of a layer, largest first.
pub fn paint(tex: Tex) -> Vec<Vec<[u8; 4]>> {
    let mut top: Vec<[u8; 4]> = (0..SIZE * SIZE)
        .map(|i| {
            let p = Vec2::new((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5) / SIZE as f32;
            let (c, a) = texel(tex, p);
            pack(c, a)
        })
        .collect();
    if tex == Tex::Sign {
        letter(&mut top, "ADMISSIONS");
    }
    let mut levels = vec![top];
    let mut size = SIZE;
    while size > 1 {
        levels.push(shrink(&levels[levels.len() - 1], size));
        size /= 2;
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_match_their_numbers_and_shrink_to_one_texel() {
        for (i, &tex) in LAYERS.iter().enumerate() {
            assert_eq!(tex as usize, i);
        }
        let levels = paint(Tex::Flesh);
        assert_eq!(levels.len(), 8);
        assert_eq!(levels[7].len(), 1);
    }

    #[test]
    fn noise_tiles() {
        for y in 0..16 {
            let y = y as f32 / 16.0;
            let (a, b) = (Vec2::new(0.0, y), Vec2::new(0.99999, y));
            assert!((cloud(a, 4, 1) - cloud(b, 4, 1)).abs() < 0.01);
        }
    }
}
