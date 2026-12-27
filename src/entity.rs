//! The stalker: perception, state machine, movement and its articulated body.

use crate::level::{Level, Point};
use crate::scene::Cube;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Lurk,
    Patrol,
    Investigate,
    Stalk,
    Hunt,
    Attack,
}

impl State {
    pub fn aggressive(self) -> bool {
        matches!(self, State::Hunt | State::Attack)
    }
}

/// What the entity can sense about the player this frame.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub pos: Point,
    pub yaw: f32,
    pub noise: f32,
    pub crouching: bool,
}

pub struct Entity {
    pub pos: Point,
    pub yaw: f32,
    target_yaw: f32,
    pub state: State,
    state_timer: f32,
    pub alertness: f32,
    suspicion: Option<Point>,
    last_seen: Option<Point>,
    path: Vec<Point>,
    repath: f32,
    anim_phase: f32,
    twitch: f32,
    head_tilt: f32,
    head_yaw: f32,
    jaw: f32,
    crouch: f32,
    lunge: f32,
    pub dread: f32,
    pub visible: bool,
    pub watched: bool,
    attack_cooldown: f32,
    pub caught: bool,
    /// Set for the one frame in which it starts chasing or lunging.
    pub sting: bool,
    freeze: f32,
    pub rng: fastrand::Rng,
}

