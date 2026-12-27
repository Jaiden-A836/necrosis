//! Mixer and the adaptive sound director. Without a bank it only tracks state.

use crate::entity::{Entity, State};
use crate::level::Point;
use crate::save::Settings;
use crate::synth::{Bank, Clip, RATE};
use std::f32::consts::FRAC_PI_4;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Silent,
    Menu,
    Game,
    Death,
    Intro,
    Home,
    Snake,
}

#[derive(Clone, Copy, Debug)]
pub enum Sfx {
    Click,
    Switch,
    Scare,
    Heartbeat,
    PlayerBreath,
    SnakeEat,
    Glitch,
    PcCrash,
    FlashlightClick,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipId {
    Sfx(u8),
    Step(usize),
    EntityStep(usize),
    EntityClick(usize),
    Stinger(usize),
    Pipe,
    PhantomSteps,
    Track(usize),
    Tension,
    Hunt,
    Hum,
    Breath,
    Menu,
    Death,
    Intro,
    Home,
    Creepy,
}

#[derive(Clone, Copy)]
struct Voice {
    clip: ClipId,
    pos: f64,
    vol: [f32; 2],
    looping: bool,
    /// Fade level and its change per output second.
    fade: f32,
    fade_rate: f32,
}

/// Loop slots; one-shots use the rest.
const MUSIC: usize = 0;
const TENSION: usize = 1;
const HUNT: usize = 2;
const HUM: usize = 3;
const BREATH: usize = 4;
const CHANNELS: usize = 16;

pub struct Mixer {
    bank: Arc<Bank>,
    voices: [Option<Voice>; CHANNELS],
}

fn clip(bank: &Bank, id: ClipId) -> &Clip {
    match id {
        ClipId::Sfx(n) => match n {
            0 => &bank.click,
            1 => &bank.switch,
            2 => &bank.heartbeat,
            3 => &bank.player_breath,
            4 => &bank.snake_eat,
            5 => &bank.glitch,
            6 => &bank.crash,
            _ => &bank.flashlight,
        },
        ClipId::Step(i) => &bank.steps[i % bank.steps.len()],
        ClipId::EntityStep(i) => &bank.entity_steps[i % bank.entity_steps.len()],
        ClipId::EntityClick(i) => &bank.entity_clicks[i % bank.entity_clicks.len()],
        ClipId::Stinger(i) => &bank.stingers[i % bank.stingers.len()],
        ClipId::Pipe => &bank.pipe,
        ClipId::PhantomSteps => &bank.phantom_steps,
        ClipId::Track(i) => &bank.tracks[i % bank.tracks.len()],
        ClipId::Tension => &bank.tension,
        ClipId::Hunt => &bank.hunt,
        ClipId::Hum => &bank.hum,
        ClipId::Breath => &bank.entity_breath,
        ClipId::Menu => &bank.menu,
        ClipId::Death => &bank.death,
        ClipId::Intro => &bank.intro,
        ClipId::Home => &bank.home,
        ClipId::Creepy => &bank.creepy,
    }
}

impl Mixer {
    pub fn new(bank: Arc<Bank>) -> Self {
        Mixer {
            bank,
            voices: [None; CHANNELS],
        }
    }

    /// Fills interleaved output of `channels` channels at `rate` Hz.
    pub fn fill(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        out.fill(0.0);
        let step = f64::from(RATE) / f64::from(rate);
        let dt = 1.0 / rate as f32;
        for slot in &mut self.voices {
            let Some(v) = slot else { continue };
            let data = clip(&self.bank, v.clip);
            let mut finished = false;
            for frame in out.chunks_mut(channels.max(1)) {
                if v.pos >= data.len() as f64 {
                    if !v.looping {
                        finished = true;
                        break;
                    }
                    v.pos %= data.len() as f64;
                }
                v.fade = (v.fade + v.fade_rate * dt).clamp(0.0, 1.0);
                if v.fade <= 0.0 && v.fade_rate < 0.0 {
                    finished = true;
                    break;
                }
                let s = data[v.pos as usize];
                let l = s[0] * v.vol[0] * v.fade;
                let r = s[1] * v.vol[1] * v.fade;
                if frame.len() == 1 {
                    frame[0] += (l + r) * 0.5;
                } else {
                    frame[0] += l;
                    frame[1] += r;
                }
                v.pos += step;
            }
            if finished {
                *slot = None;
            }
        }
        for s in out {
            *s = s.clamp(-1.0, 1.0);
        }
    }

