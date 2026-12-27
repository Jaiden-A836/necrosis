//! Box geometry: the only primitive the renderer draws.

use crate::campaign::Chapter;
use crate::entity::Kind;
use crate::level::{Item, Level, CELL, WALL_H};
use crate::synth::Surface;

#[derive(Clone, Copy, Debug)]
pub struct Cube {
    pub pos: [f32; 3],
    pub size: [f32; 3],
    /// Rotation about the vertical axis: local +X maps to (cos, 0, sin).
    pub yaw: f32,
    pub color: [f32; 3],
    pub emissive: f32,
}

pub fn cube(pos: [f32; 3], size: [f32; 3], color: [f32; 3]) -> Cube {
    Cube {
        pos,
        size,
        yaw: 0.0,
        color,
        emissive: 0.0,
    }
}

pub fn glow(mut c: Cube, emissive: f32) -> Cube {
    c.emissive = emissive;
    c
}

/// Void colour behind a level, taken from its walls.
pub fn background(chapter: &Chapter) -> [f32; 3] {
    chapter.wall.map(|c| c * 0.6)
}

const BLOOD: [f32; 3] = [0.34, 0.01, 0.01];
const MEAT: [f32; 3] = [0.55, 0.03, 0.02];
const PALE: [f32; 3] = [0.72, 0.58, 0.48];
const BONE: [f32; 3] = [0.85, 0.78, 0.62];

/// A stable pseudo-random number in 0..1 for a cell.
fn hash(c: i32, r: i32, salt: u32) -> f32 {
    let mut x = (c as u32).wrapping_mul(0x9E37_79B1) ^ (r as u32).wrapping_mul(0x85EB_CA6B) ^ salt;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 13;
    (x % 1000) as f32 / 1000.0
}

/// Walls, trim, pillars, ceiling lights, gore and the exit door. Lights
/// flicker with `dread`.
pub fn level(
    level: &Level,
    chapter: &Chapter,
    time: f32,
    dread: f32,
    exit_open: bool,
) -> Vec<Cube> {
    let span = level.cols.max(level.rows) as f32 * CELL;
    let mut out = vec![cube([0.0, -0.06, 0.0], [span, 0.12, span], chapter.floor)];
    if !chapter.outdoors {
        out.push(glow(
            cube(
                [0.0, WALL_H + 0.07, 0.0],
                [span, 0.14, span],
                chapter.wall.map(|c| (c * 1.08).min(1.0)),
            ),
            0.04,
        ));
    }
    let fleshy = chapter.monster == Kind::Mother;
    for r in 0..level.rows {
        for c in 0..level.cols {
            let (x, z) = level.cell_to_world((c, r));
            let ch = level.cell(c, r);
            if ch == b'#' {
                if chapter.outdoors {
                    thicket(chapter, (c, r), (x, z), &mut out);
                    continue;
                }
                out.push(cube(
                    [x, WALL_H * 0.5, z],
                    [CELL, WALL_H, CELL],
                    chapter.wall,
                ));
                out.push(cube(
                    [x, 0.11, z],
                    [CELL + 0.03, 0.22, CELL + 0.03],
                    chapter.trim,
                ));
                stains(level, (c, r), fleshy, time, &mut out);
                continue;
            }
            match ch {
                b'L' => {
                    out.push(cube(
                        [x, WALL_H * 0.5, z],
                        [0.9, WALL_H, 0.9],
                        chapter.wall.map(|c| c * 0.85),
                    ));
                    out.push(cube([x, 0.11, z], [0.94, 0.22, 0.94], chapter.trim));
                }
                b'g' => glass(chapter, (c, r), (x, z), &mut out),
                b'h' => corpse((c, r), (x, z), &mut out),
                b'H' => hanging((x, z), time, &mut out),
                _ => {
                    if hash(c, r, 7) < 0.16 {
                        let size = 0.5 + hash(c, r, 8) * 1.4;
                        out.push(cube(
                            [x + hash(c, r, 9) - 0.5, 0.012, z + hash(c, r, 10) - 0.5],
                            [size, 0.02, size * 0.7],
                            BLOOD,
                        ));
                    }
                }
            }
            if r % 2 == 1 && c % 2 == 1 && !chapter.outdoors {
                // Some fittings are dying even when nothing is near.
                let broken =
                    hash(c, r, 3) < 0.22 && (time * 11.0 + hash(c, r, 4) * 20.0).sin() > 0.2;
                let wave = (time * 37.0 + c as f32 * 1.7 + r as f32 * 2.3).sin();
                let flicker = if broken || (dread > 0.2 && wave > 1.0 - dread * 0.85) {
                    0.15
                } else {
                    1.0
                };
                let color = if flicker > 0.5 {
                    [0.95, 0.95, 0.72]
                } else {
                    [0.35, 0.34, 0.22]
                };
                out.push(glow(
                    cube([x, WALL_H - 0.04, z], [2.2, 0.08, 0.75], color),
                    (1.2 - dread * 0.45) * flicker,
                ));
            }
        }
    }
    exit_door(level, exit_open, &mut out);
    out
}

