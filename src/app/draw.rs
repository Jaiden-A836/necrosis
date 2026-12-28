//! Everything drawn flat over the 3D picture.

use super::{Action, App, Screen, CARD_SECS, DEATH_SECS};
use crate::combat::Weapon;
use crate::game::STRUGGLE;
use crate::gfx::{rgb, Canvas, CLEAR};
use crate::gpu::{Air, Camera, Lamp, World};
use crate::inventory::Item;
use crate::mesh::Mesh;
use crate::save::RETRO_OPTIONS;
use crate::scene;
use crate::story::Who;
use crate::ui::{self, Rect, HERO, LABEL, SMALL, TITLE};
use glam::{Mat4, Vec3};
use std::sync::Arc;

const PAPER: u32 = rgb(214, 204, 176);
const INK: u32 = rgb(34, 28, 22);
const BONE: u32 = rgb(222, 216, 200);
const DIM: u32 = rgb(140, 134, 122);
const BLOOD: u32 = rgb(170, 24, 20);
const GREEN: u32 = rgb(120, 200, 96);
const AMBER: u32 = rgb(224, 164, 54);

/// Breaks text into lines of at most `width` characters.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            if !line.is_empty() && line.len() + word.len() + 1 > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

/// Darkens or reddens the edges of the picture.
/// Blood flung onto the glass, gathered toward the sides.
fn spatter(c: &mut Canvas, strength: f32) {
    let (w, h) = (c.w as i32, c.h as i32);
    let mut rng = fastrand::Rng::with_seed(0x626c6f6f64);
    let dot = |c: &mut Canvas, x: i32, y: i32, r: i32, a: f32| {
        for dy in -r..=r {
            let half = ((r * r - dy * dy) as f32).sqrt() as i32;
            for dx in -half..=half {
                c.blend(x + dx, y + dy, BLOOD, a);
            }
        }
    };
    for i in 0..11 {
        let x = rng.i32(0..w / 5);
        let x = if i % 2 == 0 { x } else { w - 1 - x };
        let y = rng.i32(0..h);
        let r = rng.i32(2..h / 60 + 3);
        // A ragged blot: a few overlapping drops, then flecks flung off it.
        for _ in 0..5 {
            let (dx, dy) = (rng.i32(-r..=r), rng.i32(-r..=r));
            dot(c, x + dx, y + dy, rng.i32(1..=r), strength * 0.3);
        }
        for _ in 0..14 {
            let (dx, dy) = (rng.i32(-r * 5..=r * 5), rng.i32(-r * 5..=r * 5));
            dot(c, x + dx, y + dy, rng.i32(0..=2), strength * 0.55);
        }
    }
}

fn edges(c: &mut Canvas, color: u32, strength: f32) {
    let (w, h) = c.size();
    let depth = h / 5;
    // Each side runs the whole way, so the corners deepen with no seam.
    for i in 0..depth {
        let a = strength * (1.0 - i as f32 / depth as f32).powi(2);
        c.rect_alpha(0, i, w, 1, color, a);
        c.rect_alpha(0, h - i - 1, w, 1, color, a);
        c.rect_alpha(i, 0, 1, h, color, a);
        c.rect_alpha(w - i - 1, 0, 1, h, color, a);
    }
}

impl App {
    /// The 3D picture behind the present screen, if there is one.
    pub fn world(&self) -> Option<World> {
        let s = &self.store.data.settings;
        let retro = RETRO_OPTIONS[s.retro].0;
        let screen = if self.screen == Screen::Settings {
            self.settings_return
        } else {
            self.screen
        };
        match screen {
            Screen::Card | Screen::Ending => None,
            Screen::Case | Screen::Box => Some(self.case_world(retro, s.brightness)),
            _ => Some(self.game.world(s.fov, retro, s.brightness)),
        }
    }

