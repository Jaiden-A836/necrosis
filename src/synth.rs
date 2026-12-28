//! Offline synthesis of every sound and music loop. Nothing is loaded from disk.
//!
//! The palette is physical rather than electronic: noise through resonators,
//! bowed and struck strings, formant voices and one dense stereo reverb.

use std::f32::consts::{PI, TAU};

pub const RATE: u32 = 44100;
const SR: f32 = RATE as f32;

/// Interleaved-by-frame stereo clip.
pub type Clip = Vec<[f32; 2]>;

/// What the player is walking on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Carpet,
    Tile,
    Water,
    Glass,
    Flesh,
    Earth,
}

pub const SURFACES: usize = 6;
/// Levels with their own ambience.
pub const PLACES: usize = 6;
/// Monsters with their own voice.
pub const CREATURES: usize = 6;

/// Everything one monster sounds like.
pub struct Voice {
    pub breath: Clip,
    pub steps: Vec<Clip>,
    pub calls: Vec<Clip>,
    pub cry: Clip,
}

pub struct Bank {
    /// In the order of `audio::Sfx`.
    pub sfx: Vec<Clip>,
    /// Indexed by `Surface`, four takes each.
    pub steps: Vec<Vec<Clip>>,
    pub voices: Vec<Voice>,
    pub stingers: Vec<Clip>,
    /// Distant one-off noises of the building.
    pub events: Vec<Clip>,
    /// One bed per level.
    pub ambience: Vec<Clip>,
    pub tracks: Vec<Clip>,
    pub tension: Clip,
    pub hunt: Clip,
    pub menu: Clip,
    pub woods: Clip,
    pub death: Clip,
    pub ending: Clip,
}

// ---------------------------------------------------------------- primitives

#[derive(Clone)]
struct Rng(fastrand::Rng);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(fastrand::Rng::with_seed(seed))
    }
    /// White noise in -1..1.
    fn noise(&mut self) -> f32 {
        self.0.f32() * 2.0 - 1.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.0.f32() * (b - a)
    }
}

/// A state-variable filter whose cutoff may move every sample.
#[derive(Default, Clone, Copy)]
struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    /// Returns (low, band, high).
    fn run(&mut self, x: f32, freq: f32, q: f32) -> (f32, f32, f32) {
        let g = (PI * freq.clamp(20.0, SR * 0.45) / SR).tan();
        let k = 1.0 / q.max(0.3);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1, x - k * v1 - v2)
    }
    fn low(&mut self, x: f32, freq: f32, q: f32) -> f32 {
        self.run(x, freq, q).0
    }
    fn band(&mut self, x: f32, freq: f32, q: f32) -> f32 {
        // Unity gain at the centre frequency.
        self.run(x, freq, q).1 / q.max(0.3)
    }
    fn high(&mut self, x: f32, freq: f32, q: f32) -> f32 {
        self.run(x, freq, q).2
    }
}

fn samples(secs: f32) -> usize {
    (secs * SR) as usize
}

fn render(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..samples(secs)).map(|i| f(i as f32 / SR)).collect()
}

fn mix(into: &mut [f32], from: &[f32], at: f32, gain: f32) {
    let start = samples(at);
    for (a, b) in into.iter_mut().skip(start).zip(from) {
        *a += b * gain;
    }
}

/// Eight-line feedback delay network. Returns a decorrelated stereo pair.
fn reverb(sig: &[f32], secs: f32, damp: f32, wet: f32) -> Clip {
    const DELAYS: [usize; 8] = [1423, 1777, 2137, 2539, 2903, 3343, 3761, 4177];
    let mut lines: Vec<Vec<f32>> = DELAYS.iter().map(|&d| vec![0.0; d]).collect();
    let gains = DELAYS.map(|d| 10f32.powf(-3.0 * d as f32 / (secs * SR)));
    let mut pos = [0usize; 8];
    let mut store = [0.0f32; 8];
    let mut out = Vec::with_capacity(sig.len());
    for &x in sig {
        let mut v = [0.0f32; 8];
        for i in 0..8 {
            store[i] += (lines[i][pos[i]] - store[i]) * (1.0 - damp);
            v[i] = store[i] * gains[i];
        }
        // Householder mixing keeps the energy while scattering it.
        let mean = v.iter().sum::<f32>() * 0.25;
        for i in 0..8 {
            lines[i][pos[i]] = x * 0.35 + v[i] - mean;
            pos[i] = (pos[i] + 1) % DELAYS[i];
        }
        let l = v[0] - v[2] + v[4] - v[6];
        let r = v[1] - v[3] + v[5] - v[7];
        out.push([x * (1.0 - wet) + l * wet, x * (1.0 - wet) + r * wet]);
    }
    out
}

/// Scales so the loudest sample sits at `peak`.
fn normalize(mut clip: Clip, peak: f32) -> Clip {
    let max = clip.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 1e-6 {
        for f in &mut clip {
            f[0] *= peak / max;
            f[1] *= peak / max;
        }
    }
    clip
}

/// A dry signal in a room, with a short fade so it never ends on a click.
fn space(mut sig: Vec<f32>, tail: f32, secs: f32, wet: f32, peak: f32) -> Clip {
    sig.resize(sig.len() + samples(tail), 0.0);
    let mut clip = reverb(&sig, secs, 0.35, wet);
    let fade = samples(0.02).min(clip.len());
    let n = clip.len();
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        clip[n - 1 - i] = clip[n - 1 - i].map(|s| s * k);
    }
    normalize(clip, peak)
}

/// Turns a clip rendered `overlap` seconds too long into a seamless loop.
fn seamless(mut clip: Clip, overlap: f32) -> Clip {
    let x = samples(overlap).min(clip.len() / 2);
    let tail = clip.split_off(clip.len() - x);
    for (i, t) in tail.into_iter().enumerate() {
        let k = i as f32 / x as f32 * PI * 0.5;
        clip[i] = [0, 1].map(|c| clip[i][c] * k.sin() + t[c] * k.cos());
    }
    clip
}

const OVERLAP: f32 = 2.5;

/// A looping bed: `sig` must be `OVERLAP` seconds longer than the loop.
fn bed(sig: Vec<f32>, secs: f32, wet: f32, peak: f32) -> Clip {
    normalize(seamless(reverb(&sig, secs, 0.45, wet), OVERLAP), peak)
}

// ---------------------------------------------------------------- instruments

/// A bowed string: a drifting sawtooth through body resonances and bow noise.
fn bowed(freq: f32, secs: f32, swell: f32, rng: &mut Rng) -> Vec<f32> {
    let (mut phase, mut body, mut air, mut tone) =
        (0.0f32, Svf::default(), Svf::default(), Svf::default());
    let rate = rng.range(3.8, 5.6);
    render(secs, |t| {
        let drift = 1.0 + 0.006 * (TAU * rate * t).sin() + 0.004 * (TAU * 0.31 * t).sin();
        phase = (phase + freq * drift / SR).fract();
        let saw = phase * 2.0 - 1.0 + air.band(rng.noise(), freq * 6.0, 1.2) * 0.9;
        let env = (t / swell).min(1.0) * ((secs - t) / swell).clamp(0.0, 1.0);
        let dark = tone.low(saw, freq * 4.0 + 500.0 * env, 0.7);
        (dark * 0.6 + body.band(saw, 420.0, 4.0)) * env
    })
}

