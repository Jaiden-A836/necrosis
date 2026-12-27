//! Screens, input handling and the frame loop's update and draw.

use crate::audio::{Audio, Frame, Mode, Sfx};
use crate::campaign::{Chapter, CHAPTERS};
use crate::entity::{Cry, Entity, Kind, Target};
use crate::gfx::{rgb, Canvas, Key};
use crate::level::{Item, Level, Point};
use crate::player::{Controls, Player, EYE};
use crate::render::{Camera, Light, Renderer, Style, PALETTES, RAMPS};
use crate::save::{Store, PALETTE_OPTIONS, SENS_DEFAULT, TRACKS};
use crate::scene;
use crate::story::{Stage, Story};
use crate::ui::{self, Rect};
use crate::{HEIGHT, WIDTH};
use std::f32::consts::FRAC_PI_2;

const AMBIENT_MENU: f32 = 0.72;
pub const DEATH_SECS: f32 = 3.0;
/// The face on the screen cannot be skipped for this long.
const DEATH_SKIP_SECS: f32 = 1.0;
pub const LOADING_SECS: f32 = 2.4;
const FADE_SPEED: f32 = 3.2;
const MENU_X: i32 = 56;

/// How close something must be to use it.
const REACH: f32 = 2.2;
/// Notes needed for the other ending.
const ENOUGH_NOTES: u32 = 12;
const ENDING_TRUE: [&str; 4] = [
    "You read it all, so you know who is walking the path behind you.",
    "You put out your light and stand very still among the trunks.",
    "It passes. It has your face, and it does not see you.",
    "For once, the count is one short.",
];
const ENDING_ALONE: [&str; 4] = [
    "The wood. The path. A door, standing open.",
    "You have been walking for a long time.",
    "Ahead of you, someone with your torch goes in.",
    "Read what was left behind, and break the count.",
];

#[derive(Default)]
pub struct Input {
    pub down: Vec<Key>,
    pub pressed: Vec<Key>,
    /// Cursor position in canvas pixels.
    pub mouse: Option<(i32, i32)>,
    pub left: bool,
    pub right: bool,
    /// Relative mouse motion while captured, in pixels.
    pub look: (f32, f32),
    pub focus_lost: bool,
    /// Another window has the keyboard.
    pub background: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Story,
    Loading,
    Playing,
    Paused,
    Settings,
    Death,
    Escaped,
    /// Reading a note; the world waits.
    Note,
    Ending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Play,
    Resume,
    NewGame,
    OpenSettings,
    Quit,
    Continue,
    Restart,
    MainMenu,
    Mute,
    Volume,
    Track,
    Sensitivity,
    Fov,
    Crt,
    Palette,
    Fullscreen,
    Back,
    Retry,
    NextLevel,
}

#[derive(Clone, Copy)]
enum Next {
    Story,
    /// Show the level card; true keeps a run already in progress.
    Load(bool),
    Play,
    Menu,
}

struct Fade {
    next: Option<Next>,
    alpha: f32,
}

pub struct Button {
    pub action: Action,
    pub label: String,
    pub rect: Rect,
}

pub struct App {
    pub screen: Screen,
    /// Size of the picture, which every screen is laid out from.
    pub view: (i32, i32),
    settings_return: Screen,
    pub store: Store,
    pub level: Level,
    pub player: Player,
    pub entity: Entity,
    /// Which level is loaded.
    pub chapter: usize,
    /// One flag per item in the level.
    pub taken: Vec<bool>,
    pub bottles: u32,
    /// Seconds the interact key has been held on an objective.
    hold: f32,
    note: &'static str,
    spotted: u32,
    broken: Option<Point>,
    /// Seconds until the building next plays a trick.
    haunt: f32,
    blackout: f32,
    flash: f32,
    pub story: Story,
    pub audio: Audio,
    renderer: Renderer,
    fade: Option<Fade>,
    pub time: f32,
    /// Seconds into the loading or death sequence.
    pub elapsed: f32,
    banner: (String, f32),
    cursor: usize,
    last_mouse: Option<(i32, i32)>,
    /// A run is in progress and can be resumed from the main menu.
    run_active: bool,
    pub run_time: f32,
    new_best: bool,
    debug: bool,
    debug_ramp: usize,
    debug_palette: Option<usize>,
    death_stage: u32,
    /// The window has grabbed the mouse.
    pub captured: bool,
    pub quit: bool,
}

impl App {
    pub fn new(store: Store, seed: u64) -> Self {
        let level = Level::default();
        let player = Player::new(level.player_spawn);
        let entity = Entity::new(CHAPTERS[0].monster, level.entity_spawn, seed);
        let taken = vec![false; level.items.len()];
        let mut audio = Audio::silent();
        audio.apply(&store.data.settings);
        audio.set_mode(Mode::Menu);
        App {
            screen: Screen::Menu,
            view: (WIDTH as i32, HEIGHT as i32),
            settings_return: Screen::Menu,
            store,
            level,
            player,
            entity,
            chapter: 0,
            taken,
            bottles: 1,
            hold: 0.0,
            note: "",
            spotted: 0,
            broken: None,
            haunt: 25.0,
            blackout: 0.0,
            flash: 0.0,
            story: Story::new(),
            audio,
            renderer: Renderer::new(),
            fade: None,
            time: 0.0,
            elapsed: 0.0,
            banner: (String::new(), 0.0),
            cursor: 0,
            last_mouse: None,
            run_active: false,
            run_time: 0.0,
            new_best: false,
            debug: false,
            debug_ramp: 0,
            debug_palette: None,
            death_stage: u32::MAX,
            captured: false,
            quit: false,
        }
    }

    /// Whether the window should hold the mouse for looking around.
    pub fn wants_capture(&self) -> bool {
        self.screen == Screen::Playing && self.fade.is_none()
    }

    pub fn fullscreen(&self) -> bool {
        self.store.data.settings.fullscreen
    }

    /// The window entered or left full screen on its own.
    pub fn set_fullscreen(&mut self, on: bool) {
        self.store.data.settings.fullscreen = on;
        self.store.write();
    }

    fn go(&mut self, next: Next) {
        if self.fade.is_none() {
            self.fade = Some(Fade {
                next: Some(next),
                alpha: 0.0,
            });
        }
    }

    fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.cursor = 0;
    }

    pub fn chapter_info(&self) -> &'static Chapter {
        &CHAPTERS[self.chapter]
    }

    fn load_chapter(&mut self, index: usize) {
        self.chapter = index.min(CHAPTERS.len() - 1);
        let info = self.chapter_info();
        self.level = Level::new(info.grid);
        self.entity = Entity::new(info.monster, self.level.entity_spawn, fastrand::u64(..));
        self.audio.set_level(self.chapter, info.monster);
        self.reset_run();
    }

    fn reset_run(&mut self) {
        self.player = Player::new(self.level.player_spawn);
        self.player.yaw = self.level.open_heading(self.player.pos);
        self.entity.reset(self.level.entity_spawn);
        self.entity.rage = self.chapter_info().speed;
        self.taken = vec![false; self.level.items.len()];
        self.bottles = 1;
        self.hold = 0.0;
        self.spotted = 0;
        self.broken = None;
        self.haunt = 25.0;
        self.blackout = 0.0;
        self.flash = 0.0;
        self.run_time = 0.0;
        self.run_active = false;
    }

    /// Objectives collected, and how many the level has.
    pub fn progress(&self) -> (usize, usize) {
        let targets = self.level.items.iter().zip(&self.taken);
        targets
            .filter(|(i, _)| i.kind == Item::Objective)
            .fold((0, 0), |(done, all), (_, &t)| {
                (done + usize::from(t), all + 1)
            })
    }

    fn exit_open(&self) -> bool {
        let (done, all) = self.progress();
        done == all
    }

    fn arrive(&mut self, next: Next) {
        match next {
            Next::Story => {
                self.load_chapter(0);
                let data = &mut self.store.data;
                data.has_played = true;
                data.intro_completed = false;
                data.chapter = 0;
                data.notes = 0;
                data.campaign_secs = 0.0;
                self.store.write();
                self.story = Story::new();
                self.show(Screen::Story);
            }
            Next::Load(keep) => {
                let wanted = self.store.data.chapter;
                if !(keep && self.run_active && self.chapter == wanted) {
                    self.load_chapter(wanted);
                }
                self.store.data.has_played = true;
                self.store.write();
                self.elapsed = 0.0;
                self.audio.set_mode(Mode::Silent);
                self.show(Screen::Loading);
            }
            Next::Play => self.enter_game(),
            Next::Menu => {
                self.audio.set_mode(Mode::Menu);
                self.show(Screen::Menu);
            }
        }
    }

    fn enter_game(&mut self) {
        self.run_active = true;
        self.audio.set_mode(Mode::Game);
        self.banner = (self.chapter_info().goal.into(), 6.0);
        self.show(Screen::Playing);
    }

    /// Buttons of the current screen, shared by drawing and clicking.
    pub fn buttons(&self) -> Vec<Button> {
        use Action::*;
        let (w, h) = self.view;
        let column = |items: Vec<(Action, String)>, x: i32, top: i32, width: i32| {
            items
                .into_iter()
                .enumerate()
                .map(|(i, (action, label))| Button {
                    action,
                    label,
                    rect: Rect::new(x, top + i as i32 * 34, width, 30),
                })
                .collect()
        };
        let centred = |items, top, width| column(items, w / 2 - width / 2, top, width);
        let s = &self.store.data.settings;
        let on = |b: bool| if b { "ON" } else { "OFF" };
        match self.screen {
            Screen::Menu => {
                let mut items = if self.store.data.has_played {
                    vec![(Resume, "CONTINUE".into()), (NewGame, "NEW GAME".into())]
                } else {
                    vec![(Play, "PLAY".to_string())]
                };
                items.push((OpenSettings, "SETTINGS".into()));
                items.push((Quit, "QUIT TO DESKTOP".into()));
                column(items, MENU_X, h / 2 - 30, 240)
            }
            Screen::Paused => centred(
                vec![
                    (Continue, "RESUME GAME".into()),
                    (Restart, "RESTART LEVEL".into()),
                    (OpenSettings, "SETTINGS".into()),
                    (MainMenu, "MAIN MENU".into()),
                    (Quit, "QUIT TO DESKTOP".into()),
                ],
                h / 2 - 66,
                240,
            ),
            Screen::Settings => centred(
                vec![
                    (
                        Mute,
                        format!("AUDIO OUTPUT: {}", if s.muted { "MUTED" } else { "ACTIVE" }),
                    ),
                    (
                        Volume,
                        format!("MASTER VOLUME: {}%", (s.volume * 100.0).round()),
                    ),
                    (Track, format!("SOUNDTRACK: {}", TRACKS[s.track])),
                    (
                        Sensitivity,
                        format!(
                            "MOUSE SENSITIVITY: {}%",
                            (s.sensitivity / SENS_DEFAULT * 100.0).round()
                        ),
                    ),
                    (Fov, format!("FIELD OF VIEW: {} DEG", s.fov)),
                    (Crt, format!("CRT OPTICS: {}", on(s.crt))),
                    (
                        Palette,
                        format!("PHOSPHOR: {}", PALETTE_OPTIONS[s.palette].1),
                    ),
                    (Fullscreen, format!("FULLSCREEN: {}", on(s.fullscreen))),
                    (Back, "BACK".into()),
                ],
                h / 2 - 152,
                360,
            ),
            Screen::Death if self.elapsed >= DEATH_SECS => centred(
                vec![(Retry, "TRY AGAIN".into()), (MainMenu, "MAIN MENU".into())],
                h / 2,
                240,
            ),
            Screen::Escaped => centred(
                vec![
                    (NextLevel, "GO DEEPER".into()),
                    (MainMenu, "MAIN MENU".into()),
                ],
                h / 2 + 62,
                240,
            ),
            Screen::Ending => centred(
                vec![
                    (NewGame, "PLAY AGAIN".into()),
                    (MainMenu, "MAIN MENU".into()),
                ],
                h / 2 + 92,
                240,
            ),
            _ => Vec::new(),
        }
    }

    fn activate(&mut self, action: Action, up: bool) {
        use Action::*;
        self.audio.play(Sfx::Click, 0.7);
        match action {
            Play => self.go(Next::Story),
            NewGame => self.go(Next::Story),
            Resume if self.store.data.intro_completed => self.go(Next::Load(true)),
            Resume => self.go(Next::Story),
            OpenSettings => {
                self.settings_return = self.screen;
                self.show(Screen::Settings);
            }
            Quit => self.quit = true,
            Continue => self.show(Screen::Playing),
            Restart => self.go(Next::Load(false)),
            NextLevel => self.go(Next::Load(false)),
            MainMenu => self.go(Next::Menu),
            Retry => self.go(Next::Load(false)),
            Back => self.leave_settings(),
            _ => {
                let s = &mut self.store.data.settings;
                match action {
                    Mute => s.muted = !s.muted,
                    Volume => s.step_volume(up),
                    Track => s.step_track(up),
                    Sensitivity => s.step_sensitivity(up),
                    Fov => s.step_fov(up),
                    Crt => s.crt = !s.crt,
                    Palette => {
                        s.step_palette(up);
                        self.debug_palette = None;
                    }
                    Fullscreen => s.fullscreen = !s.fullscreen,
                    _ => {}
                }
                self.audio.apply(&self.store.data.settings);
                self.store.write();
            }
        }
    }

    fn leave_settings(&mut self) {
        self.show(self.settings_return);
    }

    fn adjustable(&self, action: Action) -> bool {
        self.screen == Screen::Settings && action != Action::Back
    }

    fn menu_input(&mut self, input: &Input) {
        let buttons = self.buttons();
        if buttons.is_empty() {
            return;
        }
        let n = buttons.len();
        let moved = input.mouse != self.last_mouse;
        let hovered = input
            .mouse
            .and_then(|(x, y)| buttons.iter().position(|b| b.rect.contains(x, y)));
        if let Some(i) = hovered.filter(|_| moved) {
            self.cursor = i;
        }
        if input.left || input.right {
            if let Some(i) = hovered {
                self.cursor = i;
                // Right-click only steps a setting backwards; it presses nothing.
                let action = buttons[i].action;
                if input.left || self.adjustable(action) {
                    self.activate(action, input.left);
                }
            }
            return;
        }
        for &key in &input.pressed {
            let action = buttons[self.cursor.min(n - 1)].action;
            let adjustable = self.adjustable(action);
            match key {
                Key::Up | Key::W => self.cursor = (self.cursor + n - 1) % n,
                Key::Down | Key::S => self.cursor = (self.cursor + 1) % n,
                Key::Left | Key::A if adjustable => self.activate(action, false),
                Key::Right | Key::D if adjustable => self.activate(action, true),
                Key::Enter | Key::Space => {
                    self.activate(action, true);
                    return;
                }
                _ => {}
            }
        }
    }

    fn handle(&mut self, input: &Input) {
        if input.focus_lost && self.screen == Screen::Playing {
            self.show(Screen::Paused);
        }
        if input.pressed.contains(&Key::F11) {
            self.activate(Action::Fullscreen, true);
        }
        if self.fade.is_some() {
            return;
        }
        let esc = input.pressed.contains(&Key::Escape);
        let clicked = input.left || input.right;
        match self.screen {
            Screen::Story => {
                if esc {
                    self.go(Next::Menu);
                    return;
                }
                for &key in &input.pressed {
                    self.story.key(key);
                }
            }
            Screen::Loading => {
                if self.elapsed >= LOADING_SECS && (clicked || !input.pressed.is_empty()) {
                    self.audio.play(Sfx::Click, 0.7);
                    self.go(Next::Play);
                }
            }
            Screen::Death => self.death_input(input, esc),
            Screen::Playing => self.play_keys(input, esc),
            Screen::Paused if esc => self.show(Screen::Playing),
            Screen::Settings if esc => self.leave_settings(),
            // One stray Esc must not close the game: point at Quit instead.
            Screen::Menu if esc => {
                let quit = self.buttons().iter().position(|b| b.action == Action::Quit);
                self.cursor = quit.unwrap_or(0);
            }
            Screen::Escaped | Screen::Ending if esc => self.go(Next::Menu),
            Screen::Note => {
                // A short delay so the key that opened it cannot close it.
                if self.elapsed > 0.3 && (clicked || !input.pressed.is_empty()) {
                    self.show(Screen::Playing);
                }
            }
            _ => self.menu_input(input),
        }
    }

    fn death_input(&mut self, input: &Input, esc: bool) {
        // Shortcuts work as soon as the scare has landed.
        if self.elapsed < DEATH_SKIP_SECS {
            return;
        }
        if input.pressed.contains(&Key::R) {
            self.activate(Action::Retry, true);
        } else if esc || input.pressed.contains(&Key::M) {
            self.activate(Action::MainMenu, true);
        } else if self.elapsed >= DEATH_SECS {
            self.menu_input(input);
        } else if input.left || !input.pressed.is_empty() {
            // Anything else skips to the choices, without choosing.
            self.elapsed = DEATH_SECS;
        }
    }

    fn play_keys(&mut self, input: &Input, esc: bool) {
        if esc {
            self.show(Screen::Paused);
            return;
        }
        for &key in &input.pressed {
            match key {
                Key::F => {
                    self.player.flashlight = !self.player.flashlight && self.player.battery > 0.0;
                    self.audio.play(Sfx::FlashlightClick, 0.85);
                }
                Key::E => self.interact(),
                Key::G => self.throw_bottle(),
                Key::C => self.player.crouch_toggled = !self.player.crouch_toggled,
                Key::M => {
                    self.store.data.settings.step_track(true);
                    self.audio.apply(&self.store.data.settings);
                    self.audio.play(Sfx::Switch, 0.6);
                    self.store.write();
                    let name = TRACKS[self.store.data.settings.track];
                    self.banner = (format!("SOUNDTRACK: {name}"), 1.8);
                }
                Key::F1 => {
                    self.debug = !self.debug;
                    let msg = if self.debug {
                        "DEBUG KEYS: ON (1=RAMP, 2=PALETTE)"
                    } else {
                        "DEBUG KEYS: OFF"
                    };
                    self.banner = (msg.into(), 2.5);
                }
                Key::Key1 if self.debug => {
                    self.debug_ramp = (self.debug_ramp + 1) % RAMPS.len();
                    self.banner = (format!("RAMP: {}", RAMPS[self.debug_ramp].0), 1.8);
                }
                Key::Key2 if self.debug => {
                    let next = (self.palette() + 1) % PALETTES.len();
                    self.debug_palette = Some(next);
                    self.banner = (format!("PALETTE: {}", PALETTES[next]), 1.8);
                }
                _ => {}
            }
        }
        // The click that locks the mouse must not also throw.
        if input.left && self.captured && self.screen == Screen::Playing {
            self.throw_bottle();
        }
    }

    /// The nearest thing within reach.
    fn nearby(&self) -> Option<(usize, Item)> {
        let d = |p: Point| (p.0 - self.player.pos.0).hypot(p.1 - self.player.pos.1);
        self.level
            .items
            .iter()
            .enumerate()
            .filter(|&(i, item)| !self.taken[i] && d(item.pos) < REACH)
            .min_by(|a, b| d(a.1.pos).total_cmp(&d(b.1.pos)))
            .map(|(i, item)| (i, item.kind))
    }

    fn interact(&mut self) {
        let Some((index, kind)) = self.nearby() else {
            return;
        };
        match kind {
            // Held objectives are handled while the key stays down.
            Item::Objective if self.chapter_info().hold > 0.0 => return,
            Item::Objective => {
                self.take_objective(index);
                return;
            }
            Item::Battery => {
                self.player.battery = (self.player.battery + 0.6).min(1.0);
                self.banner = ("BATTERY REPLACED".into(), 2.0);
            }
            Item::Bottle if self.bottles >= 3 => {
                self.banner = ("YOU CANNOT CARRY ANOTHER BOTTLE".into(), 2.0);
                return;
            }
            Item::Bottle => {
                self.bottles += 1;
                self.banner = ("BOTTLE TAKEN. [G] OR CLICK TO THROW".into(), 2.5);
            }
            Item::Note => {
                let earlier = self.level.items[..index]
                    .iter()
                    .filter(|i| i.kind == Item::Note)
                    .count();
                self.note = self.chapter_info().notes[earlier.min(2)];
                self.store.data.notes |= 1 << (self.chapter * 3 + earlier);
                self.store.write();
                self.elapsed = 0.0;
                self.audio.play(Sfx::Whisper, 0.7);
                self.show(Screen::Note);
            }
        }
        self.taken[index] = true;
        self.audio.play(Sfx::Pickup, 0.8);
    }

    fn take_objective(&mut self, index: usize) {
        self.taken[index] = true;
        self.hold = 0.0;
        let (done, all) = self.progress();
        let name = self.chapter_info().objective;
        let burned = self.entity.kind == Kind::Mother;
        self.audio
            .play(if burned { Sfx::Squelch } else { Sfx::Pickup }, 1.0);
        // Every step forward makes it worse.
        self.entity.rage += 0.04;
        self.entity.hear(self.player.pos);
        self.banner = if done == all {
            ("THE DOOR IS OPEN. RUN.".into(), 5.0)
        } else {
            (format!("{name} {done}/{all}. IT HEARD THAT."), 3.0)
        };
    }

    fn throw_bottle(&mut self) {
        if self.bottles == 0 {
            return;
        }
        self.bottles -= 1;
        let at = self.level.throw_target(self.player.pos, self.player.yaw);
        self.broken = Some(at);
        self.audio.play(Sfx::Shatter, 0.9);
        self.entity.hear(at);
    }

    /// Unprompted frights while nothing is actually chasing.
    fn haunting(&mut self, dt: f32) {
        self.blackout = (self.blackout - dt).max(0.0);
        self.flash = (self.flash - dt).max(0.0);
        self.haunt -= dt;
        if self.haunt > 0.0 || self.entity.state.aggressive() {
            return;
        }
        self.haunt = 22.0 + fastrand::f32() * 30.0;
        match fastrand::u8(..3) {
            0 => {
                self.blackout = 1.1;
                self.audio.play(Sfx::Whisper, 0.9);
            }
            1 => {
                self.flash = 0.14;
                self.audio.play(Sfx::Scare, 0.6);
            }
            _ => self.audio.play(Sfx::Squelch, 0.7),
        }
    }

    fn palette(&self) -> usize {
        let chosen = PALETTE_OPTIONS[self.store.data.settings.palette].0;
        // Deeper levels change the default green; other choices are kept.
        let in_level = matches!(
            self.screen,
            Screen::Playing | Screen::Paused | Screen::Note | Screen::Death
        );
        let themed = if chosen == PALETTE_OPTIONS[0].0 && in_level {
            self.chapter_info().palette
        } else {
            chosen
        };
        // The wood is seen in its own cold colour.
        let themed = if chosen == PALETTE_OPTIONS[0].0 && self.screen == Screen::Story {
            0
        } else {
            themed
        };
        self.debug_palette.unwrap_or(themed)
    }

    fn step_game(&mut self, dt: f32, input: &Input) {
        let held = |keys: &[Key]| keys.iter().any(|k| input.down.contains(k));
        let axis = |pos: &[Key], neg: &[Key]| f32::from(held(pos)) - f32::from(held(neg));
        let sens = self.store.data.settings.sensitivity;
        let (dx, dy) = (
            input.look.0.clamp(-250.0, 250.0),
            input.look.1.clamp(-250.0, 250.0),
        );
        // Arrow keys turn for players without mouse capture. E is for using things.
        let turn = axis(&[Key::Right], &[Key::Left]) * 2.4 * dt;
        let tilt = axis(&[Key::Up], &[Key::Down]) * 1.4 * dt;
        self.player.look(dx * sens + turn, -dy * sens + tilt);
        let was_lit = self.player.flashlight;
        self.player.update(
            dt,
            Controls {
                forward: axis(&[Key::W], &[Key::S]),
                strafe: axis(&[Key::D], &[Key::A]),
                run: held(&[Key::LeftShift, Key::RightShift]),
                crouch: held(&[Key::LeftCtrl, Key::RightCtrl]),
                breath: held(&[Key::LeftAlt, Key::RightAlt]),
            },
            &self.level,
        );
        // She eats the light when she is close.
        let near =
            (self.entity.pos.0 - self.player.pos.0).hypot(self.entity.pos.1 - self.player.pos.1);
        if self.entity.kind == Kind::Nurse && self.player.flashlight && near < 10.0 {
            self.player.battery = (self.player.battery - dt / 70.0).max(0.0);
            self.player.flashlight = self.player.battery > 0.0;
        }
        if was_lit && self.player.battery <= 0.0 {
            self.audio.play(Sfx::FlashlightClick, 1.0);
            self.banner = ("YOUR BATTERY IS DEAD".into(), 3.0);
        }
        self.run_time += dt;

        match self.nearby() {
            Some((i, Item::Objective)) if self.chapter_info().hold > 0.0 && held(&[Key::E]) => {
                self.hold += dt;
                // Burning is loud work.
                self.player.noise = self.player.noise.max(0.6);
                if self.hold >= self.chapter_info().hold {
                    self.take_objective(i);
                }
            }
            _ => self.hold = 0.0,
        }

        let target = Target {
            pos: self.player.pos,
            yaw: self.player.yaw,
            noise: self.player.noise,
            crouching: self.player.crouching,
            lit: self.player.flashlight,
            moving: self.player.speed > 0.25,
            breath: self.player.holding_breath,
        };
        let was_aggressive = self.entity.state.aggressive();
        self.entity.update(dt, &target, &self.level);
        self.spotted += u32::from(!was_aggressive && self.entity.state.aggressive());
        if self.entity.sting {
            self.audio.play(Sfx::Scare, 0.8);
            self.audio.cry(self.entity.kind, 0.55);
            self.banner = ("IT FOUND YOU. RUN.".into(), 2.5);
        }
        let kind = self.entity.kind;
        match self.entity.cry {
            Some(Cry::Scream) => {
                self.audio.cry(kind, 1.0);
                self.banner = ("IT IS SCREAMING. DON'T MOVE.".into(), 1.6);
            }
            Some(Cry::Roar) => {
                self.audio.cry(kind, 1.0);
                self.banner = ("SHE IS CHARGING. GET OUT OF THE LINE.".into(), 2.0);
            }
            Some(Cry::Crash) => self.audio.play(Sfx::Crash, 0.9),
            None => {}
        }
        self.haunting(dt);

        let exit = self.level.exit;
        let at_exit = (self.player.pos.0 - exit.0).hypot(self.player.pos.1 - exit.1) < 1.6;
        if self.entity.caught {
            self.run_active = false;
            self.elapsed = 0.0;
            self.death_stage = u32::MAX;
            self.store.data.deaths += 1;
            self.store.write();
            self.audio.set_mode(Mode::Death);
            self.audio.cry(self.entity.kind, 1.0);
            self.audio.play(Sfx::Squelch, 1.0);
            self.show(Screen::Death);
        } else if at_exit && self.exit_open() {
            self.clear_level();
        } else if at_exit {
            let (done, all) = self.progress();
            let name = self.chapter_info().objective;
            self.banner = (format!("SEALED. {name} {done}/{all}"), 1.0);
        }
    }

    fn clear_level(&mut self) {
        self.run_active = false;
        let data = &mut self.store.data;
        data.campaign_secs += self.run_time;
        self.new_best = false;
        let last = self.chapter + 1 == CHAPTERS.len();
        if last {
            let total = data.campaign_secs;
            self.new_best = data.best_escape_secs.is_none_or(|b| total < b);
            if self.new_best {
                data.best_escape_secs = Some(total);
            }
            data.chapter = 0;
            data.intro_completed = false;
        } else {
            data.chapter = self.chapter + 1;
        }
        self.store.write();
        self.audio
            .set_mode(if last { Mode::Ending } else { Mode::Menu });
        self.audio.play(Sfx::Door, 0.9);
        self.show(if last {
            Screen::Ending
        } else {
            Screen::Escaped
        });
    }

    pub fn update(&mut self, dt: f32, input: &Input) {
        self.time += dt;
        self.banner.1 = (self.banner.1 - dt).max(0.0);
        self.update_fade(dt);
        self.handle(input);
        self.last_mouse = input.mouse;

        match self.screen {
            // The story and its Snake game wait while the player is elsewhere.
            Screen::Story if !input.background => {
                self.story.update(dt, &mut self.audio);
                if self.story.done() {
                    self.store.data.intro_completed = true;
                    self.store.write();
                    self.enter_game();
                }
            }
            Screen::Loading | Screen::Note => self.elapsed += dt,
            Screen::Playing if self.fade.is_none() => self.step_game(dt, input),
            Screen::Death => {
                self.elapsed += dt;
                let stage = (self.elapsed / 1.05) as u32;
                if stage != self.death_stage && stage <= 3 {
                    self.death_stage = stage;
                    let sfx = if stage.is_multiple_of(2) {
                        Sfx::Scare
                    } else {
                        Sfx::Heartbeat
                    };
                    self.audio.play(sfx, 1.0);
                }
            }
            _ => {}
        }

        let playing = self.screen == Screen::Playing;
        self.audio.update(Frame {
            time: self.time,
            dt,
            dread: if playing || self.screen == Screen::Death {
                self.entity.dread
            } else {
                0.0
            },
            entity: playing.then_some(&self.entity),
            player: self.player.pos,
            yaw: self.player.yaw,
            speed: if playing { self.player.speed } else { 0.0 },
            crouching: self.player.crouching,
            running: self.player.sprinting,
            exhausted: playing && self.player.exhausted,
            surface: if self.level.noisy(self.player.pos) {
                self.chapter_info().hazard
            } else {
                self.chapter_info().surface
            },
            paused: matches!(
                self.screen,
                Screen::Paused | Screen::Settings | Screen::Loading | Screen::Note
            ),
        });
    }

    fn update_fade(&mut self, dt: f32) {
        let Some(fade) = &mut self.fade else { return };
        if fade.next.is_some() {
            fade.alpha = (fade.alpha + dt * FADE_SPEED).min(1.0);
            if fade.alpha >= 1.0 {
                if let Some(next) = fade.next.take() {
                    self.arrive(next);
                }
            }
        } else {
            fade.alpha -= dt * FADE_SPEED;
            if fade.alpha <= 0.0 {
                self.fade = None;
            }
        }
    }

    fn style(&self) -> Style {
        let crt = self.store.data.settings.crt;
        let mut s = Style {
            ramp: self.debug_ramp,
            palette: self.palette(),
            curve: if crt { 0.04 } else { 0.0 },
            scanlines: if crt { 0.12 } else { 0.0 },
            chromatic: 0.002,
            bloom: if crt { 0.22 } else { 0.04 },
        };
        match self.screen {
            // The wood is dim enough without dark lines across it.
            Screen::Story => s.scanlines *= 0.4,
            Screen::Playing | Screen::Paused | Screen::Note => {
                let dread = self.entity.dread;
                if crt {
                    s.chromatic = 0.001 + dread * 0.006;
                    s.scanlines = 0.12 + dread * 0.24;
                    s.curve = 0.04 + dread * 0.06;
                }
                if self.entity.state.aggressive() {
                    s.palette = 5;
                }
            }
            Screen::Death => {
                let p = (self.elapsed / DEATH_SECS).min(1.0);
                s.palette = 5;
                if crt {
                    s.chromatic = 0.012 + p * 0.032;
                    s.scanlines = 0.25 + p * 0.35;
                    s.curve = 0.08 + p * 0.12;
                }
            }
            _ => {}
        }
        s
    }

    fn game_camera(&self) -> Camera {
        let p = &self.player;
        let fov = self.store.data.settings.fov;
        let bob = if p.sprinting { 0.055 } else { 0.032 };
        let mut eye = [p.pos.0, p.eye + p.bob.sin() * bob, p.pos.1];
        let dread = self.entity.dread;
        if dread > 0.35 && self.screen == Screen::Playing {
            let shake = (dread - 0.35) * 0.045;
            eye[0] += (self.time * 47.0).sin() * shake;
            eye[1] += (self.time * 53.0).cos() * shake;
        }
        let target = [
            eye[0] + p.yaw.sin() * p.pitch.cos(),
            eye[1] + p.pitch.sin(),
            eye[2] - p.yaw.cos() * p.pitch.cos(),
        ];
        Camera { eye, target, fov }
    }

    /// The camera is wrenched toward the creature as the player is dragged down.
    fn death_camera(&self) -> Camera {
        let progress = (self.elapsed / DEATH_SECS).min(1.0);
        let (eye_y, pull) = if progress < 0.35 {
            let t = progress / 0.35;
            (EYE - 0.55 * t, 0.32 * t)
        } else if progress < 0.75 {
            let t = (progress - 0.35) / 0.40;
            ((1.10 - 0.86 * t.powf(0.7)).max(0.24), 0.32 - 0.15 * t)
        } else {
            (0.24, 0.17 - 0.55 * (progress - 0.75) / 0.25)
        };
        let (p, e) = (self.player.pos, self.entity.pos);
        let (mut dx, mut dz) = (e.0 - p.0, e.1 - p.1);
        let d = dx.hypot(dz).max(1e-4);
        dx /= d;
        dz /= d;
        let amp = (1.0 - progress * 0.65) * 0.14;
        // The tremor dies down once the sequence is over.
        let amp = if progress >= 1.0 { amp * 0.15 } else { amp };
        let t = self.time;
        let shake = [
            (t * 67.0).sin() * amp,
            (t * 83.0).cos() * amp * 0.8,
            (t * 59.0).sin() * amp,
        ];
        Camera {
            eye: [
                p.0 + dx * pull + shake[0],
                eye_y + shake[1],
                p.1 + dz * pull + shake[2],
            ],
            target: [
                e.0 + shake[0] * 1.6,
                2.35 - progress * 0.65 + shake[1] * 1.6,
                e.1 + shake[2] * 1.6,
            ],
            fov: self.store.data.settings.fov,
        }
    }

    fn draw_world(&mut self, cv: &mut Canvas) {
        let fov = self.store.data.settings.fov;
        let style = self.style();
        let behind = if self.screen == Screen::Settings {
            None
        } else {
            Some(self.screen)
        };
        let view = match behind {
            Some(Screen::Menu) => {
                let (x, z) = self.level.player_spawn;
                let eye = [x + 1.5, 2.35, z];
                let yaw = FRAC_PI_2 + (self.time * 0.25).sin() * 0.45;
                let chapter = &CHAPTERS[0];
                let mut cubes = scene::level(&self.level, chapter, self.time, 0.0, false);
                self.entity.parts(self.time, &mut cubes);
                Some((
                    cubes,
                    scene::background(chapter),
                    Camera {
                        eye,
                        target: [eye[0] + yaw.sin(), eye[1] - 0.08, eye[2] - yaw.cos()],
                        fov,
                    },
                    Light {
                        ambient: AMBIENT_MENU,
                        flashlight: false,
                        fog: 0.0,
                    },
                ))
            }
            Some(Screen::Story) => self.story.scene(self.time, fov),
            Some(Screen::Playing | Screen::Paused | Screen::Death | Screen::Note) => {
                let info = self.chapter_info();
                let open = self.exit_open();
                let dread = self.entity.dread;
                let mut cubes = scene::level(&self.level, info, self.time, dread, open);
                cubes.extend(scene::items(&self.level, info, &self.taken, self.time));
                if let Some(at) = self.broken {
                    cubes.extend(scene::shards(at));
                }
                self.entity.parts(self.time, &mut cubes);
                let camera = if self.screen == Screen::Death {
                    self.death_camera()
                } else {
                    self.game_camera()
                };
                let dark = self.blackout > 0.0 && self.screen == Screen::Playing;
                let light = Light {
                    ambient: if dark { 0.015 } else { info.ambient },
                    flashlight: self.player.flashlight && !dark,
                    fog: info.fog,
                };
                Some((cubes, scene::background(info), camera, light))
            }
            _ => None,
        };
        match view {
            Some((cubes, bg, camera, light)) => self
                .renderer
                .draw(cv, &cubes, bg, &camera, light, &style, self.time),
            None => cv.clear(rgb(3, 4, 4)),
        }
    }

    pub fn draw(&mut self, cv: &mut Canvas) {
        self.view = cv.size();
        let (w, h) = self.view;
        self.draw_world(cv);
        match self.screen {
            Screen::Menu => self.draw_menu(cv),
            Screen::Story => self.story.overlay(cv),
            Screen::Loading => self.draw_loading(cv),
            Screen::Playing => {
                if self.flash > 0.0 {
                    face(cv, self.entity.kind, self.time, 0.8);
                }
                self.draw_hud(cv);
            }
            Screen::Paused => {
                cv.rect_alpha(0, 0, w, h, 0, 0.6);
                card(cv, 272, h / 2 - 118, 236, "PAUSED");
                self.draw_buttons(cv);
            }
            Screen::Settings => self.draw_settings(cv),
            Screen::Death => self.draw_death(cv),
            Screen::Escaped => self.draw_escaped(cv),
            Screen::Note => self.draw_note(cv),
            Screen::Ending => self.draw_ending(cv),
        }
        if let Some(fade) = &self.fade {
            cv.rect_alpha(0, 0, w, h, rgb(3, 5, 4), fade.alpha);
        }
        if let Some(error) = &self.store.error {
            let msg: String = error.chars().take(150).collect();
            cv.rect(0, 0, w, 20, rgb(70, 10, 10));
            ui::center(cv, w / 2, 3, &msg, ui::SMALL, rgb(255, 215, 205));
        }
    }

    fn draw_buttons(&self, cv: &mut Canvas) {
        for (i, b) in self.buttons().iter().enumerate() {
            let danger = matches!(b.action, Action::Quit | Action::MainMenu);
            ui::button(cv, b.rect, &b.label, i == self.cursor, danger);
        }
    }

    fn draw_menu(&self, cv: &mut Canvas) {
        let (_, h) = cv.size();
        // Shade the left side so the maze stays in view beside the menu.
        cv.rect_alpha(0, 0, MENU_X + 300, h, rgb(3, 6, 4), 0.82);
        cv.rect_alpha(MENU_X + 300, 0, 80, h, rgb(3, 6, 4), 0.4);
        let flicker = if (self.time * 19.0).sin() > -0.85 {
            255
        } else {
            150
        };
        let title = rgb(flicker, 245, 155);
        ui::text(cv, MENU_X, h / 2 - 130, "LIMINAL", ui::HERO, title);
        ui::text(cv, MENU_X, h / 2 - 94, "BACKROOMS", ui::HERO, title);
        ui::text(
            cv,
            MENU_X,
            h / 2 - 56,
            "DO NOT COUNT THE TREES",
            ui::SMALL,
            rgb(150, 185, 130),
        );
        self.draw_buttons(cv);
        let dim = rgb(125, 155, 110);
        if let Some(best) = self.store.data.best_escape_secs {
            let msg = format!("FASTEST ESCAPE  {}", clock(best));
            ui::text(cv, MENU_X, h - 56, &msg, ui::SMALL, rgb(130, 235, 150));
        }
        ui::text(
            cv,
            MENU_X,
            h - 34,
            "Headphones strongly recommended.",
            ui::SMALL,
            dim,
        );
    }

    fn draw_settings(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.clear(rgb(10, 16, 22));
        for x in (0..w).step_by(32) {
            cv.rect(x, 0, 1, h, rgb(18, 30, 38));
        }
        for y in (0..h).step_by(32) {
            cv.rect(0, y, w, 1, rgb(18, 30, 38));
        }
        card(cv, 392, h / 2 - 204, 392, "SETTINGS");
        self.draw_buttons(cv);
        ui::center(
            cv,
            w / 2,
            h / 2 + 164,
            "Click / Right: next    Right-click / Left: previous",
            ui::SMALL,
            rgb(135, 165, 125),
        );
    }

    fn draw_loading(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.clear(rgb(4, 7, 5));
        let info = self.chapter_info();
        let top = h / 2 - 130;
        card(cv, 600, top, 260, info.name);
        for (i, line) in info.briefing.iter().enumerate() {
            let y = top + 58 + i as i32 * 20;
            ui::center(cv, w / 2, y, line, ui::SMALL, rgb(200, 215, 190));
        }
        ui::center(
            cv,
            w / 2,
            top + 134,
            info.goal,
            ui::LABEL,
            rgb(245, 225, 95),
        );
        ui::center(
            cv,
            w / 2,
            top + 166,
            info.rule,
            ui::SMALL,
            rgb(255, 120, 105),
        );
        let progress = (self.elapsed / LOADING_SECS).min(1.0);
        let bar = Rect::new(w / 2 - 270, top + 200, 540, 4);
        cv.rect(bar.x, bar.y, bar.w, bar.h, rgb(24, 38, 28));
        let done = (bar.w as f32 * progress) as i32;
        cv.rect(bar.x, bar.y, done, bar.h, rgb(155, 235, 120));
        if progress >= 1.0 {
            let pulse = 175 + (80.0 * (self.time * 4.5).sin().abs()) as u8;
            let msg = "CLICK OR PRESS ANY KEY TO CONTINUE";
            ui::center(cv, w / 2, top + 226, msg, ui::SMALL, rgb(pulse, 255, 155));
        }
    }

    fn draw_note(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.rect_alpha(0, 0, w, h, 0, 0.7);
        let lines = wrap(self.note, 44);
        let height = 92 + lines.len() as i32 * 22;
        let top = h / 2 - height / 2;
        let page = Rect::new(w / 2 - 220, top, 440, height);
        cv.rect(page.x, page.y, page.w, page.h, rgb(196, 186, 160));
        cv.circle(page.x + page.w - 4, page.y + 4, 17, rgb(110, 14, 10));
        cv.circle(page.x + page.w - 24, page.y + 16, 5, rgb(110, 14, 10));
        for (i, line) in lines.iter().enumerate() {
            let y = top + 36 + i as i32 * 22;
            ui::text(cv, page.x + 28, y, line, ui::LABEL, rgb(30, 22, 16));
        }
        ui::center(
            cv,
            w / 2,
            top + height - 30,
            "PRESS ANY KEY",
            ui::SMALL,
            rgb(110, 30, 24),
        );
    }

    fn draw_ending(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.clear(rgb(6, 5, 5));
        let found = self.store.data.notes.count_ones();
        let (title, lines) = if found >= ENOUGH_NOTES {
            ("YOU STAYED BEHIND", ENDING_TRUE)
        } else {
            ("YOU CAME OUT", ENDING_ALONE)
        };
        let top = h / 2 - 150;
        card(cv, 640, top, 340, title);
        for (i, line) in lines.iter().enumerate() {
            let y = top + 60 + i as i32 * 20;
            ui::center(cv, w / 2, y, line, ui::SMALL, rgb(215, 215, 200));
        }
        let stats = format!(
            "TOTAL {}    NOTES {found}/18    DEATHS {}",
            clock(self.store.data.campaign_secs),
            self.store.data.deaths
        );
        ui::center(cv, w / 2, top + 156, &stats, ui::SMALL, rgb(255, 242, 145));
        if self.new_best {
            let msg = "NEW FASTEST ESCAPE";
            ui::center(cv, w / 2, top + 176, msg, ui::SMALL, rgb(150, 230, 160));
        }
        self.draw_buttons(cv);
    }

    fn draw_hud(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        let p = &self.player;
        let (mut stance, color) = if p.crouching {
            ("CROUCHING".to_string(), rgb(120, 235, 165))
        } else if p.sprinting {
            ("SPRINTING".to_string(), rgb(255, 185, 70))
        } else if p.exhausted {
            ("EXHAUSTED".to_string(), rgb(255, 95, 85))
        } else {
            let gait = if p.speed > 0.25 {
                "WALKING"
            } else {
                "STANDING"
            };
            (gait.to_string(), rgb(235, 245, 220))
        };
        if p.holding_breath {
            stance += " [QUIET]";
        }
        cv.rect_alpha(12, 12, 224, 100, 0, 0.6);
        ui::text(cv, 20, 18, &stance, ui::SMALL, color);

        let noise_color = if p.noise > 0.65 {
            rgb(255, 75, 65)
        } else if p.noise > 0.30 {
            rgb(250, 215, 75)
        } else {
            rgb(130, 235, 145)
        };
        let stamina_color = if p.exhausted {
            rgb(255, 85, 75)
        } else {
            rgb(110, 225, 245)
        };
        let battery_color = if p.battery < 0.2 {
            rgb(255, 85, 75)
        } else {
            rgb(255, 242, 145)
        };
        for (y, name, value, color) in [
            (36, "NOISE", p.noise, noise_color),
            (52, "STAMINA", p.stamina, stamina_color),
            (68, "BATTERY", p.battery, battery_color),
        ] {
            ui::text(cv, 20, y, name, ui::SMALL, rgb(190, 205, 185));
            cv.rect(80, y + 4, 100, 5, rgb(34, 46, 40));
            cv.rect(80, y + 4, (100.0 * value).round() as i32, 5, color);
            let percent = format!("{:3}%", (value * 100.0).round());
            ui::text(cv, 188, y, &percent, ui::SMALL, color);
        }
        let carried = format!(
            "[F] LIGHT {}   [G] BOTTLES {}",
            if p.flashlight { "ON" } else { "OFF" },
            self.bottles
        );
        ui::text(cv, 20, 88, &carried, ui::SMALL, rgb(200, 210, 190));

        let (done, all) = self.progress();
        let goal = if done == all {
            "REACH THE GREEN DOOR".to_string()
        } else {
            format!("{} {done}/{all}", self.chapter_info().objective)
        };
        boxed(cv, 12, &goal, rgb(245, 225, 95));

        if let Some((_, kind)) = self.nearby() {
            let prompt = match kind {
                Item::Objective => self.chapter_info().prompt,
                Item::Battery => "[E] TAKE BATTERY",
                Item::Bottle => "[E] TAKE BOTTLE",
                Item::Note => "[E] READ NOTE",
            };
            boxed(cv, h / 2 + 40, prompt, rgb(230, 245, 215));
        }
        if self.hold > 0.0 {
            let part = self.hold / self.chapter_info().hold;
            cv.rect(w / 2 - 60, h / 2 + 72, 120, 6, rgb(40, 10, 8));
            cv.rect(
                w / 2 - 60,
                h / 2 + 72,
                (120.0 * part) as i32,
                6,
                rgb(255, 140, 40),
            );
        }

        let timer = clock(self.run_time);
        let tw = ui::width(&timer, ui::LABEL);
        cv.rect_alpha(w - tw - 28, 12, tw + 16, 26, 0, 0.6);
        ui::text(cv, w - tw - 20, 17, &timer, ui::LABEL, rgb(225, 242, 210));

        cv.circle(w / 2, h / 2, 3, 0);
        cv.circle(w / 2, h / 2, 1, rgb(215, 245, 190));
        if !self.captured {
            boxed(cv, 44, "CLICK TO LOCK MOUSE", rgb(245, 220, 85));
        }
        if self.banner.1 > 0.0 {
            let color = if self.banner.0.contains("FOUND") {
                rgb(255, 80, 70)
            } else {
                rgb(245, 225, 95)
            };
            boxed(cv, h - 66, &self.banner.0, color);
        }
        // The key list is only needed while getting started.
        if self.run_time < 12.0 {
            let controls = "WASD move  Shift run  C crouch  Alt breath  E use  G throw  F light";
            ui::center(cv, w / 2, h - 24, controls, ui::SMALL, rgb(190, 210, 175));
        }
    }

    fn draw_death(&self, cv: &mut Canvas) {
        let elapsed = self.elapsed;
        let progress = (elapsed / DEATH_SECS).min(1.0);
        let done = elapsed >= DEATH_SECS;
        let (cw, ch) = cv.size();
        let (w, h) = (cw as f32, ch as f32);
        // Its face fills the screen before anything else.
        if elapsed < 1.1 {
            face(cv, self.entity.kind, self.time, 0.7 + elapsed * 0.7);
            return;
        }
        let mut rng = fastrand::Rng::with_seed(66609);
        let mut range = move |a: f32, b: f32| a + rng.f32() * (b - a);

        let flash = (70.0 + 80.0 * (elapsed * 9.5).sin().abs() + progress * 40.0).min(170.0);
        let flash = if done { 130.0 } else { flash };
        cv.rect_alpha(0, 0, cw, ch, rgb(95, 0, 0), flash / 255.0);

        for _ in 0..14 {
            let (cx, cy) = (range(0.10, 0.90) * w, range(0.10, 0.90) * h);
            let (angle, delay) = (range(-0.85, 0.85), range(0.35, 1.35));
            if elapsed < delay {
                continue;
            }
            let len = h * 0.19 * ((elapsed - delay) * 4.5).min(1.0);
            let (dx, dy) = (angle.cos() * len, angle.sin() * len);
            for claw in [-18.0, 0.0, 18.0] {
                let (ox, oy) = (-angle.sin() * claw, angle.cos() * claw);
                let a = (cx - dx + ox, cy - dy + oy);
                let b = (cx + dx + ox, cy + dy + oy);
                slash(cv, a, b, 9.0, rgb(18, 0, 0));
                slash(cv, a, b, 4.0, rgb(215, 12, 12));
            }
        }
        for _ in 0..65 {
            let (x, y) = (range(0.04, 0.96) * w, range(0.04, 0.96) * h);
            let (max_r, delay) = (range(3.0, 17.0), range(0.15, 2.4));
            let spray: [(f32, f32, f32); 5] =
                std::array::from_fn(|_| (range(-2.6, 2.6), range(-2.6, 2.6), range(0.12, 0.5)));
            if elapsed < delay {
                continue;
            }
            let r = max_r * (0.4 + 0.6 * ((elapsed - delay) * 5.0).min(1.0));
            let y = y + (elapsed - delay) * 14.0;
            cv.circle(x as i32, y as i32, r as i32, rgb(125, 4, 4));
            for (ox, oy, size) in spray {
                let dot = ((r * size) as i32).max(1);
                let at = ((x + ox * r) as i32, (y + oy * r) as i32);
                cv.circle(at.0, at.1, dot, rgb(140, 8, 8));
            }
        }
        for _ in 0..42 {
            let (x, speed) = (range(0.02, 0.98) * w, range(0.35, 1.15));
            let (sw, delay) = (range(4.0, 13.0) as i32, range(0.0, 0.45));
            if elapsed < delay {
                continue;
            }
            // Curtains stop at uneven depths so the scene stays visible.
            let limit = h * speed * 0.55;
            let drip = ((elapsed - delay) * h * speed * 0.4).min(limit) as i32;
            cv.rect(x as i32 - sw / 2, 0, sw, drip, rgb(110, 2, 2));
            cv.circle(x as i32, drip, sw / 2 + 2, rgb(150, 8, 8));
        }

        let border = (h * (0.05 + 0.12 * progress)) as i32;
        let dark = rgb(8, 0, 0);
        let alpha = (190.0 + 60.0 * progress) / 255.0;
        cv.rect_alpha(0, 0, cw, border, dark, alpha);
        cv.rect_alpha(0, ch - border, cw, border, dark, alpha);
        cv.rect_alpha(0, border, border, ch - 2 * border, dark, alpha);
        cv.rect_alpha(cw - border, border, border, ch - 2 * border, dark, alpha);

        let msg = match (self.entity.kind, elapsed < 2.8) {
            (Kind::Listener, true) => "IT IS EATING YOUR VOICE FIRST",
            (Kind::Listener, false) => "YOU WERE SO LOUD.",
            (Kind::Nurse, true) => "SHE TAKES YOUR EYELIDS",
            (Kind::Nurse, false) => "NOW YOU WILL NEVER LOOK AWAY.",
            (Kind::Mother, true) => "SHE FOLDS YOU INTO HERSELF",
            (Kind::Mother, false) => "YOU ARE ALREADY FORGETTING YOUR NAME.",
            (Kind::Drowned, true) => "IT PULLS YOU UNDER",
            (Kind::Drowned, false) => "THE WATER KEEPS YOUR SHAPE.",
            (Kind::Echo, true) => "IT STEPS INTO YOU",
            (Kind::Echo, false) => "IT WALKS ON. YOU DO NOT.",
            (Kind::Moth, true) => "IT FOLDS ITS WINGS AROUND THE LIGHT",
            (Kind::Moth, false) => "THE LAMP GOES OUT.",
        };
        // Every third tick is blanked, so the caption flickers.
        if !((elapsed * 14.0) as u32).is_multiple_of(3) || progress > 0.85 {
            let (jx, jy) = if done {
                (0, 0)
            } else {
                (fastrand::i32(-5..=5), fastrand::i32(-4..=4))
            };
            let width = ui::width(msg, ui::LABEL) + 24;
            let y = (h * 0.20) as i32;
            cv.rect_alpha(cw / 2 - width / 2, y - 6, width, 28, 0, 0.75);
            ui::center(cv, cw / 2 + jx, y + jy, msg, ui::LABEL, rgb(255, 65, 60));
        }

        if done {
            let panel = Rect::new(cw / 2 - 150, ch / 2 - 62, 300, 144);
            ui::panel(cv, panel, rgb(14, 2, 2), 0.95, rgb(235, 35, 35), 2);
            let title = rgb(255, 55, 50);
            ui::center(cv, cw / 2, panel.y + 18, "YOU DIED", ui::TITLE, title);
            self.draw_buttons(cv);
        }
    }

    fn draw_escaped(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.clear(rgb(8, 6, 6));
        let top = h / 2 - 140;
        card(cv, 440, top, 290, "THE DOOR OPENS DOWNWARD");
        let (done, all) = self.progress();
        let found = self.store.data.notes >> (self.chapter * 3) & 7;
        for (i, (name, value)) in [
            ("TIME", clock(self.run_time)),
            (self.chapter_info().objective, format!("{done}/{all}")),
            ("NOTES FOUND", format!("{}/3", found.count_ones())),
            ("TIMES SPOTTED", self.spotted.to_string()),
            ("TOTAL DEATHS", self.store.data.deaths.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let y = top + 58 + i as i32 * 22;
            ui::text(cv, w / 2 - 130, y, name, ui::LABEL, rgb(170, 190, 160));
            let x = w / 2 + 130 - ui::width(&value, ui::LABEL);
            ui::text(cv, x, y, &value, ui::LABEL, rgb(255, 242, 145));
        }
        self.draw_buttons(cv);
    }

    pub const SCENES: [&'static str; 27] = [
        "menu",
        "settings",
        "intro",
        "walk",
        "watcher",
        "door",
        "loading",
        "game",
        "entity",
        "hunt",
        "pause",
        "death",
        "gameover",
        "escaped",
        "baths",
        "drowned",
        "ward",
        "nurse",
        "archive",
        "echo",
        "nest",
        "mother",
        "roots",
        "moth",
        "note",
        "ending",
        "jumpscare",
    ];

    /// Jumps to a named moment, for screenshots.
    pub fn stage(&mut self, name: &str) -> Result<(), String> {
        let story = |app: &mut App, stage, timer| {
            app.screen = Screen::Story;
            app.story.stage = stage;
            app.story.timer = timer;
        };
        let encounter = |app: &mut App| {
            app.enter_game();
            app.banner.1 = 0.0;
            app.captured = true;
            // Somewhere with a clear view two cells to the east.
            let spot = (1..app.level.rows - 1)
                .flat_map(|r| (1..app.level.cols - 3).map(move |c| (c, r)))
                .find(|&(c, r)| (0..3).all(|i| app.level.walkable(c + i, r)))
                .unwrap_or((1, 1));
            app.player.pos = app.level.cell_to_world(spot);
            app.player.yaw = FRAC_PI_2;
            app.entity.pos = (app.player.pos.0 + 4.6, app.player.pos.1);
            app.entity.yaw = -FRAC_PI_2;
            app.entity.dread = 0.4;
        };
        match name {
            "menu" => {}
            "settings" => self.show(Screen::Settings),
            "intro" => story(self, Stage::Words, 2.2),
            "walk" => story(self, Stage::Walk, 8.6),
            "watcher" => story(self, Stage::Watcher, 3.4),
            "door" => story(self, Stage::Door, 7.4),
            "loading" => {
                self.screen = Screen::Loading;
                self.elapsed = LOADING_SECS;
            }
            "game" => {
                self.enter_game();
                self.captured = true;
                self.entity.pos = self.level.entity_spawn;
            }
            "entity" => encounter(self),
            "hunt" => {
                encounter(self);
                self.entity.state = crate::entity::State::Hunt;
                self.entity.dread = 0.9;
                self.banner = ("IT FOUND YOU. RUN.".into(), 2.0);
            }
            "pause" => {
                encounter(self);
                self.screen = Screen::Paused;
            }
            "death" | "gameover" => {
                encounter(self);
                self.entity.pos.0 = self.player.pos.0 + 2.0;
                self.screen = Screen::Death;
                self.elapsed = if name == "death" { 1.3 } else { DEATH_SECS };
            }
            "baths" | "ward" | "archive" | "nest" | "roots" => {
                let names = ["baths", "ward", "archive", "nest", "roots"];
                let index = names.iter().position(|&n| n == name).unwrap_or(0);
                self.load_chapter(index + 1);
                self.enter_game();
                self.captured = true;
            }
            "drowned" | "nurse" | "echo" | "mother" | "moth" => {
                let names = ["drowned", "nurse", "echo", "mother", "moth"];
                let index = names.iter().position(|&n| n == name).unwrap_or(0);
                self.load_chapter(index + 1);
                encounter(self);
                // The Echo has to have been born to be looked at.
                self.entity.force_present();
            }
            "note" => {
                encounter(self);
                self.note = CHAPTERS[0].notes[0];
                self.screen = Screen::Note;
            }
            "ending" => {
                self.load_chapter(CHAPTERS.len() - 1);
                self.screen = Screen::Ending;
                self.store.data.notes = 0x3FFFF;
                self.store.data.campaign_secs = 903.0;
            }
            "jumpscare" => {
                encounter(self);
                self.screen = Screen::Death;
                self.elapsed = 0.6;
            }
            "escaped" => {
                self.screen = Screen::Escaped;
                self.run_time = 137.0;
                self.taken = vec![true; self.level.items.len()];
            }
            other => {
                return Err(format!(
                    "unknown scene '{other}' (choose from: {})",
                    Self::SCENES.join(", ")
                ))
            }
        }
        Ok(())
    }
}

