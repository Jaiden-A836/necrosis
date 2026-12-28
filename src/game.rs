//! One run of the game: the player, everything in the chapter and what happens
//! between them. Knows nothing of windows or menus.

pub mod extras;
mod view;

use crate::audio::{Creature, Sfx, MURMURS};
use crate::body::Part;
use crate::body::Stance;
use crate::campaign::{Chapter, Theme, Trigger, CHAPTERS};
use crate::combat::{ray_capsule, Weapon, WEAPONS};
use crate::enemy::{Enemy, Event, Kind, Mode, Rest, Sense};
use crate::gore::Gore;
use crate::graft::Outcome;
use crate::inventory::{Inventory, Item};
use crate::level::{ahead, dist, heading, Aabb, Level, Point, CELL};
use crate::mesh::Mesh;
use crate::player::{Controls, Player, MAX_HEALTH, RADIUS};
use crate::save::Checkpoint;
use crate::scene::{self, Fitting};
use crate::story::{Cue, Ending, Flags, Scene, SceneId};
use crate::synth::Surface;
use crate::texture::Tex;
use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// Seconds allowed to get out at the very end.
/// How much wider a shot scatters without aiming.
const HIP_SPREAD: f32 = 2.0;
/// Seconds a knife swing lasts, and when in it the blade lands.
pub const SWING_SECS: f32 = 0.4;
const CONTACT_SECS: f32 = 0.13;
pub const KICK_SECS: f32 = 0.45;
pub const TOSS_SECS: f32 = 0.4;
const ESCAPE_SECS: f32 = 75.0;

/// What the player is asking for this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Commands {
    pub forward: f32,
    pub strafe: f32,
    pub run: bool,
    pub crouch: bool,
    pub aim: bool,
    /// Turn, in radians.
    pub turn: (f32, f32),
    /// The trigger was pulled this frame.
    pub fire: bool,
    /// A quick cut with the knife, whatever is in hand.
    pub knife: bool,
    /// The trigger is held.
    pub firing: bool,
    pub reload: bool,
    pub interact: bool,
    pub flashlight: bool,
    pub crouch_toggle: bool,
    pub quick_turn: bool,
    /// Index into `combat::WEAPONS`.
    pub weapon: Option<usize>,
    pub firebomb: bool,
    pub flash: bool,
    pub heal: bool,
    /// An answer to the question on screen.
    pub answer: Option<usize>,
    pub skip: bool,
    pub advance: bool,
}

/// Something the game asks of whoever is running it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Sfx(Sfx, f32),
    Cry(usize, f32),
    ReadFile(usize),
    OpenBox,
    OpenSafe,
    /// A save point was used.
    Save,
    Died,
    ChapterDone,
    Ended(Ending),
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub at: Point,
    pub item: Item,
    pub count: u32,
    pub taken: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Grab {
    pub enemy: usize,
    pub damage: f32,
    /// Presses made toward breaking free.
    pub struggle: u32,
    pub time: f32,
}

pub const STRUGGLE: u32 = 6;

#[derive(Clone, Copy, Debug)]
struct Thrown {
    at: Vec3,
    speed: Vec3,
    fire: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Fire {
    pub at: Point,
    pub time: f32,
}

pub struct Game {
    /// Index into `campaign::CHAPTERS`; meaningless during the prologue.
    pub chapter: usize,
    pub prologue: bool,
    pub level: Level,
    pub theme: Theme,
    pub fixed: Arc<Mesh>,
    pub fittings: Vec<Fitting>,
    pub player: Player,
    pub inventory: Inventory,
    pub weapon: Weapon,
    pub loaded: [u32; 5],
    pub upgrades: [u32; 5],
    pub keys: [bool; 3],
    pub enemies: Vec<Enemy>,
    pub gore: Gore,
    pub items: Vec<Placed>,
    /// Where each of the chapter's files lies.
    pub papers: Vec<Point>,
    pub read: Vec<usize>,
    pub triggers: Vec<(Point, Trigger, bool)>,
    pub flags: Flags,
    pub scene: Option<Scene>,
    /// Where the player stood and faced when the scene began.
    pub anchor: (Point, f32),
    pub out: Vec<Out>,
    pub rng: fastrand::Rng,
    pub time: f32,
    pub seconds: f32,
    pub message: Option<(String, f32)>,
    pub cooldown: f32,
    pub reloading: f32,
    pub recoil: f32,
    pub muzzle: f32,
    pub swing: f32,
    /// Alternates the knife between a slash from each side.
    pub backhand: bool,
    /// Seconds until a swing already begun reaches the flesh.
    stab: Option<f32>,
    /// How hard the view is being jolted, 0 to 1.
    pub shake: f32,
    /// Seconds left of the mark that says a blow landed, and whether it felled.
    pub marker: f32,
    pub felled: bool,
    /// Seconds left of blood flung into your face.
    pub face_blood: f32,
    spores: f32,
    /// Seconds left of a kick, or of a stomp on something lying there.
    pub kick: f32,
    pub stomp: bool,
    /// Seconds left of the left arm throwing something.
    pub toss: f32,
    pub grab: Option<Grab>,
    pub fires: Vec<Fire>,
    thrown: Vec<Thrown>,
    /// Seconds left to get out.
    pub escape: Option<f32>,
    pub assisted: bool,
    /// The way out has been taken and the closing scene is running.
    leaving: bool,
    finished: bool,
    boss_down: bool,
    /// Where the crashed ambulance lies, after the prologue's ride.
    pub wreck: Option<Point>,
    pub windows: Vec<extras::Window>,
    pub strongbox: Option<extras::Strongbox>,
    pub dying: Option<extras::Dying>,
    unlocked: Vec<usize>,
    /// Seconds until the hunter finds you again.
    warden_wait: Option<f32>,
    ally_wait: f32,
    pub head_bob: bool,
    /// Whether the weapon is shown.
    pub hands: bool,
    /// How close the nearest unseen Graft is, 0 to 1.
    pub pulse: f32,
}

const PROLOGUE_GRID: &[&str] = &[
    "#########################",
    "#,,,,,,,,,,,,,,,,,,,,,,,#",
    "#P,,,,,,,,,,,,,,,,,,,,,X#",
    "#,,,,,,,,,,,,,,,,,,,,,,,#",
    "#########################",
];

fn night() -> Theme {
    Theme {
        gore: 0.1,
        fog: [0.006, 0.008, 0.016],
        thickness: 0.06,
        ambient: [0.030, 0.038, 0.062],
        lamp: [1.0, 0.62, 0.28],
        grade: [0.92, 0.98, 1.10],
        surface: Surface::Earth,
        ..CHAPTERS[0].theme
    }
}

/// What a run carries from one chapter to the next.
pub fn fresh(assisted: bool) -> Checkpoint {
    let mut inventory = Inventory::new();
    inventory.add(Item::Pistol, 1);
    inventory.add(Item::PistolAmmo, 14);
    inventory.add(Item::Herb, 1);
    Checkpoint {
        health: MAX_HEALTH,
        inventory,
        weapon: 1,
        loaded: [0, 9, 0, 0, 0],
        assisted,
        ..Checkpoint::default()
    }
}

impl Game {
    fn empty(level: Level, theme: Theme, carry: &Checkpoint) -> Self {
        let fixed = Arc::new(scene::build(&level, &theme));
        let fittings = scene::fittings(&level);
        let mut player = Player::new(level.start);
        player.yaw = level.open_heading(level.start);
        player.health = carry.health.clamp(1.0, MAX_HEALTH);
        player.flashlight = true;
        Game {
            chapter: carry.chapter.min(CHAPTERS.len() - 1),
            prologue: false,
            level,
            theme,
            fixed,
            fittings,
            player,
            inventory: carry.inventory.clone(),
            weapon: WEAPONS[carry.weapon % WEAPONS.len()],
            loaded: carry.loaded,
            upgrades: carry.upgrades,
            keys: [false; 3],
            enemies: Vec::new(),
            gore: Gore::default(),
            items: Vec::new(),
            papers: Vec::new(),
            read: Vec::new(),
            triggers: Vec::new(),
            flags: carry.flags,
            scene: None,
            anchor: ((0.0, 0.0), 0.0),
            out: Vec::new(),
            rng: fastrand::Rng::with_seed(0x6e6563 + carry.chapter as u64),
            time: 0.0,
            seconds: carry.seconds,
            message: None,
            cooldown: 0.0,
            reloading: 0.0,
            recoil: 0.0,
            muzzle: 0.0,
            swing: 0.0,
            backhand: false,
            stab: None,
            shake: 0.0,
            marker: 0.0,
            felled: false,
            face_blood: 0.0,
            spores: 0.0,
            kick: 0.0,
            stomp: false,
            toss: 0.0,
            grab: None,
            fires: Vec::new(),
            thrown: Vec::new(),
            escape: None,
            assisted: carry.assisted,
            leaving: false,
            finished: false,
            boss_down: false,
            wreck: None,
            windows: Vec::new(),
            strongbox: None,
            dying: None,
            unlocked: Vec::new(),
            warden_wait: None,
            ally_wait: 6.0,
            head_bob: true,
            hands: true,
            pulse: 0.0,
        }
    }

