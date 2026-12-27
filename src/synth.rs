//! Offline synthesis of every sound and music loop. Nothing is loaded from disk.

use std::f32::consts::{PI, TAU};

pub const RATE: u32 = 44100;
const SR: f32 = RATE as f32;

/// Interleaved-by-frame stereo clip.
pub type Clip = Vec<[f32; 2]>;

struct Noise(fastrand::Rng);

impl Noise {
    /// Approximately normal, unit variance.
    fn next(&mut self) -> f32 {
        (0..6).map(|_| self.0.f32() - 0.5).sum::<f32>() * std::f32::consts::SQRT_2
    }
}

fn render(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(secs * SR) as usize)
        .map(|i| f(i as f32 / SR))
        .collect()
}

/// Two cascaded one-pole low-pass stages.
fn lowpass(sig: &mut [f32], cutoff: f32) {
    if cutoff >= SR * 0.45 {
        return;
    }
    let rc = 1.0 / (TAU * cutoff.max(40.0));
    let a = (1.0 / SR) / (rc + 1.0 / SR);
    for _ in 0..2 {
        let mut y = 0.0;
        for s in sig.iter_mut() {
            y += a * (*s - y);
            *s = y;
        }
    }
}

/// Four parallel combs into two allpass diffusers.
fn reverb(sig: &[f32], wet: f32, decay: f32) -> Vec<f32> {
    let n = sig.len();
    let mut sum = vec![0.0f32; n];
    for delay in [0.043, 0.053, 0.067, 0.079] {
        let d = (SR * delay) as usize;
        let mut buf = vec![0.0f32; n];
        for i in 0..n {
            buf[i] = sig[i] + if i >= d { decay * buf[i - d] } else { 0.0 };
            sum[i] += buf[i] * 0.25;
        }
    }
    for delay in [0.011, 0.0053] {
        let d = (SR * delay) as usize;
        let g = 0.62;
        let mut out = vec![0.0f32; n];
        for i in 0..n {
            out[i] = if i >= d {
                -g * sum[i] + sum[i - d] + g * out[i - d]
            } else {
                sum[i]
            };
        }
        sum = out;
    }
    sig.iter()
        .zip(sum)
        .map(|(&d, w)| d * (1.0 - wet) + w * wet)
        .collect()
}

/// Oscillator phase with tape wow (slow) and flutter (fast) pitch drift.
fn wow(n: usize, freq: f32, rate: f32, depth: f32, frate: f32, fdepth: f32) -> Vec<f32> {
    let mut phase = 0.0f64;
    (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let f = freq
                * (1.0 + depth * (TAU * rate * t + 0.7).sin() + fdepth * (TAU * frate * t).sin());
            phase += f64::from(TAU * f / SR);
            (phase % std::f64::consts::TAU) as f32
        })
        .collect()
}

/// Adds `gain * shape(phase)` of a wobbling oscillator into `out`.
fn drone(out: &mut [f32], p: [f32; 5], gain: f32, drive: f32) {
    let phase = wow(out.len(), p[0], p[1], p[2], p[3], p[4]);
    for (o, ph) in out.iter_mut().zip(phase) {
        let s = ph.sin();
        *o += if drive > 0.0 { (s * drive).tanh() } else { s } * gain;
    }
}

fn limit(x: f32) -> f32 {
    (x * 1.15).tanh()
}

fn mono(sig: Vec<f32>) -> Clip {
    sig.into_iter().map(|s| [limit(s); 2]).collect()
}

fn stereo(l: Vec<f32>, r: Vec<f32>) -> Clip {
    l.into_iter()
        .zip(r)
        .map(|(a, b)| [limit(a), limit(b)])
        .collect()
}

fn add(a: &mut [f32], b: &[f32], gain: f32) {
    for (a, b) in a.iter_mut().zip(b) {
        *a += b * gain;
    }
}

