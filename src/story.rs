//! Opening story: case file, falling asleep, the corrupting Snake game and the flashlight.

use crate::audio::{Audio, Mode, Sfx};
use crate::gfx::{rgb, Canvas, Key};
use crate::level::Level;
use crate::player::EYE;
use crate::render::{Camera, Light};
use crate::scene::{self, Cube};
use crate::ui::{self, Rect};
use std::f32::consts::{FRAC_PI_2, PI};

const GRID_W: i32 = 20;
const GRID_H: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    IntroText,
    SkyToHouse,
    Desk,
    Snake,
    PcCrash,
    GoToBed,
    WakeUp,
    Flashlight,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnakeEvent {
    Eat,
    Corrupt(u8),
    Crash,
}

pub struct Snake {
    pub body: Vec<(i32, i32)>,
    dir: (i32, i32),
    /// Turns waiting to be applied, one per step.
    queue: Vec<(i32, i32)>,
    pub food: (i32, i32),
    pub score: u32,
    step_timer: f32,
    elapsed: f32,
    /// 0 normal, 1 uneasy, 2 creepy, 3 abnormal.
    pub corruption: u8,
    abnormal: f32,
    rng: fastrand::Rng,
}

impl Snake {
    pub fn new(seed: u64) -> Self {
        Snake {
            body: vec![(10, 7), (9, 7), (8, 7)],
            dir: (1, 0),
            queue: Vec::new(),
            food: (15, 7),
            score: 0,
            step_timer: 0.0,
            elapsed: 0.0,
            corruption: 0,
            abnormal: 0.0,
            rng: fastrand::Rng::with_seed(seed),
        }
    }

    pub fn turn(&mut self, key: Key) {
        let d = match key {
            Key::W | Key::Up => (0, -1),
            Key::S | Key::Down => (0, 1),
            Key::A | Key::Left => (-1, 0),
            Key::D | Key::Right => (1, 0),
            _ => return,
        };
        let last = *self.queue.last().unwrap_or(&self.dir);
        if self.queue.len() < 2 && d != last && d != (-last.0, -last.1) {
            self.queue.push(d);
        }
    }

    fn spawn_food(&mut self) {
        let free: Vec<(i32, i32)> = (1..GRID_W - 1)
            .flat_map(|x| (1..GRID_H - 1).map(move |y| (x, y)))
            .filter(|p| !self.body.contains(p))
            .collect();
        if !free.is_empty() {
            self.food = free[self.rng.usize(..free.len())];
        }
    }

    pub fn update(&mut self, dt: f32) -> Vec<SnakeEvent> {
        let mut events = Vec::new();
        self.elapsed += dt;
        // Corruption rises with score or time, so the story never stalls.
        let level = if self.score >= 5 || self.elapsed >= 22.0 {
            3
        } else if self.score >= 3 || self.elapsed >= 13.0 {
            2
        } else if self.score >= 2 || self.elapsed >= 7.0 {
            1
        } else {
            0
        };
        if level > self.corruption {
            self.corruption = level;
            events.push(SnakeEvent::Corrupt(level));
        }
        if self.corruption == 3 {
            self.abnormal += dt;
            if self.score >= 7 || self.abnormal >= 6.5 {
                events.push(SnakeEvent::Crash);
                return events;
            }
        }
        let interval = if self.corruption < 3 { 0.14 } else { 0.105 };
        self.step_timer += dt;
        if self.step_timer < interval {
            return events;
        }
        self.step_timer -= interval;
        if !self.queue.is_empty() {
            self.dir = self.queue.remove(0);
        }
        let head = self.body[0];
        let next = (
            (head.0 + self.dir.0).rem_euclid(GRID_W),
            (head.1 + self.dir.1).rem_euclid(GRID_H),
        );
        if self.body[..self.body.len() - 1].contains(&next) {
            if self.corruption >= 2 {
                events.push(SnakeEvent::Crash);
            } else {
                self.body = vec![(10, 7), (9, 7), (8, 7)];
                self.dir = (1, 0);
                self.queue.clear();
            }
            return events;
        }
        self.body.insert(0, next);
        if next == self.food {
            self.score += 1;
            self.spawn_food();
            events.push(SnakeEvent::Eat);
        } else {
            self.body.pop();
        }
        events
    }