    /// The drive to the hospital.
    pub fn prologue(assisted: bool) -> Self {
        let mut g = Game::empty(Level::new(PROLOGUE_GRID), night(), &fresh(assisted));
        g.prologue = true;
        g.player.yaw = FRAC_PI_2;
        g.player.flashlight = false;
        g.play(SceneId::Prologue);
        g
    }

    /// The start of a chapter, carrying over what `carry` holds.
    pub fn enter(carry: &Checkpoint) -> Self {
        let index = carry.chapter.min(CHAPTERS.len() - 1);
        let c: &Chapter = CHAPTERS[index];
        let mut g = Game::empty(Level::new(c.grid), c.theme, carry);
        g.player.health = g.player.health.max(60.0);
        g.populate(c);
        if let Some(id) = c.opening {
            g.play(id);
        }
        g.consequences();
        g
    }

    fn populate(&mut self, c: &Chapter) {
        let (mut foe, mut item, mut file, mut event) = (0, 0, 0, 0);
        for m in self.level.markers.clone() {
            match m.sign {
                b'e' => {
                    let (kind, rest) = c.foes[foe];
                    let mut e = Enemy::new(kind, m.at, rest, foe as u32 * 7 + self.chapter as u32);
                    e.yaw = self.level.open_heading(m.at);
                    if rest == Rest::Dormant {
                        e.yaw = (e.yaw + PI).rem_euclid(TAU);
                    }
                    self.enemies.push(e);
                    foe += 1;
                }
                b'i' => {
                    let (it, n) = c.items[item];
                    self.place_item(m.at, it, n);
                    item += 1;
                }
                b'n' => {
                    self.papers.push(m.at);
                    file += 1;
                }
                b't' => {
                    self.triggers.push((m.at, c.events[event], false));
                    event += 1;
                }
                b'a' | b'c' | b'j' => {
                    // A key is picked up like anything else; see `take_keys`.
                }
                _ => {}
            }
        }
        debug_assert_eq!(file, c.files.len());
        self.place_fittings();
    }

    fn place_item(&mut self, at: Point, item: Item, count: u32) {
        let count = if self.assisted && !item.weapon() && item != Item::Pouch {
            (count * 3).div_ceil(2)
        } else {
            count
        };
        self.items.push(Placed {
            at,
            item,
            count,
            taken: false,
        });
    }