/// Places a panned note with an attack/decay envelope.
#[allow(clippy::too_many_arguments)]
fn note(
    l: &mut [f32],
    r: &mut [f32],
    start: f32,
    secs: f32,
    pan: f32,
    attack: f32,
    fall: f32,
    voice: impl Fn(f32, f32) -> f32,
    phase: (f32, f32, f32),
) {
    let i0 = (start * SR) as usize;
    let i1 = (((start + secs) * SR) as usize).min(l.len());
    if i1 <= i0 {
        return;
    }
    let ph = wow(i1 - i0, phase.0, phase.1, phase.2, 5.5, 0.002);
    let (gl, gr) = ((0.5 * (1.0 - pan)).sqrt(), (0.5 * (1.0 + pan)).sqrt());
    for (k, ph) in ph.into_iter().enumerate() {
        let t = k as f32 / SR;
        let env = (1.0 - (-t * attack).exp()) * (-t * fall).exp();
        let s = voice(ph, t) * env;
        l[i0 + k] += s * gl;
        r[i0 + k] += s * gr;
    }
}

pub struct Bank {
    pub click: Clip,
    pub switch: Clip,
    pub hum: Clip,
    pub steps: Vec<Clip>,
    pub entity_steps: Vec<Clip>,
    pub entity_clicks: Vec<Clip>,
    pub entity_breath: Clip,
    pub heartbeat: Clip,
    pub player_breath: Clip,
    pub stingers: Vec<Clip>,
    pub pipe: Clip,
    pub phantom_steps: Clip,
    pub tracks: Vec<Clip>,
    pub tension: Clip,
    pub hunt: Clip,
    pub menu: Clip,
    pub death: Clip,
    pub snake_eat: Clip,
    pub glitch: Clip,
    pub crash: Clip,
    pub flashlight: Clip,
    pub intro: Clip,
    pub home: Clip,
    pub creepy: Clip,
}

fn effects(nz: &mut Noise) -> (Vec<Clip>, Vec<Clip>, Vec<Clip>) {
    let steps = (0..4)
        .map(|v| {
            let v = v as f32;
            let pitch = 68.0 + v * 6.5;
            let thud = render(0.16, |t| {
                (TAU * pitch * (-t * 18.0).exp() * t).sin() * (-t * 26.0).exp() * 0.42
            });
            let mut brush = render(0.16, |t| nz.next() * (-t * 32.0).exp() * 0.22);
            lowpass(&mut brush, 950.0 + v * 120.0);
            let mut s = thud;
            add(&mut s, &brush, 1.0);
            mono(reverb(&s, 0.22, 0.45))
        })
        .collect();
    let strides = (0..4)
        .map(|v| {
            let v = v as f32;
            let mut s = render(0.34, |t| {
                (TAU * (46.0 - v * 3.0) * (-t * 9.0).exp() * t).sin() * (-t * 12.0).exp() * 0.72
            });
            let mut scrape = render(0.34, |t| nz.next() * (-t * 14.0).exp() * 0.28);
            lowpass(&mut scrape, 620.0);
            add(&mut s, &scrape, 1.0);
            mono(reverb(&s, 0.48, 0.72))
        })
        .collect();
    let clicks = (0..4)
        .map(|v| {
            let f = 1350.0 + v as f32 * 290.0;
            let s = render(0.12, |t| {
                let second = if t > 0.025 {
                    (-(t - 0.025) * 110.0).exp() * 0.35
                } else {
                    0.0
                };
                (TAU * f * t).sin() * (-t * 95.0).exp() * 0.45
                    + (TAU * f * 1.414 * (t - 0.025).max(0.0)).sin() * second
            });
            mono(reverb(&s, 0.55, 0.75))
        })
        .collect();
    (steps, strides, clicks)
}

