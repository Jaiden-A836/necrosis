//! Infected: what each one senses, how it moves, falls, rises and attacks.

pub mod kinds;

use crate::body::{self, Part, Plan, Pose, Segment, Stance};
use crate::graft::{self, Outcome, Wounds};
use crate::level::{ahead, dist, heading, Level, Point};
use crate::ragdoll::Ragdoll;
use glam::Vec3;
pub use kinds::{Kind, Spec};
use std::f32::consts::{PI, TAU};

/// How an infected waits before it has noticed anyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    Stand,
    Wander,
    Sit,
    PlayDead,
    Feed,
    /// Facing a wall, or beating on a door.
    Dormant,
    /// Out of sight until you are close.
    Ambush,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Rest,
    /// Heading for a noise.
    Search,
    Chase,
    /// Winding up and striking.
    Attack,
    Leap,
    Stagger,
    Down,
    /// Getting back up.
    Rising,
    Dead,
}

/// What an infected can notice about the player.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    pub pos: Point,
    pub noise: f32,
    pub crouching: bool,
    pub lit: bool,
    pub aiming_at_it: bool,
    /// Inside a safe room, where nothing follows.
    pub safe: bool,
}

/// Something an infected does that the game must act on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Strike(f32),
    Grab(f32),
    Notice,
    Scream,
    /// Bursts where it stands.
    Burst,
    Rises,
    Stirs,
    OpenDoor(usize),
    Breed,
    /// The parasite leaves and looks for another body.
    Shed,
}

/// How much more an infected takes than its chart says.
const TOUGHNESS: f32 = 1.6;
/// How much faster they come on, and how much harder they hit.
const HASTE: f32 = 1.12;
const FEROCITY: f32 = 1.3;

/// Seconds from the start of a swing to the blow.
fn strike_at(boss: bool) -> f32 {
    if boss {
        0.6
    } else {
        0.48
    }
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: Kind,
    pub pos: Point,
    pub yaw: f32,
    pub mode: Mode,
    pub rest: Rest,
    pub wounds: Wounds,
    pub seed: u32,
    /// Seconds in the current mode.
    pub timer: f32,
    phase: f32,
    path: Vec<Point>,
    repath: f32,
    lost: f32,
    target: Point,
    cooldown: f32,
    ability: f32,
    /// Stunned by a flash.
    pub dazed: f32,
    /// Set once the player has been noticed.
    pub awake: bool,
    speed_now: f32,
    pub visible: bool,
    /// Jolt left from the last hit, 1 falling to 0, and the side it came from.
    pub flinch: f32,
    pub flinch_side: f32,
    /// Seconds it is held still so that a blow reads.
    pub hitstop: f32,
    /// How it was last struck, to throw the body the right way.
    pub blow: Vec3,
    /// The body once it has gone limp.
    ragdoll: Option<Box<Ragdoll>>,
}

impl Enemy {
    pub fn new(kind: Kind, pos: Point, rest: Rest, seed: u32) -> Self {
        let spec = kind.spec();
        Enemy {
            kind,
            pos,
            yaw: (seed % 8) as f32 * TAU / 8.0,
            mode: Mode::Rest,
            rest,
            wounds: Wounds::new(spec.health * TOUGHNESS, spec.grafts),
            seed,
            timer: 0.0,
            phase: seed as f32,
            path: Vec::new(),
            repath: 0.0,
            lost: 0.0,
            target: pos,
            cooldown: 0.0,
            ability: 6.0,
            dazed: 0.0,
            awake: false,
            speed_now: 0.0,
            visible: false,
            flinch: 0.0,
            flinch_side: 0.0,
            hitstop: 0.0,
            blow: Vec3::ZERO,
            ragdoll: None,
        }
    }

    pub fn alive(&self) -> bool {
        !self.wounds.dead
    }

    pub fn down(&self) -> bool {
        self.mode == Mode::Down
    }

    /// Up and able to hurt.
    pub fn threat(&self) -> bool {
        self.alive() && matches!(self.mode, Mode::Chase | Mode::Attack | Mode::Leap)
    }

    pub fn moving(&self) -> bool {
        self.speed_now > 0.05 && self.alive()
    }