    /// The items of the case as models turning in front of a dark ground.
    fn case_world(&self, retro: f32, brightness: f32) -> World {
        let (w, h) = self.view;
        let fov = 40.0f32;
        let distance = 4.0;
        let scale = 2.0 * distance * (fov.to_radians() / 2.0).tan() / h as f32;
        let mut moving = Mesh::new();
        for (i, (rect, slot)) in self
            .slot_rects()
            .iter()
            .zip(&self.game.inventory.slots)
            .enumerate()
        {
            let Some(slot) = slot else { continue };
            let centre = Vec3::new(
                (rect.x + rect.w / 2 - w / 2) as f32 * scale,
                (h / 2 - rect.y - rect.h / 2) as f32 * scale,
                -distance,
            );
            let chosen = i == self.cursor && !self.stored_side;
            let spin = if chosen { self.time * 1.6 } else { 1.1 };
            let long = slot.item.weapon();
            let handgun = matches!(slot.item, Item::Pistol | Item::Magnum);
            let size = rect.w as f32
                * scale
                * if handgun {
                    2.6
                } else if long {
                    1.25
                } else {
                    2.3
                };
            let middle = if long {
                Vec3::new(0.0, -0.03, 0.12)
            } else {
                Vec3::new(0.0, -0.11, 0.0)
            };
            let place = Mat4::from_translation(centre)
                * Mat4::from_rotation_x(0.35)
                * Mat4::from_rotation_y(spin)
                * Mat4::from_scale(Vec3::splat(size))
                * Mat4::from_translation(middle);
            scene::item(slot.item, &mut moving, place);
        }
        let all = (Vec3::splat(-100.0), Vec3::splat(100.0));
        let lamp = |eye, color| Lamp {
            eye,
            color,
            reach: 9.0,
            low: all.0,
            high: all.1,
        };
        World {
            camera: Camera {
                eye: Vec3::ZERO,
                target: Vec3::NEG_Z,
                fov,
            },
            fixed: Arc::new(Mesh::new()),
            moving,
            stains: Mesh::new(),
            beams: [None, None],
            lamps: vec![
                lamp(Vec3::new(-2.0, 2.0, -1.0), Vec3::new(3.0, 2.8, 2.4)),
                lamp(Vec3::new(2.5, -0.5, -2.0), Vec3::new(0.8, 1.0, 1.5)),
            ],
            air: Air {
                fog: Vec3::new(0.004, 0.004, 0.005),
                thickness: 0.0,
                above: Vec3::splat(0.25),
                below: Vec3::splat(0.12),
                grade: Vec3::ONE,
                saturation: 1.0,
                dust: 0.0,
            },
            time: self.time,
            retro,
            brightness,
        }
    }

    pub fn draw(&mut self, c: &mut Canvas) {
        self.view = c.size();
        c.clear(CLEAR);
        match self.screen {
            Screen::Menu => self.draw_menu(c),
            Screen::Difficulty => self.draw_difficulty(c),
            Screen::Card => self.draw_card(c),
            Screen::Playing => self.draw_hud(c),
            Screen::Paused => self.draw_shade(c, "PAUSED"),
            Screen::Settings => self.draw_shade(c, "SETTINGS"),
            Screen::Case | Screen::Box => self.draw_case(c),
            Screen::Safe => self.draw_safe(c),
            Screen::File => self.draw_file(c),
            Screen::Death => self.draw_death(c),
            Screen::Ending => self.draw_ending(c),
        }
        for (i, b) in self.buttons().iter().enumerate() {
            ui::button(
                c,
                b.rect,
                &b.label,
                i == self.cursor,
                b.action == Action::Quit,
            );
        }
    }

    fn draw_menu(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        let shade = w * 2 / 3;
        for x in (0..shade).step_by(2) {
            c.rect_alpha(x, 0, 2, h, 0, 0.65 * (1.0 - x as f32 / shade as f32));
        }
        let x = w / 12;
        ui::text(c, x, h / 5, "NECROSIS", (HERO.0 * 2, HERO.1 * 2), BONE);
        c.rect(x, h / 5 + HERO.1 * 2 + 6, HERO.0 * 16, 3, BLOOD);
        ui::text(
            c,
            x,
            h / 5 + HERO.1 * 2 + 20,
            "THEY GET BACK UP",
            TITLE,
            BLOOD,
        );
        if let Some(e) = &self.store.error {
            ui::text(c, x, h - 30, e, SMALL, AMBER);
        }
        edges(c, 0, 0.8);
    }

