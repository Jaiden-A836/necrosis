//! Turns a floorplan into models: rooms, doors, props, lamps, pickups and the
//! things in your hands.

use crate::campaign::Theme;
use crate::combat::Weapon;
use crate::inventory::Item;
use crate::level::{Cell, Door, Level, Point, CELL, WALL_H};
use crate::mesh::{ring, Mesh, Skin};
use crate::texture::Tex;
use glam::{Mat4, Vec3};

/// A ceiling light: where it is, the box it lights and whether it flickers.
#[derive(Clone, Copy, Debug)]
pub struct Fitting {
    pub at: Vec3,
    pub low: Vec3,
    pub high: Vec3,
    pub failing: bool,
}

const DADO: f32 = 1.1;

pub(crate) fn skin(tex: Tex, tint: [f32; 3]) -> Skin {
    Skin::new(tex, tint)
}

fn hash(c: Cell, salt: u32) -> u32 {
    let mut h =
        (c.0 as u32).wrapping_mul(0x9E37_79B1) ^ (c.1 as u32).wrapping_mul(0x85EB_CA77) ^ salt;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

pub(crate) fn block(m: &mut Mesh, at: Vec3, size: Vec3, s: Skin) {
    m.block(size, Mat4::from_translation(at), s);
}

/// A tube standing or lying between two points.
pub(crate) fn rod(m: &mut Mesh, a: Vec3, b: Vec3, r: f32, sides: u32, s: Skin) {
    let d = (b - a).normalize_or(Vec3::Y) * 0.01;
    m.loft(
        &[
            ring((a - d).x, (a - d).y, (a - d).z, r * 0.2, r * 0.2),
            ring(a.x, a.y, a.z, r, r),
            ring(b.x, b.y, b.z, r, r),
            ring((b + d).x, (b + d).y, (b + d).z, r * 0.2, r * 0.2),
        ],
        sides,
        s,
    );
}

/// Lamps spread through the rooms of a level.
pub fn fittings(level: &Level) -> Vec<Fitting> {
    let mut out = Vec::new();
    for r in 0..level.rows {
        for c in 0..level.cols {
            let cell = (c, r);
            let sign = level.sign(cell);
            // Street lamps stand at the kerb, never in the road.
            let kerb = sign == b',' && c % 3 == 2 && r > 0 && !level.open((c, r - 1));
            let lit =
                c % 3 == 2 && r % 3 == 2 && sign != b',' || kerb || matches!(sign, b'$' | b'&');
            if !level.open(cell) || level.room(cell).is_none() || !lit || sign == b'L' {
                continue;
            }
            let (x, z) = level.center(cell);
            let (lo, hi) = level.lit_box(cell);
            let outside = sign == b',';
            let height = if outside { 4.2 } else { WALL_H - 0.12 };
            let z_at = if kerb { z - CELL * 0.4 } else { z };
            out.push(Fitting {
                at: Vec3::new(x, height, z_at),
                low: Vec3::new(lo.0 - 0.05, -0.1, lo.1 - 0.05),
                high: Vec3::new(hi.0 + 0.05, height + 1.0, hi.1 + 0.05),
                failing: hash(cell, 7).is_multiple_of(3) && !level.is_safe((x, z)),
            });
        }
    }
    out
}

/// Everything in a level that never moves.
pub fn build(level: &Level, theme: &Theme) -> Mesh {
    let mut m = Mesh::new();
    let wall = skin(theme.wall, theme.wall_tint).span(1.6);
    let dado = skin(theme.dado, theme.dado_tint).span(1.1);
    let floor = skin(theme.floor, theme.floor_tint)
        .span(1.5)
        .gloss(0.25 + theme.gore * 0.2);
    let ceiling = skin(Tex::Ceiling, theme.ceiling_tint).span(1.5);
    let trim = skin(Tex::Wood, [0.30, 0.22, 0.17]).gloss(0.3);
    let half = CELL / 2.0;
    for r in 0..level.rows {
        for c in 0..level.cols {
            let cell = (c, r);
            if !level.open(cell) || outdoors(level) {
                continue;
            }
            let (x, z) = level.center(cell);
            let sign = level.sign(cell);
            let outside = sign == b',';
            let wet = sign == b'w';
            let ground = if outside {
                skin(Tex::Grime, [0.35, 0.36, 0.4]).gloss(0.9).span(2.0)
            } else {
                floor
            };
            let y = if wet { -0.25 } else { 0.0 };
            m.panel(
                Vec3::new(x - half, y, z + half),
                Vec3::X * CELL,
                Vec3::NEG_Z * CELL,
                ground,
            );
            if wet {
                let water = skin(Tex::Plain, [0.02, 0.05, 0.06]).gloss(1.0);
                m.panel(
                    Vec3::new(x - half, 0.06, z + half),
                    Vec3::X * CELL,
                    Vec3::NEG_Z * CELL,
                    water,
                );
            }
            if !outside {
                m.panel(
                    Vec3::new(x - half, WALL_H, z - half),
                    Vec3::X * CELL,
                    Vec3::Z * CELL,
                    ceiling,
                );
            }
            // A wall on each closed side, seen from in here.
            for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (c + dc, r + dr);
                if level.open(next) && level.sign(next) != b'L' {
                    continue;
                }
                let out = Vec3::new(dc as f32, 0.0, dr as f32);
                let along = Vec3::Y.cross(-out);
                let corner = Vec3::new(x, y, z) + out * half - along * half;
                let (low, high) = if outside {
                    (skin(Tex::Plaster, [0.3, 0.2, 0.18]).span(1.2), 5.0)
                } else {
                    (wall, WALL_H)
                };
                m.panel(
                    corner,
                    along * CELL,
                    Vec3::Y * (DADO - y),
                    if outside { low } else { dado },
                );
                m.panel(
                    corner + Vec3::Y * (DADO - y),
                    along * CELL,
                    Vec3::Y * (high - DADO),
                    low,
                );
                if !outside {
                    let rail = Vec3::new(x, DADO, z) + out * (half - 0.02);
                    let size = Vec3::new(
                        if dc == 0 { CELL } else { 0.05 },
                        0.07,
                        if dr == 0 { CELL } else { 0.05 },
                    );
                    block(&mut m, rail, size, trim);
                }
                // Old blood on the walls.
                let h = hash(next, hash(cell, 3));
                if (h % 100) as f32 / 100.0 < theme.gore * 0.28 {
                    let size = 0.7 + (h >> 8 & 15) as f32 * 0.07;
                    let tex = if h >> 12 & 1 == 0 {
                        Tex::Splatter
                    } else {
                        Tex::Smear
                    };
                    let slide = ((h >> 16 & 31) as f32 / 31.0 - 0.5) * (CELL - size);
                    let at = Vec3::new(x, 0.4 + (h >> 24 & 15) as f32 * 0.08, z)
                        + out * (half - 0.012)
                        + along * (slide - size / 2.0);
                    m.decal(
                        at,
                        along * size,
                        Vec3::Y * size,
                        skin(tex, [0.8; 3]).gloss(0.6),
                    );
                }
            }
            if level.open(cell) && (hash(cell, 9) % 100) as f32 / 100.0 < theme.gore * 0.2 {
                let size = 0.8 + (hash(cell, 11) % 10) as f32 * 0.14;
                m.decal(
                    Vec3::new(x - size / 2.0, y + 0.008, z + size / 2.0),
                    Vec3::X * size,
                    Vec3::NEG_Z * size,
                    skin(Tex::Blood, [0.6; 3]).gloss(0.8),
                );
            }
            prop(&mut m, sign, (x, z), hash(cell, 5));
        }
    }
    if outdoors(level) {
        crate::street::build(level, &mut m);
    }
    for f in fittings(level) {
        let outdoors = level.sign(level.cell((f.at.x, f.at.z))) == b',';
        let glow = if f.failing { 0.8 } else { 2.2 };
        let tube = skin(Tex::Plain, theme.lamp).glow(glow);
        if outdoors {
            rod(
                &mut m,
                Vec3::new(f.at.x + 1.3, 0.0, f.at.z),
                f.at + Vec3::X * 1.3,
                0.07,
                6,
                dark_metal(),
            );
            rod(&mut m, f.at + Vec3::X * 1.3, f.at, 0.05, 6, dark_metal());
        }
        block(
            &mut m,
            f.at + Vec3::Y * 0.07,
            Vec3::new(1.0, 0.06, 0.32),
            dark_metal(),
        );
        block(&mut m, f.at, Vec3::new(0.9, 0.05, 0.2), tube);
    }
    // The way out, marked over the exit.
    if level.exit != (0.0, 0.0) {
        let (x, z) = level.exit;
        block(
            &mut m,
            Vec3::new(x, 2.75, z),
            Vec3::new(0.7, 0.24, 0.1),
            skin(Tex::Plain, [0.2, 1.0, 0.4]).glow(1.6),
        );
    }
    m
}

