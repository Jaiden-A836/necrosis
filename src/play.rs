//! Plays the game from a script, without a window, taking pictures on the way.
//! Every step goes through the same input the window feeds the game.

use std::path::Path;

use necrosis::app::{App, Input};
use necrosis::body::Part;
use necrosis::gfx::{Canvas, Key};
use necrosis::gpu::Gpu;
use necrosis::inventory::Item;
use necrosis::level::{dist, heading, Point};
use necrosis::save::Store;

const DT: f32 = 1.0 / 60.0;

struct Player {
    app: App,
    gpu: Gpu,
    canvas: Canvas,
    held: Vec<Key>,
    buttons: (bool, bool),
}

/// The key a script names.
fn key(name: &str) -> Result<Key, String> {
    Ok(match name {
        "w" => Key::W,
        "a" => Key::A,
        "s" => Key::S,
        "d" => Key::D,
        "c" => Key::C,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "x" => Key::X,
        "h" => Key::H,
        "m" => Key::M,
        "q" => Key::Q,
        "r" => Key::R,
        "v" => Key::V,
        "1" => Key::Key1,
        "2" => Key::Key2,
        "3" => Key::Key3,
        "4" => Key::Key4,
        "5" => Key::Key5,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "space" => Key::Space,
        "enter" => Key::Enter,
        "esc" => Key::Escape,
        "tab" => Key::Tab,
        "shift" => Key::LeftShift,
        "ctrl" => Key::LeftCtrl,
        _ => return Err(format!("unknown key '{name}'")),
    })
}

impl Player {
    fn frame(&mut self, mut input: Input) {
        input.down.clone_from(&self.held);
        (input.held_left, input.held_right) = self.buttons;
        self.app.captured = self.app.wants_capture();
        self.app.update(DT, &input);
        // Screens are laid out while being drawn, as they are in the window.
        self.app.draw(&mut self.canvas);
    }

    fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.frame(Input::default());
        }
    }

    fn face(&mut self, at: Point, height: f32) {
        let p = &mut self.app.game.player;
        p.yaw = heading(p.pos, at);
        p.pitch = ((height - p.eye) / dist(p.pos, at).max(0.3)).atan();
    }

    /// Where the named thing is, taking the nearest when there are several.
    fn target(&self, what: &str) -> Option<Point> {
        let g = &self.app.game;
        let near = |all: &mut dyn Iterator<Item = Point>| {
            all.min_by(|&a, &b| dist(a, g.player.pos).total_cmp(&dist(b, g.player.pos)))
        };
        match what {
            "enemy" => near(&mut g.enemies.iter().filter(|e| e.alive()).map(|e| e.pos)),
            "item" => near(&mut g.items.iter().filter(|i| !i.taken).map(|i| i.at)),
            "exit" => Some(g.level.exit),
            _ => {
                if let Some(sign) = what.strip_prefix('@') {
                    let sign = sign.bytes().next()?;
                    near(
                        &mut g
                            .level
                            .markers
                            .iter()
                            .filter(|m| m.sign == sign)
                            .map(|m| m.at),
                    )
                } else {
                    let (x, z) = what.split_once(',')?;
                    Some((x.parse().ok()?, z.parse().ok()?))
                }
            }
        }
    }

    /// Runs toward a target along the floor, opening what is in the way.
    fn walk(&mut self, what: &str, frames: u32, stop: f32) -> Result<(), String> {
        let goal = self
            .target(what)
            .ok_or(format!("nothing called '{what}'"))?;
        for n in 0..frames {
            let pos = self.app.game.player.pos;
            if dist(pos, goal) < stop {
                break;
            }
            let path = self.app.game.level.find_path(pos, goal);
            let next = path
                .into_iter()
                .find(|&w| dist(w, pos) > 0.6)
                .unwrap_or(goal);
            self.app.game.player.yaw = heading(pos, next);
            let mut input = Input::default();
            if n % 20 == 10
                && self
                    .app
                    .game
                    .prompt()
                    .is_some_and(|p| p.starts_with("Open the door") || p.starts_with("Unlock"))
            {
                input.pressed.push(Key::E);
            }
            self.held.push(Key::W);
            self.frame(input);
            self.held.retain(|&k| k != Key::W);
        }
        Ok(())
    }

    /// Prints where the player is and what the game shows.
    fn state(&self) {
        let g = &self.app.game;
        println!(
            "screen={:?} chapter={} scene={} pos=({:.1},{:.1}) yaw={:.2} hp={:.0} weapon={:?} loaded={:?} alive={} prompt={:?} msg={:?}",
            self.app.screen,
            g.chapter,
            g.scene.is_some(),
            g.player.pos.0,
            g.player.pos.1,
            g.player.yaw,
            g.player.health,
            g.weapon,
            g.loaded,
            g.enemies.iter().filter(|e| e.alive()).count(),
            g.prompt(),
            g.message.as_ref().map(|m| &m.0),
        );
    }

    /// Shoots the nearest thing until it stays dead, unhurt and never dry.
    fn fight(&mut self, shots: u32) {
        let (mut fired, mut seconds) = (0, 0.0);
        while fired < shots {
            let g = &mut self.app.game;
            g.player.health = 100.0;
            g.loaded = [99; 5];
            let from = g.player.pos;
            let Some(e) = g
                .enemies
                .iter()
                .filter(|e| e.alive())
                .min_by(|a, b| dist(a.pos, from).total_cmp(&dist(b.pos, from)))
            else {
                break;
            };
            let body = e.body();
            let aim = body
                .iter()
                .find(|s| matches!(s.part, Part::Graft(_)))
                .or_else(|| body.iter().find(|s| s.part == Part::Torso))
                .or_else(|| body.first());
            let Some(aim) = aim.map(|s| s.a.lerp(s.b, 0.5)) else {
                break;
            };
            let (down, at) = (e.down(), e.pos);
            self.face((aim.x, aim.z), aim.y);
            if down && dist(at, from) < 1.1 {
                self.run_key(Key::E);
            } else if down || dist(at, from) > 4.0 {
                let _ = self.walk(&format!("{},{}", at.0, at.1), 20, 0.9);
            } else {
                self.frame(Input {
                    left: true,
                    ..Default::default()
                });
                fired += 1;
            }
            self.wait(45);
            seconds += 0.75;
            if seconds > 240.0 {
                break;
            }
        }
        let left: Vec<_> = self
            .app
            .game
            .enemies
            .iter()
            .filter(|e| e.alive())
            .map(|e| (e.kind, e.wounds.health.round(), e.wounds.down.is_some()))
            .collect();
        println!("  fight: {fired} shots, {seconds:.0}s, left {left:?}");
    }

    fn run_key(&mut self, k: Key) {
        self.frame(Input {
            pressed: vec![k],
            ..Default::default()
        });
    }

    /// Carries out one line of a script.
    fn run(&mut self, line: &str, out: &Path) -> Result<(), String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let arg = |i: usize| words.get(i).copied().ok_or(format!("'{line}' needs more"));
        let number = |i: usize, or: f32| words.get(i).and_then(|w| w.parse().ok()).unwrap_or(or);
        match arg(0)? {
            "stage" => self.app.stage(arg(1)?)?,
            "wait" => self.wait(number(1, 1.0) as u32),
            "press" => {
                let k = key(arg(1)?)?;
                self.held.push(k);
                self.frame(Input {
                    pressed: vec![k],
                    ..Default::default()
                });
                self.held.retain(|&h| h != k);
                self.wait(number(2, 1.0) as u32);
            }
            "hold" => self.held.push(key(arg(1)?)?),
            "release" => {
                let k = key(arg(1)?)?;
                self.held.retain(|&h| h != k);
            }
            "click" | "mdown" => {
                let left = arg(1)? == "left";
                if left {
                    self.buttons.0 = true;
                } else {
                    self.buttons.1 = true;
                }
                self.frame(Input {
                    left,
                    right: !left,
                    ..Default::default()
                });
                if arg(0)? == "click" {
                    if left {
                        self.buttons.0 = false;
                    } else {
                        self.buttons.1 = false;
                    }
                }
                self.wait(number(2, 1.0) as u32);
            }
            "mup" => {
                if arg(1)? == "left" {
                    self.buttons.0 = false;
                } else {
                    self.buttons.1 = false;
                }
            }
            "look" => self.frame(Input {
                look: (number(1, 0.0), number(2, 0.0)),
                ..Default::default()
            }),
            "face" => {
                let at = self.target(arg(1)?).ok_or("nothing to face")?;
                self.face(at, number(2, 1.3));
            }
            "walk" => {
                let what = arg(1)?.to_string();
                // A chapter need not have everything a script looks for.
                if let Err(e) = self.walk(&what, number(2, 600.0) as u32, number(3, 1.2)) {
                    println!("  {e}");
                }
            }
            "state" => self.state(),
            "bag" => {
                let g = &self.app.game;
                let bag: Vec<_> = g
                    .inventory
                    .slots
                    .iter()
                    .flatten()
                    .map(|s| (s.item, s.count))
                    .collect();
                println!(
                    "  bag {bag:?} hp={:.0} grabbed={}",
                    g.player.health,
                    g.grab.is_some()
                );
            }
            // Hands over every weapon, to look at each in use.
            "arm" => {
                let g = &mut self.app.game;
                for (item, n) in [
                    (Item::Shotgun, 1),
                    (Item::Magnum, 1),
                    (Item::Flamer, 1),
                    (Item::Firebomb, 3),
                    (Item::Flash, 3),
                ] {
                    g.inventory.add(item, n);
                }
                g.loaded = [99; 5];
            }
            "fight" => self.fight(number(1, 40.0) as u32),
            // Opens the way for path finding wherever the key is already held.
            "unlock" => {
                let g = &mut self.app.game;
                for d in &mut g.level.doors {
                    if d.lock.is_some_and(|k| g.keys[k]) {
                        d.lock = None;
                    }
                }
            }
            "exit" => {
                let g = &self.app.game;
                let path = g.level.find_path(g.player.pos, g.level.exit);
                println!(
                    "  exit {:?} {:.1}m away, {} steps, keys {:?}",
                    g.level.exit,
                    dist(g.player.pos, g.level.exit),
                    path.len(),
                    g.keys
                );
            }
            "clear" => self.app.game.enemies.clear(),
            "foes" => {
                let g = &self.app.game;
                let mut near: Vec<_> = g.enemies.iter().collect();
                near.sort_by(|a, b| {
                    dist(a.pos, g.player.pos).total_cmp(&dist(b.pos, g.player.pos))
                });
                for e in near.iter().take(number(1, 3.0) as usize) {
                    println!(
                        "  {:?} {:?} {:?} hp={:.0} down={:?} dead={} at {:.1}m",
                        e.kind,
                        e.mode,
                        e.rest,
                        e.wounds.health,
                        e.wounds.down,
                        e.wounds.dead,
                        dist(e.pos, g.player.pos)
                    );
                }
            }
            // Looking about and leaving a scene, for pictures a player could not take.
            "yaw" => self.app.game.player.yaw = number(1, 0.0),
            "free" => self.app.game.scene = None,
            "shot" => {
                let path = out.join(format!("{}.png", arg(1)?));
                self.app.draw(&mut self.canvas);
                self.gpu
                    .capture(self.app.world().as_ref(), &self.canvas)?
                    .save_png(&path.to_string_lossy())
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            }
            other => return Err(format!("unknown step '{other}'")),
        }
        Ok(())
    }
}

/// Plays `script`, one step a line, writing pictures beside it.
pub fn play(script: &str, size: (usize, usize)) -> Result<(), String> {
    let text = std::fs::read_to_string(script).map_err(|e| format!("cannot read {script}: {e}"))?;
    let out = Path::new(script).parent().unwrap_or(Path::new("."));
    let mut player = Player {
        app: App::new(Store::memory(), 7),
        gpu: Gpu::headless()?,
        canvas: Canvas::new(size.0, size.1),
        held: Vec::new(),
        buttons: (false, false),
    };
    player.app.view = player.canvas.size();
    player.wait(1);
    for line in text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        player.run(line, out)?;
    }
    Ok(())
}
