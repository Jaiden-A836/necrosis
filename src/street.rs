//! The night outside Saint Orsola: the road, the houses, and the ambulance
//! from inside and out.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Vec3};

use crate::body::{self, Part, Pose, Stance};
use crate::level::{Level, CELL};
use crate::mesh::{Mesh, Skin};
use crate::scene::{block, hand, rod, skin};
use crate::story::Who;
use crate::texture::Tex;

/// Width of the pavement along each side of the road.
const PAVEMENT: f32 = 1.1;

fn hash(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h.wrapping_mul(0x2C1B_3C6D)
}

/// Everything out of doors that never moves.
pub fn build(level: &Level, m: &mut Mesh) {
    let asphalt = skin(Tex::Grime, [0.20, 0.21, 0.24]).gloss(0.75).span(2.2);
    let paving = skin(Tex::Plaster, [0.30, 0.29, 0.28]).gloss(0.3).span(1.4);
    let kerb = skin(Tex::Plaster, [0.48, 0.47, 0.44]);
    let paint = skin(Tex::Plain, [0.75, 0.68, 0.35]).glow(0.05);
    let half = CELL / 2.0;
    let mut mid = 0.0;
    let mut length = 0.0f32;
    for r in 0..level.rows {
        for c in 0..level.cols {
            let cell = (c, r);
            if !level.open(cell)
                || level.sign(cell) != b',' && level.sign(cell) != b'P' && level.sign(cell) != b'X'
            {
                continue;
            }
            let (x, z) = level.center(cell);
            length = length.max(x + half);
            if r == level.rows / 2 {
                mid = z;
                for dx in [-0.75, 0.75] {
                    block(
                        m,
                        Vec3::new(x + dx, 0.006, z),
                        Vec3::new(0.8, 0.008, 0.12),
                        paint,
                    );
                }
            }
            m.panel(
                Vec3::new(x - half, 0.0, z + half),
                Vec3::X * CELL,
                Vec3::NEG_Z * CELL,
                asphalt,
            );
            for (dc, dr) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if level.open((c + dc, r + dr)) {
                    continue;
                }
                let out = Vec3::new(dc as f32, 0.0, dr as f32);
                if dr != 0 {
                    let walk = Vec3::new(x, 0.05, z) + out * (half - PAVEMENT / 2.0);
                    block(m, walk, Vec3::new(CELL, 0.1, PAVEMENT), paving);
                    let edge = Vec3::new(x, 0.07, z) + out * (half - PAVEMENT);
                    block(m, edge, Vec3::new(CELL, 0.14, 0.12), kerb);
                    facade(m, Vec3::new(x, 0.0, z) + out * half, -out, hash(c, r + dr));
                } else if dc < 0 {
                    facade(m, Vec3::new(x, 0.0, z) + out * half, -out, hash(c + dc, r));
                } else {
                    hospital(m, Vec3::new(x, 0.0, z) + out * half, r == level.rows / 2);
                }
            }
        }
    }
    // Wet patches that catch the lamps.
    for k in 0..24 {
        let h = hash(k, 77);
        let at = Vec3::new(
            CELL + (h % 1000) as f32 / 1000.0 * (length - 2.0 * CELL),
            0.009,
            mid + ((h >> 10) % 100) as f32 / 100.0 * 5.0 - 2.5,
        );
        let size = 0.7 + (h >> 20 & 7) as f32 * 0.18;
        let water = skin(Tex::Smear, [0.05, 0.07, 0.10]).gloss(1.0);
        m.decal(at, Vec3::X * size, Vec3::NEG_Z * size, water);
    }
}