    fn draw(&mut self, cv: &mut Canvas, time: f32) {
        cv.clear(rgb(12, 14, 18));
        let (w, h) = cv.size();
        let bw = (w * 3 / 5).clamp(520, 760).min(w - 40);
        let bh = bw * 13 / 19;
        let bezel = Rect::new((w - bw) / 2, (h - bh) / 2, bw, bh);
        ui::panel(cv, bezel, rgb(32, 36, 42), 1.0, rgb(68, 74, 84), 4);
        let screen = Rect::new(bezel.x + 18, bezel.y + 21, bezel.w - 36, bezel.h - 54);
        let c = self.corruption;
        let (bg, grid, body, food, title_col) = match c {
            0 => (
                rgb(14, 34, 20),
                rgb(24, 54, 32),
                rgb(95, 245, 130),
                rgb(255, 110, 90),
                rgb(145, 255, 165),
            ),
            1 => (
                rgb(18, 30, 22),
                rgb(30, 44, 34),
                rgb(120, 215, 135),
                rgb(240, 85, 75),
                rgb(205, 235, 145),
            ),
            2 => (
                rgb(24, 14, 14),
                rgb(46, 22, 22),
                rgb(210, 175, 95),
                rgb(255, 45, 45),
                rgb(255, 115, 85),
            ),
            _ => (
                rgb(34, 4, 6),
                rgb(68, 10, 14),
                rgb(255, 35, 35),
                rgb(255, 235, 215),
                rgb(255, 55, 55),
            ),
        };
        cv.rect(screen.x, screen.y, screen.w, screen.h, bg);
        let title = match c {
            0 | 1 => format!("SNAKE.EXE  //  SCORE: {}", self.score),
            2 => "SN_KE.E?E  //  IT_SEES_YOU".into(),
            _ => "LEVEL_0.SYS  //  DO NOT LOOK AWAY".into(),
        };
        ui::text(
            cv,
            screen.x + 14,
            screen.y + 10,
            &title,
            ui::LABEL,
            title_col,
        );

        let play = Rect::new(screen.x + 16, screen.y + 42, screen.w - 32, screen.h - 74);
        let cw = play.w as f32 / GRID_W as f32;
        let ch = play.h as f32 / GRID_H as f32;
        let px = |x: i32| play.x + (x as f32 * cw) as i32;
        let py = |y: i32| play.y + (y as f32 * ch) as i32;
        for x in 0..=GRID_W {
            cv.rect(px(x), play.y, 1, play.h, grid);
        }
        for y in 0..=GRID_H {
            cv.rect(play.x, py(y), play.w, 1, grid);
        }
        if c == 3 {
            for (nx, ny) in [(0.28, 0.35), (0.72, 0.35), (0.50, 0.65)] {
                let ex = play.x + (play.w as f32 * nx) as i32;
                let ey = play.y + (play.h as f32 * ny) as i32;
                for i in 0..90 {
                    let a = i as f32 / 90.0 * std::f32::consts::TAU;
                    cv.rect(
                        ex + (a.cos() * 26.0) as i32,
                        ey + (a.sin() * 12.0) as i32,
                        2,
                        2,
                        rgb(190, 20, 20),
                    );
                }
                cv.circle(ex + ((time * 9.0).sin() * 5.0) as i32, ey, 6, food);
            }
        }
        cv.rect(
            px(self.food.0) + 3,
            py(self.food.1) + 3,
            cw as i32 - 6,
            ch as i32 - 6,
            food,
        );
        for (i, &(x, y)) in self.body.iter().enumerate() {
            let jx = if c >= 2 { self.rng.i32(-3..=3) } else { 0 };
            let jy = if c == 3 { self.rng.i32(-3..=3) } else { 0 };
            let col = if i == 0 && c == 3 {
                rgb(255, 255, 255)
            } else {
                body
            };
            cv.rect(
                px(x) + 2 + jx,
                py(y) + 2 + jy,
                cw as i32 - 4,
                ch as i32 - 4,
                col,
            );
        }
        if c >= 2 && self.rng.f32() < 0.25 {
            let y = screen.y + self.rng.i32(0..screen.h - 10);
            cv.rect(screen.x, y, screen.w, self.rng.i32(2..=8), rgb(255, 45, 45));
        }
        let footer = match c {
            0 => "WASD / ARROWS to play  |  Eat apples to continue",
            1 => "did you hear that?",
            2 => "IT IS BEHIND THE WALLS",
            _ => "FEED THE CORRIDOR  //  DO NOT BLINK",
        };
        let col = if c >= 2 {
            rgb(255, 75, 75)
        } else {
            rgb(175, 220, 185)
        };
        ui::center(cv, w / 2, screen.y + screen.h - 22, footer, ui::SMALL, col);
    }
}

