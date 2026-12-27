//! What the camera sees of a run.

use super::{Game, PROLOGUE_GRID};
use crate::body::{self, Pose, Stance};
use crate::combat::Weapon;
use crate::gpu::{Air, Beam, Camera, Lamp, World};
use crate::level::{dist, heading, CELL};
use crate::mesh::{ring, Mesh, Skin};
use crate::scene;
use crate::story::SceneId;
use crate::texture::Tex;
use glam::{Mat4, Vec3};

/// Metres a second of the ambulance.
pub(super) const DRIVE_SPEED: f32 = 6.0;
const VIEW: f32 = 36.0;

impl Game {
    fn camera(&self, fov: f32) -> Camera {
        let mut eye = self.eye();
        let mut forward = self.forward();
        let driving = self.scene.as_ref().is_some_and(|s| s.driving);
        let fallen = self.scene.as_ref().is_some_and(|s| s.fallen);
        if self.head_bob && !driving {
            let step = (self.player.speed / 3.0).min(1.3);
            eye.y += (self.player.bob * 2.0).sin() * 0.028 * step;
            let right = Vec3::new(-forward.z, 0.0, forward.x).normalize_or_zero();
            eye += right * self.player.bob.sin() * 0.02 * step;
            // Breathing, heavier when hurt.
            let weak = 1.0 + (100.0 - self.player.health) * 0.02;
            eye.y += (self.time * 1.7 * weak.sqrt()).sin() * 0.006 * weak;
        }
        if driving {
            let age = self.scene.as_ref().map_or(0.0, |s| s.age);
            let room = (PROLOGUE_GRID[0].len() - 8) as f32 * CELL;
            eye.x += (age * DRIVE_SPEED).min(room);
            eye.y = 1.5 + (age * 17.0).sin() * 0.008;
            // Turn to Mika while they talk, until something is in the road.
            let glance = self.scene.as_ref().map_or(0.0, |s| s.glance) * 0.45;
            forward = Vec3::new(glance.cos(), forward.y - glance * 0.25, glance.sin()).normalize();
        }
        if fallen {
            eye.y = 0.45;
        }
        if let Some(s) = self.scene.as_ref().filter(|s| !s.driving) {
            forward.y += s.tilt;
        }
        if let Some((at, look)) = self.death_view(forward) {
            (eye, forward) = (at, look);
        }
        if self.grab.is_some() {
            let shake = (self.time * 23.0).sin() * 0.03;
            eye.x += shake;
            forward.y += shake;
        }
        forward.y += self.player.hurt * 0.08 * (self.time * 30.0).sin();
        let fov = fov - if self.player.aiming { 14.0 } else { 0.0 };
        Camera {
            eye,
            target: eye + forward,
            fov,
        }
    }