/// Whether a level is nothing but street.
fn outdoors(level: &Level) -> bool {
    (0..level.rows).all(|r| {
        (0..level.cols)
            .all(|c| !level.open((c, r)) || matches!(level.sign((c, r)), b',' | b'P' | b'X'))
    })
}

fn dark_metal() -> Skin {
    Skin::new(Tex::Metal, [0.35, 0.36, 0.38]).gloss(0.4)
}

/// Furniture, standing where the level blocks movement.
fn prop(m: &mut Mesh, sign: u8, (x, z): Point, seed: u32) {
    let metal = skin(Tex::Metal, [0.55, 0.57, 0.6]).gloss(0.5);
    let wood = skin(Tex::Wood, [0.55, 0.40, 0.28]).span(0.8);
    let sheet = skin(Tex::Gown, [0.75, 0.73, 0.68]).span(0.8);
    let at = |dx: f32, y: f32, dz: f32| Vec3::new(x + dx, y, z + dz);
    match sign {
        // Beds and gurneys.
        b'b' | b'g' => {
            let y = if sign == b'b' { 0.55 } else { 0.8 };
            for (dx, dz) in [(-0.42, -0.95), (0.42, -0.95), (-0.42, 0.95), (0.42, 0.95)] {
                rod(m, at(dx, 0.0, dz), at(dx, y, dz), 0.028, 5, metal);
            }
            block(m, at(0.0, y, 0.0), Vec3::new(0.95, 0.07, 2.05), metal);
            block(
                m,
                at(0.0, y + 0.12, 0.0),
                Vec3::new(0.88, 0.17, 1.95),
                sheet,
            );
            block(
                m,
                at(0.0, y + 0.25, -0.75),
                Vec3::new(0.6, 0.11, 0.36),
                sheet,
            );
            rod(
                m,
                at(-0.45, y + 0.4, -1.02),
                at(0.45, y + 0.4, -1.02),
                0.025,
                5,
                metal,
            );
            if seed.is_multiple_of(3) {
                // Someone under the sheet.
                m.loft(
                    &[
                        ring(x, y + 0.24, z - 0.55, 0.16, 0.13),
                        ring(x, y + 0.34, z - 0.25, 0.27, 0.14),
                        ring(x, y + 0.28, z + 0.25, 0.22, 0.10),
                        ring(x, y + 0.25, z + 0.8, 0.12, 0.08),
                    ],
                    8,
                    sheet.shade(0.85),
                );
                m.decal(
                    at(-0.3, y + 0.475, 0.1),
                    Vec3::X * 0.55,
                    Vec3::NEG_Z * 0.55,
                    skin(Tex::Blood, [0.7; 3]),
                );
            }
        }
        // Desks.
        b'k' => {
            block(m, at(0.0, 0.8, 0.0), Vec3::new(1.9, 0.08, 0.9), wood);
            block(
                m,
                at(-0.7, 0.4, 0.0),
                Vec3::new(0.45, 0.78, 0.82),
                wood.shade(0.8),
            );
            block(
                m,
                at(0.9, 0.4, 0.0),
                Vec3::new(0.08, 0.78, 0.82),
                wood.shade(0.8),
            );
            block(
                m,
                at(0.15, 0.86, -0.15),
                Vec3::new(0.3, 0.02, 0.4),
                skin(Tex::Paper, [0.8; 3]),
            );
            block(
                m,
                at(0.6, 1.05, -0.1),
                Vec3::new(0.45, 0.34, 0.06),
                dark_metal(),
            );
        }
        // Shelves.
        b's' => {
            for dx in [-1.08, 1.08] {
                block(m, at(dx, 1.05, 0.0), Vec3::new(0.06, 2.1, 0.55), metal);
            }
            for (i, y) in [0.3, 0.95, 1.6, 2.08].into_iter().enumerate() {
                block(m, at(0.0, y, 0.0), Vec3::new(2.15, 0.04, 0.55), metal);
                for k in 0..6u32 {
                    let h = seed.rotate_left(k + 4 * i as u32);
                    if !h.is_multiple_of(3) && i < 3 {
                        let size = 0.12 + (h % 5) as f32 * 0.04;
                        let box_at = at(-0.85 + k as f32 * 0.34, y + 0.02 + size / 2.0, 0.0);
                        block(
                            m,
                            box_at,
                            Vec3::new(size, size, 0.3),
                            wood.shade(0.6 + (h % 4) as f32 * 0.2),
                        );
                    }
                }
            }
        }
        // Lockers.
        b'l' => {
            for k in 0..4 {
                let dx = -0.81 + k as f32 * 0.54;
                let paint = skin(Tex::Metal, [0.34, 0.45, 0.42]).gloss(0.4);
                block(m, at(dx, 1.0, 0.0), Vec3::new(0.51, 2.0, 0.65), paint);
                block(
                    m,
                    at(dx + 0.16, 1.1, 0.34),
                    Vec3::new(0.04, 0.12, 0.03),
                    dark_metal(),
                );
                for j in 0..3 {
                    block(
                        m,
                        at(dx, 1.7 - j as f32 * 0.07, 0.33),
                        Vec3::new(0.3, 0.02, 0.02),
                        dark_metal(),
                    );
                }
            }
        }
        // Crates.
        b'x' => {
            let turn = (seed % 7) as f32 * 0.06;
            m.block(
                Vec3::splat(1.25),
                Mat4::from_translation(at(0.0, 0.625, 0.0)) * Mat4::from_rotation_y(turn),
                wood,
            );
            m.block(
                Vec3::splat(0.65),
                Mat4::from_translation(at(0.15, 1.57, -0.1)) * Mat4::from_rotation_y(turn * 5.0),
                wood.shade(0.8),
            );
        }
        // Growth tanks.
        b'v' => {
            rod(m, at(0.0, 0.0, 0.0), at(0.0, 0.5, 0.0), 0.66, 12, metal);
            rod(m, at(0.0, 2.3, 0.0), at(0.0, 2.65, 0.0), 0.66, 12, metal);
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::TAU / 6.0;
                let (s, c) = a.sin_cos();
                rod(
                    m,
                    at(s * 0.6, 0.5, c * 0.6),
                    at(s * 0.6, 2.3, c * 0.6),
                    0.025,
                    4,
                    metal,
                );
            }
            m.lump(
                10,
                8,
                skin(Tex::Graft, [0.8, 0.9, 0.7]).gloss(1.0).glow(0.25),
                |d| {
                    let p = Vec3::new(x, 1.4, z)
                        + d * Vec3::new(0.3, 0.7, 0.3) * (1.0 + 0.2 * (d.y * 9.0).sin());
                    (p, Vec3::ONE, 1.0)
                },
            );
        }
        b'L' => {
            let stone = skin(Tex::Plaster, [0.8, 0.77, 0.68]);
            block(
                m,
                at(0.0, WALL_H / 2.0, 0.0),
                Vec3::new(0.6, WALL_H, 0.6),
                stone,
            );
            block(
                m,
                at(0.0, 0.15, 0.0),
                Vec3::new(0.84, 0.3, 0.84),
                stone.shade(0.6),
            );
            block(
                m,
                at(0.0, WALL_H - 0.1, 0.0),
                Vec3::new(0.84, 0.2, 0.84),
                stone.shade(0.7),
            );
        }
        // The item box.
        b'&' => {
            let paint = skin(Tex::Metal, [0.30, 0.36, 0.24]).gloss(0.35);
            block(m, at(0.0, 0.35, 0.0), Vec3::new(1.3, 0.62, 0.72), paint);
            block(
                m,
                at(0.0, 0.72, 0.0),
                Vec3::new(1.36, 0.12, 0.78),
                paint.shade(1.2),
            );
            for dx in [-0.45, 0.45] {
                block(
                    m,
                    at(dx, 0.58, 0.38),
                    Vec3::new(0.09, 0.16, 0.04),
                    dark_metal(),
                );
            }
        }
        // The recorder where progress is kept.
        b'$' => {
            block(m, at(0.0, 0.72, 0.0), Vec3::new(1.1, 0.07, 0.6), wood);
            for dx in [-0.48, 0.48] {
                block(
                    m,
                    at(dx, 0.36, 0.0),
                    Vec3::new(0.07, 0.7, 0.55),
                    wood.shade(0.7),
                );
            }
            block(
                m,
                at(0.0, 0.89, 0.0),
                Vec3::new(0.55, 0.26, 0.34),
                dark_metal(),
            );
            for dx in [-0.13, 0.13] {
                rod(m, at(dx, 1.02, 0.0), at(dx, 1.05, 0.0), 0.09, 10, metal);
            }
            block(
                m,
                at(0.2, 0.86, 0.18),
                Vec3::new(0.05, 0.05, 0.02),
                skin(Tex::Plain, [1.0, 0.25, 0.1]).glow(2.5),
            );
        }
        // Growths.
        b'f' => {
            let flesh = skin(Tex::Graft, [0.9, 0.7, 0.7]).gloss(0.9);
            for k in 0..4u32 {
                let h = seed.rotate_left(k * 7);
                let centre = at(
                    (h % 9) as f32 * 0.13 - 0.5,
                    0.25 + (h >> 4 & 7) as f32 * 0.12,
                    (h >> 8 & 7) as f32 * 0.14 - 0.5,
                );
                let r = 0.28 + (h >> 12 & 7) as f32 * 0.05;
                m.lump(9, 7, flesh, |d| {
                    let bumps = 1.0 + 0.25 * (d.x * 7.0 + d.y * 5.0).sin() * (d.z * 6.0).cos();
                    (centre + d * r * bumps, Vec3::ONE, 0.9)
                });
                rod(
                    m,
                    centre,
                    at(
                        (h % 5) as f32 * 0.3 - 0.6,
                        WALL_H,
                        (h % 7) as f32 * 0.2 - 0.6,
                    ),
                    0.05,
                    5,
                    flesh,
                );
            }
        }
        // A body that will stay down.
        b'h' => {
            let pose_yaw = (seed % 8) as f32 * 0.8;
            let mut look = crate::body::Look::human([0.35, 0.3, 0.28], [0.15, 0.15, 0.2]);
            look.skin.tint *= 0.7;
            let mut pose =
                crate::body::Pose::new(at(0.0, 0.0, 0.0), pose_yaw, crate::body::Stance::Lie);
            pose.arm_gone[0] = seed.is_multiple_of(2);
            pose.head_gone = seed.is_multiple_of(5);
            crate::body::draw(&crate::body::skeleton(&look, &pose), m);
            m.decal(
                at(-0.8, 0.01, 0.8),
                Vec3::X * 1.6,
                Vec3::NEG_Z * 1.6,
                skin(Tex::Blood, [0.6; 3]).gloss(0.9),
            );
        }
        _ => {}
    }
}

