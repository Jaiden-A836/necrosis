//! The three monsters: what each can sense, how it hunts and what it looks like.

use crate::level::{Level, Point};
use crate::scene::Cube;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Blind. Hunts by sound and screams to catch anyone moving.
    Listener,
    /// Feels anyone standing in water; slow and dull on dry ground.
    Drowned,
    /// Fast, but cannot move while the flashlight holds her.
    Nurse,
    /// Walks the player's own trail and never leaves it.
    Echo,
    /// Huge and slow to turn. Charges in a straight line.
    Mother,
    /// Sees nothing but the flashlight.
    Moth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Lurk,
    Patrol,
    Investigate,
    Hunt,
    Attack,
    /// Drawing breath before a scream or a charge.
    Windup,
    Charge,
    Stunned,
}

impl State {
    pub fn aggressive(self) -> bool {
        matches!(
            self,
            State::Hunt | State::Attack | State::Windup | State::Charge
        )
    }
}

/// A noise the monster makes on purpose, for one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cry {
    Scream,
    Roar,
    Crash,
}

/// What the monster can sense about the player this frame.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub pos: Point,
    pub yaw: f32,
    pub noise: f32,
    pub crouching: bool,
    pub lit: bool,
    pub moving: bool,
    pub breath: bool,
}

pub struct Entity {
    pub kind: Kind,
    pub pos: Point,
    pub yaw: f32,
    target_yaw: f32,
    pub state: State,
    state_timer: f32,
    pub alertness: f32,
    suspicion: Option<Point>,
    path: Vec<Point>,
    repath: f32,
    anim_phase: f32,
    twitch: f32,
    head_tilt: f32,
    pub dread: f32,
    pub visible: bool,
    /// Held in place by the flashlight.
    pub frozen: bool,
    ability_wait: f32,
    attack_wait: f32,
    charge: Point,
    /// Speed multiplier that grows as the level is torn apart.
    pub rage: f32,
    pub caught: bool,
    /// Set for the one frame in which it starts chasing or lunging.
    pub sting: bool,
    pub cry: Option<Cry>,
    pub rng: fastrand::Rng,
    /// Where the player has been and the Echo has yet to walk.
    trail: VecDeque<Point>,
    /// Seconds before the Echo exists.
    birth: f32,
    stepped: bool,
}