    fn draw_difficulty(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.rect_alpha(0, 0, w, h, 0, 0.7);
        ui::center(
            c,
            w / 2,
            h / 4,
            "HOW HARD SHOULD THE NIGHT BE?",
            TITLE,
            BONE,
        );
        ui::center(
            c,
            w / 2,
            h / 4 + 44,
            "Standard: ammunition is scarce and they hit hard.",
            LABEL,
            DIM,
        );
        ui::center(
            c,
            w / 2,
            h / 4 + 66,
            "Assisted: more supplies, less damage, surer shots.",
            LABEL,
            DIM,
        );
    }

    fn draw_shade(&self, c: &mut Canvas, title: &str) {
        let (w, h) = self.view;
        c.rect_alpha(0, 0, w, h, 0, 0.72);
        ui::center(c, w / 2, (h / 2 - 260).max(16), title, TITLE, BONE);
        if self.screen == Screen::Paused && !self.game.prologue {
            let keys = [
                "WASD move    Shift run    C crouch    Q turn round    F torch",
                "Right mouse aim    Left mouse fire    R reload",
                "1-5 weapons    X knife    E use, finish, kick    Tab case    V heal    G firebomb    H flash",
            ];
            for (i, line) in keys.iter().enumerate() {
                ui::center(c, w / 2, h - 100 + i as i32 * 22, line, SMALL, DIM);
            }
        }
    }

    fn draw_card(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.clear(rgb(4, 3, 3));
        let info = self.game.info();
        ui::center(c, w / 2, h / 4, info.name, HERO, BONE);
        ui::center(c, w / 2, h / 4 + 48, info.place, TITLE, BLOOD);
        for (i, line) in info.briefing.iter().enumerate() {
            if self.elapsed > 0.8 + i as f32 * 1.3 {
                ui::center(c, w / 2, h / 2 + i as i32 * 28, line, LABEL, DIM);
            }
        }
        ui::center(c, w / 2, h * 3 / 4, info.goal, LABEL, BONE);
        if self.elapsed > 0.6 && self.elapsed < CARD_SECS {
            ui::center(c, w / 2, h - 50, "ENTER", SMALL, DIM);
        }
    }