fn clock(secs: f32) -> String {
    let tenths = (secs * 10.0) as u32;
    format!(
        "{:02}:{:02}.{}",
        tenths / 600,
        tenths / 10 % 60,
        tenths % 10
    )
}

/// A centred dialog with its heading.
fn card(cv: &mut Canvas, width: i32, top: i32, height: i32, title: &str) {
    let (w, _) = cv.size();
    let r = Rect::new(w / 2 - width / 2, top, width, height);
    ui::panel(cv, r, rgb(8, 13, 10), 0.94, rgb(130, 190, 100), 1);
    ui::center(cv, w / 2, top + 16, title, ui::TITLE, rgb(235, 248, 175));
}

fn boxed(cv: &mut Canvas, y: i32, msg: &str, color: u32) {
    let (w, _) = cv.size();
    let width = ui::width(msg, ui::SMALL) + 24;
    let r = Rect::new(w / 2 - width / 2, y, width, 26);
    ui::panel(cv, r, rgb(8, 10, 8), 0.85, color, 1);
    ui::center(cv, w / 2, y + 6, msg, ui::SMALL, color);
}

fn slash(cv: &mut Canvas, a: (f32, f32), b: (f32, f32), width: f32, color: u32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy).max(1.0);
    let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
    let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    // Tapered toward both ends like a claw mark.
    cv.poly(
        &[
            (a.0 as i32, a.1 as i32),
            ((mid.0 + nx) as i32, (mid.1 + ny) as i32),
            (b.0 as i32, b.1 as i32),
            ((mid.0 - nx) as i32, (mid.1 - ny) as i32),
        ],
        color,
    );
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("starts with one line");
        if !line.is_empty() && line.len() + word.len() >= width {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// A monster's face, pushed right up against the screen. `zoom` 1 fills it.
fn face(cv: &mut Canvas, kind: Kind, time: f32, zoom: f32) {
    let (w, h) = cv.size();
    let unit = h as f32 / 100.0 * zoom;
    let shake = (
        ((time * 71.0).sin() * 1.6 * unit) as i32,
        ((time * 89.0).cos() * 1.3 * unit) as i32,
    );
    let at = |x: f32, y: f32| {
        (
            w / 2 + (x * unit) as i32 + shake.0,
            h / 2 + (y * unit) as i32 + shake.1,
        )
    };
    let size = |r: f32| (r * unit) as i32;
    let oval = |cv: &mut Canvas, x: f32, y: f32, rx: f32, ry: f32, color: u32| {
        let points: Vec<(i32, i32)> = (0..28)
            .map(|i| {
                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                // Ragged, not round.
                let k = 1.0 + 0.07 * (i as f32 * 7.3).sin();
                at(x + a.cos() * rx * k, y + a.sin() * ry * k)
            })
            .collect();
        cv.poly(&points, color);
    };
    cv.rect_alpha(0, 0, w, h, rgb(10, 0, 0), 0.82);
    let (skin, raw, bone, black) = match kind {
        Kind::Listener => (rgb(120, 82, 66), rgb(140, 8, 6), rgb(222, 205, 165), 0),
        Kind::Nurse => (rgb(176, 184, 168), rgb(130, 6, 6), rgb(225, 225, 205), 0),
        Kind::Mother => (rgb(170, 92, 76), rgb(150, 4, 4), rgb(232, 214, 170), 0),
        Kind::Drowned => (rgb(96, 128, 134), rgb(26, 50, 56), rgb(190, 200, 180), 0),
        Kind::Echo => (rgb(150, 136, 124), rgb(90, 10, 10), rgb(225, 218, 200), 0),
        Kind::Moth => (rgb(96, 80, 60), rgb(40, 26, 16), rgb(214, 190, 140), 0),
    };
    oval(cv, 0.0, 0.0, 36.0, 48.0, skin);
    // Teeth ringing an open mouth.
    let teeth = |cv: &mut Canvas, y: f32, rx: f32, ry: f32| {
        oval(cv, 0.0, y, rx + 2.0, ry + 2.0, raw);
        oval(cv, 0.0, y, rx, ry, black);
        for i in 0..13 {
            let x = -rx * 0.92 + i as f32 * rx * 0.153;
            let edge = ry * (1.0 - (x / rx).powi(2)).max(0.0).sqrt();
            let long = 3.0 + (i as f32 * 5.1).sin().abs() * 5.0;
            for (from, to) in [(y - edge, y - edge + long), (y + edge, y + edge - long)] {
                cv.poly(&[at(x - 1.3, from), at(x + 1.3, from), at(x, to)], bone);
            }
        }
    };
    match kind {
        Kind::Listener => {
            for side in [-1.0f32, 1.0] {
                oval(cv, side * 46.0, -16.0, 13.0, 28.0, skin);
                oval(cv, side * 45.0, -16.0, 6.0, 17.0, raw);
                // Skin grown over where the eyes were, stitched shut.
                for i in 0..6 {
                    let x = side * (8.0 + i as f32 * 3.4);
                    let (a, b) = (at(x, -24.0), at(x + 1.0, -17.0));
                    cv.line(a.0, a.1, b.0, b.1, black);
                }
                let (a, b) = (at(side * 7.0, -20.0), at(side * 28.0, -21.0));
                cv.line(a.0, a.1, b.0, b.1, raw);
            }
            teeth(cv, 17.0, 27.0, 25.0);
        }
        Kind::Nurse => {
            for i in 0..5 {
                let y = -42.0 + i as f32 * 9.0;
                let (a, b) = (at(-34.0, y), at(34.0, y + 5.0));
                cv.line(a.0, a.1, b.0, b.1, rgb(90, 95, 85));
            }
            oval(cv, 14.0, -14.0, 13.0, 10.0, rgb(235, 232, 215));
            let (x, y) = at(14.0, -14.0);
            cv.circle(x, y, size(2.2), black);
            oval(cv, -15.0, -13.0, 10.0, 7.0, black);
            for dx in [-20.0, -15.0, -11.0, 18.0] {
                cv.poly(&[at(dx, -9.0), at(dx + 2.0, -9.0), at(dx + 1.0, 22.0)], raw);
            }
            teeth(cv, 24.0, 17.0, 9.0);
        }
        Kind::Drowned => {
            for side in [-1.0f32, 1.0] {
                oval(cv, side * 15.0, -15.0, 10.0, 8.0, rgb(214, 232, 226));
            }
            for i in 0..11 {
                let x = -34.0 + i as f32 * 6.8;
                let long = 10.0 + (i as f32 * 2.7).sin().abs() * 40.0;
                cv.poly(
                    &[at(x, -46.0), at(x + 2.4, -46.0), at(x + 1.0, -46.0 + long)],
                    rgb(10, 34, 22),
                );
            }
            oval(cv, 0.0, 22.0, 13.0, 20.0, black);
        }
        Kind::Echo => {
            // No face at all, only a mouth opening where one should be.
            for side in [-1.0f32, 1.0] {
                let (a, b) = (at(side * 8.0, -14.0), at(side * 24.0, -15.0));
                cv.line(a.0, a.1, b.0, b.1, raw);
            }
            oval(
                cv,
                0.0,
                14.0,
                5.0 + (time * 3.0).sin().abs() * 3.0,
                30.0,
                black,
            );
        }
        Kind::Moth => {
            for side in [-1.0f32, 1.0] {
                oval(cv, side * 20.0, -12.0, 17.0, 20.0, rgb(30, 14, 6));
                for i in 0..14 {
                    let a = i as f32 * 2.4;
                    let r = (i as f32 / 14.0).sqrt() * 14.0;
                    let (x, y) = at(side * 20.0 + a.cos() * r, -12.0 + a.sin() * r);
                    cv.circle(x, y, size(1.1), rgb(255, 180, 40));
                }
                cv.poly(
                    &[
                        at(side * 4.0, 14.0),
                        at(side * 18.0, 30.0),
                        at(side * 2.0, 44.0),
                        at(side * 9.0, 30.0),
                    ],
                    bone,
                );
                let (a, b) = (at(side * 8.0, -34.0), at(side * 48.0, -62.0));
                cv.line(a.0, a.1, b.0, b.1, bone);
            }
            teeth(cv, 24.0, 7.0, 6.0);
        }
        Kind::Mother => {
            for (x, y, r) in [
                (-18.0, -24.0, 8.0),
                (14.0, -28.0, 6.0),
                (-3.0, -12.0, 5.0),
                (24.0, -10.0, 7.0),
                (-28.0, -5.0, 4.5),
                (6.0, -38.0, 4.0),
                (-12.0, -40.0, 3.0),
            ] {
                oval(cv, x, y, r, r * 0.8, rgb(245, 205, 90));
                let (cx, cy) = at(x, y);
                cv.circle(cx, cy, size(r * 0.34), black);
            }
            teeth(cv, 20.0, 29.0, 19.0);
        }
    }
}
