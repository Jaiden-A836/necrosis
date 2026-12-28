//! The parasite: what damage does to a host, how it gets back up and how it
//! grows. Every balance number for regeneration lives here.

use crate::body::Part;

/// Seconds a downed body lies before it rises.
pub const RISE_MIN: f32 = 20.0;
pub const RISE_MAX: f32 = 55.0;
/// Seconds of warning before it is back on its feet.
pub const RISE_WARNING: f32 = 3.0;
/// Highest stage a host can grow to: fresh, turned, bloomed.
pub const MAX_STAGE: u8 = 2;
/// Chance that a shot to the head kills the Graft outright.
pub const LUCKY_HEAD: f32 = 0.05;
/// How much each stage adds to health and speed.
const STAGE_HEALTH: f32 = 0.3;
const STAGE_SPEED: f32 = 0.22;
/// Health of one Graft that shows as a growth.
pub const GRAFT_HEALTH: f32 = 55.0;

/// Stopping power that has to build up before a host reels.
const STAGGER_AT: f32 = 60.0;

/// What a hit did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Hit,
    Stagger,
    /// It is on the floor, for now.
    Down,
    /// It will not get up again.
    Dead,
    Nothing,
}

#[derive(Clone, Debug)]
pub struct Wounds {
    pub health: f32,
    full: f32,
    /// Grafts that show and can be shot; none means one hidden inside.
    pub grafts: [Option<f32>; 3],
    pub stage: u8,
    head: f32,
    legs: [f32; 2],
    arms: [f32; 2],
    stagger: f32,
    /// Seconds left on the floor, while down.
    pub down: Option<f32>,
    pub dead: bool,
    /// Burned flesh never regrows.
    pub burnt: f32,
}

impl Wounds {
    pub fn new(health: f32, shown: usize) -> Self {
        Wounds {
            health,
            full: health,
            grafts: std::array::from_fn(|i| (i < shown).then_some(GRAFT_HEALTH)),
            stage: 0,
            head: 0.0,
            legs: [0.0; 2],
            arms: [0.0; 2],
            stagger: 0.0,
            down: None,
            dead: false,
            burnt: 0.0,
        }
    }

    pub fn speed(&self) -> f32 {
        1.0 + STAGE_SPEED * f32::from(self.stage)
    }

    pub fn head_gone(&self) -> bool {
        self.head >= self.full * 0.8
    }

    pub fn leg_gone(&self, side: usize) -> bool {
        self.legs[side] >= self.full * 0.55
    }

    pub fn crippled(&self) -> bool {
        self.leg_gone(0) || self.leg_gone(1)
    }

    pub fn arm_gone(&self, side: usize) -> bool {
        self.arms[side] >= self.full * 0.45
    }

    fn grafts_left(&self) -> usize {
        self.grafts.iter().flatten().filter(|&&h| h > 0.0).count()
    }

    fn shows_grafts(&self) -> bool {
        self.grafts[0].is_some()
    }

    /// `luck` is a roll in 0..1; `heavy` hits can kill an exposed Graft outright.
    pub fn hit(
        &mut self,
        part: Part,
        damage: f32,
        stopping: f32,
        heavy: bool,
        luck: f32,
    ) -> Outcome {
        if self.dead {
            return Outcome::Nothing;
        }
        if let Part::Graft(i) = part {
            if let Some(Some(health)) = self.grafts.get_mut(i) {
                if *health <= 0.0 {
                    return Outcome::Nothing;
                }
                *health -= if heavy { GRAFT_HEALTH } else { damage * 1.5 };
                if *health > 0.0 {
                    return self.wound(damage, stopping * 1.5);
                }
                if self.grafts_left() == 0 {
                    return self.die();
                }
                self.stagger = 0.0;
                return Outcome::Stagger;
            }
        }
        // Anything that lands on a downed body with its Graft hanging out ends it.
        if self.down.is_some()
            && !self.shows_grafts()
            && matches!(part, Part::Head | Part::Torso | Part::Graft(_))
        {
            return self.die();
        }
        let multiplier = match part {
            Part::Head => {
                self.head += damage;
                if luck < LUCKY_HEAD && !self.shows_grafts() {
                    return self.die();
                }
                2.0
            }
            Part::Arm(side) => {
                self.arms[side.min(1)] += damage;
                0.55
            }
            Part::Leg(side) => {
                self.legs[side.min(1)] += damage;
                0.65
            }
            Part::Torso | Part::Graft(_) => 1.0,
            Part::Extra => 0.3,
        };
        let stopping = stopping * if part == Part::Head { 2.0 } else { 1.0 };
        self.wound(damage * multiplier, stopping)
    }

