//! First-person movement, health, stamina and noise.

use crate::level::{Level, Point};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const WALK: f32 = 2.9;
pub const RUN: f32 = 4.9;
pub const CROUCH: f32 = 1.5;
pub const AIM_WALK: f32 = 1.4;
pub const EYE: f32 = 1.65;
pub const CROUCH_EYE: f32 = 1.05;
pub const RADIUS: f32 = 0.38;
pub const MAX_HEALTH: f32 = 100.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub forward: f32,
    pub strafe: f32,
    pub run: bool,
    pub crouch: bool,
    pub aim: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Point,
    pub eye: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub stamina: f32,
    pub exhausted: bool,
    pub sprinting: bool,
    pub crouching: bool,
    pub crouch_toggled: bool,
    pub aiming: bool,
    pub flashlight: bool,
    pub noise: f32,
    pub bob: f32,
    pub speed: f32,
    /// Seconds of red flash left after being hurt.
    pub hurt: f32,
    /// A burst of noise from a shot or a kick, fading.
    pub racket: f32,
}

impl Player {
    pub fn new(spawn: Point) -> Self {
        Player {
            pos: spawn,
            eye: EYE,
            yaw: FRAC_PI_2,
            pitch: 0.0,
            health: MAX_HEALTH,
            stamina: 1.0,
            exhausted: false,
            sprinting: false,
            crouching: false,
            crouch_toggled: false,
            aiming: false,
            flashlight: true,
            noise: 0.0,
            bob: 0.0,
            speed: 0.0,
            hurt: 0.0,
            racket: 0.0,
        }
    }

    pub fn look(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(TAU);
        self.pitch = (self.pitch + dpitch).clamp(-1.3, 1.3);
    }

    pub fn damage(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
        self.hurt = 0.7;
    }

    pub fn heal(&mut self, amount: f32) {
        self.health = (self.health + amount).min(MAX_HEALTH);
    }

    /// The condition shown to the player.
    pub fn condition(&self) -> &'static str {
        match self.health {
            h if h > 66.0 => "FINE",
            h if h > 33.0 => "CAUTION",
            _ => "DANGER",
        }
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
        self.aiming = c.aim;
        self.sprinting = c.run && moving && !c.aim && !self.exhausted && self.stamina > 0.0;
        if self.sprinting {
            self.crouch_toggled = false;
        }
        self.crouching = !self.sprinting && (c.crouch || self.crouch_toggled);
        let target = if self.crouching { CROUCH_EYE } else { EYE };
        self.eye += (target - self.eye) * (dt * 9.0).min(1.0);

        let mut speed = if self.crouching {
            CROUCH
        } else if self.sprinting {
            RUN
        } else if self.aiming {
            AIM_WALK
        } else {
            WALK
        };
        // A badly hurt body drags.
        if self.health <= 33.0 {
            speed *= 0.82;
        }
        if ground.wet(self.pos) {
            speed *= 0.8;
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

        if self.sprinting {
            self.stamina = (self.stamina - dt * 0.22).max(0.0);
            self.exhausted = self.stamina <= 0.001;
        } else {
            self.stamina = (self.stamina + dt * 0.2).min(1.0);
            self.exhausted &= self.stamina < 0.3;
        }
        self.bob = (self.bob + travelled * 3.1).rem_euclid(TAU * 2.0);
        let base: f32 = if travelled < 1e-4 {
            0.0
        } else if self.crouching {
            0.12
        } else if self.sprinting {
            0.85
        } else {
            0.35
        };
        let wet = if travelled > 1e-4 && ground.wet(self.pos) {
            0.3
        } else {
            0.0
        };
        self.racket = (self.racket - dt * 1.6).max(0.0);
        self.noise = (base + wet).max(self.racket).min(1.0);
        self.hurt = (self.hurt - dt).max(0.0);
    }
}