/// A wall of black trunks, packed too tight to pass.
fn thicket(chapter: &Chapter, (c, r): (i32, i32), (x, z): (f32, f32), out: &mut Vec<Cube>) {
    out.push(cube([x, 0.5, z], [CELL, 1.0, CELL], chapter.trim));
    for i in 0..4 {
        let (a, b) = (hash(c, r, 110 + i), hash(c, r, 120 + i));
        let at = [
            x + (i % 2) as f32 * 2.2 - 1.1 + (a - 0.5),
            3.5,
            z + (i / 2) as f32 * 2.2 - 1.1 + (b - 0.5),
        ];
        let girth = 0.45 + a * 0.7;
        let mut trunk = cube(at, [girth, 7.0, girth], chapter.wall);
        trunk.yaw = b * 3.0;
        out.push(trunk);
        let mut limb = cube(
            [at[0], 1.6 + b * 2.0, at[2]],
            [2.6, 0.12, 0.12],
            chapter.wall,
        );
        limb.yaw = a * 6.0;
        out.push(limb);
    }
}

/// Smears, handprints and, in the nest, breathing growths on open wall faces.
fn stains(level: &Level, (c, r): (i32, i32), fleshy: bool, time: f32, out: &mut Vec<Cube>) {
    let (x, z) = level.cell_to_world((c, r));
    let edge = CELL * 0.5 + 0.02;
    for (i, (dc, dr)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
        let salt = 20 + i as u32 * 7;
        if !level.walkable(c + dc, r + dr) || hash(c, r, salt) > 0.3 {
            continue;
        }
        let along = (hash(c, r, salt + 1) - 0.5) * 2.4;
        let height = 0.8 + hash(c, r, salt + 2) * 1.8;
        let at = |along: f32, y: f32| {
            [
                x + dc as f32 * edge + dr as f32 * along,
                y,
                z + dr as f32 * edge + dc as f32 * along,
            ]
        };
        let size = |w: f32, h: f32| {
            if dc != 0 {
                [0.04, h, w]
            } else {
                [w, h, 0.04]
            }
        };
        if fleshy {
            let swell = 1.0 + (time * 2.2 + hash(c, r, salt + 3) * 6.0).sin() * 0.12;
            let mut lump = cube(at(along, height), size(0.9 * swell, 0.7 * swell), MEAT);
            lump.emissive = 0.08;
            out.push(lump);
            out.push(cube(at(along + 0.1, height - 0.9), size(0.07, 1.2), MEAT));
        } else {
            out.push(cube(at(along, height), size(0.55, 0.45), BLOOD));
            for f in 0..3 {
                let drip = 0.3 + hash(c, r, salt + 4 + f) * 1.1;
                out.push(cube(
                    at(along - 0.18 + f as f32 * 0.18, height - 0.2 - drip * 0.5),
                    size(0.05, drip),
                    BLOOD,
                ));
            }
        }
    }
}

fn glass(chapter: &Chapter, (c, r): (i32, i32), (x, z): (f32, f32), out: &mut Vec<Cube>) {
    if chapter.hazard == Surface::Water {
        // Standing water.
        out.push(glow(
            cube([x, 0.015, z], [3.8, 0.02, 3.8], [0.10, 0.24, 0.34]),
            0.25,
        ));
        return;
    }
    for i in 0..16 {
        let (a, b) = (hash(c, r, 40 + i), hash(c, r, 60 + i));
        let mut shard = glow(
            cube(
                [x + (a - 0.5) * 3.4, 0.03, z + (b - 0.5) * 3.4],
                [0.08 + a * 0.16, 0.03, 0.05],
                [0.80, 0.90, 0.92],
            ),
            0.7,
        );
        shard.yaw = a * 6.0;
        out.push(shard);
    }
}