/// Struck metal or a cracked bell: inharmonic partials dying at their own rates.
fn bell(freq: f32, secs: f32, fall: f32) -> Vec<f32> {
    let partials = [
        (1.0, 1.0),
        (2.32, 0.6),
        (3.87, 0.4),
        (5.43, 0.25),
        (7.1, 0.15),
    ];
    render(secs, |t| {
        partials
            .iter()
            .map(|&(ratio, gain)| {
                let beat = 1.0 + 0.0015 * ratio;
                ((TAU * freq * ratio * t).sin() + (TAU * freq * ratio * beat * t).sin())
                    * gain
                    * (-t * fall * ratio.sqrt()).exp()
            })
            .sum::<f32>()
            * (t * 400.0).min(1.0)
            * 0.2
    })
}

/// A throat: pulses with jitter through three moving formants.
fn voice(
    secs: f32,
    pitch: impl Fn(f32) -> f32,
    formants: impl Fn(f32) -> [f32; 3],
    rough: f32,
    breath: f32,
    rng: &mut Rng,
) -> Vec<f32> {
    let mut f = [Svf::default(); 3];
    let (mut phase, mut jitter) = (0.0f32, 1.0f32);
    render(secs, |t| {
        phase += pitch(t) * jitter / SR;
        if phase >= 1.0 {
            phase -= 1.0;
            jitter = 1.0 + rng.noise() * rough;
        }
        let pulse = if phase < 0.35 {
            (PI * phase / 0.35).sin()
        } else {
            0.0
        };
        let src = pulse * 2.0 - 0.45 + rng.noise() * breath;
        let at = formants(t);
        (0..3)
            .map(|i| f[i].band(src, at[i], 7.0 + i as f32 * 2.0) * [3.0, 2.0, 1.2][i])
            .sum()
    })
}

/// A short burst of noise around one frequency.
fn burst(secs: f32, freq: f32, q: f32, attack: f32, fall: f32, rng: &mut Rng) -> Vec<f32> {
    let mut f = Svf::default();
    render(secs, |t| {
        f.band(rng.noise(), freq, q) * (t * attack).min(1.0) * (-t * fall).exp() * q.max(1.0)
    })
}

/// A falling low tone: footfall, heart or impact.
fn thump(secs: f32, freq: f32, drop: f32, fall: f32) -> Vec<f32> {
    let mut phase = 0.0;
    render(secs, |t| {
        phase += TAU * freq * (1.0 + drop * (-t * 30.0).exp()) / SR;
        f32::sin(phase) * (-t * fall).exp() * (t * 800.0).min(1.0)
    })
}

/// Wet, sucking movement: many tiny resonant bubbles.
fn wet(secs: f32, count: usize, low: f32, high: f32, rng: &mut Rng) -> Vec<f32> {
    let mut out = vec![0.0; samples(secs)];
    for _ in 0..count {
        // Pitch that falls through noise: a rising clean tone reads as water.
        let from = rng.range(low, high);
        let mut phase = 0.0;
        let mut grit = Svf::default();
        let fall = rng.range(2.0, 9.0);
        let blip = render(rng.range(0.015, 0.07), |t| {
            phase += TAU * from / (1.0 + fall * t * 4.0) / SR;
            let flesh = grit.low(rng.noise(), from * 3.0, 1.2);
            (f32::sin(phase) * 0.4 + flesh) * (-t * 70.0).exp() * (t * 900.0).min(1.0)
        });
        let at = rng.range(0.0, secs * 0.85);
        mix(&mut out, &blip, at, rng.range(0.2, 1.0));
    }
    let mut slosh = burst(secs, low * 1.6, 1.5, 30.0, 4.0 / secs, rng);
    mix(&mut slosh, &out, 0.0, 0.7);
    slosh
}

/// Stick-slip friction: an old hinge, a branch, a rope under load.
fn creak(secs: f32, freq: f32, rng: &mut Rng) -> Vec<f32> {
    let (mut a, mut b) = (Svf::default(), Svf::default());
    let mut phase = 0.0;
    let wander = rng.range(0.6, 1.4);
    render(secs, |t| {
        let k = t / secs;
        phase += (18.0 + 50.0 * (PI * k * wander).sin().abs() + rng.noise() * 14.0) / SR;
        let mut tick = 0.0;
        if phase >= 1.0 {
            phase -= 1.0;
            tick = rng.range(0.5, 1.0);
        }
        (a.band(tick, freq * (1.0 + 0.3 * k), 30.0) + b.band(tick, freq * 2.7, 22.0) * 0.6)
            * (PI * k).sin()
            * 14.0
    })
}

/// Wind that gusts and whistles.
fn wind(secs: f32, centre: f32, q: f32, rng: &mut Rng) -> Vec<f32> {
    let (mut f, mut g) = (Svf::default(), Svf::default());
    let (p1, p2) = (rng.range(0.0, TAU), rng.range(0.0, TAU));
    render(secs, |t| {
        let gust = 0.55 + 0.3 * (TAU * 0.071 * t + p1).sin() + 0.15 * (TAU * 0.19 * t + p2).sin();
        let n = rng.noise();
        let low = f.low(n, centre * 0.7, 0.7) * 0.8;
        let whistle = g.band(n, centre * (0.8 + gust), q) * q.sqrt() * 0.5;
        (low + whistle) * gust
    })
}

/// Stacked, slightly detuned sines: the floor of every bed.
fn drone(secs: f32, notes: &[(f32, f32)]) -> Vec<f32> {
    render(secs, |t| {
        notes
            .iter()
            .enumerate()
            .map(|(i, &(freq, gain))| {
                let slow = 0.7 + 0.3 * (TAU * (0.043 + 0.017 * i as f32) * t + i as f32).sin();
                ((TAU * freq * t).sin() + 0.6 * (TAU * freq * 1.004 * t).sin()) * gain * slow
            })
            .sum()
    })
}

/// Scatters copies of one-shots through a bed.
fn scatter(
    into: &mut [f32],
    count: usize,
    gain: (f32, f32),
    rng: &mut Rng,
    mut make: impl FnMut(&mut Rng) -> Vec<f32>,
) {
    let secs = into.len() as f32 / SR;
    for i in 0..count {
        let slot = secs / count as f32;
        let at = slot * i as f32 + rng.range(0.0, slot * 0.8);
        let hit = make(rng);
        let level = rng.range(gain.0, gain.1);
        mix(into, &hit, at, level);
    }
}

// ---------------------------------------------------------------- the player

