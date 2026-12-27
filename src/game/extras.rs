//! Windows that can be boarded, locked safes and the ways Rick can die.

use glam::{Mat4, Vec3};

use super::{Game, Out};
use crate::audio::Sfx;
use crate::enemy::{Enemy, Kind, Mode, Rest};
use crate::level::{ahead, dist, heading, Level, Point, CELL};
use crate::mesh::{Mesh, Skin};
use crate::texture::Tex;

/// Seconds something beats on a window before it gives.
const KNOCK_SECS: f32 = 9.0;
/// How close the player comes before something outside notices.
const NOTICE: f32 = 6.0;
const REACH: f32 = 1.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Whole,
    Boarded,
    Broken,
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// Middle of the floor cell in front of it.
    pub at: Point,
    /// From that middle toward the wall it is set in.
    pub out: (f32, f32),
    pub pane: Pane,
    /// Seconds left before it breaks, once something is there.
    pub knock: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Strongbox {
    pub at: Point,
    pub out: (f32, f32),
    pub open: bool,
}

/// How a death looks, by what did it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Bitten,
    Torn,
    Dragged,
    Thrown,
    Cut,
    Buried,
}

impl Fate {
    pub fn of(killer: Option<Kind>) -> Fate {
        match killer {
            None => Fate::Buried,
            Some(Kind::Hound | Kind::SplitHound | Kind::Rats | Kind::Crows) => Fate::Torn,
            Some(Kind::Drowned | Kind::Eel | Kind::Weaver) => Fate::Dragged,
            Some(Kind::Orderly | Kind::Warden | Kind::Lurcher | Kind::Choir | Kind::Mother) => {
                Fate::Thrown
            }
            Some(Kind::Nurse | Kind::Surgeon) => Fate::Cut,
            Some(_) => Fate::Bitten,
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            Fate::Bitten => "Teeth find your neck. You hear yourself stop.",
            Fate::Torn => "There are too many mouths to count.",
            Fate::Dragged => "It takes you somewhere the light does not reach.",
            Fate::Thrown => "The wall comes up to meet you, and then again.",
            Fate::Cut => "Very neat work. You feel every line of it.",
            Fate::Buried => "The ceiling comes down with the rest of the Root.",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Dying {
    pub fate: Fate,
    pub killer: Option<usize>,
    pub age: f32,
    bled: f32,
}

/// The direction from a floor cell to the wall beside it.
fn wall_side(level: &Level, cell: (i32, i32)) -> (f32, f32) {
    [(0, -1), (0, 1), (-1, 0), (1, 0)]
        .into_iter()
        .find(|&(c, r)| !level.open((cell.0 + c, cell.1 + r)))
        .map_or((0.0, -1.0), |(c, r)| (c as f32, r as f32))
}

fn turn(out: (f32, f32)) -> f32 {
    // Local -Z faces the wall.
    (-out.0).atan2(-out.1)
}

impl Game {
    pub(super) fn place_fittings(&mut self) {
        for m in &self.level.markers {
            let out = wall_side(&self.level, m.cell);
            match m.sign {
                b'W' => self.windows.push(Window {
                    at: m.at,
                    out,
                    pane: Pane::Whole,
                    knock: None,
                }),
                b'S' => {
                    self.strongbox = Some(Strongbox {
                        at: m.at,
                        out,
                        open: false,
                    })
                }
                _ => {}
            }
        }
    }

    pub(super) fn windows_step(&mut self, dt: f32) {
        let p = self.player.pos;
        for i in 0..self.windows.len() {
            let w = self.windows[i];
            if w.pane != Pane::Whole {
                continue;
            }
            match w.knock {
                None if dist(w.at, p) < NOTICE => {
                    self.windows[i].knock = Some(KNOCK_SECS);
                    self.out.push(Out::Sfx(Sfx::Impact, 0.7));
                    self.say("Something is at the window. I could board it.");
                }
                Some(left) if left > dt => {
                    self.windows[i].knock = Some(left - dt);
                    if (left * 0.8) as u32 != ((left - dt) * 0.8) as u32 {
                        self.out.push(Out::Sfx(Sfx::Impact, 0.5));
                    }
                }
                Some(_) => {
                    self.windows[i].pane = Pane::Broken;
                    self.windows[i].knock = None;
                    let at = (w.at.0 + w.out.0 * CELL * 0.2, w.at.1 + w.out.1 * CELL * 0.2);
                    let mut e = Enemy::new(Kind::Patient, at, Rest::Stand, 40 + i as u32);
                    e.yaw = heading(at, p);
                    e.wake();
                    self.enemies.push(e);
                    self.gore.chunks(
                        Vec3::new(at.0, 1.4, at.1),
                        Vec3::new(-w.out.0, 0.2, -w.out.1),
                        8,
                    );
                    self.out.push(Out::Sfx(Sfx::Crash, 1.0));
                }
                None => {}
            }
        }
    }

    pub fn window_near(&self) -> Option<usize> {
        (0..self.windows.len()).find(|&i| {
            let w = self.windows[i];
            w.pane == Pane::Whole && dist(w.at, self.player.pos) < REACH
        })
    }

    pub fn board(&mut self, i: usize) {
        self.windows[i].pane = Pane::Boarded;
        self.windows[i].knock = None;
        self.swing = 0.35;
        self.out.push(Out::Sfx(Sfx::Door, 0.9));
        self.say("Boarded. That will hold.");
    }

    pub fn strongbox_near(&self) -> bool {
        self.strongbox
            .is_some_and(|s| !s.open && dist(s.at, self.player.pos) < REACH)
    }

    /// Tries a code on the safe in this chapter.
    pub fn try_safe(&mut self, code: [u8; 3]) -> bool {
        let Some(safe) = self.info().safe else {
            return false;
        };
        if safe.code != code {
            self.out.push(Out::Sfx(Sfx::Empty, 0.8));
            return false;
        }
        if let Some(s) = &mut self.strongbox {
            s.open = true;
        }
        let mut boxed = false;
        for &(item, count) in safe.loot {
            let left = self.inventory.add(item, count);
            if left > 0 {
                self.inventory.store(item, left);
                boxed = true;
            }
        }
        self.out.push(Out::Sfx(Sfx::Pickup, 1.0));
        self.say(if boxed {
            "It opens. What I can't carry goes to the item box."
        } else {
            "It opens. Somebody was saving this."
        });
        true
    }

    pub(super) fn begin_death(&mut self) {
        let p = self.player.pos;
        let killer = if self.escape.is_some_and(|t| t <= 0.0) {
            None
        } else {
            (0..self.enemies.len())
                .filter(|&i| self.enemies[i].threat())
                .min_by(|&a, &b| {
                    dist(self.enemies[a].pos, p).total_cmp(&dist(self.enemies[b].pos, p))
                })
        };
        let fate = Fate::of(killer.map(|i| self.enemies[i].kind));
        self.dying = Some(Dying {
            fate,
            killer,
            age: 0.0,
            bled: 0.0,
        });
    }

    /// Carries the death on while the player watches.
    pub fn death_step(&mut self, dt: f32) {
        self.time += dt;
        self.gore.update(dt, &self.level);
        let Some(mut d) = self.dying else { return };
        d.age += dt;
        let (p, yaw) = (self.player.pos, self.player.yaw);
        if let Some(e) = d.killer.and_then(|i| self.enemies.get_mut(i)) {
            let near = if d.fate == Fate::Thrown { 1.3 } else { 0.95 };
            let to = self.level.collide(ahead(p, yaw, near), 0.2);
            let ease = (dt * 6.0).min(1.0);
            e.pos = (
                e.pos.0 + (to.0 - e.pos.0) * ease,
                e.pos.1 + (to.1 - e.pos.1) * ease,
            );
            e.yaw = heading(e.pos, p);
            e.mode = Mode::Attack;
        }
        d.bled -= dt;
        if d.bled <= 0.0 && d.age < 3.0 && d.fate != Fate::Buried {
            d.bled = if d.fate == Fate::Torn { 0.18 } else { 0.45 };
            let at = ahead(p, yaw, 0.5);
            self.gore.spray(Vec3::new(at.0, 0.6, at.1), Vec3::Y, 30);
            self.gore.pool(p, 0.6 + d.age * 0.4);
            self.out.push(Out::Sfx(Sfx::Tear, 0.6));
        }
        self.dying = Some(d);
    }

    /// Where the dying eye is, and which way it looks.
    pub(super) fn death_view(&self, forward: Vec3) -> Option<(Vec3, Vec3)> {
        let d = self.dying?;
        let t = (d.age / 0.9).min(1.0);
        let flat = Vec3::new(forward.x, 0.0, forward.z).normalize_or(Vec3::NEG_Z);
        let mut eye = Vec3::new(self.player.pos.0, 1.6, self.player.pos.1);
        let mut look = flat;
        match d.fate {
            Fate::Bitten | Fate::Cut => {
                // Sagging, face to face with it.
                eye.y -= t * 0.25;
                look.y = 0.22 * t;
                eye.x += (d.age * 27.0).sin() * 0.03 * (1.0 - d.age / 2.5).max(0.0);
            }
            Fate::Torn => {
                eye.y -= t * 1.35;
                look.y = 0.4 * t;
                eye.x += (d.age * 31.0).sin() * 0.05;
            }
            Fate::Dragged => {
                eye.y -= t * 1.4;
                eye -= flat * (d.age * 0.5).min(1.6);
                look.y = 0.15;
            }
            Fate::Thrown => {
                // Up first, then down hard.
                let lift = (d.age / 0.7).min(1.0);
                let fall = ((d.age - 0.9) / 0.35).clamp(0.0, 1.0);
                eye.y += lift * 0.6 - fall * 1.95;
                eye -= flat * fall * 1.2;
                look.y = -0.35 * lift + 0.7 * fall;
            }
            Fate::Buried => {
                eye.y -= t * 1.2;
                look.y = 0.9 * t;
                eye.z += (d.age * 40.0).sin() * 0.04 * (1.0 - d.age / 3.0).max(0.0);
            }
        }
        Some((eye, look))
    }

    pub(super) fn draw_fittings(&self, out: &mut Mesh) {
        let v = Vec3::new;
        let wood = Skin::new(Tex::Wood, [0.45, 0.32, 0.22]).gloss(0.2);
        let dark = Skin::new(Tex::Plain, [0.02, 0.03, 0.05]).gloss(0.35);
        for w in &self.windows {
            let at =
                Mat4::from_translation(v(w.at.0, 0.0, w.at.1)) * Mat4::from_rotation_y(turn(w.out));
            let z = -CELL / 2.0 + 0.05;
            let mut m = Mesh::new();
            m.block(
                v(1.4, 1.1, 0.03),
                Mat4::from_translation(v(0.0, 1.6, z)),
                dark,
            );
            for y in [1.02, 2.18] {
                m.block(
                    v(1.55, 0.08, 0.1),
                    Mat4::from_translation(v(0.0, y, z + 0.03)),
                    wood,
                );
            }
            for x in [-0.73, 0.0, 0.73] {
                m.block(
                    v(0.07, 1.16, 0.09),
                    Mat4::from_translation(v(x, 1.6, z + 0.03)),
                    wood,
                );
            }
            match w.pane {
                Pane::Boarded => {
                    for (k, lean) in [(0, 0.12), (1, -0.09), (2, 0.05)] {
                        let place =
                            Mat4::from_translation(v(0.0, 1.25 + k as f32 * 0.35, z + 0.12))
                                * Mat4::from_rotation_z(lean);
                        m.block(v(1.75, 0.2, 0.05), place, wood.shade(0.8));
                    }
                }
                Pane::Broken => {
                    let glass = Skin::new(Tex::Plain, [0.5, 0.6, 0.65])
                        .gloss(1.0)
                        .glow(0.08);
                    for (x, y, lean) in [(-0.55, 1.15, 0.7), (0.5, 2.0, -0.5), (0.3, 1.12, -0.9)] {
                        let place =
                            Mat4::from_translation(v(x, y, z + 0.06)) * Mat4::from_rotation_z(lean);
                        m.block(v(0.06, 0.34, 0.012), place, glass);
                    }
                }
                Pane::Whole => {
                    // A shape moves behind the glass.
                    if w.knock.is_some() {
                        let sway = (self.time * 3.0).sin() * 0.2;
                        let shade = Skin::new(Tex::Flesh, [0.35, 0.3, 0.28]);
                        m.block(
                            v(0.3, 0.36, 0.02),
                            Mat4::from_translation(v(sway, 1.75, z + 0.025)),
                            shade,
                        );
                        m.block(
                            v(0.14, 0.2, 0.02),
                            Mat4::from_translation(v(sway + 0.28, 1.5, z + 0.03)),
                            shade,
                        );
                    }
                }
            }
            // Spare planks lean under it until they are used.
            if w.pane == Pane::Whole {
                let lean =
                    Mat4::from_translation(v(0.95, 0.55, z + 0.18)) * Mat4::from_rotation_z(0.18);
                m.block(v(0.18, 1.1, 0.05), lean, wood.shade(0.8));
            }
            out.add(&m, at);
        }
        if let Some(s) = self.strongbox {
            let at =
                Mat4::from_translation(v(s.at.0, 0.0, s.at.1)) * Mat4::from_rotation_y(turn(s.out));
            let z = -CELL / 2.0 + 0.35;
            let steel = Skin::new(Tex::Metal, [0.35, 0.38, 0.36]).gloss(0.7);
            let brass = Skin::new(Tex::Metal, [0.9, 0.75, 0.35])
                .gloss(0.9)
                .glow(if s.open { 0.0 } else { 0.12 });
            let mut m = Mesh::new();
            m.block(
                v(0.8, 0.9, 0.6),
                Mat4::from_translation(v(0.0, 0.45, z)),
                steel,
            );
            if s.open {
                let door =
                    Mat4::from_translation(v(-0.4, 0.45, z + 0.62)) * Mat4::from_rotation_y(1.5);
                m.block(v(0.66, 0.76, 0.06), door, steel.shade(0.8));
                m.block(
                    v(0.6, 0.7, 0.02),
                    Mat4::from_translation(v(0.0, 0.45, z + 0.31)),
                    dark,
                );
            } else {
                m.block(
                    v(0.16, 0.16, 0.06),
                    Mat4::from_translation(v(0.0, 0.55, z + 0.32)),
                    brass,
                );
                m.block(
                    v(0.04, 0.22, 0.05),
                    Mat4::from_translation(v(0.22, 0.55, z + 0.32)),
                    brass,
                );
            }
            out.add(&m, at);
        }
    }
}