/// Doors at their present swing, with their frames.
pub fn doors(level: &Level, out: &mut Mesh) {
    let frame = skin(Tex::Wood, [0.28, 0.2, 0.15]).gloss(0.3);
    for d in &level.doors {
        door(d, frame, out);
    }
}

fn door(d: &Door, frame: Skin, out: &mut Mesh) {
    let (x, z) = d.at;
    // `side` runs across the doorway.
    let side = if d.east_west { Vec3::Z } else { Vec3::X };
    let through = if d.east_west { Vec3::X } else { Vec3::Z };
    let centre = Vec3::new(x, 0.0, z);
    let width = 1.7;
    let sized =
        |along: f32, y: f32, deep: f32| side.abs() * along + Vec3::Y * y + through.abs() * deep;
    let jamb = (CELL - width) / 2.0;
    for k in [-1.0, 1.0] {
        block(
            out,
            centre + side * k * (width / 2.0 + jamb / 2.0) + Vec3::Y * WALL_H / 2.0,
            sized(jamb, WALL_H, 0.34),
            frame,
        );
    }
    block(
        out,
        centre + Vec3::Y * (WALL_H - 0.4),
        sized(width, 0.8, 0.34),
        frame,
    );
    let paint = match d.lock {
        Some(0) => skin(Tex::Metal, [0.55, 0.16, 0.12]),
        Some(1) => skin(Tex::Metal, [0.14, 0.24, 0.55]),
        Some(_) => skin(Tex::Metal, [0.55, 0.45, 0.12]),
        None => skin(Tex::Wood, [0.50, 0.40, 0.30]),
    }
    .gloss(0.35);
    let hinge = centre - side * (width / 2.0);
    let angle = d.swing * 1.65;
    let dir = side * angle.cos() + through * angle.sin();
    let turn = Mat4::from_translation(hinge + dir * (width / 2.0) + Vec3::Y * 1.2)
        * Mat4::from_rotation_y((-dir.z).atan2(dir.x));
    out.block(Vec3::new(width, 2.4, 0.09), turn, paint);
    for face in [-0.07, 0.07] {
        out.block(
            Vec3::new(0.14, 0.05, 0.05),
            turn * Mat4::from_translation(Vec3::new(0.6, -0.1, face)),
            dark_metal(),
        );
        out.block(
            Vec3::new(0.5, 0.6, 0.01),
            turn * Mat4::from_translation(Vec3::new(0.0, 0.45, face * 0.7)),
            skin(Tex::Plain, [0.05, 0.07, 0.07]).gloss(0.9),
        );
    }
}

