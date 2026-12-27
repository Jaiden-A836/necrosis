//! The opening: a walk through a black wood to a door that stands on its own.

use crate::audio::{Audio, Mode, Sfx};
use crate::gfx::{rgb, Canvas, Key};
use crate::render::{Camera, Light};
use crate::scene::{self, Cube};
use crate::synth::Surface;
use crate::ui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Words,
    Walk,
    Watcher,
    Door,
    Fall,
    Done,
}

impl Stage {
    fn length(self) -> f32 {
        match self {
            Stage::Words => 9.0,
            Stage::Walk => 15.0,
            Stage::Watcher => 9.0,
            Stage::Door => 11.0,
            Stage::Fall => 5.0,
            Stage::Done => f32::INFINITY,
        }
    }

    fn next(self) -> Stage {
        match self {
            Stage::Words => Stage::Walk,
            Stage::Walk => Stage::Watcher,
            Stage::Watcher => Stage::Door,
            Stage::Door => Stage::Fall,
            Stage::Fall | Stage::Done => Stage::Done,
        }
    }
}

/// Walking pace through the wood, metres a second.
const PACE: f32 = 1.15;
/// Where the door stands, along the path.
const DOOR_Z: f32 = -36.0;
/// How far into the door stage it swings open.
const OPENS: f32 = 5.0;

pub struct Story {
    pub stage: Stage,
    pub timer: f32,
    step: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Default for Story {
    fn default() -> Self {
        Self::new()
    }
}

impl Story {
    pub fn new() -> Self {
        Story {
            stage: Stage::Words,
            timer: 0.0,
            step: 0.0,
        }
    }

    pub fn done(&self) -> bool {
        self.stage == Stage::Done
    }

    /// Space or Enter skips the whole opening.
    pub fn key(&mut self, key: Key) {
        if matches!(key, Key::Space | Key::Enter) && (self.stage > Stage::Words || self.timer > 0.8)
        {
            self.stage = Stage::Done;
        }
    }

    /// How far down the path the walker has got.
    fn travelled(&self) -> f32 {
        let walk = Stage::Walk.length() * PACE;
        match self.stage {
            Stage::Words => 0.0,
            Stage::Walk => self.timer * PACE,
            // Stops dead, then edges on.
            Stage::Watcher => walk + (self.timer - 6.0).max(0.0) * 0.6,
            Stage::Door => {
                let from = walk + (Stage::Watcher.length() - 6.0) * 0.6;
                let to = -DOOR_Z - 2.2;
                let t = self.timer / Stage::Door.length();
                if self.timer < OPENS + 2.0 {
                    from + (to - from) * ease(t * 1.5)
                } else {
                    // Through it.
                    let start =
                        from + (to - from) * ease((OPENS + 2.0) / Stage::Door.length() * 1.5);
                    start + ease((self.timer - OPENS - 2.0) / 4.0) * (-DOOR_Z + 0.6 - start)
                }
            }
            Stage::Fall | Stage::Done => -DOOR_Z + 0.6,
        }
    }

    pub fn update(&mut self, dt: f32, audio: &mut Audio) {
        let before = self.timer;
        let was = self.travelled();
        self.timer += dt;
        let t = self.timer;
        let crossed = |at: f32| before < at && t >= at;
        if self.stage != Stage::Done && self.stage != Stage::Fall {
            audio.set_mode(Mode::Woods);
        }
        match self.stage {
            Stage::Words if crossed(4.6) => audio.play(Sfx::Whisper, 0.5),
            Stage::Watcher if crossed(2.4) => audio.play(Sfx::Scare, 0.7),
            Stage::Watcher if crossed(5.2) => audio.play(Sfx::Gasp, 0.6),
            Stage::Door if crossed(OPENS) => audio.play(Sfx::Door, 1.0),
            Stage::Fall if crossed(0.05) => {
                audio.set_mode(Mode::Silent);
                audio.play(Sfx::Crash, 1.0);
            }
            Stage::Fall if crossed(2.4) => audio.play(Sfx::Heartbeat, 1.0),
            _ => {}
        }
        self.step += (self.travelled() - was) * 1.5;
        if self.step >= 1.0 {
            self.step = 0.0;
            audio.footstep(Surface::Earth, 0.55);
        }
        if self.timer >= self.stage.length() {
            self.stage = self.stage.next();
            self.timer = 0.0;
        }
    }