    /// What earlier choices bring about in this chapter.
    fn consequences(&mut self) {
        let start = self.level.start;
        let exit = self.level.exit;
        let far = |g: &mut Game| g.level.random_point(&mut g.rng, exit, start);
        match self.chapter {
            1 if !self.flags.opened_door => {
                let at = far(self);
                self.enemies
                    .push(Enemy::new(Kind::Patient, at, Rest::Wander, 99));
            }
            4 => self.warden_wait = Some(50.0),
            5 => {
                self.warden_wait = Some(40.0);
                if self.flags.gave_blood {
                    self.inventory.add(Item::MagnumAmmo, 6);
                    self.inventory.add(Item::Shells, 8);
                } else {
                    for seed in 0..2 {
                        let at = far(self);
                        self.enemies
                            .push(Enemy::new(Kind::Runner, at, Rest::Wander, seed));
                    }
                }
                if !self.flags.kept_dose {
                    for e in &mut self.enemies {
                        if e.kind == Kind::PatientZero {
                            e.wounds.grafts[2] = Some(0.0);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Rebuilds a chapter as it was when `c` was taken.
    pub fn load(c: &Checkpoint) -> Self {
        let mut g = Game::enter(c);
        // A save made mid-chapter has a place to stand; a chapter start does not.
        if c.pos != (0.0, 0.0) {
            g.scene = None;
            g.player.pos = c.pos;
            g.player.yaw = c.yaw;
            g.player.health = c.health.clamp(1.0, MAX_HEALTH);
            g.inventory = c.inventory.clone();
        }
        g.keys = c.keys;
        g.boss_down = c.killed.iter().any(|&i| {
            g.enemies
                .get(i)
                .is_some_and(|e| Some(e.kind) == g.info().boss)
        });
        g.read = c.files.clone();
        g.unlocked = c.unlocked.clone();
        for &i in &c.unlocked {
            if let Some(d) = g.level.doors.get_mut(i) {
                d.lock = None;
            }
        }
        for &i in &c.taken {
            if let Some(it) = g.items.get_mut(i) {
                it.taken = true;
            }
        }
        for (window, &pane) in g.windows.iter_mut().zip(&c.windows) {
            window.pane = match pane {
                1 => extras::Pane::Boarded,
                2 => extras::Pane::Broken,
                _ => extras::Pane::Whole,
            };
        }
        if let Some(s) = &mut g.strongbox {
            s.open = c.safe_open;
        }
        for &i in &c.killed {
            if let Some(e) = g.enemies.get_mut(i) {
                e.finish();
            }
        }
        for &i in &c.events {
            if let Some(t) = g.triggers.get_mut(i) {
                t.2 = true;
            }
        }
        g
    }

    /// Where the run stands now.
    pub fn checkpoint(&self) -> Checkpoint {
        let list = |flags: Vec<bool>| {
            flags
                .into_iter()
                .enumerate()
                .filter_map(|(i, f)| f.then_some(i))
                .collect()
        };
        Checkpoint {
            chapter: self.chapter,
            pos: self.player.pos,
            yaw: self.player.yaw,
            health: self.player.health,
            inventory: self.inventory.clone(),
            weapon: WEAPONS.iter().position(|&w| w == self.weapon).unwrap_or(0),
            loaded: self.loaded,
            upgrades: self.upgrades,
            keys: self.keys,
            unlocked: self.unlocked.clone(),
            taken: list(self.items.iter().map(|i| i.taken).collect()),
            killed: list(self.enemies.iter().map(|e| !e.alive()).collect()),
            events: list(self.triggers.iter().map(|t| t.2).collect()),
            files: self.read.clone(),
            flags: self.flags,
            assisted: self.assisted,
            seconds: self.seconds,
            windows: self.windows.iter().map(|w| w.pane as u8).collect(),
            safe_open: self.strongbox.is_some_and(|s| s.open),
        }
    }

    /// The start of the chapter after this one.
    pub fn next_chapter(&self) -> Checkpoint {
        let mut c = self.checkpoint();
        c.chapter = if self.prologue {
            0
        } else {
            (self.chapter + 1).min(CHAPTERS.len() - 1)
        };
        c.pos = (0.0, 0.0);
        c.keys = [false; 3];
        c.unlocked.clear();
        c.taken.clear();
        c.killed.clear();
        c.events.clear();
        c.files.clear();
        c.windows.clear();
        c.safe_open = false;
        c
    }

    pub fn info(&self) -> &'static Chapter {
        CHAPTERS[self.chapter]
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), 3.2));
    }

    fn sfx(&mut self, s: Sfx, volume: f32) {
        self.out.push(Out::Sfx(s, volume));
    }

    pub fn play(&mut self, id: SceneId) {
        self.anchor = (self.player.pos, self.player.yaw);
        self.scene = Some(Scene::new(id));
    }

    /// The direction the player looks.
    pub fn forward(&self) -> Vec3 {
        let (ys, yc) = self.player.yaw.sin_cos();
        let (ps, pc) = self.player.pitch.sin_cos();
        Vec3::new(ys * pc, ps, -yc * pc)
    }

    pub fn eye(&self) -> Vec3 {
        Vec3::new(self.player.pos.0, self.player.eye, self.player.pos.1)
    }

    pub fn owns(&self, w: Weapon) -> bool {
        w.item().is_none_or(|i| self.inventory.has(i))
    }

    /// Spare rounds for the weapon in hand.
    pub fn reserve(&self) -> u32 {
        self.specs().ammo.map_or(0, |a| self.inventory.count(a))
    }

    pub fn specs(&self) -> crate::combat::Specs {
        self.weapon.specs(self.upgrades[self.weapon as usize])
    }

    fn scene_step(&mut self, dt: f32, c: &Commands) {
        let Some(mut scene) = self.scene.take() else {
            return;
        };
        let mut cues = Vec::new();
        if let Some(a) = c.answer {
            scene.answer(a, &mut self.flags, &mut cues);
        } else if c.skip {
            scene.skip(&mut self.flags, &mut cues);
        } else if c.advance {
            scene.hurry();
        }
        scene.update(dt, &mut self.flags, &mut cues);
        // Look at whoever is speaking, or else whoever is closest.
        let speaker = scene.line.map(|(who, ..)| who);
        let watched = scene
            .actors
            .iter()
            .find(|a| Some(a.who) == speaker)
            .or_else(|| {
                scene
                    .actors
                    .iter()
                    .min_by(|a, b| a.ahead.total_cmp(&b.ahead))
            });
        let eye = if scene.fallen { 0.45 } else { self.player.eye };
        let toward = watched.map_or(0.0, |a| {
            let head = match a.stance {
                Stance::Lie | Stance::Crawl => 0.2,
                Stance::Sit => 0.75,
                Stance::Kneel => 0.95,
                _ => 1.45,
            };
            ((head - eye) / a.ahead.max(1.0)).clamp(-0.5, 0.35)
        });
        scene.tilt += (toward - scene.tilt) * (dt * 3.0).min(1.0);
        if self.prologue && self.wreck.is_none() && !scene.driving && scene.age > 1.0 {
            self.crash();
        }
        for cue in cues {
            match cue {
                Cue::Speak(who, _) => self.sfx(MURMURS[who.voice()], 0.9),
                Cue::Shot => {
                    self.muzzle = 0.08;
                    self.sfx(Sfx::Pistol, 0.9);
                }
                Cue::Crash => self.sfx(Sfx::Crash, 1.0),
                Cue::Scare => self.sfx(Sfx::Scare, 0.8),
                Cue::Wound(who) => {
                    if let Some(a) = scene.actors.iter().find(|a| a.who == who) {
                        let at = self.actor_spot(a.ahead, a.side);
                        let chest = Vec3::new(at.0, 0.9, at.1);
                        let to_eye = (self.eye() - chest).normalize_or_zero();
                        self.gore.spray(chest, to_eye * 0.6, 40);
                        self.gore.pool(at, 0.9);
                    }
                    self.sfx(Sfx::Tear, 0.8);
                }
                Cue::Chose(..) => self.sfx(Sfx::Switch, 0.6),
            }
        }
        if scene.done() {
            self.after_scene(scene.id);
        } else {
            self.scene = Some(scene);
        }
    }

    /// The ride ends further up the road, with the ambulance on the kerb.
    fn crash(&mut self) {
        let room = (PROLOGUE_GRID[0].len() - 8) as f32 * CELL;
        self.player.pos.0 += room;
        self.anchor = (self.player.pos, self.player.yaw);
        let at = (self.player.pos.0 + 7.5, self.player.pos.1 - 2.4);
        self.wreck = Some(at);
        self.level.clutter.push(Aabb::around(at, 2.6, 1.3));
    }

    pub fn actor_spot(&self, fore: f32, side: f32) -> Point {
        let (from, yaw) = self.anchor;
        self.level
            .collide(ahead(ahead(from, yaw, fore), yaw + FRAC_PI_2, side), 0.3)
    }

    fn after_scene(&mut self, id: SceneId) {
        match id {
            SceneId::Prologue => self.out.push(Out::ChapterDone),
            SceneId::TrappedMan if self.flags.opened_door => {
                let at = self.anchor.0;
                self.place_item(at, Item::PistolAmmo, 12);
                self.place_item((at.0 + 0.6, at.1), Item::FirstAid, 1);
                self.say("Bram leaves supplies by the door.");
            }
            SceneId::Warden => {
                for e in &mut self.enemies {
                    if e.kind == Kind::Warden {
                        e.rest = Rest::Stand;
                        e.wake();
                    }
                }
            }
            SceneId::Last => {
                if self.flags.carried_cure {
                    self.escape = Some(ESCAPE_SECS);
                    self.say("The Root is collapsing. Get back to the stairs.");
                } else {
                    self.end(Ending::of(&self.flags));
                }
            }
            _ => {}
        }
        if self.leaving {
            self.leaving = false;
            self.out.push(Out::ChapterDone);
        }
    }

    fn end(&mut self, ending: Ending) {
        if !self.finished {
            self.finished = true;
            self.out.push(Out::Ended(ending));
        }
    }

    /// One frame. Everything it wants done is left in `out`.
    pub fn step(&mut self, dt: f32, c: Commands) {
        self.time += dt;
        self.message = self
            .message
            .take()
            .and_then(|(t, left)| (left > dt).then_some((t, left - dt)));
        self.muzzle = (self.muzzle - dt).max(0.0);
        self.swing = (self.swing - dt).max(0.0);
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.marker = (self.marker - dt).max(0.0);
        self.face_blood = (self.face_blood - dt).max(0.0);
        self.kick = (self.kick - dt).max(0.0);
        self.toss = (self.toss - dt).max(0.0);
        self.recoil = (self.recoil - dt * 5.0).max(0.0);
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.player.look(c.turn.0, c.turn.1);
        self.level.update(dt);
        self.gore.update(dt, &self.level);
        if self.scene.is_some() {
            self.scene_step(dt, &c);
            return;
        }
        if self.finished {
            return;
        }
        self.seconds += dt;
        if self.player.health <= 0.0 {
            return;
        }
        self.controls(dt, &c);
        self.weapons(dt, &c);
        self.thrown_step(dt);
        self.enemies_step(dt);
        self.world_step(dt);
        self.windows_step(dt);
        self.ambient_step(dt);
        if self.player.health <= 0.0 {
            self.begin_death();
            self.gore
                .spray(self.eye() + self.forward() * 0.4, Vec3::Y, 60);
            self.gore.pool(self.player.pos, 1.6);
            self.grab = None;
            self.sfx(Sfx::Tear, 1.0);
            self.out.push(Out::Died);
        }
    }

    fn controls(&mut self, dt: f32, c: &Commands) {
        if c.flashlight {
            self.player.flashlight = !self.player.flashlight;
            self.sfx(Sfx::FlashlightClick, 0.6);
        }
        if c.crouch_toggle {
            self.player.crouch_toggled = !self.player.crouch_toggled;
        }
        if c.quick_turn {
            self.player.look(PI, 0.0);
        }
        if let Some(mut grab) = self.grab.take() {
            self.struggle(dt, c, &mut grab);
            return;
        }
        let controls = Controls {
            forward: c.forward,
            strafe: c.strafe,
            run: c.run,
            crouch: c.crouch,
            aim: c.aim,
        };
        let before = self.player.pos;
        self.player.update(dt, controls, &self.level);
        // Bodies are solid too.
        let mut pos = self.player.pos;
        for e in self
            .enemies
            .iter()
            .filter(|e| e.alive() && !e.down() && !e.hidden())
        {
            let r = RADIUS + e.kind.spec().radius * 0.7;
            let d = dist(pos, e.pos);
            if d < r && d > 1e-3 {
                pos = (
                    e.pos.0 + (pos.0 - e.pos.0) / d * r,
                    e.pos.1 + (pos.1 - e.pos.1) / d * r,
                );
            }
        }
        if pos != self.player.pos {
            pos = self.level.collide(pos, RADIUS);
            self.player.pos = if self.level.open(self.level.cell(pos)) {
                pos
            } else {
                before
            };
        }
        if c.heal {
            self.quick_heal();
        }
        if c.interact {
            self.interact();
        }
        if c.firebomb {
            self.throw(true);
        }
        if c.flash {
            self.throw(false);
        }
    }

    fn struggle(&mut self, dt: f32, c: &Commands, grab: &mut Grab) {
        let alive = self
            .enemies
            .get(grab.enemy)
            .is_some_and(|e| e.alive() && !e.down());
        if !alive {
            return;
        }
        grab.time += dt;
        let mut free = false;
        // A quick blade ends it at once.
        if (c.fire || c.knife) && grab.time < 0.6 {
            let from = self.player.pos;
            let e = &mut self.enemies[grab.enemy];
            e.hit(Part::Torso, 30.0, 60.0, false, from, &mut self.rng);
            let at = self.eye() + self.forward() * 0.6 - Vec3::Y * 0.2;
            self.gore
                .spray(at, -self.forward() * 0.4 + Vec3::Y * 0.3, 40);
            self.face_blood = 1.4;
            self.shake = 0.7;
            self.swing = SWING_SECS;
            self.sfx(Sfx::Stab, 1.0);
            free = true;
        }
        if c.interact || c.fire {
            grab.struggle += 1;
        }
        if grab.struggle >= STRUGGLE {
            free = true;
        }
        if (grab.time - dt) % 1.0 > grab.time % 1.0 {
            self.hurt(grab.damage * 0.45);
        }
        if free {
            self.enemies[grab.enemy].flash(1.0);
            self.sfx(Sfx::Impact, 0.8);
        } else {
            self.grab = Some(*grab);
        }
    }

    pub fn hurt(&mut self, amount: f32) {
        let k = if self.assisted { 0.6 } else { 1.0 };
        self.player.damage(amount * k);
        self.shake = self.shake.max((0.3 + amount / 40.0).min(1.0));
        self.face_blood = self.face_blood.max(1.2);
        self.sfx(Sfx::Gasp, 0.8);
        let at = self.player.pos;
        self.gore.pool(at, 0.3);
    }

    fn quick_heal(&mut self) {
        if self.player.health >= MAX_HEALTH {
            self.say("I don't need it yet.");
            return;
        }
        let order = [
            Item::Herb,
            Item::DoubleHerb,
            Item::Antiseptic,
            Item::FirstAid,
        ];
        let lost = MAX_HEALTH - self.player.health;
        let choice = order
            .into_iter()
            .filter(|&i| self.inventory.has(i))
            .find(|i| i.healing().unwrap_or(0.0) >= lost)
            .or_else(|| order.into_iter().rev().find(|&i| self.inventory.has(i)));
        match choice {
            Some(item) => self.use_item(item),
            None => self.say("Nothing to patch myself up with."),
        }
    }

    /// Uses a healing item or a box of parts from the case.
    pub fn use_item(&mut self, item: Item) {
        if let Some(heal) = item.healing() {
            if self.player.health < MAX_HEALTH && self.inventory.take(item, 1) {
                self.player.heal(heal);
                self.sfx(Sfx::Pickup, 0.6);
                self.say(format!("Used {}.", item.name()));
            }
        } else if item == Item::Parts {
            let w = self.weapon;
            if w == Weapon::Knife || self.upgrades[w as usize] >= 2 {
                self.say("Nothing here to improve. Hold the gun you want to work on.");
            } else if self.inventory.take(item, 1) {
                self.upgrades[w as usize] += 1;
                self.sfx(Sfx::Reload, 0.8);
                self.say(format!("{} improved.", w.name()));
            }
        }
    }

    fn start_reload(&mut self) {
        let s = self.specs();
        let Some(ammo) = s.ammo else { return };
        let i = self.weapon as usize;
        if self.reloading <= 0.0 && self.loaded[i] < s.clip && self.inventory.has(ammo) {
            self.reloading = s.reload;
            self.sfx(Sfx::Reload, 0.8);
        }
    }

    fn weapons(&mut self, dt: f32, c: &Commands) {
        if self.grab.is_some() {
            return;
        }
        if let Some(i) = c.weapon {
            let w = WEAPONS[i % WEAPONS.len()];
            if w != self.weapon && self.owns(w) {
                self.weapon = w;
                self.reloading = 0.0;
                self.cooldown = 0.35;
                self.sfx(Sfx::Switch, 0.5);
            }
        }
        if !self.owns(self.weapon) {
            self.weapon = Weapon::Knife;
        }
        let s = self.specs();
        let i = self.weapon as usize;
        if self.reloading > 0.0 {
            self.reloading -= dt;
            if self.reloading <= 0.0 {
                if let Some(ammo) = s.ammo {
                    let n = (s.clip - self.loaded[i].min(s.clip)).min(self.inventory.count(ammo));
                    if n > 0 && self.inventory.take(ammo, n) {
                        self.loaded[i] += n;
                    }
                }
            }
            return;
        }
        if let Some(left) = self.stab {
            let left = left - dt;
            self.stab = (left > 0.0).then_some(left);
            if left <= 0.0 {
                self.cut();
            }
        }
        if c.knife && self.cooldown <= 0.0 {
            // Drops whatever reload was under way.
            self.reloading = 0.0;
            self.slash();
            return;
        }
        if c.reload {
            self.start_reload();
            return;
        }
        let pull = c.fire || self.weapon == Weapon::Flamer && c.firing;
        if !pull || self.cooldown > 0.0 {
            return;
        }
        if self.weapon == Weapon::Knife {
            self.slash();
            return;
        }
        if self.loaded[i] == 0 {
            self.sfx(Sfx::Empty, 0.7);
            self.cooldown = 0.25;
            self.start_reload();
            return;
        }
        self.loaded[i] -= 1;
        // From the hip the shot still goes, only wilder.
        self.fire(if c.aim { 1.0 } else { HIP_SPREAD });
    }

    fn fire(&mut self, sway: f32) {
        let s = self.specs();
        self.cooldown = s.cycle;
        self.muzzle = 0.07;
        self.recoil = (self.recoil + s.kick * 6.0).min(1.0);
        let sound = match self.weapon {
            Weapon::Shotgun => Sfx::Shotgun,
            Weapon::Magnum => Sfx::Magnum,
            Weapon::Flamer => Sfx::Flame,
            _ => Sfx::Pistol,
        };
        self.sfx(sound, 1.0);
        self.shake = self.shake.max(s.kick * 3.0);
        let right = self.forward().cross(Vec3::Y).normalize_or(Vec3::X);
        let muzzle = self.eye() + self.forward() * 0.55 + right * 0.1 - Vec3::Y * 0.1;
        if self.weapon != Weapon::Flamer {
            self.gore.smoke(muzzle, self.forward(), 3);
        }
        if matches!(self.weapon, Weapon::Pistol | Weapon::Shotgun) {
            let breech = self.eye() + self.forward() * 0.4 + right * 0.16 - Vec3::Y * 0.12;
            self.gore
                .casing(breech, right, self.weapon == Weapon::Shotgun);
        }
        self.player.racket = self.player.racket.max(s.noise);
        let at = self.player.pos;
        for e in &mut self.enemies {
            if dist(e.pos, at) < e.kind.spec().hearing * s.noise * 1.4 {
                e.hear(at);
            }
        }
        let eye = self.eye();
        let forward = self.forward();
        for _ in 0..s.pellets {
            let jitter = Vec3::new(
                self.rng.f32() - 0.5,
                self.rng.f32() - 0.5,
                self.rng.f32() - 0.5,
            );
            let dir = (forward + jitter * (s.spread * sway + 0.008 * (sway - 1.0)) * 2.0)
                .normalize_or(forward);
            if self.weapon == Weapon::Flamer {
                let tip = eye + dir * 0.6 - Vec3::Y * 0.15;
                self.gore.flames(tip, dir * 1.6, 7);
            }
            self.shot(eye, dir, s.damage, s.stopping, s.range);
        }
        // The kick is felt after the shot has gone.
        let drift = (self.rng.f32() - 0.5) * s.kick * 0.5;
        self.player.look(drift, s.kick);
    }

    /// The first body a ray meets: which, where on it and how far.
    pub fn aim(&self, from: Vec3, dir: Vec3, range: f32) -> Option<(usize, Part, f32)> {
        let end = from + dir * range;
        let wall = self
            .level
            .first_wall((from.x, from.z), (end.x, end.z))
            .map_or(range, |t| t * range);
        let mut best: Option<(usize, Part, f32, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if !e.alive() || dist(e.pos, (from.x, from.z)) > range + 2.0 {
                continue;
            }
            for seg in e.body() {
                let graft = matches!(seg.part, Part::Graft(_));
                let radius = seg.ra.max(seg.rb) * if graft { 1.3 } else { 1.0 };
                let Some(t) = ray_capsule(from, dir, seg.a, seg.b, radius) else {
                    continue;
                };
                // A growth wins over the flesh it sits on.
                let rank = if graft { t - 0.3 } else { t };
                if t < wall && best.is_none_or(|b| rank < b.3) {
                    best = Some((i, seg.part, t, rank));
                }
            }
        }
        best.map(|(i, part, t, _)| (i, part, t))
    }

    fn shot(&mut self, from: Vec3, dir: Vec3, damage: f32, stopping: f32, range: f32) {
        match self.aim(from, dir, range) {
            Some((i, part, t)) => {
                let at = from + dir * t;
                if self.weapon == Weapon::Flamer {
                    let outcome = self.enemies[i].burn(damage, &mut self.rng);
                    self.gore.flames(at, Vec3::Y * 0.4, 4);
                    self.settle(i, outcome);
                } else {
                    let damage = if self.assisted { damage * 1.25 } else { damage };
                    // Close blasts and big rounds tear a Graft out at once.
                    let heavy = self.weapon == Weapon::Magnum;
                    self.strike(i, part, at, dir, damage, stopping, heavy);
                }
            }
            None => {
                let end = from + dir * range;
                if let Some(t) = self.level.first_wall((from.x, from.z), (end.x, end.z)) {
                    let at = from + dir * (t * range - 0.05);
                    if (0.0..3.2).contains(&at.y) && self.weapon != Weapon::Flamer {
                        self.gore.impact_wall(&self.level, at, dir);
                    }
                }
            }
        }
    }

    /// Lands a hit and shows what it did.
    #[allow(clippy::too_many_arguments)]
    fn strike(
        &mut self,
        i: usize,
        part: Part,
        at: Vec3,
        dir: Vec3,
        damage: f32,
        stopping: f32,
        heavy: bool,
    ) {
        let segments = self.enemies[i].body();
        let severed = |e: &Enemy| {
            let w = &e.wounds;
            [
                w.head_gone(),
                w.arm_gone(0),
                w.arm_gone(1),
                w.leg_gone(0),
                w.leg_gone(1),
            ]
        };
        let grafts = |e: &Enemy| {
            e.wounds
                .grafts
                .iter()
                .flatten()
                .filter(|&&h| h > 0.0)
                .count()
        };
        let (before, had) = (severed(&self.enemies[i]), grafts(&self.enemies[i]));
        let from = self.player.pos;
        let outcome = self.enemies[i].hit(part, damage, stopping, heavy, from, &mut self.rng);
        let amount = (damage * 1.2) as usize + 14;
        self.gore.spray(at, dir, amount);
        // Some of it comes back toward whoever did it.
        self.gore.spray(at, -dir * 0.3, amount / 5);
        self.gore.flash(at - dir * 0.1);
        self.gore.splash_wall(&self.level, at, dir);
        self.gore.splash_floor(&self.level, at, dir);
        self.react_to_blow(i, dir, stopping);
        self.marker = 0.18;
        self.felled = matches!(outcome, Outcome::Down | Outcome::Dead);
        if dist(self.enemies[i].pos, self.player.pos) < 1.7 {
            self.face_blood = self.face_blood.max(0.9);
        }
        self.sfx(Sfx::Impact, 0.7);
        let after = severed(&self.enemies[i]);
        let parts = [
            Part::Head,
            Part::Arm(0),
            Part::Arm(1),
            Part::Leg(0),
            Part::Leg(1),
        ];
        for k in 0..5 {
            if after[k] && !before[k] {
                if let Some(seg) = segments.iter().find(|s| s.part == parts[k]) {
                    let centre = (seg.a + seg.b) * 0.5;
                    let half = (seg.a.distance(seg.b) * 0.5).max(seg.ra);
                    self.gore
                        .sever(centre, dir, half, seg.ra.max(seg.rb), seg.skin);
                    self.gore.chunks(centre, dir, 10);
                    self.gore.spray(centre, Vec3::Y, 50);
                    self.shake = self.shake.max(0.4);
                    self.sfx(Sfx::Tear, 0.9);
                }
            }
        }
        if grafts(&self.enemies[i]) < had {
            self.gore.chunks(at, dir, 12);
            self.sfx(Sfx::Tear, 1.0);
        }
        self.settle(i, outcome);
    }

    /// The body jerks, is shoved and hangs for an instant.
    fn react_to_blow(&mut self, i: usize, dir: Vec3, stopping: f32) {
        let spec = self.enemies[i].kind.spec();
        let e = &mut self.enemies[i];
        let right = (e.yaw.cos(), e.yaw.sin());
        let side = dir.x * right.0 + dir.z * right.1;
        e.blow = dir;
        e.flinch = 1.0;
        e.flinch_side = if side.abs() < 0.2 {
            self.rng.f32() * 2.0 - 1.0
        } else {
            side.signum()
        };
        if spec.traits.boss || e.down() {
            return;
        }
        e.hitstop = 0.05 + stopping * 0.0006;
        let push = stopping * 0.004 / (1.0 + spec.radius * 3.0);
        e.pos = self.level.collide(
            (e.pos.0 + dir.x * push, e.pos.1 + dir.z * push),
            spec.radius,
        );
    }

    /// Growths breathe out spores while their host lies waiting to rise.
    fn ambient_step(&mut self, dt: f32) {
        self.spores -= dt;
        if self.spores > 0.0 {
            return;
        }
        self.spores = 0.25;
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if e.alive() && e.down() && dist(e.pos, self.player.pos) < 14.0 {
                let at = Vec3::new(
                    e.pos.0 + self.rng.f32() - 0.5,
                    0.2 + self.rng.f32() * 0.2,
                    e.pos.1 + self.rng.f32() - 0.5,
                );
                self.gore.spore(at);
            }
        }
    }

    /// What follows from a body going down or dying.
    fn settle(&mut self, i: usize, outcome: Outcome) {
        if !matches!(outcome, Outcome::Down | Outcome::Dead) {
            return;
        }
        let (kind, pos) = (self.enemies[i].kind, self.enemies[i].pos);
        let traits = kind.spec().traits;
        self.gore.pool(pos, 1.0 + kind.spec().radius);
        self.sfx(Sfx::Tear, 0.6);
        if traits.bursts && self.enemies[i].alive() {
            self.enemies[i].finish();
            self.burst(pos);
        }
        if traits.sheds {
            self.enemies[i].finish();
            self.enemies[i].kind = Kind::Patient;
            let to = self.level.random_point(&mut self.rng, pos, self.player.pos);
            let mut next = Enemy::new(Kind::Patient, to, Rest::PlayDead, self.rng.u32(..1000));
            next.wounds.stage = 1;
            self.enemies.push(next);
            self.say("Something crawls out of it and away.");
        }
        if outcome != Outcome::Dead && !traits.boss {
            let graft = self.enemies[i].wounds.grafts[0].is_some();
            if !graft && self.read.is_empty() && self.chapter == 0 {
                self.say("It's still moving. Finish it: [E] up close, or the knife.");
            }
        }
    }

    fn boss_dies(&mut self) {
        self.sfx(Sfx::Scare, 1.0);
        if self.chapter == 5 {
            for e in &mut self.enemies {
                e.finish();
            }
            self.warden_wait = None;
            self.play(SceneId::Last);
        } else {
            self.say("It's dead. The way on is open.");
        }
    }

    fn burst(&mut self, at: Point) {
        let centre = Vec3::new(at.0, 1.0, at.1);
        self.gore.chunks(centre, Vec3::Y, 24);
        self.gore.spray(centre, Vec3::Y, 90);
        self.gore.pool(at, 2.4);
        self.sfx(Sfx::Blast, 0.9);
        self.gore.smoke(centre, Vec3::Y, 24);
        self.gore.flash(centre);
        self.shake = 1.0;
        if dist(at, self.player.pos) < 3.0 {
            self.hurt(28.0);
        }
        for i in 0..self.enemies.len() {
            let e = &mut self.enemies[i];
            if e.alive() && dist(e.pos, at) < 3.0 && !e.kind.spec().traits.bursts {
                let outcome = e.burn(45.0, &mut self.rng);
                self.settle(i, outcome);
            }
        }
    }

    /// The enemy in front of the player within `reach`.
    fn in_front(&self, reach: f32, want: impl Fn(&Enemy) -> bool) -> Option<usize> {
        let p = self.player.pos;
        self.enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| e.alive() && !e.hidden() && want(e))
            .filter(|(_, e)| {
                let off = (heading(p, e.pos) - self.player.yaw + PI).rem_euclid(TAU) - PI;
                let d = dist(p, e.pos) - e.kind.spec().radius;
                d < reach && (off.abs() < 0.9 || d < 0.5) && self.level.line_of_sight(p, e.pos)
            })
            .min_by(|a, b| dist(p, a.1.pos).total_cmp(&dist(p, b.1.pos)))
            .map(|(i, _)| i)
    }