/// One house front, `along` half a cell either way, facing `inward`.
fn facade(m: &mut Mesh, foot: Vec3, inward: Vec3, seed: u32) {
    let along = Vec3::Y.cross(inward);
    let tall = 5.0 + (seed % 5) as f32 * 1.1;
    let brick = [
        [0.26, 0.17, 0.14],
        [0.17, 0.17, 0.20],
        [0.24, 0.22, 0.17],
        [0.14, 0.18, 0.17],
    ][(seed >> 3) as usize % 4];
    let front = skin(Tex::Plaster, brick).span(1.3);
    let at = foot - along * (CELL / 2.0);
    m.panel(at, along * CELL, Vec3::Y * tall, front);
    let size = |w: f32, h: f32, d: f32| {
        Vec3::new(
            w * along.x.abs() + d * inward.x.abs(),
            h,
            w * along.z.abs() + d * inward.z.abs(),
        )
    };
    block(
        m,
        foot + Vec3::Y * tall + inward * 0.08,
        size(CELL, 0.25, 0.3),
        front.shade(0.6),
    );
    block(
        m,
        foot + Vec3::Y * 2.6 + inward * 0.05,
        size(CELL, 0.14, 0.14),
        front.shade(0.7),
    );
    let frame = skin(Tex::Metal, [0.16, 0.16, 0.17]);
    let dark = skin(Tex::Plain, [0.015, 0.02, 0.035]).gloss(0.9);
    let lit = skin(Tex::Plain, [0.95, 0.68, 0.30]).glow(0.9);
    let mut floor = 3.5;
    let mut n = 0;
    while floor + 0.6 < tall {
        for side in [-0.75, 0.75] {
            let h = seed.rotate_left(n * 5 + 3);
            n += 1;
            let pane = foot + along * side + Vec3::Y * floor + inward * 0.02;
            block(m, pane, size(0.85, 1.05, 0.04), frame);
            block(
                m,
                pane + inward * 0.02,
                size(0.72, 0.92, 0.03),
                if h.is_multiple_of(6) { lit } else { dark },
            );
            block(m, pane + inward * 0.04, size(0.05, 0.92, 0.02), frame);
            block(
                m,
                pane - Vec3::Y * 0.58 + inward * 0.08,
                size(1.0, 0.08, 0.16),
                front.shade(1.4),
            );
        }
        floor += 1.7;
    }
    // The ground floor: a shut door or a shuttered shop.
    if seed.is_multiple_of(3) {
        let door = foot + Vec3::Y * 1.05 + inward * 0.03;
        block(
            m,
            door,
            size(1.0, 2.1, 0.06),
            skin(Tex::Wood, [0.28, 0.16, 0.12]),
        );
        block(
            m,
            door + along * 0.3 + inward * 0.06,
            size(0.07, 0.07, 0.05),
            skin(Tex::Metal, [0.8, 0.7, 0.4]).gloss(1.0),
        );
    } else {
        let shutter = foot + Vec3::Y * 1.15 + inward * 0.03;
        block(
            m,
            shutter,
            size(2.3, 1.9, 0.05),
            skin(Tex::Metal, [0.22, 0.23, 0.25]).gloss(0.4),
        );
        for k in 0..9 {
            let slat = shutter - Vec3::Y * 0.9 + Vec3::Y * (k as f32 * 0.22) + inward * 0.04;
            block(m, slat, size(2.3, 0.03, 0.02), frame);
        }
    }
}

/// The far end of the street.
fn hospital(m: &mut Mesh, foot: Vec3, entrance: bool) {
    let inward = Vec3::NEG_X;
    let stone = skin(Tex::Plaster, [0.42, 0.40, 0.36]).span(1.5);
    let half = CELL / 2.0;
    m.panel(
        foot + Vec3::new(0.0, 0.0, -half),
        Vec3::Z * CELL,
        Vec3::Y * 11.0,
        stone,
    );
    let dark = skin(Tex::Plain, [0.02, 0.03, 0.05]).gloss(0.8);
    let pale = skin(Tex::Plain, [0.55, 0.75, 0.62]).glow(0.55);
    for row in 0..4 {
        for (i, z) in [-0.8, 0.0, 0.8].into_iter().enumerate() {
            let pane = foot + inward * 0.04 + Vec3::new(0.0, 3.9 + row as f32 * 1.7, z);
            let on = hash(row, i as i32 + foot.z as i32).is_multiple_of(5);
            block(
                m,
                pane,
                Vec3::new(0.05, 1.1, 0.55),
                if on { pale } else { dark },
            );
        }
    }
    if entrance {
        for z in [-0.55, 0.55] {
            block(
                m,
                foot + inward * 0.06 + Vec3::new(0.0, 1.2, z),
                Vec3::new(0.08, 2.4, 1.0),
                pale,
            );
            block(
                m,
                foot + inward * 0.12 + Vec3::new(0.0, 1.2, z),
                Vec3::new(0.04, 0.08, 1.0),
                dark,
            );
        }
        block(
            m,
            foot + inward * 0.6 + Vec3::Y * 2.75,
            Vec3::new(1.2, 0.16, 2.7),
            stone.shade(0.7),
        );
        let red = skin(Tex::Plain, [1.0, 0.08, 0.06]).glow(2.4);
        block(
            m,
            foot + inward * 0.1 + Vec3::Y * 4.4,
            Vec3::new(0.06, 1.2, 0.36),
            red,
        );
        block(
            m,
            foot + inward * 0.1 + Vec3::Y * 4.4,
            Vec3::new(0.06, 0.36, 1.2),
            red,
        );
    }
}