fn tracks(nz: &mut Noise) -> Vec<Clip> {
    let secs = 24.0;
    let n = (secs * SR) as usize;

    // Liminal dread: cello-like drones with prepared-piano motifs.
    let mut l = vec![0.0; n];
    let mut r = vec![0.0; n];
    drone(&mut l, [36.71, 0.11, 0.008, 4.1, 0.0015], 0.26, 0.0);
    drone(&mut l, [55.00, 0.17, 0.010, 5.2, 0.0020], 0.18, 0.0);
    drone(&mut l, [73.42, 0.13, 0.014, 3.7, 0.0025], 0.11, 1.6);
    drone(&mut r, [36.85, 0.12, 0.009, 4.3, 0.0015], 0.26, 0.0);
    drone(&mut r, [38.89, 0.09, 0.012, 3.9, 0.0018], 0.15, 0.0);
    drone(&mut r, [73.15, 0.14, 0.014, 4.1, 0.0025], 0.11, 1.6);
    for (start, freq, dur, pan) in [
        (1.2, 293.66, 3.8, -0.35),
        (4.8, 311.13, 4.2, 0.40),
        (8.6, 207.65, 4.5, -0.25),
        (12.4, 220.00, 3.6, 0.30),
        (15.8, 155.56, 4.6, -0.45),
        (19.9, 146.83, 4.0, 0.20),
    ] {
        let voice = |ph: f32, t: f32| {
            (ph.sin() * 0.55
                + (ph * 2.0).sin() * (-t * 2.2).exp() * 0.22
                + (ph * 2.756).sin() * (-t * 4.5).exp() * 0.12)
                * 0.22
        };
        note(
            &mut l,
            &mut r,
            start,
            dur,
            pan,
            18.0,
            0.85,
            voice,
            (freq, 0.35, 0.011),
        );
    }
    let mut dust_l = render(secs, |_| nz.next() * 0.016);
    let mut dust_r = render(secs, |_| nz.next() * 0.016);
    lowpass(&mut dust_l, 1400.0);
    lowpass(&mut dust_r, 1400.0);
    let mut a = reverb(&l, 0.52, 0.78);
    let mut b = reverb(&r, 0.52, 0.78);
    add(&mut a, &dust_l, 1.0);
    add(&mut b, &dust_r, 1.0);
    let dread = stereo(a, b);

    // Decaying tape loop: a disintegrating ballroom memory.
    let mut l = vec![0.0; n];
    let mut r = vec![0.0; n];
    let chords = [
        [130.81, 155.56, 196.00, 246.94],
        [123.47, 146.83, 185.00, 233.08],
        [116.54, 146.83, 174.61, 207.65],
        [110.00, 130.81, 164.81, 196.00],
    ];
    let len = (6.0 * SR) as usize;
    for (c, chord) in chords.iter().enumerate() {
        for (i, &f) in chord.iter().enumerate() {
            let detune = 1.0 + (i as f32 - 1.5) * 0.0045;
            let p1 = wow(len, f * detune, 0.28, 0.022, 6.2, 0.004);
            let p2 = wow(len, f / detune, 0.31, 0.024, 5.8, 0.004);
            for k in 0..len {
                let swell = (PI * k as f32 / len as f32).sin().max(0.0).powf(1.3);
                let j = c * len + k;
                l[j] += (p1[k].sin() * 0.6 + (p1[k] * 3.0).sin() * 0.12) * 0.11 * swell;
                r[j] += (p2[k].sin() * 0.6 + (p2[k] * 3.0).sin() * 0.12) * 0.11 * swell;
            }
        }
    }
    let mut a = reverb(&l, 0.58, 0.80);
    let mut b = reverb(&r, 0.58, 0.80);
    lowpass(&mut a, 1350.0);
    lowpass(&mut b, 1350.0);
    add(&mut a, &dust_l, 1.6);
    add(&mut b, &dust_r, 1.6);
    let tape = stereo(a, b);

    // Sub-basement isolation: infrasonic tone and hollow wind.
    let mut wind_l = render(secs, |_| nz.next());
    let mut wind_r = render(secs, |_| nz.next());
    lowpass(&mut wind_l, 260.0);
    lowpass(&mut wind_r, 240.0);
    for (i, (a, b)) in wind_l.iter_mut().zip(&mut wind_r).enumerate() {
        let t = i as f32 / SR;
        *a *= 0.22 + 0.14 * (TAU * 0.083 * t).sin();
        *b *= 0.22 + 0.14 * (TAU * 0.083 * t).cos();
    }
    drone(&mut wind_l, [32.70, 0.07, 0.015, 2.1, 0.002], 0.34, 0.0);
    drone(&mut wind_r, [34.65, 0.08, 0.015, 2.3, 0.002], 0.34, 0.0);
    let basement = stereo(reverb(&wind_l, 0.45, 0.75), reverb(&wind_r, 0.45, 0.75));

    vec![dread, tape, basement]
}