    fn slash(&mut self) {
        let s = Weapon::Knife.specs(self.upgrades[0]);
        self.cooldown = s.cycle;
        self.swing = SWING_SECS;
        self.backhand = !self.backhand;
        self.stab = Some(CONTACT_SECS);
        self.player.racket = self.player.racket.max(s.noise);
        self.sfx(Sfx::Swing, 0.7);
    }

    /// The blade arrives: on a body, on a wall or on nothing.
    fn cut(&mut self) {
        let s = Weapon::Knife.specs(self.upgrades[0]);
        let reach = s.range - 0.4;
        let (eye, dir) = (self.eye(), self.forward());
        let Some(i) = self.in_front(reach, |_| true) else {
            let end = eye + dir * reach;
            if let Some(t) = self.level.first_wall((eye.x, eye.z), (end.x, end.z)) {
                let at = eye + dir * (t * reach - 0.03);
                self.gore.impact_wall(&self.level, at, dir);
                self.sfx(Sfx::Empty, 0.5);
                self.shake = self.shake.max(0.2);
            }
            return;
        };
        self.shake = self.shake.max(0.35);
        self.sfx(Sfx::Stab, 1.0);
        if self.enemies[i].down() {
            self.finish(i);
            return;
        }
        // Where the eye is pointing, or else the body.
        let (part, at) = match self.aim(eye, dir, s.range + 0.5) {
            Some((k, part, t)) if k == i => (part, eye + dir * t),
            _ => {
                let pos = self.enemies[i].pos;
                (Part::Torso, Vec3::new(pos.0, 1.15, pos.1) - dir * 0.2)
            }
        };
        self.strike(i, part, at, dir, s.damage, s.stopping, false);
    }