fn step(surface: Surface, rng: &mut Rng) -> Clip {
    let heel = thump(0.14, rng.range(62.0, 80.0), 0.8, 34.0);
    let mut out = vec![0.0; samples(0.3)];
    match surface {
        Surface::Carpet => {
            mix(&mut out, &heel, 0.0, 0.8);
            let brush = burst(0.14, rng.range(500.0, 750.0), 0.8, 90.0, 30.0, rng);
            mix(&mut out, &brush, 0.01, 0.5);
        }
        Surface::Tile => {
            mix(&mut out, &heel, 0.0, 0.5);
            let tap = burst(0.05, rng.range(1900.0, 2600.0), 3.0, 900.0, 110.0, rng);
            mix(&mut out, &tap, 0.0, 0.8);
            let toe = burst(0.05, rng.range(1100.0, 1500.0), 2.0, 700.0, 90.0, rng);
            mix(&mut out, &toe, 0.07, 0.35);
        }
        Surface::Water => {
            mix(&mut out, &wet(0.26, 14, 260.0, 1400.0, rng), 0.0, 0.8);
            let slap = burst(0.12, 2400.0, 0.7, 300.0, 30.0, rng);
            mix(&mut out, &slap, 0.0, 0.5);
        }
        Surface::Glass => {
            mix(&mut out, &heel, 0.0, 0.5);
            for _ in 0..9 {
                let shard = bell(rng.range(2200.0, 6500.0), 0.08, 45.0);
                mix(&mut out, &shard, rng.range(0.0, 0.14), rng.range(0.1, 0.5));
            }
            let grit = burst(0.18, 4200.0, 1.0, 80.0, 16.0, rng);
            mix(&mut out, &grit, 0.0, 0.6);
        }
        Surface::Flesh => {
            mix(&mut out, &heel, 0.0, 0.7);
            mix(&mut out, &wet(0.24, 9, 120.0, 520.0, rng), 0.0, 0.9);
        }
        Surface::Earth => {
            mix(&mut out, &heel, 0.0, 0.7);
            for _ in 0..12 {
                let leaf = burst(0.03, rng.range(1500.0, 5200.0), 2.0, 600.0, 140.0, rng);
                mix(&mut out, &leaf, rng.range(0.0, 0.16), rng.range(0.1, 0.45));
            }
        }
    }
    space(out, 0.25, 0.6, 0.2, 0.55)
}

fn heartbeat() -> Clip {
    let mut out = thump(0.5, 46.0, 0.7, 22.0);
    mix(&mut out, &thump(0.3, 40.0, 0.6, 26.0), 0.17, 0.7);
    space(out, 0.1, 0.4, 0.08, 0.9)
}

/// One breath in, one out.
fn breathing(secs: f32, pitch: f32, catch: f32, rng: &mut Rng) -> Vec<f32> {
    let (mut a, mut b) = (Svf::default(), Svf::default());
    render(secs, |t| {
        let k = t / secs;
        let (env, f) = if k < 0.4 {
            ((PI * k / 0.4).sin(), pitch * (1.2 + k))
        } else {
            (
                (PI * (k - 0.4) / 0.6).sin().max(0.0) * 0.8,
                pitch * (1.1 - 0.4 * k),
            )
        };
        let shake = 1.0 - catch * (TAU * 23.0 * t).sin().max(0.0);
        let n = rng.noise();
        (a.band(n, f, 3.0) * 2.0 + b.band(n, f * 2.8, 4.0)) * env * env * shake
    })
}

/// Guns and what they do, in the order of `audio::Sfx`.
fn arms(rng: &mut Rng) -> Vec<Clip> {
    let shot = |crack: f32, boom: f32, len: f32, rng: &mut Rng| {
        let mut sig = burst(len, crack, 0.7, 4000.0, 22.0 / len, rng);
        mix(&mut sig, &thump(len, boom, 1.4, 9.0 / len), 0.0, 1.6);
        space(tear(sig, 2.5), 0.9, 1.1, 0.28, 0.9)
    };
    let pistol = shot(1800.0, 110.0, 0.35, rng);
    let shotgun = shot(900.0, 70.0, 0.6, rng);
    let magnum = shot(1200.0, 55.0, 0.8, rng);
    let flame = {
        let mut low = Svf::default();
        let sig = render(0.3, |t| low.low(rng.noise(), 900.0, 0.8) * (1.0 - t / 0.3));
        space(sig, 0.1, 0.3, 0.1, 0.45)
    };
    let mut reload = burst(0.06, 2400.0, 6.0, 900.0, 60.0, rng);
    reload.resize(samples(0.7), 0.0);
    mix(
        &mut reload,
        &burst(0.1, 900.0, 7.0, 600.0, 40.0, rng),
        0.35,
        0.9,
    );
    mix(
        &mut reload,
        &burst(0.05, 3100.0, 6.0, 900.0, 80.0, rng),
        0.55,
        0.7,
    );
    let empty = burst(0.05, 2600.0, 8.0, 2000.0, 110.0, rng);
    let mut hit = wet(0.18, 14, 120.0, 900.0, rng);
    mix(&mut hit, &thump(0.18, 90.0, 0.8, 28.0), 0.0, 1.0);
    let mut rip = wet(0.6, 60, 200.0, 2200.0, rng);
    mix(
        &mut rip,
        &burst(0.3, 700.0, 1.0, 200.0, 9.0, rng),
        0.02,
        0.8,
    );
    let mut blast = burst(1.1, 300.0, 0.6, 2000.0, 4.0, rng);
    mix(&mut blast, &thump(1.1, 45.0, 2.0, 3.5), 0.0, 1.8);
    vec![
        pistol,
        shotgun,
        magnum,
        flame,
        space(reload, 0.2, 0.3, 0.1, 0.4),
        space(empty, 0.1, 0.2, 0.08, 0.45),
        space(hit, 0.15, 0.3, 0.12, 0.6),
        space(rip, 0.3, 0.5, 0.15, 0.7),
        space(tear(blast, 3.0), 1.4, 1.8, 0.35, 0.95),
    ]
}

/// A short run of wordless syllables. Each speaker has a pitch and a manner;
/// Sand is heard through a radio.
fn murmur(who: usize, rng: &mut Rng) -> Clip {
    const PITCH: [f32; 6] = [108.0, 205.0, 180.0, 130.0, 96.0, 285.0];
    let mut sig = vec![0.0; samples(1.5)];
    let mut at = 0.02;
    while at < 1.2 {
        let len = rng.range(0.09, 0.2);
        let pitch = PITCH[who % 6] * rng.range(0.9, 1.18);
        let open = rng.range(0.0, 1.0);
        let syllable = voice(
            len,
            move |t| pitch * (1.0 - 0.15 * t / len),
            move |_| [350.0 + 380.0 * open, 1100.0 + 700.0 * open, 2600.0],
            0.12,
            0.08,
            rng,
        );
        let soft = env_of(syllable, 0.02, 0.05);
        mix(&mut sig, &soft, at, rng.range(0.6, 1.0));
        at += len + rng.range(0.0, 0.08);
    }
    if who == 3 {
        let (mut band, mut hiss) = (Svf::default(), Svf::default());
        for s in &mut sig {
            *s = band.band(*s * 3.0, 1500.0, 2.0).clamp(-0.5, 0.5)
                + hiss.high(rng.noise(), 3000.0, 0.7) * 0.02;
        }
    }
    space(sig, 0.15, 0.35, 0.1, 0.42)
}

