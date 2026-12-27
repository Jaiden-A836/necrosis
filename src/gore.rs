//! Blood, pieces and stains. Every list has a fixed cap.

use crate::level::{Level, Point};
use crate::mesh::{ring, Mesh, Skin};
use crate::texture::Tex;
use glam::{Mat4, Vec3};
use std::collections::VecDeque;

const MAX_DROPS: usize = 500;
const MAX_PIECES: usize = 60;
const MAX_STAINS: usize = 180;

#[derive(Clone, Copy, Debug)]
struct Drop {
    at: Vec3,
    speed: Vec3,
    size: f32,
    life: f32,
    /// Sparks and embers glow and fade instead of staining.
    spark: bool,
    /// A tongue of fire, which swells and lifts as it burns out.
    flame: bool,
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    at: Vec3,
    speed: Vec3,
    turn: Vec3,
    spin: Vec3,
    half: f32,
    thick: f32,
    skin: Skin,
    rest: bool,
}

#[derive(Clone, Copy, Debug)]
struct Stain {
    at: Vec3,
    normal: Vec3,
    size: f32,
    angle: f32,
    tex: Tex,
    /// Seconds since it appeared; pools keep spreading for a while.
    age: f32,
}

#[derive(Default)]
pub struct Gore {
    drops: VecDeque<Drop>,
    pieces: VecDeque<Piece>,
    stains: VecDeque<Stain>,
    rng: fastrand::Rng,
    /// Fewer pieces and less blood.
    pub reduced: bool,
}

fn push<T>(list: &mut VecDeque<T>, cap: usize, item: T) {
    if list.len() >= cap {
        list.pop_front();
    }
    list.push_back(item);
}

impl Gore {
    pub fn clear(&mut self) {
        self.drops.clear();
        self.pieces.clear();
        self.stains.clear();
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        (self.drops.len(), self.pieces.len(), self.stains.len())
    }

    fn spread(&mut self, by: f32) -> Vec3 {
        Vec3::new(
            self.rng.f32() - 0.5,
            self.rng.f32() - 0.5,
            self.rng.f32() - 0.5,
        ) * 2.0
            * by
    }

    /// A burst of blood thrown along `dir`.
    pub fn spray(&mut self, at: Vec3, dir: Vec3, amount: usize) {
        let amount = if self.reduced { amount / 4 } else { amount };
        for _ in 0..amount {
            let speed = dir * (0.6 + self.rng.f32() * 2.6) + self.spread(1.4) + Vec3::Y * 0.8;
            let drop = Drop {
                at,
                speed,
                size: 0.008 + self.rng.f32() * 0.022,
                life: 2.5,
                spark: false,
                flame: false,
            };
            push(&mut self.drops, MAX_DROPS, drop);
        }
    }

    pub fn sparks(&mut self, at: Vec3, dir: Vec3, amount: usize) {
        for _ in 0..amount {
            let speed = dir * (1.0 + self.rng.f32() * 3.0) + self.spread(1.0);
            let drop = Drop {
                at,
                speed,
                size: 0.012,
                life: 0.25 + self.rng.f32() * 0.3,
                spark: true,
                flame: false,
            };
            push(&mut self.drops, MAX_DROPS, drop);
        }
    }

    pub fn flames(&mut self, at: Vec3, dir: Vec3, amount: usize) {
        for _ in 0..amount {
            let speed = dir * (2.0 + self.rng.f32() * 3.0) + self.spread(0.5);
            let drop = Drop {
                at: at + self.spread(0.05),
                speed,
                size: 0.012 + self.rng.f32() * 0.02,
                life: 0.20 + self.rng.f32() * 0.30,
                spark: true,
                flame: true,
            };
            push(&mut self.drops, MAX_DROPS, drop);
        }
    }

    /// A limb or a head, sent flying.
    pub fn sever(&mut self, at: Vec3, dir: Vec3, half: f32, thick: f32, skin: Skin) {
        if self.reduced {
            return;
        }
        let speed = dir * (1.5 + self.rng.f32() * 2.0) + self.spread(0.8) + Vec3::Y * 2.0;
        let spin = self.spread(9.0);
        push(
            &mut self.pieces,
            MAX_PIECES,
            Piece {
                at,
                speed,
                turn: Vec3::ZERO,
                spin,
                half,
                thick,
                skin,
                rest: false,
            },
        );
        self.spray(at, dir, 30);
    }