    /// Breaks a downed body so that it stays down.
    fn finish(&mut self, i: usize) {
        let e = &self.enemies[i];
        let traits = e.kind.spec().traits;
        let at = Vec3::new(e.pos.0, 0.25, e.pos.1);
        let graft = e
            .wounds
            .grafts
            .iter()
            .position(|g| g.is_some_and(|h| h > 0.0));
        self.cooldown = 0.8;
        // With a blade already swinging it is the knife; otherwise a boot.
        if self.swing <= 0.0 {
            self.kick = KICK_SECS;
            self.stomp = true;
        }
        self.player.racket = self.player.racket.max(0.6);
        self.gore.spray(at, Vec3::Y, 36);
        self.sfx(Sfx::Impact, 1.0);
        if let Some(g) = graft {
            // Each growth has to be broken on its own.
            self.strike(i, Part::Graft(g), at, Vec3::Y, 60.0, 0.0, true);
        } else if traits.hunts_you || traits.boss {
            self.say("It won't stay broken.");
        } else {
            self.enemies[i].finish();
            self.gore.chunks(at, Vec3::Y, 8);
            self.gore.pool(self.enemies[i].pos, 1.3);
            self.sfx(Sfx::Tear, 0.9);
        }
    }

    fn near_marker(&self, sign: u8, reach: f32) -> bool {
        self.level
            .markers
            .iter()
            .any(|m| m.sign == sign && dist(m.at, self.player.pos) < reach)
    }