const LINES: [&str; 4] = [
    "CASE FILE #04912  //  UNEXPLAINED DISAPPEARANCE",
    "SOME WALLS ARE THINNER THAN THEY APPEAR.",
    "IF YOU HEAR THE FLUORESCENT HUMMING IN YOUR SLEEP...",
    "DO NOT OPEN YOUR EYES.",
];

pub struct Story {
    pub stage: Stage,
    pub timer: f32,
    pub snake: Snake,
    pub has_flashlight: bool,
    stinger: usize,
}

impl Story {
    pub fn new(seed: u64) -> Self {
        Story {
            stage: Stage::IntroText,
            timer: 0.0,
            snake: Snake::new(seed),
            has_flashlight: false,
            stinger: 0,
        }
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }

    fn set(&mut self, stage: Stage) {
        self.stage = stage;
        self.timer = 0.0;
    }

    pub fn key(&mut self, key: Key, audio: &mut Audio) {
        match self.stage {
            Stage::Snake => self.snake.turn(key),
            Stage::Flashlight if matches!(key, Key::E | Key::Enter | Key::Space) => {
                self.pick_up(audio)
            }
            Stage::IntroText if key == Key::Space && self.timer > 1.2 => {
                self.set(Stage::SkyToHouse)
            }
            _ => {}
        }
    }

    pub fn click(&mut self, audio: &mut Audio) {
        if self.stage == Stage::Flashlight {
            self.pick_up(audio);
        }
    }

    fn pick_up(&mut self, audio: &mut Audio) {
        if !self.has_flashlight {
            self.has_flashlight = true;
            audio.play(Sfx::FlashlightClick, 0.95);
            self.timer = 0.0;
        }
    }

    pub fn update(&mut self, dt: f32, audio: &mut Audio) {
        self.timer += dt;
        let t = self.timer;
        match self.stage {
            Stage::IntroText => {
                audio.set_mode(Mode::Intro);
                let line = (t / 2.2) as usize;
                if line != self.stinger && (line == 1 || line == 3) {
                    self.stinger = line;
                    audio.play(Sfx::Scare, 0.65);
                }
                if t >= 9.2 {
                    self.set(Stage::SkyToHouse);
                }
            }
            Stage::SkyToHouse => {
                audio.set_mode(Mode::Home);
                if t >= 5.5 {
                    self.set(Stage::Desk);
                }
            }
            Stage::Desk if t >= 4.8 => self.set(Stage::Snake),
            Stage::Snake => {
                for event in self.snake.update(dt) {
                    match event {
                        SnakeEvent::Eat => audio.play(Sfx::SnakeEat, 0.65),
                        SnakeEvent::Corrupt(1) => audio.play(Sfx::Glitch, 0.45),
                        SnakeEvent::Corrupt(2) => {
                            audio.play(Sfx::Glitch, 0.75);
                            audio.set_mode(Mode::Snake);
                        }
                        SnakeEvent::Corrupt(_) => {
                            audio.play(Sfx::Scare, 0.85);
                            audio.set_mode(Mode::Snake);
                        }
                        SnakeEvent::Crash => {
                            audio.set_mode(Mode::Silent);
                            audio.play(Sfx::PcCrash, 1.0);
                            self.set(Stage::PcCrash);
                        }
                    }
                }
            }
            Stage::PcCrash if t >= 3.2 => self.set(Stage::GoToBed),
            Stage::GoToBed if t >= 5.5 => {
                audio.set_mode(Mode::Game);
                self.set(Stage::WakeUp);
            }
            Stage::WakeUp if t >= 6.2 => self.set(Stage::Flashlight),
            Stage::Flashlight => {
                if !self.has_flashlight && t >= 4.0 {
                    self.pick_up(audio);
                } else if self.has_flashlight && t >= 1.4 {
                    self.set(Stage::Done);
                }
            }
            _ => {}
        }
    }

