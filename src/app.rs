//! Screens, input handling and the frame loop's update and draw.

use crate::audio::{Audio, Frame, Mode, Sfx};
use crate::entity::{Entity, Target};
use crate::gfx::{rgb, Canvas, Key};
use crate::level::Level;
use crate::player::{Controls, Player, EYE};
use crate::render::{Camera, Light, Renderer, Style, PALETTES, RAMPS};
use crate::save::{Store, PALETTE_OPTIONS, SENS_DEFAULT, TRACKS};
use crate::scene;
use crate::story::{Stage, Story};
use crate::ui::{self, Rect};
use crate::{HEIGHT, WIDTH};
use std::f32::consts::FRAC_PI_2;

const AMBIENT_DARK: f32 = 0.16;
const AMBIENT_MENU: f32 = 0.72;
pub const DEATH_SECS: f32 = 4.5;
pub const LOADING_SECS: f32 = 2.4;
const FADE_SPEED: f32 = 3.2;
const MENU_X: i32 = 56;

const TIPS: [&str; 5] = [
    "Crouch [CTRL / C] to muffle your footsteps on the damp carpet.",
    "Hold [ALT] to steady your breathing when it passes nearby.",
    "If the fluorescent lights flicker violently, break line of sight.",
    "Sprinting [SHIFT] drains stamina and alerts everything in the hall.",
    "Somewhere in the maze a green door is still lit.",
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
}