fn corpse((c, r): (i32, i32), (x, z): (f32, f32), out: &mut Vec<Cube>) {
    let yaw = hash(c, r, 5) * 6.0;
    let (sin, cos) = yaw.sin_cos();
    let mut add = |dx: f32, y: f32, dz: f32, size: [f32; 3], color: [f32; 3]| {
        let mut part = cube(
            [x + dx * cos - dz * sin, y, z + dx * sin + dz * cos],
            size,
            color,
        );
        part.yaw = yaw;
        out.push(part);
    };
    add(0.0, 0.015, 0.0, [2.4, 0.03, 1.5], BLOOD);
    add(0.0, 0.18, 0.0, [0.8, 0.28, 0.42], [0.20, 0.20, 0.22]);
    add(0.12, 0.34, 0.0, [0.34, 0.1, 0.24], MEAT);
    add(0.68, 0.17, 0.12, [0.28, 0.26, 0.28], PALE);
    add(0.7, 0.3, 0.07, [0.07, 0.03, 0.07], BLOOD);
    add(-0.75, 0.1, 0.2, [0.8, 0.15, 0.16], PALE);
    add(-0.7, 0.1, -0.3, [0.6, 0.15, 0.16], PALE);
    add(-1.2, 0.08, -0.55, [0.22, 0.1, 0.14], BONE);
    for i in 0..3 {
        add(0.0 + i as f32 * 0.13, 0.42, 0.0, [0.04, 0.14, 0.34], BONE);
    }
}

fn hanging((x, z): (f32, f32), time: f32, out: &mut Vec<Cube>) {
    let sway = (time * 1.1 + x).sin() * 0.16;
    let mut add = |y: f32, dz: f32, size: [f32; 3], color: [f32; 3]| {
        out.push(cube(
            [x + sway * (WALL_H - y) * 0.25, y, z + dz],
            size,
            color,
        ));
    };
    add(3.75, 0.0, [0.05, 0.9, 0.05], [0.30, 0.25, 0.18]);
    add(3.12, 0.0, [0.3, 0.34, 0.3], PALE);
    add(2.62, 0.0, [0.5, 0.66, 0.3], [0.55, 0.56, 0.52]);
    add(2.66, -0.17, [0.22, 0.4, 0.03], MEAT);
    add(1.95, -0.1, [0.14, 0.75, 0.14], PALE);
    add(2.02, 0.12, [0.14, 0.6, 0.14], PALE);
    add(2.4, -0.3, [0.1, 0.75, 0.1], PALE);
    add(0.015, 0.0, [1.1, 0.02, 1.1], BLOOD);
}