    /// The weapon and hands, placed in front of the camera.
    fn viewmodel(&self, camera: &Camera, out: &mut Mesh) {
        if !self.hands || self.scene.is_some() || self.player.health <= 0.0 {
            return;
        }
        let forward = (camera.target - camera.eye).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let look = Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-forward).extend(0.0),
            camera.eye.extend(1.0),
        );
        let v = Vec3::new;
        let aim = f32::from(self.player.aiming);
        let step = (self.player.speed / 3.0).min(1.0);
        let sway = v(
            (self.player.bob).sin() * 0.008 * step,
            (self.player.bob * 2.0).cos().abs() * 0.008 * step + (self.time * 1.5).sin() * 0.0025,
            0.0,
        );
        // Hands shake when the body is failing.
        let tremble = if self.player.health <= 33.0 {
            (self.time * 27.0).sin() * 0.004
        } else {
            0.0
        };
        let reload = if self.reloading > 0.0 {
            let total = self.specs().reload;
            (self.reloading / total * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let knifing = self.swing > 0.0 || self.weapon == Weapon::Knife;
        let weapon = if knifing { Weapon::Knife } else { self.weapon };
        let mut grip = if knifing {
            let t = if self.swing > 0.0 {
                1.0 - self.swing / 0.35
            } else {
                0.0
            };
            let arc = (t * std::f32::consts::PI).sin();
            v(0.22 - arc * 0.3, -0.2 + arc * 0.08, -0.42 - arc * 0.18)
        } else {
            v(0.165, -0.165, -0.40).lerp(v(0.0, -0.105, -0.40), aim)
        };
        grip += sway * (1.0 - aim * 0.6) + v(tremble, -reload * 0.14, self.recoil * 0.07);
        let tilt = Mat4::from_rotation_x(self.recoil * 0.35 - reload * 0.6)
            * if knifing {
                Mat4::from_rotation_y(0.25)
            } else {
                Mat4::IDENTITY
            };
        // Carried turned a little inward, so more than its back end shows.
        let tilt = tilt * Mat4::from_rotation_y(0.11 * (1.0 - aim));
        let mut m = Mesh::new();
        scene::gun(weapon, &mut m);
        let bloody = self.chapter > 0 || self.player.health < 90.0;
        let mut held = Mesh::new();
        held.add(&m, Mat4::from_translation(grip) * tilt);
        scene::hand(
            &mut held,
            v(0.36, -0.46, -0.08),
            grip + v(0.012, -0.045, 0.04),
            bloody,
        );
        if !knifing && (aim > 0.0 || matches!(weapon, Weapon::Shotgun | Weapon::Flamer)) {
            let fore = grip
                + v(
                    -0.02,
                    -0.04,
                    if weapon == Weapon::Pistol || weapon == Weapon::Magnum {
                        0.0
                    } else {
                        -0.26
                    },
                );
            scene::hand(&mut held, v(-0.34, -0.46, -0.12), fore, bloody);
        }
        if self.muzzle > 0.0 && !knifing && weapon != Weapon::Flamer {
            let flash = Skin::new(Tex::Plain, [1.0, 0.75, 0.3]).glow(6.0);
            let length = match weapon {
                Weapon::Shotgun => -0.64,
                Weapon::Magnum => -0.33,
                _ => -0.17,
            };
            let tip = grip + v(0.0, 0.048, length);
            held.loft(
                &[
                    ring(tip.x, tip.y, tip.z, 0.008, 0.008),
                    ring(tip.x, tip.y, tip.z - 0.05, 0.05, 0.05),
                    ring(tip.x, tip.y, tip.z - 0.14, 0.004, 0.004),
                ],
                6,
                flash,
            );
        }
        out.add(&held, look);
    }

    fn actors(&self, out: &mut Mesh) {
        let Some(scene) = &self.scene else { return };
        for a in &scene.actors {
            let at = self.actor_spot(a.ahead, a.side);
            let lying = a.stance == Stance::Lie;
            let mut pose = Pose::new(
                Vec3::new(at.0, 0.0, at.1),
                heading(at, self.player.pos),
                if lying { Stance::Stand } else { a.stance },
            );
            pose.phase = a.phase;
            // The man behind the ward glass carries three.
            if scene.id == SceneId::Glass {
                pose.grafts = [Some(true); 3];
            }
            pose.fall = f32::from(lying);
            pose.twitch = (a.phase * 5.0).sin().powi(9);
            body::draw(&body::skeleton(&a.who.look(), &pose), out);
        }
    }

    /// Everything on screen in three dimensions. `fov` is the vertical angle.
    pub fn world(&self, fov: f32, retro: f32, brightness: f32) -> World {
        let camera = self.camera(fov);
        let mut moving = Mesh::new();
        let mut stains = Mesh::new();
        let p = self.player.pos;
        scene::doors(&self.level, &mut moving);
        self.draw_fittings(&mut moving);
        for e in &self.enemies {
            if dist(e.pos, p) < VIEW {
                body::draw(&e.body(), &mut moving);
            }
        }
        for (i, it) in self.items.iter().enumerate() {
            if it.taken || dist(it.at, p) > VIEW {
                continue;
            }
            let bob = 0.04 + (self.time * 2.0 + i as f32).sin() * 0.01;
            let place = Mat4::from_translation(Vec3::new(it.at.0, bob, it.at.1))
                * Mat4::from_rotation_y(i as f32 * 0.9)
                * Mat4::from_scale(Vec3::splat(1.3));
            scene::item(it.item, &mut moving, place);
            // A glint, so that nothing is lost in the dark.
            let glint = (self.time * 2.6 + i as f32 * 2.0).sin().max(0.0).powi(24);
            if glint > 0.02 {
                let spark = Skin::new(Tex::Plain, [1.0, 0.95, 0.7]).glow(4.0 * glint);
                moving.block(
                    Vec3::splat(0.025),
                    Mat4::from_translation(Vec3::new(it.at.0, 0.42, it.at.1)),
                    spark,
                );
            }
        }
        for (i, at) in self.papers.iter().enumerate() {
            let paper = Skin::new(Tex::Paper, [1.0; 3]).glow(if self.read.contains(&i) {
                0.0
            } else {
                0.12
            });
            moving.decal(
                Vec3::new(at.0 - 0.16, 0.02, at.1 + 0.2),
                Vec3::X * 0.32,
                Vec3::NEG_Z * 0.42,
                paper,
            );
        }
        if !self.prologue {
            for m in &self.level.markers {
                let key = match m.sign {
                    b'a' => 0,
                    b'c' => 1,
                    b'j' => 2,
                    _ => continue,
                };
                if !self.keys[key] {
                    let tag = Skin::new(
                        Tex::Metal,
                        [[0.9, 0.25, 0.2], [0.25, 0.4, 0.9], [0.95, 0.75, 0.2]][key],
                    )
                    .gloss(1.0)
                    .glow(0.35);
                    let y = 0.5 + (self.time * 2.0).sin() * 0.05;
                    let turn = Mat4::from_translation(Vec3::new(m.at.0, y, m.at.1))
                        * Mat4::from_rotation_y(self.time);
                    let mut k = Mesh::new();
                    k.block(
                        Vec3::new(0.14, 0.1, 0.02),
                        Mat4::from_translation(Vec3::new(-0.08, 0.0, 0.0)),
                        tag,
                    );
                    k.block(
                        Vec3::new(0.16, 0.025, 0.02),
                        Mat4::from_translation(Vec3::new(0.07, 0.0, 0.0)),
                        tag,
                    );
                    k.block(
                        Vec3::new(0.025, 0.06, 0.02),
                        Mat4::from_translation(Vec3::new(0.13, -0.035, 0.0)),
                        tag,
                    );
                    moving.add(&k, turn);
                }
            }
        }
        self.actors(&mut moving);
        self.gore.draw(&mut moving, &mut stains);

        let driving = self.scene.as_ref().is_some_and(|s| s.driving);
        let forward = (camera.target - camera.eye).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        if driving {
            crate::street::cab(camera.eye, self.time, &mut moving);
            // The figure in the road, caught in the headlights at the last.
            let age = self.scene.as_ref().map_or(0.0, |s| s.age);
            if age > 11.0 {
                let room = (PROLOGUE_GRID[0].len() - 8) as f32 * CELL;
                let spot = Vec3::new(self.player.pos.0 + room + 3.5, 0.0, self.player.pos.1);
                let pose = Pose::new(spot, -std::f32::consts::FRAC_PI_2, Stance::Reel);
                let look = crate::story::Who::Stranger.look();
                body::draw(&body::skeleton(&look, &pose), &mut moving);
            }
        }
        if let Some(at) = self.wreck {
            let place =
                Mat4::from_translation(Vec3::new(at.0, 0.0, at.1)) * Mat4::from_rotation_y(-1.25);
            crate::street::ambulance(place, self.time, &mut moving);
        }
        self.viewmodel(&camera, &mut moving);

        let torch = if driving {
            Some(Beam {
                eye: camera.eye + Vec3::new(1.0, -0.6, 0.0),
                dir: Vec3::new(1.0, -0.06, 0.0).normalize(),
                color: Vec3::new(1.0, 0.92, 0.75) * 9.0,
                range: 40.0,
                spread: 32.0,
            })
        } else {
            (self.player.flashlight && self.scene.as_ref().is_none_or(|s| !s.fallen)).then(|| {
                Beam {
                    eye: camera.eye + right * 0.16 - Vec3::Y * 0.14 - forward * 0.1,
                    dir: (forward - right * 0.025 + Vec3::Y * 0.02).normalize(),
                    color: Vec3::new(1.0, 0.93, 0.80) * 5.0,
                    range: 24.0,
                    spread: 27.0,
                }
            })
        };

        // The nearest lamps light the scene; the closest of them casts shadows.
        let mut near: Vec<usize> = (0..self.fittings.len())
            .filter(|&i| {
                let f = &self.fittings[i];
                dist((f.at.x, f.at.z), p) < VIEW
            })
            .collect();
        near.sort_by(|&a, &b| {
            let d = |i: usize| dist((self.fittings[i].at.x, self.fittings[i].at.z), p);
            d(a).total_cmp(&d(b))
        });
        let color = Vec3::from_array(self.theme.lamp);
        let power = |i: usize| {
            let f = &self.fittings[i];
            let t = self.time + i as f32 * 1.7;
            if f.failing && (t * 13.0).sin() + (t * 7.3).sin() + (t * 2.1).sin() > 1.1 {
                0.08
            } else if f.failing {
                0.7
            } else {
                1.0
            }
        };
        let shadowed = near.iter().copied().find(|&i| {
            let f = &self.fittings[i];
            self.level.line_of_sight(p, (f.at.x, f.at.z))
        });
        let ceiling = shadowed.map(|i| Beam {
            eye: self.fittings[i].at - Vec3::Y * 0.06,
            dir: Vec3::new(0.001, -1.0, 0.0).normalize(),
            color: color * 5.0 * power(i),
            range: 9.0,
            spread: 72.0,
        });
        let mut lamps: Vec<Lamp> = Vec::new();
        for &i in near.iter().take(13) {
            let f = &self.fittings[i];
            // The one that casts shadows gives only its spill here.
            let k = if Some(i) == shadowed { 0.35 } else { 1.0 };
            lamps.push(Lamp {
                eye: f.at - Vec3::Y * 0.25,
                color: color * 2.6 * power(i) * k,
                reach: 8.5,
                low: f.low,
                high: f.high,
            });
        }
        let all = (Vec3::splat(-1000.0), Vec3::splat(1000.0));
        // A little light on the faces while something is being said.
        if self.scene.as_ref().is_some_and(|s| !s.driving) {
            lamps.push(Lamp {
                eye: camera.eye + Vec3::new(0.0, 1.4, 0.0),
                color: Vec3::new(0.75, 0.8, 0.9) * 1.3,
                reach: 6.0,
                low: all.0,
                high: all.1,
            });
        }
        if self.muzzle > 0.0 {
            lamps.push(Lamp {
                eye: camera.eye + forward * 1.3 + Vec3::Y * 0.2,
                color: Vec3::new(1.0, 0.7, 0.35)
                    * if self.weapon == Weapon::Flamer {
                        2.2
                    } else {
                        3.2
                    },
                reach: 8.0,
                low: all.0,
                high: all.1,
            });
        }
        for fire in self.fires.iter().take(2) {
            lamps.push(Lamp {
                eye: Vec3::new(fire.at.0, 0.6, fire.at.1),
                color: Vec3::new(1.0, 0.45, 0.12) * (5.0 + (self.time * 21.0).sin()),
                reach: 8.0,
                low: all.0,
                high: all.1,
            });
        }
        if let Some(at) = self.wreck {
            // Its lights sweep the house fronts.
            let beat = (self.time * 5.0).sin() > 0.0;
            let colour = if beat {
                Vec3::new(1.0, 0.08, 0.06)
            } else {
                Vec3::new(0.12, 0.25, 1.0)
            };
            // The cab light, still on, spills out over the road.
            lamps.insert(
                0,
                Lamp {
                    eye: Vec3::new(at.0 - 3.2, 2.2, at.1 + 2.2),
                    color: Vec3::new(0.9, 0.92, 1.0) * 2.4,
                    reach: 9.0,
                    low: all.0,
                    high: all.1,
                },
            );
            lamps.insert(
                0,
                Lamp {
                    eye: Vec3::new(at.0, 2.8, at.1),
                    color: colour * 3.0,
                    reach: 9.0,
                    low: all.0,
                    high: all.1,
                },
            );
        }
        if driving {
            // Instrument glow on the dash and hands.
            lamps.push(Lamp {
                eye: camera.eye + Vec3::new(0.45, -0.15, 0.1),
                color: Vec3::new(0.55, 0.65, 0.6) * 0.55,
                reach: 2.0,
                low: all.0,
                high: all.1,
            });
            for k in 0..3 {
                let x = self.player.pos.0 + 9.0 + k as f32 * 15.0;
                lamps.push(Lamp {
                    eye: Vec3::new(x, 3.4, self.player.pos.1 - 2.5),
                    color: Vec3::new(1.0, 0.6, 0.25) * 4.0,
                    reach: 10.0,
                    low: all.0,
                    high: all.1,
                });
            }
        }

        let theme = &self.theme;
        let ambient = Vec3::from_array(theme.ambient);
        // Vision swims near death.
        let weak = if self.player.health <= 33.0 {
            0.35
        } else {
            0.0
        };
        World {
            camera,
            fixed: self.fixed.clone(),
            moving,
            stains,
            beams: [torch, ceiling],
            lamps,
            air: Air {
                fog: Vec3::from_array(theme.fog),
                thickness: theme.thickness,
                above: ambient * 1.35,
                below: ambient * 0.75,
                grade: Vec3::from_array(theme.grade),
                saturation: 0.9 - weak - self.player.hurt * 0.3,
                // Enough to show the beam, not to hide what it falls on.
                dust: 0.28,
            },
            time: self.time,
            retro,
            brightness,
        }
    }
}