fn dist(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Entity {
    pub fn new(spawn: Point, seed: u64) -> Self {
        Entity {
            pos: spawn,
            yaw: 0.0,
            target_yaw: 0.0,
            state: State::Patrol,
            state_timer: 0.0,
            alertness: 0.0,
            suspicion: None,
            last_seen: None,
            path: Vec::new(),
            repath: 0.0,
            anim_phase: 0.0,
            twitch: 0.0,
            head_tilt: 0.0,
            head_yaw: 0.0,
            jaw: 0.0,
            crouch: 0.0,
            lunge: 0.0,
            dread: 0.0,
            visible: false,
            watched: false,
            attack_cooldown: 0.0,
            caught: false,
            sting: false,
            freeze: 0.0,
            rng: fastrand::Rng::with_seed(seed),
        }
    }

    pub fn reset(&mut self, spawn: Point) {
        let rng = self.rng.fork();
        *self = Entity::new(spawn, 0);
        self.rng = rng;
    }

    fn enter(&mut self, state: State) {
        if self.state != state {
            self.state = state;
            self.state_timer = 0.0;
            self.path.clear();
            self.repath = 0.0;
        }
    }

    /// Updates senses, alertness and dread. Returns (distance, sees player).
    fn perceive(&mut self, dt: f32, t: &Target, level: &Level) -> (f32, bool) {
        let d = dist(self.pos, t.pos);
        let dir = (
            (t.pos.0 - self.pos.0) / d.max(1e-5),
            (t.pos.1 - self.pos.1) / d.max(1e-5),
        );
        let facing = self.yaw.sin() * dir.0 - self.yaw.cos() * dir.1;
        let gaze = -(t.yaw.sin() * dir.0 - t.yaw.cos() * dir.1);
        let los = d < 24.0 && level.line_of_sight(self.pos, t.pos);
        self.visible = los && gaze > 0.35;
        self.watched = los && gaze > 0.82;

        let sees = los && (facing > 0.15 || d < 4.5);
        let range = (4.0 + t.noise * 18.0) * if t.crouching { 0.65 } else { 1.0 };
        let hears = d <= range && t.noise > 0.12;

        if sees {
            let gain = if t.crouching { 0.95 } else { 1.65 } * (1.35 - (d / 24.0).min(1.0));
            self.alertness = (self.alertness + gain * dt).min(1.0);
            self.last_seen = Some(t.pos);
            self.suspicion = Some(t.pos);
        } else if hears {
            let gain = 0.75 * t.noise * (1.2 - (d / range.max(1.0)).min(1.0));
            self.alertness = (self.alertness + gain * dt).min(1.0);
            self.suspicion = Some(t.pos);
        } else {
            let decay = if self.state == State::Hunt {
                0.06
            } else {
                0.11
            };
            self.alertness = (self.alertness - decay * dt).max(0.0);
        }

        let target = ((1.0 - d / 18.0).max(0.0) * 0.85
            + if los { 0.35 } else { 0.0 }
            + if self.state.aggressive() { 0.35 } else { 0.0 })
        .min(1.0);
        self.dread += (target - self.dread) * (dt * 4.5).min(1.0);
        (d, sees)
    }

    fn transition(&mut self, dt: f32, d: f32, sees: bool) {
        if self.state == State::Attack {
            self.lunge += dt * 3.2;
            if self.lunge >= 1.0 {
                self.caught = d < 2.35;
                self.enter(State::Hunt);
                self.lunge = 0.0;
                self.attack_cooldown = 1.1;
            }
        } else if d < 2.25 && sees && self.attack_cooldown <= 0.0 {
            self.enter(State::Attack);
            self.lunge = 0.0;
            self.sting = true;
        } else if self.alertness >= 0.72 || (sees && d < 9.5) {
            if self.state != State::Hunt {
                self.sting = true;
                self.enter(State::Hunt);
            }
        } else if self.state == State::Hunt {
            if self.alertness < 0.28 && !sees {
                self.enter(State::Investigate);
            }
        } else if self.state == State::Stalk {
            if self.watched && d < 13.0 && d < 6.5 && self.state_timer > 1.2 {
                self.alertness = 0.95;
                self.sting = true;
                self.enter(State::Hunt);
            } else if self.alertness > 0.65 {
                self.sting = true;
                self.enter(State::Hunt);
            } else if self.state_timer > 16.0 {
                self.enter(State::Patrol);
            }
        } else if self.suspicion.is_some() && self.alertness >= 0.25 {
            self.enter(State::Investigate);
        } else if self.state == State::Investigate && self.state_timer > 7.0 {
            self.suspicion = None;
            self.enter(State::Patrol);
        } else if self.state == State::Patrol && self.state_timer > 14.0 {
            if self.rng.f32() < 0.45 && d < 24.0 {
                self.enter(State::Stalk);
            } else {
                self.enter(State::Lurk);
            }
        } else if self.state == State::Lurk && self.state_timer > 6.5 {
            self.enter(State::Patrol);
        }
    }

    pub fn update(&mut self, dt: f32, time: f32, t: &Target, level: &Level) {
        self.state_timer += dt;
        self.repath = (self.repath - dt).max(0.0);
        self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        self.sting = false;
        let (d, sees) = self.perceive(dt, t, level);
        self.transition(dt, d, sees);

        let mut speed = 0.0;
        let mut goal = None;
        let need_path = self.repath <= 0.0 || self.path.is_empty();
        match self.state {
            State::Lurk => {
                self.target_yaw = (t.pos.0 - self.pos.0).atan2(-(t.pos.1 - self.pos.1));
            }
            State::Patrol => {
                speed = 2.15;
                if need_path {
                    let p = level.random_point(&mut self.rng, self.pos);
                    self.path = level.find_path(self.pos, p);
                    self.repath = 6.0;
                }
            }
            State::Investigate => {
                speed = 3.1;
                if need_path {
                    self.path = level.find_path(self.pos, self.suspicion.unwrap_or(t.pos));
                    self.repath = 1.2;
                }
            }
            State::Stalk => {
                if self.freeze > 0.0 {
                    self.freeze -= dt;
                    // An uncanny freeze, then it slips away if it was too far to strike.
                    if self.freeze <= 0.0 && d >= 6.5 {
                        self.enter(State::Patrol);
                        let p = level.random_point(&mut self.rng, t.pos);
                        self.path = level.find_path(self.pos, p);
                        self.repath = 6.0;
                        speed = 4.2;
                    }
                } else if self.watched {
                    if d < 13.0 {
                        self.freeze = 0.85;
                    }
                } else {
                    speed = if self.visible { 1.5 } else { 4.2 };
                    if need_path {
                        let behind = (t.pos.0 - t.yaw.sin() * 3.5, t.pos.1 + t.yaw.cos() * 3.5);
                        self.path = level.find_path(self.pos, behind);
                        self.repath = 0.9;
                    }
                }
            }
            State::Hunt => {
                speed = 4.65;
                if sees {
                    goal = Some(t.pos);
                    self.path.clear();
                } else if need_path {
                    self.path = level.find_path(self.pos, self.last_seen.unwrap_or(t.pos));
                    self.repath = 0.55;
                }
            }
            State::Attack => {
                speed = 7.2;
                goal = Some(t.pos);
            }
        }

        if goal.is_none() {
            if let Some(&next) = self.path.first() {
                if dist(next, self.pos) < 0.85 {
                    self.path.remove(0);
                }
                goal = self.path.first().copied();
            }
        }

        let mut moved = 0.0;
        if let Some(g) = goal {
            let step = dist(g, self.pos);
            if speed > 0.0 && step > 1e-4 {
                let (nx, nz) = ((g.0 - self.pos.0) / step, (g.1 - self.pos.1) / step);
                self.target_yaw = nx.atan2(-nz);
                let adv = (speed * dt).min(step);
                let new = level.collide((self.pos.0 + nx * adv, self.pos.1 + nz * adv), 0.42);
                moved = dist(new, self.pos) / dt.max(1e-5);
                self.pos = new;
            }
        }

        let turn = if self.state.aggressive() { 11.0 } else { 4.5 };
        let diff = (self.target_yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += diff * (dt * turn).min(1.0);
        self.animate(dt, time, moved);
    }

    fn animate(&mut self, dt: f32, _time: f32, speed: f32) {
        self.anim_phase += dt * (1.6 + speed * 2.4);
        self.twitch -= dt;
        if self.twitch <= 0.0 {
            let r = &mut self.rng;
            let mut span = |a: f32, b: f32| a + r.f32() * (b - a);
            if self.state.aggressive() {
                self.twitch = span(0.06, 0.22);
                self.head_tilt = span(-0.68, 0.68);
                self.head_yaw = span(-0.45, 0.45);
            } else if self.state == State::Lurk {
                self.twitch = span(0.25, 1.4);
                self.head_yaw = span(-0.35, 0.35);
                self.head_tilt = [-0.55, 0.55, 0.12][self.rng.usize(..3)];
            } else {
                self.twitch = span(0.4, 1.8);
                self.head_tilt = span(-0.28, 0.28);
                self.head_yaw = span(-0.2, 0.2);
            }
        }
        let crouch = match self.state {
            State::Hunt => 0.35,
            State::Stalk => 0.22,
            _ => 0.0,
        };
        self.crouch += (crouch - self.crouch) * (dt * 6.0).min(1.0);
        let jaw = match self.state {
            State::Attack => 1.0,
            State::Hunt => 0.65,
            _ => 0.08,
        };
        self.jaw += (jaw - self.jaw) * (dt * 8.0).min(1.0);
    }

    /// Whether it is walking (drives leg animation and footstep audio).
    pub fn moving(&self) -> bool {
        self.state != State::Lurk && !(self.state == State::Stalk && self.watched)
    }

    /// Appends the thin, towering skeletal figure (local -Z is forward).
    pub fn parts(&self, time: f32, out: &mut Vec<Cube>) {
        let (c, s) = (self.yaw.cos(), self.yaw.sin());
        let mut add = |p: [f32; 3], size: [f32; 3], yaw: f32, color: [f32; 3], emissive: f32| {
            out.push(Cube {
                pos: [
                    self.pos.0 + p[0] * c - p[2] * s,
                    p[1],
                    self.pos.1 + p[0] * s + p[2] * c,
                ],
                size,
                yaw: self.yaw + yaw,
                color,
                emissive,
            });
        };
        let body = [0.03, 0.025, 0.025];
        let joint = [0.07, 0.05, 0.04];
        let attacking = self.state == State::Attack;
        let hunting = self.state == State::Hunt;
        let eye = if self.state.aggressive() {
            [1.0, 0.22, 0.15]
        } else {
            [1.0, 0.92, 0.72]
        };
        let eye_em = if self.state.aggressive() { 2.4 } else { 1.4 };
        let moving = self.moving();
        let swing = if moving {
            self.anim_phase.sin()
        } else {
            (time * 1.8).sin() * 0.06
        };
        let bob = if moving {
            self.anim_phase.cos().abs() * 0.11
        } else {
            (time * 2.2).sin() * 0.02
        };
        let hunch = -0.25 * self.crouch - 0.45 * self.lunge;
        let hs = 1.0 - 0.16 * self.crouch;
        let pelvis = (1.38 - bob) * hs;

        for side in [-1.0f32, 1.0] {
            let leg = swing * 0.42 * side;
            let knee = leg * 0.55 - 0.08;
            let foot = -leg * 0.45;
            let hip = side * 0.22;
            add(
                [hip, pelvis * 0.72, knee * 0.5],
                [0.09, pelvis * 0.54, 0.09],
                leg * 0.3,
                body,
                0.0,
            );
            add(
                [hip * 1.05, pelvis * 0.46, knee],
                [0.12, 0.12, 0.12],
                0.0,
                joint,
                0.0,
            );
            add(
                [hip * 1.08, pelvis * 0.23, (knee + foot) * 0.5],
                [0.075, pelvis * 0.48, 0.075],
                -leg * 0.2,
                body,
                0.0,
            );
            add(
                [hip * 1.08, 0.04, foot - 0.1],
                [0.09, 0.06, 0.32],
                side * 0.12,
                body,
                0.0,
            );
        }

        add([0.0, pelvis, 0.0], [0.36, 0.12, 0.18], 0.0, joint, 0.0);
        let base = pelvis + 0.08;
        let torso = 0.92 * hs;
        add(
            [0.02 * (time * 9.0).sin(), base + torso * 0.28, hunch * 0.35],
            [0.11, torso * 0.55, 0.11],
            0.05,
            body,
            0.0,
        );
        add(
            [
                -0.02 * (time * 11.0).sin(),
                base + torso * 0.72,
                hunch * 0.75,
            ],
            [0.13, torso * 0.52, 0.13],
            -0.05,
            body,
            0.0,
        );
        for i in 0..4 {
            let f = (i + 1) as f32 / 4.5;
            let twist = if i % 2 == 0 { 0.08 } else { -0.08 };
            add(
                [0.0, base + torso * f, hunch * f],
                [0.28 + 0.16 * f, 0.055, 0.16],
                twist,
                body,
                0.0,
            );
        }
        let shoulder = base + torso;
        add(
            [0.0, shoulder, hunch],
            [0.72, 0.09, 0.12],
            self.head_tilt * 0.18,
            joint,
            0.0,
        );

        let neck_x = self.head_tilt.sin() * 0.12;
        let neck_y = shoulder + 0.18;
        let neck_z = hunch - 0.08;
        add(
            [neck_x, neck_y, neck_z],
            [0.08, 0.34, 0.08],
            self.head_yaw,
            body,
            0.0,
        );
        let head = [neck_x * 1.4, neck_y + 0.22, neck_z - 0.06];
        let head_yaw = self.head_yaw + (time * 17.0).sin() * if hunting { 0.06 } else { 0.01 };
        add(head, [0.24, 0.28, 0.28], head_yaw, body, 0.0);
        let drop = 0.06 + self.jaw * 0.16;
        add(
            [head[0], head[1] - 0.14 - drop * 0.5, head[2] - 0.03],
            [0.17, 0.11, 0.22],
            head_yaw,
            joint,
            0.0,
        );
        for dx in [-0.065, 0.065] {
            add(
                [head[0] + dx, head[1] + 0.03, head[2] - 0.145],
                [0.05, 0.042, 0.03],
                head_yaw,
                eye,
                eye_em,
            );
        }

        for side in [-1.0f32, 1.0] {
            let arm = -swing * 0.55 * side;
            let (fwd, spread) = if attacking {
                (-0.65 - 0.45 * self.lunge, side * 0.34)
            } else if hunting {
                (
                    -0.35 + arm * 0.45,
                    side * (0.44 + 0.08 * (self.anim_phase * 1.5 + side).sin()),
                )
            } else {
                (arm * 0.32, side * 0.40)
            };
            let sh_x = side * 0.36;
            let elbow = [spread * 1.15, shoulder - 0.52, hunch + fwd * 0.55];
            add(
                [
                    (sh_x + elbow[0]) * 0.5,
                    (shoulder + elbow[1]) * 0.5,
                    (hunch + elbow[2]) * 0.5,
                ],
                [0.075, 0.58, 0.075],
                arm * 0.4,
                body,
                0.0,
            );
            add(elbow, [0.1, 0.1, 0.1], 0.0, joint, 0.0);
            let hand = [
                spread * 1.05,
                elbow[1] - 0.62 + if attacking { 0.35 } else { 0.0 },
                elbow[2] + fwd * 0.65,
            ];
            add(
                [
                    (elbow[0] + hand[0]) * 0.5,
                    (elbow[1] + hand[1]) * 0.5,
                    (elbow[2] + hand[2]) * 0.5,
                ],
                [0.065, 0.66, 0.065],
                -arm * 0.3,
                body,
                0.0,
            );
            for finger in [-1.0f32, 0.0, 1.0] {
                add(
                    [
                        hand[0] + finger * 0.045,
                        hand[1] - 0.12,
                        hand[2] - 0.05 - finger.abs() * 0.02,
                    ],
                    [0.022, 0.24, 0.026],
                    finger * 0.25,
                    joint,
                    0.0,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(pos: Point) -> Target {
        Target {
            pos,
            yaw: PI * 0.5,
            noise: 0.0,
            crouching: false,
        }
    }

    #[test]
    fn a_visible_player_in_reach_gets_caught() {
        let l = Level::default();
        let mut e = Entity::new(l.cell_to_world((3, 1)), 1);
        let t = target(l.player_spawn);
        e.yaw = -PI * 0.5;
        let mut stung = false;
        for i in 0..600 {
            e.update(1.0 / 60.0, i as f32 / 60.0, &t, &l);
            stung |= e.sting;
            if e.caught {
                break;
            }
        }
        assert!(stung && e.caught);
    }

    #[test]
    fn a_silent_hidden_player_is_not_detected() {
        let l = Level::default();
        let mut e = Entity::new(l.entity_spawn, 2);
        let t = target(l.player_spawn);
        for i in 0..60 {
            e.update(1.0 / 60.0, i as f32 / 60.0, &t, &l);
        }
        assert_eq!(e.alertness, 0.0);
        assert!(!e.state.aggressive());
    }

    #[test]
    fn noise_draws_it_to_investigate() {
        let l = Level::default();
        let mut e = Entity::new(l.cell_to_world((5, 1)), 3);
        e.yaw = PI * 0.5; // facing away, behind a wall
        let mut t = target(l.cell_to_world((3, 1)));
        t.noise = 1.0;
        for i in 0..90 {
            e.update(1.0 / 60.0, i as f32 / 60.0, &t, &l);
        }
        assert!(matches!(
            e.state,
            State::Investigate | State::Hunt | State::Attack
        ));
    }

    #[test]
    fn reset_clears_the_chase() {
        let l = Level::default();
        let mut e = Entity::new(l.entity_spawn, 4);
        e.alertness = 1.0;
        e.freeze = 1.0;
        e.caught = true;
        e.state = State::Hunt;
        e.reset(l.entity_spawn);
        assert!(!e.caught && e.alertness == 0.0 && e.freeze == 0.0 && e.state == State::Patrol);
    }
}