/// The dread-driven layers, main menu theme and death theme.
fn themes(nz: &mut Noise) -> [Clip; 4] {
    let n = (12.0 * SR) as usize;
    let mut l = vec![0.0; n];
    let mut r = vec![0.0; n];
    drone(&mut l, [293.66, 0.4, 0.015, 8.0, 0.004], 0.14, 2.2);
    drone(&mut l, [311.13, 0.45, 0.016, 8.5, 0.004], 0.14, 2.2);
    drone(&mut r, [415.30, 0.42, 0.015, 7.8, 0.004], 0.14, 2.2);
    drone(&mut r, [440.00, 0.47, 0.016, 8.2, 0.004], 0.14, 2.2);
    for (i, (a, b)) in l.iter_mut().zip(&mut r).enumerate() {
        let t = i as f32 / SR;
        let trem = 0.65 + 0.35 * (TAU * 7.5 * t).sin() * (TAU * 0.4 * t).sin();
        *a *= trem;
        *b *= trem;
    }
    let tension = stereo(reverb(&l, 0.55, 0.78), reverb(&r, 0.55, 0.78));

    let beat = 60.0 / 145.0;
    let kick = render(8.0, |t| {
        let tb = t % beat;
        let p = tb / beat;
        (TAU * 68.0 * (-p * 8.0).exp() * tb).sin() * (-p * 7.0).exp() * 0.55
    });
    let siren = render(8.0, |t| {
        let a = TAU * (146.83 * t) + 18.0 / 1.5 * (1.0 - (TAU * 1.5 * t).cos());
        let b = TAU * (207.65 * t) + 22.0 / 1.5 * (TAU * 1.5 * t).sin();
        (a.sin() * 2.8).tanh() * 0.18 + (b.sin() * 2.8).tanh() * 0.16
    });
    let mut a = kick.clone();
    let mut b = kick;
    add(&mut a, &siren, 1.0);
    add(&mut b, &siren, 0.92);
    let hunt = stereo(reverb(&a, 0.38, 0.65), reverb(&b, 0.38, 0.65));

    let secs = 20.0;
    let n = (secs * SR) as usize;
    let mut l = vec![0.0; n];
    let mut r = vec![0.0; n];
    drone(&mut l, [65.41, 0.14, 0.014, 4.5, 0.002], 0.24, 0.0);
    drone(&mut l, [98.00, 0.19, 0.012, 5.1, 0.002], 0.16, 0.0);
    drone(&mut l, [155.56, 0.11, 0.016, 3.8, 0.0025], 0.10, 0.0);
    drone(&mut r, [65.62, 0.15, 0.014, 4.7, 0.002], 0.24, 0.0);
    drone(&mut r, [97.70, 0.18, 0.012, 4.9, 0.002], 0.16, 0.0);
    drone(&mut r, [156.10, 0.12, 0.016, 4.1, 0.0025], 0.10, 0.0);
    for (i, (a, b)) in l.iter_mut().zip(&mut r).enumerate() {
        let t = i as f32 / SR;
        *a *= 0.75 + 0.25 * (TAU * 0.1 * t).sin();
        *b *= 0.75 + 0.25 * (TAU * 0.1 * t).cos();
    }
    // A lonely music-box motif, C minor 9 into B diminished.
    for (start, freq, dur, pan) in [
        (0.5, 523.25, 2.8, -0.30),
        (2.4, 392.00, 2.6, 0.25),
        (4.2, 466.16, 3.0, -0.20),
        (6.5, 311.13, 3.4, 0.35),
        (10.2, 523.25, 2.6, -0.35),
        (12.2, 493.88, 3.2, 0.30),
        (15.0, 369.99, 3.6, -0.25),
        (17.5, 311.13, 2.4, 0.15),
    ] {
        let voice = |ph: f32, _| {
            (ph.sin() * 0.65 + (ph * 2.0).sin() * 0.20 + (ph * 3.0).sin() * 0.08) * 0.20
        };
        note(
            &mut l,
            &mut r,
            start,
            dur,
            pan,
            24.0,
            1.15,
            voice,
            (freq, 0.32, 0.015),
        );
    }
    let mut hiss = render(secs, |_| nz.next() * 0.018);
    lowpass(&mut hiss, 1200.0);
    let mut a = reverb(&l, 0.58, 0.82);
    let mut b = reverb(&r, 0.58, 0.82);
    add(&mut a, &hiss, 1.0);
    add(&mut b, &hiss, 1.0);
    let menu = stereo(a, b);

    let secs = 16.0;
    let n = (secs * SR) as usize;
    let mut l = vec![0.0; n];
    let mut r = vec![0.0; n];
    drone(&mut l, [29.14, 0.08, 0.020, 3.0, 0.003], 0.34, 2.1);
    drone(&mut l, [43.65, 0.11, 0.018, 4.2, 0.003], 0.22, 0.0);
    drone(&mut l, [116.54, 0.16, 0.025, 7.2, 0.005], 0.12, 2.5);
    drone(&mut r, [29.40, 0.09, 0.020, 3.2, 0.003], 0.34, 2.1);
    drone(&mut r, [41.20, 0.10, 0.018, 4.0, 0.003], 0.22, 0.0);
    drone(&mut r, [123.47, 0.17, 0.025, 7.6, 0.005], 0.12, 2.5);
    let flat = render(secs, |t| {
        (TAU * 880.0 * t).sin() * (0.025 + 0.015 * (TAU * 0.25 * t).sin())
    });
    add(&mut l, &flat, 1.0);
    add(&mut r, &flat, 1.0);
    let mut hiss = render(secs, |_| nz.next() * 0.045);
    lowpass(&mut hiss, 750.0);
    let mut a = reverb(&l, 0.62, 0.84);
    let mut b = reverb(&r, 0.62, 0.84);
    add(&mut a, &hiss, 1.0);
    add(&mut b, &hiss, 1.0);
    let death = stereo(a, b);

    [tension, hunt, menu, death]
}