    /// Small wet chunks.
    pub fn chunks(&mut self, at: Vec3, dir: Vec3, amount: usize) {
        let raw = Skin::new(Tex::Muscle, [1.0; 3]).gloss(1.0).span(0.2);
        for _ in 0..amount {
            let size = 0.02 + self.rng.f32() * 0.04;
            let d = (dir + self.spread(1.0)).normalize_or(Vec3::Y);
            self.sever(at, d, size * 0.6, size, raw);
        }
    }

    pub fn stain(&mut self, at: Vec3, normal: Vec3, size: f32, tex: Tex) {
        let angle = self.rng.f32() * std::f32::consts::TAU;
        let size = if self.reduced { size * 0.5 } else { size };
        // Each sits a hair above the last, so they do not fight.
        let lift = 0.002 + self.rng.f32() * 0.004;
        push(
            &mut self.stains,
            MAX_STAINS,
            Stain {
                at: at + normal * lift,
                normal,
                size,
                angle,
                tex,
                age: 0.0,
            },
        );
    }

    /// A spreading pool under a body.
    pub fn pool(&mut self, at: Point, size: f32) {
        self.stain(Vec3::new(at.0, 0.0, at.1), Vec3::Y, size, Tex::Blood);
    }

    /// Splashes the wall behind a shot, if one is near.
    pub fn splash_wall(&mut self, level: &Level, from: Vec3, dir: Vec3) {
        let end = from + dir * 2.6;
        let Some(t) = level.first_wall((from.x, from.z), (end.x, end.z)) else {
            return;
        };
        let at = from + (end - from) * t;
        if !(0.05..3.0).contains(&at.y) {
            return;
        }
        // Face back along whichever axis the wall was crossed.
        let normal = if dir.x.abs() > dir.z.abs() {
            Vec3::new(-dir.x.signum(), 0.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, -dir.z.signum())
        };
        let size = 0.7 + self.rng.f32() * 0.6;
        self.stain(at, normal, size, Tex::Splatter);
    }

    pub fn update(&mut self, dt: f32, level: &Level) {
        let mut landed = Vec::new();
        self.drops.retain_mut(|d| {
            d.life -= dt;
            d.speed.y -= match (d.flame, d.spark) {
                (true, _) => -3.0,
                (false, true) => 4.0,
                (false, false) => 9.0,
            } * dt;
            let next = d.at + d.speed * dt;
            if d.spark {
                d.at = next;
                return d.life > 0.0;
            }
            if next.y <= 0.0 {
                landed.push(Vec3::new(next.x, 0.0, next.z));
                return false;
            }
            d.at = next;
            d.life > 0.0
        });
        for (i, at) in landed.into_iter().enumerate() {
            if i % 5 == 0 {
                let size = 0.12 + self.rng.f32() * 0.22;
                self.stain(at, Vec3::Y, size, Tex::Blood);
            }
        }
        let mut thuds = Vec::new();
        for p in &mut self.pieces {
            if p.rest {
                continue;
            }
            p.speed.y -= 9.0 * dt;
            let next = p.at + p.speed * dt;
            let solid = level.collide((next.x, next.z), p.thick.max(0.05));
            if (solid.0 - next.x).abs() + (solid.1 - next.z).abs() > 1e-4 {
                p.speed.x *= -0.3;
                p.speed.z *= -0.3;
            }
            p.at = Vec3::new(solid.0, next.y, solid.1);
            p.turn += p.spin * dt;
            if p.at.y <= p.thick {
                p.at.y = p.thick;
                if p.speed.y > -1.6 {
                    p.rest = true;
                    p.turn.x = 0.0;
                    thuds.push((p.at, p.half));
                } else {
                    p.speed = Vec3::new(p.speed.x * 0.5, -p.speed.y * 0.3, p.speed.z * 0.5);
                    p.spin *= 0.5;
                }
            }
        }
        for (at, half) in thuds {
            self.stain(Vec3::new(at.x, 0.0, at.z), Vec3::Y, 0.25 + half, Tex::Blood);
        }
        for s in &mut self.stains {
            s.age += dt;
        }
    }