    /// Whether it is hidden entirely until sprung.
    pub fn hidden(&self) -> bool {
        self.rest == Rest::Ambush && self.mode == Mode::Rest
    }

    fn enter(&mut self, mode: Mode) {
        if mode != self.mode {
            self.mode = mode;
            self.timer = 0.0;
        }
    }

    /// Kills without ceremony, for loading a save.
    pub fn finish(&mut self) {
        self.wounds.die();
        self.enter(Mode::Dead);
        self.timer = 10.0;
    }

    /// A noise or a shot: go and look.
    pub fn hear(&mut self, at: Point) {
        if !self.alive() || self.rest == Rest::PlayDead && !self.awake {
            return;
        }
        if matches!(self.mode, Mode::Rest | Mode::Search) && self.rest != Rest::Ambush {
            self.target = at;
            self.path.clear();
            self.enter(Mode::Search);
        }
    }

    pub fn flash(&mut self, secs: f32) {
        if self.alive() && self.mode != Mode::Down {
            self.dazed = secs;
            self.enter(Mode::Stagger);
        }
    }

    pub fn wake(&mut self) {
        if self.alive() && matches!(self.mode, Mode::Rest | Mode::Search) {
            self.awake = true;
            self.enter(Mode::Chase);
        }
    }

    /// Takes a hit and reacts to it.
    pub fn hit(
        &mut self,
        part: Part,
        mut damage: f32,
        stopping: f32,
        heavy: bool,
        from: Point,
        rng: &mut fastrand::Rng,
    ) -> Outcome {
        if self.kind.spec().traits.armoured
            && matches!(part, Part::Torso | Part::Head | Part::Extra)
        {
            let facing = (heading(self.pos, from) - self.yaw + PI).rem_euclid(TAU) - PI;
            if facing.abs() < 1.3 && !heavy {
                damage *= 0.2;
            }
        }
        // The hunter cannot be finished on the floor, or by a lucky shot.
        let hunter = self.kind.spec().traits.hunts_you;
        if hunter && self.mode == Mode::Down {
            return Outcome::Nothing;
        }
        let luck = if hunter { 1.0 } else { rng.f32() };
        let outcome = self.wounds.hit(part, damage, stopping, heavy, luck);
        self.react(outcome, rng);
        if matches!(outcome, Outcome::Hit | Outcome::Stagger) {
            self.awake = true;
            self.target = from;
            if matches!(self.mode, Mode::Rest | Mode::Search) {
                self.enter(Mode::Chase);
            }
        }
        outcome
    }

    pub fn burn(&mut self, amount: f32, rng: &mut fastrand::Rng) -> Outcome {
        if self.kind.spec().traits.hunts_you && self.mode == Mode::Down {
            return Outcome::Nothing;
        }
        let outcome = self.wounds.burn(amount);
        self.react(outcome, rng);
        outcome
    }

    fn react(&mut self, outcome: Outcome, rng: &mut fastrand::Rng) {
        match outcome {
            Outcome::Dead => self.enter(Mode::Dead),
            Outcome::Down => {
                if self.mode != Mode::Down {
                    let long = graft::RISE_MIN + rng.f32() * (graft::RISE_MAX - graft::RISE_MIN);
                    // The Warden shrugs it off quickly; bosses sooner still.
                    let traits = self.kind.spec().traits;
                    let k = if traits.hunts_you || traits.boss {
                        0.3
                    } else {
                        1.0
                    };
                    self.wounds.down = Some(long * k);
                    self.enter(Mode::Down);
                }
            }
            Outcome::Stagger => {
                if self.mode != Mode::Down && !self.kind.spec().traits.boss {
                    self.enter(Mode::Stagger);
                }
            }
            Outcome::Hit | Outcome::Nothing => {}
        }
    }