/// Sounds in the order of `audio::Sfx`.
fn effects() -> Vec<Clip> {
    let rng = &mut Rng::new(11);
    // Menu cursor: a knuckle on dead wood.
    let mut click = burst(0.09, 900.0, 9.0, 900.0, 60.0, rng);
    mix(&mut click, &thump(0.09, 130.0, 0.4, 50.0), 0.0, 0.5);
    // Menu choice: a latch dropping.
    let mut switch = burst(0.2, 520.0, 7.0, 900.0, 30.0, rng);
    mix(&mut switch, &thump(0.2, 70.0, 1.2, 20.0), 0.0, 0.9);
    mix(&mut switch, &bell(410.0, 0.2, 18.0), 0.02, 0.25);
    let mut torch = burst(0.03, 3200.0, 4.0, 2000.0, 160.0, rng);
    torch.resize(samples(0.09), 0.0);
    mix(
        &mut torch,
        &burst(0.03, 2100.0, 4.0, 2000.0, 160.0, rng),
        0.045,
        0.6,
    );
    let squelch = wet(0.7, 40, 90.0, 700.0, rng);
    // Taking something: a dull metallic lift and one low bell.
    let mut pickup = burst(0.1, 2300.0, 5.0, 300.0, 40.0, rng);
    pickup.resize(samples(1.0), 0.0);
    mix(&mut pickup, &bell(293.7, 0.9, 3.5), 0.03, 0.7);
    let mut shatter = burst(0.25, 3800.0, 0.8, 900.0, 18.0, rng);
    shatter.resize(samples(0.8), 0.0);
    for _ in 0..26 {
        let at = rng.range(0.0, 0.45).powf(1.6);
        let shard = bell(rng.range(1800.0, 7000.0), 0.2, 26.0);
        mix(&mut shatter, &shard, at, rng.range(0.1, 0.6));
    }
    // Something saying almost-words.
    let mut whisper = vec![0.0; samples(2.4)];
    for i in 0..7 {
        let f = rng.range(1400.0, 3200.0);
        let syllable = burst(rng.range(0.12, 0.3), f, 5.0, 18.0, 9.0, rng);
        mix(
            &mut whisper,
            &syllable,
            0.1 + i as f32 * 0.29,
            rng.range(0.4, 1.0),
        );
    }
    let mut door = creak(1.6, 340.0, rng);
    door.resize(samples(2.6), 0.0);
    mix(&mut door, &thump(1.0, 38.0, 1.5, 4.5), 1.55, 1.4);
    mix(
        &mut door,
        &burst(0.5, 240.0, 1.0, 400.0, 9.0, rng),
        1.55,
        0.8,
    );
    let mut crash = thump(1.2, 44.0, 2.0, 4.0);
    mix(
        &mut crash,
        &burst(0.9, 700.0, 0.6, 600.0, 6.0, rng),
        0.0,
        1.1,
    );
    mix(&mut crash, &wet(0.6, 20, 100.0, 500.0, rng), 0.05, 0.7);
    let gasp = voice(
        0.55,
        |t| 190.0 + 260.0 * t,
        |_| [700.0, 1700.0, 2900.0],
        0.08,
        1.6,
        rng,
    )
    .into_iter()
    .enumerate()
    .map(|(i, s)| {
        let k = i as f32 / samples(0.55) as f32;
        s * (PI * k.sqrt()).sin()
    })
    .collect();

    // A blade through air: hiss that rises and is gone.
    let mut air = Svf::default();
    let swing = render(0.22, |t| {
        let k = t / 0.22;
        air.band(rng.noise(), 900.0 + 3600.0 * k, 2.0) * (PI * k).sin().powi(2)
    });
    // And into something: a dull punch, a short tear.
    let mut stab = thump(0.3, 95.0, 1.4, 22.0);
    mix(
        &mut stab,
        &burst(0.12, 1500.0, 0.9, 700.0, 30.0, rng),
        0.0,
        0.9,
    );
    mix(&mut stab, &wet(0.22, 14, 80.0, 420.0, rng), 0.02, 0.8);

    let mut all = vec![
        space(click, 0.1, 0.5, 0.18, 0.4),
        space(switch, 0.6, 1.2, 0.3, 0.6),
        heartbeat(),
        space(breathing(1.1, 900.0, 0.2, rng), 0.2, 0.5, 0.12, 0.5),
        space(torch, 0.15, 0.4, 0.12, 0.5),
        space(squelch, 0.5, 1.0, 0.25, 0.8),
        space(pickup, 1.2, 2.5, 0.45, 0.6),
        space(shatter, 0.9, 1.6, 0.35, 0.8),
        space(whisper, 1.5, 3.0, 0.5, 0.6),
        space(door, 2.0, 3.5, 0.4, 0.9),
        space(crash, 1.6, 2.8, 0.35, 0.95),
        space(gasp, 0.6, 1.4, 0.3, 0.6),
    ];
    all.extend(arms(rng));
    all.extend((0..6).map(|i| murmur(i, rng)));
    all.push(space(swing, 0.15, 0.4, 0.1, 0.5));
    all.push(space(stab, 0.3, 0.6, 0.15, 0.85));
    all
}

// ---------------------------------------------------------------- monsters

fn env_of(sig: Vec<f32>, attack: f32, release: f32) -> Vec<f32> {
    let secs = sig.len() as f32 / SR;
    sig.into_iter()
        .enumerate()
        .map(|(i, s)| {
            let t = i as f32 / SR;
            s * (t / attack).min(1.0) * ((secs - t) / release).clamp(0.0, 1.0)
        })
        .collect()
}

/// Drives a signal into soft clipping.
fn tear(sig: Vec<f32>, drive: f32) -> Vec<f32> {
    sig.into_iter().map(|s| (s * drive).tanh()).collect()
}

fn breath_loop(sig: Vec<f32>) -> Clip {
    let clip = sig.into_iter().map(|s| [s; 2]).collect();
    normalize(seamless(clip, 0.3), 0.7)
}