/// The bright and the warped versions of the apartment arpeggio.
fn story_loops() -> (Clip, Clip) {
    let notes = [
        261.63, 329.63, 392.00, 493.88, 293.66, 369.99, 440.00, 523.25, 329.63, 392.00, 493.88,
        587.33, 261.63, 329.63, 392.00, 523.25,
    ];
    let step = 8.0 / notes.len() as f32;
    let n = (8.0 * SR) as usize;
    let (mut hl, mut hr) = (vec![0.0; n], vec![0.0; n]);
    let (mut cl, mut cr) = (vec![0.0; n], vec![0.0; n]);
    for (i, &f) in notes.iter().enumerate() {
        let i0 = (i as f32 * step * SR) as usize;
        let len = (step * SR) as usize;
        let warped = wow(len, f * 0.89, 1.4, 0.065, 9.0, 0.012);
        for k in 0..len.min(n - i0) {
            let t = k as f32 / SR;
            let env = (1.0 - (-t * 45.0).exp()) * (-t * 4.2).exp();
            let tone = ((TAU * f * t).sin() * 0.65 + (TAU * f * 2.0 * t).sin() * 0.18) * env * 0.24;
            let bass = (TAU * f * 0.5 * t).sin() * env * 0.16;
            hl[i0 + k] += tone * 0.9 + bass;
            hr[i0 + k] += tone + bass;
            let env = (1.0 - (-t * 20.0).exp()) * (-t * 2.8).exp();
            let tone = (warped[k].sin() * 2.0).tanh() * env * 0.22;
            cl[i0 + k] += tone;
            cr[i0 + k] += tone * 0.85;
        }
    }
    (
        stereo(reverb(&hl, 0.25, 0.45), reverb(&hr, 0.25, 0.45)),
        stereo(reverb(&cl, 0.55, 0.78), reverb(&cr, 0.55, 0.78)),
    )
}

