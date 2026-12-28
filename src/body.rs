//! Bodies of people and monsters: a skeleton of tapered segments that is both
//! what is drawn and what bullets hit.

use crate::mesh::{ring, Mesh, Skin};
use crate::texture::Tex;
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    Torso,
    Arm(usize),
    Leg(usize),
    Graft(usize),
    Extra,
}

/// One tapered piece of a body, in world space.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub part: Part,
    pub a: Vec3,
    pub b: Vec3,
    pub ra: f32,
    pub rb: f32,
    pub skin: Skin,
}

/// The rough shape of a creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Upright,
    Quad,
    Swarm,
    Flyer,
    Ceiling,
    Fused,
    Serpent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stance {
    Stand,
    Walk,
    Run,
    /// Against a wall with legs out.
    Sit,
    Kneel,
    /// Flat on the back.
    Lie,
    /// Flat on the front, dragging.
    Crawl,
    /// Arms out, lunging.
    Attack,
    Reel,
}

/// What a body looks like.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub plan: Plan,
    pub scale: f32,
    pub girth: f32,
    pub skin: Skin,
    pub top: Skin,
    pub legs: Skin,
    pub hair: bool,
    /// Head split open and spilling tendrils.
    pub bloomed: bool,
    /// One arm grown huge.
    pub lurch: bool,
    pub blades: bool,
    pub armour: bool,
    pub eyes: bool,
    /// Not turned: whole eyes and a shut mouth.
    pub alive: bool,
}

impl Look {
    pub fn human(shirt: [f32; 3], trousers: [f32; 3]) -> Self {
        Look {
            plan: Plan::Upright,
            scale: 1.0,
            girth: 1.0,
            skin: Skin::new(Tex::Flesh, [1.0, 0.92, 0.84])
                .gloss(0.12)
                .span(0.35),
            top: Skin::new(Tex::Cloth, shirt).span(0.6),
            legs: Skin::new(Tex::Cloth, trousers).span(0.6),
            hair: true,
            bloomed: false,
            lurch: false,
            blades: false,
            armour: false,
            eyes: true,
            alive: false,
        }
    }
}

/// How a body is standing right now.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: Vec3,
    pub yaw: f32,
    pub stance: Stance,
    /// Runs the walk cycle.
    pub phase: f32,
    /// 0 upright, 1 fallen flat: for going down and getting up.
    pub fall: f32,
    pub twitch: f32,
    pub head_gone: bool,
    pub arm_gone: [bool; 2],
    pub leg_gone: [bool; 2],
    /// Grafts showing: each still alive or already burst.
    pub grafts: [Option<bool>; 3],
    /// An attack: winding up below one half, striking at it, recovering after.
    pub act: f32,
    /// Fresh from a hit, 1 falling to 0, and which side it came from.
    pub flinch: f32,
    pub flinch_side: f32,
    /// Hunting: arms out, jaw open, eyes lit.
    pub menace: bool,
    /// Picks the gait, the limp and the way it swings.
    pub variant: u32,
    /// Lies on its face rather than its back.
    pub prone: bool,
}

impl Pose {
    pub fn new(at: Vec3, yaw: f32, stance: Stance) -> Self {
        Pose {
            at,
            yaw,
            stance,
            phase: 0.0,
            fall: 0.0,
            twitch: 0.0,
            head_gone: false,
            arm_gone: [false; 2],
            leg_gone: [false; 2],
            grafts: [None; 3],
            act: 0.0,
            flinch: 0.0,
            flinch_side: 0.0,
            menace: false,
            variant: 0,
            prone: false,
        }
    }
}

struct Rig {
    out: Vec<Segment>,
    to_world: Mat4,
    scale: f32,
}