fn creature(kind: usize) -> Voice {
    let rng = &mut Rng::new(100 + kind as u64);
    let takes = |rng: &mut Rng, make: &dyn Fn(&mut Rng) -> Vec<f32>, peak: f32| {
        (0..4)
            .map(|_| {
                let sig = make(rng);
                space(sig, 0.5, 1.2, 0.35, peak)
            })
            .collect::<Vec<_>>()
    };
    let (breath, steps, calls, cry): (Vec<f32>, Vec<Clip>, Vec<Clip>, Vec<f32>) = match kind {
        // The Listener: a wet open jaw, clicking to find you.
        0 => {
            let mut breath = breathing(3.6, 420.0, 0.7, rng);
            mix(&mut breath, &wet(3.6, 34, 300.0, 1100.0, rng), 0.0, 0.35);
            let steps = takes(
                rng,
                &|rng| {
                    let mut s = thump(0.3, 48.0, 1.0, 14.0);
                    mix(&mut s, &burst(0.25, 380.0, 1.2, 40.0, 16.0, rng), 0.05, 0.6);
                    s
                },
                0.85,
            );
            let calls = takes(
                rng,
                &|rng| {
                    let mut s = vec![0.0; samples(0.7)];
                    let n = 3 + rng.0.usize(..5);
                    for i in 0..n {
                        let tick = burst(0.03, rng.range(1500.0, 2500.0), 14.0, 2000.0, 200.0, rng);
                        mix(&mut s, &tick, i as f32 * rng.range(0.05, 0.09), 1.0);
                    }
                    s
                },
                0.7,
            );
            let cry = voice(
                2.2,
                |t| 260.0 + 420.0 * (t * 4.0).min(1.0) + 70.0 * (TAU * 27.0 * t).sin(),
                |t| [800.0 + 300.0 * t, 1600.0, 3100.0],
                0.3,
                1.1,
                rng,
            );
            (breath, steps, calls, tear(env_of(cry, 0.04, 0.6), 2.5))
        }
        // The Drowned: lungs full of water.
        1 => {
            let mut breath = wet(4.0, 90, 90.0, 420.0, rng);
            mix(&mut breath, &breathing(4.0, 260.0, 0.9, rng), 0.0, 0.8);
            let steps = takes(rng, &|rng| wet(0.45, 22, 150.0, 900.0, rng), 0.8);
            let calls = takes(
                rng,
                &|rng| {
                    let gurgle = voice(
                        0.9,
                        |t| 75.0 + 40.0 * (TAU * 9.0 * t).sin(),
                        |t| [320.0 + 260.0 * (TAU * 5.0 * t).sin().abs(), 900.0, 2100.0],
                        0.25,
                        0.3,
                        rng,
                    );
                    env_of(gurgle, 0.1, 0.3)
                },
                0.75,
            );
            let mut cry = voice(
                2.0,
                |t| 110.0 + 160.0 * (PI * t / 2.0).sin(),
                |t| [500.0, 1100.0 + 500.0 * (TAU * 7.0 * t).sin(), 2400.0],
                0.2,
                0.6,
                rng,
            );
            mix(&mut cry, &wet(2.0, 70, 200.0, 1200.0, rng), 0.0, 1.0);
            (breath, steps, calls, tear(env_of(cry, 0.08, 0.5), 2.0))
        }
        // The Nurse: a thin wheeze, needles on tile.
        2 => {
            let breath = breathing(2.6, 1700.0, 0.95, rng);
            let steps = takes(
                rng,
                &|rng| {
                    let mut s = burst(0.06, 2900.0, 6.0, 1500.0, 80.0, rng);
                    s.resize(samples(0.3), 0.0);
                    mix(&mut s, &thump(0.2, 90.0, 0.5, 30.0), 0.0, 0.7);
                    mix(&mut s, &creak(0.18, 900.0, rng), 0.08, 0.3);
                    s
                },
                0.75,
            );
            let calls = takes(
                rng,
                &|rng| {
                    let mut s = creak(0.8, rng.range(2400.0, 3800.0), rng);
                    mix(&mut s, &bell(rng.range(1900.0, 2700.0), 0.5, 9.0), 0.2, 0.5);
                    s
                },
                0.55,
            );
            let cry = voice(
                1.8,
                |t| 620.0 - 180.0 * t + 40.0 * (TAU * 13.0 * t).sin(),
                |_| [950.0, 2700.0, 3900.0],
                0.12,
                0.9,
                rng,
            );
            (breath, steps, calls, tear(env_of(cry, 0.02, 0.9), 2.2))
        }
        // The Echo: your own steps and breath, a moment late and wrong.
        3 => {
            let mut breath = breathing(3.0, 900.0, 0.1, rng);
            breath.reverse();
            let steps = takes(
                rng,
                &|rng| {
                    let mut s = thump(0.18, 70.0, 0.8, 28.0);
                    mix(&mut s, &burst(0.16, 620.0, 0.8, 90.0, 26.0, rng), 0.01, 0.5);
                    s.reverse();
                    s
                },
                0.6,
            );
            let calls = takes(
                rng,
                &|rng| {
                    let base = rng.range(150.0, 230.0);
                    let mut s = voice(
                        0.8,
                        move |t| base + 30.0 * t,
                        |t| [600.0 - 250.0 * t, 1500.0 + 600.0 * t, 2600.0],
                        0.05,
                        0.4,
                        rng,
                    );
                    s.reverse();
                    env_of(s, 0.3, 0.02)
                },
                0.55,
            );
            let mut cry = voice(
                1.6,
                |t| 140.0 + 300.0 * t * t,
                |t| [450.0 + 400.0 * t, 1300.0, 2800.0],
                0.15,
                0.7,
                rng,
            );
            cry.reverse();
            (breath, steps, calls, tear(env_of(cry, 0.9, 0.03), 2.0))
        }
        // The Mother: something enormous, and a second heart.
        4 => {
            let mut breath = breathing(5.0, 190.0, 0.4, rng);
            let moan = voice(
                5.0,
                |t| 48.0 + 6.0 * (TAU * 0.4 * t).sin(),
                |_| [260.0, 620.0, 1500.0],
                0.1,
                0.2,
                rng,
            );
            mix(&mut breath, &env_of(moan, 1.0, 1.0), 0.0, 0.5);
            mix(&mut breath, &thump(0.6, 34.0, 0.6, 12.0), 0.4, 0.5);
            mix(&mut breath, &thump(0.6, 34.0, 0.6, 12.0), 2.9, 0.5);
            let steps = takes(
                rng,
                &|rng| {
                    let mut s = thump(0.6, 34.0, 1.4, 8.0);
                    mix(&mut s, &wet(0.5, 14, 80.0, 400.0, rng), 0.03, 0.8);
                    s
                },
                0.95,
            );
            let calls = takes(
                rng,
                &|rng| {
                    let base = rng.range(55.0, 80.0);
                    let s = voice(
                        1.8,
                        move |t| base * (1.0 + 0.5 * (PI * t / 1.8).sin()),
                        |t| [380.0 + 200.0 * t, 800.0, 2200.0],
                        0.18,
                        0.35,
                        rng,
                    );
                    env_of(s, 0.4, 0.7)
                },
                0.7,
            );
            let mut cry = voice(
                2.4,
                |t| 95.0 - 20.0 * t + 14.0 * (TAU * 19.0 * t).sin(),
                |t| [420.0 + 250.0 * (PI * t / 2.4).sin(), 980.0, 2300.0],
                0.4,
                0.8,
                rng,
            );
            mix(&mut cry, &thump(2.0, 36.0, 2.0, 1.5), 0.0, 1.0);
            (breath, steps, calls, tear(env_of(cry, 0.15, 0.7), 3.5))
        }
        // The Moth: dry wings and mouthparts.
        _ => {
            let mut flutter = Svf::default();
            let breath = render(3.0, |t| {
                let beat = (TAU * 24.0 * t).sin().max(0.0).powf(3.0);
                flutter.band(rng.noise(), 1300.0 + 500.0 * (TAU * 0.7 * t).sin(), 2.0) * beat * 3.0
            });
            let steps = takes(
                rng,
                &|rng| {
                    let mut s = vec![0.0; samples(0.3)];
                    for i in 0..5 {
                        let flap = burst(0.05, rng.range(500.0, 900.0), 1.5, 120.0, 60.0, rng);
                        mix(&mut s, &flap, i as f32 * 0.042, 0.8);
                    }
                    s
                },
                0.75,
            );
            let calls = takes(
                rng,
                &|rng| {
                    let mut s = vec![0.0; samples(0.6)];
                    let gap = rng.range(0.018, 0.035);
                    for i in 0..16 {
                        let tick = burst(0.012, rng.range(3500.0, 6000.0), 9.0, 3000.0, 400.0, rng);
                        mix(&mut s, &tick, i as f32 * gap, 1.0);
                    }
                    s
                },
                0.55,
            );
            let mut cry = bowed(1244.5, 1.7, 0.05, rng);
            mix(&mut cry, &bowed(1318.5, 1.7, 0.05, rng), 0.0, 1.0);
            mix(&mut cry, &bowed(1864.7, 1.7, 0.2, rng), 0.0, 0.7);
            (breath, steps, calls, tear(cry, 2.0))
        }
    };
    Voice {
        breath: breath_loop(breath),
        steps,
        calls,
        cry: space(cry, 1.8, 3.2, 0.4, 0.95),
    }
}