    fn start_loop(&mut self, slot: usize, clip: ClipId, vol: f32, fade_secs: f32) {
        self.voices[slot] = Some(Voice {
            clip,
            pos: 0.0,
            vol: [vol; 2],
            looping: true,
            fade: 0.0,
            fade_rate: 1.0 / fade_secs,
        });
    }

    fn fade_out(&mut self, slot: usize, secs: f32) {
        if let Some(v) = &mut self.voices[slot] {
            v.fade_rate = -1.0 / secs;
        }
    }

    fn set_vol(&mut self, slot: usize, l: f32, r: f32) {
        if let Some(v) = &mut self.voices[slot] {
            v.vol = [l, r];
        }
    }

    fn shot(&mut self, clip: ClipId, l: f32, r: f32) {
        let free = self.voices[BREATH + 1..].iter_mut().find(|v| v.is_none());
        if let Some(slot) = free {
            *slot = Some(Voice {
                clip,
                pos: 0.0,
                vol: [l, r],
                looping: false,
                fade: 1.0,
                fade_rate: 0.0,
            });
        }
    }
}

/// What the director needs to know about the frame.
pub struct Frame<'a> {
    pub time: f32,
    pub dt: f32,
    pub dread: f32,
    pub entity: Option<&'a Entity>,
    pub player: Point,
    pub yaw: f32,
    pub speed: f32,
    pub crouching: bool,
    pub running: bool,
    pub exhausted: bool,
    pub paused: bool,
}

pub struct Audio {
    mixer: Option<Arc<Mutex<Mixer>>>,
    pub mode: Mode,
    volume: f32,
    track: usize,
    dread: f32,
    hunt_level: f32,
    step: f32,
    entity_step: f32,
    entity_click: f32,
    ambient: f32,
    heartbeat: f32,
    breath: f32,
    rng: fastrand::Rng,
}

fn pan_gains(dx: f32, dz: f32, yaw: f32, gain: f32) -> (f32, f32) {
    let d = dx.hypot(dz).max(1e-4);
    let pan = (dx / d * yaw.cos() + dz / d * yaw.sin()).clamp(-1.0, 1.0);
    let angle = (pan + 1.0) * FRAC_PI_4;
    (gain * angle.cos(), gain * angle.sin())
}

impl Audio {
    pub fn silent() -> Self {
        Audio {
            mixer: None,
            mode: Mode::Silent,
            volume: 0.85,
            track: 1,
            dread: 0.0,
            hunt_level: 0.0,
            step: 0.0,
            entity_step: 0.0,
            entity_click: 1.2,
            ambient: 4.5,
            heartbeat: 0.0,
            breath: 0.0,
            rng: fastrand::Rng::new(),
        }
    }

    pub fn attach(&mut self, mixer: Arc<Mutex<Mixer>>) {
        self.mixer = Some(mixer);
        self.restart();
    }

    fn with(&self, f: impl FnOnce(&mut Mixer)) {
        if let Some(m) = &self.mixer {
            // A poisoned lock only means another thread panicked; the mixer is still usable.
            f(&mut m.lock().unwrap_or_else(|e| e.into_inner()));
        }
    }

    /// Applies volume, mute and soundtrack changes.
    pub fn apply(&mut self, s: &Settings) {
        let volume = if s.muted { 0.0 } else { s.volume };
        let restart = s.track != self.track || (self.volume <= 0.001) != (volume <= 0.001);
        self.volume = volume;
        self.track = s.track;
        if restart {
            self.restart();
        } else {
            let v = self.music_volume() * volume;
            self.with(|m| m.set_vol(MUSIC, v, v));
        }
    }

    fn music_volume(&self) -> f32 {
        match self.mode {
            Mode::Menu => 0.68,
            Mode::Death | Mode::Intro => 0.75,
            Mode::Snake => 0.72,
            Mode::Home => 0.62,
            Mode::Game => (0.64 - self.dread * 0.35).max(0.22),
            Mode::Silent => 0.0,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.mode = mode;
            self.restart();
        }
    }