fn dist(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Heading from `a` to `b`; yaw zero faces north.
fn heading(a: Point, b: Point) -> f32 {
    (b.0 - a.0).atan2(-(b.1 - a.1))
}

impl Entity {
    pub fn new(kind: Kind, spawn: Point, seed: u64) -> Self {
        Entity {
            kind,
            pos: spawn,
            yaw: 0.0,
            target_yaw: 0.0,
            state: State::Patrol,
            state_timer: 0.0,
            alertness: 0.0,
            suspicion: None,
            path: Vec::new(),
            repath: 0.0,
            anim_phase: 0.0,
            twitch: 0.0,
            head_tilt: 0.0,
            dread: 0.0,
            visible: false,
            frozen: false,
            // A moment of grace before the first scream or charge.
            ability_wait: 8.0,
            attack_wait: 0.0,
            charge: (0.0, 0.0),
            rage: 1.0,
            caught: false,
            sting: false,
            cry: None,
            rng: fastrand::Rng::with_seed(seed),
            trail: VecDeque::new(),
            birth: if kind == Kind::Echo { 9.0 } else { 0.0 },
            stepped: false,
        }
    }

    pub fn reset(&mut self, spawn: Point) {
        let rng = self.rng.fork();
        *self = Entity::new(self.kind, spawn, 0);
        self.rng = rng;
    }

    /// Whether there is anything there to see or hear.
    pub fn present(&self) -> bool {
        self.birth <= 0.0
    }

    /// Skips the wait before the Echo appears, for screenshots.
    pub fn force_present(&mut self) {
        self.birth = 0.0;
    }

    /// A sharp noise somewhere in the level, such as a breaking bottle.
    pub fn hear(&mut self, at: Point) {
        if self.kind == Kind::Echo
            || matches!(self.state, State::Attack | State::Charge)
            || dist(at, self.pos) > 40.0
        {
            return;
        }
        // Only the blind one can be pulled off a chase.
        if self.kind == Kind::Listener || !self.state.aggressive() {
            self.alertness = 0.5;
            self.suspicion = Some(at);
            self.enter(State::Investigate);
            self.path.clear();
            self.repath = 0.0;
        }
    }

    fn enter(&mut self, state: State) {
        if self.state != state {
            self.state = state;
            self.state_timer = 0.0;
            self.path.clear();
            self.repath = 0.0;
        }
    }

    /// Updates senses, alertness and dread. Returns (distance, knows where you are).
    fn perceive(&mut self, dt: f32, t: &Target, level: &Level) -> (f32, bool) {
        let d = dist(self.pos, t.pos);
        let dir = (
            (t.pos.0 - self.pos.0) / d.max(1e-5),
            (t.pos.1 - self.pos.1) / d.max(1e-5),
        );
        let facing = self.yaw.sin() * dir.0 - self.yaw.cos() * dir.1;
        let gaze = -(t.yaw.sin() * dir.0 - t.yaw.cos() * dir.1);
        let los = d < 32.0 && level.line_of_sight(self.pos, t.pos);
        self.visible = los && gaze > 0.35;
        self.frozen = self.kind == Kind::Nurse && t.lit && los && gaze > 0.72 && d < 18.0;

        let sees = match self.kind {
            Kind::Listener | Kind::Echo => false,
            Kind::Drowned => level.noisy(t.pos) && d < 30.0 || los && d < 4.0,
            Kind::Moth => t.lit && los && d < 36.0,
            Kind::Nurse => los && d < if t.crouching { 9.0 } else { 16.0 },
            Kind::Mother => {
                let reach = if t.lit { 30.0 } else { 7.0 };
                los && (d < 3.0 || (d < reach && facing > 0.25))
            }
        };
        let range = match self.kind {
            Kind::Listener => 3.0 + t.noise * 24.0,
            Kind::Nurse => 3.0 + t.noise * 14.0,
            Kind::Mother => 3.0 + t.noise * 11.0,
            Kind::Drowned => 3.0 + t.noise * 9.0,
            Kind::Moth | Kind::Echo => 0.0,
        };
        let hears = d <= range && t.noise > 0.1;
        // Right beside the blind one, only held breath and stillness hide you.
        let smells = match self.kind {
            Kind::Listener => d < 2.4 && (!t.breath || t.moving),
            // In the dark it only finds what blunders into it.
            Kind::Moth => d < 1.6 && t.moving,
            _ => false,
        };

        if sees || smells {
            self.alertness = (self.alertness + 1.6 * dt).min(1.0);
            self.suspicion = Some(t.pos);
        } else if hears {
            let keen = if self.kind == Kind::Listener {
                1.7
            } else {
                0.8
            };
            self.alertness = (self.alertness + keen * t.noise * dt).min(1.0);
            self.suspicion = Some(t.pos);
        } else {
            self.alertness = (self.alertness - 0.09 * dt).max(0.0);
        }

        self.feel(dt, d, los);
        (d, sees || smells)
    }

    /// Eases dread toward how close and how awake the monster is.
    fn feel(&mut self, dt: f32, d: f32, los: bool) {
        let fear = ((1.0 - d / 18.0).max(0.0) * 0.85
            + if los { 0.35 } else { 0.0 }
            + if self.state.aggressive() { 0.35 } else { 0.0 })
        .min(1.0);
        self.dread += (fear - self.dread) * (dt * 4.5).min(1.0);
    }

    /// The Echo only ever walks where the player walked.
    fn follow(&mut self, dt: f32, t: &Target, level: &Level) {
        if self.trail.back().is_none_or(|&p| dist(p, t.pos) > 0.5) {
            self.trail.push_back(t.pos);
        }
        if self.birth > 0.0 {
            self.birth -= dt;
            // It waits until you are clear of where it will stand up.
            let start = self.trail.front().copied().unwrap_or(t.pos);
            if self.birth <= 0.0 && dist(start, t.pos) < 6.0 {
                self.birth = dt;
            }
            if self.birth <= 0.0 {
                self.pos = start;
                self.sting = true;
            }
            return;
        }
        let d = dist(self.pos, t.pos);
        let los = level.line_of_sight(self.pos, t.pos);
        self.visible = los;
        let near = d < 9.0;
        if near && self.state != State::Hunt {
            self.sting = true;
            self.enter(State::Hunt);
        } else if !near && self.state == State::Hunt && d > 13.0 {
            self.enter(State::Patrol);
        }
        let speed = if near { 3.1 } else { 2.6 } * self.rage;
        let mut left = speed * dt;
        self.stepped = false;
        while left > 0.0 {
            let Some(&next) = self.trail.front() else {
                break;
            };
            let step = dist(self.pos, next);
            if step <= left {
                self.pos = next;
                self.trail.pop_front();
                left -= step;
            } else {
                let k = left / step;
                self.target_yaw = heading(self.pos, next);
                self.pos.0 += (next.0 - self.pos.0) * k;
                self.pos.1 += (next.1 - self.pos.1) * k;
                left = 0.0;
                self.stepped = true;
            }
        }
        self.yaw = self.target_yaw;
        self.caught = dist(self.pos, t.pos) < 1.1;
        self.feel(dt, d, los);
        self.animate(dt, if self.stepped { speed } else { 0.0 });
    }

    fn transition(&mut self, dt: f32, d: f32, knows: bool, t: &Target, level: &Level) {
        match self.state {
            State::Attack => {
                if self.state_timer >= 0.32 {
                    // The Moth cannot find a dark, still thing even by touch.
                    self.caught = d < 2.3 && (self.kind != Kind::Moth || t.lit || t.moving);
                    self.enter(State::Hunt);
                    self.attack_wait = 1.1;
                }
                return;
            }
            State::Windup => {
                let wind = if self.kind == Kind::Mother { 0.9 } else { 1.4 };
                if self.state_timer < wind {
                    return;
                }
                if self.kind == Kind::Mother {
                    let h = self.yaw;
                    self.charge = (h.sin(), -h.cos());
                    self.enter(State::Charge);
                } else if t.moving && d < 20.0 {
                    // The scream came back off something that moved.
                    self.alertness = 1.0;
                    self.suspicion = Some(t.pos);
                    self.sting = true;
                    self.enter(State::Hunt);
                } else {
                    self.alertness = self.alertness.min(0.4);
                    self.enter(State::Patrol);
                }
                return;
            }
            State::Charge => {
                self.caught = d < 1.7 && level.line_of_sight(self.pos, t.pos);
                if self.state_timer > 2.4 {
                    self.enter(State::Patrol);
                }
                return;
            }
            State::Stunned => {
                if self.state_timer > 3.0 {
                    self.enter(State::Investigate);
                }
                return;
            }
            _ => {}
        }

        if self.ability_wait <= 0.0 {
            let scream = self.kind == Kind::Listener && self.state != State::Lurk && d < 22.0;
            let charge = self.kind == Kind::Mother && knows && (5.0..22.0).contains(&d);
            if scream || charge {
                self.ability_wait = if scream { 16.0 } else { 7.0 };
                self.cry = Some(if scream { Cry::Scream } else { Cry::Roar });
                self.target_yaw = heading(self.pos, t.pos);
                self.yaw = self.target_yaw;
                self.enter(State::Windup);
                return;
            }
        }

        if d < 2.0 && knows && !self.frozen && self.attack_wait <= 0.0 {
            self.sting = true;
            self.enter(State::Attack);
        } else if self.alertness >= 0.7 || (knows && d < 10.0) {
            if self.state != State::Hunt {
                self.sting = true;
                self.enter(State::Hunt);
            }
        } else if self.state == State::Hunt {
            if self.alertness < 0.3 && !knows {
                self.enter(State::Investigate);
            }
        } else if self.suspicion.is_some() && self.alertness >= 0.22 {
            self.enter(State::Investigate);
        } else if self.state == State::Investigate && self.state_timer > 6.0 {
            self.suspicion = None;
            self.enter(State::Patrol);
        } else if self.state == State::Patrol && self.state_timer > 18.0 {
            self.enter(State::Lurk);
        } else if self.state == State::Lurk && self.state_timer > 4.0 + dt {
            self.enter(State::Patrol);
        }
    }

    pub fn update(&mut self, dt: f32, t: &Target, level: &Level) {
        self.state_timer += dt;
        self.repath = (self.repath - dt).max(0.0);
        self.attack_wait = (self.attack_wait - dt).max(0.0);
        self.ability_wait = (self.ability_wait - dt).max(0.0);
        self.sting = false;
        self.cry = None;
        if self.kind == Kind::Echo {
            self.follow(dt, t, level);
            return;
        }
        let (d, knows) = self.perceive(dt, t, level);
        self.transition(dt, d, knows, t, level);

        let (walk, run) = match self.kind {
            Kind::Listener => (2.1, 4.7),
            Kind::Nurse => (2.4, 5.3),
            Kind::Mother => (1.8, 3.7),
            Kind::Drowned if level.noisy(self.pos) => (3.0, 5.4),
            Kind::Drowned => (1.0, 1.7),
            Kind::Moth => (2.0, 4.8),
            Kind::Echo => (0.0, 0.0),
        };
        let mut speed = 0.0;
        let mut goal = None;
        let need_path = self.repath <= 0.0 || self.path.is_empty();
        match self.state {
            State::Lurk => self.target_yaw = heading(self.pos, t.pos),
            State::Patrol => {
                speed = walk;
                if need_path {
                    // Wander, but drift back toward the player's half of the maze.
                    let avoid = if d > 24.0 { self.pos } else { t.pos };
                    let p = level.random_point(&mut self.rng, avoid);
                    self.path = level.find_path(self.pos, p);
                    self.repath = 6.0;
                }
            }
            State::Investigate => {
                speed = walk * 1.5;
                if need_path {
                    self.path = level.find_path(self.pos, self.suspicion.unwrap_or(t.pos));
                    self.repath = 1.0;
                }
            }
            State::Hunt => {
                speed = run;
                let target = self.suspicion.unwrap_or(t.pos);
                if knows && level.line_of_sight(self.pos, target) {
                    goal = Some(target);
                    self.path.clear();
                } else if need_path {
                    self.path = level.find_path(self.pos, target);
                    self.repath = 0.55;
                }
            }
            State::Attack => {
                speed = 7.2;
                goal = Some(t.pos);
            }
            State::Charge => {
                speed = 10.5;
                goal = Some((
                    self.pos.0 + self.charge.0 * 4.0,
                    self.pos.1 + self.charge.1 * 4.0,
                ));
            }
            State::Windup | State::Stunned => {}
        }
        speed *= self.rage;
        if self.frozen && self.state != State::Attack {
            speed = 0.0;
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
                // A charge that meets a wall knocks her senseless.
                if self.state == State::Charge && moved < speed * 0.5 {
                    self.cry = Some(Cry::Crash);
                    self.alertness = 0.3;
                    self.enter(State::Stunned);
                }
            }
        }

        let turn = match self.kind {
            _ if self.frozen => 0.0,
            Kind::Mother => 2.6,
            _ if self.state.aggressive() => 11.0,
            _ => 4.5,
        };
        if !matches!(self.state, State::Charge | State::Stunned) {
            let diff = (self.target_yaw - self.yaw + PI).rem_euclid(TAU) - PI;
            self.yaw += diff * (dt * turn).min(1.0);
        }
        self.animate(dt, moved);
    }

    fn animate(&mut self, dt: f32, speed: f32) {
        if self.frozen {
            return;
        }
        self.anim_phase += dt * (1.6 + speed * 2.4);
        self.twitch -= dt;
        if self.twitch <= 0.0 {
            let calm = !self.state.aggressive();
            self.twitch = if calm { 0.4 } else { 0.05 } + self.rng.f32() * 0.5;
            self.head_tilt = (self.rng.f32() - 0.5) * if calm { 0.8 } else { 1.8 };
        }
    }

    /// Whether it is walking (drives leg animation and footstep audio).
    pub fn moving(&self) -> bool {
        match self.kind {
            Kind::Echo => self.present() && self.stepped,
            _ => {
                !self.frozen && !matches!(self.state, State::Lurk | State::Windup | State::Stunned)
            }
        }
    }

    /// Appends the body as boxes (local -Z is forward).
    pub fn parts(&self, time: f32, out: &mut Vec<Cube>) {
        let (c, s) = (self.yaw.cos(), self.yaw.sin());
        let mut add = |p: [f32; 3], size: [f32; 3], color: [f32; 3], emissive: f32| {
            out.push(Cube {
                pos: [
                    self.pos.0 + p[0] * c - p[2] * s,
                    p[1],
                    self.pos.1 + p[0] * s + p[2] * c,
                ],
                size,
                yaw: self.yaw,
                color,
                emissive,
            });
        };
        if !self.present() {
            return;
        }
        let swing = if self.moving() {
            self.anim_phase.sin()
        } else {
            0.0
        };
        let breathe = if self.frozen {
            0.0
        } else {
            (time * 2.6).sin() * 0.03
        };
        match self.kind {
            Kind::Listener => self.listener(time, swing, breathe, &mut add),
            Kind::Nurse => self.nurse(swing, breathe, &mut add),
            Kind::Mother => self.mother(time, swing, breathe, &mut add),
            Kind::Drowned => self.drowned(time, swing, breathe, &mut add),
            Kind::Echo => self.echo(time, swing, &mut add),
            Kind::Moth => self.moth(time, breathe, &mut add),
        }
    }

    /// Tall, flayed, eyeless: the head is mostly mouth and ears.
    fn listener(&self, time: f32, swing: f32, breathe: f32, add: &mut Add) {
        let skin = [0.22, 0.16, 0.13];
        let raw = [0.55, 0.03, 0.02];
        let bone = [0.85, 0.78, 0.62];
        let hunch = if self.state.aggressive() { -0.25 } else { 0.0 };
        for side in [-1.0f32, 1.0] {
            let leg = swing * 0.4 * side;
            add([side * 0.22, 1.05, leg * 0.3], [0.11, 0.7, 0.11], skin, 0.0);
            add([side * 0.24, 0.66, leg * 0.7], [0.16, 0.14, 0.16], raw, 0.0);
            add([side * 0.26, 0.33, leg], [0.08, 0.62, 0.08], skin, 0.0);
            add(
                [side * 0.26, 0.04, leg - 0.12],
                [0.14, 0.07, 0.4],
                bone,
                0.0,
            );
            // Arms that drag knuckles along the carpet.
            let arm = -swing * 0.5 * side;
            add(
                [side * 0.52, 1.9, hunch + arm * 0.3],
                [0.09, 0.8, 0.09],
                skin,
                0.0,
            );
            add(
                [side * 0.62, 1.15, hunch + arm * 0.7 - 0.2],
                [0.07, 0.8, 0.07],
                raw,
                0.0,
            );
            for f in [-1.0f32, 0.0, 1.0] {
                add(
                    [side * 0.62 + f * 0.07, 0.5, hunch + arm - 0.32],
                    [0.03, 0.46, 0.03],
                    bone,
                    0.0,
                );
            }
        }
        // Open ribcage with the wet insides showing.
        add([0.0, 1.55, hunch * 0.5 + 0.1], [0.24, 0.7, 0.14], raw, 0.1);
        add([0.0, 1.85, hunch * 0.6 + 0.16], [0.1, 1.1, 0.1], skin, 0.0);
        for i in 0..5 {
            let y = 1.62 + i as f32 * 0.14;
            let gape = 0.2 + breathe * 2.0 + i as f32 * 0.012;
            for side in [-1.0f32, 1.0] {
                add(
                    [side * gape, y, hunch * 0.6 - 0.06],
                    [0.2, 0.04, 0.07],
                    bone,
                    0.0,
                );
            }
        }
        // Loops of gut that sway as it walks.
        for i in 0..3 {
            let sway = (time * 3.0 + i as f32 * 2.0).sin() * 0.07;
            add(
                [
                    -0.12 + i as f32 * 0.12 + sway,
                    1.14 - i as f32 * 0.09,
                    hunch * 0.3 - 0.1,
                ],
                [0.07, 0.42, 0.07],
                raw,
                0.15,
            );
        }
        let head = [self.head_tilt * 0.14, 2.55 + breathe, hunch - 0.16];
        add(head, [0.36, 0.26, 0.34], skin, 0.0);
        let gape = if self.state.aggressive() {
            0.34
        } else {
            0.14 + breathe
        };
        add(
            [head[0], head[1] - 0.16 - gape * 0.5, head[2] - 0.1],
            [0.26, gape, 0.12],
            raw,
            0.5,
        );
        add(
            [head[0], head[1] - 0.2 - gape, head[2] - 0.08],
            [0.32, 0.09, 0.28],
            skin,
            0.0,
        );
        for i in 0..5 {
            let x = head[0] - 0.12 + i as f32 * 0.06;
            let long = if i % 2 == 0 { 0.11 } else { 0.07 };
            add(
                [x, head[1] - 0.14 - long * 0.5, head[2] - 0.19],
                [0.022, long, 0.022],
                bone,
                0.5,
            );
            add(
                [x, head[1] - 0.16 - gape + long * 0.5, head[2] - 0.19],
                [0.022, long, 0.022],
                bone,
                0.5,
            );
        }
        for side in [-1.0f32, 1.0] {
            add(
                [head[0] + side * 0.34, head[1] + 0.06, head[2] + 0.04],
                [0.26, 0.46, 0.04],
                skin,
                0.0,
            );
            add(
                [head[0] + side * 0.33, head[1] + 0.06, head[2] + 0.01],
                [0.13, 0.28, 0.02],
                raw,
                0.25,
            );
        }
    }

    /// A stained gown, a bandaged head bent sideways and needles for hands.
    fn nurse(&self, swing: f32, breathe: f32, add: &mut Add) {
        let gown = [0.72, 0.74, 0.70];
        let skin = [0.38, 0.40, 0.36];
        let blood = [0.48, 0.02, 0.02];
        let steel = [0.80, 0.86, 0.90];
        for side in [-1.0f32, 1.0] {
            let leg = swing * 0.3 * side;
            add([side * 0.13, 0.38, leg], [0.09, 0.76, 0.09], skin, 0.0);
            add(
                [side * 0.13, 0.04, leg - 0.08],
                [0.11, 0.07, 0.26],
                blood,
                0.0,
            );
        }
        add([0.0, 0.98, 0.0], [0.56, 0.52, 0.32], gown, 0.05);
        add([0.0, 1.46, 0.02], [0.38, 0.52, 0.24], gown, 0.05);
        add([0.08, 1.38, -0.13], [0.2, 0.44, 0.03], blood, 0.1);
        add([-0.16, 0.86, -0.17], [0.13, 0.34, 0.03], blood, 0.1);
        add([0.0, 1.76 + breathe, 0.0], [0.52, 0.1, 0.2], gown, 0.0);
        // The neck is broken: the head hangs far over one shoulder.
        let tilt = 0.2 + self.head_tilt * 0.12;
        add([tilt * 0.5, 1.9, -0.02], [0.11, 0.22, 0.11], skin, 0.0);
        let head = [tilt, 2.02 + breathe, -0.08];
        add(head, [0.3, 0.34, 0.3], gown, 0.05);
        add(
            [head[0], head[1] + 0.04, head[2] - 0.155],
            [0.31, 0.07, 0.02],
            blood,
            0.2,
        );
        add(
            [head[0] + 0.07, head[1] + 0.05, head[2] - 0.17],
            [0.06, 0.05, 0.02],
            [1.0, 0.95, 0.8],
            2.2,
        );
        add(
            [head[0] - 0.02, head[1] - 0.09, head[2] - 0.16],
            [0.18, 0.04, 0.02],
            blood,
            0.4,
        );
        add(
            [head[0] - 0.06, head[1] - 0.2, head[2] - 0.15],
            [0.03, 0.18, 0.02],
            blood,
            0.2,
        );
        add(
            [head[0], head[1] + 0.23, head[2]],
            [0.24, 0.09, 0.2],
            gown,
            0.2,
        );
        add(
            [head[0], head[1] + 0.24, head[2] - 0.11],
            [0.09, 0.05, 0.02],
            blood,
            0.6,
        );
        let reach = if self.state.aggressive() {
            -0.55
        } else {
            -0.05
        };
        for side in [-1.0f32, 1.0] {
            let jerk = swing * 0.14 * side;
            add(
                [side * 0.38, 1.46, reach * 0.3 + jerk],
                [0.08, 0.6, 0.08],
                skin,
                0.0,
            );
            add(
                [side * 0.42, 1.14, reach * 0.8 + jerk],
                [0.07, 0.09, 0.56],
                skin,
                0.0,
            );
            for f in [-1.0f32, 1.0] {
                add(
                    [side * 0.42 + f * 0.05, 1.11, reach - 0.3 + jerk],
                    [0.018, 0.018, 0.5],
                    steel,
                    0.8,
                );
            }
        }
    }

    /// Swollen and blue, trailing weed, reaching with both arms.
    fn drowned(&self, time: f32, swing: f32, breathe: f32, add: &mut Add) {
        let skin = [0.30, 0.46, 0.50];
        let pale = [0.62, 0.72, 0.70];
        let weed = [0.05, 0.14, 0.08];
        for side in [-1.0f32, 1.0] {
            let leg = swing * 0.3 * side;
            add([side * 0.26, 0.45, leg], [0.28, 0.9, 0.28], skin, 0.05);
            add(
                [side * 0.28, 0.05, leg - 0.12],
                [0.34, 0.1, 0.42],
                pale,
                0.0,
            );
            let jerk = (time * 2.0 + side).sin() * 0.08;
            add(
                [side * 0.62, 1.55 + jerk, -0.35],
                [0.2, 0.2, 0.9],
                skin,
                0.05,
            );
            add(
                [side * 0.62, 1.5 + jerk, -0.98],
                [0.26, 0.24, 0.36],
                pale,
                0.1,
            );
            for f in [-1.0f32, 0.0, 1.0] {
                add(
                    [side * 0.62 + f * 0.09, 1.32 + jerk, -1.12],
                    [0.05, 0.3, 0.05],
                    pale,
                    0.1,
                );
            }
        }
        add(
            [0.0, 1.25, 0.0],
            [0.9 + breathe * 3.0, 0.9, 0.7 + breathe * 3.0],
            skin,
            0.08,
        );
        add([0.0, 1.85, -0.02], [0.72, 0.4, 0.46], skin, 0.05);
        add(
            [0.12, 1.2, -0.37],
            [0.22, 0.4, 0.04],
            [0.20, 0.02, 0.04],
            0.2,
        );
        let head = [self.head_tilt * 0.18, 2.3 + breathe, -0.12];
        add(head, [0.5, 0.52, 0.46], pale, 0.08);
        for side in [-1.0f32, 1.0] {
            add(
                [head[0] + side * 0.12, head[1] + 0.07, head[2] - 0.24],
                [0.11, 0.11, 0.02],
                [0.9, 1.0, 1.0],
                1.4,
            );
        }
        add(
            [head[0], head[1] - 0.17, head[2] - 0.24],
            [0.2, 0.2 + breathe, 0.02],
            [0.02, 0.0, 0.0],
            0.0,
        );
        for i in 0..7 {
            let x = -0.3 + i as f32 * 0.1;
            let sway = (time * 1.6 + i as f32).sin() * 0.05;
            add(
                [
                    head[0] + x + sway,
                    head[1] - 0.25,
                    head[2] + 0.18 - (i % 2) as f32 * 0.42,
                ],
                [0.05, 0.85, 0.04],
                weed,
                0.0,
            );
        }
    }

    /// You, without a face, holding your torch, out of step with itself.
    fn echo(&self, time: f32, swing: f32, add: &mut Add) {
        let dark = [0.45, 0.40, 0.55];
        let skin = [0.55, 0.50, 0.46];
        // It flickers sideways, as though badly remembered.
        let slip = if (time * 9.0).sin() > 0.86 { 0.18 } else { 0.0 };
        for side in [-1.0f32, 1.0] {
            let leg = swing * 0.45 * side;
            add(
                [side * 0.14 + slip, 0.45, leg],
                [0.17, 0.9, 0.17],
                dark,
                0.0,
            );
            add(
                [side * 0.36, 1.25, -leg * 0.8],
                [0.11, 0.7, 0.11],
                dark,
                0.0,
            );
        }
        add([0.0, 1.25, 0.0], [0.52, 0.7, 0.28], dark, 0.0);
        add([-slip, 1.82, 0.0], [0.34, 0.4, 0.32], skin, 0.35);
        add(
            [-slip * 3.0, 1.82, -0.02],
            [0.34, 0.4, 0.32],
            [0.20, 0.18, 0.17],
            0.2,
        );
        add(
            [0.0, 1.74, -0.18],
            [0.2, 0.03 + swing.abs() * 0.05, 0.02],
            [0.3, 0.0, 0.0],
            0.8,
        );
        add([0.38, 0.95, -0.2], [0.1, 0.1, 0.3], [0.45, 0.48, 0.55], 0.2);
        add(
            [0.38, 0.95, -0.37],
            [0.13, 0.13, 0.04],
            [1.0, 0.95, 0.7],
            2.6,
        );
    }

    /// Wide dusty wings and two lamps for eyes, never quite on the ground.
    fn moth(&self, time: f32, breathe: f32, add: &mut Add) {
        let fur = [0.42, 0.36, 0.28];
        let wing = [0.55, 0.50, 0.42];
        let mark = [0.08, 0.05, 0.04];
        let rise = 1.7 + (time * 3.0).sin() * 0.15;
        let beat = (time * 23.0).sin();
        add([0.0, rise, 0.0], [0.42, 1.0 + breathe, 0.4], fur, 0.1);
        add([0.0, rise - 0.75, 0.12], [0.3, 0.6, 0.3], mark, 0.0);
        for side in [-1.0f32, 1.0] {
            for i in 0..4 {
                let out = 0.45 + i as f32 * 0.42;
                let y = rise + 0.2 + beat * out * 0.38;
                add(
                    [side * out, y, 0.1],
                    [0.44, 1.25 - i as f32 * 0.2, 0.05],
                    wing,
                    0.12,
                );
                add(
                    [side * out, y - 0.75 + i as f32 * 0.1, 0.14],
                    [0.4, 0.45, 0.04],
                    wing,
                    0.08,
                );
            }
            add(
                [side * 1.15, rise + 0.3 + beat * 0.44, 0.06],
                [0.24, 0.3, 0.03],
                mark,
                0.0,
            );
            add(
                [side * 0.17, rise + 0.62, -0.24],
                [0.22, 0.22, 0.1],
                [1.0, 0.72, 0.2],
                2.2,
            );
            add([side * 0.28, rise + 1.0, -0.2], [0.03, 0.5, 0.03], fur, 0.2);
            add(
                [side * 0.4, rise + 1.25, -0.2],
                [0.22, 0.03, 0.03],
                fur,
                0.2,
            );
            for leg in 0..3 {
                add(
                    [side * 0.3, rise - 0.55 - leg as f32 * 0.14, -0.25],
                    [0.035, 0.55, 0.035],
                    mark,
                    0.0,
                );
            }
            add(
                [side * 0.09, rise + 0.34, -0.3],
                [0.04, 0.24, 0.04],
                [0.8, 0.7, 0.5],
                0.4,
            );
        }
    }

    /// A low heap of bodies on too many legs, watching with all of its eyes.
    fn mother(&self, time: f32, swing: f32, breathe: f32, add: &mut Add) {
        let flesh = [0.50, 0.16, 0.13];
        let raw = [0.60, 0.02, 0.02];
        let pale = [0.75, 0.58, 0.48];
        let low = if matches!(self.state, State::Windup | State::Stunned) {
            0.35
        } else {
            0.0
        };
        add(
            [0.0, 1.35 - low + breathe * 2.0, 0.25],
            [1.7, 1.25, 1.6],
            flesh,
            0.05,
        );
        add(
            [0.0, 2.1 - low + breathe * 3.0, 0.45],
            [1.15, 0.55, 1.0],
            flesh,
            0.05,
        );
        add([0.1, 0.78 - low, 0.1], [1.2, 0.3, 1.2], raw, 0.1);
        for side in [-1.0f32, 1.0] {
            for (i, z) in [-0.55f32, 0.25, 0.95].into_iter().enumerate() {
                let phase = if i % 2 == 0 { swing } else { -swing };
                let step = z + phase * side * 0.3;
                add(
                    [side * 1.05, 1.05 - low, step],
                    [0.5, 0.17, 0.17],
                    pale,
                    0.0,
                );
                add(
                    [side * 1.3, 0.55 - low * 0.5, step - 0.05],
                    [0.14, 1.1, 0.14],
                    pale,
                    0.0,
                );
                add(
                    [side * 1.34, 0.05, step - 0.18],
                    [0.24, 0.09, 0.38],
                    raw,
                    0.0,
                );
            }
        }
        // Faces of the ones she kept, pressing out through the skin.
        for (x, y) in [(-0.55f32, 1.75f32), (0.62, 1.35), (-0.4, 1.0)] {
            add([x, y - low, -0.6], [0.3, 0.38, 0.14], pale, 0.05);
            add(
                [x - 0.07, y - low + 0.06, -0.68],
                [0.07, 0.07, 0.03],
                raw,
                0.3,
            );
            add(
                [x + 0.07, y - low + 0.06, -0.68],
                [0.07, 0.07, 0.03],
                raw,
                0.3,
            );
            add(
                [x, y - low - 0.09, -0.68],
                [0.12, 0.12, 0.03],
                [0.02, 0.0, 0.0],
                0.0,
            );
        }
        let head = [self.head_tilt * 0.1, 1.55 - low, -0.85];
        add(head, [0.72, 0.6, 0.42], [0.36, 0.17, 0.13], 0.0);
        let eye = if self.state == State::Stunned {
            [0.3, 0.05, 0.05]
        } else {
            [1.0, 0.85, 0.35]
        };
        for (i, (x, y)) in [
            (-0.24f32, 0.16f32),
            (0.2, 0.2),
            (-0.02, 0.06),
            (0.27, -0.01),
            (-0.29, -0.05),
            (0.08, 0.24),
        ]
        .into_iter()
        .enumerate()
        {
            let blink = (time * 1.3 + i as f32 * 2.1).sin() > 0.93;
            let size = if blink { 0.015 } else { 0.07 };
            add(
                [head[0] + x, head[1] + y, head[2] - 0.23],
                [0.09, size, 0.03],
                eye,
                1.9,
            );
        }
        let gape = if self.state.aggressive() { 0.3 } else { 0.1 };
        add(
            [head[0], head[1] - 0.2, head[2] - 0.23],
            [0.56, gape, 0.03],
            [0.05, 0.0, 0.0],
            0.0,
        );
        for i in 0..7 {
            let x = head[0] - 0.24 + i as f32 * 0.08;
            add(
                [x, head[1] - 0.2 + gape * 0.4, head[2] - 0.26],
                [0.03, 0.1, 0.03],
                [0.9, 0.86, 0.7],
                0.5,
            );
            add(
                [x + 0.02, head[1] - 0.2 - gape * 0.4, head[2] - 0.26],
                [0.03, 0.08, 0.03],
                [0.9, 0.86, 0.7],
                0.5,
            );
        }
    }
}

