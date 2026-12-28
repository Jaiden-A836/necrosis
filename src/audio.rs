//! Mixer and the adaptive sound director. Without a bank it only tracks state.

use crate::level::Point;
use crate::save::Settings;
use crate::synth::{Bank, Clip, Surface, RATE};
use std::f32::consts::FRAC_PI_4;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Silent,
    Menu,
    /// The walk through the wood.
    Woods,
    Game,
    Death,
    Ending,
}

/// One-shot sounds. All but `Scare` index `Bank::sfx` in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Click,
    Switch,
    Heartbeat,
    PlayerBreath,
    FlashlightClick,
    Squelch,
    Pickup,
    Shatter,
    Whisper,
    Door,
    Crash,
    Gasp,
    Pistol,
    Shotgun,
    Magnum,
    Flame,
    Reload,
    Empty,
    /// A bullet or blade going into a body.
    Impact,
    /// Flesh coming apart.
    Tear,
    Blast,
    /// Murmured speech, one for each speaker in `story::Who` order.
    MurmurRick,
    MurmurMika,
    MurmurOkoro,
    MurmurSand,
    MurmurStranger,
    MurmurZero,
    /// A blade cutting air.
    Swing,
    /// A blade going into flesh.
    Stab,
    /// A random stinger.
    Scare,
}