/// The things still lying around to be used.
pub fn items(level: &Level, chapter: &Chapter, taken: &[bool], time: f32) -> Vec<Cube> {
    let mut out = Vec::new();
    for (item, &gone) in level.items.iter().zip(taken) {
        let (x, z) = item.pos;
        let bob = (time * 2.4 + x).sin() * 0.06;
        match item.kind {
            Item::Objective if chapter.monster == Kind::Mother => {
                if gone {
                    out.push(cube([x, 0.2, z], [1.3, 0.4, 1.3], [0.04, 0.03, 0.03]));
                    continue;
                }
                let beat = 1.0 + (time * 3.4).sin().max(0.0) * 0.14;
                out.push(glow(
                    cube([x, 1.0, z], [1.1 * beat, 1.7 * beat, 1.1 * beat], MEAT),
                    0.5,
                ));
                out.push(glow(
                    cube([x, 1.1, z - 0.6 * beat], [0.45, 0.55, 0.08], PALE),
                    0.5,
                ));
                out.push(cube([x, 2.9, z], [0.12, 2.3, 0.12], MEAT));
                out.push(cube([x, 0.02, z], [2.2, 0.03, 2.2], BLOOD));
            }
            _ if gone && !chapter.outdoors => {}
            Item::Objective => {
                // On a little stand, lit so it can be found.
                out.push(cube([x, 0.35, z], [0.6, 0.7, 0.6], [0.16, 0.15, 0.14]));
                let (size, shine) = match chapter.monster {
                    Kind::Drowned => ([0.6, 0.6, 0.1], 1.4),
                    Kind::Nurse => ([0.55, 0.34, 0.14], 1.7),
                    Kind::Echo => ([0.5, 0.64, 0.04], 1.5),
                    // Lamps stand where they are and only burn once lit.
                    Kind::Moth => ([0.34, 0.5, 0.34], if gone { 2.6 } else { 0.25 }),
                    _ => ([0.22, 0.46, 0.22], 1.7),
                };
                let lift = if chapter.outdoors { 0.0 } else { bob };
                out.push(glow(cube([x, 1.0 + lift, z], size, chapter.token), shine));
            }
            Item::Battery => {
                out.push(glow(
                    cube([x, 0.2 + bob, z], [0.14, 0.3, 0.14], [0.35, 1.0, 0.5]),
                    1.4,
                ));
                out.push(cube([x, 0.38 + bob, z], [0.07, 0.06, 0.07], BONE));
            }
            Item::Bottle => {
                out.push(glow(
                    cube([x, 0.18, z], [0.14, 0.34, 0.14], [0.45, 0.75, 0.95]),
                    0.8,
                ));
                out.push(glow(
                    cube([x, 0.42, z], [0.06, 0.16, 0.06], [0.45, 0.75, 0.95]),
                    0.8,
                ));
            }
            Item::Note => {
                out.push(cube([x, 0.4, z], [0.7, 0.8, 0.5], [0.22, 0.16, 0.10]));
                out.push(glow(
                    cube([x, 0.83, z], [0.42, 0.03, 0.32], [0.95, 0.93, 0.85]),
                    1.3,
                ));
            }
        }
    }
    out
}

/// Fragments left where a bottle broke.
pub fn shards((x, z): (f32, f32)) -> Vec<Cube> {
    (0..10)
        .map(|i| {
            let (a, b) = (hash(i, 1, 80), hash(i, 2, 81));
            glow(
                cube(
                    [x + (a - 0.5) * 1.6, 0.04, z + (b - 0.5) * 1.6],
                    [0.1, 0.04, 0.06],
                    [0.45, 0.75, 0.95],
                ),
                1.0,
            )
        })
        .collect()
}

/// A green fire door set into the dead end north of the exit cell.
fn exit_door(level: &Level, open: bool, out: &mut Vec<Cube>) {
    let (x, z) = level.exit;
    let back = z - CELL * 0.5 + 0.06;
    out.push(cube([x, 1.45, back], [1.7, 2.9, 0.06], [0.12, 0.10, 0.06]));
    // Red and dark while sealed, green once it can be used.
    let (panel, lamp, shine) = if open {
        ([0.10, 0.55, 0.28], [0.4, 1.0, 0.55], 0.55)
    } else {
        ([0.20, 0.14, 0.10], [1.0, 0.08, 0.05], 0.1)
    };
    out.push(glow(
        cube([x, 1.38, back + 0.05], [1.4, 2.66, 0.05], panel),
        shine,
    ));
    out.push(cube(
        [x + 0.45, 1.25, back + 0.11],
        [0.2, 0.08, 0.06],
        [0.05, 0.05, 0.05],
    ));
    out.push(glow(
        cube([x, 3.2, back + 0.05], [1.0, 0.34, 0.06], lamp),
        1.6,
    ));
}

/// The lawn and apartment house seen while falling asleep.
pub fn house() -> Vec<Cube> {
    let mut out = vec![
        cube([0.0, -0.2, 0.0], [48.0, 0.4, 48.0], [0.28, 0.58, 0.26]),
        cube([0.0, 3.0, 0.0], [8.0, 6.0, 7.0], [0.82, 0.72, 0.58]),
        cube([0.0, 6.6, 0.0], [8.8, 1.4, 7.8], [0.58, 0.24, 0.20]),
    ];
    for x in [-2.0, 2.0] {
        out.push(glow(
            cube([x, 4.2, 3.56], [1.5, 1.3, 0.12], [1.0, 0.92, 0.62]),
            0.85,
        ));
        out.push(glow(
            cube([x, 1.8, 3.56], [1.5, 1.3, 0.12], [1.0, 0.88, 0.58]),
            0.55,
        ));
    }
    for p in [[-8.0, 14.0, -4.0], [7.0, 16.0, -2.0], [-2.0, 18.0, 6.0]] {
        out.push(glow(cube(p, [5.5, 1.2, 3.2], [0.95, 0.97, 1.0]), 0.35));
    }
    out
}