    fn boss_alive(&self) -> bool {
        !self.prologue
            && self
                .info()
                .boss
                .is_some_and(|k| self.enemies.iter().any(|e| e.kind == k && e.alive()))
    }

    fn facing(&self, at: Point) -> bool {
        let off = (heading(self.player.pos, at) - self.player.yaw + PI).rem_euclid(TAU) - PI;
        off.abs() < 1.2 || dist(self.player.pos, at) < 0.8
    }

    fn paper_near(&self) -> Option<usize> {
        (0..self.papers.len())
            .find(|&i| dist(self.papers[i], self.player.pos) < 1.6 && self.facing(self.papers[i]))
    }

    fn item_near(&self) -> Option<usize> {
        let p = self.player.pos;
        (0..self.items.len())
            .filter(|&i| {
                !self.items[i].taken
                    && dist(self.items[i].at, p) < 1.6
                    && self.facing(self.items[i].at)
            })
            .min_by(|&a, &b| dist(self.items[a].at, p).total_cmp(&dist(self.items[b].at, p)))
    }

    fn door_ahead(&self) -> Option<usize> {
        self.level
            .door_near(ahead(self.player.pos, self.player.yaw, 1.1), 1.7)
            .filter(|&i| dist(self.level.doors[i].at, self.player.pos) < 2.4)
    }

    /// What pressing the use key would do right now.
    pub fn prompt(&self) -> Option<String> {
        if self.scene.is_some() || self.grab.is_some() || self.finished {
            return None;
        }
        if self.in_front(1.1, Enemy::down).is_some() {
            return Some("Finish it".into());
        }
        if self.in_front(1.1, |e| e.mode == Mode::Stagger).is_some() {
            return Some("Kick".into());
        }
        if let Some(i) = self.item_near() {
            let it = self.items[i];
            let count = if it.count > 1 {
                format!(" x{}", it.count)
            } else {
                String::new()
            };
            return Some(format!("Take {}{count}", it.item.name()));
        }
        if let Some(i) = self.paper_near() {
            return Some(format!("Read: {}", self.info().files[i].title));
        }
        if self.window_near().is_some() {
            return Some("Board the window".into());
        }
        if self.strongbox_near() {
            return Some("Open the safe".into());
        }
        if self.near_marker(b'&', 1.9) {
            return Some("Open the item box".into());
        }
        if self.near_marker(b'$', 1.9) {
            return Some("Record your progress".into());
        }
        if let Some(i) = self.door_ahead() {
            let d = &self.level.doors[i];
            return Some(match d.lock {
                Some(k) if self.keys[k] => format!("Unlock with the {}", self.info().keys[k]),
                Some(_) => "Locked".into(),
                None if d.open => "Close the door".into(),
                None => "Open the door".into(),
            });
        }
        if dist(self.level.exit, self.player.pos) < 2.2 && !self.prologue {
            return Some("Go on".into());
        }
        None
    }