    /// The 3D view for this stage, or `None` for the black screens.
    pub fn scene(&self, time: f32, fov: f32) -> Option<(Vec<Cube>, [f32; 3], Camera, Light)> {
        if !matches!(self.stage, Stage::Walk | Stage::Watcher | Stage::Door) {
            return None;
        }
        let z = -self.travelled();
        let moving = self.stage != Stage::Watcher || self.timer > 6.0;
        let bob = if moving {
            (self.travelled() * 4.6).sin() * 0.045
        } else {
            (time * 1.7).sin() * 0.012
        };
        let sway = (time * 0.53).sin() * 0.5 + (time * 1.3).sin() * 0.12;
        // The walker's eyes wander; when something is there they stick to it.
        let look = match self.stage {
            Stage::Watcher => {
                -2.6 * ease((self.timer - 1.0) / 1.6) * (1.0 - ease((self.timer - 6.0) / 1.5))
            }
            Stage::Door => sway * (1.0 - ease(self.timer / 3.0)),
            _ => sway,
        };
        let eye = [(time * 0.31).sin() * 0.12, 1.65 + bob, z];
        let target = [look, 1.6 + bob * 0.5, z - 6.0];

        let open = match self.stage {
            Stage::Door => ease((self.timer - OPENS) / 2.2),
            _ => 0.0,
        };
        let mut cubes = scene::woods(time, z, DOOR_Z, open);
        if self.stage == Stage::Watcher && (1.8..5.2).contains(&self.timer) {
            scene::watcher(
                &mut cubes,
                [-3.1, z - 8.0],
                ((self.timer - 4.4) / 0.8).clamp(0.0, 1.0),
            );
        }
        // The torch stutters while it is being watched.
        let failing = self.stage == Stage::Watcher
            && (4.4..6.4).contains(&self.timer)
            && (self.timer * 31.0).sin() + (self.timer * 7.0).sin() > -0.2;
        let light = Light {
            ambient: 1.25,
            flashlight: !failing,
            fog: 0.05,
        };
        Some((
            cubes,
            [0.075, 0.115, 0.19],
            Camera { eye, target, fov },
            light,
        ))
    }

    pub fn overlay(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        let t = self.timer;
        match self.stage {
            Stage::Words => {
                cv.clear(0);
                let (line, start) = if t < 4.6 {
                    ("YOU HAVE BEEN WALKING FOR A LONG TIME.", 0.6)
                } else {
                    ("DO NOT COUNT THE TREES.", 4.9)
                };
                fading(cv, h / 2 - 12, line, t - start, 3.4);
            }
            Stage::Walk => {
                black_over(cv, 1.0 - ease(t / 3.0));
                fading(cv, h - 70, "You have passed this one before.", t - 7.5, 4.0);
            }
            Stage::Watcher => fading(cv, h - 70, "Do not stop.", t - 6.0, 2.6),
            Stage::Door => {
                fading(cv, h - 70, "It was left open for you.", t - 6.2, 3.2);
                black_over(cv, ease((t - 9.3) / 1.5));
            }
            Stage::Fall => {
                cv.clear(0);
                fading(cv, h / 2 - 12, "ONE.", t - 2.4, 2.4);
            }
            Stage::Done => cv.clear(0),
        }
        ui::text(
            cv,
            w - ui::width("[SPACE] SKIP   [ESC] MENU", ui::SMALL) - 16,
            h - 24,
            "[SPACE] SKIP   [ESC] MENU",
            ui::SMALL,
            rgb(70, 75, 80),
        );
    }
}

fn black_over(cv: &mut Canvas, alpha: f32) {
    let (w, h) = cv.size();
    if alpha > 0.0 {
        cv.rect_alpha(0, 0, w, h, 0, alpha.min(1.0));
    }
}

/// A line that rises out of the dark and sinks back, over `secs`.
fn fading(cv: &mut Canvas, y: i32, line: &str, t: f32, secs: f32) {
    if t <= 0.0 || t >= secs {
        return;
    }
    let level = (t / 0.9).min((secs - t) / 0.9).min(1.0);
    let shade = (215.0 * level) as u8;
    let (w, _) = cv.size();
    let back = ui::width(line, ui::LABEL) + 28;
    cv.rect_alpha(w / 2 - back / 2, y - 6, back, 28, 0, 0.75 * level);
    ui::center(
        cv,
        w / 2,
        y,
        line,
        ui::LABEL,
        rgb(shade, shade, shade.saturating_add(8)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opening_plays_through_without_input() {
        let mut story = Story::new();
        let mut audio = Audio::silent();
        let mut seen = Vec::new();
        for _ in 0..3600 {
            story.update(1.0 / 60.0, &mut audio);
            if seen.last() != Some(&story.stage) {
                seen.push(story.stage);
            }
            if story.done() {
                break;
            }
        }
        assert!(story.done());
        assert_eq!(seen.len(), 6);
        assert!(seen.is_sorted());
    }

    #[test]
    fn the_walk_never_goes_backwards() {
        let mut story = Story::new();
        let mut audio = Audio::silent();
        let mut last = 0.0;
        while !story.done() {
            story.update(1.0 / 60.0, &mut audio);
            assert!(story.travelled() >= last - 0.001, "{:?}", story.stage);
            last = story.travelled();
        }
    }
}