// ---------------------------------------------------------------- places

fn ambience(place: usize) -> Clip {
    const SECS: f32 = 20.0;
    let total = SECS + OVERLAP;
    let rng = &mut Rng::new(200 + place as u64);
    let mut out;
    match place {
        // The lobby: failing fluorescent tubes and air behind the walls.
        0 => {
            let mut hiss = Svf::default();
            out = render(total, |t| {
                let buzz = (TAU * 100.0 * t).sin().signum() * 0.25 + (TAU * 200.0 * t).sin();
                let sputter = if (TAU * 0.37 * t).sin() > 0.92 {
                    (TAU * 31.0 * t).sin().max(0.0)
                } else {
                    1.0
                };
                buzz * 0.11 * sputter + hiss.high(rng.noise(), 5000.0, 0.7) * 0.015 * sputter
            });
            mix(
                &mut out,
                &drone(total, &[(50.0, 0.18), (74.9, 0.07)]),
                0.0,
                1.0,
            );
            scatter(&mut out, 4, (0.05, 0.12), rng, |rng| {
                creak(1.4, rng.range(180.0, 420.0), rng)
            });
        }
        // The baths: drips in a tiled cavern.
        1 => {
            out = drone(total, &[(55.0, 0.10), (82.6, 0.06), (220.7, 0.012)]);
            mix(&mut out, &wind(total, 420.0, 6.0, rng), 0.0, 0.08);
            scatter(&mut out, 7, (0.015, 0.07), rng, |rng| {
                let from = rng.range(600.0, 1300.0);
                let mut phase = 0.0;
                render(0.09, |t| {
                    phase += TAU * from * (1.0 + 9.0 * t) / SR;
                    f32::sin(phase) * (-t * 55.0).exp() * (t * 1500.0).min(1.0)
                })
            });
        }
        // The ward: ventilation and one monitor that will not stop.
        2 => {
            out = wind(total, 300.0, 2.0, rng);
            for s in &mut out {
                *s *= 0.14;
            }
            mix(
                &mut out,
                &drone(total, &[(60.0, 0.10), (120.3, 0.03)]),
                0.0,
                1.0,
            );
            let beep = render(0.11, |t| (TAU * 988.0 * t).sin() * (PI * t / 0.11).sin());
            for i in 0..11 {
                mix(&mut out, &beep, 0.6 + i as f32 * 2.0, 0.035);
            }
            scatter(&mut out, 3, (0.04, 0.09), rng, |rng| {
                bell(rng.range(300.0, 620.0), 1.4, 2.5)
            });
        }
        // The archive: a clock, settling paper, a draught.
        3 => {
            out = wind(total, 600.0, 9.0, rng);
            for s in &mut out {
                *s *= 0.07;
            }
            mix(
                &mut out,
                &drone(total, &[(43.7, 0.14), (65.9, 0.05)]),
                0.0,
                1.0,
            );
            for i in 0..23 {
                let f = if i % 2 == 0 { 2100.0 } else { 1650.0 };
                let tick = burst(0.02, f, 12.0, 3000.0, 300.0, rng);
                mix(&mut out, &tick, i as f32, 0.12);
            }
            scatter(&mut out, 7, (0.05, 0.14), rng, |rng| {
                burst(
                    rng.range(0.2, 0.6),
                    rng.range(2500.0, 4800.0),
                    0.8,
                    12.0,
                    6.0,
                    rng,
                )
            });
        }
        // The nest: it is all one body.
        4 => {
            out = drone(total, &[(36.0, 0.20), (37.3, 0.14), (72.5, 0.05)]);
            let beat = thump(0.7, 38.0, 0.6, 11.0);
            for i in 0..15 {
                let at = i as f32 * 1.34;
                mix(&mut out, &beat, at, 0.45);
                mix(&mut out, &beat, at + 0.28, 0.25);
            }
            scatter(&mut out, 12, (0.06, 0.2), rng, |rng| {
                wet(0.7, 16, 80.0, 420.0, rng)
            });
        }
        // The roots: wind in dead branches, and nothing alive.
        _ => {
            out = wind(total, 500.0, 5.0, rng);
            for s in &mut out {
                *s *= 0.2;
            }
            mix(
                &mut out,
                &drone(total, &[(41.2, 0.10), (61.9, 0.05)]),
                0.0,
                1.0,
            );
            scatter(&mut out, 6, (0.07, 0.2), rng, |rng| {
                creak(rng.range(0.8, 2.2), rng.range(150.0, 380.0), rng)
            });
        }
    }
    bed(out, 3.0, 0.3, 0.65)
}