/// A thing lying on the floor, or turning in the item case.
pub fn item(it: Item, out: &mut Mesh, place: Mat4) {
    let mut m = Mesh::new();
    let metal = dark_metal().gloss(0.7);
    let card = |c: [f32; 3]| skin(Tex::Paper, c);
    let leaf = skin(Tex::Cloth, [0.25, 0.65, 0.2]).span(0.2);
    match it {
        Item::Pistol => gun(Weapon::Pistol, &mut m),
        Item::Shotgun => gun(Weapon::Shotgun, &mut m),
        Item::Magnum => gun(Weapon::Magnum, &mut m),
        Item::Flamer => gun(Weapon::Flamer, &mut m),
        Item::PistolAmmo | Item::MagnumAmmo | Item::Shells | Item::Casings => {
            let colour = match it {
                Item::PistolAmmo => [0.85, 0.7, 0.2],
                Item::Shells => [0.7, 0.12, 0.1],
                Item::MagnumAmmo => [0.3, 0.35, 0.6],
                _ => [0.5, 0.45, 0.35],
            };
            block(
                &mut m,
                Vec3::new(0.0, 0.05, 0.0),
                Vec3::new(0.2, 0.1, 0.13),
                card(colour),
            );
            for k in 0..3 {
                let x = -0.06 + k as f32 * 0.06;
                rod(
                    &mut m,
                    Vec3::new(x, 0.1, 0.0),
                    Vec3::new(x, 0.15, 0.0),
                    0.018,
                    6,
                    skin(Tex::Metal, [0.9, 0.7, 0.3]).gloss(0.9),
                );
            }
        }
        Item::Herb | Item::DoubleHerb => {
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.08, 0.0),
                0.08,
                9,
                skin(Tex::Wood, [0.6, 0.3, 0.2]),
            );
            let n = if it == Item::Herb { 5 } else { 9 };
            for k in 0..n {
                let a = k as f32 * 2.4;
                let tip = Vec3::new(a.cos() * 0.13, 0.17 + (k % 3) as f32 * 0.04, a.sin() * 0.13);
                m.loft(
                    &[
                        ring(0.0, 0.08, 0.0, 0.008, 0.008),
                        ring(tip.x * 0.6, tip.y, tip.z * 0.6, 0.045, 0.012),
                        ring(tip.x, tip.y - 0.02, tip.z, 0.004, 0.004),
                    ],
                    5,
                    leaf,
                );
            }
        }
        Item::Antiseptic | Item::Bottle | Item::Fuel => {
            let body = match it {
                Item::Antiseptic => skin(Tex::Plain, [0.6, 0.3, 0.1]).gloss(1.0),
                Item::Bottle => skin(Tex::Plain, [0.15, 0.35, 0.25]).gloss(1.0),
                _ => skin(Tex::Metal, [0.65, 0.15, 0.1]).gloss(0.6),
            };
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.18, 0.0),
                0.065,
                10,
                body,
            );
            rod(
                &mut m,
                Vec3::new(0.0, 0.18, 0.0),
                Vec3::new(0.0, 0.25, 0.0),
                0.022,
                8,
                metal,
            );
        }
        Item::FirstAid => {
            block(
                &mut m,
                Vec3::new(0.0, 0.09, 0.0),
                Vec3::new(0.3, 0.18, 0.22),
                card([0.8, 0.82, 0.8]),
            );
            block(
                &mut m,
                Vec3::new(0.0, 0.09, 0.115),
                Vec3::new(0.11, 0.035, 0.008),
                card([0.8, 0.05, 0.05]),
            );
            block(
                &mut m,
                Vec3::new(0.0, 0.09, 0.115),
                Vec3::new(0.035, 0.11, 0.008),
                card([0.8, 0.05, 0.05]),
            );
        }
        Item::Powder | Item::StrongPowder => {
            let colour = if it == Item::Powder {
                [0.4, 0.38, 0.3]
            } else {
                [0.5, 0.2, 0.15]
            };
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.14, 0.0),
                0.07,
                10,
                skin(Tex::Metal, colour),
            );
            rod(
                &mut m,
                Vec3::new(0.0, 0.14, 0.0),
                Vec3::new(0.0, 0.16, 0.0),
                0.075,
                10,
                metal,
            );
        }
        Item::Firebomb => {
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.17, 0.0),
                0.055,
                9,
                skin(Tex::Plain, [0.5, 0.3, 0.08]).gloss(1.0),
            );
            rod(
                &mut m,
                Vec3::new(0.0, 0.17, 0.0),
                Vec3::new(0.03, 0.28, 0.0),
                0.014,
                5,
                skin(Tex::Gown, [0.8, 0.7, 0.5]),
            );
        }
        Item::Flash => {
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.15, 0.0),
                0.045,
                9,
                skin(Tex::Metal, [0.35, 0.4, 0.45]).gloss(0.6),
            );
            rod(
                &mut m,
                Vec3::new(0.0, 0.15, 0.0),
                Vec3::new(0.0, 0.19, 0.0),
                0.02,
                6,
                metal,
            );
        }
        Item::Parts => {
            for k in 0..5 {
                let a = k as f32 * 1.3;
                block(
                    &mut m,
                    Vec3::new(a.cos() * 0.08, 0.02, a.sin() * 0.08),
                    Vec3::new(0.09, 0.035, 0.035),
                    metal,
                );
            }
            rod(
                &mut m,
                Vec3::ZERO,
                Vec3::new(0.0, 0.07, 0.0),
                0.04,
                6,
                metal,
            );
        }
        Item::Pouch => {
            let canvas = skin(Tex::Cloth, [0.35, 0.3, 0.2]).span(0.3);
            block(
                &mut m,
                Vec3::new(0.0, 0.1, 0.0),
                Vec3::new(0.3, 0.2, 0.13),
                canvas,
            );
            block(
                &mut m,
                Vec3::new(0.0, 0.19, 0.02),
                Vec3::new(0.31, 0.04, 0.16),
                canvas.shade(0.7),
            );
        }
    }
    out.add(&m, place);
}

