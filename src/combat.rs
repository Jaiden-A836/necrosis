//! Weapons and the geometry of hitting things with them.

use crate::inventory::Item;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Knife,
    Pistol,
    Shotgun,
    Magnum,
    Flamer,
}

pub const WEAPONS: [Weapon; 5] = [
    Weapon::Knife,
    Weapon::Pistol,
    Weapon::Shotgun,
    Weapon::Magnum,
    Weapon::Flamer,
];

#[derive(Clone, Copy, Debug)]
pub struct Specs {
    pub damage: f32,
    pub pellets: u32,
    /// Cone half angle in radians.
    pub spread: f32,
    pub range: f32,
    /// Seconds between shots.
    pub cycle: f32,
    pub reload: f32,
    pub clip: u32,
    pub ammo: Option<Item>,
    /// How far it kicks the aim.
    pub kick: f32,
    /// Stagger added per hit.
    pub stopping: f32,
    pub noise: f32,
}

impl Weapon {
    pub fn item(self) -> Option<Item> {
        match self {
            Weapon::Knife => None,
            Weapon::Pistol => Some(Item::Pistol),
            Weapon::Shotgun => Some(Item::Shotgun),
            Weapon::Magnum => Some(Item::Magnum),
            Weapon::Flamer => Some(Item::Flamer),
        }
    }

    pub fn name(self) -> &'static str {
        self.item().map_or("KNIFE", Item::name)
    }

    /// Figures for a weapon improved `level` times.
    pub fn specs(self, level: u32) -> Specs {
        let up = 1.0 + 0.2 * level as f32;
        let base =
            |damage, pellets, spread, range, cycle, reload, clip, ammo, kick, stopping, noise| {
                Specs {
                    damage,
                    pellets,
                    spread,
                    range,
                    cycle,
                    reload,
                    clip,
                    ammo,
                    kick,
                    stopping,
                    noise,
                }
            };
        let mut s = match self {
            Weapon::Knife => base(20.0, 1, 0.0, 1.9, 0.55, 0.0, 0, None, 0.0, 22.0, 0.1),
            Weapon::Pistol => base(
                24.0,
                1,
                0.012,
                40.0,
                0.32,
                1.4,
                12,
                Some(Item::PistolAmmo),
                0.035,
                22.0,
                1.0,
            ),
            Weapon::Shotgun => base(
                16.0,
                8,
                0.07,
                16.0,
                0.95,
                2.4,
                6,
                Some(Item::Shells),
                0.11,
                14.0,
                1.0,
            ),
            Weapon::Magnum => base(
                110.0,
                1,
                0.006,
                50.0,
                0.8,
                2.6,
                6,
                Some(Item::MagnumAmmo),
                0.14,
                90.0,
                1.0,
            ),
            Weapon::Flamer => base(
                5.0,
                3,
                0.09,
                7.0,
                0.08,
                2.2,
                100,
                Some(Item::Fuel),
                0.003,
                3.0,
                0.6,
            ),
        };
        s.damage *= up;
        s.cycle /= 1.0 + 0.08 * level as f32;
        s.reload /= up;
        if s.clip > 0 && self != Weapon::Flamer {
            s.clip += level * if self == Weapon::Pistol { 3 } else { 1 };
        }
        s
    }
}

/// Where a ray first comes within a tapered capsule from `a` to `b`, as a
/// distance along the unit direction.
pub fn ray_capsule(from: Vec3, dir: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let axis = b - a;
    let len2 = axis.length_squared();
    // Sampled along the axis: limbs are short, so a few spheres cover them.
    let steps = ((len2.sqrt() / radius.max(0.02)).ceil() as u32).clamp(1, 12);
    (0..=steps)
        .filter_map(|i| {
            let c = a + axis * (i as f32 / steps as f32);
            let to = c - from;
            let along = to.dot(dir);
            let off2 = to.length_squared() - along * along;
            let r2 = radius * radius;
            (along > 0.0 && off2 <= r2).then(|| along - (r2 - off2).sqrt())
        })
        .min_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_finds_a_limb_and_misses_beside_it() {
        let (a, b) = (Vec3::new(0.0, 0.0, -5.0), Vec3::new(0.0, 1.0, -5.0));
        let hit = ray_capsule(Vec3::new(0.0, 0.5, 0.0), Vec3::NEG_Z, a, b, 0.1);
        assert!((hit.unwrap() - 4.9).abs() < 0.02);
        assert!(ray_capsule(Vec3::new(0.3, 0.5, 0.0), Vec3::NEG_Z, a, b, 0.1).is_none());
        assert!(ray_capsule(Vec3::new(0.0, 0.5, 0.0), Vec3::Z, a, b, 0.1).is_none());
    }

    #[test]
    fn upgrades_help() {
        let (a, b) = (Weapon::Pistol.specs(0), Weapon::Pistol.specs(2));
        assert!(b.damage > a.damage && b.clip > a.clip && b.reload < a.reload);
    }
}