    /// Adds solid bits to `solid` and marks to `marks`.
    pub fn draw(&self, solid: &mut Mesh, marks: &mut Mesh) {
        let blood = Skin::new(Tex::Plain, [0.32, 0.005, 0.005]).gloss(1.0);
        let spark = Skin::new(Tex::Plain, [1.0, 0.65, 0.2]).glow(3.0);
        for d in &self.drops {
            if d.flame {
                // White at the root, then orange, then a dull red.
                let colour = if d.life > 0.34 {
                    [1.0, 0.85, 0.45]
                } else if d.life > 0.16 {
                    [1.0, 0.42, 0.06]
                } else {
                    [0.6, 0.09, 0.02]
                };
                let skin = Skin::new(Tex::Plain, colour).glow(2.2);
                let r = d.size * (1.0 + (0.5 - d.life).max(0.0) * 5.0);
                let (a, up) = (d.at, Vec3::Y * r);
                solid.loft(
                    &[
                        ring(a.x, a.y - up.y, a.z, r * 0.1, r * 0.1),
                        ring(a.x, a.y, a.z, r, r),
                        ring(a.x, a.y + up.y * 1.8, a.z, r * 0.05, r * 0.05),
                    ],
                    5,
                    skin,
                );
                continue;
            }
            let skin = if d.spark { spark } else { blood };
            // Stretched along the way it flies.
            let tail = d.at - d.speed * 0.025;
            let r = d.size;
            solid.loft(
                &[
                    ring(tail.x, tail.y, tail.z, r * 0.2, r * 0.2),
                    ring(d.at.x, d.at.y, d.at.z, r, r),
                ],
                4,
                skin,
            );
        }
        for p in &self.pieces {
            let turn = Mat4::from_translation(p.at)
                * Mat4::from_rotation_y(p.turn.y)
                * Mat4::from_rotation_x(p.turn.x)
                * Mat4::from_rotation_z(p.turn.z);
            let mut m = Mesh::new();
            let t = p.thick;
            m.loft(
                &[
                    ring(-p.half, 0.0, 0.0, t * 0.5, t * 0.5),
                    ring(-p.half * 0.4, 0.0, 0.0, t, t),
                    ring(p.half * 0.4, 0.0, 0.0, t * 0.85, t * 0.85),
                    ring(p.half, 0.0, 0.0, t * 0.4, t * 0.4),
                ],
                6,
                p.skin,
            );
            solid.add(&m, turn);
        }
        for s in &self.stains {
            let grow = if s.tex == Tex::Blood && s.size > 0.6 {
                (0.35 + s.age * 0.12).min(1.0)
            } else {
                1.0
            };
            let size = s.size * grow;
            let side = if s.normal.y.abs() > 0.9 {
                Vec3::X
            } else {
                Vec3::Y.cross(s.normal).normalize_or(Vec3::X)
            };
            let up = s.normal.cross(side);
            let (sin, cos) = if s.normal.y.abs() > 0.9 {
                s.angle.sin_cos()
            } else {
                (0.0, 1.0)
            };
            let (u, v) = (
                (side * cos + up * sin) * size,
                (up * cos - side * sin) * size,
            );
            marks.decal(
                s.at - (u + v) * 0.5,
                u,
                v,
                Skin::new(s.tex, [1.0; 3]).gloss(0.85),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_capped_and_pieces_settle() {
        let level = Level::new(&["#####", "#P..#", "#...#", "#####"]);
        let mut g = Gore::default();
        for _ in 0..100 {
            g.chunks(Vec3::new(0.0, 1.0, 0.0), Vec3::X, 5);
        }
        assert_eq!(g.counts().1, MAX_PIECES);
        for _ in 0..600 {
            g.update(1.0 / 60.0, &level);
        }
        let (drops, pieces, stains) = g.counts();
        assert!(drops == 0 && pieces == MAX_PIECES && stains <= MAX_STAINS);
        let (mut solid, mut marks) = (Mesh::new(), Mesh::new());
        g.draw(&mut solid, &mut marks);
        assert!(solid.triangles() > 0 && marks.triangles() == stains * 2);
    }
}