/// Distant noises that are played at random, somewhere to one side.
fn events() -> Vec<Clip> {
    let rng = &mut Rng::new(31);
    let mut pipe = bell(96.0, 2.0, 2.4);
    mix(
        &mut pipe,
        &burst(0.1, 500.0, 2.0, 900.0, 50.0, rng),
        0.0,
        0.6,
    );
    let mut knocks = vec![0.0; samples(1.6)];
    for i in 0..3 {
        let knock = thump(0.25, 88.0, 0.9, 24.0);
        mix(&mut knocks, &knock, i as f32 * 0.42, 1.0);
    }
    let scream = voice(
        1.8,
        |t| 520.0 - 140.0 * t + 25.0 * (TAU * 8.0 * t).sin(),
        |_| [850.0, 1500.0, 2900.0],
        0.1,
        0.5,
        rng,
    );
    let sob = voice(
        2.2,
        |t| 330.0 - 40.0 * t,
        |t| [500.0 + 200.0 * (TAU * 2.3 * t).sin().abs(), 1100.0, 2600.0],
        0.05,
        0.5,
        rng,
    )
    .into_iter()
    .enumerate()
    .map(|(i, s)| s * (TAU * 1.6 * i as f32 / SR).sin().max(0.0))
    .collect();
    let drag = wet(2.0, 12, 70.0, 260.0, rng);
    [
        pipe,
        knocks,
        env_of(scream, 0.1, 0.9),
        sob,
        drag,
        creak(2.0, 260.0, rng),
    ]
    .into_iter()
    // Heavily reverberant, so they sound far away.
    .map(|s| space(s, 2.5, 4.0, 0.75, 0.7))
    .collect()
}

// ---------------------------------------------------------------- music

/// A sudden fright: a torn string cluster over a low impact.
fn stinger(seed: usize) -> Clip {
    let rng = &mut Rng::new(300 + seed as u64);
    let root = [523.25, 659.25, 415.30][seed % 3];
    let mut out = vec![0.0; samples(1.7)];
    for step in [1.0, 1.059, 1.414, 2.119] {
        let string = bowed(root * step, 1.6, 0.012, rng);
        mix(&mut out, &string, 0.0, 0.45);
    }
    let out = env_of(out, 0.005, 1.2);
    let mut out = tear(out, 1.8);
    mix(&mut out, &thump(1.4, 34.0, 3.0, 3.0), 0.0, 1.3);
    mix(
        &mut out,
        &burst(0.3, 2600.0, 0.6, 2000.0, 14.0, rng),
        0.0,
        0.7,
    );
    space(out, 1.5, 2.8, 0.35, 0.95)
}

/// A bowed line: (start, frequency, length, gain).
fn phrase(into: &mut [f32], notes: &[(f32, f32, f32, f32)], swell: f32, rng: &mut Rng) {
    for &(at, freq, len, gain) in notes {
        let string = bowed(freq, len, swell.min(len * 0.45), rng);
        mix(into, &string, at, gain);
    }
}

/// Three voices a semitone apart singing without words.
fn choir(into: &mut [f32], at: f32, freq: f32, len: f32, gain: f32, rng: &mut Rng) {
    for detune in [1.0, 1.006, 0.5] {
        let sung = voice(
            len,
            move |t| freq * detune * (1.0 + 0.008 * (TAU * 4.6 * t).sin()),
            |_| [520.0, 920.0, 2500.0],
            0.012,
            0.25,
            rng,
        );
        mix(into, &env_of(sung, len * 0.4, len * 0.4), at, gain);
    }
}

fn menu() -> Clip {
    let rng = &mut Rng::new(41);
    let total = 32.0 + OVERLAP;
    let mut out = drone(total, &[(36.7, 0.16), (55.0, 0.07), (73.7, 0.03)]);
    mix(&mut out, &wind(total, 380.0, 7.0, rng), 0.0, 0.05);
    for (at, f) in [(2.0, 293.7), (9.0, 311.1), (15.5, 220.0), (23.0, 207.7)] {
        mix(&mut out, &bell(f, 5.0, 0.9), at, 0.12);
    }
    choir(&mut out, 5.0, 146.8, 9.0, 0.035, rng);
    choir(&mut out, 18.0, 138.6, 10.0, 0.035, rng);
    bed(out, 6.0, 0.5, 0.6)
}

/// The walk through the wood.
fn woods() -> Clip {
    let rng = &mut Rng::new(43);
    let total = 36.0 + OVERLAP;
    let mut out = wind(total, 430.0, 8.0, rng);
    for s in &mut out {
        *s *= 0.16;
    }
    mix(
        &mut out,
        &drone(total, &[(32.7, 0.14), (49.0, 0.05)]),
        0.0,
        1.0,
    );
    phrase(
        &mut out,
        &[
            (6.0, 65.4, 9.0, 0.12),
            (16.0, 69.3, 9.0, 0.12),
            (26.0, 61.7, 9.0, 0.14),
        ],
        3.5,
        rng,
    );
    scatter(&mut out, 7, (0.08, 0.22), rng, |rng| {
        creak(rng.range(0.7, 1.8), rng.range(170.0, 520.0), rng)
    });
    scatter(&mut out, 16, (0.02, 0.07), rng, |rng| {
        burst(0.05, rng.range(1800.0, 4200.0), 2.0, 500.0, 90.0, rng)
    });
    choir(&mut out, 22.0, 196.0, 8.0, 0.02, rng);
    bed(out, 4.0, 0.4, 0.65)
}

fn tracks() -> Vec<Clip> {
    let total = 24.0 + OVERLAP;
    // The hum beneath: barely music at all.
    let rng = &mut Rng::new(51);
    let mut hum = drone(
        total,
        &[(36.7, 0.2), (36.95, 0.14), (55.2, 0.08), (110.6, 0.02)],
    );
    for (at, f) in [(4.0, 174.6), (15.0, 164.8)] {
        mix(&mut hum, &bell(f, 6.0, 0.7), at, 0.08);
    }
    // Bowed dark: a slow line that keeps falling a half step short.
    let mut low = drone(total, &[(41.2, 0.08)]);
    phrase(
        &mut low,
        &[
            (0.5, 82.4, 7.0, 0.22),
            (5.5, 87.3, 6.0, 0.16),
            (10.0, 77.8, 7.5, 0.22),
            (16.0, 73.4, 8.0, 0.2),
            (12.0, 233.1, 5.0, 0.05),
            (19.0, 246.9, 4.5, 0.05),
        ],
        2.8,
        rng,
    );
    // Hollow choir.
    let mut hollow = drone(total, &[(49.0, 0.08), (73.4, 0.03)]);
    for (at, f) in [(0.5, 196.0), (6.5, 185.0), (12.5, 207.7), (18.0, 174.6)] {
        choir(&mut hollow, at, f, 6.5, 0.06, rng);
    }
    vec![
        bed(hum, 5.0, 0.4, 0.55),
        bed(low, 4.0, 0.45, 0.55),
        bed(hollow, 6.0, 0.55, 0.55),
    ]
}

/// High strings creeping up: it is near.
fn tension() -> Clip {
    let rng = &mut Rng::new(61);
    let total = 12.0 + OVERLAP;
    let mut out = vec![0.0; samples(total)];
    for (f, at) in [(987.8, 0.0), (1046.5, 1.5), (1479.9, 4.0), (1568.0, 6.0)] {
        let string = bowed(f, total - at, 3.0, rng);
        mix(&mut out, &string, at, 0.12);
    }
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *s *= 0.55 + 0.45 * (TAU * 11.0 * t).sin() * (TAU * 0.17 * t).sin();
    }
    bed(out, 3.0, 0.4, 0.6)
}