    pub fn interact(&mut self) {
        if let Some(i) = self.in_front(1.1, Enemy::down) {
            self.finish(i);
            return;
        }
        if let Some(i) = self.in_front(1.1, |e| e.mode == Mode::Stagger) {
            let at = Vec3::new(self.enemies[i].pos.0, 1.0, self.enemies[i].pos.1);
            let dir = self.forward();
            self.kick = KICK_SECS;
            self.stomp = false;
            self.shake = 0.4;
            self.strike(i, Part::Torso, at, dir, 22.0, 80.0, false);
            let e = &self.enemies[i];
            let to = self
                .level
                .collide(ahead(e.pos, self.player.yaw, 0.9), e.kind.spec().radius);
            self.enemies[i].pos = to;
            return;
        }
        if let Some(i) = self.item_near() {
            let it = self.items[i];
            let left = self.inventory.add(it.item, it.count);
            if left == it.count {
                self.say("No room. Make space, or use the item box.");
                return;
            }
            self.items[i].count = left;
            self.items[i].taken = left == 0;
            self.sfx(Sfx::Pickup, 0.8);
            self.say(format!("Took {}.", it.item.name()));
            return;
        }
        if let Some(i) = self.paper_near() {
            if !self.read.contains(&i) {
                self.read.push(i);
            }
            self.sfx(Sfx::Click, 0.6);
            self.out.push(Out::ReadFile(i));
            return;
        }
        if let Some(i) = self.window_near() {
            self.board(i);
            return;
        }
        if self.strongbox_near() {
            self.sfx(Sfx::Switch, 0.6);
            self.out.push(Out::OpenSafe);
            return;
        }
        if self.near_marker(b'&', 1.9) {
            self.sfx(Sfx::Door, 0.4);
            self.out.push(Out::OpenBox);
            return;
        }
        if self.near_marker(b'$', 1.9) {
            self.sfx(Sfx::Switch, 0.8);
            self.say("Progress recorded.");
            self.out.push(Out::Save);
            return;
        }
        if let Some(i) = self.door_ahead() {
            let lock = self.level.doors[i].lock;
            match lock {
                Some(k) if !self.keys[k] => {
                    self.sfx(Sfx::Empty, 0.6);
                    self.say(format!(
                        "Locked. I need the {}.",
                        self.info().keys[k].to_lowercase()
                    ));
                }
                _ => {
                    let d = &mut self.level.doors[i];
                    if lock.is_some() {
                        d.lock = None;
                        d.open = true;
                        self.unlocked.push(i);
                        self.say("Unlocked.");
                    } else {
                        d.open = !d.open;
                    }
                    self.sfx(Sfx::Door, 0.7);
                    self.player.racket = self.player.racket.max(0.5);
                }
            }
            return;
        }
        if dist(self.level.exit, self.player.pos) < 2.2 && !self.prologue {
            self.leave();
        }
    }

    fn leave(&mut self) {
        if self.boss_alive() {
            self.say("Something here has to die first.");
        } else if self.chapter == 5 {
            if self.escape.is_some() {
                self.end(Ending::of(&self.flags));
            }
        } else if let Some(id) = self.info().closing {
            self.leaving = true;
            self.play(id);
        } else {
            self.out.push(Out::ChapterDone);
        }
    }

    fn take_keys(&mut self) {
        for m in &self.level.markers {
            let key = match m.sign {
                b'a' => 0,
                b'c' => 1,
                b'j' => 2,
                _ => continue,
            };
            if !self.keys[key] && dist(m.at, self.player.pos) < 1.1 && !self.prologue {
                self.keys[key] = true;
                let name = CHAPTERS[self.chapter].keys[key].to_lowercase();
                self.message = Some((format!("Picked up the {name}."), 3.2));
                self.out.push(Out::Sfx(Sfx::Pickup, 0.9));
            }
        }
    }

    fn throw(&mut self, fire: bool) {
        let item = if fire { Item::Firebomb } else { Item::Flash };
        if self.cooldown > 0.0 {
            return;
        }
        if !self.inventory.take(item, 1) {
            self.say(format!("No {} left.", item.name().to_lowercase()));
            return;
        }
        self.cooldown = 0.7;
        self.toss = TOSS_SECS;
        let dir = self.forward();
        self.thrown.push(Thrown {
            at: self.eye() + dir * 0.4,
            speed: dir * 11.0 + Vec3::Y * 2.0,
            fire,
        });
    }

    fn thrown_step(&mut self, dt: f32) {
        let mut landed = Vec::new();
        let level = &self.level;
        self.thrown.retain_mut(|t| {
            t.speed.y -= 9.0 * dt;
            let next = t.at + t.speed * dt;
            let hit = next.y <= 0.05
                || level
                    .first_wall((t.at.x, t.at.z), (next.x, next.z))
                    .is_some();
            if hit {
                landed.push((t.at, t.fire));
            } else {
                t.at = next;
            }
            !hit
        });
        for (at, fire) in landed {
            let spot = (at.x, at.z);
            if fire {
                self.fires.push(Fire {
                    at: spot,
                    time: 5.0,
                });
                self.gore.sparks(at, Vec3::Y, 60);
                self.gore.flames(at, Vec3::Y * 0.5, 60);
                self.gore.smoke(at, Vec3::Y, 16);
                self.shake = self.shake.max(0.6);
                self.sfx(Sfx::Blast, 0.7);
            } else {
                self.muzzle = 0.3;
                self.gore.sparks(at, Vec3::Y, 90);
                self.sfx(Sfx::Blast, 0.5);
                for e in &mut self.enemies {
                    if dist(e.pos, spot) < 8.0 && self.level.line_of_sight(spot, e.pos) {
                        e.flash(3.5);
                    }
                }
            }
            for e in &mut self.enemies {
                if dist(e.pos, spot) < 18.0 {
                    e.hear(spot);
                }
            }
        }
        for i in 0..self.fires.len() {
            let fire = self.fires[i];
            self.fires[i].time -= dt;
            let at = Vec3::new(
                fire.at.0 + (self.rng.f32() - 0.5) * 2.0,
                0.1,
                fire.at.1 + (self.rng.f32() - 0.5) * 2.0,
            );
            self.gore.flames(at, Vec3::Y * 0.3, 4);
            for k in 0..self.enemies.len() {
                let e = &mut self.enemies[k];
                if e.alive() && dist(e.pos, fire.at) < 1.8 {
                    let outcome = e.burn(32.0 * dt, &mut self.rng);
                    self.settle(k, outcome);
                }
            }
            if dist(self.player.pos, fire.at) < 1.3 {
                self.player.damage(14.0 * dt);
            }
        }
        self.fires.retain(|f| f.time > 0.0);
    }

