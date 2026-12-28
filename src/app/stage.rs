//! Sets up any screen directly, for headless captures and tests.

use super::{App, Screen};
use crate::campaign::CHAPTERS;
use crate::enemy::{Enemy, Kind, Rest};
use crate::game::{self, Commands, Game};
use crate::inventory::Item;
use crate::level::ahead;
use crate::story::{Ending, SceneId};
use std::f32::consts::{FRAC_PI_2, PI};

impl App {
    fn chapter_stage(&mut self, index: usize) -> Game {
        let mut carry = game::fresh(false);
        carry.chapter = index.min(CHAPTERS.len() - 1);
        let mut g = Game::enter(&carry);
        g.scene = None;
        g
    }

    /// A clear spot with a long view, for showing things off.
    fn showroom(&mut self) -> Game {
        let mut g = self.chapter_stage(0);
        g.enemies.clear();
        g.items.clear();
        g.papers.clear();
        g.triggers.clear();
        g.player.pos = g.level.center((3, 8));
        g.player.yaw = FRAC_PI_2;
        g
    }

    /// Names: menu, difficulty, prologue, card N, chapter N, kind N, down N,
    /// sit N, fight, gore, case, box, file, settings, pause, death, ending N,
    /// scene N, safe N.
    pub fn stage(&mut self, name: &str) -> Result<(), String> {
        let (what, number) = match name.split_once([':', ' ']) {
            Some((a, b)) => (
                a,
                b.parse::<usize>()
                    .map_err(|e| format!("bad scene number: {e}"))?,
            ),
            None => (name, 0),
        };
        match what {
            "menu" => {}
            "difficulty" => self.show(Screen::Difficulty),
            "prologue" => {
                self.start(Game::prologue(false));
                self.show(Screen::Playing);
            }
            "card" | "chapter" => {
                let g = self.chapter_stage(number.saturating_sub(1));
                self.start(g);
                self.show(if what == "card" {
                    Screen::Card
                } else {
                    Screen::Playing
                });
                self.goal_time = 0.0;
            }
            "kind" | "down" | "sit" => {
                let kind = *Kind::ALL.get(number).ok_or("no such kind")?;
                let mut g = self.showroom();
                let rest = if what == "sit" {
                    Rest::Sit
                } else {
                    Rest::Stand
                };
                let far = if kind.spec().radius > 0.7 { 4.2 } else { 3.0 };
                let mut e = Enemy::new(kind, ahead(g.player.pos, g.player.yaw, far), rest, 1);
                e.yaw = g.player.yaw + PI;
                if what == "down" {
                    let mut rng = fastrand::Rng::with_seed(3);
                    for _ in 0..200 {
                        if e.down() || !e.alive() {
                            break;
                        }
                        e.hit(
                            crate::body::Part::Torso,
                            30.0,
                            0.0,
                            false,
                            g.player.pos,
                            &mut rng,
                        );
                    }
                    e.timer = 2.0;
                    g.player.pitch = -0.35;
                }
                if matches!(kind, Kind::Rats | Kind::Crows | Kind::Eel) {
                    g.player.pitch = -0.4;
                }
                g.enemies.push(e);
                self.start(g);
                self.show(Screen::Playing);
                self.goal_time = 0.0;
            }
            "feet" => {
                let mut g = self.showroom();
                g.player.pitch = -1.25;
                if number > 0 {
                    g.kick = crate::game::KICK_SECS * 0.5;
                    g.player.pitch = -0.4;
                }
                self.start(g);
                self.show(Screen::Playing);
                self.goal_time = 0.0;
            }
            "fight" | "gore" => {
                let mut g = self.showroom();
                for (i, kind) in [
                    Kind::Patient,
                    Kind::Staff,
                    Kind::Runner,
                    Kind::Nurse,
                    Kind::Hound,
                ]
                .into_iter()
                .enumerate()
                {
                    let to = ahead(g.player.pos, g.player.yaw, 3.0 + i as f32 * 0.7);
                    let at = ahead(to, g.player.yaw + FRAC_PI_2, (i as f32 - 2.0) * 0.7);
                    let mut e = Enemy::new(kind, at, Rest::Stand, i as u32);
                    e.yaw = g.player.yaw + PI;
                    e.wake();
                    g.enemies.push(e);
                }
                g.weapon = crate::combat::Weapon::Shotgun;
                g.inventory.add(Item::Shotgun, 1);
                g.loaded[2] = 6;
                if what == "gore" {
                    let aim = Commands {
                        aim: true,
                        ..Default::default()
                    };
                    for _ in 0..5 {
                        g.cooldown = 0.0;
                        g.loaded[2] = 6;
                        g.step(1.0 / 60.0, Commands { fire: true, ..aim });
                        for _ in 0..12 {
                            g.step(1.0 / 60.0, aim);
                        }
                    }
                    g.player.health = 100.0;
                    g.player.pitch = -0.3;
                }
                g.out.clear();
                self.start(g);
                self.show(Screen::Playing);
                self.goal_time = 0.0;
            }
            "case" | "box" => {
                let mut g = self.chapter_stage(1);
                for (item, n) in [
                    (Item::Shotgun, 1),
                    (Item::Shells, 8),
                    (Item::FirstAid, 1),
                    (Item::Parts, 1),
                    (Item::Firebomb, 2),
                ] {
                    g.inventory.add(item, n);
                }
                if what == "box" {
                    g.inventory.deposit(4);
                    g.inventory.deposit(2);
                }
                self.start(g);
                self.show(if what == "case" {
                    Screen::Case
                } else {
                    Screen::Box
                });
                self.cursor = 1;
            }
            "safe" => {
                let mut g = self.chapter_stage(number.saturating_sub(1));
                let save = g
                    .level
                    .markers
                    .iter()
                    .find(|m| m.sign == b'$')
                    .map(|m| m.at)
                    .ok_or("no safe room")?;
                let spot = [(0.0, 3.0), (3.0, 0.0), (0.0, -3.0), (-3.0, 0.0)]
                    .into_iter()
                    .map(|(x, z)| (save.0 + x, save.1 + z))
                    .find(|&p| g.level.open(g.level.cell(p)))
                    .ok_or("no room to stand")?;
                g.player.pos = spot;
                g.player.yaw = crate::level::heading(spot, save);
                g.player.pitch = -0.2;
                self.start(g);
                self.show(Screen::Playing);
                self.goal_time = 0.0;
            }
            "file" => {
                let g = self.chapter_stage(0);
                self.start(g);
                self.show(Screen::File);
            }
            "settings" => {
                self.settings_return = Screen::Menu;
                self.show(Screen::Settings);
            }
            "pause" => {
                let g = self.chapter_stage(0);
                self.start(g);
                self.show(Screen::Paused);
            }
            "death" => {
                let mut g = self.showroom();
                let at = ahead(g.player.pos, g.player.yaw, 1.6);
                let mut e = Enemy::new(Kind::Patient, at, Rest::Stand, 2);
                e.wake();
                g.enemies.push(e);
                g.player.health = 0.01;
                for _ in 0..600 {
                    g.step(1.0 / 60.0, Commands::default());
                    if g.dying.is_some() {
                        break;
                    }
                }
                g.out.clear();
                self.start(g);
                self.show(Screen::Death);
            }
            "window" | "strongbox" => {
                let mut g = self.chapter_stage(0);
                g.enemies.clear();
                let (at, out) = if what == "window" {
                    let w = g.windows.first().ok_or("no window")?;
                    (w.at, w.out)
                } else {
                    let s = g.strongbox.ok_or("no safe")?;
                    (s.at, s.out)
                };
                g.player.pos = (at.0 - out.0 * 0.9, at.1 - out.1 * 0.9);
                g.player.yaw = out.0.atan2(-out.1);
                g.player.pitch = if what == "window" { 0.0 } else { -0.4 };
                self.start(g);
                self.show(Screen::Playing);
                self.goal_time = 0.0;
            }
            "ending" => {
                self.ending =
                    [Ending::Cure, Ending::Spread, Ending::Burn, Ending::Turn][number % 4];
                self.show(Screen::Ending);
                self.elapsed = 10.0;
            }
            "scene" => {
                let id = *SceneId::ALL.get(number).ok_or("no such scene")?;
                let chapter = [0, 0, 0, 0, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5, 5][number];
                let mut g = if id == SceneId::Prologue {
                    Game::prologue(false)
                } else {
                    let mut g = self.chapter_stage(chapter);
                    g.enemies.clear();
                    g.play(id);
                    g
                };
                g.flags.stayed_with_mika = true;
                g.flags.okoro_alive = true;
                self.start(g);
                self.show(Screen::Playing);
            }
            other => return Err(format!("unknown scene '{other}'")),
        }
        Ok(())
    }
}