    fn draw_hud(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        let g = &self.game;
        if let Some(scene) = &g.scene {
            if scene.black > 0.0 {
                c.rect_alpha(0, 0, w, h, 0, scene.black);
            }
            let bar = h / 11;
            c.rect(0, 0, w, bar, 0);
            c.rect(0, h - bar, w, bar, 0);
            if let Some((who, text, thought)) = scene.line {
                self.draw_subtitle(c, who, text, thought);
            }
            if let Some(choice) = scene.choice {
                for (i, rect) in self.choice_rects().into_iter().enumerate() {
                    ui::panel(c, rect, 0, 0.82, BONE, 2);
                    let label = format!("{}  {}", i + 1, choice.options()[i]);
                    ui::center(c, rect.x + rect.w / 2, rect.y + 14, &label, LABEL, BONE);
                }
                let left = scene.time_left() / crate::story::CHOICE_SECS;
                let width = (w as f32 * 0.4 * left) as i32;
                c.rect(w / 2 - width / 2, h * 2 / 3 - 14, width, 4, BLOOD);
            } else {
                ui::text(
                    c,
                    w - 180,
                    h - bar / 2 - 7,
                    "SPACE next   TAB skip",
                    SMALL,
                    DIM,
                );
            }
            return;
        }
        let p = &g.player;
        if p.hurt > 0.0 {
            edges(c, BLOOD, p.hurt.min(0.7));
        }
        if p.health <= 33.0 {
            edges(c, BLOOD, 0.35 + (self.time * 3.0).sin() * 0.12);
        }
        if g.pulse > 0.05 {
            // The Graft hearing another of its kind.
            let beat = (self.time * (3.0 + g.pulse * 5.0)).sin().max(0.0).powi(6);
            edges(c, rgb(120, 0, 40), g.pulse * beat * 0.8);
        }
        if g.face_blood > 0.0 {
            spatter(c, g.face_blood.min(1.0));
        }
        if g.marker > 0.0 {
            // Four strokes where the blow landed; red and longer if it felled.
            let (colour, long) = if g.felled { (BLOOD, 11) } else { (BONE, 7) };
            for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                c.line(
                    w / 2 + dx * 5,
                    h / 2 + dy * 5,
                    w / 2 + dx * (5 + long),
                    h / 2 + dy * (5 + long),
                    colour,
                );
            }
        }
        if p.aiming && g.weapon != Weapon::Knife {
            let gap = 6 + (g.recoil * 14.0) as i32;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                c.line(
                    w / 2 + dx * gap,
                    h / 2 + dy * gap,
                    w / 2 + dx * (gap + 5),
                    h / 2 + dy * (gap + 5),
                    BONE,
                );
            }
        }
        self.draw_condition(c);
        // Weapon and ammunition.
        let x = w - 230;
        ui::text(c, x, h - 62, g.weapon.name(), LABEL, BONE);
        if g.weapon != Weapon::Knife {
            let loaded = g.loaded[g.weapon as usize];
            let text = if g.reloading > 0.0 {
                "RELOADING".to_string()
            } else {
                format!("{loaded} / {}", g.reserve())
            };
            let color = if loaded == 0 { BLOOD } else { BONE };
            ui::text(c, x, h - 40, &text, TITLE, color);
        }
        for (i, name) in g.info().keys.iter().enumerate() {
            if g.keys[i] && !g.prologue {
                ui::text(c, x, h - 86 - i as i32 * 18, name, SMALL, AMBER);
            }
        }
        if self.goal_time > 0.0 && !g.prologue {
            ui::text(c, 24, 22, g.info().goal, LABEL, BONE);
        }
        if let Some((text, _)) = &g.message {
            ui::center(c, w / 2, h / 5, text, LABEL, BONE);
        }
        if let Some(grab) = g.grab {
            ui::center(
                c,
                w / 2,
                h * 3 / 5,
                "BREAK FREE!  E / LEFT MOUSE",
                TITLE,
                BLOOD,
            );
            let width = 260;
            c.frame(w / 2 - width / 2, h * 3 / 5 + 34, width, 10, BONE);
            c.rect(
                w / 2 - width / 2,
                h * 3 / 5 + 34,
                width * grab.struggle as i32 / STRUGGLE as i32,
                10,
                BLOOD,
            );
        } else if let Some(prompt) = g.prompt() {
            ui::center(c, w / 2, h * 2 / 3, &format!("[E] {prompt}"), LABEL, BONE);
        }
        if let Some(left) = g.escape {
            let text = format!("{}:{:02}", left as u32 / 60, left as u32 % 60);
            ui::center(c, w / 2, 30, &text, HERO, BLOOD);
        }
    }

    /// A heartbeat trace that quickens and changes colour with injury.
    fn draw_condition(&self, c: &mut Canvas) {
        let (_, h) = self.view;
        let p = &self.game.player;
        let (color, rate) = match p.condition() {
            "FINE" => (GREEN, 1.0),
            "CAUTION" => (AMBER, 1.6),
            _ => (BLOOD, 2.4),
        };
        let (x0, y0, width) = (24, h - 52, 150);
        c.rect_alpha(x0 - 8, y0 - 26, width + 16, 62, 0, 0.55);
        let beat = |x: f32| {
            let t = (x * 2.0 - self.time * rate).rem_euclid(1.0);
            match t {
                t if (0.42..0.46).contains(&t) => -6.0,
                t if (0.46..0.50).contains(&t) => 20.0,
                t if (0.50..0.54).contains(&t) => -9.0,
                t if (0.68..0.76).contains(&t) => 4.0,
                _ => 0.0,
            }
        };
        let mut last = (x0, y0);
        for i in 1..=width {
            let next = (x0 + i, y0 - beat(i as f32 / width as f32) as i32);
            c.line(last.0, last.1, next.0, next.1, color);
            last = next;
        }
        ui::text(c, x0, h - 34, p.condition(), LABEL, color);
        if p.stamina < 0.99 {
            c.rect(x0, h - 12, (width as f32 * p.stamina) as i32, 3, DIM);
        }
    }

    fn draw_subtitle(&self, c: &mut Canvas, who: Who, text: &str, thought: bool) {
        let (w, h) = self.view;
        let size = if self.store.data.settings.big_subtitles {
            TITLE
        } else {
            LABEL
        };
        let max = ((w - 160) / size.0).clamp(20, 76) as usize;
        let lines = wrap(text, max);
        let line_h = size.1 + 6;
        let top = h - h / 11 - 16 - lines.len() as i32 * line_h - line_h;
        let widest = lines.iter().map(|l| ui::width(l, size)).max().unwrap_or(0);
        c.rect_alpha(
            w / 2 - widest / 2 - 16,
            top - 8,
            widest + 32,
            (lines.len() as i32 + 1) * line_h + 12,
            0,
            0.6,
        );
        if !thought {
            // A voice on the radio is nobody in the room.
            let name = if text.starts_with("(radio)") {
                "DISPATCH"
            } else {
                who.name()
            };
            ui::center(c, w / 2, top, name, SMALL, AMBER);
        }
        for (i, line) in lines.iter().enumerate() {
            let color = if thought { rgb(168, 190, 206) } else { BONE };
            ui::center(
                c,
                w / 2,
                top + line_h + i as i32 * line_h,
                line,
                size,
                color,
            );
        }
    }

    fn draw_case(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.rect_alpha(0, 0, w, h / 5 - 12, 0, 0.8);
        let title = if self.screen == Screen::Box {
            "ITEM BOX"
        } else {
            "CASE"
        };
        let held: Vec<&str> = (0..3)
            .filter(|&k| self.game.keys[k] && !self.game.prologue)
            .map(|k| self.game.info().keys[k])
            .collect();
        ui::center(c, w / 2, h / 10 - 12, title, TITLE, BONE);
        if !held.is_empty() {
            let text = format!("Keys: {}", held.join(", "));
            ui::center(c, w / 2, h / 10 + 26, &text, SMALL, AMBER);
        }
        let inv = &self.game.inventory;
        for (i, (rect, slot)) in self.slot_rects().iter().zip(&inv.slots).enumerate() {
            let chosen = i == self.cursor && !self.stored_side;
            let border = match (chosen, self.combining == Some(i)) {
                (_, true) => AMBER,
                (true, false) => BONE,
                _ => rgb(70, 66, 58),
            };
            ui::panel(
                c,
                *rect,
                0,
                if slot.is_some() { 0.0 } else { 0.55 },
                border,
                2,
            );
            if let Some(slot) = slot {
                if slot.count > 1 {
                    let text = slot.count.to_string();
                    let x = rect.x + rect.w - ui::width(&text, LABEL) - 5;
                    ui::text(c, x, rect.y + rect.h - 19, &text, LABEL, BONE);
                }
            }
        }
        if self.screen == Screen::Box {
            for (i, (rect, slot)) in self.stored_rects().iter().zip(&inv.stored).enumerate() {
                let chosen = i == self.cursor && self.stored_side;
                ui::panel(
                    c,
                    *rect,
                    0,
                    0.7,
                    if chosen { BONE } else { rgb(70, 66, 58) },
                    1,
                );
                let text = format!("{}  x{}", slot.item.name(), slot.count);
                ui::text(c, rect.x + 8, rect.y + 4, &text, SMALL, BONE);
            }
            if inv.stored.is_empty() {
                ui::text(c, w / 2 + 30, h / 5, "The box is empty.", LABEL, DIM);
            }
        }
        let top = h * 2 / 3;
        c.rect_alpha(0, top, w, h - top, 0, 0.85);
        if let Some((item, count)) = self.selected() {
            ui::center(
                c,
                w / 2,
                top + 22,
                &format!("{}  x{count}", item.name()),
                TITLE,
                BONE,
            );
            for (i, line) in wrap(item.about(), 70).iter().enumerate() {
                ui::center(c, w / 2, top + 58 + i as i32 * 22, line, LABEL, DIM);
            }
        }
        let help = if self.combining.is_some() {
            "Choose what to combine it with."
        } else if self.screen == Screen::Box {
            "ENTER move across    C combine    TAB close"
        } else {
            "ENTER use or equip    C combine    TAB close"
        };
        ui::center(c, w / 2, h - 34, help, SMALL, DIM);
        let condition = format!("CONDITION: {}", self.game.player.condition());
        ui::text(c, 24, 22, &condition, LABEL, BONE);
    }

    fn draw_file(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.rect_alpha(0, 0, w, h, 0, 0.6);
        let Some(file) = self.game.info().files.get(self.file) else {
            return;
        };
        let lines = wrap(file.text, 58);
        // The page is as long as what is written on it.
        let tall = lines.len() as i32 * 30 + 170;
        let page = Rect::new(w / 2 - 360, (h - tall) / 2, 720, tall);
        ui::panel(c, page, PAPER, 0.97, rgb(120, 108, 84), 3);
        ui::center(
            c,
            w / 2,
            page.y + 30,
            &file.title.to_uppercase(),
            TITLE,
            INK,
        );
        c.rect(page.x + 40, page.y + 66, page.w - 80, 2, INK);
        for (i, line) in lines.iter().enumerate() {
            ui::text(
                c,
                page.x + 66,
                page.y + 96 + i as i32 * 30,
                line,
                (10, 20),
                INK,
            );
        }
        ui::center(
            c,
            w / 2,
            page.y + page.h - 34,
            "[E] put it down",
            LABEL,
            INK,
        );
    }

    fn draw_safe(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.rect_alpha(0, 0, w, h, 0, 0.7);
        ui::center(c, w / 2, h / 4, "SAFE", TITLE, BONE);
        for i in 0..3 {
            let rect = ui::Rect {
                x: w / 2 - 130 + i as i32 * 90,
                y: h / 2 - 50,
                w: 80,
                h: 100,
            };
            let border = if i == self.cursor {
                AMBER
            } else {
                rgb(70, 66, 58)
            };
            ui::panel(c, rect, 0, 0.9, border, 2);
            ui::center(
                c,
                rect.x + 40,
                rect.y + 34,
                &self.dial[i].to_string(),
                HERO,
                BONE,
            );
        }
        let help = "LEFT RIGHT dial    UP DOWN turn    ENTER try    ESC close";
        ui::center(c, w / 2, h * 3 / 4, help, SMALL, DIM);
    }

    fn draw_death(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        let fade = (self.elapsed / DEATH_SECS).min(1.0);
        // Thin at first, so the end can be watched.
        let dark = ((self.elapsed - 1.5) / 1.5).clamp(0.0, 1.0);
        c.rect_alpha(0, 0, w, h, rgb(40, 0, 0), 0.15 + dark * 0.6);
        edges(c, rgb(90, 0, 0), fade);
        if let Some(d) = self.game.dying.filter(|_| self.elapsed > 1.6) {
            ui::center(c, w / 2, h / 3 + 90, d.fate.line(), LABEL, BONE);
        }
        if self.elapsed > 1.0 {
            ui::center(
                c,
                w / 2,
                h / 3,
                "YOU ARE DEAD",
                (HERO.0 * 2, HERO.1 * 2),
                BLOOD,
            );
        }
    }

    fn draw_ending(&self, c: &mut Canvas) {
        let (w, h) = self.view;
        c.clear(rgb(3, 3, 4));
        ui::center(c, w / 2, h / 8, self.ending.title(), HERO, BONE);
        let mut y = h / 8 + 80;
        for (i, part) in self.ending.text(&self.game.flags).iter().enumerate() {
            if self.elapsed < 0.6 + i as f32 * 1.1 {
                break;
            }
            for line in wrap(part, ((w - 120) / LABEL.0).clamp(30, 90) as usize) {
                ui::center(c, w / 2, y, &line, LABEL, if i < 2 { BONE } else { DIM });
                y += 24;
            }
            y += 14;
        }
        if self.elapsed > 4.0 {
            let seen = self.store.data.endings.count_ones();
            let minutes = (self.game.seconds / 60.0) as u32;
            let text = format!("Endings seen: {seen} of 4        Time: {minutes} minutes");
            ui::center(c, w / 2, h - 120, &text, SMALL, AMBER);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps_at_words() {
        assert_eq!(wrap("one two three\nfour", 8), ["one two", "three", "four"]);
    }
}