    /// The 3D view for this stage, or `None` for the flat screens.
    pub fn scene(
        &self,
        level: &Level,
        time: f32,
        fov: f32,
    ) -> Option<(Vec<Cube>, [f32; 3], Camera, Light)> {
        let cam = |eye, target| Camera { eye, target, fov };
        let ambient = |ambient| Light {
            ambient,
            flashlight: false,
        };
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        match self.stage {
            Stage::SkyToHouse => {
                let e = ease((self.timer / 5.5).min(1.0));
                Some((
                    scene::house(),
                    [0.45, 0.72, 0.96],
                    cam(
                        [0.0, 22.0 - 17.6 * e, 24.0 - 18.8 * e],
                        [2.0 * e, 4.2, 3.5 * e],
                    ),
                    ambient(0.62),
                ))
            }
            Stage::Desk => {
                let t = (self.timer / 4.8).min(1.0);
                let e = ease(((t - 0.35) / 0.65).max(0.0));
                let look = ((t * 2.2).min(1.0) * PI).sin() * 0.35 * (1.0 - e);
                Some((
                    scene::apartment(true),
                    [0.12, 0.14, 0.18],
                    cam(
                        [0.0, 1.38 - 0.12 * e, -1.45 - 0.72 * e],
                        [look, 1.25, -2.67],
                    ),
                    ambient(0.62),
                ))
            }
            Stage::GoToBed => {
                let t = (self.timer / 5.5).min(1.0);
                let (eye, target) = if t < 0.55 {
                    let p = t / 0.55;
                    (
                        [1.6 * p, 1.38 + 0.28 * p, -1.35 + 2.15 * p],
                        [2.2, 0.75, 1.4],
                    )
                } else {
                    let p = (t - 0.55) / 0.45;
                    (
                        [1.6 + 0.6 * p, 1.66 - 0.84 * p, 0.8 + 0.9 * p],
                        [2.2 - 1.2 * p, 0.82 + 1.5 * p, 1.4 - p],
                    )
                };
                Some((
                    scene::apartment(false),
                    [0.04, 0.04, 0.06],
                    cam(eye, target),
                    ambient((0.55 - self.timer * 0.09).max(0.08)),
                ))
            }
            Stage::WakeUp | Stage::Flashlight => {
                let (x, z) = level.player_spawn;
                let mut cubes = scene::level(level, time, 0.0);
                if !self.has_flashlight {
                    cubes.extend(scene::flashlight(level));
                }
                if self.stage == Stage::WakeUp {
                    let t = (self.timer / 6.2).min(1.0);
                    let rise = (t / 0.45).min(1.0);
                    let y = 0.35 + (EYE - 0.35) * ease(rise);
                    let yaw = FRAC_PI_2 + ((t - 0.35).max(0.0) * 4.8).sin() * 0.75;
                    let pitch = -0.18 * (1.0 - rise) + (t * 3.0).sin() * 0.06;
                    let target = [
                        x + yaw.sin() * pitch.cos(),
                        y + pitch.sin(),
                        z - yaw.cos() * pitch.cos(),
                    ];
                    Some((
                        cubes,
                        scene::LEVEL_BG,
                        cam([x, y, z], target),
                        ambient(0.18),
                    ))
                } else {
                    let target = if self.has_flashlight {
                        let p = self.timer.min(1.0);
                        [x + 2.5, 0.12 + (EYE - 0.12) * p, z]
                    } else {
                        [x + 1.45, 0.12, z]
                    };
                    let light = Light {
                        ambient: 0.16,
                        flashlight: self.has_flashlight,
                    };
                    Some((cubes, scene::LEVEL_BG, cam([x, EYE, z], target), light))
                }
            }
            _ => None,
        }
    }