/// The chase: a pounding pulse and sawing low strings.
fn hunt() -> Clip {
    let rng = &mut Rng::new(63);
    let beat = 60.0 / 156.0;
    let total = beat * 24.0 + OVERLAP;
    let mut out = vec![0.0; samples(total)];
    let drum = thump(0.3, 52.0, 1.6, 12.0);
    let skin = burst(0.15, 340.0, 1.2, 900.0, 30.0, rng);
    let mut at = 0.0;
    let mut i = 0;
    while at < total {
        mix(&mut out, &drum, at, if i % 2 == 0 { 0.9 } else { 0.55 });
        mix(&mut out, &skin, at + beat * 0.5, 0.35);
        let f = [110.0, 116.5, 110.0, 103.8][(i / 3) % 4];
        let saw = bowed(f, beat * 0.8, 0.02, rng);
        mix(&mut out, &saw, at, 0.3);
        let high = bowed(f * 8.5, beat * 0.3, 0.01, rng);
        mix(&mut out, &high, at + beat * 0.5, 0.08);
        at += beat;
        i += 1;
    }
    let out = tear(out, 1.3);
    bed(out, 1.2, 0.2, 0.75)
}

fn death() -> Clip {
    let rng = &mut Rng::new(71);
    let total = 16.0 + OVERLAP;
    let mut out = drone(total, &[(27.5, 0.24), (29.1, 0.18), (58.3, 0.06)]);
    mix(&mut out, &wet(total, 80, 60.0, 300.0, rng), 0.0, 0.12);
    choir(&mut out, 2.0, 103.8, 11.0, 0.05, rng);
    for i in 0..6 {
        let slow = 1.4 + i as f32 * 0.22;
        mix(
            &mut out,
            &thump(0.8, 40.0, 0.5, 8.0),
            i as f32 * slow,
            0.4 - i as f32 * 0.05,
        );
    }
    bed(out, 6.0, 0.5, 0.65)
}

/// After the last door: the first warm chord in the game, going sour.
fn ending() -> Clip {
    let rng = &mut Rng::new(73);
    let total = 28.0 + OVERLAP;
    let mut out = drone(total, &[(49.0, 0.09)]);
    phrase(
        &mut out,
        &[
            (0.5, 98.0, 12.0, 0.14),
            (0.5, 146.8, 12.0, 0.10),
            (1.5, 246.9, 11.0, 0.08),
            (13.0, 92.5, 13.0, 0.14),
            (14.0, 233.1, 12.0, 0.08),
            (18.0, 349.2, 8.0, 0.04),
        ],
        4.0,
        rng,
    );
    for (at, f) in [(6.0, 587.3), (12.0, 554.4), (21.0, 523.3)] {
        mix(&mut out, &bell(f, 5.0, 0.9), at, 0.08);
    }
    bed(out, 5.0, 0.5, 0.55)
}

impl Bank {
    /// Renders everything, spread across threads because the window waits.
    pub fn synthesize() -> Bank {
        std::thread::scope(|s| {
            let voices: Vec<_> = (0..CREATURES)
                .map(|k| s.spawn(move || creature(k)))
                .collect();
            let beds: Vec<_> = (0..PLACES).map(|p| s.spawn(move || ambience(p))).collect();
            let sfx = s.spawn(effects);
            let steps = s.spawn(|| {
                use Surface::*;
                let rng = &mut Rng::new(21);
                [Carpet, Tile, Water, Glass, Flesh, Earth]
                    .map(|surface| (0..4).map(|_| step(surface, rng)).collect())
                    .to_vec()
            });
            let stingers = s.spawn(|| (0..3).map(stinger).collect());
            let events = s.spawn(events);
            let menu = s.spawn(menu);
            let woods = s.spawn(woods);
            let tracks = s.spawn(tracks);
            let tension = s.spawn(tension);
            let hunt = s.spawn(hunt);
            let death = s.spawn(death);
            let ending = s.spawn(ending);
            let done = "synthesis thread panicked";
            Bank {
                sfx: sfx.join().expect(done),
                steps: steps.join().expect(done),
                voices: voices.into_iter().map(|h| h.join().expect(done)).collect(),
                stingers: stingers.join().expect(done),
                events: events.join().expect(done),
                ambience: beds.into_iter().map(|h| h.join().expect(done)).collect(),
                tracks: tracks.join().expect(done),
                tension: tension.join().expect(done),
                hunt: hunt.join().expect(done),
                menu: menu.join().expect(done),
                woods: woods.join().expect(done),
                death: death.join().expect(done),
                ending: ending.join().expect(done),
            }
        })
    }

    /// Every clip with a name, for checks.
    pub fn named(&self) -> Vec<(String, &Clip)> {
        let mut all: Vec<(String, &Clip)> = Vec::new();
        let groups: [(&str, &[Clip]); 5] = [
            ("sfx", &self.sfx),
            ("stinger", &self.stingers),
            ("event", &self.events),
            ("ambience", &self.ambience),
            ("track", &self.tracks),
        ];
        for (name, clips) in groups {
            all.extend(
                clips
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (format!("{name}{i}"), c)),
            );
        }
        for (i, takes) in self.steps.iter().enumerate() {
            all.extend(
                takes
                    .iter()
                    .enumerate()
                    .map(|(j, c)| (format!("step{i}_{j}"), c)),
            );
        }
        for (i, v) in self.voices.iter().enumerate() {
            all.push((format!("breath{i}"), &v.breath));
            all.push((format!("cry{i}"), &v.cry));
            all.extend(
                v.steps
                    .iter()
                    .enumerate()
                    .map(|(j, c)| (format!("stride{i}_{j}"), c)),
            );
            all.extend(
                v.calls
                    .iter()
                    .enumerate()
                    .map(|(j, c)| (format!("call{i}_{j}"), c)),
            );
        }
        for (name, clip) in [
            ("tension", &self.tension),
            ("hunt", &self.hunt),
            ("menu", &self.menu),
            ("woods", &self.woods),
            ("death", &self.death),
            ("ending", &self.ending),
        ] {
            all.push((name.to_string(), clip));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_is_audible_and_within_range() {
        let bank = Bank::synthesize();
        assert_eq!(bank.sfx.len(), crate::audio::SFX_CLIPS);
        assert_eq!(bank.steps.len(), SURFACES);
        for (name, clip) in bank.named() {
            let peak = clip.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.3 && peak <= 1.0, "{name}: {peak}");
            assert!(clip.iter().flatten().all(|s| s.is_finite()), "{name}");
        }
    }

    #[test]
    fn loops_have_no_step_at_the_seam() {
        for (name, clip) in [("tension", tension()), ("place", ambience(1))] {
            let (first, last) = (clip[0][0], clip[clip.len() - 1][0]);
            assert!((first - last).abs() < 0.12, "{name}: {first} {last}");
        }
    }
}
