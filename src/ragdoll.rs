//! Falling bodies: every joint is a point under gravity, held to its
//! neighbours, stopped by the floor and the walls.

use crate::body::{Part, Segment};
use crate::level::{Level, Point};
use crate::mesh::Skin;
use glam::Vec3;

const STEP: f32 = 1.0 / 60.0;
const GRAVITY: f32 = -9.8;
/// Points nearer than this are one joint.
const WELD: f32 = 0.025;
/// Seconds after which it has settled and stops being worked out.
const SETTLED: f32 = 4.0;

#[derive(Clone, Debug)]
struct Link {
    a: usize,
    b: usize,
    long: f32,
}

#[derive(Clone, Debug)]
struct Bone {
    part: Part,
    a: usize,
    b: usize,
    ra: f32,
    rb: f32,
    skin: Skin,
}

/// A limp body that falls, settles and can be shoved about.
#[derive(Clone, Debug)]
pub struct Ragdoll {
    at: Vec<Vec3>,
    last: Vec<Vec3>,
    /// How far each point keeps off the floor.
    thick: Vec<f32>,
    links: Vec<Link>,
    bones: Vec<Bone>,
    age: f32,
}

/// Which parts hang together stiffly; joints between groups are loose.
fn group(part: Part) -> u8 {
    match part {
        Part::Head => 0,
        Part::Torso | Part::Extra | Part::Graft(_) => 1,
        Part::Arm(i) => 2 + i as u8,
        Part::Leg(i) => 4 + i as u8,
    }
}

impl Ragdoll {
    /// Takes over a body as it stands, struck along `blow` in metres a second.
    pub fn new(body: &[Segment], blow: Vec3) -> Self {
        let mut at: Vec<Vec3> = Vec::new();
        let mut thick: Vec<f32> = Vec::new();
        let mut groups: Vec<u8> = Vec::new();
        let mut join = |p: Vec3, r: f32, g: u8| {
            let found = at.iter().position(|q| q.distance(p) < WELD);
            found.unwrap_or_else(|| {
                at.push(p);
                thick.push(r.clamp(0.02, 0.16));
                groups.push(g);
                at.len() - 1
            })
        };
        let bones: Vec<Bone> = body
            .iter()
            .map(|s| Bone {
                part: s.part,
                a: join(s.a, s.ra, group(s.part)),
                b: join(s.b, s.rb, group(s.part)),
                ra: s.ra,
                rb: s.rb,
                skin: s.skin,
            })
            .collect();
        // Each piece of the body keeps its own length, however long.
        let mut links: Vec<Link> = bones
            .iter()
            .filter(|b| b.a != b.b)
            .map(|b| Link {
                a: b.a,
                b: b.b,
                long: at[b.a].distance(at[b.b]),
            })
            .collect();
        for a in 0..at.len() {
            let mut near: Vec<(f32, usize)> = (0..at.len())
                .filter(|&b| b != a)
                .map(|b| (at[a].distance(at[b]), b))
                .collect();
            near.sort_by(|x, y| x.0.total_cmp(&y.0));
            for (k, &(long, b)) in near.iter().enumerate() {
                let reach = match (groups[a], groups[b]) {
                    (x, y) if x != y => 0.17,
                    (1, _) => 0.45,
                    _ => 0.31,
                };
                // Three at least, so nothing is left to drift off.
                if k < 3 || long < reach {
                    links.push(Link { a, b, long });
                }
            }
        }
        // The higher a point, the harder the blow throws it.
        let last = at
            .iter()
            .map(|&p| p - blow * STEP * (p.y / 1.5).clamp(0.1, 1.2))
            .collect();
        Ragdoll {
            at,
            last,
            thick,
            links,
            bones,
            age: 0.0,
        }
    }

    /// One frame of falling. Anything walking at `feet` shoves what it touches.
    pub fn step(&mut self, dt: f32, level: &Level, feet: Option<Point>) {
        let disturbed = feet.is_some_and(|f| {
            self.at
                .iter()
                .any(|p| p.y < 0.45 && (p.x - f.0).hypot(p.z - f.1) < 0.35)
        });
        if disturbed {
            self.age = self.age.min(SETTLED - 1.0);
        }
        if self.age > SETTLED {
            return;
        }
        self.age += dt;
        let fall = Vec3::Y * GRAVITY * STEP * STEP;
        for i in 0..self.at.len() {
            let p = self.at[i];
            let mut speed = (p - self.last[i]) * 0.99;
            if let Some(f) = feet.filter(|_| disturbed) {
                let off = Vec3::new(p.x - f.0, 0.0, p.z - f.1);
                if p.y < 0.45 && off.length() < 0.35 {
                    speed += off.normalize_or_zero() * 0.012;
                }
            }
            self.last[i] = p;
            self.at[i] = p + speed + fall;
        }
        for _ in 0..8 {
            for l in &self.links {
                let d = self.at[l.b] - self.at[l.a];
                let long = d.length();
                if long > 1e-5 {
                    let push = d * ((long - l.long) / long * 0.35);
                    self.at[l.a] += push;
                    self.at[l.b] -= push;
                }
            }
            for (p, &r) in self.at.iter_mut().zip(&self.thick) {
                p.y = p.y.max(r * 0.8);
            }
        }
        for i in 0..self.at.len() {
            let p = self.at[i];
            let solid = level.collide((p.x, p.z), self.thick[i]);
            self.at[i].x = solid.0;
            self.at[i].z = solid.1;
            // Friction, so nothing skates.
            if p.y <= self.thick[i] * 0.8 + 0.005 {
                let grip = self.at[i];
                self.last[i].x += (grip.x - self.last[i].x) * 0.45;
                self.last[i].z += (grip.z - self.last[i].z) * 0.45;
            }
        }
    }

    /// The body as it lies now, for drawing and for bullets.
    pub fn segments(&self) -> Vec<Segment> {
        self.bones
            .iter()
            .map(|b| Segment {
                part: b.part,
                a: self.at[b.a],
                b: self.at[b.b],
                ra: b.ra,
                rb: b.rb,
                skin: b.skin,
            })
            .collect()
    }

    /// Where the middle of it lies.
    pub fn centre(&self) -> Point {
        let torso = self.bones.iter().filter(|b| b.part == Part::Torso);
        let (mut sum, mut n) = (Vec3::ZERO, 0.0f32);
        for b in torso {
            sum += self.at[b.a] + self.at[b.b];
            n += 2.0;
        }
        let c = sum / n.max(1.0);
        (c.x, c.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{skeleton, Look, Pose, Stance};

    /// A knocked-down body lands flat without its pieces stretching apart.
    #[test]
    fn a_struck_body_ends_up_on_the_floor_and_in_one_piece() {
        let level = Level::new(&["#####", "#P..#", "#...#", "#####"]);
        let at = Vec3::new(level.start.0, 0.0, level.start.1);
        let look = Look::human([0.5; 3], [0.3; 3]);
        let body = skeleton(&look, &Pose::new(at, 0.0, Stance::Stand));
        let mut r = Ragdoll::new(&body, Vec3::new(2.0, 0.0, 0.0));
        for _ in 0..300 {
            r.step(STEP, &level, None);
        }
        let top = r.segments().iter().fold(0.0f32, |h, s| h.max(s.a.y));
        assert!(top < 0.8, "{top}");
        for (before, after) in body.iter().zip(r.segments()) {
            let (was, is) = (before.a.distance(before.b), after.a.distance(after.b));
            assert!((was - is).abs() < 0.12, "{was} {is}");
        }
    }
}