impl Rig {
    fn add(&mut self, part: Part, a: Vec3, b: Vec3, ra: f32, rb: f32, skin: Skin) {
        self.out.push(Segment {
            part,
            a: self.to_world.transform_point3(a * self.scale),
            b: self.to_world.transform_point3(b * self.scale),
            ra: ra * self.scale,
            rb: rb * self.scale,
            skin,
        });
    }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// The pieces of a body as it stands. Forward is -Z before turning.
pub fn skeleton(look: &Look, pose: &Pose) -> Vec<Segment> {
    let mut rig = Rig {
        out: Vec::with_capacity(32),
        to_world: Mat4::from_translation(pose.at) * Mat4::from_rotation_y(-pose.yaw),
        scale: look.scale,
    };
    match look.plan {
        Plan::Upright => upright(&mut rig, look, pose),
        Plan::Quad => quad(&mut rig, look, pose),
        Plan::Swarm => swarm(&mut rig, look, pose),
        Plan::Flyer => flock(&mut rig, look, pose),
        Plan::Ceiling => weaver(&mut rig, look, pose),
        Plan::Fused => fused(&mut rig, look, pose),
        Plan::Serpent => serpent(&mut rig, look, pose),
    }
    rig.out
}

fn upright(rig: &mut Rig, look: &Look, pose: &Pose) {
    let g = look.girth;
    let t = pose.phase;
    let flat = matches!(pose.stance, Stance::Lie | Stance::Crawl);
    let (stride, lift) = match pose.stance {
        Stance::Walk => (0.28, 0.07),
        Stance::Run => (0.50, 0.16),
        Stance::Crawl => (0.12, 0.0),
        _ => (0.0, 0.0),
    };
    let fall = if flat { 1.0 } else { pose.fall };
    // Fallen bodies turn about the hips and settle on the floor.
    if fall > 0.0 {
        let face = if pose.stance == Stance::Crawl || pose.prone {
            -1.0
        } else {
            1.0
        };
        let hips = 0.95 - 0.78 * fall;
        rig.to_world *= Mat4::from_translation(v(0.0, hips * look.scale, 0.0))
            * Mat4::from_rotation_x(face * fall * std::f32::consts::FRAC_PI_2)
            * Mat4::from_translation(v(0.0, -0.95 * look.scale, 0.0));
    }
    let turned = !look.alive;
    let sick = f32::from(turned);
    let seed = pose.variant as f32 * 1.7;
    let bob = if stride > 0.0 && !flat {
        (t * 2.0).sin().abs() * 0.03
    } else {
        (t * 0.6).sin() * 0.006
    };
    // One leg is bad: the hips drop onto it and the whole body rolls.
    let bad = (pose.variant % 2) as usize;
    let weight = (t + bad as f32 * std::f32::consts::PI).sin().max(0.0);
    let limp = if turned && pose.stance == Stance::Walk {
        weight * 0.06
    } else {
        0.0
    };
    let roll = if turned && stride > 0.0 && !flat {
        (t + seed).sin() * 0.05 + limp * if bad == 0 { -1.0 } else { 1.0 }
    } else {
        (t * 0.9 + seed).sin() * 0.018 * sick
    };
    // Drawn back to strike, then thrown forward.
    let (wind, hit) = strike(pose);
    let (mut hip_y, mut lean) = (0.95 + bob - limp, 0.10 + 0.12 * sick);
    match pose.stance {
        Stance::Sit => (hip_y, lean) = (0.16, -0.05),
        Stance::Kneel => (hip_y, lean) = (0.45, 0.55),
        Stance::Run => lean = 0.46,
        Stance::Attack => {
            lean = 0.25 - wind * 0.45 + hit * 0.50;
            hip_y -= hit * 0.09;
        }
        Stance::Reel => lean = -0.34,
        _ => {}
    }
    lean -= pose.flinch * 0.45;
    let lunge = if pose.stance == Stance::Attack {
        hit * 0.24 - wind * 0.07
    } else {
        0.0
    };
    let pelvis = v(roll * 0.5, hip_y, -lunge * 0.5);
    let heave = (t * 2.1 + seed).sin() * 0.014 * sick;
    let chest = pelvis
        + v(
            pose.twitch * 0.04 + roll + pose.flinch * pose.flinch_side * 0.14,
            0.50 - lean.abs() * 0.12 + heave,
            -lean * 0.45 - lunge * 0.5,
        );
    let neck = chest + v(0.0, 0.11, -lean * 0.1);
    // The turned let their heads loll, then snap them over without warning.
    let snap = ((t * 1.3 + seed).sin() * (t * 3.7 + seed).sin()).powi(7) * sick;
    let (loll, droop) = if look.alive {
        (0.0, 0.0)
    } else {
        let side = if pose.variant.is_multiple_of(3) {
            -0.055
        } else {
            0.045
        };
        (side + snap * 0.16, 0.035)
    };
    let head_at = neck
        + v(
            loll + pose.twitch * 0.07 + pose.flinch * pose.flinch_side * 0.10,
            0.17 - droop - snap.abs() * 0.04 + wind * 0.03,
            -0.04 - droop - lean * 0.12 + pose.flinch * 0.14 - hit * 0.06,
        );
    let waist = pelvis.lerp(chest, 0.42);
    rig.add(
        Part::Torso,
        pelvis + v(0.0, 0.02, 0.0),
        waist,
        0.128 * g,
        0.115 * g,
        look.top,
    );
    rig.add(Part::Torso, waist, chest, 0.118 * g, 0.175 * g, look.top);
    rig.add(Part::Torso, chest, neck, 0.155 * g, 0.070, look.top);
    // Shoulders wide enough to hang the arms from, one carried lower.
    let slump = v(0.0, if look.alive { 0.0 } else { 0.035 }, 0.0);
    let across = v(0.19 * g, 0.0, 0.0);
    rig.add(
        Part::Torso,
        chest - across - slump,
        chest + v(0.0, 0.03, 0.0),
        0.078 * g,
        0.095 * g,
        look.top,
    );
    rig.add(
        Part::Torso,
        chest + v(0.0, 0.03, 0.0),
        chest + across,
        0.095 * g,
        0.078 * g,
        look.top,
    );
    let seat = v(0.085 * g, -0.04, 0.0);
    rig.add(
        Part::Torso,
        pelvis - seat,
        pelvis + seat,
        0.108 * g,
        0.108 * g,
        look.legs,
    );
    // A hospital gown hangs open to the thighs.
    if look.top.tex == Tex::Gown && !flat && !matches!(pose.stance, Stance::Sit | Stance::Kneel) {
        rig.add(
            Part::Torso,
            pelvis + v(0.0, 0.08, 0.0),
            pelvis - v(0.0, 0.30, 0.0),
            0.135 * g,
            0.170 * g,
            look.top,
        );
    }
    if look.armour {
        let plate = Skin::new(Tex::Vinyl, [0.10, 0.11, 0.14])
            .gloss(0.6)
            .span(0.5);
        rig.add(
            Part::Extra,
            pelvis.lerp(chest, 0.45) - v(0.0, 0.0, 0.05),
            chest - v(0.0, 0.02, 0.05),
            0.17 * g,
            0.20 * g,
            plate,
        );
    }
    if !pose.head_gone {
        rig.add(
            Part::Torso,
            neck - v(0.0, 0.04, 0.0),
            head_at - v(0.0, 0.07, 0.0),
            0.062,
            0.058,
            look.skin,
        );
        if look.bloomed {
            // The skull has opened like a flower.
            let raw = Skin::new(Tex::Graft, [1.0; 3])
                .gloss(0.9)
                .glow(0.18)
                .span(0.25);
            rig.add(
                Part::Head,
                head_at - v(0.0, 0.08, 0.0),
                head_at,
                0.085,
                0.11,
                look.skin,
            );
            for i in 0..5 {
                let a = i as f32 / 5.0 * std::f32::consts::TAU + 0.3;
                let out = v(a.cos(), 0.0, a.sin());
                let wave = (t * 2.3 + i as f32 * 1.7).sin();
                let mid = head_at + out * 0.17 + v(0.0, 0.17 + wave * 0.05, 0.0);
                let tip = mid + out * 0.14 + v(wave * 0.08, 0.10 - wave * 0.12, -0.06);
                rig.add(Part::Graft(0), head_at, mid, 0.05, 0.028, raw);
                rig.add(Part::Graft(0), mid, tip, 0.028, 0.006, raw);
            }
        } else {
            let gape = if pose.stance == Stance::Attack {
                0.03 + wind * 0.03 + hit * 0.01
            } else if pose.menace {
                0.030 + (t * 5.0 + seed).sin().abs() * 0.018
            } else {
                0.012 + pose.flinch * 0.03
            };
            face(rig, look, head_at, gape, pose.menace);
            if look.hair {
                let hair = Skin::new(Tex::Hair, [1.0; 3]).span(0.3);
                rig.add(
                    Part::Head,
                    head_at + v(0.0, 0.05, 0.02),
                    head_at + v(0.0, 0.075, 0.015),
                    0.11,
                    0.075,
                    hair,
                );
            }
        }
    } else {
        let raw = Skin::new(Tex::Muscle, [1.0; 3]).gloss(0.9).span(0.3);
        rig.add(
            Part::Torso,
            neck - v(0.0, 0.03, 0.0),
            neck + v(0.0, 0.07, 0.0),
            0.07,
            0.04,
            raw,
        );
    }
    for side in 0..2 {
        let x = if side == 0 { -1.0 } else { 1.0 };
        let phase = t + side as f32 * std::f32::consts::PI;
        // Arms.
        let low = if side == 0 && !look.alive { 0.035 } else { 0.0 };
        let shoulder = chest + v(x * 0.215 * g, -low, 0.0);
        let big = look.lurch && side == 1;
        let fat = if big { 2.4 } else { 1.0 };
        let long = if big { 1.45 } else { 1.0 };
        if pose.arm_gone[side] {
            let raw = Skin::new(Tex::Muscle, [1.0; 3]).gloss(0.9).span(0.3);
            rig.add(
                Part::Torso,
                shoulder,
                shoulder + v(x * 0.08, -0.08, 0.0),
                0.065,
                0.04,
                raw,
            );
        } else {
            let swing = -phase.sin() * stride * 0.45;
            let (elbow, hand) = match pose.stance {
                Stance::Attack => attack_arm(pose, side, shoulder, x, long),
                Stance::Reel => (
                    shoulder + v(x * 0.20, -0.12, 0.08),
                    shoulder + v(x * 0.34, 0.04 + (t * 9.0 + x).sin() * 0.08, -0.06),
                ),
                Stance::Sit => (
                    shoulder + v(x * 0.08, -0.29, 0.02),
                    v(x * 0.30, 0.06, -0.24),
                ),
                Stance::Lie | Stance::Crawl => {
                    let reach = if pose.stance == Stance::Crawl {
                        phase.sin() * 0.18
                    } else {
                        0.0
                    };
                    let up = if pose.stance == Stance::Crawl {
                        0.28
                    } else {
                        -0.27
                    };
                    (
                        shoulder + v(x * 0.17, up * 0.5 + reach, -0.04),
                        shoulder + v(x * 0.13, up + reach * 1.8, -0.02),
                    )
                }
                Stance::Kneel => (
                    shoulder + v(x * 0.03, -0.24, -0.14),
                    shoulder + v(-x * 0.08, -0.40, -0.36 + (t * 5.0 + x).sin() * 0.05),
                ),
                // Flailing, hands thrown out ahead of itself.
                Stance::Run => (
                    shoulder + v(x * 0.13, -0.17 + swing * 0.3, swing * 1.4 - 0.12),
                    shoulder + v(x * 0.09, -0.08 - swing * 0.6, swing * 1.8 - 0.42),
                ),
                _ if pose.menace && !look.alive && (pose.variant % 3 != 1 || side == 1) => {
                    // Reaching, clawing at the air.
                    let claw = (t * 2.4 + side as f32 * 2.0 + seed).sin() * 0.09;
                    (
                        shoulder + v(x * 0.11, -0.14, -0.22 * long),
                        shoulder + v(x * 0.01, -0.07 + claw, (-0.50 - claw * 0.6) * long),
                    )
                }
                _ => {
                    // One arm hangs, the other reaches a little.
                    let reach = if side == 1 && pose.stance == Stance::Walk {
                        -0.22
                    } else {
                        0.0
                    };
                    (
                        shoulder + v(x * 0.06, -0.29 * long, swing * 0.5 + reach * 0.5),
                        shoulder + v(x * 0.07, -0.55 * long, swing + reach - 0.03),
                    )
                }
            };
            let part = Part::Arm(side);
            rig.add(
                part,
                shoulder,
                elbow,
                0.070 * g.sqrt() * fat,
                0.048 * fat,
                look.top,
            );
            rig.add(part, elbow, hand, 0.047 * fat, 0.031 * fat, look.skin);
            let toward = (hand - elbow).normalize_or(Vec3::NEG_Y);
            let palm = hand + toward * 0.065 * fat;
            rig.add(part, hand, palm, 0.034 * fat, 0.030 * fat, look.skin);
            // Fingers, hooked into claws once turned.
            let across = toward.cross(Vec3::Z).normalize_or(Vec3::X);
            let hook = if look.alive { 0.008 } else { 0.040 };
            let claw = if look.alive { 0.065 } else { 0.105 };
            for k in [-1.0, 0.0, 1.0] {
                let root = palm + across * k * 0.020 * fat;
                let spread = if look.alive { 0.010 } else { 0.028 };
                let tip = root + (toward * claw + Vec3::NEG_Z * hook + across * k * spread) * fat;
                rig.add(
                    part,
                    root,
                    tip,
                    0.012 * fat,
                    0.003 * fat,
                    look.skin.shade(if look.alive { 0.85 } else { 0.45 }),
                );
            }
            if look.blades {
                let steel = Skin::new(Tex::Metal, [1.0; 3]).gloss(0.9).span(0.2);
                rig.add(
                    part,
                    hand + toward * 0.05,
                    hand + toward * 0.34,
                    0.016,
                    0.003,
                    steel,
                );
            }
        }
        // Legs.
        let hip = pelvis + v(x * 0.095 * g, -0.03, 0.0);
        let drag = if turned && side == bad && pose.stance == Stance::Walk {
            0.35
        } else {
            1.0
        };
        let step = if pose.stance == Stance::Attack {
            // A lunging step on the strike.
            if side == bad {
                -0.06
            } else {
                0.30 * hit
            }
        } else {
            0.0
        };
        let s = phase.sin() * stride - step;
        let up = phase.cos().max(0.0) * lift * drag * drag;
        let (knee, foot) = match pose.stance {
            Stance::Sit => (v(x * 0.15, 0.20, -0.42), v(x * 0.19, 0.07, -0.84)),
            Stance::Kneel => (v(x * 0.14, 0.09, -0.22), v(x * 0.14, 0.08, 0.24)),
            _ => (
                v(x * 0.11, hip_y * 0.53 + up, s * 0.55 - 0.035),
                v(x * 0.12, 0.07 + up * 1.4, s),
            ),
        };
        let part = Part::Leg(side);
        if pose.leg_gone[side] {
            let raw = Skin::new(Tex::Muscle, [1.0; 3]).gloss(0.9).span(0.3);
            rig.add(part, hip, hip.lerp(knee, 0.6), 0.09 * g, 0.055, look.legs);
            rig.add(
                Part::Torso,
                hip.lerp(knee, 0.6),
                hip.lerp(knee, 0.75),
                0.055,
                0.02,
                raw,
            );
        } else {
            rig.add(part, hip, knee, 0.108 * g, 0.070 * g, look.legs);
            rig.add(part, knee, foot, 0.068 * g, 0.048, look.legs);
            let shoe = Skin::new(Tex::Vinyl, [0.09, 0.07, 0.06]).gloss(0.3);
            rig.add(
                part,
                foot + v(0.0, -0.02, 0.02),
                foot + v(0.0, -0.03, -0.14),
                0.05,
                0.038,
                shoe,
            );
        }
    }
    let spots = [
        chest + v(0.14, 0.06, -0.13),
        pelvis.lerp(chest, 0.35) + v(-0.13, 0.0, -0.09),
        chest + v(-0.08, 0.10, 0.16),
    ];
    grafts(rig, pose, spots);
    // Ribs showing through where something fed on it.
    if turned && !look.armour && pose.variant % 3 != 1 {
        let side = if bad == 0 { -1.0 } else { 1.0 };
        let gore = Skin::new(Tex::Muscle, [0.7, 0.3, 0.28])
            .gloss(0.6)
            .span(0.2);
        let bone = Skin::new(Tex::Plain, [0.22, 0.18, 0.13]);
        let mid = pelvis.lerp(chest, 0.62) + v(side * 0.06 * g, 0.0, -0.12 * g);
        rig.add(
            Part::Torso,
            mid - v(0.0, 0.07, 0.0),
            mid + v(0.0, 0.07, 0.0),
            0.055 * g,
            0.050 * g,
            gore,
        );
        for k in 0..3 {
            let y = v(0.0, (k as f32 - 1.0) * 0.045, -0.052 * g);
            rig.add(
                Part::Torso,
                mid + y - v(0.045, 0.0, 0.0),
                mid + y + v(0.045, -0.012, 0.0),
                0.006,
                0.004,
                bone,
            );
        }
    }
}

/// How far an attack is drawn back and how far it has landed, each 0 to 1.
fn strike(pose: &Pose) -> (f32, f32) {
    if pose.stance != Stance::Attack {
        return (0.0, 0.0);
    }
    let a = pose.act;
    let wind = if a < 0.4 {
        (a / 0.4).powf(0.6)
    } else {
        (1.0 - (a - 0.4) / 0.1).max(0.0)
    };
    let hit = if a < 0.4 {
        0.0
    } else if a < 0.52 {
        (a - 0.4) / 0.12
    } else {
        (1.0 - (a - 0.65) / 0.35).clamp(0.0, 1.0)
    };
    (wind, hit)
}

/// Either both claws brought down from overhead, or one wide swipe.
fn attack_arm(pose: &Pose, side: usize, shoulder: Vec3, x: f32, long: f32) -> (Vec3, Vec3) {
    let (wind, hit) = strike(pose);
    let rest = (v(x * 0.10, -0.16, -0.20), v(x * 0.04, -0.14, -0.46));
    let swiping = !pose.variant.is_multiple_of(2);
    let (back, through) = if swiping && side == 1 {
        (
            (v(0.34, 0.02, 0.10), v(0.52, 0.22, 0.12)),
            (v(-0.06, -0.06, -0.34), v(-0.46, -0.20, -0.42)),
        )
    } else if swiping {
        (rest, (v(-0.10, -0.10, -0.26), v(-0.02, -0.02, -0.52)))
    } else {
        (
            (v(x * 0.20, 0.20, 0.02), v(x * 0.14, 0.48, 0.08)),
            (v(x * 0.06, -0.12, -0.32), v(-x * 0.08, -0.34, -0.56)),
        )
    };
    let at = |r: Vec3, b: Vec3, t: Vec3| shoulder + r.lerp(b, wind).lerp(t, hit) * long;
    (at(rest.0, back.0, through.0), at(rest.1, back.1, through.1))
}

/// Skull, sunken eyes, nose and a torn mouth full of teeth.
fn face(rig: &mut Rig, look: &Look, at: Vec3, gape: f32, menace: bool) {
    let head = Part::Head;
    let skin = look.skin;
    rig.add(
        head,
        at - v(0.0, 0.015, 0.0),
        at + v(0.0, 0.045, 0.01),
        0.092,
        0.102,
        skin,
    );
    // Cheeks and chin narrow toward the jaw.
    rig.add(
        head,
        at - v(0.0, 0.015, 0.02),
        at - v(0.0, 0.085, 0.035),
        0.078,
        0.046,
        skin,
    );
    rig.add(
        head,
        at + v(-0.05, 0.038, -0.078),
        at + v(0.05, 0.038, -0.078),
        0.022,
        0.022,
        skin.shade(0.8),
    );
    rig.add(
        head,
        at + v(0.0, 0.012, -0.095),
        at + v(0.0, -0.022, -0.105),
        0.012,
        0.018,
        skin.shade(0.9),
    );
    if look.alive {
        living_face(rig, look, at);
        return;
    }
    let hollow = Skin::new(Tex::Plain, [0.012, 0.004, 0.004]);
    let pupil = if menace {
        Skin::new(Tex::Plain, [1.0, 0.16, 0.06]).glow(3.2)
    } else {
        Skin::new(Tex::Plain, [1.0, 0.78, 0.35]).glow(0.9)
    };
    for x in [-0.036, 0.036] {
        let socket = at + v(x, 0.012, -0.084);
        rig.add(
            head,
            socket,
            socket + v(0.0, 0.0, -0.006),
            0.029,
            0.026,
            hollow,
        );
        if look.eyes {
            let eye = socket + v(x * 0.05, -0.002, -0.022);
            rig.add(head, eye, eye + v(0.0, 0.0, -0.002), 0.0055, 0.0055, pupil);
        }
    }
    let gore = Skin::new(Tex::Muscle, [0.55, 0.12, 0.10])
        .gloss(0.95)
        .span(0.15);
    let tooth = Skin::new(Tex::Plain, [0.62, 0.55, 0.38]).gloss(0.6);
    // The jaw hangs below the mouth and works with it.
    rig.add(
        head,
        at + v(0.0, -0.055, -0.02),
        at + v(0.0, -0.085 - gape, -0.075),
        0.045,
        0.024,
        look.skin.shade(0.75),
    );
    let mouth = at + v(0.0, -0.052, -0.078);
    rig.add(
        head,
        mouth - v(0.03, gape * 0.5, 0.0),
        mouth - v(-0.03, gape * 0.5, 0.0),
        0.018,
        0.018,
        gore,
    );
    for i in 0..5 {
        let x = -0.024 + i as f32 * 0.012;
        for (y, to) in [(0.004, -0.008), (-gape - 0.004, 0.008)] {
            let root = mouth + v(x, y, -0.019);
            rig.add(head, root, root + v(0.0, to, -0.002), 0.0045, 0.0012, tooth);
        }
    }
    // What it last did runs down the chin.
    rig.add(
        head,
        mouth + v(0.012, -gape - 0.006, -0.012),
        mouth + v(0.016, -gape - 0.062, 0.012),
        0.009,
        0.003,
        gore,
    );
}

fn living_face(rig: &mut Rig, look: &Look, at: Vec3) {
    let head = Part::Head;
    let white = Skin::new(Tex::Plain, [0.75, 0.73, 0.70]).glow(0.04);
    let iris = Skin::new(Tex::Plain, [0.08, 0.05, 0.03]).gloss(1.0);
    for x in [-0.034, 0.034] {
        let eye = at + v(x, 0.010, -0.092);
        rig.add(head, eye, eye + v(0.0, 0.0, -0.004), 0.011, 0.010, white);
        let pupil = eye + v(0.0, 0.0, -0.012);
        rig.add(
            head,
            pupil,
            pupil + v(0.0, 0.0, -0.002),
            0.0055,
            0.0055,
            iris,
        );
        let brow = eye + v(0.0, 0.022, -0.004);
        rig.add(
            head,
            brow - v(0.016, 0.0, 0.0),
            brow + v(0.016, 0.0, 0.0),
            0.004,
            0.004,
            look.skin.shade(0.35),
        );
    }
    let lips = look.skin.shade(0.6);
    let mouth = at + v(0.0, -0.052, -0.080);
    rig.add(
        head,
        mouth - v(0.022, 0.0, 0.0),
        mouth + v(0.022, 0.0, 0.0),
        0.007,
        0.007,
        lips,
    );
}

/// The parasites pushing out through the skin, pulsing.
fn grafts(rig: &mut Rig, pose: &Pose, spots: [Vec3; 3]) {
    let raw = Skin::new(Tex::Graft, [1.0; 3]).gloss(1.0).span(0.2);
    for (i, (graft, at)) in pose.grafts.into_iter().zip(spots).enumerate() {
        match graft {
            None => {}
            Some(true) => {
                let beat = 1.0 + (pose.phase * 3.0 + i as f32 * 2.0).sin() * 0.14;
                let core = raw.glow(0.75);
                rig.add(
                    Part::Graft(i),
                    at,
                    at + v(0.0, 0.025, 0.0),
                    0.085 * beat,
                    0.07 * beat,
                    core,
                );
                for k in 0..3 {
                    let a = k as f32 * 2.1 + pose.phase * 0.7;
                    let tip = at + v(a.cos() * 0.15, a.sin() * 0.13, (a * 1.6).sin() * 0.11);
                    rig.add(Part::Graft(i), at, tip, 0.03, 0.005, raw.glow(0.25));
                }
            }
            Some(false) => {
                let dead = Skin::new(Tex::Muscle, [0.18, 0.12, 0.12]).gloss(0.7);
                rig.add(Part::Extra, at, at + v(0.0, -0.05, 0.0), 0.06, 0.02, dead);
            }
        }
    }
}

fn quad(rig: &mut Rig, look: &Look, pose: &Pose) {
    let t = pose.phase;
    let down = pose.fall.max(f32::from(pose.stance == Stance::Lie));
    let y = 0.52 - 0.40 * down;
    let (wind, hit) = strike(pose);
    let lunge = hit * 0.30 - wind * 0.12;
    // A gallop heaves the back; standing, it breathes hard.
    let y = y + if pose.stance == Stance::Run {
        (t * 2.0).sin() * 0.07
    } else {
        (t * 2.4).sin() * 0.012 * (1.0 - down)
    };
    let rear = v(0.0, y, 0.32);
    let front = v(0.0, y + 0.03 + lunge, -0.28 - lunge);
    rig.add(
        Part::Torso,
        rear,
        front,
        0.14 * look.girth,
        0.19 * look.girth,
        look.skin,
    );
    let ribs = Skin::new(Tex::Muscle, [1.0; 3]).gloss(0.9).span(0.3);
    rig.add(
        Part::Extra,
        rear + v(0.08, 0.04, -0.12),
        front + v(0.09, 0.02, 0.14),
        0.07,
        0.09,
        ribs,
    );
    let snarl = if pose.menace {
        (t * 6.0).sin().abs() * 0.05
    } else {
        0.0
    };
    let head = front
        + v(
            pose.flinch * pose.flinch_side * 0.1,
            0.14 - down * 0.14 - f32::from(pose.menace) * 0.07,
            -0.22 + pose.flinch * 0.12,
        );
    if !pose.head_gone {
        rig.add(Part::Torso, front, head, 0.11, 0.08, look.skin);
        if look.bloomed {
            let raw = Skin::new(Tex::Graft, [1.0; 3])
                .gloss(1.0)
                .glow(0.2)
                .span(0.2);
            let gape = 0.11 + (t * 3.0).sin().abs() * 0.04;
            for x in [-1.0, 1.0] {
                rig.add(
                    Part::Head,
                    head,
                    head + v(x * gape, -0.02, -0.30),
                    0.07,
                    0.015,
                    raw,
                );
            }
            rig.add(
                Part::Graft(0),
                head,
                head + v(0.0, 0.05, -0.12),
                0.06,
                0.03,
                raw.glow(0.6),
            );
        } else {
            rig.add(
                Part::Head,
                head,
                head + v(0.0, -0.05, -0.24),
                0.095,
                0.045,
                look.skin,
            );
            // The lower jaw, snapping.
            rig.add(
                Part::Head,
                head + v(0.0, -0.05, -0.04),
                head + v(0.0, -0.10 - snarl - hit * 0.08, -0.21),
                0.055,
                0.022,
                look.skin.shade(0.7),
            );
            let tooth = Skin::new(Tex::Plain, [0.62, 0.55, 0.38]).gloss(0.6);
            for x in [-0.03, 0.03] {
                rig.add(
                    Part::Head,
                    head + v(x, -0.07, -0.20),
                    head + v(x, -0.13, -0.21),
                    0.009,
                    0.002,
                    tooth,
                );
            }
            let eye = if pose.menace {
                Skin::new(Tex::Plain, [1.0, 0.2, 0.08]).glow(3.0)
            } else {
                Skin::new(Tex::Plain, [0.9, 0.7, 0.3]).glow(0.6)
            };
            for x in [-0.055, 0.055] {
                rig.add(
                    Part::Head,
                    head + v(x, 0.04, -0.07),
                    head + v(x, 0.04, -0.085),
                    0.016,
                    0.012,
                    eye,
                );
            }
            for x in [-0.07, 0.07] {
                rig.add(
                    Part::Head,
                    head + v(x, 0.06, 0.02),
                    head + v(x * 1.3, 0.17, 0.06),
                    0.035,
                    0.006,
                    look.skin,
                );
            }
        }
    }
    for (i, (x, z, offset)) in [
        (-0.13, -0.24, 0.0),
        (0.13, -0.24, 3.1),
        (-0.11, 0.28, 3.1),
        (0.11, 0.28, 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        let stride = match pose.stance {
            Stance::Walk => 0.16,
            Stance::Run => 0.34,
            _ => 0.0,
        };
        let s = (t + offset).sin() * stride;
        let top = v(x, y, z);
        let knee = v(
            x * 1.25,
            y * 0.52,
            z + s * 0.5 + if z > 0.0 { 0.09 } else { -0.03 },
        );
        let paw = v(x * 1.3, 0.04, z + s + down * 0.3);
        let part = Part::Leg(i / 2);
        rig.add(part, top, knee, 0.07, 0.04, look.skin);
        rig.add(part, knee, paw, 0.038, 0.028, look.skin);
    }
    rig.add(
        Part::Extra,
        rear,
        rear + v((t * 1.7).sin() * 0.1, 0.12, 0.30),
        0.035,
        0.008,
        look.skin,
    );
    grafts(
        rig,
        pose,
        [v(0.0, y + 0.2, 0.0), v(0.12, y, 0.2), v(-0.12, y, -0.1)],
    );
}

/// A knot of rats that moves as one.
fn swarm(rig: &mut Rig, look: &Look, pose: &Pose) {
    let dead = pose.fall >= 1.0;
    for i in 0..14 {
        let k = i as f32;
        let spin = if dead {
            0.0
        } else {
            pose.phase * (0.5 + (k % 3.0) * 0.3)
        };
        let a = k * 2.4 + spin;
        let r = 0.12 + (k % 5.0) * 0.11;
        let at = v(a.cos() * r, 0.07, a.sin() * r);
        let face = v(-a.sin(), 0.0, a.cos()) * 0.17;
        rig.add(Part::Torso, at, at + face, 0.065, 0.03, look.skin);
        rig.add(Part::Extra, at, at - face * 1.3, 0.016, 0.003, look.top);
        if i % 3 == 0 {
            let eye = Skin::new(Tex::Plain, [1.0, 0.25, 0.1]).glow(0.9);
            rig.add(
                Part::Extra,
                at + face + v(0.0, 0.04, 0.0),
                at + face * 1.05 + v(0.0, 0.04, 0.0),
                0.011,
                0.009,
                eye,
            );
        }
    }
}

fn flock(rig: &mut Rig, look: &Look, pose: &Pose) {
    let dead = pose.fall >= 1.0;
    for i in 0..8 {
        let k = i as f32;
        let a = k * 2.3
            + if dead {
                0.0
            } else {
                pose.phase * (0.6 + (k % 3.0) * 0.25)
            };
        let r = 0.2 + (k % 4.0) * 0.18;
        let y = if dead {
            0.06
        } else {
            1.5 + (pose.phase * 2.0 + k).sin() * 0.35
        };
        let at = v(a.cos() * r, y, a.sin() * r);
        let face = v(-a.sin(), 0.0, a.cos());
        let side = v(a.cos(), 0.0, a.sin());
        rig.add(Part::Torso, at, at + face * 0.17, 0.065, 0.035, look.skin);
        let flap = if dead {
            0.0
        } else {
            (pose.phase * 9.0 + k * 1.3).sin() * 0.14
        };
        for s in [-1.0, 1.0] {
            rig.add(
                Part::Arm(0),
                at + face * 0.05,
                at + side * s * 0.27 + v(0.0, flap, 0.0),
                0.035,
                0.006,
                look.skin,
            );
        }
        rig.add(
            Part::Extra,
            at + face * 0.17,
            at + face * 0.24,
            0.02,
            0.003,
            look.top,
        );
    }
}

/// An insect the size of a person, low on splayed legs.
fn weaver(rig: &mut Rig, look: &Look, pose: &Pose) {
    let t = pose.phase;
    let y = 0.55 - 0.42 * pose.fall;
    rig.add(
        Part::Torso,
        v(0.0, y, 0.15),
        v(0.0, y - 0.02, -0.25),
        0.20,
        0.15,
        look.skin,
    );
    let sac = Skin::new(Tex::Graft, [0.8, 0.9, 0.6])
        .gloss(1.0)
        .glow(0.15)
        .span(0.3);
    rig.add(
        Part::Extra,
        v(0.0, y + 0.05, 0.2),
        v(0.0, y + 0.12, 0.72),
        0.14,
        0.24,
        sac,
    );
    let head = v(0.0, y - 0.04, -0.42);
    if !pose.head_gone {
        rig.add(Part::Head, v(0.0, y, -0.25), head, 0.09, 0.11, look.skin);
        let eye = Skin::new(Tex::Plain, [0.8, 1.0, 0.3]).glow(0.8);
        for x in [-0.07, -0.025, 0.025, 0.07] {
            rig.add(
                Part::Head,
                head + v(x, 0.04, -0.09),
                head + v(x, 0.04, -0.105),
                0.018,
                0.014,
                eye,
            );
        }
        for x in [-0.06, 0.06] {
            rig.add(
                Part::Head,
                head + v(x, -0.05, -0.06),
                head + v(x * 0.3, -0.18, -0.20),
                0.028,
                0.005,
                look.top,
            );
        }
    }
    for i in 0..6 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let z = -0.20 + (i / 2) as f32 * 0.22;
        let step = if pose.stance == Stance::Walk || pose.stance == Stance::Run {
            (t * 1.6 + i as f32 * 2.0).sin()
        } else {
            0.0
        };
        let curl = 1.0 - pose.fall * 0.6;
        let top = v(side * 0.16, y, z);
        let knee = v(
            side * 0.55 * curl,
            y + 0.33,
            z + (z - 0.02) * 0.9 + step * 0.1,
        );
        let foot = v(
            side * 0.95 * curl,
            0.03 + step.max(0.0) * 0.1,
            z + (z - 0.02) * 1.9 + step * 0.22,
        );
        rig.add(Part::Leg(i % 2), top, knee, 0.055, 0.036, look.skin);
        rig.add(Part::Leg(i % 2), knee, foot, 0.036, 0.008, look.top);
    }
    grafts(
        rig,
        pose,
        [
            v(0.0, y + 0.2, -0.05),
            v(0.15, y + 0.1, 0.4),
            v(-0.15, y + 0.1, 0.4),
        ],
    );
}

/// Several people grown into one.
fn fused(rig: &mut Rig, look: &Look, pose: &Pose) {
    let t = pose.phase;
    let sink = pose.fall * 0.75;
    let mid = v(0.0, 1.0 - sink, 0.0);
    rig.add(
        Part::Torso,
        v(0.0, 0.45 - sink * 0.4, 0.0),
        mid,
        0.42,
        0.48,
        look.skin,
    );
    rig.add(
        Part::Torso,
        mid,
        v(0.0, 1.55 - sink * 1.5, -0.08),
        0.46,
        0.24,
        look.skin,
    );
    for i in 0..4 {
        let k = i as f32;
        let a = k * 1.7 - 1.0;
        let base = mid
            + v(
                a.sin() * 0.38,
                0.1 + (k * 2.0).sin() * 0.35,
                -a.cos() * 0.30,
            );
        let wave = (t * 1.5 + k * 1.3).sin();
        let head = base + v(a.sin() * 0.22, 0.10 + wave * 0.05, -a.cos() * 0.22);
        if !pose.head_gone || i > 0 {
            rig.add(Part::Head, base, head, 0.07, 0.11, look.skin);
            let dark = Skin::new(Tex::Plain, [0.02, 0.0, 0.0]).gloss(0.4);
            let out = (head - base).normalize_or(Vec3::NEG_Z);
            rig.add(
                Part::Head,
                head + out * 0.09 - v(0.0, 0.03, 0.0),
                head + out * 0.11 - v(0.0, 0.05, 0.0),
                0.035,
                0.03,
                dark,
            );
        }
        let shoulder = mid
            + v(
                (k * 2.9).sin() * 0.42,
                (k * 1.4).cos() * 0.3,
                (k * 2.9).cos() * 0.35,
            );
        let reach = if pose.stance == Stance::Attack {
            -0.55
        } else {
            wave * 0.2 - 0.2
        };
        let elbow = shoulder + v((k * 2.9).sin() * 0.32, 0.12, reach * 0.5);
        let hand = elbow + v((k * 2.9).sin() * 0.1, -0.36, reach);
        rig.add(Part::Arm(i % 2), shoulder, elbow, 0.09, 0.05, look.skin);
        rig.add(Part::Arm(i % 2), elbow, hand, 0.05, 0.03, look.skin);
    }
    for side in 0..2 {
        let x = if side == 0 { -0.3 } else { 0.3 };
        let step = if pose.stance == Stance::Walk || pose.stance == Stance::Run {
            (t + side as f32 * std::f32::consts::PI).sin() * 0.3
        } else {
            0.0
        };
        let knee = v(x * 1.4, 0.32, step * 0.5 - 0.1);
        rig.add(
            Part::Leg(side),
            v(x, 0.55 - sink * 0.6, 0.0),
            knee,
            0.17,
            0.11,
            look.legs,
        );
        rig.add(
            Part::Leg(side),
            knee,
            v(x * 1.5, 0.08, step),
            0.11,
            0.07,
            look.skin,
        );
    }
    grafts(
        rig,
        pose,
        [
            mid + v(0.2, 0.25, -0.44),
            mid + v(-0.3, -0.15, -0.36),
            mid + v(0.05, 0.1, 0.48),
        ],
    );
}

/// The thing in the flooded pump hall.
fn serpent(rig: &mut Rig, look: &Look, pose: &Pose) {
    let t = pose.phase;
    let rise = if pose.stance == Stance::Attack {
        1.0
    } else {
        0.45
    };
    let rise = rise * (1.0 - pose.fall);
    let mut last = v(0.0, 0.15 + rise * 1.5, -0.5);
    let head = last;
    for i in 1..9 {
        let k = i as f32;
        let wave = (t * 1.8 - k * 0.8).sin() * 0.25;
        let y = (0.15 + rise * 1.5 - k * 0.3).max(0.12 + (t * 2.0 - k).sin() * 0.08);
        let next = v(wave, y, -0.5 + k * 0.42);
        let r = 0.30 - k * 0.025;
        rig.add(Part::Torso, last, next, r, r - 0.025, look.skin);
        last = next;
    }
    if !pose.head_gone {
        for x in [-1.0, 1.0] {
            let gape = if pose.stance == Stance::Attack {
                0.3
            } else {
                0.1
            };
            rig.add(
                Part::Head,
                head,
                head + v(x * gape, 0.0, -0.6),
                0.22,
                0.05,
                look.skin,
            );
        }
        let eye = Skin::new(Tex::Plain, [0.9, 0.9, 0.5]).glow(0.7);
        for x in [-0.2, 0.2] {
            rig.add(
                Part::Head,
                head + v(x, 0.15, -0.1),
                head + v(x, 0.15, -0.14),
                0.04,
                0.03,
                eye,
            );
        }
    }
    grafts(
        rig,
        pose,
        [
            head + v(0.0, 0.0, -0.3),
            head + v(0.0, 0.26, 0.4),
            head + v(0.0, -0.1, 1.2),
        ],
    );
}

/// Adds the drawn form of some segments to a mesh.
pub fn draw(segments: &[Segment], out: &mut Mesh) {
    for s in segments {
        let axis = s.b - s.a;
        let len = axis.length();
        let dir = if len > 1e-5 { axis / len } else { Vec3::Y };
        // Rounded ends overlap the next piece, so joints do not gape.
        let rings = [
            (s.a - dir * s.ra * 0.7, s.ra * 0.35),
            (s.a - dir * s.ra * 0.2, s.ra * 0.95),
            (s.a.lerp(s.b, 0.45), (s.ra + s.rb) * 0.52),
            (s.b + dir * s.rb * 0.2, s.rb * 0.95),
            (s.b + dir * s.rb * 0.7, s.rb * 0.35),
        ]
        .map(|(p, r)| ring(p.x, p.y, p.z, r, r));
        let sides = if s.ra > 0.12 {
            12
        } else if s.ra > 0.045 {
            8
        } else {
            5
        };
        // Wet flesh, not lacquer: full gloss turns bodies into white plastic.
        out.loft(&rings, sides, s.skin.gloss(s.skin.gloss * 0.55));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standing_person_is_person_sized_and_a_fallen_one_is_flat() {
        let look = Look::human([0.5; 3], [0.3; 3]);
        let tall = |s: &[Segment]| s.iter().fold(0.0f32, |h, s| h.max(s.a.y).max(s.b.y));
        let mut pose = Pose::new(Vec3::ZERO, 0.0, Stance::Stand);
        assert!((1.6..2.0).contains(&tall(&skeleton(&look, &pose))));
        pose.stance = Stance::Lie;
        assert!(tall(&skeleton(&look, &pose)) < 0.7);
        pose.head_gone = true;
        assert!(skeleton(&look, &pose).iter().all(|s| s.part != Part::Head));
    }

    #[test]
    fn every_plan_stays_within_the_polygon_budget() {
        for plan in [
            Plan::Upright,
            Plan::Quad,
            Plan::Swarm,
            Plan::Flyer,
            Plan::Ceiling,
            Plan::Fused,
            Plan::Serpent,
        ] {
            let look = Look {
                plan,
                ..Look::human([0.5; 3], [0.3; 3])
            };
            let mut pose = Pose::new(Vec3::ZERO, 0.0, Stance::Walk);
            pose.grafts = [Some(true); 3];
            let mut mesh = Mesh::new();
            draw(&skeleton(&look, &pose), &mut mesh);
            assert!(
                (100..6000).contains(&mesh.triangles()),
                "{plan:?} {}",
                mesh.triangles()
            );
        }
    }
}