/// The bedroom with desk, PC and bed.
pub fn apartment(monitor_on: bool) -> Vec<Cube> {
    let wall = [0.76, 0.74, 0.68];
    let side = [0.72, 0.70, 0.64];
    let leg = [0.32, 0.22, 0.14];
    let (screen, emissive) = if monitor_on {
        ([0.20, 0.85, 0.35], 0.85)
    } else {
        ([0.04, 0.04, 0.05], 0.0)
    };
    vec![
        cube([0.0, -0.05, 0.0], [8.0, 0.1, 8.0], [0.45, 0.34, 0.24]),
        cube([0.0, 1.8, -3.5], [8.0, 3.6, 0.2], wall),
        cube([0.0, 1.8, 3.5], [8.0, 3.6, 0.2], wall),
        cube([-3.5, 1.8, 0.0], [0.2, 3.6, 8.0], side),
        cube([3.5, 1.8, 0.0], [0.2, 3.6, 8.0], side),
        cube([0.0, 0.75, -2.5], [2.2, 0.10, 1.0], [0.42, 0.28, 0.18]),
        cube([-0.95, 0.37, -2.5], [0.12, 0.74, 0.9], leg),
        cube([0.95, 0.37, -2.5], [0.12, 0.74, 0.9], leg),
        cube([0.0, 1.25, -2.72], [0.95, 0.62, 0.08], [0.14, 0.15, 0.17]),
        glow(
            cube([0.0, 1.25, -2.67], [0.84, 0.50, 0.03], screen),
            emissive,
        ),
        cube([-0.08, 0.82, -2.28], [0.56, 0.04, 0.22], [0.18, 0.19, 0.22]),
        cube([0.42, 0.82, -2.28], [0.11, 0.04, 0.16], [0.20, 0.22, 0.25]),
        cube([2.2, 0.35, 1.2], [1.8, 0.55, 2.6], [0.25, 0.36, 0.56]),
        cube([2.2, 0.68, 2.1], [1.5, 0.18, 0.55], [0.90, 0.90, 0.92]),
    ]
}

/// The flashlight lying on the carpet beside the player spawn.
pub fn flashlight(level: &Level) -> [Cube; 2] {
    let (x, z) = level.player_spawn;
    let mut body = glow(
        cube([x + 1.45, 0.09, z], [0.52, 0.14, 0.14], [0.45, 0.48, 0.55]),
        0.6,
    );
    let mut lens = glow(
        cube(
            [x + 1.69, 0.09, z - 0.09],
            [0.14, 0.2, 0.2],
            [0.95, 0.92, 0.70],
        ),
        2.4,
    );
    body.yaw = -0.35;
    lens.yaw = -0.35;
    [body, lens]
}
/// A black wood along a path running north, with a door standing at `door_z`.
/// Only the trees near `z` are built.
pub fn woods(time: f32, z: f32, door_z: f32, open: f32) -> Vec<Cube> {
    let bark = [0.46, 0.37, 0.30];
    let mut out = vec![cube(
        [0.0, -0.06, z - 14.0],
        [44.0, 0.12, 50.0],
        [0.22, 0.19, 0.13],
    )];
    let first = (-(z + 4.0) / 2.6).floor() as i32;
    for row in first..first + 14 {
        for col in -6..=6 {
            let (a, b, c) = (hash(col, row, 90), hash(col, row, 91), hash(col, row, 92));
            let x = col as f32 * 2.7 + (a - 0.5) * 1.8;
            let tz = -(row as f32) * 2.6 + (b - 0.5) * 1.8;
            // Keep the path and the door's clearing open.
            if x.abs() < 1.7 || (tz - door_z).abs() < 3.0 && x.abs() < 4.0 || c < 0.18 {
                if c < 0.5 {
                    let mut litter =
                        cube([x * 0.6, 0.02, tz], [0.7, 0.04, 0.12], [0.22, 0.16, 0.10]);
                    litter.yaw = a * 6.0;
                    out.push(litter);
                }
                continue;
            }
            let girth = 0.22 + c * 0.42;
            let mut trunk = cube([x, 4.0, tz], [girth, 8.0, girth], bark);
            trunk.yaw = a * 3.0;
            out.push(trunk);
            out.push(cube([x, 0.15, tz], [girth * 2.6, 0.3, girth * 0.6], bark));
            for k in 0..3 {
                let h = hash(col, row, 93 + k);
                let reach = 0.7 + h * 1.6;
                let side = if h > 0.5 { 1.0 } else { -1.0 };
                let y = 1.9 + k as f32 * 1.25 + h;
                let mut branch = cube([x + side * reach * 0.5, y, tz], [reach, 0.07, 0.07], bark);
                branch.yaw = (h - 0.5) * 1.2;
                out.push(branch);
                out.push(cube(
                    [x + side * reach, y + 0.25, tz],
                    [0.05, 0.55, 0.05],
                    bark,
                ));
            }
            // Something was hung here to be found.
            if c > 0.965 {
                let sway = (time * 0.9 + a * 6.0).sin() * 0.1;
                out.push(cube(
                    [x + 0.8, 3.0, tz],
                    [0.03, 1.4, 0.03],
                    [0.3, 0.26, 0.2],
                ));
                out.push(cube(
                    [x + 0.8 + sway, 2.05, tz],
                    [0.34, 0.6, 0.22],
                    [0.45, 0.44, 0.40],
                ));
                out.push(cube([x + 0.8 + sway, 2.45, tz], [0.2, 0.22, 0.2], PALE));
            }
        }
    }
    // A moon that keeps pace, so the trunks have something to stand against.
    out.push(glow(
        cube([9.0, 13.0, z - 34.0], [3.4, 3.4, 0.2], [0.80, 0.86, 0.95]),
        2.4,
    ));
    free_door(&mut out, door_z, open);
    out
}