/// A weapon pointing down -Z with its grip at the origin.
pub fn gun(weapon: Weapon, m: &mut Mesh) {
    let steel = skin(Tex::Metal, [0.30, 0.31, 0.34]).gloss(0.75).span(0.3);
    let black = skin(Tex::Vinyl, [0.10, 0.10, 0.11]).gloss(0.4).span(0.2);
    let wood = skin(Tex::Wood, [0.45, 0.25, 0.14]).gloss(0.4).span(0.3);
    let v = Vec3::new;
    let grip = |m: &mut Mesh, s: Skin| {
        m.block(
            v(0.035, 0.12, 0.05),
            Mat4::from_translation(v(0.0, -0.035, 0.015)) * Mat4::from_rotation_x(-0.28),
            s,
        );
    };
    match weapon {
        Weapon::Knife => {
            block(m, v(0.0, 0.0, 0.02), v(0.03, 0.035, 0.11), black);
            block(m, v(0.0, 0.0, -0.04), v(0.05, 0.055, 0.012), steel);
            m.loft(
                &[
                    ring(0.0, 0.0, -0.045, 0.006, 0.028),
                    ring(0.0, 0.004, -0.19, 0.005, 0.024),
                    ring(0.0, 0.018, -0.26, 0.001, 0.002),
                ],
                4,
                steel.gloss(1.0),
            );
        }
        Weapon::Pistol => {
            grip(m, black);
            let gunmetal = steel.shade(0.55);
            // Slide, its top rib and the bright muzzle.
            block(m, v(0.0, 0.047, -0.055), v(0.038, 0.040, 0.21), gunmetal);
            block(m, v(0.0, 0.069, -0.055), v(0.024, 0.006, 0.21), gunmetal);
            rod(
                m,
                v(0.0, 0.047, -0.158),
                v(0.0, 0.047, -0.168),
                0.011,
                10,
                steel,
            );
            rod(
                m,
                v(0.0, 0.047, -0.166),
                v(0.0, 0.047, -0.170),
                0.006,
                8,
                black,
            );
            for k in 0..5 {
                let z = 0.018 + k as f32 * 0.007;
                block(m, v(0.0, 0.047, z), v(0.041, 0.030, 0.0025), black);
            }
            // Ejection port, frame and hammer.
            block(m, v(0.0195, 0.055, -0.045), v(0.002, 0.018, 0.045), black);
            block(m, v(0.0, 0.017, -0.055), v(0.032, 0.022, 0.19), black);
            block(m, v(0.0, 0.052, 0.056), v(0.012, 0.022, 0.014), gunmetal);
            // Trigger and its guard.
            block(m, v(0.0, -0.022, -0.055), v(0.012, 0.006, 0.062), black);
            block(m, v(0.0, -0.004, -0.085), v(0.012, 0.040, 0.006), black);
            block(m, v(0.0, -0.002, -0.042), v(0.006, 0.028, 0.006), steel);
            // Sights, with a dab of paint on each to line up in the dark.
            let dot = skin(Tex::Plain, [0.5, 1.0, 0.6]).glow(1.2);
            block(m, v(0.0, 0.078, -0.15), v(0.006, 0.012, 0.010), black);
            block(m, v(0.0, 0.081, -0.144), v(0.003, 0.003, 0.002), dot);
            for x in [-0.009, 0.009] {
                block(m, v(x, 0.078, 0.042), v(0.008, 0.012, 0.008), black);
                block(m, v(x, 0.081, 0.047), v(0.003, 0.003, 0.002), dot);
            }
        }
        Weapon::Magnum => {
            grip(m, wood);
            rod(m, v(0.0, 0.05, -0.09), v(0.0, 0.05, -0.31), 0.017, 8, steel);
            rod(m, v(0.0, 0.04, -0.01), v(0.0, 0.04, -0.09), 0.036, 6, steel);
            block(m, v(0.0, 0.035, 0.015), v(0.03, 0.05, 0.05), steel);
            block(m, v(0.0, 0.077, -0.29), v(0.008, 0.018, 0.015), black);
        }
        Weapon::Shotgun => {
            grip(m, wood);
            block(m, v(0.0, 0.03, -0.09), v(0.045, 0.07, 0.2), steel);
            rod(m, v(0.0, 0.05, -0.18), v(0.0, 0.05, -0.62), 0.018, 8, steel);
            rod(
                m,
                v(0.0, 0.018, -0.18),
                v(0.0, 0.018, -0.55),
                0.015,
                8,
                steel,
            );
            rod(m, v(0.0, 0.018, -0.27), v(0.0, 0.018, -0.42), 0.03, 8, wood);
            m.block(
                v(0.04, 0.085, 0.26),
                Mat4::from_translation(v(0.0, -0.015, 0.14)) * Mat4::from_rotation_x(0.18),
                wood,
            );
        }
        Weapon::Flamer => {
            grip(m, black);
            rod(m, v(0.0, 0.04, 0.08), v(0.0, 0.04, -0.3), 0.03, 8, steel);
            rod(m, v(0.0, 0.04, -0.3), v(0.0, 0.04, -0.42), 0.042, 8, black);
            rod(
                m,
                v(0.0, -0.04, -0.08),
                v(0.0, -0.04, -0.24),
                0.05,
                10,
                skin(Tex::Metal, [0.6, 0.15, 0.1]),
            );
            block(
                m,
                v(0.0, 0.08, -0.42),
                v(0.012, 0.012, 0.012),
                skin(Tex::Plain, [0.3, 0.6, 1.0]).glow(3.0),
            );
        }
    }
}