    pub fn overlay(&mut self, cv: &mut Canvas, time: f32) {
        let t = self.timer;
        let (w, h) = cv.size();
        match self.stage {
            Stage::IntroText => {
                cv.clear(rgb(3, 4, 4));
                let line = ((t / 2.2) as usize).min(LINES.len() - 1);
                let jitter = if line >= 2 { fastrand::i32(-2..=2) } else { 0 };
                let col = if line == 3 {
                    rgb(240, 65, 60)
                } else {
                    rgb(210, 235, 195)
                };
                ui::center(cv, w / 2 + jitter, h / 2 - 12, LINES[line], ui::TITLE, col);
                let hint = "[SPACE] SKIP INTRO   [ESC] MENU";
                let x = w - ui::width(hint, ui::SMALL) - 20;
                ui::text(cv, x, h - 30, hint, ui::SMALL, rgb(110, 130, 115));
            }
            Stage::SkyToHouse => ui::text(
                cv,
                32,
                h - 36,
                "THURSDAY  //  11:42 PM",
                ui::LABEL,
                rgb(240, 245, 235),
            ),
            Stage::Desk => caption(cv, "Just one more game before bed...", rgb(235, 242, 225)),
            Stage::Snake => self.snake.draw(cv, time),
            Stage::PcCrash => {
                if t < 1.8 {
                    cv.clear(rgb(8, 22, 145));
                    let lines = [
                        "FATAL SYSTEM EXCEPTION  0x000000F4",
                        "KERNEL_SIGNAL_LOST  //  MEMORY CORRUPTED",
                        "UNABLE TO LOCATE REALITY_SECTOR_0",
                        "",
                        "SHUTTING DOWN DISPLAY...",
                    ];
                    for (i, line) in lines.iter().enumerate() {
                        ui::text(
                            cv,
                            72,
                            h / 6 + i as i32 * 28,
                            line,
                            ui::LABEL,
                            rgb(235, 240, 255),
                        );
                    }
                } else {
                    cv.clear(rgb(2, 2, 3));
                    caption(
                        cv,
                        "...great. The PC died. I should just go to sleep.",
                        rgb(195, 205, 195),
                    );
                }
            }
            Stage::GoToBed => eyelids(cv, ((t - 2.6) / 2.6).clamp(0.0, 1.0) * 0.52),
            Stage::WakeUp => {
                eyelids(cv, (1.0 - (t / 2.2).min(1.0)) * 0.50);
                let msg = if t < 2.4 {
                    "...Where am I?"
                } else if t < 4.5 {
                    "This isn't my apartment..."
                } else {
                    "Why is it so dark down these halls?"
                };
                caption(cv, msg, rgb(245, 238, 175));
            }
            Stage::Flashlight => {
                if self.has_flashlight {
                    caption(
                        cv,
                        "FLASHLIGHT ACQUIRED  //  PRESS [F] TO TOGGLE LIGHT",
                        rgb(155, 255, 165),
                    );
                } else {
                    caption(
                        cv,
                        "A flashlight on the floor!  [E / CLICK TO PICK UP]",
                        rgb(255, 240, 125),
                    );
                }
            }
            Stage::Done => {}
        }
    }
}

fn eyelids(cv: &mut Canvas, fraction: f32) {
    let (w, full) = cv.size();
    let h = (full as f32 * fraction) as i32;
    cv.rect(0, 0, w, h, 0);
    cv.rect(0, full - h, w, h, 0);
}

fn caption(cv: &mut Canvas, msg: &str, color: u32) {
    let (w, h) = cv.size();
    let bw = ui::width(msg, ui::LABEL) + 24;
    cv.rect_alpha(w / 2 - bw / 2, h - 60, bw, 28, 0, 0.7);
    ui::center(cv, w / 2, h - 54, msg, ui::LABEL, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_cannot_reverse_but_queues_two_turns() {
        let mut s = Snake::new(1);
        s.turn(Key::A);
        assert!(s.queue.is_empty());
        s.turn(Key::W);
        s.turn(Key::A);
        s.update(0.15);
        s.update(0.15);
        assert_eq!(s.body[0], (9, 6));
    }

    #[test]
    fn every_corruption_stage_fires_and_the_game_crashes() {
        let mut s = Snake::new(2);
        s.food = (0, 0);
        let mut events = Vec::new();
        for _ in 0..2000 {
            events.extend(s.update(1.0 / 60.0));
            if events.contains(&SnakeEvent::Crash) {
                break;
            }
        }
        for level in 1..=3 {
            assert!(events.contains(&SnakeEvent::Corrupt(level)), "{level}");
        }
        assert!(events.contains(&SnakeEvent::Crash));
    }

    #[test]
    fn story_plays_through_without_input() {
        let mut story = Story::new(3);
        let mut audio = Audio::silent();
        let mut seen = Vec::new();
        for _ in 0..6000 {
            story.update(1.0 / 60.0, &mut audio);
            if seen.last() != Some(&story.stage) {
                seen.push(story.stage);
            }
            if story.done() {
                break;
            }
        }
        assert!(story.done() && story.has_flashlight);
        assert_eq!(seen.len(), 9);
        assert!(seen.is_sorted());
    }
}