/// The door in the trees: a frame, a swinging leaf and the light behind it.
fn free_door(out: &mut Vec<Cube>, z: f32, open: f32) {
    let frame = [0.42, 0.34, 0.24];
    for x in [-0.82, 0.82] {
        out.push(glow(cube([x, 1.4, z], [0.16, 2.8, 0.2], frame), 0.18));
    }
    out.push(glow(cube([0.0, 2.88, z], [1.8, 0.18, 0.2], frame), 0.18));
    // Hinged on the left, swinging away from the walker.
    let angle = open * 1.7;
    let (sin, cos) = angle.sin_cos();
    let mut leaf = glow(
        cube(
            [-0.73 + cos * 0.73, 1.38, z - sin * 0.73],
            [1.46, 2.76, 0.09],
            [0.30, 0.22, 0.14],
        ),
        0.12,
    );
    leaf.yaw = -angle;
    out.push(leaf);
    if open > 0.0 {
        out.push(glow(
            cube(
                [0.0, 1.38, z - 0.15],
                [1.46 * open, 2.76, 0.03],
                [0.50, 0.36, 0.12],
            ),
            0.25 + open * 0.5,
        ));
    }
    // A line of light under the closed door.
    out.push(glow(
        cube([0.0, 0.04, z + 0.12], [1.4, 0.05, 0.06], [1.0, 0.86, 0.35]),
        2.0,
    ));
}

/// Something tall and pale standing between the trunks. `lean` tips its head.
pub fn watcher(out: &mut Vec<Cube>, [x, z]: [f32; 2], lean: f32) {
    let skin = [0.78, 0.76, 0.72];
    for side in [-0.14, 0.14] {
        out.push(glow(
            cube([x + side, 0.85, z], [0.09, 1.7, 0.09], skin),
            0.25,
        ));
        out.push(glow(
            cube([x + side * 3.0, 1.75, z], [0.07, 1.9, 0.07], skin),
            0.25,
        ));
    }
    out.push(glow(cube([x, 2.2, z], [0.34, 1.0, 0.2], skin), 0.25));
    let head = [x + lean * 0.45, 3.0 - lean * 0.18, z];
    out.push(glow(cube(head, [0.34, 0.46, 0.3], skin), 0.4));
    for side in [-0.08, 0.08] {
        out.push(cube(
            [head[0] + side, head[1] + 0.06, z + 0.16],
            [0.08, 0.12, 0.02],
            [0.0, 0.0, 0.0],
        ));
    }
    out.push(cube(
        [head[0], head[1] - 0.13, z + 0.16],
        [0.18, 0.03 + lean * 0.1, 0.02],
        [0.0, 0.0, 0.0],
    ));
}
