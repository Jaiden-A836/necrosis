//! Screens, menus and input. The run itself lives in `game`.

mod draw;
mod stage;

use crate::audio::{Audio, Frame, Mode, Sfx};
use crate::game::{self, Commands, Game, Out};
use crate::gfx::Key;
use crate::inventory::Item;
use crate::save::{Store, SENS_DEFAULT, TRACKS, VERSION};
use crate::story::Ending;
use crate::ui::Rect;
use crate::{HEIGHT, WIDTH};

/// Seconds after dying before the choices appear.
pub const DEATH_SECS: f32 = 2.5;
/// Seconds a chapter card stays up if nothing is pressed.
const CARD_SECS: f32 = 9.0;
pub const CASE_COLUMNS: usize = 4;

#[derive(Default)]
pub struct Input {
    pub down: Vec<Key>,
    pub pressed: Vec<Key>,
    /// Cursor position in canvas pixels.
    pub mouse: Option<(i32, i32)>,
    /// A button was pressed this frame.
    pub left: bool,
    pub right: bool,
    pub held_left: bool,
    pub held_right: bool,
    /// Relative mouse motion while captured, in pixels.
    pub look: (f32, f32),
    pub focus_lost: bool,
    /// Another window has the keyboard.
    pub background: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Menu,
    Difficulty,
    Card,
    Playing,
    Paused,
    Case,
    Box,
    Safe,
    File,
    Settings,
    Death,
    Ending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    NewGame,
    Standard,
    Assisted,
    Resume,
    Reload,
    OpenSettings,
    MainMenu,
    Quit,
    Back,
    Mute,
    Volume,
    Track,
    Sensitivity,
    Fov,
    Retro,
    Brightness,
    HeadBob,
    Gore,
    Subtitles,
    Fullscreen,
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
    pub game: Game,
    pub audio: Audio,
    pub time: f32,
    /// Seconds on the present screen.
    pub elapsed: f32,
    dial: [u8; 3],
    cursor: usize,
    /// Slot marked to be combined with the next one chosen.
    combining: Option<usize>,
    /// In the item box: whether the cursor is on the stored side.
    stored_side: bool,
    file: usize,
    ending: Ending,
    /// Seconds the chapter goal stays on screen.
    goal_time: f32,
    last_mouse: Option<(i32, i32)>,
    /// A run is in progress and can be resumed from the main menu.
    run_active: bool,
    /// The window has grabbed the mouse.
    pub captured: bool,
    pub quit: bool,
}

/// The empty corridor behind the main menu.
fn backdrop() -> Game {
    let mut g = Game::enter(&game::fresh(false));
    g.scene = None;
    g.enemies.clear();
    g.items.clear();
    g.hands = false;
    g
}

impl App {
    pub fn new(store: Store, _seed: u64) -> Self {
        let mut audio = Audio::silent();
        audio.apply(&store.data.settings);
        audio.set_mode(Mode::Menu);
        App {
            screen: Screen::Menu,
            view: (WIDTH as i32, HEIGHT as i32),
            settings_return: Screen::Menu,
            store,
            game: backdrop(),
            audio,
            time: 0.0,
            elapsed: 0.0,
            cursor: 0,
            dial: [0; 3],
            combining: None,
            stored_side: false,
            file: 0,
            ending: Ending::Burn,
            goal_time: 0.0,
            last_mouse: None,
            run_active: false,
            captured: false,
            quit: false,
        }
    }

    /// Whether the window should hold the mouse for looking around.
    pub fn wants_capture(&self) -> bool {
        self.screen == Screen::Playing
            && self.game.scene.as_ref().is_none_or(|s| s.choice.is_none())
    }

    pub fn fullscreen(&self) -> bool {
        self.store.data.settings.fullscreen
    }

    /// The window entered or left full screen on its own.
    pub fn set_fullscreen(&mut self, on: bool) {
        self.store.data.settings.fullscreen = on;
        self.store.write();
    }

    fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.cursor = 0;
        self.elapsed = 0.0;
        self.combining = None;
        self.stored_side = false;
        match screen {
            Screen::Menu | Screen::Difficulty => self.audio.set_mode(Mode::Menu),
            Screen::Playing => self.audio.set_mode(if self.game.prologue {
                Mode::Woods
            } else {
                Mode::Game
            }),
            Screen::Death => self.audio.set_mode(Mode::Death),
            Screen::Ending => self.audio.set_mode(Mode::Ending),
            Screen::Card => self.audio.set_mode(Mode::Silent),
            _ => {}
        }
    }

    fn start(&mut self, game: Game) {
        self.game = game;
        self.run_active = true;
        self.goal_time = 7.0;
        let place = if self.game.prologue {
            0
        } else {
            self.game.chapter
        };
        self.audio.set_level(place, 1);
    }

    fn continue_run(&mut self) {
        if self.run_active {
            self.show(Screen::Playing);
            return;
        }
        let Some(c) = self.store.data.checkpoint.clone() else {
            return;
        };
        let fresh_chapter = c.pos == (0.0, 0.0);
        self.start(Game::load(&c));
        self.show(if fresh_chapter {
            Screen::Card
        } else {
            Screen::Playing
        });
    }

    /// Back to the last save, or the start of the chapter.
    fn reload(&mut self) {
        self.run_active = false;
        match self.store.data.checkpoint.clone() {
            Some(c) => {
                self.start(Game::load(&c));
                self.show(Screen::Playing);
            }
            None => {
                let assisted = self.game.assisted;
                self.start(Game::prologue(assisted));
                self.show(Screen::Playing);
            }
        }
    }

    fn keep(&mut self, checkpoint: crate::save::Checkpoint) {
        self.store.data.version = VERSION;
        self.store.data.checkpoint = Some(checkpoint);
        self.store.write();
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
                let mut items = Vec::new();
                if self.run_active || self.store.data.checkpoint.is_some() {
                    items.push((Continue, "CONTINUE".to_string()));
                }
                items.push((NewGame, "NEW GAME".into()));
                items.push((OpenSettings, "SETTINGS".into()));
                items.push((Quit, "QUIT".into()));
                column(items, w / 12, h * 3 / 5, 260)
            }
            Screen::Difficulty => centred(
                vec![
                    (Standard, "STANDARD".into()),
                    (Assisted, "ASSISTED".into()),
                    (Back, "BACK".into()),
                ],
                h / 2 - 20,
                260,
            ),
            Screen::Paused => centred(
                vec![
                    (Resume, "RESUME".into()),
                    (Reload, "LOAD LAST SAVE".into()),
                    (OpenSettings, "SETTINGS".into()),
                    (MainMenu, "MAIN MENU".into()),
                    (Quit, "QUIT".into()),
                ],
                h / 2 - 70,
                260,
            ),
            Screen::Settings => centred(
                vec![
                    (Mute, format!("SOUND: {}", on(!s.muted))),
                    (Volume, format!("VOLUME: {}%", (s.volume * 100.0).round())),
                    (Track, format!("MUSIC: {}", TRACKS[s.track])),
                    (
                        Sensitivity,
                        format!(
                            "MOUSE SPEED: {}%",
                            (s.sensitivity / SENS_DEFAULT * 100.0).round()
                        ),
                    ),
                    (Fov, format!("FIELD OF VIEW: {}", s.fov)),
                    (
                        Retro,
                        format!("RETRO FILTER: {}", crate::save::RETRO_OPTIONS[s.retro].1),
                    ),
                    (
                        Brightness,
                        format!("BRIGHTNESS: {}%", (s.brightness * 100.0).round()),
                    ),
                    (HeadBob, format!("HEAD MOVEMENT: {}", on(s.head_bob))),
                    (
                        Gore,
                        format!("GORE: {}", if s.gore { "FULL" } else { "REDUCED" }),
                    ),
                    (
                        Subtitles,
                        format!(
                            "SUBTITLES: {}",
                            if s.big_subtitles { "LARGE" } else { "NORMAL" }
                        ),
                    ),
                    (Fullscreen, format!("FULLSCREEN: {}", on(s.fullscreen))),
                    (Back, "BACK".into()),
                ],
                h / 2 - 204,
                380,
            ),
            Screen::Death if self.elapsed >= DEATH_SECS => centred(
                vec![(Reload, "TRY AGAIN".into()), (MainMenu, "MAIN MENU".into())],
                h / 2 + 30,
                260,
            ),
            Screen::Ending if self.elapsed >= 4.0 => {
                centred(vec![(MainMenu, "MAIN MENU".into())], h - 80, 260)
            }
            _ => Vec::new(),
        }
    }

    fn activate(&mut self, action: Action, up: bool) {
        use Action::*;
        self.audio.play(Sfx::Click, 0.7);
        let settings = &mut self.store.data.settings;
        match action {
            Continue => self.continue_run(),
            NewGame => self.show(Screen::Difficulty),
            Standard | Assisted => {
                self.store.data.checkpoint = None;
                self.store.write();
                self.start(Game::prologue(action == Assisted));
                self.show(Screen::Playing);
            }
            Resume => self.show(Screen::Playing),
            Reload => self.reload(),
            OpenSettings => {
                self.settings_return = self.screen;
                self.show(Screen::Settings);
            }
            MainMenu => {
                if matches!(self.screen, Screen::Death | Screen::Ending) {
                    self.run_active = false;
                }
                if !self.run_active {
                    self.game = backdrop();
                }
                self.show(Screen::Menu);
            }
            Quit => self.quit = true,
            Back => {
                let to = if self.screen == Screen::Settings {
                    self.store.write();
                    self.settings_return
                } else {
                    Screen::Menu
                };
                self.show(to);
            }
            Mute => settings.muted = !settings.muted,
            Volume => settings.step_volume(up),
            Track => settings.step_track(up),
            Sensitivity => settings.step_sensitivity(up),
            Fov => settings.step_fov(up),
            Retro => settings.step_retro(up),
            Brightness => settings.step_brightness(up),
            HeadBob => settings.head_bob = !settings.head_bob,
            Gore => settings.gore = !settings.gore,
            Subtitles => settings.big_subtitles = !settings.big_subtitles,
            Fullscreen => settings.fullscreen = !settings.fullscreen,
        }
        self.audio.apply(&self.store.data.settings);
    }

    fn menu_input(&mut self, input: &Input) {
        let buttons = self.buttons();
        if buttons.is_empty() {
            return;
        }
        let n = buttons.len();
        self.cursor = self.cursor.min(n - 1);
        let hit = |k: Key| input.pressed.contains(&k);
        if hit(Key::Up) || hit(Key::W) {
            self.cursor = (self.cursor + n - 1) % n;
            self.audio.play(Sfx::Click, 0.4);
        }
        if hit(Key::Down) || hit(Key::S) {
            self.cursor = (self.cursor + 1) % n;
            self.audio.play(Sfx::Click, 0.4);
        }
        let moved = input.mouse != self.last_mouse;
        let over = input
            .mouse
            .and_then(|(x, y)| buttons.iter().position(|b| b.rect.contains(x, y)));
        if let Some(i) = over {
            if moved || input.left || input.right {
                self.cursor = i;
            }
        }
        let chosen = buttons[self.cursor].action;
        if hit(Key::Enter) || hit(Key::Space) || (input.left && over.is_some()) {
            self.activate(chosen, true);
        } else if self.screen == Screen::Settings {
            if hit(Key::Right) || hit(Key::D) {
                self.activate(chosen, true);
            } else if hit(Key::Left) || hit(Key::A) || (input.right && over.is_some()) {
                self.activate(chosen, false);
            }
        }
    }

    /// Where the two answers to a question are drawn.
    pub fn choice_rects(&self) -> [Rect; 2] {
        let (w, h) = self.view;
        let width = (w / 3).min(360);
        [
            Rect::new(w / 2 - width - 12, h * 2 / 3, width, 44),
            Rect::new(w / 2 + 12, h * 2 / 3, width, 44),
        ]
    }

    fn commands(&mut self, input: &Input) -> Commands {
        let hit = |k: Key| input.pressed.contains(&k);
        let down = |k: Key| input.down.contains(&k);
        let axis =
            |pos: Key, neg: Key| f32::from(u8::from(down(pos))) - f32::from(u8::from(down(neg)));
        let s = &self.store.data.settings;
        let slow = if self.game.player.aiming { 0.6 } else { 1.0 };
        let turn = (
            input.look.0 * s.sensitivity * slow,
            -input.look.1 * s.sensitivity * slow,
        );
        let keys = (
            axis(Key::Right, Key::Left) * 2.2 / 60.0,
            axis(Key::Up, Key::Down) * 1.6 / 60.0,
        );
        let choosing = self.game.scene.as_ref().is_some_and(|s| s.choice.is_some());
        let answer = choosing
            .then(|| {
                let rects = self.choice_rects();
                let clicked = input
                    .mouse
                    .filter(|_| input.left)
                    .and_then(|(x, y)| rects.iter().position(|r| r.contains(x, y)));
                clicked
                    .or_else(|| hit(Key::Key1).then_some(0))
                    .or_else(|| hit(Key::Key2).then_some(1))
            })
            .flatten();
        let weapon = [Key::Key1, Key::Key2, Key::Key3, Key::Key4, Key::Key5]
            .iter()
            .position(|&k| hit(k));
        Commands {
            forward: axis(Key::W, Key::S),
            strafe: axis(Key::D, Key::A),
            run: down(Key::LeftShift) || down(Key::RightShift),
            crouch: down(Key::LeftCtrl) || down(Key::RightCtrl),
            aim: input.held_right || down(Key::LeftAlt),
            turn: (turn.0 + keys.0, turn.1 + keys.1),
            fire: input.left || hit(Key::Space),
            knife: hit(Key::X),
            firing: input.held_left || down(Key::Space),
            reload: hit(Key::R),
            interact: hit(Key::E),
            flashlight: hit(Key::F),
            crouch_toggle: hit(Key::C),
            quick_turn: hit(Key::Q),
            weapon,
            firebomb: hit(Key::G),
            flash: hit(Key::H),
            heal: hit(Key::V),
            answer,
            skip: hit(Key::Tab),
            advance: !choosing && (hit(Key::Space) || hit(Key::Enter) || hit(Key::E) || input.left),
        }
    }

    /// Acts on what the run asked for.
    fn outcomes(&mut self) {
        for out in std::mem::take(&mut self.game.out) {
            match out {
                Out::Sfx(s, v) => self.audio.play(s, v),
                Out::Cry(voice, v) => self.audio.cry(voice, v),
                Out::ReadFile(i) => {
                    self.file = i;
                    self.show(Screen::File);
                }
                Out::OpenBox => self.show(Screen::Box),
                Out::OpenSafe => {
                    self.dial = [0; 3];
                    self.show(Screen::Safe);
                }
                Out::Save => {
                    let c = self.game.checkpoint();
                    self.keep(c);
                }
                Out::Died => {
                    self.store.data.deaths += 1;
                    self.store.write();
                    self.show(Screen::Death);
                }
                Out::ChapterDone => {
                    let next = self.game.next_chapter();
                    self.keep(next.clone());
                    self.start(Game::enter(&next));
                    self.show(Screen::Card);
                }
                Out::Ended(ending) => {
                    self.ending = ending;
                    self.store.data.endings |= 1 << ending as u32;
                    self.store.data.checkpoint = None;
                    self.store.write();
                    self.run_active = false;
                    self.show(Screen::Ending);
                }
            }
        }
    }

    fn case_len(&self) -> usize {
        if self.stored_side {
            self.game.inventory.stored.len()
        } else {
            self.game.inventory.slots.len()
        }
    }

    /// Where each slot of the case is drawn.
    pub fn slot_rects(&self) -> Vec<Rect> {
        let (w, h) = self.view;
        let size = (h / 6).min(w / 11);
        let left = if self.screen == Screen::Box {
            w / 2 - size * CASE_COLUMNS as i32 - 30
        } else {
            w / 2 - size * CASE_COLUMNS as i32 / 2
        };
        (0..self.game.inventory.slots.len())
            .map(|i| {
                let (c, r) = ((i % CASE_COLUMNS) as i32, (i / CASE_COLUMNS) as i32);
                Rect::new(left + c * size, h / 5 + r * size, size - 6, size - 6)
            })
            .collect()
    }

    /// Rows of the item box.
    pub fn stored_rects(&self) -> Vec<Rect> {
        let (w, h) = self.view;
        (0..self.game.inventory.stored.len())
            .map(|i| Rect::new(w / 2 + 30, h / 5 + i as i32 * 24, w / 3, 22))
            .collect()
    }

    /// The slot under the cursor.
    pub fn selected(&self) -> Option<(Item, u32)> {
        let slot = if self.stored_side {
            self.game.inventory.stored.get(self.cursor).copied()
        } else {
            self.game
                .inventory
                .slots
                .get(self.cursor)
                .copied()
                .flatten()
        };
        slot.map(|s| (s.item, s.count))
    }

    /// Three dials: left and right choose one, up and down turn it.
    fn safe_input(&mut self, input: &Input) {
        let hit = |k: Key| input.pressed.contains(&k);
        if hit(Key::Escape) || hit(Key::Tab) {
            self.show(Screen::Playing);
            return;
        }
        if hit(Key::Left) || hit(Key::A) {
            self.cursor = (self.cursor + 2) % 3;
        }
        if hit(Key::Right) || hit(Key::D) {
            self.cursor = (self.cursor + 1) % 3;
        }
        let turn = if hit(Key::Up) || hit(Key::W) {
            1
        } else if hit(Key::Down) || hit(Key::S) {
            9
        } else {
            0
        };
        if turn > 0 {
            let d = &mut self.dial[self.cursor.min(2)];
            *d = (*d + turn) % 10;
            self.audio.play(Sfx::Click, 0.6);
        }
        if (hit(Key::Enter) || hit(Key::E)) && self.elapsed > 0.2 && self.game.try_safe(self.dial) {
            self.show(Screen::Playing);
        }
    }

    fn case_input(&mut self, input: &Input) {
        let hit = |k: Key| input.pressed.contains(&k);
        if hit(Key::Escape) || hit(Key::Tab) {
            self.show(Screen::Playing);
            return;
        }
        let boxed = self.screen == Screen::Box;
        let n = self.case_len().max(1);
        let before = self.cursor;
        let row = if self.stored_side { 1 } else { CASE_COLUMNS };
        if hit(Key::Right) || hit(Key::D) {
            if boxed
                && !self.stored_side
                && (self.cursor % CASE_COLUMNS == CASE_COLUMNS - 1 || self.cursor + 1 >= n)
            {
                self.stored_side = !self.game.inventory.stored.is_empty();
                self.cursor = 0;
            } else if !self.stored_side {
                self.cursor = (self.cursor + 1) % n;
            }
        }
        if hit(Key::Left) || hit(Key::A) {
            if self.stored_side {
                self.stored_side = false;
                self.cursor = CASE_COLUMNS - 1;
            } else {
                self.cursor = (self.cursor + n - 1) % n;
            }
        }
        if hit(Key::Down) || hit(Key::S) {
            self.cursor = (self.cursor + row) % n;
        }
        if hit(Key::Up) || hit(Key::W) {
            self.cursor = (self.cursor + n - row % n) % n;
        }
        let mut chosen = hit(Key::Enter) || hit(Key::E) || hit(Key::Space);
        if let Some((x, y)) = input.mouse {
            let slot = self.slot_rects().iter().position(|r| r.contains(x, y));
            let stored = boxed
                .then(|| self.stored_rects().iter().position(|r| r.contains(x, y)))
                .flatten();
            if let Some(i) = slot.filter(|_| input.mouse != self.last_mouse || input.left) {
                (self.cursor, self.stored_side) = (i, false);
            }
            if let Some(i) = stored.filter(|_| input.mouse != self.last_mouse || input.left) {
                (self.cursor, self.stored_side) = (i, true);
            }
            chosen |= input.left && (slot.is_some() || stored.is_some());
        }
        if before != self.cursor {
            self.audio.play(Sfx::Click, 0.3);
        }
        if hit(Key::C) && !self.stored_side && self.selected().is_some() {
            self.combining = Some(self.cursor);
            self.audio.play(Sfx::Switch, 0.5);
            return;
        }
        if !chosen {
            return;
        }
        if let Some(first) = self.combining.take() {
            let done = self.game.inventory.combine(first, self.cursor);
            self.audio
                .play(if done { Sfx::Pickup } else { Sfx::Empty }, 0.7);
        } else if boxed {
            if self.stored_side {
                self.game.inventory.withdraw(self.cursor);
            } else {
                self.game.inventory.deposit(self.cursor);
            }
            self.audio.play(Sfx::Switch, 0.6);
            if self.stored_side && self.cursor >= self.game.inventory.stored.len() {
                self.cursor = self.game.inventory.stored.len().saturating_sub(1);
                self.stored_side = !self.game.inventory.stored.is_empty();
            }
        } else if let Some((item, _)) = self.selected() {
            if let Some(i) = crate::combat::WEAPONS
                .iter()
                .position(|w| w.item() == Some(item))
            {
                self.game.weapon = crate::combat::WEAPONS[i];
                self.audio.play(Sfx::Reload, 0.6);
                self.show(Screen::Playing);
            } else {
                self.game.use_item(item);
                self.outcomes();
            }
        }
    }

    pub fn update(&mut self, dt: f32, input: &Input) {
        self.time += dt;
        self.elapsed += dt;
        let hit = |k: Key| input.pressed.contains(&k);
        if hit(Key::F11) {
            self.activate(Action::Fullscreen, true);
            self.store.write();
        }
        let away = input.focus_lost || input.background;
        match self.screen {
            Screen::Menu
            | Screen::Difficulty
            | Screen::Settings
            | Screen::Death
            | Screen::Ending => {
                if hit(Key::Escape) && matches!(self.screen, Screen::Settings | Screen::Difficulty)
                {
                    self.activate(Action::Back, true);
                } else {
                    self.menu_input(input);
                }
                if self.screen == Screen::Menu && !self.run_active {
                    // A slow look about the empty hall.
                    self.game.player.yaw = (self.time * 0.06).sin() * 0.9 + 1.7;
                    self.game.time += dt;
                }
                if self.screen == Screen::Death {
                    self.game.death_step(dt);
                    // The sounds of it keep coming.
                    for out in std::mem::take(&mut self.game.out) {
                        if let Out::Sfx(s, v) = out {
                            self.audio.play(s, v);
                        }
                    }
                }
            }
            Screen::Paused => {
                if hit(Key::Escape) {
                    self.show(Screen::Playing);
                } else {
                    self.menu_input(input);
                }
            }
            Screen::Card => {
                let go = hit(Key::Enter) || hit(Key::Space) || input.left;
                if self.elapsed > 0.6 && go || self.elapsed > CARD_SECS {
                    self.show(Screen::Playing);
                }
            }
            Screen::File => {
                let close = [Key::Escape, Key::E, Key::Enter, Key::Space, Key::Tab]
                    .iter()
                    .any(|&k| hit(k));
                if close || input.left && self.elapsed > 0.2 {
                    self.show(Screen::Playing);
                }
            }
            Screen::Case | Screen::Box => self.case_input(input),
            Screen::Safe => self.safe_input(input),
            Screen::Playing => {
                // Captures have no window, so they are never "away".
                if hit(Key::Escape) || away && self.game.scene.is_none() {
                    self.show(Screen::Paused);
                } else if hit(Key::Tab) && self.game.scene.is_none() && self.game.grab.is_none() {
                    self.show(Screen::Case);
                } else {
                    let s = &self.store.data.settings;
                    self.game.head_bob = s.head_bob;
                    self.game.gore.reduced = !s.gore;
                    let commands = self.commands(input);
                    self.game.step(dt, commands);
                    self.goal_time = (self.goal_time - dt).max(0.0);
                    self.outcomes();
                }
            }
        }
        self.last_mouse = input.mouse;
        let playing = self.screen == Screen::Playing;
        let p = &self.game.player;
        self.audio.update(Frame {
            time: self.time,
            dt,
            dread: if playing { self.game.dread() } else { 0.0 },
            creature: playing.then(|| self.game.creature()).flatten(),
            player: p.pos,
            yaw: p.yaw,
            speed: if playing { p.speed } else { 0.0 },
            crouching: p.crouching,
            running: p.sprinting,
            exhausted: p.exhausted,
            paused: !playing,
            surface: self.game.surface(),
        });
    }
}
