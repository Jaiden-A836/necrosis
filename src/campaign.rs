//! The six chapters: floorplans, what is in them and how they look.
//!
//! In a map, markers are matched in reading order with the chapter's lists: `e`
//! with `foes`, `i` with `items`, `n` with `files`, `t` with `events`. Keys `a`,
//! `c` and `j` open the doors `A`, `B` and `C`.

mod admissions;
mod basement;
mod labs;
mod morgue;
mod root;
mod surgery;

use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

/// A readable page.
#[derive(Clone, Copy, Debug)]
pub struct File {
    pub title: &'static str,
    pub text: &'static str,
}

/// Something that happens when the player reaches a spot.
#[derive(Clone, Copy, Debug)]
pub enum Trigger {
    Scene(SceneId),
    /// Rick says something to himself.
    Think(&'static str),
}

/// What a place is built from and how its light falls.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub wall: Tex,
    pub wall_tint: [f32; 3],
    /// Lower part of the walls.
    pub dado: Tex,
    pub dado_tint: [f32; 3],
    pub floor: Tex,
    pub floor_tint: [f32; 3],
    pub ceiling_tint: [f32; 3],
    pub lamp: [f32; 3],
    pub fog: [f32; 3],
    pub thickness: f32,
    pub ambient: [f32; 3],
    pub grade: [f32; 3],
    pub surface: Surface,
    /// How bloody the walls and floors are, 0 to 1.
    pub gore: f32,
}

/// A combination safe; its code is written in one of the chapter's files.
#[derive(Clone, Copy, Debug)]
pub struct Safe {
    pub code: [u8; 3],
    pub loot: &'static [(Item, u32)],
}

#[derive(Debug)]
pub struct Chapter {
    pub safe: Option<Safe>,
    pub name: &'static str,
    pub place: &'static str,
    pub grid: &'static [&'static str],
    /// Shown on the card before the chapter.
    pub briefing: [&'static str; 3],
    pub goal: &'static str,
    pub foes: &'static [(Kind, Rest)],
    pub items: &'static [(Item, u32)],
    pub files: &'static [File],
    pub events: &'static [Trigger],
    /// Names of the keys for doors `A`, `B` and `C`.
    pub keys: [&'static str; 3],
    /// Its death opens the way out.
    pub boss: Option<Kind>,
    /// Played on arrival.
    pub opening: Option<SceneId>,
    /// Played at the way out, before the chapter ends.
    pub closing: Option<SceneId>,
    pub theme: Theme,
}

pub const CHAPTERS: [&Chapter; 6] = [
    &admissions::CHAPTER,
    &surgery::CHAPTER,
    &basement::CHAPTER,
    &morgue::CHAPTER,
    &labs::CHAPTER,
    &root::CHAPTER,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;

    fn marks(level: &Level, sign: u8) -> Vec<(i32, i32)> {
        level
            .markers
            .iter()
            .filter(|m| m.sign == sign)
            .map(|m| m.cell)
            .collect()
    }

    #[test]
    fn every_marker_has_an_entry_and_rows_are_even() {
        for c in CHAPTERS {
            let level = Level::new(c.grid);
            assert!(
                c.grid.iter().all(|r| r.len() == c.grid[0].len()),
                "{}",
                c.name
            );
            for (sign, len) in [
                (b'e', c.foes.len()),
                (b'i', c.items.len()),
                (b'n', c.files.len()),
                (b't', c.events.len()),
            ] {
                assert_eq!(
                    marks(&level, sign).len(),
                    len,
                    "{} {}",
                    c.name,
                    sign as char
                );
            }
            if let Some(boss) = c.boss {
                assert_eq!(c.foes.iter().filter(|f| f.0 == boss).count(), 1);
            }
        }
    }

    #[test]
    fn each_key_is_reachable_and_so_is_everything_else() {
        for c in CHAPTERS {
            let level = Level::new(c.grid);
            let mut keys = [false; 3];
            loop {
                let cells = level.reachable(level.start, &keys);
                let mut found = false;
                for (k, sign) in (*b"acj").into_iter().enumerate() {
                    if !keys[k] && marks(&level, sign).iter().any(|m| cells.contains(m)) {
                        keys[k] = true;
                        found = true;
                    }
                }
                if !found {
                    break;
                }
            }
            for door in &level.doors {
                if let Some(k) = door.lock {
                    assert!(keys[k], "{}: key {k} cannot be reached", c.name);
                }
            }
            let cells = level.reachable(level.start, &keys);
            assert!(cells.contains(&level.cell(level.exit)), "{}: exit", c.name);
            for m in &level.markers {
                if matches!(m.sign, b'e' | b'i' | b'n' | b't') {
                    assert!(cells.contains(&m.cell), "{}: {:?}", c.name, m);
                }
            }
        }
    }

    #[test]
    fn ammunition_covers_most_of_each_chapter() {
        for c in CHAPTERS {
            let need: f32 = c.foes.iter().map(|f| f.0.spec().health).sum();
            let found: f32 = c
                .items
                .iter()
                .map(|&(item, n)| {
                    n as f32
                        * match item {
                            Item::PistolAmmo => 24.0,
                            Item::Shells => 90.0,
                            Item::MagnumAmmo => 110.0,
                            Item::Fuel => 6.0,
                            Item::Firebomb => 120.0,
                            Item::Powder => 14.0 * 24.0,
                            _ => 0.0,
                        }
                })
                .sum();
            assert!(found >= need * 0.7, "{}: {found} for {need}", c.name);
            assert!(
                found <= need * 2.5,
                "{}: too much, {found} for {need}",
                c.name
            );
        }
    }

    #[test]
    fn every_chapter_has_a_safe_room() {
        for c in CHAPTERS {
            let level = Level::new(c.grid);
            let save = marks(&level, b'$');
            assert_eq!(save.len(), 1, "{}", c.name);
            assert!(level.is_safe(level.center(save[0])));
            assert!(!level.is_safe(level.start), "{}", c.name);
            for m in level.markers.iter().filter(|m| m.sign == b'e') {
                assert!(!level.is_safe(m.at), "{}", c.name);
            }
        }
    }
}