    fn wound(&mut self, damage: f32, stopping: f32) -> Outcome {
        if self.down.is_some() {
            return Outcome::Hit;
        }
        self.health -= damage;
        self.stagger += stopping;
        if self.health <= 0.0 {
            self.health = 0.0;
            // The caller rolls the time; this is replaced at once.
            self.down = Some(RISE_MIN);
            self.stagger = 0.0;
            Outcome::Down
        } else if self.stagger >= STAGGER_AT {
            self.stagger = 0.0;
            Outcome::Stagger
        } else {
            Outcome::Hit
        }
    }

    pub fn die(&mut self) -> Outcome {
        self.dead = true;
        self.down = None;
        self.health = 0.0;
        for g in self.grafts.iter_mut().flatten() {
            *g = 0.0;
        }
        Outcome::Dead
    }

    /// Fire: enough of it on a fallen body finishes the Graft.
    pub fn burn(&mut self, amount: f32) -> Outcome {
        if self.dead {
            return Outcome::Nothing;
        }
        self.burnt += amount;
        if self.down.is_some() && self.burnt >= 12.0 {
            return self.die();
        }
        for g in self.grafts.iter_mut().flatten() {
            *g = (*g - amount * 0.5).max(0.0);
        }
        if self.shows_grafts() && self.grafts_left() == 0 {
            return self.die();
        }
        self.wound(amount, amount * 0.4)
    }

    /// Counts a downed body toward getting up; true on the frame it does.
    pub fn regrow(&mut self, dt: f32) -> bool {
        self.stagger = (self.stagger - dt * 20.0).max(0.0);
        let Some(left) = self.down.as_mut() else {
            return false;
        };
        *left -= dt;
        if *left > 0.0 {
            return false;
        }
        self.down = None;
        self.stage = (self.stage + 1).min(MAX_STAGE);
        self.full *= 1.0 + STAGE_HEALTH / f32::from(self.stage.max(1));
        self.health = self.full;
        self.head = 0.0;
        self.legs = [0.0; 2];
        self.arms = [0.0; 2];
        self.burnt = 0.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down_it(w: &mut Wounds) {
        for _ in 0..40 {
            if w.hit(Part::Torso, 20.0, 10.0, false, 1.0) == Outcome::Down {
                return;
            }
        }
        panic!("never fell");
    }

    #[test]
    fn head_shots_knock_down_but_do_not_kill() {
        let mut w = Wounds::new(100.0, 0);
        let mut seen = Vec::new();
        while w.down.is_none() {
            seen.push(w.hit(Part::Head, 24.0, 22.0, false, 0.5));
        }
        assert!(!w.dead && seen.contains(&Outcome::Down));
    }

    #[test]
    fn unfinished_bodies_rise_stronger_up_to_a_limit() {
        let mut w = Wounds::new(100.0, 0);
        for round in 1..=4 {
            down_it(&mut w);
            assert!(!w.regrow(RISE_MIN - 1.0));
            assert!(w.regrow(2.0));
            assert_eq!(w.stage, round.min(MAX_STAGE));
            assert!(w.health > 100.0);
        }
    }

    #[test]
    fn a_finished_body_never_rises() {
        let mut w = Wounds::new(100.0, 0);
        down_it(&mut w);
        assert_eq!(w.hit(Part::Torso, 1.0, 0.0, false, 1.0), Outcome::Dead);
        assert!(!w.regrow(1000.0));
        assert!(w.dead);
    }

    #[test]
    fn three_grafts_must_all_die() {
        let mut w = Wounds::new(60.0, 3);
        down_it(&mut w);
        for i in 0..2 {
            assert_ne!(w.hit(Part::Graft(i), 200.0, 0.0, false, 1.0), Outcome::Dead);
            assert!(!w.dead);
        }
        assert_eq!(w.hit(Part::Graft(2), 200.0, 0.0, false, 1.0), Outcome::Dead);
    }

    #[test]
    fn fire_finishes_a_fallen_body() {
        let mut w = Wounds::new(100.0, 0);
        down_it(&mut w);
        assert_eq!(w.burn(6.0), Outcome::Hit);
        assert_eq!(w.burn(6.0), Outcome::Dead);
    }
}