pub const SFX_CLIPS: usize = Sfx::Scare as usize;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClipId {
    Sfx(usize),
    Step(Surface, usize),
    Stride(usize, usize),
    Call(usize, usize),
    Cry(usize),
    Breath(usize),
    Stinger(usize),
    Event(usize),
    Ambience(usize),
    Track(usize),
    Tension,
    Hunt,
    Menu,
    Woods,
    Death,
    Ending,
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
const BED: usize = 3;
const BREATH: usize = 4;
const CHANNELS: usize = 24;

pub struct Mixer {
    bank: Arc<Bank>,
    voices: [Option<Voice>; CHANNELS],
}

fn clip(bank: &Bank, id: ClipId) -> &Clip {
    let at = |list: &'_ [Clip], i: usize| i % list.len();
    match id {
        ClipId::Sfx(i) => &bank.sfx[at(&bank.sfx, i)],
        ClipId::Step(s, i) => {
            let takes = &bank.steps[s as usize];
            &takes[at(takes, i)]
        }
        ClipId::Stride(k, i) => {
            let takes = &bank.voices[k].steps;
            &takes[at(takes, i)]
        }
        ClipId::Call(k, i) => {
            let takes = &bank.voices[k].calls;
            &takes[at(takes, i)]
        }
        ClipId::Cry(k) => &bank.voices[k].cry,
        ClipId::Breath(k) => &bank.voices[k].breath,
        ClipId::Stinger(i) => &bank.stingers[at(&bank.stingers, i)],
        ClipId::Event(i) => &bank.events[at(&bank.events, i)],
        ClipId::Ambience(i) => &bank.ambience[at(&bank.ambience, i)],
        ClipId::Track(i) => &bank.tracks[at(&bank.tracks, i)],
        ClipId::Tension => &bank.tension,
        ClipId::Hunt => &bank.hunt,
        ClipId::Menu => &bank.menu,
        ClipId::Woods => &bank.woods,
        ClipId::Death => &bank.death,
        ClipId::Ending => &bank.ending,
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
        // Soft limit, so a pile-up of frights saturates instead of crackling.
        for s in out {
            if s.abs() > 0.7 {
                *s = s.signum() * (0.7 + 0.3 * ((s.abs() - 0.7) / 0.3).tanh());
            }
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

pub const MURMURS: [Sfx; 6] = [
    Sfx::MurmurRick,
    Sfx::MurmurMika,
    Sfx::MurmurOkoro,
    Sfx::MurmurSand,
    Sfx::MurmurStranger,
    Sfx::MurmurZero,
];

/// The nearest thing that can be heard.
#[derive(Clone, Copy, Debug)]
pub struct Creature {
    /// Which of the synthesized voices it uses.
    pub voice: usize,
    pub pos: Point,
    pub moving: bool,
    pub hunting: bool,
    /// Behind a wall.
    pub muffled: bool,
}

/// What the director needs to know about the frame.
pub struct Frame {
    pub time: f32,
    pub dt: f32,
    pub dread: f32,
    pub creature: Option<Creature>,
    pub player: Point,
    pub yaw: f32,
    pub speed: f32,
    pub crouching: bool,
    pub running: bool,
    pub exhausted: bool,
    pub paused: bool,
    pub surface: Surface,
}

pub struct Audio {
    mixer: Option<Arc<Mutex<Mixer>>>,
    pub mode: Mode,
    volume: f32,
    track: usize,
    /// Which level's ambience and monster are loaded.
    place: usize,
    creature: usize,
    dread: f32,
    hunt_level: f32,
    step: f32,
    stride: f32,
    call: f32,
    event: f32,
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
            place: 0,
            creature: 0,
            dread: 0.0,
            hunt_level: 0.0,
            step: 0.0,
            stride: 0.0,
            call: 1.2,
            event: 6.0,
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
            Mode::Menu | Mode::Woods => 0.75,
            Mode::Death | Mode::Ending => 0.75,
            Mode::Game => (0.55 - self.dread * 0.35).max(0.15),
            Mode::Silent => 0.0,
        }
    }

    /// Chooses the ambience and monster for the next time the game plays.
    pub fn set_level(&mut self, place: usize, creature: usize) {
        if (place, creature) != (self.place, self.creature) {
            (self.place, self.creature) = (place, creature);
            if self.mode == Mode::Game {
                self.restart();
            }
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
        let (place, creature) = (self.place, self.creature);
        let music = self.music_volume() * vol;
        self.hunt_level = 0.0;
        self.with(|m| {
            for slot in [MUSIC, TENSION, HUNT, BED, BREATH] {
                m.fade_out(slot, 0.3);
            }
            if vol <= 0.001 {
                return;
            }
            let clip = match mode {
                Mode::Silent => return,
                Mode::Menu => Some(ClipId::Menu),
                Mode::Woods => Some(ClipId::Woods),
                Mode::Death => Some(ClipId::Death),
                Mode::Ending => Some(ClipId::Ending),
                Mode::Game => (track > 0).then(|| ClipId::Track(track - 1)),
            };
            if let Some(clip) = clip {
                m.start_loop(MUSIC, clip, music, 1.5);
            }
            if mode == Mode::Game {
                // "Off" silences the music; the place and the creature stay.
                if track > 0 {
                    m.start_loop(TENSION, ClipId::Tension, 0.0, 0.4);
                    m.start_loop(HUNT, ClipId::Hunt, 0.0, 0.2);
                }
                m.start_loop(BED, ClipId::Ambience(place), 0.5 * vol, 1.5);
                m.start_loop(BREATH, ClipId::Breath(creature), 0.0, 0.1);
            }
        });
    }

    pub fn play(&mut self, sfx: Sfx, volume: f32) {
        let v = (volume * self.volume).clamp(0.0, 1.0);
        let id = match sfx {
            Sfx::Scare => ClipId::Stinger(self.rng.usize(..3)),
            other => ClipId::Sfx(other as usize),
        };
        self.with(|m| m.shot(id, v, v));
    }

    pub fn footstep(&mut self, surface: Surface, volume: f32) {
        let v = (volume * self.volume).clamp(0.0, 1.0);
        let id = ClipId::Step(surface, self.rng.usize(..4));
        self.with(|m| m.shot(id, v, v));
    }

    /// The monster's scream or roar.
    pub fn cry(&mut self, voice: usize, volume: f32) {
        let v = (volume * self.volume).clamp(0.0, 1.0);
        self.with(|m| m.shot(ClipId::Cry(voice), v, v));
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
        let hunting = f.creature.is_some_and(|c| c.hunting);

        if self.mode == Mode::Game {
            let base = self.music_volume() * vol;
            let mut tension = ((dread - 0.2) * 0.9).clamp(0.0, 0.7);
            if hunting {
                tension *= 0.5;
            }
            let target = if hunting { 0.7 } else { 0.0 };
            self.hunt_level += (target - self.hunt_level) * (f.dt * 4.0).min(1.0);
            let hunt = self.hunt_level * vol;
            // The place seems to hold its breath when something is close.
            let jitter = 1.0
                + if dread > 0.3 {
                    (f.time * 7.0).sin() * 0.2
                } else {
                    0.0
                };
            let bed = ((0.55 - dread * 0.25) * jitter).clamp(0.1, 0.6) * vol;
            self.with(|m| {
                m.set_vol(MUSIC, base, base);
                m.set_vol(TENSION, tension * vol, tension * vol);
                m.set_vol(HUNT, hunt, hunt);
                m.set_vol(BED, bed, bed);
            });
        }

        if f.speed > 0.25 {
            let (rate, level) = if f.crouching {
                (1.35, 0.18)
            } else if f.running {
                (3.15, 0.75)
            } else {
                (2.05, 0.42)
            };
            self.step += f.dt * rate;
            if self.step >= 1.0 {
                self.step -= 1.0;
                let id = ClipId::Step(f.surface, self.rng.usize(..4));
                self.with(|m| m.shot(id, level * vol, level * vol));
            }
        } else {
            self.step = self.step.min(0.85);
        }

        if f.exhausted || dread > 0.58 {
            self.breath -= f.dt;
            if self.breath <= 0.0 {
                let level = if f.exhausted {
                    0.6
                } else {
                    ((dread - 0.5) * 0.9).min(0.45)
                };
                self.play(Sfx::PlayerBreath, level);
                self.breath = if f.exhausted {
                    1.25
                } else {
                    (2.6 - dread).max(1.4)
                };
            }
        }

        if dread > 0.24 {
            self.heartbeat -= f.dt;
            if self.heartbeat <= 0.0 {
                self.play(Sfx::Heartbeat, (0.2 + dread.powf(1.3) * 0.8).min(1.0));
                self.heartbeat = (1.18 - dread * 0.75).max(0.4);
            }
        }

        match f.creature {
            Some(c) => self.creature(c, &f),
            None => self.with(|m| m.set_vol(BREATH, 0.0, 0.0)),
        }

        if self.mode == Mode::Game && !hunting {
            self.event -= f.dt;
            if self.event <= 0.0 {
                let id = ClipId::Event(self.rng.usize(..6));
                let angle = (self.span(-0.9, 0.9) + 1.0) * FRAC_PI_4;
                let level = self.span(0.10, 0.24) * vol;
                self.with(|m| m.shot(id, level * angle.cos(), level * angle.sin()));
                self.event = self.span(16.0, 34.0);
            }
        }
    }

    /// Breathing, strides and calls, panned and muffled by distance and walls.
    fn creature(&mut self, c: Creature, f: &Frame) {
        let (vol, hunting, kind) = (self.volume, c.hunting, c.voice);
        if kind != self.creature {
            self.creature = kind;
            self.with(|m| m.start_loop(BREATH, ClipId::Breath(kind), 0.0, 0.2));
        }
        let (dx, dz) = (c.pos.0 - f.player.0, c.pos.1 - f.player.1);
        let dist = dx.hypot(dz);
        let muffle = if c.muffled && dist > 5.0 { 0.55 } else { 1.0 };

        let breath = if dist < 15.0 {
            let atten = (1.0 - dist / 15.0).powf(1.5) * muffle;
            (atten * if hunting { 1.0 } else { 0.7 }).min(0.9) * vol
        } else {
            0.0
        };
        let (l, r) = pan_gains(dx, dz, f.yaw, breath);
        self.with(|m| m.set_vol(BREATH, l, r));

        let spatial = |max: f32, base: f32| {
            let atten = (1.0 - dist / max).max(0.0).powf(1.5) * muffle;
            pan_gains(dx, dz, f.yaw, (atten * base).min(1.0) * vol)
        };
        if c.moving {
            self.stride -= f.dt;
            if self.stride <= 0.0 {
                let (l, r) = spatial(28.0, if hunting { 1.0 } else { 0.75 });
                let id = ClipId::Stride(kind, self.rng.usize(..4));
                if l.max(r) > 0.01 {
                    self.with(|m| m.shot(id, l, r));
                }
                self.stride = if hunting {
                    self.span(0.26, 0.36)
                } else {
                    self.span(0.62, 0.9)
                };
            }
        }
        if dist < 22.0 {
            self.call -= f.dt;
            if self.call <= 0.0 {
                let (l, r) = spatial(22.0, 0.8);
                let id = ClipId::Call(kind, self.rng.usize(..4));
                if l.max(r) > 0.01 {
                    self.with(|m| m.shot(id, l, r));
                }
                self.call = if hunting {
                    self.span(1.1, 2.4)
                } else {
                    self.span(3.0, 6.5)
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
