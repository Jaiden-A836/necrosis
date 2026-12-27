//! Box geometry: the only primitive the renderer draws.

use crate::level::{Level, CELL, WALL_H};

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

pub const LEVEL_BG: [f32; 3] = [0.48, 0.45, 0.22];

/// Walls, trim, pillars, ceiling lights and the exit door. Lights flicker with `dread`.
pub fn level(level: &Level, time: f32, dread: f32) -> Vec<Cube> {
    let span = level.cols as f32 * CELL;
    let mut out = vec![
        cube([0.0, -0.06, 0.0], [span, 0.12, span], [0.68, 0.63, 0.28]),
        glow(
            cube(
                [0.0, WALL_H + 0.07, 0.0],
                [span, 0.14, span],
                [0.82, 0.79, 0.52],
            ),
            0.04,
        ),
    ];
    for r in 0..level.rows {
        for c in 0..level.cols {
            let (x, z) = level.cell_to_world((c, r));
            let ch = level.cell(c, r);
            if ch == b'#' {
                out.push(cube(
                    [x, WALL_H * 0.5, z],
                    [CELL, WALL_H, CELL],
                    [0.79, 0.74, 0.37],
                ));
                out.push(cube(
                    [x, 0.11, z],
                    [CELL + 0.03, 0.22, CELL + 0.03],
                    [0.36, 0.31, 0.14],
                ));
                continue;
            }
            if ch == b'L' {
                out.push(cube(
                    [x, WALL_H * 0.5, z],
                    [0.9, WALL_H, 0.9],
                    [0.66, 0.61, 0.28],
                ));
                out.push(cube([x, 0.11, z], [0.94, 0.22, 0.94], [0.34, 0.29, 0.12]));
            }
            if r % 2 == 1 && c % 2 == 1 {
                let mut flicker = 1.0;
                if dread > 0.2 {
                    let wave = (time * 37.0 + c as f32 * 1.7 + r as f32 * 2.3).sin();
                    if wave > 1.0 - dread * 0.85 {
                        flicker = 0.15;
                    }
                }
                let color = if flicker > 0.5 {
                    [0.95, 0.95, 0.72]
                } else {
                    [0.35, 0.34, 0.22]
                };
                out.push(glow(
                    cube([x, WALL_H - 0.04, z], [2.2, 0.08, 0.75], color),
                    (1.35 - dread * 0.45) * flicker,
                ));
            }
        }
    }
    exit_door(level, &mut out);
    out
}

/// A green fire door set into the dead end north of the exit cell.
fn exit_door(level: &Level, out: &mut Vec<Cube>) {
    let (x, z) = level.exit;
    let back = z - CELL * 0.5 + 0.06;
    out.push(cube([x, 1.45, back], [1.7, 2.9, 0.06], [0.12, 0.10, 0.06]));
    out.push(glow(
        cube(
            [x, 1.38, back + 0.05],
            [1.4, 2.66, 0.05],
            [0.10, 0.55, 0.28],
        ),
        0.55,
    ));
    out.push(cube(
        [x + 0.45, 1.25, back + 0.11],
        [0.2, 0.08, 0.06],
        [0.05, 0.05, 0.05],
    ));
    out.push(glow(
        cube([x, 3.2, back + 0.05], [1.0, 0.34, 0.06], [0.4, 1.0, 0.55]),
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