type Add<'a> = dyn FnMut([f32; 3], [f32; 3], [f32; 3], f32) + 'a;

#[cfg(test)]
mod tests {
    use super::*;

    fn level() -> Level {
        Level::new(&["#######", "#P..E.#", "#####.#", "#####.#", "#######"])
    }

    fn target(level: &Level) -> Target {
        Target {
            pos: level.player_spawn,
            yaw: PI * 0.5,
            noise: 0.0,
            crouching: false,
            lit: false,
            moving: false,
            breath: false,
        }
    }

    fn run(e: &mut Entity, t: &Target, l: &Level, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            e.update(1.0 / 60.0, t, l);
            if e.caught {
                break;
            }
        }
    }

    fn facing_player(kind: Kind, l: &Level) -> Entity {
        let mut e = Entity::new(kind, l.entity_spawn, 1);
        e.yaw = -PI * 0.5;
        e.target_yaw = e.yaw;
        e
    }

    #[test]
    fn the_listener_cannot_see_you() {
        let l = level();
        let mut e = facing_player(Kind::Listener, &l);
        run(&mut e, &target(&l), &l, 2.0);
        assert!(!e.state.aggressive());
        let loud = Target {
            noise: 1.0,
            moving: true,
            ..target(&l)
        };
        run(&mut e, &loud, &l, 12.0);
        assert!(e.caught);
    }

    #[test]
    fn a_scream_only_finds_those_who_move() {
        for moving in [false, true] {
            let l = level();
            let mut e = facing_player(Kind::Listener, &l);
            e.state = State::Windup;
            let t = Target {
                moving,
                breath: true,
                ..target(&l)
            };
            run(&mut e, &t, &l, 1.6);
            assert_eq!(e.state == State::Hunt, moving);
        }
    }

    #[test]
    fn the_flashlight_holds_the_nurse() {
        let l = level();
        let mut e = facing_player(Kind::Nurse, &l);
        // The player faces east, straight at her.
        let lit = Target {
            lit: true,
            ..target(&l)
        };
        let start = e.pos;
        run(&mut e, &lit, &l, 3.0);
        assert!(e.frozen && e.pos == start && !e.caught);
        run(&mut e, &target(&l), &l, 10.0);
        assert!(e.caught);
    }

    #[test]
    fn a_missed_charge_stuns_the_mother() {
        let l = level();
        let mut e = facing_player(Kind::Mother, &l);
        e.state = State::Charge;
        e.charge = (0.0, -1.0);
        run(&mut e, &target(&l), &l, 1.0);
        assert_eq!(e.state, State::Stunned);
    }

    #[test]
    fn a_thrown_bottle_draws_it_away() {
        let l = level();
        let mut e = facing_player(Kind::Listener, &l);
        let bait = l.cell_to_world((5, 3));
        e.hear(bait);
        assert_eq!(e.state, State::Investigate);
        run(&mut e, &target(&l), &l, 3.0);
        assert!(dist(e.pos, bait) < 3.0, "{:?}", e.pos);
    }

    #[test]
    fn the_drowned_only_knows_who_stands_in_water() {
        for (floor, found) in [("#P..E.#", false), ("#g..E.#", true)] {
            let l = Level::new(&["#######", floor, "#######"]);
            let mut e = facing_player(Kind::Drowned, &l);
            // Too far to see on dry ground.
            e.pos = l.cell_to_world((5, 1));
            let t = Target {
                pos: l.cell_to_world((1, 1)),
                breath: true,
                ..target(&l)
            };
            run(&mut e, &t, &l, 2.0);
            assert_eq!(e.state.aggressive() || e.caught, found, "{floor}");
        }
    }

    #[test]
    fn the_moth_cannot_find_the_dark() {
        let l = level();
        let mut e = facing_player(Kind::Moth, &l);
        run(&mut e, &target(&l), &l, 3.0);
        assert!(!e.state.aggressive());
        let lit = Target {
            lit: true,
            ..target(&l)
        };
        run(&mut e, &lit, &l, 8.0);
        assert!(e.caught);
    }

    #[test]
    fn the_echo_walks_your_trail_and_catches_you_if_you_stop() {
        let l = Level::new(&["###########", "#P.......E#", "###########"]);
        let mut e = Entity::new(Kind::Echo, l.entity_spawn, 1);
        let mut t = target(&l);
        for _ in 0..600 {
            t.pos.0 = (t.pos.0 + 3.4 / 60.0).min(l.cell_to_world((8, 1)).0);
            e.update(1.0 / 60.0, &t, &l);
        }
        assert!(e.present());
        e.hear(l.entity_spawn);
        run(&mut e, &t, &l, 20.0);
        assert!(e.caught);
    }

    #[test]
    fn reset_keeps_the_kind_and_clears_the_chase() {
        let l = level();
        let mut e = facing_player(Kind::Mother, &l);
        e.alertness = 1.0;
        e.caught = true;
        e.state = State::Hunt;
        e.reset(l.entity_spawn);
        assert!(e.kind == Kind::Mother && !e.caught && e.alertness == 0.0);
    }
}
