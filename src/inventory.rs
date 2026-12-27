//! The case, the item box, stacking and combining.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Item {
    Pistol,
    Shotgun,
    Magnum,
    Flamer,
    PistolAmmo,
    Shells,
    MagnumAmmo,
    Fuel,
    Firebomb,
    Flash,
    Herb,
    DoubleHerb,
    Antiseptic,
    FirstAid,
    Powder,
    StrongPowder,
    Casings,
    Bottle,
    Parts,
    Pouch,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Pistol => "9MM PISTOL",
            Item::Shotgun => "PUMP SHOTGUN",
            Item::Magnum => "MAGNUM REVOLVER",
            Item::Flamer => "FLAME LAUNCHER",
            Item::PistolAmmo => "9MM ROUNDS",
            Item::Shells => "SHELLS",
            Item::MagnumAmmo => "MAGNUM ROUNDS",
            Item::Fuel => "FUEL",
            Item::Firebomb => "FIREBOMB",
            Item::Flash => "FLASH GRENADE",
            Item::Herb => "GREEN HERB",
            Item::DoubleHerb => "MIXED HERBS",
            Item::Antiseptic => "ANTISEPTIC",
            Item::FirstAid => "FIRST AID KIT",
            Item::Powder => "GUNPOWDER",
            Item::StrongPowder => "STRONG POWDER",
            Item::Casings => "EMPTY CASINGS",
            Item::Bottle => "GLASS BOTTLE",
            Item::Parts => "WEAPON PARTS",
            Item::Pouch => "HIP POUCH",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Item::Pistol => "Reliable. Aim for legs to drop them, head to stagger.",
            Item::Shotgun => "Close range. Takes limbs off.",
            Item::Magnum => "Punches through. Kills an exposed Graft outright.",
            Item::Flamer => "Burned flesh does not grow back.",
            Item::Herb => "Restores some health. Combine for more.",
            Item::DoubleHerb => "Restores most of your health.",
            Item::Antiseptic => "Combine with herbs.",
            Item::FirstAid => "Restores all health.",
            Item::Powder => "Combine with casings for 9mm, or with powder.",
            Item::StrongPowder => "Combine with casings for shells.",
            Item::Casings => "Combine with gunpowder.",
            Item::Bottle | Item::Fuel => "Fuel and a bottle make a firebomb.",
            Item::Firebomb => "Burns everything in the splash. [G] to throw.",
            Item::Flash => "Stuns. Grafts hate the light. [H] to throw.",
            Item::Parts => "Combine with a weapon to improve it.",
            Item::Pouch => "Two more places in the case.",
            Item::PistolAmmo => "For the pistol.",
            Item::Shells => "For the shotgun.",
            Item::MagnumAmmo => "For the revolver.",
        }
    }

    /// How many fit in one place.
    pub fn stack(self) -> u32 {
        match self {
            Item::PistolAmmo => 60,
            Item::Shells => 20,
            Item::MagnumAmmo => 12,
            Item::Fuel => 100,
            Item::Firebomb | Item::Flash => 3,
            _ => 1,
        }
    }

    pub fn weapon(self) -> bool {
        matches!(
            self,
            Item::Pistol | Item::Shotgun | Item::Magnum | Item::Flamer
        )
    }

    /// Health restored, if it heals.
    pub fn healing(self) -> Option<f32> {
        match self {
            Item::Herb => Some(30.0),
            Item::DoubleHerb => Some(65.0),
            Item::FirstAid => Some(100.0),
            _ => None,
        }
    }

    /// What two items make together, and how many.
    pub fn mix(self, other: Item) -> Option<(Item, u32)> {
        use Item::*;
        let pair = |a, b| (self == a && other == b) || (self == b && other == a);
        Some(if pair(Herb, Herb) || pair(Herb, Antiseptic) {
            (DoubleHerb, 1)
        } else if pair(DoubleHerb, Antiseptic) {
            (FirstAid, 1)
        } else if pair(Powder, Casings) {
            (PistolAmmo, 14)
        } else if pair(Powder, Powder) {
            (StrongPowder, 1)
        } else if pair(StrongPowder, Casings) {
            (Shells, 6)
        } else if pair(Fuel, Bottle) {
            (Firebomb, 1)
        } else {
            return None;
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub item: Item,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Inventory {
    pub slots: Vec<Option<Slot>>,
    pub stored: Vec<Slot>,
}

pub const START_SLOTS: usize = 8;

impl Inventory {
    pub fn new() -> Self {
        Inventory {
            slots: vec![None; START_SLOTS],
            stored: Vec::new(),
        }
    }

    pub fn count(&self, item: Item) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn has(&self, item: Item) -> bool {
        self.slots.iter().flatten().any(|s| s.item == item)
    }

    /// Adds what fits and returns how many are left over.
    pub fn add(&mut self, item: Item, mut count: u32) -> u32 {
        if item == Item::Pouch {
            self.slots.extend([None, None]);
            return 0;
        }
        for s in self.slots.iter_mut().flatten() {
            if s.item == item {
                let take = count.min(item.stack() - s.count);
                s.count += take;
                count -= take;
            }
        }
        for slot in &mut self.slots {
            if count == 0 {
                break;
            }
            if slot.is_none() {
                let take = count.min(item.stack());
                *slot = Some(Slot { item, count: take });
                count -= take;
            }
        }
        count
    }

    /// Uses up `count` of an item; false if there are not that many.
    pub fn take(&mut self, item: Item, mut count: u32) -> bool {
        if self.count(item) < count {
            return false;
        }
        for slot in &mut self.slots {
            if let Some(s) = slot {
                if s.item == item {
                    let used = count.min(s.count);
                    s.count -= used;
                    count -= used;
                    if s.count == 0 {
                        *slot = None;
                    }
                }
            }
        }
        true
    }

    /// Combines the items in two places; false if they do not go together.
    pub fn combine(&mut self, a: usize, b: usize) -> bool {
        if a == b {
            return false;
        }
        let (Some(x), Some(y)) = (
            self.slots.get(a).copied().flatten(),
            self.slots.get(b).copied().flatten(),
        ) else {
            return false;
        };
        let Some((item, count)) = x.item.mix(y.item) else {
            return false;
        };
        for (i, s) in [(a, x), (b, y)] {
            let left = s
                .count
                .saturating_sub(if s.item == Item::Fuel { 25 } else { 1 });
            self.slots[i] = (left > 0).then_some(Slot { count: left, ..s });
        }
        // The result goes where one of the parts was, if a place opened up.
        if self.slots[b].is_none() {
            self.slots[b] = Some(Slot { item, count });
        } else {
            let left = self.add(item, count);
            if left > 0 {
                self.store(item, left);
            }
        }
        true
    }

    /// Puts something straight into the item box.
    pub fn store(&mut self, item: Item, count: u32) {
        match self.stored.iter_mut().find(|s| s.item == item) {
            Some(s) => s.count += count,
            None => self.stored.push(Slot { item, count }),
        }
    }

    /// Moves a place from the case into the box.
    pub fn deposit(&mut self, i: usize) {
        if let Some(s) = self.slots.get_mut(i).and_then(Option::take) {
            self.store(s.item, s.count);
        }
    }

    /// Moves a stack from the box into the case, as much as fits.
    pub fn withdraw(&mut self, i: usize) {
        let Some(s) = self.stored.get(i).copied() else {
            return;
        };
        let left = self.add(s.item, s.count);
        if left == 0 {
            self.stored.remove(i);
        } else {
            self.stored[i].count = left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_fill_before_new_places() {
        let mut inv = Inventory::new();
        assert_eq!(inv.add(Item::PistolAmmo, 40), 0);
        assert_eq!(inv.add(Item::PistolAmmo, 40), 0);
        assert_eq!(inv.count(Item::PistolAmmo), 80);
        assert_eq!(inv.slots.iter().flatten().count(), 2);
        assert!(inv.take(Item::PistolAmmo, 70));
        assert!(!inv.take(Item::PistolAmmo, 11));
    }

    #[test]
    fn a_full_case_leaves_the_rest() {
        let mut inv = Inventory::new();
        for _ in 0..8 {
            assert_eq!(inv.add(Item::Herb, 1), 0);
        }
        assert_eq!(inv.add(Item::Herb, 1), 1);
        inv.add(Item::Pouch, 1);
        assert_eq!(inv.add(Item::Herb, 1), 0);
    }

    #[test]
    fn combining_and_the_box() {
        let mut inv = Inventory::new();
        inv.add(Item::Powder, 1);
        inv.add(Item::Casings, 1);
        assert!(inv.combine(0, 1));
        assert_eq!(inv.count(Item::PistolAmmo), 14);
        inv.deposit(1);
        assert_eq!(inv.count(Item::PistolAmmo), 0);
        inv.withdraw(0);
        assert_eq!(inv.count(Item::PistolAmmo), 14);
        assert!(!inv.combine(0, 0));
    }
}