    fn restart(&mut self) {
        let (mode, track, vol) = (self.mode, self.track, self.volume);
        let music = self.music_volume() * vol;
        self.hunt_level = 0.0;
        self.with(|m| {
            for slot in [MUSIC, TENSION, HUNT, HUM, BREATH] {
                m.fade_out(slot, 0.3);
            }
            if vol <= 0.001 {
                return;
            }
            let clip = match mode {
                Mode::Silent => return,
                Mode::Menu => Some(ClipId::Menu),
                Mode::Death => Some(ClipId::Death),
                Mode::Intro => Some(ClipId::Intro),
                Mode::Home => Some(ClipId::Home),
                Mode::Snake => Some(ClipId::Creepy),
                Mode::Game => (track > 0).then(|| ClipId::Track(track - 1)),
            };
            if let Some(clip) = clip {
                m.start_loop(MUSIC, clip, music, 0.6);
            }
            if mode == Mode::Game {
                // "Off" silences the music; the hum and the creature stay.
                if track > 0 {
                    m.start_loop(TENSION, ClipId::Tension, 0.0, 0.4);
                    m.start_loop(HUNT, ClipId::Hunt, 0.0, 0.2);
                }
                m.start_loop(HUM, ClipId::Hum, 0.18 * vol, 0.5);
                m.start_loop(BREATH, ClipId::Breath, 0.0, 0.1);
            }
        });
    }

    pub fn play(&mut self, sfx: Sfx, volume: f32) {
        let v = (volume * self.volume).clamp(0.0, 1.0);
        let id = match sfx {
            Sfx::Click => ClipId::Sfx(0),
            Sfx::Switch => ClipId::Sfx(1),
            Sfx::Heartbeat => ClipId::Sfx(2),
            Sfx::PlayerBreath => ClipId::Sfx(3),
            Sfx::SnakeEat => ClipId::Sfx(4),
            Sfx::Glitch => ClipId::Sfx(5),
            Sfx::PcCrash => ClipId::Sfx(6),
            Sfx::FlashlightClick => ClipId::Sfx(7),
            Sfx::Scare => ClipId::Stinger(self.rng.usize(..3)),
        };
        self.with(|m| m.shot(id, v, v));
    }

    fn span(&mut self, a: f32, b: f32) -> f32 {
        a + self.rng.f32() * (b - a)
    }