/// A forearm and a hand closed round something just past `wrist`.
pub fn hand(out: &mut Mesh, elbow: Vec3, wrist: Vec3, bloody: bool) {
    let sleeve = skin(Tex::Cloth, [0.20, 0.34, 0.26]).span(0.25);
    let flesh = skin(
        Tex::Flesh,
        if bloody {
            [0.74, 0.44, 0.38]
        } else {
            [0.82, 0.62, 0.52]
        },
    )
    .span(0.2)
    .gloss(0.2);
    let along = (wrist - elbow).normalize_or(Vec3::NEG_Z);
    let mid = elbow.lerp(wrist, 0.62);
    rod(out, elbow, mid, 0.048, 9, sleeve);
    rod(
        out,
        mid - along * 0.02,
        mid + along * 0.012,
        0.052,
        9,
        sleeve.shade(0.7),
    );
    rod(out, mid, wrist, 0.027, 8, flesh);
    if bloody {
        // Spots and a run of it, not a whole arm dipped red.
        let blood = skin(Tex::Plain, [0.20, 0.008, 0.008]).gloss(0.9);
        for (k, turn) in [(0.2, 1.1f32), (0.55, 4.0), (0.8, 2.4), (0.9, 0.3)] {
            let spot = mid.lerp(wrist, k) + Vec3::new(turn.cos(), turn.sin(), 0.0) * 0.023;
            rod(out, spot, spot + along * 0.014, 0.008, 5, blood);
        }
    }
    // A right arm curls its fingers to the left, a left arm to the right.
    let curl = if elbow.x > wrist.x { -1.0 } else { 1.0 };
    let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let side = if side.x * curl < 0.0 { -side } else { side };
    let up = side.cross(along).normalize_or(Vec3::Y);
    let up = if up.y < 0.0 { -up } else { up };
    let knuckles = wrist + along * 0.055;
    rod(out, wrist, knuckles, 0.031, 8, flesh);
    for k in 0..4 {
        let base = knuckles + up * (0.024 - k as f32 * 0.017) - side * 0.012;
        let bend = base + along * 0.030;
        let tip = bend + side * 0.036 - along * 0.004;
        rod(out, base, bend, 0.0092, 6, flesh);
        rod(out, bend, tip, 0.0086, 6, flesh);
        rod(
            out,
            tip,
            tip + side * 0.008 - along * 0.012,
            0.0078,
            6,
            flesh.shade(0.9),
        );
    }
    let root = wrist + along * 0.018 + up * 0.022;
    let joint = root + along * 0.032 + up * 0.012 + side * 0.012;
    rod(out, root, joint, 0.0125, 6, flesh);
    rod(
        out,
        joint,
        joint + along * 0.028 + side * 0.004,
        0.010,
        6,
        flesh,
    );
}