#[derive(Clone, Copy)]
enum Next {
    Story,
    Load(&'static str, bool),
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
    pub story: Story,
    pub audio: Audio,
    renderer: Renderer,
    fade: Option<Fade>,
    pub time: f32,
    /// Seconds into the loading or death sequence.
    pub elapsed: f32,
    load_title: &'static str,
    tip: usize,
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
        let entity = Entity::new(level.entity_spawn, seed);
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
            story: Story::new(seed),
            audio,
            renderer: Renderer::new(),
            fade: None,
            time: 0.0,
            elapsed: 0.0,
            load_title: "ENTERING LEVEL 0",
            tip: 0,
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

    fn reset_run(&mut self) {
        self.player = Player::new(self.level.player_spawn);
        self.entity.reset(self.level.entity_spawn);
        self.run_time = 0.0;
        self.run_active = false;
    }

    fn arrive(&mut self, next: Next) {
        match next {
            Next::Story => {
                self.reset_run();
                self.store.data.has_played = true;
                self.store.data.intro_completed = false;
                self.store.write();
                self.story = Story::new(fastrand::u64(..));
                self.show(Screen::Story);
            }
            Next::Load(title, keep) => {
                if !(keep && self.run_active) {
                    self.reset_run();
                }
                self.store.data.has_played = true;
                self.store.write();
                self.load_title = title;
                self.tip = fastrand::usize(..TIPS.len());
                self.elapsed = 0.0;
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
        self.banner = ("IT HEARS YOU. STAY LOW. FIND THE GREEN DOOR.".into(), 5.0);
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
                    vec![(Resume, "RESUME".into()), (NewGame, "NEW GAME".into())]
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
            Screen::Escaped => centred(
                vec![
                    (NewGame, "PLAY AGAIN".into()),
                    (MainMenu, "MAIN MENU".into()),
                ],
                h / 2 + 50,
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
            Resume if self.store.data.intro_completed => {
                self.go(Next::Load("RESUMING LEVEL 0", true))
            }
            Resume => self.go(Next::Story),
            OpenSettings => {
                self.settings_return = self.screen;
                self.show(Screen::Settings);
            }
            Quit => self.quit = true,
            Continue => self.show(Screen::Playing),
            Restart => self.go(Next::Load("REINITIALIZING LEVEL 0", false)),
            MainMenu => self.go(Next::Menu),
            Retry => self.go(Next::Load("WAKING UP AGAIN", false)),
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
                if clicked {
                    self.story.click(&mut self.audio);
                }
                for &key in &input.pressed {
                    self.story.key(key, &mut self.audio);
                }
            }
            Screen::Loading => {
                if self.elapsed >= LOADING_SECS && (clicked || !input.pressed.is_empty()) {
                    self.audio.play(Sfx::Click, 0.7);
                    self.go(Next::Play);
                }
            }
            Screen::Death => {
                if self.elapsed < DEATH_SECS {
                    return;
                }
                let again = [Key::R, Key::Enter, Key::Space];
                if input.left || input.pressed.iter().any(|k| again.contains(k)) {
                    self.activate(Action::Retry, true);
                } else if esc || input.pressed.contains(&Key::M) {
                    self.activate(Action::MainMenu, true);
                }
            }
            Screen::Playing => self.play_keys(input, esc),
            Screen::Paused if esc => self.show(Screen::Playing),
            Screen::Settings if esc => self.leave_settings(),
            // One stray Esc must not close the game: point at Quit instead.
            Screen::Menu if esc => {
                let quit = self.buttons().iter().position(|b| b.action == Action::Quit);
                self.cursor = quit.unwrap_or(0);
            }
            Screen::Escaped if esc => self.go(Next::Menu),
            _ => self.menu_input(input),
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
                    self.player.flashlight = !self.player.flashlight;
                    self.audio.play(Sfx::FlashlightClick, 0.85);
                }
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
    }

    fn palette(&self) -> usize {
        self.debug_palette
            .unwrap_or(PALETTE_OPTIONS[self.store.data.settings.palette].0)
    }

    fn step_game(&mut self, dt: f32, input: &Input) {
        let held = |keys: &[Key]| keys.iter().any(|k| input.down.contains(k));
        let axis = |pos: &[Key], neg: &[Key]| f32::from(held(pos)) - f32::from(held(neg));
        let sens = self.store.data.settings.sensitivity;
        let (dx, dy) = (
            input.look.0.clamp(-250.0, 250.0),
            input.look.1.clamp(-250.0, 250.0),
        );
        // Arrow keys and Q/E turn for players without mouse capture.
        let turn = axis(&[Key::Right, Key::E], &[Key::Left, Key::Q]) * 2.4 * dt;
        let tilt = axis(&[Key::Up], &[Key::Down]) * 1.4 * dt;
        self.player.look(dx * sens + turn, -dy * sens + tilt);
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
        self.run_time += dt;

        let target = Target {
            pos: self.player.pos,
            yaw: self.player.yaw,
            noise: self.player.noise,
            crouching: self.player.crouching,
        };
        self.entity.update(dt, self.time, &target, &self.level);
        if self.entity.sting {
            self.audio.play(Sfx::Scare, 0.95);
            self.banner = ("IT FOUND YOU. SHIFT TO RUN!".into(), 2.8);
        }

        let exit = self.level.exit;
        if self.entity.caught {
            self.run_active = false;
            self.elapsed = 0.0;
            self.death_stage = u32::MAX;
            self.audio.set_mode(Mode::Death);
            self.audio.play(Sfx::Scare, 1.0);
            self.show(Screen::Death);
        } else if (self.player.pos.0 - exit.0).hypot(self.player.pos.1 - exit.1) < 1.5 {
            self.run_active = false;
            let best = &mut self.store.data.best_escape_secs;
            self.new_best = best.is_none_or(|b| self.run_time < b);
            if self.new_best {
                *best = Some(self.run_time);
            }
            self.store.write();
            self.audio.set_mode(Mode::Menu);
            self.audio.play(Sfx::Switch, 0.8);
            self.show(Screen::Escaped);
        }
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
            Screen::Loading => self.elapsed += dt,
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
            paused: matches!(
                self.screen,
                Screen::Paused | Screen::Settings | Screen::Loading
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
            Screen::Playing | Screen::Paused => {
                let dread = self.entity.dread;
                if crt {
                    s.chromatic = 0.001 + dread * 0.006;
                    s.scanlines = 0.12 + dread * 0.24;
                    s.curve = 0.04 + dread * 0.06;
                }
                if self.entity.state.aggressive() {
                    s.palette = 2;
                }
            }
            Screen::Death => {
                let p = (self.elapsed / DEATH_SECS).min(1.0);
                s.palette = 2;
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
                let mut cubes = scene::level(&self.level, self.time, 0.0);
                self.entity.parts(self.time, &mut cubes);
                Some((
                    cubes,
                    scene::LEVEL_BG,
                    Camera {
                        eye,
                        target: [eye[0] + yaw.sin(), eye[1] - 0.08, eye[2] - yaw.cos()],
                        fov,
                    },
                    Light {
                        ambient: AMBIENT_MENU,
                        flashlight: false,
                    },
                ))
            }
            Some(Screen::Story) => self.story.scene(&self.level, self.time, fov),
            Some(Screen::Playing | Screen::Paused | Screen::Death) => {
                let mut cubes = scene::level(&self.level, self.time, self.entity.dread);
                self.entity.parts(self.time, &mut cubes);
                let camera = if self.screen == Screen::Death {
                    self.death_camera()
                } else {
                    self.game_camera()
                };
                let light = Light {
                    ambient: AMBIENT_DARK,
                    flashlight: self.player.flashlight,
                };
                Some((cubes, scene::LEVEL_BG, camera, light))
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
            Screen::Story => self.story.overlay(cv, self.time),
            Screen::Loading => self.draw_loading(cv),
            Screen::Playing => self.draw_hud(cv),
            Screen::Paused => {
                cv.rect_alpha(0, 0, w, h, 0, 0.6);
                card(cv, 272, h / 2 - 118, 236, "PAUSED");
                self.draw_buttons(cv);
            }
            Screen::Settings => self.draw_settings(cv),
            Screen::Death => self.draw_death(cv),
            Screen::Escaped => self.draw_escaped(cv),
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
            "LEVEL 0  //  SURVIVAL PROTOCOL",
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
        let top = h / 2 - 76;
        card(cv, 520, top, 152, self.load_title);
        let progress = (self.elapsed / LOADING_SECS).min(1.0);
        let bar = Rect::new(w / 2 - 230, top + 58, 460, 4);
        cv.rect(bar.x, bar.y, bar.w, bar.h, rgb(24, 38, 28));
        let done = (bar.w as f32 * progress) as i32;
        cv.rect(bar.x, bar.y, done, bar.h, rgb(155, 235, 120));
        ui::center(
            cv,
            w / 2,
            top + 82,
            TIPS[self.tip],
            ui::SMALL,
            rgb(150, 180, 145),
        );
        let (msg, color) = if progress >= 1.0 {
            let pulse = 175 + (80.0 * (self.time * 4.5).sin().abs()) as u8;
            (
                "CLICK OR PRESS ANY KEY TO CONTINUE".to_string(),
                rgb(pulse, 255, 155),
            )
        } else {
            let percent = (progress * 100.0) as u32;
            (format!("LOADING {percent}%"), rgb(150, 180, 145))
        };
        ui::center(cv, w / 2, top + 118, &msg, ui::SMALL, color);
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
        cv.rect_alpha(12, 12, 176, 80, 0, 0.6);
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
        for (y, name, value, color) in [
            (36, "NOISE", p.noise, noise_color),
            (52, "STAMINA", p.stamina, stamina_color),
        ] {
            ui::text(cv, 20, y, name, ui::SMALL, rgb(190, 205, 185));
            cv.rect(80, y + 4, 100, 5, rgb(34, 46, 40));
            cv.rect(80, y + 4, (100.0 * value) as i32, 5, color);
        }
        let (light, color) = if p.flashlight {
            ("[F] LIGHT ON", rgb(255, 242, 145))
        } else {
            ("[F] LIGHT OFF", rgb(145, 155, 145))
        };
        ui::text(cv, 20, 70, light, ui::SMALL, color);

        let timer = clock(self.run_time);
        let tw = ui::width(&timer, ui::LABEL);
        cv.rect_alpha(w - tw - 28, 12, tw + 16, 26, 0, 0.6);
        ui::text(cv, w - tw - 20, 17, &timer, ui::LABEL, rgb(225, 242, 210));

        cv.circle(w / 2, h / 2, 3, 0);
        cv.circle(w / 2, h / 2, 1, rgb(215, 245, 190));
        if !self.captured {
            boxed(cv, 14, "CLICK TO LOCK MOUSE", rgb(245, 220, 85));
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
            let controls = "WASD move   Shift run   C crouch   Alt breath   F light   Esc pause";
            ui::center(cv, w / 2, h - 24, controls, ui::SMALL, rgb(190, 210, 175));
        }
    }

    fn draw_death(&self, cv: &mut Canvas) {
        let elapsed = self.elapsed;
        let progress = (elapsed / DEATH_SECS).min(1.0);
        let done = elapsed >= DEATH_SECS;
        let (cw, ch) = cv.size();
        let (w, h) = (cw as f32, ch as f32);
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

        let msg = if elapsed < 1.5 {
            "IT HAS YOUR RIBS"
        } else if elapsed < 3.0 {
            "DON'T SCREAM. NOTHING CAN HEAR YOU."
        } else {
            "SUBJECT #04912 - BIOLOGICAL INTEGRITY: 0%"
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
            let panel = Rect::new(cw / 2 - 200, ch / 2 - 64, 400, 128);
            ui::panel(cv, panel, rgb(14, 2, 2), 0.95, rgb(235, 35, 35), 2);
            for (dy, text, size, color) in [
                (18, "CONSUMED BY THE DARK", ui::TITLE, rgb(255, 55, 50)),
                (
                    62,
                    "[R] or click to wake up again",
                    ui::LABEL,
                    rgb(245, 225, 220),
                ),
                (
                    94,
                    "[M] or [ESC] for main menu",
                    ui::SMALL,
                    rgb(195, 155, 150),
                ),
            ] {
                ui::center(cv, cw / 2, panel.y + dy, text, size, color);
            }
        }
    }

    fn draw_escaped(&self, cv: &mut Canvas) {
        let (w, h) = cv.size();
        cv.clear(rgb(214, 224, 196));
        for x in (0..w).step_by(48) {
            cv.rect(x, 0, 2, h, rgb(200, 212, 182));
        }
        let top = h / 2 - 140;
        card(cv, 440, top, 280, "YOU WOKE UP");
        let best = match self.store.data.best_escape_secs {
            Some(_) if self.new_best => "NEW FASTEST ESCAPE".to_string(),
            Some(b) => format!("FASTEST ESCAPE    {}", clock(b)),
            None => String::new(),
        };
        let time = format!("TIME IN LEVEL 0   {}", clock(self.run_time));
        for (dy, text, color) in [
            (
                58,
                "The green door opened onto your own bedroom.",
                rgb(215, 232, 205),
            ),
            (78, "The hum has almost stopped.", rgb(215, 232, 205)),
            (116, time.as_str(), rgb(255, 242, 145)),
            (140, best.as_str(), rgb(150, 210, 160)),
        ] {
            ui::center(cv, w / 2, top + dy, text, ui::SMALL, color);
        }
        self.draw_buttons(cv);
    }

    pub const SCENES: [&'static str; 19] = [
        "menu", "settings", "intro", "house", "desk", "snake", "corrupt", "crash", "bed", "wake",
        "pickup", "loading", "game", "entity", "hunt", "pause", "death", "gameover", "escaped",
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
            app.player.pos = app.level.cell_to_world((1, 1));
            app.entity.pos = (app.player.pos.0 + 4.6, app.player.pos.1);
            app.entity.yaw = -FRAC_PI_2;
            app.entity.dread = 0.4;
        };
        match name {
            "menu" => {}
            "settings" => self.show(Screen::Settings),
            "intro" => story(self, Stage::IntroText, 4.6),
            "house" => story(self, Stage::SkyToHouse, 3.6),
            "desk" => story(self, Stage::Desk, 1.0),
            "snake" => story(self, Stage::Snake, 0.0),
            "corrupt" => {
                story(self, Stage::Snake, 0.0);
                self.story.snake.corruption = 3;
                self.story.snake.score = 6;
            }
            "crash" => story(self, Stage::PcCrash, 0.3),
            "bed" => story(self, Stage::GoToBed, 1.5),
            "wake" => story(self, Stage::WakeUp, 3.0),
            "pickup" => story(self, Stage::Flashlight, 0.5),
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
                self.banner = ("IT FOUND YOU. SHIFT TO RUN!".into(), 2.0);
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
            "escaped" => {
                self.screen = Screen::Escaped;
                self.run_time = 137.0;
                self.new_best = true;
                self.store.data.best_escape_secs = Some(137.0);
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