/// The inside of the ambulance around the passenger's eyes, looking along +X.
pub fn cab(eye: Vec3, time: f32, out: &mut Mesh) {
    // Built with -Z ahead and +X to the driver's side.
    let at = Mat4::from_translation(eye + Vec3::Y * 0.08) * Mat4::from_rotation_y(-FRAC_PI_2);
    let v = Vec3::new;
    let move_to = |p: Vec3| Mat4::from_translation(p);
    let vinyl = Skin::new(Tex::Plain, [0.045, 0.045, 0.052]).gloss(0.25);
    let trim = Skin::new(Tex::Plain, [0.018, 0.018, 0.022]).gloss(0.4);
    let body_paint = Skin::new(Tex::Metal, [0.80, 0.80, 0.78])
        .gloss(0.6)
        .span(1.5);
    let cloth = Skin::new(Tex::Cloth, [0.16, 0.17, 0.22]).span(0.6);
    let red = Skin::new(Tex::Metal, [0.55, 0.05, 0.04]).gloss(0.6);
    let mut m = Mesh::new();
    // Dashboard, down to the floor, with a lip over the instruments.
    m.block(v(2.5, 0.09, 0.42), move_to(v(0.35, -0.41, -0.90)), vinyl);
    m.block(v(2.5, 0.05, 0.07), move_to(v(0.35, -0.445, -0.69)), trim);
    m.block(
        v(2.5, 0.75, 0.10),
        move_to(v(0.35, -0.84, -0.82)),
        vinyl.shade(0.8),
    );
    // Floor, roof and the wall behind the seats.
    m.block(v(2.5, 0.06, 1.9), move_to(v(0.35, -1.45, -0.15)), trim);
    m.block(
        v(2.5, 0.06, 1.5),
        move_to(v(0.35, 0.56, 0.05)),
        vinyl.shade(0.9),
    );
    m.block(
        v(2.5, 2.0, 0.08),
        move_to(v(0.35, -0.45, 0.62)),
        vinyl.shade(0.7),
    );
    // Windscreen frame.
    m.block(v(2.5, 0.12, 0.14), move_to(v(0.35, 0.52, -0.80)), trim);
    for (x, lean) in [(-0.86, -0.20), (1.56, 0.20)] {
        m.block(
            v(0.10, 1.05, 0.10),
            move_to(v(x, 0.10, -0.96)) * Mat4::from_rotation_z(lean),
            trim,
        );
    }
    // Side doors up to the window sill, and the post behind each window.
    for x in [-0.92, 1.62] {
        m.block(
            v(0.09, 1.2, 1.55),
            move_to(v(x, -0.85, -0.2)),
            body_paint.shade(0.45),
        );
        m.block(v(0.11, 0.06, 1.55), move_to(v(x, -0.24, -0.2)), trim);
        m.block(v(0.09, 0.85, 0.10), move_to(v(x, 0.17, 0.35)), trim);
        m.block(v(0.09, 0.09, 1.55), move_to(v(x, 0.52, -0.2)), trim);
    }
    // Bonnet beyond the glass.
    m.block(
        v(2.3, 0.14, 1.15),
        move_to(v(0.35, -0.72, -1.80)) * Mat4::from_rotation_x(-0.06),
        body_paint.shade(0.4),
    );
    m.block(v(2.3, 0.04, 0.16), move_to(v(0.35, -0.64, -1.75)), red);
    // Wipers resting on the glass.
    for x in [-0.25, 0.9] {
        m.block(
            v(0.55, 0.012, 0.012),
            move_to(v(x, -0.27, -1.08)) * Mat4::from_rotation_z(0.06),
            trim,
        );
    }
    // Mirror and sun visor.
    m.block(v(0.24, 0.08, 0.03), move_to(v(0.32, 0.36, -0.78)), trim);
    m.block(v(0.02, 0.10, 0.02), move_to(v(0.32, 0.45, -0.78)), trim);
    m.block(v(0.55, 0.03, 0.2), move_to(v(-0.3, 0.47, -0.68)), vinyl);
    // Radio with its small green window, and two dials.
    m.block(v(0.34, 0.12, 0.07), move_to(v(0.22, -0.45, -0.66)), trim);
    let green = Skin::new(Tex::Plain, [0.2, 0.9, 0.45]).glow(0.7);
    m.block(
        v(0.16, 0.035, 0.01),
        move_to(v(0.19, -0.435, -0.622)),
        green,
    );
    for x in [0.31, 0.35] {
        m.block(
            v(0.022, 0.022, 0.02),
            move_to(v(x, -0.47, -0.62)),
            body_paint.shade(0.5),
        );
    }
    let amber = Skin::new(Tex::Plain, [1.0, 0.65, 0.2]).glow(0.6);
    for x in [0.64, 0.84] {
        m.block(v(0.09, 0.012, 0.005), move_to(v(x, -0.37, -0.652)), amber);
    }
    // The instrument hood in front of the driver, with two lit dials.
    m.block(v(0.46, 0.09, 0.16), move_to(v(0.60, -0.35, -0.80)), trim);
    let dial = Skin::new(Tex::Plain, [0.55, 0.85, 0.9]).glow(0.5);
    for x in [0.50, 0.70] {
        rod(
            &mut m,
            v(x, -0.352, -0.722),
            v(x, -0.352, -0.718),
            0.028,
            10,
            dial,
        );
        m.block(v(0.004, 0.026, 0.004), move_to(v(x, -0.345, -0.714)), trim);
    }
    // Vents.
    for x in [-0.55, 1.2] {
        for k in 0..3 {
            m.block(
                v(0.22, 0.012, 0.01),
                move_to(v(x, -0.43 - k as f32 * 0.03, -0.66)),
                trim,
            );
        }
    }
    // Seats: yours, and the driver's run forward.
    for (x, z) in [(0.0, 0.12), (0.74, -0.14)] {
        m.block(v(0.55, 0.12, 0.55), move_to(v(x, -1.02, z)), cloth);
        m.block(v(0.55, 0.85, 0.14), move_to(v(x, -0.58, z + 0.34)), cloth);
    }
    // The wheel, tipped toward the driver.
    let wheel = |k: usize| {
        let a = k as f32 / 16.0 * std::f32::consts::TAU;
        let turn = (time * 1.3).sin() * 0.04;
        v(
            0.72 + (a + turn).cos() * 0.21,
            -0.43 + (a + turn).sin() * 0.19,
            -0.64 + (a + turn).sin() * 0.07,
        )
    };
    for k in 0..16 {
        rod(&mut m, wheel(k), wheel(k + 1), 0.022, 6, trim);
    }
    rod(&mut m, wheel(0), wheel(8), 0.014, 5, trim);
    rod(
        &mut m,
        v(0.72, -0.43, -0.64),
        v(0.72, -0.55, -0.86),
        0.04,
        6,
        trim,
    );
    // Mika: head and body in the next seat, hands on the wheel.
    let mut pose = Pose::new(v(0.74, -1.02, -0.28), 0.0, Stance::Sit);
    pose.phase = time;
    let seated: Vec<_> = body::skeleton(&Who::Mika.look(), &pose)
        .into_iter()
        .filter(|s| !matches!(s.part, Part::Arm(_)))
        .collect();
    body::draw(&seated, &mut m);
    hand(&mut m, v(0.56, -0.58, -0.44), wheel(6), false);
    hand(&mut m, v(0.94, -0.58, -0.44), wheel(2), false);
    out.add(&m, at);
}