impl Bank {
    pub fn synthesize() -> Bank {
        let mut nz = Noise(fastrand::Rng::with_seed(40499));
        let click = mono(render(0.032, |t| {
            (TAU * 420.0 * t).sin() * (-t * 140.0).exp() * 0.35
                + nz.next() * (-t * 220.0).exp() * 0.25
        }));
        let sw = render(0.14, |t| {
            let f = if t < 0.06 { 220.0 } else { 293.66 };
            (TAU * f * t).sin() * (-t * 18.0).exp() * 0.32
        });
        let switch = mono(reverb(&sw, 0.35, 0.5));
        let hum = mono(render(6.0, |t| {
            ((TAU * 60.0 * t).sin() * 0.22
                + (TAU * 120.0 * t).sin() * 0.16
                + (TAU * 180.0 * t).sin() * 0.06
                + (TAU * 300.0 * t).sin() * 0.03)
                * (0.85 + 0.15 * (TAU * 0.5 * t).sin())
        }));
        let (steps, entity_steps, entity_clicks) = effects(&mut nz);

        let inhale = render(5.0, |t| (TAU * 0.4 * t).sin().max(0.0).powf(1.8));
        let mut raspy = render(5.0, |_| nz.next());
        lowpass(&mut raspy, 480.0);
        for (i, (s, env)) in raspy.iter_mut().zip(&inhale).enumerate() {
            let t = i as f32 / SR;
            *s *= env * 0.55;
            *s += (TAU * 38.0 * t + *s * 3.0).sin() * env * 0.25;
        }
        let entity_breath = mono(reverb(&raspy, 0.45, 0.68));

        let mut hb = render(0.32, |t| {
            let lub = (TAU * 44.0 * (-t * 12.0).exp() * t).sin() * (-t * 15.0).exp() * 0.72;
            let d = (t - 0.12).max(0.0);
            let dub = if t > 0.12 {
                (TAU * 38.0 * (-d * 14.0).exp() * d).sin() * (-d * 17.0).exp() * 0.52
            } else {
                0.0
            };
            lub + dub
        });
        lowpass(&mut hb, 190.0);
        let mut gasp = render(0.48, |_| nz.next());
        lowpass(&mut gasp, 720.0);
        for (i, s) in gasp.iter_mut().enumerate() {
            let t = i as f32 / SR;
            *s *= (PI * t / 0.48).sin().max(0.0).powf(1.4) * 0.32;
        }

        let stingers = (0..3)
            .map(|v| {
                let f0 = 311.13 + v as f32 * 37.0;
                let (f1, f2) = (f0 * std::f32::consts::SQRT_2, f0 * 1.0595);
                let mut s = render(1.65, |t| {
                    let env = (1.0 - (-t * 14.0).exp()) * (-t * 1.85).exp();
                    (((TAU * (f0 - 45.0 * t) * t).sin() * 2.4).tanh() * 0.25
                        + ((TAU * (f1 - 60.0 * t) * t).sin() * 2.4).tanh() * 0.24
                        + (TAU * (f2 - 30.0 * t) * t).sin() * 0.22
                        + (TAU * 58.0 * (-t * 2.6).exp() * t).sin() * (-t * 1.9).exp() * 0.68)
                        * env
                });
                let mut burst = render(1.65, |t| nz.next() * (-t * 5.0).exp() * 0.35);
                lowpass(&mut burst, 1600.0);
                add(&mut s, &burst, 1.0);
                mono(reverb(&s, 0.58, 0.82))
            })
            .collect();

        let n = (2.2 * SR) as usize;
        let mut pipe = vec![0.0; n];
        drone(&mut pipe, [146.83, 0.9, 0.04, 11.0, 0.008], 0.28, 0.0);
        drone(&mut pipe, [213.5, 0.7, 0.05, 9.0, 0.009], 0.20, 0.0);
        for (i, s) in pipe.iter_mut().enumerate() {
            *s *= (PI * i as f32 / n as f32).sin().powi(2);
        }
        let mut pipe = reverb(&pipe, 0.72, 0.84);
        lowpass(&mut pipe, 650.0);

        let pf = render(2.4, |t| {
            [0.15, 0.72, 1.31, 1.88]
                .iter()
                .enumerate()
                .filter(|(_, &s)| t >= s && t < s + 0.22)
                .map(|(i, &s)| {
                    let d = t - s;
                    (TAU * 64.0 * (-d * 14.0).exp() * d).sin()
                        * (-d * 18.0).exp()
                        * 0.26
                        * (1.0 - i as f32 * 0.14)
                })
                .sum()
        });
        let mut pf = reverb(&pf, 0.75, 0.85);
        lowpass(&mut pf, 520.0);

        let snake_eat = mono(render(0.09, |t| {
            let f = if t < 0.04 { 587.33 } else { 880.0 };
            (TAU * f * t).sin().signum() * (-t * 22.0).exp() * 0.28
        }));
        let glitch = mono(render(0.24, |t| {
            (nz.next() * 0.45 + (TAU * 110.0 * t).sin().signum() * 0.30) * (-t * 8.0).exp()
        }));
        let mut phase = 0.0;
        let crash = mono(render(0.95, |t| {
            phase += TAU * (520.0 * (-t * 5.2).exp() + 32.0) / SR;
            (phase.sin() * 2.5).tanh() * (-t * 2.2).exp() * 0.55
                + nz.next() * (-t * 12.0).exp() * 0.45
        }));
        let flashlight = mono(render(0.06, |t| {
            let second = if t > 0.018 {
                (-(t - 0.018) * 140.0).exp() * 0.5
            } else {
                0.0
            };
            (TAU * 1650.0 * t).sin() * (-t * 120.0).exp() * 0.45
                + (TAU * 920.0 * (t - 0.018).max(0.0)).sin() * second
        }));

        let n = (12.0 * SR) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        drone(&mut l, [32.70, 0.09, 0.014, 3.2, 0.002], 0.36, 0.0);
        drone(&mut l, [61.74, 0.14, 0.018, 5.0, 0.003], 0.18, 1.8);
        drone(&mut r, [32.95, 0.10, 0.014, 3.5, 0.002], 0.36, 0.0);
        drone(&mut r, [65.41, 0.13, 0.018, 4.8, 0.003], 0.16, 1.8);
        let intro = stereo(reverb(&l, 0.60, 0.82), reverb(&r, 0.60, 0.82));

        let (home, creepy) = story_loops();
        let tracks = tracks(&mut nz);
        let [tension, hunt, menu, death] = themes(&mut nz);
        Bank {
            click,
            switch,
            hum,
            steps,
            entity_steps,
            entity_clicks,
            entity_breath,
            heartbeat: mono(hb),
            player_breath: mono(gasp),
            stingers,
            pipe: mono(pipe),
            phantom_steps: mono(pf),
            tracks,
            tension,
            hunt,
            menu,
            death,
            snake_eat,
            glitch,
            crash,
            flashlight,
            intro,
            home,
            creepy,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_clip_is_audible_and_within_range() {
        let b = Bank::synthesize();
        let mut clips = vec![
            &b.click,
            &b.switch,
            &b.hum,
            &b.entity_breath,
            &b.heartbeat,
            &b.player_breath,
            &b.pipe,
            &b.phantom_steps,
            &b.tension,
            &b.hunt,
            &b.menu,
            &b.death,
            &b.snake_eat,
            &b.glitch,
            &b.crash,
            &b.flashlight,
            &b.intro,
            &b.home,
            &b.creepy,
        ];
        for list in [
            &b.steps,
            &b.entity_steps,
            &b.entity_clicks,
            &b.stingers,
            &b.tracks,
        ] {
            clips.extend(list.iter());
        }
        for clip in clips {
            let peak = clip.iter().fold(0.0f32, |m, f| m.max(f[0].abs()));
            assert!(peak > 0.01 && peak <= 1.0, "{peak}");
        }
    }
}