    fn notices(&self, s: &Sense, level: &Level) -> bool {
        let spec = self.kind.spec();
        let d = dist(self.pos, s.pos);
        if s.safe {
            return false;
        }
        let racket = s.noise * spec.hearing;
        match self.rest {
            Rest::PlayDead | Rest::Ambush if !self.awake => d < 2.4,
            Rest::Sit if !self.awake => {
                d < 3.0 || s.noise > 0.6 && d < racket * 0.6 || s.lit && d < 4.5
            }
            _ => {
                let off = ((heading(self.pos, s.pos) - self.yaw + PI).rem_euclid(TAU) - PI).abs();
                let keen = match self.rest {
                    Rest::Feed | Rest::Dormant if !self.awake => 0.45,
                    _ => 1.0,
                };
                let reach = spec.sight
                    * keen
                    * if s.crouching { 0.6 } else { 1.0 }
                    * if s.lit { 1.25 } else { 0.8 };
                let sees = d < reach && off < 1.2 && level.line_of_sight(self.pos, s.pos);
                let hears = s.noise > 0.15 && d < racket * keen;
                sees || hears || d < 1.3
            }
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        s: &Sense,
        level: &Level,
        rng: &mut fastrand::Rng,
        out: &mut Vec<Event>,
    ) {
        if self.hitstop > 0.0 {
            self.hitstop -= dt;
            return;
        }
        self.flinch = (self.flinch - dt * 4.0).max(0.0);
        self.timer += dt;
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.ability = (self.ability - dt).max(0.0);
        self.repath = (self.repath - dt).max(0.0);
        self.speed_now = 0.0;
        let spec = self.kind.spec();
        if matches!(self.mode, Mode::Down | Mode::Dead) {
            self.fall(dt, s, level);
        }
        match self.mode {
            Mode::Dead => return,
            Mode::Down => {
                let before = self.wounds.down.unwrap_or(0.0);
                if self.wounds.regrow(dt) {
                    out.push(Event::Rises);
                    self.enter(Mode::Rising);
                } else if before >= graft::RISE_WARNING
                    && self
                        .wounds
                        .down
                        .is_some_and(|left| left < graft::RISE_WARNING)
                {
                    out.push(Event::Stirs);
                }
                return;
            }
            Mode::Rising => {
                if self.timer > 1.4 {
                    self.ragdoll = None;
                    self.awake = true;
                    self.enter(Mode::Chase);
                }
                return;
            }
            Mode::Stagger => {
                self.dazed = (self.dazed - dt).max(0.0);
                if self.timer > 0.55 && self.dazed <= 0.0 {
                    self.enter(Mode::Chase);
                }
                return;
            }
            _ => {}
        }
        if spec.traits.heals && self.wounds.down.is_none() {
            self.wounds.health = (self.wounds.health + dt * 8.0).min(spec.health * TOUGHNESS);
        }
        // Hunting ones breathe, shake and claw faster.
        self.phase += dt * if self.threat() { 2.2 } else { 1.2 };
        let d = dist(self.pos, s.pos);
        match self.mode {
            Mode::Rest | Mode::Search => {
                if self.notices(s, level) {
                    self.awake = true;
                    self.target = s.pos;
                    out.push(Event::Notice);
                    self.enter(Mode::Chase);
                } else if self.mode == Mode::Search {
                    self.travel(dt, self.target, spec.walk * 1.3, level, out);
                    if dist(self.pos, self.target) < 1.0 || self.timer > 9.0 {
                        self.rest = if self.rest == Rest::Wander {
                            Rest::Wander
                        } else {
                            Rest::Stand
                        };
                        self.enter(Mode::Rest);
                    }
                } else if self.rest == Rest::Wander {
                    if dist(self.pos, self.target) < 0.8 || self.timer > 8.0 {
                        self.target = level.random_point(rng, self.pos, s.pos);
                        self.path.clear();
                        self.timer = 0.0;
                    }
                    self.travel(dt, self.target, spec.walk, level, out);
                }
            }
            Mode::Chase => {
                let sees = d < 30.0 && level.line_of_sight(self.pos, s.pos);
                if !s.safe
                    && (sees
                        || s.noise > 0.15 && d < s.noise * spec.hearing
                        || spec.traits.hunts_you)
                {
                    self.target = s.pos;
                    self.lost = 0.0;
                } else {
                    self.lost += dt;
                }
                if self.lost > 7.0 || s.safe && dist(self.pos, self.target) < 1.5 {
                    self.enter(Mode::Search);
                    return;
                }
                if spec.traits.screams && sees && self.ability <= 0.0 {
                    self.ability = 14.0;
                    out.push(Event::Scream);
                }
                if spec.traits.breeds && self.ability <= 0.0 {
                    self.ability = 9.0;
                    out.push(Event::Breed);
                }
                if !s.safe && sees && d < spec.reach && self.cooldown <= 0.0 {
                    self.enter(Mode::Attack);
                } else if spec.traits.leaps
                    && !s.safe
                    && sees
                    && (3.0..6.5).contains(&d)
                    && self.cooldown <= 0.0
                {
                    self.yaw = heading(self.pos, s.pos);
                    self.enter(Mode::Leap);
                } else {
                    let mut speed = spec.run * HASTE * self.wounds.speed();
                    if self.wounds.crippled() {
                        speed *= 0.35;
                    }
                    if spec.traits.aquatic && !level.wet(self.pos) {
                        speed *= 0.45;
                    }
                    // Some step aside from a levelled gun.
                    let dodging = s.aiming_at_it && self.wounds.stage > 0 && d > 3.0;
                    let mut goal = self.target;
                    // Packs and crowds come at you from the sides.
                    if d > 4.0 && sees {
                        let side = if self.seed.is_multiple_of(2) {
                            1.0
                        } else {
                            -1.0
                        };
                        let lean = if self.kind == Kind::Hound { 2.6 } else { 1.0 };
                        goal = ahead(
                            goal,
                            heading(self.pos, s.pos) + PI / 2.0,
                            side * lean * (self.seed % 3) as f32 * 0.7,
                        );
                    }
                    if dodging {
                        goal = ahead(
                            self.pos,
                            heading(self.pos, s.pos)
                                + if (self.phase * 0.9).sin() > 0.0 {
                                    1.0
                                } else {
                                    -1.0
                                },
                            1.5,
                        );
                    }
                    if d > spec.reach * 0.8 {
                        self.travel(dt, goal, speed, level, out);
                    } else {
                        self.turn(heading(self.pos, s.pos), dt * 8.0);
                    }
                }
            }
            Mode::Attack => {
                self.turn(heading(self.pos, s.pos), dt * 5.0);
                let strike = strike_at(spec.traits.boss);
                // It throws itself in as it swings, so backing away a step is not enough.
                if self.timer > strike * 0.7
                    && self.timer < strike
                    && dist(self.pos, s.pos) > spec.reach * 0.6
                {
                    self.travel(dt, s.pos, 3.2, level, out);
                }
                if self.timer - dt < strike && self.timer >= strike {
                    let near = dist(self.pos, s.pos) < spec.reach + 0.35;
                    if near && !s.safe && level.line_of_sight(self.pos, s.pos) {
                        let power =
                            spec.damage * FEROCITY * (1.0 + 0.15 * f32::from(self.wounds.stage));
                        let weak = if self.wounds.arm_gone(0) && self.wounds.arm_gone(1) {
                            0.4
                        } else {
                            1.0
                        };
                        let grabs = spec.traits.grabs || rng.f32() < 0.3 && spec.radius < 0.5;
                        out.push(if grabs {
                            Event::Grab(power * weak)
                        } else {
                            Event::Strike(power * weak)
                        });
                        if spec.traits.bursts {
                            out.push(Event::Burst);
                            self.wounds.die();
                            self.enter(Mode::Dead);
                            return;
                        }
                    }
                }
                if self.timer > 1.0 {
                    self.cooldown = 0.45;
                    self.enter(Mode::Chase);
                }
            }
            Mode::Leap => {
                // A crouch, then a straight line.
                if self.timer > 0.45 {
                    let step = 9.0 * dt;
                    let next = level.collide(ahead(self.pos, self.yaw, step), spec.radius);
                    let moved = dist(next, self.pos);
                    self.pos = next;
                    self.speed_now = 9.0;
                    if dist(self.pos, s.pos) < spec.reach && !s.safe {
                        out.push(Event::Strike(spec.damage * FEROCITY));
                        self.cooldown = 1.6;
                        self.enter(Mode::Chase);
                    } else if self.timer > 1.0 || moved < step * 0.5 {
                        self.cooldown = 2.2;
                        self.enter(Mode::Stagger);
                    }
                }
            }
            Mode::Stagger | Mode::Down | Mode::Rising | Mode::Dead => {}
        }
    }

    /// Lets a dropped body go limp. Only the four-limbed and two-legged do;
    /// swarms and bosses keep their shape.
    fn fall(&mut self, dt: f32, s: &Sense, level: &Level) {
        if self.ragdoll.is_none() {
            let look = self.kind.look(self.seed);
            // One loaded from a save is already lying where it was.
            let fresh = self.timer < 1.0 && self.rest != Rest::PlayDead;
            if !fresh || !matches!(look.plan, Plan::Upright | Plan::Quad) {
                return;
            }
            // Taken as it stood: down, but not yet begun to fall, so that any
            // growth it shows once down is already on it.
            let (mode, timer) = (self.mode, self.timer);
            (self.mode, self.timer) = (Mode::Down, 0.0);
            let standing = self.body();
            (self.mode, self.timer) = (mode, timer);
            let throw = self.blow.normalize_or_zero() * 2.4;
            self.ragdoll = Some(Box::new(Ragdoll::new(&standing, throw)));
        }
        if let Some(r) = &mut self.ragdoll {
            r.step(dt, level, Some(s.pos));
            self.pos = level.collide(r.centre(), 0.3);
        }
    }

    fn turn(&mut self, to: f32, rate: f32) {
        let diff = (to - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw = (self.yaw + diff * rate.min(1.0)).rem_euclid(TAU);
    }

    fn travel(&mut self, dt: f32, to: Point, speed: f32, level: &Level, out: &mut Vec<Event>) {
        let spec = self.kind.spec();
        if speed <= 0.0 {
            return;
        }
        let direct = level.line_of_sight(self.pos, to) && dist(self.pos, to) < 9.0;
        let goal = if direct {
            self.path.clear();
            Some(to)
        } else {
            if self.repath <= 0.0 {
                self.path = level.find_path(self.pos, to);
                self.repath = 0.8 + (self.seed % 5) as f32 * 0.07;
            }
            if self.path.first().is_some_and(|&p| dist(p, self.pos) < 0.7) {
                self.path.remove(0);
            }
            self.path.first().copied()
        };
        let Some(goal) = goal else { return };
        if let Some(i) = level.door_near(self.pos, 1.7) {
            let door = &level.doors[i];
            if !door.open && door.lock.is_none() && dist(goal, door.at) < 2.0 {
                out.push(Event::OpenDoor(i));
                return;
            }
        }
        let d = dist(goal, self.pos);
        if d < 1e-3 {
            return;
        }
        self.turn(heading(self.pos, goal), dt * 7.0);
        let step = (speed * dt).min(d);
        let (nx, nz) = ((goal.0 - self.pos.0) / d, (goal.1 - self.pos.1) / d);
        let next = level.collide(
            (self.pos.0 + nx * step, self.pos.1 + nz * step),
            spec.radius.min(0.6),
        );
        if level.is_safe(next) || spec.traits.aquatic && spec.traits.boss && !level.wet(next) {
            return;
        }
        self.speed_now = dist(next, self.pos) / dt.max(1e-5);
        self.pos = next;
        self.phase += step * 2.6;
    }

    fn pose(&self) -> Pose {
        let at = Vec3::new(self.pos.0, 0.0, self.pos.1);
        let mut stance = match self.mode {
            Mode::Rest => match self.rest {
                Rest::Sit => Stance::Sit,
                Rest::PlayDead => Stance::Lie,
                Rest::Feed => Stance::Kneel,
                Rest::Wander if self.moving() => Stance::Walk,
                _ => Stance::Stand,
            },
            Mode::Search => Stance::Walk,
            Mode::Chase if self.speed_now > 2.6 => Stance::Run,
            Mode::Chase if self.moving() => Stance::Walk,
            Mode::Chase => Stance::Stand,
            Mode::Attack => Stance::Attack,
            Mode::Leap if self.timer > 0.45 => Stance::Attack,
            Mode::Leap => Stance::Kneel,
            Mode::Stagger => Stance::Reel,
            Mode::Down | Mode::Rising | Mode::Dead => Stance::Stand,
        };
        if (self.kind == Kind::Crawler || self.wounds.crippled())
            && !matches!(self.mode, Mode::Down | Mode::Dead)
        {
            stance = Stance::Crawl;
        }
        let mut pose = Pose::new(at, self.yaw, stance);
        pose.phase = self.phase;
        pose.fall = match self.mode {
            // Slow to give way, then dropping.
            Mode::Down => (self.timer * 2.2).min(1.0).powi(2),
            Mode::Dead => (self.timer * 2.2)
                .min(1.0)
                .powi(2)
                .max(f32::from(self.rest == Rest::PlayDead && !self.awake)),
            Mode::Rising => 1.0 - (self.timer / 1.3).min(1.0),
            _ => 0.0,
        };
        if pose.fall > 0.0 && stance == Stance::Crawl {
            pose.stance = Stance::Stand;
        }
        let stirring = self
            .wounds
            .down
            .is_some_and(|left| left < graft::RISE_WARNING);
        // The tells of one that only looks dead: a breath and a moving finger.
        let shamming = self.rest == Rest::PlayDead && self.mode == Mode::Rest;
        pose.twitch = if stirring {
            (self.timer * 31.0).sin()
        } else if shamming {
            (self.phase * 1.7).sin().max(0.0).powi(8)
        } else if self.mode == Mode::Down {
            (self.timer * 9.0).sin() * 0.3
        } else {
            (self.phase * 7.0 + self.seed as f32).sin().powi(9)
        };
        pose.variant = self.seed;
        pose.menace = self.threat();
        pose.flinch = self.flinch;
        pose.flinch_side = self.flinch_side;
        pose.act = match self.mode {
            Mode::Attack => (self.timer / strike_at(self.kind.spec().traits.boss) * 0.5).min(1.0),
            Mode::Leap => 0.45,
            _ => 0.0,
        };
        // Half of them pitch forward when they drop.
        pose.prone = self.seed % 2 == 1
            && self.rest != Rest::PlayDead
            && matches!(self.mode, Mode::Down | Mode::Dead | Mode::Rising);
        pose.head_gone = self.wounds.head_gone();
        pose.arm_gone = [self.wounds.arm_gone(0), self.wounds.arm_gone(1)];
        pose.leg_gone = [self.wounds.leg_gone(0), self.wounds.leg_gone(1)];
        pose.grafts = self.wounds.grafts.map(|g| g.map(|h| h > 0.0));
        // A downed host shows its parasite.
        if matches!(self.mode, Mode::Down | Mode::Rising) && pose.grafts[0].is_none() {
            pose.grafts[0] = Some(true);
        }
        pose
    }

    /// The body as it is now, for drawing and for bullets.
    pub fn body(&self) -> Vec<Segment> {
        if self.hidden() {
            return Vec::new();
        }
        if let Some(limp) = &self.ragdoll {
            let mut body = limp.segments();
            if self.mode == Mode::Down {
                // It stirs before it gets up.
                let left = self.wounds.down.unwrap_or(0.0);
                if left < graft::RISE_WARNING {
                    for (i, s) in body.iter_mut().enumerate() {
                        let j = Vec3::Y * ((self.timer * 31.0 + i as f32).sin().abs() * 0.035);
                        s.a += j;
                        s.b += j;
                    }
                }
            }
            if self.mode == Mode::Rising {
                // Drawn up from where it lay into its own shape again.
                let k = (self.timer / 1.4).clamp(0.0, 1.0);
                let posed = self.posed_body();
                if posed.len() == body.len() {
                    for (s, to) in body.iter_mut().zip(posed) {
                        s.a = s.a.lerp(to.a, k);
                        s.b = s.b.lerp(to.b, k);
                    }
                } else {
                    return posed;
                }
            }
            return body;
        }
        self.posed_body()
    }

    fn posed_body(&self) -> Vec<Segment> {
        let mut look = self.kind.look(self.seed);
        // Each time it rises it has changed.
        if self.wounds.stage >= 1 && look.plan == Plan::Upright {
            look.girth *= 1.0 + 0.1 * f32::from(self.wounds.stage);
            look.skin = crate::mesh::Skin::new(crate::texture::Tex::Flesh, [0.9, 0.6, 0.55])
                .gloss(0.7)
                .span(0.5);
        }
        if self.wounds.stage >= graft::MAX_STAGE {
            look.bloomed = true;
        }
        if self.kind == Kind::Warden {
            look.lurch = self.wounds.stage >= 1;
            look.bloomed = self.wounds.stage >= 2;
        }
        let mut pose = self.pose();
        if self.kind == Kind::PatientZero {
            let broken = self.wounds.grafts.iter().filter(|g| g.is_none()).count();
            look.bloomed = broken >= 1;
            if broken >= 2 {
                look.lurch = true;
                look.blades = true;
                look.scale *= 1.35;
                pose.twitch += (self.phase * 7.0).sin() * 0.6;
            }
        }
        body::skeleton(&look, &pose)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Level {
        Level::new(&["########", "#P.....#", "#......#", "#......#", "########"])
    }

    fn sense(pos: Point) -> Sense {
        Sense {
            pos,
            noise: 0.0,
            crouching: false,
            lit: false,
            aiming_at_it: false,
            safe: false,
        }
    }

    fn run(e: &mut Enemy, s: &Sense, l: &Level, secs: f32) -> Vec<Event> {
        let mut rng = fastrand::Rng::with_seed(1);
        let mut out = Vec::new();
        for _ in 0..(secs * 60.0) as usize {
            e.update(1.0 / 60.0, s, l, &mut rng, &mut out);
        }
        out
    }

    #[test]
    fn a_playing_dead_one_waits_until_you_are_close_and_has_a_tell() {
        let l = room();
        let at = l.center((5, 2));
        let mut e = Enemy::new(Kind::Patient, at, Rest::PlayDead, 3);
        run(&mut e, &sense(l.start), &l, 3.0);
        assert_eq!(e.mode, Mode::Rest);
        let mut moved = false;
        let first = e.body();
        for _ in 0..300 {
            run(&mut e, &sense(l.start), &l, 1.0 / 60.0);
            moved |= e
                .body()
                .iter()
                .zip(&first)
                .any(|(a, b)| a.a.distance(b.a) > 0.005);
        }
        assert!(moved);
        let events = run(&mut e, &sense((at.0 - 1.5, at.1)), &l, 0.1);
        assert!(events.contains(&Event::Notice));
    }

    #[test]
    fn it_chases_and_strikes() {
        let l = room();
        let mut e = Enemy::new(Kind::Runner, l.center((6, 2)), Rest::Stand, 0);
        e.wake();
        let events = run(&mut e, &sense(l.start), &l, 4.0);
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Strike(_) | Event::Grab(_))));
    }