    fn enemies_step(&mut self, dt: f32) {
        let player = self.player.pos;
        let safe = self.level.is_safe(player);
        let mut events = Vec::new();
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            let bearing = (heading(player, e.pos) - self.player.yaw + PI).rem_euclid(TAU) - PI;
            let watched = bearing.abs() < 0.25;
            let sense = Sense {
                pos: player,
                noise: self.player.noise,
                crouching: self.player.crouching,
                lit: self.player.flashlight && bearing.abs() < 0.5 && dist(player, e.pos) < 14.0,
                aiming_at_it: self.player.aiming && watched,
                safe,
            };
            let mut mine = Vec::new();
            self.enemies[i].update(dt, &sense, &self.level, &mut self.rng, &mut mine);
            self.enemies[i].visible = self.level.line_of_sight(player, self.enemies[i].pos);
            events.extend(mine.into_iter().map(|ev| (i, ev)));
        }
        // Keep the living from standing inside one another.
        for i in 0..self.enemies.len() {
            for k in i + 1..self.enemies.len() {
                let (a, b) = (&self.enemies[i], &self.enemies[k]);
                let apart = |e: &Enemy| e.alive() && !e.down() && e.mode != Mode::Rest;
                if !apart(a) || !apart(b) {
                    continue;
                }
                let min = (a.kind.spec().radius + b.kind.spec().radius) * 0.8;
                let d = dist(a.pos, b.pos);
                if d < min && d > 1e-3 {
                    let push = (min - d) * 0.5 / d;
                    let (dx, dz) = ((b.pos.0 - a.pos.0) * push, (b.pos.1 - a.pos.1) * push);
                    let ra = a.kind.spec().radius;
                    let rb = b.kind.spec().radius;
                    self.enemies[i].pos = self.level.collide((a.pos.0 - dx, a.pos.1 - dz), ra);
                    let b = &self.enemies[k];
                    self.enemies[k].pos = self.level.collide((b.pos.0 + dx, b.pos.1 + dz), rb);
                }
            }
        }
        for (i, event) in events {
            self.enemy_event(i, event);
        }
    }

    fn enemy_event(&mut self, i: usize, event: Event) {
        let (kind, pos) = (self.enemies[i].kind, self.enemies[i].pos);
        let voice = kind.spec().voice;
        let near = (1.0 - dist(pos, self.player.pos) / 24.0).clamp(0.0, 1.0);
        match event {
            Event::Strike(damage) => {
                self.hurt(damage);
                self.sfx(Sfx::Impact, 1.0);
                let at = self.eye() + self.forward() * 0.45 - Vec3::Y * 0.2;
                self.gore.spray(at, -self.forward() * 0.3, 14);
            }
            Event::Grab(damage) => {
                if self.grab.is_none() {
                    self.grab = Some(Grab {
                        enemy: i,
                        damage,
                        struggle: 0,
                        time: 0.0,
                    });
                    self.hurt(damage * 0.3);
                    self.player.yaw = heading(self.player.pos, pos);
                    self.player.pitch = -0.05;
                    self.reloading = 0.0;
                    self.out.push(Out::Cry(voice, 1.0));
                }
            }
            Event::Notice => self.out.push(Out::Cry(voice, near)),
            Event::Scream => {
                self.out.push(Out::Cry(voice, 1.0));
                let target = self.player.pos;
                for e in &mut self.enemies {
                    if dist(e.pos, pos) < 20.0 {
                        e.hear(target);
                        if e.rest != Rest::PlayDead {
                            e.wake();
                        }
                    }
                }
                self.say("That scream will bring the others.");
            }
            Event::Burst => self.burst(pos),
            Event::Rises => {
                self.out.push(Out::Cry(voice, near));
                self.sfx(Sfx::Tear, near);
            }
            // Heard only from close by, so it never comes out of nowhere.
            Event::Stirs => self.sfx(Sfx::Squelch, ((near - 0.6) * 2.0).max(0.0)),
            Event::OpenDoor(d) => {
                self.level.doors[d].open = true;
                self.sfx(Sfx::Door, near);
            }
            Event::Breed => {
                let small = self
                    .enemies
                    .iter()
                    .filter(|e| e.kind == Kind::Rats && e.alive())
                    .count();
                if small < 3 && !self.level.is_safe(self.player.pos) {
                    let at = self
                        .level
                        .collide(ahead(pos, self.rng.f32() * TAU, 1.6), 0.3);
                    let mut brood = Enemy::new(Kind::Rats, at, Rest::Stand, self.rng.u32(..99));
                    brood.wake();
                    self.enemies.push(brood);
                    self.gore.spray(Vec3::new(at.0, 0.5, at.1), Vec3::Y, 20);
                }
            }
            Event::Shed => {}
        }
    }

    fn world_step(&mut self, dt: f32) {
        self.take_keys();
        let p = self.player.pos;
        if let Some(i) = self
            .triggers
            .iter()
            .position(|t| !t.2 && dist(t.0, p) < 3.0 && self.level.line_of_sight(p, t.0))
        {
            self.triggers[i].2 = true;
            match self.triggers[i].1 {
                Trigger::Scene(id) => {
                    self.player.yaw = heading(p, self.triggers[i].0);
                    self.play(id);
                }
                Trigger::Think(text) => self.say(text),
            }
        }
        if let Some(wait) = self.warden_wait {
            if wait > dt {
                self.warden_wait = Some(wait - dt);
            } else if !self.level.is_safe(p) {
                self.warden_wait = None;
                let at = self.level.random_point(&mut self.rng, self.level.exit, p);
                let mut warden = Enemy::new(Kind::Warden, at, Rest::Stand, 5);
                // It has grown since the morgue.
                warden.wounds.stage = if self.chapter == 5 { 2 } else { 1 };
                warden.wake();
                self.enemies.push(warden);
                self.sfx(Sfx::Crash, 0.9);
                self.say("The Warden has found you again.");
            }
        }
        // Okoro covers you from the gantry, if Okoro lived.
        if self.chapter == 5 && self.flags.okoro_alive && !self.prologue {
            self.ally_wait -= dt;
            if self.ally_wait <= 0.0 {
                self.ally_wait = 7.0;
                if let Some(i) = self
                    .enemies
                    .iter()
                    .position(|e| e.kind == Kind::PatientZero && e.threat())
                {
                    let at = Vec3::new(self.enemies[i].pos.0, 1.3, self.enemies[i].pos.1);
                    self.sfx(Sfx::Magnum, 0.5);
                    self.strike(i, Part::Torso, at, Vec3::X, 40.0, 40.0, false);
                }
            }
        }
        if let Some(left) = self.escape {
            let left = left - dt;
            self.escape = Some(left.max(0.0));
            if (left + dt) % 6.0 < left % 6.0 {
                self.sfx(Sfx::Blast, 0.4);
            }
            if left <= 0.0 {
                self.player.health = 0.0;
            }
        }
        let boss = !self.prologue && self.info().boss.is_some();
        if boss && !self.boss_down && !self.boss_alive() {
            self.boss_down = true;
            self.boss_dies();
        }
        let goal = if self.chapter == 0 || self.prologue {
            0.0
        } else {
            self.enemies
                .iter()
                .filter(|e| e.alive() && !e.threat())
                .map(|e| (1.0 - dist(e.pos, p) / 10.0).clamp(0.0, 1.0))
                .fold(0.0, f32::max)
        };
        self.pulse += (goal - self.pulse) * (dt * 2.0).min(1.0);
    }

    /// The nearest thing worth listening to.
    pub fn creature(&self) -> Option<Creature> {
        let p = self.player.pos;
        self.enemies
            .iter()
            .filter(|e| {
                e.alive() && !e.hidden() && !(e.rest == Rest::PlayDead && e.mode == Mode::Rest)
            })
            .min_by(|a, b| {
                let key = |e: &Enemy| dist(e.pos, p) - if e.threat() { 8.0 } else { 0.0 };
                key(a).total_cmp(&key(b))
            })
            .map(|e| Creature {
                voice: e.kind.spec().voice,
                pos: e.pos,
                moving: e.moving(),
                hunting: e.threat(),
                muffled: !e.visible,
            })
    }

    /// How frightened the music should be, 0 to 1.
    pub fn dread(&self) -> f32 {
        let p = self.player.pos;
        let near = self
            .enemies
            .iter()
            .filter(|e| e.threat())
            .map(|e| (1.0 - dist(e.pos, p) / 16.0).clamp(0.0, 1.0) * 0.8 + 0.2)
            .fold(0.0, f32::max);
        let weak = if self.player.health <= 33.0 {
            0.35
        } else {
            0.0
        };
        near.max(weak)
    }

    pub fn surface(&self) -> Surface {
        if self.level.wet(self.player.pos) {
            Surface::Water
        } else {
            self.theme.surface
        }
    }

    pub fn splash_blood(&mut self, at: Vec3) {
        self.gore.stain(at, Vec3::Y, 1.2, Tex::Blood);
    }
}
