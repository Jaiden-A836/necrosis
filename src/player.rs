//! First-person movement, stamina and noise.

use crate::level::{Level, Point};
use std::f32::consts::FRAC_PI_2;

pub const WALK: f32 = 3.4;
pub const RUN: f32 = 5.6;
pub const CROUCH: f32 = 1.65;
pub const EYE: f32 = 1.7;
pub const CROUCH_EYE: f32 = 1.12;
pub const RADIUS: f32 = 0.45;
/// How long a full battery lights the way.
pub const BATTERY_SECS: f32 = 150.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub forward: f32,
    pub strafe: f32,
    pub run: bool,
    pub crouch: bool,
    pub breath: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Point,
    pub eye: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub stamina: f32,
    pub exhausted: bool,
    pub sprinting: bool,
    pub crouching: bool,
    pub crouch_toggled: bool,
    pub holding_breath: bool,
    pub flashlight: bool,
    /// Flashlight charge, 0 to 1.
    pub battery: f32,
    pub noise: f32,
    pub bob: f32,
    pub speed: f32,
}

impl Player {
    pub fn new(spawn: Point) -> Self {
        Player {
            pos: spawn,
            eye: EYE,
            yaw: FRAC_PI_2,
            pitch: 0.0,
            stamina: 1.0,
            exhausted: false,
            sprinting: false,
            crouching: false,
            crouch_toggled: false,
            holding_breath: false,
            flashlight: true,
            battery: 1.0,
            noise: 0.0,
            bob: 0.0,
            speed: 0.0,
        }
    }

    pub fn look(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + dpitch).clamp(-1.2, 1.2);
    }

    pub fn update(&mut self, dt: f32, c: Controls, ground: &Level) {
        let (sin, cos) = self.yaw.sin_cos();
        let mut mx = sin * c.forward + cos * c.strafe;
        let mut mz = -cos * c.forward + sin * c.strafe;
        let len = mx.hypot(mz);
        let moving = len > 0.01;
        if moving {
            mx /= len;
            mz /= len;
        }

        // Sprinting runs the bar right down to nothing, which exhausts.
        self.sprinting = c.run && moving && !self.exhausted && self.stamina > 0.0;
        if self.sprinting {
            self.crouch_toggled = false;
        }
        self.crouching = !self.sprinting && (c.crouch || self.crouch_toggled);
        self.holding_breath = c.breath && !self.exhausted && self.stamina > 0.0;

        let target = if self.crouching { CROUCH_EYE } else { EYE };
        self.eye += (target - self.eye) * (dt * 7.0).min(1.0);

        let mut speed = if self.crouching {
            CROUCH
        } else if self.sprinting {
            RUN
        } else {
            WALK
        };
        if self.holding_breath {
            speed *= 0.85;
        }

        if self.flashlight {
            self.battery = (self.battery - dt / BATTERY_SECS).max(0.0);
            self.flashlight = self.battery > 0.0;
        }

        let mut travelled = 0.0;
        if moving {
            let next = ground.collide(
                (self.pos.0 + mx * speed * dt, self.pos.1 + mz * speed * dt),
                RADIUS,
            );
            travelled = (next.0 - self.pos.0).hypot(next.1 - self.pos.1);
            self.pos = next;
        }
        self.speed = travelled / dt.max(1e-5);

        let drain = if self.sprinting {
            0.30
        } else if self.holding_breath {
            0.26
        } else {
            0.0
        };
        if drain > 0.0 {
            self.stamina = (self.stamina - dt * drain).max(0.0);
            if self.stamina <= 0.001 {
                self.stamina = 0.0;
                self.exhausted = true;
            }
        } else {
            self.stamina = (self.stamina + dt * 0.20).min(1.0);
            if self.stamina >= 0.25 {
                self.exhausted = false;
            }
        }

        // Noise settles at a level set by the gait, so creeping stays quiet.
        let mut loud = 0.0;
        if travelled > 1e-4 {
            let (rate, level): (f32, f32) = if self.crouching {
                (5.5, 0.14)
            } else if self.sprinting {
                (13.5, 1.0)
            } else {
                (8.8, 0.52)
            };
            self.bob += dt * rate;
            loud = if ground.noisy(self.pos) {
                f32::min(level * 2.2, 1.0)
            } else {
                level
            };
        }
        if self.holding_breath {
            loud *= 0.5;
        }
        if self.noise < loud {
            self.noise = (self.noise + loud.max(0.4) * dt * 3.2).min(loud);
        } else {
            let fall = if self.holding_breath { 2.35 } else { 1.5 };
            self.noise = (self.noise - dt * fall).max(loud);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_for(p: &mut Player, c: Controls, secs: f32) {
        let l = Level::default();
        for _ in 0..(secs * 60.0) as usize {
            p.update(1.0 / 60.0, c, &l);
        }
    }

    fn forward() -> Controls {
        Controls {
            forward: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn crouch_walking_stays_quiet() {
        let l = Level::default();
        let mut p = Player::new(l.player_spawn);
        let c = Controls {
            crouch: true,
            ..forward()
        };
        run_for(&mut p, c, 3.0);
        assert!(p.noise <= 0.15, "{}", p.noise);
    }

    #[test]
    fn stamina_recovers_with_shift_still_held() {
        let l = Level::default();
        let mut p = Player::new(l.player_spawn);
        p.stamina = 0.0;
        p.exhausted = true;
        let c = Controls {
            run: true,
            ..Default::default()
        };
        run_for(&mut p, c, 2.0);
        assert!(p.stamina > 0.3 && !p.exhausted);
    }

    #[test]
    fn sprinting_exhausts() {
        let l = Level::default();
        let mut p = Player::new(l.player_spawn);
        // Pace east and west along the first corridor for four seconds.
        for i in 0..210 {
            if i % 60 == 0 {
                p.look(std::f32::consts::PI, 0.0);
            }
            p.update(
                1.0 / 60.0,
                Controls {
                    run: true,
                    ..forward()
                },
                &l,
            );
        }
        assert!(p.exhausted, "{}", p.stamina);
    }

    #[test]
    fn walls_stop_the_player() {
        let l = Level::default();
        let mut p = Player::new(l.player_spawn);
        p.yaw = 0.0; // north, into the outer wall
        run_for(&mut p, forward(), 2.0);
        assert!((p.pos.1 - (l.player_spawn.1 - 2.0 + RADIUS)).abs() < 0.01);
    }
}