    #[test]
    fn a_downed_one_stirs_before_it_rises() {
        let l = room();
        let mut rng = fastrand::Rng::with_seed(2);
        let mut e = Enemy::new(Kind::Patient, l.center((6, 2)), Rest::Stand, 0);
        while e.mode != Mode::Down {
            e.hit(Part::Torso, 30.0, 0.0, false, l.start, &mut rng);
        }
        let events = run(&mut e, &sense(l.start), &l, graft::RISE_MAX + 1.0);
        let stirs = events.iter().position(|&e| e == Event::Stirs);
        let rises = events.iter().position(|&e| e == Event::Rises);
        assert!(stirs < rises && stirs.is_some(), "{events:?}");
    }

    #[test]
    fn nothing_follows_into_a_safe_room() {
        let l = Level::new(&["########", "#P..D.$#", "########"]);
        let mut e = Enemy::new(Kind::Runner, l.center((2, 1)), Rest::Stand, 0);
        e.wake();
        let s = Sense {
            safe: true,
            ..sense(l.center((5, 1)))
        };
        let events = run(&mut e, &s, &l, 8.0);
        assert!(!events
            .iter()
            .any(|e| matches!(e, Event::Strike(_) | Event::Grab(_))));
        assert!(!l.is_safe(e.pos));
    }

    #[test]
    fn every_kind_has_a_body() {
        for kind in Kind::ALL {
            let e = Enemy::new(kind, (0.0, 0.0), Rest::Stand, 1);
            assert!(!e.body().is_empty(), "{kind:?}");
        }
    }
}