    pub fn update(&mut self, f: Frame) {
        if self.mixer.is_none() {
            return;
        }
        self.dread += (f.dread - self.dread) * (f.dt * 3.5).min(1.0);
        let dread = self.dread;
        let vol = self.volume;
        if f.paused {
            self.with(|m| m.set_vol(BREATH, 0.0, 0.0));
            return;
        }
        let hunting = f.entity.is_some_and(|e| e.state.aggressive());

        if self.mode == Mode::Game {
            let base = self.music_volume() * vol;
            let mut tension = ((dread - 0.18) * 0.95).clamp(0.0, 0.75);
            if hunting {
                tension *= 0.65;
            }
            let target = if hunting { 0.78 } else { 0.0 };
            self.hunt_level += (target - self.hunt_level) * (f.dt * 4.0).min(1.0);
            let hunt = self.hunt_level * vol;
            let jitter = 1.0
                + if dread > 0.3 {
                    (f.time * 41.0).sin() * 0.35
                } else {
                    0.0
                };
            let hum = ((0.15 + dread * 0.22) * jitter).min(0.45) * vol;
            self.with(|m| {
                m.set_vol(MUSIC, base, base);
                m.set_vol(TENSION, tension * vol, tension * vol);
                m.set_vol(HUNT, hunt, hunt);
                m.set_vol(HUM, hum, hum);
            });
        }

        if f.speed > 0.25 {
            let (rate, level) = if f.crouching {
                (1.35, 0.14)
            } else if f.running {
                (3.15, 0.52)
            } else {
                (2.05, 0.30)
            };
            self.step += f.dt * rate;
            if self.step >= 1.0 {
                self.step -= 1.0;
                let i = self.rng.usize(..4);
                self.with(|m| m.shot(ClipId::Step(i), level * vol, level * vol));
            }
        } else {
            self.step = self.step.min(0.85);
        }

        if f.exhausted || dread > 0.58 {
            self.breath -= f.dt;
            if self.breath <= 0.0 {
                let level = if f.exhausted {
                    0.42
                } else {
                    ((dread - 0.5) * 0.75).min(0.38)
                };
                self.play(Sfx::PlayerBreath, level);
                self.breath = if f.exhausted {
                    1.15
                } else {
                    (2.4 - dread).max(1.2)
                };
            }
        }

        if dread > 0.24 {
            self.heartbeat -= f.dt;
            if self.heartbeat <= 0.0 {
                self.play(Sfx::Heartbeat, (0.22 + dread.powf(1.3) * 0.85).min(1.0));
                self.heartbeat = (1.18 - dread * 0.82).max(0.36);
            }
        }

        if let Some(e) = f.entity {
            self.creature(e, &f, hunting);
        }

        if self.mode == Mode::Game && self.track > 0 && !hunting {
            self.ambient -= f.dt;
            if self.ambient <= 0.0 {
                let id = if self.rng.bool() {
                    ClipId::Pipe
                } else {
                    ClipId::PhantomSteps
                };
                let angle = (self.span(-0.85, 0.85) + 1.0) * FRAC_PI_4;
                let level = self.span(0.22, 0.44) * vol;
                self.with(|m| m.shot(id, level * angle.cos(), level * angle.sin()));
                self.ambient = self.span(8.5, 18.0);
            }
        }
    }

    /// Breathing, strides and joint clicks, panned and muffled by distance and walls.
    fn creature(&mut self, e: &Entity, f: &Frame, hunting: bool) {
        let vol = self.volume;
        let (dx, dz) = (e.pos.0 - f.player.0, e.pos.1 - f.player.1);
        let dist = dx.hypot(dz);
        let occluded = !e.visible && dist > 5.0;
        let muffle = if occluded { 0.5 } else { 1.0 };

        let breath = if dist < 14.0 {
            let atten = (1.0 - dist / 14.0).powf(1.6) * muffle;
            (atten * if hunting { 0.95 } else { 0.55 }).min(0.85) * vol
        } else {
            0.0
        };
        let (l, r) = pan_gains(dx, dz, f.yaw, breath);
        self.with(|m| m.set_vol(BREATH, l, r));

        let spatial = |max: f32, base: f32| {
            let atten = (1.0 - dist / max).max(0.0).powf(1.65) * muffle;
            pan_gains(dx, dz, f.yaw, (atten * base).min(1.0) * vol)
        };
        if e.moving() {
            self.entity_step -= f.dt;
            if self.entity_step <= 0.0 {
                let (l, r) = spatial(26.0, if hunting { 0.95 } else { 0.72 });
                let i = self.rng.usize(..4);
                if l.max(r) > 0.01 {
                    self.with(|m| m.shot(ClipId::EntityStep(i), l, r));
                }
                self.entity_step = if hunting {
                    self.span(0.24, 0.34)
                } else if e.state == State::Stalk {
                    self.span(0.36, 0.62)
                } else {
                    self.span(0.58, 0.85)
                };
            }
        }
        if dist < 18.0 {
            self.entity_click -= f.dt;
            if self.entity_click <= 0.0 {
                let (l, r) = spatial(18.0, 0.65);
                let i = self.rng.usize(..4);
                if l.max(r) > 0.01 {
                    self.with(|m| m.shot(ClipId::EntityClick(i), l, r));
                }
                self.entity_click = if matches!(e.state, State::Lurk | State::Stalk | State::Hunt) {
                    self.span(0.65, 1.5)
                } else {
                    self.span(2.2, 4.8)
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panning_favours_the_side_the_source_is_on() {
        // Facing east (yaw 90 degrees), something to the south is on the right.
        let (l, r) = pan_gains(0.0, 3.0, std::f32::consts::FRAC_PI_2, 1.0);
        assert!(r > 0.99 && l < 0.01);
    }
}