/// The ambulance from outside, nose toward -Z.
pub fn ambulance(place: Mat4, time: f32, out: &mut Mesh) {
    let v = Vec3::new;
    let white = Skin::new(Tex::Plain, [0.48, 0.49, 0.49]).gloss(0.4);
    let red = Skin::new(Tex::Plain, [0.6, 0.04, 0.03]).gloss(0.6);
    let glass = Skin::new(Tex::Plain, [0.03, 0.05, 0.07]).gloss(1.0);
    let black = Skin::new(Tex::Vinyl, [0.05, 0.05, 0.05]).gloss(0.3);
    let mut m = Mesh::new();
    block(&mut m, v(0.0, 1.45, 0.85), v(2.3, 1.9, 3.1), white);
    block(
        &mut m,
        v(0.0, 1.20, -1.35),
        v(2.2, 1.45, 1.3),
        white.shade(0.95),
    );
    block(
        &mut m,
        v(0.0, 0.80, -2.35),
        v(2.15, 0.65, 0.75),
        white.shade(0.9),
    );
    for x in [-1.16, 1.16] {
        block(&mut m, v(x, 1.05, 0.85), v(0.02, 0.24, 3.1), red);
        block(&mut m, v(x, 1.80, 0.9), v(0.02, 0.72, 0.22), red);
        block(&mut m, v(x, 1.80, 0.9), v(0.02, 0.22, 0.72), red);
        block(&mut m, v(x * 0.96, 1.55, -1.45), v(0.02, 0.55, 0.85), glass);
    }
    // Windscreen, cracked through.
    block(&mut m, v(0.0, 1.58, -2.01), v(1.95, 0.60, 0.03), glass);
    for (x, y, lean) in [(-0.3, 1.62, 0.6), (-0.15, 1.52, -0.9), (-0.42, 1.5, 1.6)] {
        let crack = Skin::new(Tex::Plain, [0.6, 0.7, 0.75]).glow(0.15);
        m.block(
            v(0.45, 0.012, 0.01),
            Mat4::from_translation(v(x, y, -2.035)) * Mat4::from_rotation_z(lean),
            crack,
        );
    }
    block(&mut m, v(0.0, 0.50, -2.74), v(2.2, 0.22, 0.08), black);
    for x in [-0.72, 0.72] {
        let lamp = Skin::new(Tex::Plain, [1.0, 0.93, 0.75]).glow(if x < 0.0 { 2.0 } else { 0.0 });
        block(&mut m, v(x, 0.82, -2.73), v(0.34, 0.2, 0.04), lamp);
    }
    for z in [-1.7, 1.5] {
        for x in [-1.05, 1.05] {
            rod(
                &mut m,
                v(x - 0.16, 0.42, z),
                v(x + 0.16, 0.42, z),
                0.42,
                12,
                black,
            );
            rod(
                &mut m,
                v(x - 0.17, 0.42, z),
                v(x + 0.17, 0.42, z),
                0.17,
                8,
                white.shade(0.5),
            );
        }
    }
    // The back doors, one sprung open on a lit, bloodied inside.
    let seam = black;
    let inside = Skin::new(Tex::Plain, [0.55, 0.62, 0.60]).glow(0.5);
    block(&mut m, v(0.52, 1.45, 2.41), v(0.98, 1.65, 0.02), inside);
    block(&mut m, v(0.52, 0.95, 2.43), v(0.8, 0.12, 0.02), seam);
    let smear = Skin::new(Tex::Splatter, [0.5, 0.02, 0.02]).gloss(0.8);
    m.decal(
        v(0.95, 0.9, 2.44),
        v(-0.8, 0.0, 0.0),
        v(0.0, 0.9, 0.0),
        smear,
    );
    let swing = Mat4::from_translation(v(1.03, 1.45, 2.42)) * Mat4::from_rotation_y(1.9);
    m.block(
        v(0.98, 1.65, 0.07),
        swing * Mat4::from_translation(v(-0.49, 0.0, 0.0)),
        white,
    );
    for y in [1.82, 1.08] {
        block(&mut m, v(-0.52, y, 2.41), v(0.9, 0.03, 0.02), seam);
    }
    block(&mut m, v(-0.52, 1.85, 2.42), v(0.6, 0.45, 0.02), glass);
    block(&mut m, v(-0.02, 1.45, 2.42), v(0.04, 1.75, 0.03), seam);
    block(&mut m, v(-0.5, 0.92, 2.42), v(1.0, 0.16, 0.02), red);
    block(&mut m, v(0.0, 0.46, 2.5), v(2.25, 0.14, 0.22), black);
    for x in [-1.0, 1.0] {
        let tail = Skin::new(Tex::Plain, [1.0, 0.06, 0.03]).glow(1.6);
        block(&mut m, v(x, 0.72, 2.43), v(0.16, 0.3, 0.02), tail);
    }
    // The light bar still turns.
    let beat = (time * 5.0).sin() > 0.0;
    for (x, colour, on) in [
        (-0.45, [1.0, 0.05, 0.05], beat),
        (0.45, [0.1, 0.25, 1.0], !beat),
    ] {
        let lens = Skin::new(Tex::Plain, colour).glow(if on { 3.0 } else { 0.25 });
        block(&mut m, v(x, 2.48, -0.45), v(0.75, 0.16, 0.3), lens);
    }
    out.add(&m, place);
}
