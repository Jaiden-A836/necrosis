mod platform;
mod play;

use necrosis::app::{App, Input};
use necrosis::audio::Mixer;
use necrosis::gfx::{Canvas, Key};
use necrosis::gpu::Gpu;
use necrosis::save::{self, Store};
use necrosis::synth::Bank;
use necrosis::{HEIGHT, WIDTH};
use platform::{Fullscreen, FullscreenSync, MouseGrab};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

const HELP: &str = "Necrosis - first-person survival horror

Usage: necrosis [OPTIONS]

Options:
  --no-audio             Run without opening an audio device
  --save FILE            Save file (default: the user data directory)
  --play SCRIPT          Play from a script of inputs, saving pictures beside it
  --screenshot FILE      Render headlessly to a PNG and exit
  --scene NAME           Screen to capture (default: menu)
  --frames N             Frames to simulate before capturing (default: 1)
  --size WxH             Picture size to capture (default: 1280x720)
  -h, --help             Show this help
  -V, --version          Show the version";

#[derive(Default)]
struct Args {
    no_audio: bool,
    save: Option<PathBuf>,
    screenshot: Option<String>,
    play: Option<String>,
    scene: Option<String>,
    frames: Option<u32>,
    size: Option<(usize, usize)>,
}

fn parse(mut argv: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut args = Args::default();
    while let Some(flag) = argv.next() {
        let mut value = || argv.next().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--no-audio" => args.no_audio = true,
            "--save" => args.save = Some(value()?.into()),
            "--screenshot" => args.screenshot = Some(value()?),
            "--play" => args.play = Some(value()?),
            "--scene" => args.scene = Some(value()?),
            "--frames" => {
                let v = value()?;
                let n = v.parse().ok().filter(|n| (1..=36_000).contains(n));
                args.frames = Some(n.ok_or(format!("--frames must be 1..=36000, got '{v}'"))?);
            }
            "--size" => {
                let v = value()?;
                let size = v
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|(w, h)| (320..=7680).contains(w) && (240..=4320).contains(h));
                args.size = Some(size.ok_or(format!("--size must look like 1280x720, got '{v}'"))?);
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("necrosis {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            other => return Err(format!("unknown option '{other}' (see --help)")),
        }
    }
    if args.screenshot.is_none()
        && (args.scene.is_some()
            || args.frames.is_some()
            || (args.size.is_some() && args.play.is_none()))
    {
        return Err("--scene, --frames and --size only apply with --screenshot".into());
    }
    Ok(Some(args))
}

fn screenshot(args: &Args, path: &str) -> Result<(), String> {
    // Captures never touch the real save unless one is named.
    let store = match &args.save {
        Some(p) => Store::open(p),
        None => Store::memory(),
    };
    let mut app = App::new(store, 7);
    app.stage(args.scene.as_deref().unwrap_or("menu"))?;
    let (w, h) = args.size.unwrap_or((WIDTH, HEIGHT));
    let mut canvas = Canvas::new(w, h);
    app.view = canvas.size();
    let idle = Input::default();
    for _ in 0..args.frames.unwrap_or(1) {
        app.update(1.0 / 60.0, &idle);
    }
    app.draw(&mut canvas);
    Gpu::headless()?
        .capture(app.world().as_ref(), &canvas)?
        .save_png(path)
        .map_err(|e| format!("cannot write {path}: {e}"))
}

/// Starts the output stream. The stream stops when the returned handle is dropped.
fn start_audio(app: &mut App, bank: Bank) -> Result<cpal::Stream, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("no output device")?;
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!(
            "unsupported sample format {}",
            config.sample_format()
        ));
    }
    let config: cpal::StreamConfig = config.into();
    let (channels, rate) = (usize::from(config.channels), config.sample_rate);
    let mixer = Arc::new(Mutex::new(Mixer::new(Arc::new(bank))));
    let shared = mixer.clone();
    let stream = device
        .build_output_stream(
            &config,
            move |out: &mut [f32], _| match shared.lock() {
                Ok(mut m) => m.fill(out, channels, rate),
                Err(_) => out.fill(0.0),
            },
            |e| eprintln!("audio stream error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    app.audio.attach(mixer);
    Ok(stream)
}

/// The running game and its window.
struct Session {
    app: App,
    /// The save goes to disk even if the system closes the window.
    failure: Option<String>,
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    canvas: Canvas,
    /// Sound takes a moment to synthesize; the window does not wait for it.
    pending: Option<std::thread::JoinHandle<Bank>>,
    stream: Option<cpal::Stream>,
    fullscreen: FullscreenSync,
    grab: MouseGrab,
    last: Instant,
    down: Vec<Key>,
    input: Input,
    focused: bool,
    /// Left and right buttons being held.
    held: (bool, bool),
}

impl Session {
    fn new(args: &Args) -> Self {
        let store = match args.save.clone().or_else(save::default_path) {
            Some(p) => Store::open(&p),
            None => Store::memory(),
        };
        Session {
            app: App::new(store, fastrand::u64(..)),
            failure: None,
            window: None,
            gpu: None,
            canvas: Canvas::new(WIDTH, HEIGHT),
            pending: (!args.no_audio).then(|| std::thread::spawn(Bank::synthesize)),
            stream: None,
            fullscreen: FullscreenSync::new(),
            grab: MouseGrab::default(),
            last: Instant::now(),
            down: Vec::new(),
            input: Input::default(),
            focused: false,
            held: (false, false),
        }
    }

    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let window = events
            .create_window(
                Window::default_attributes()
                    .with_title("Necrosis")
                    .with_inner_size(LogicalSize::new(WIDTH as f64, HEIGHT as f64))
                    .with_min_inner_size(LogicalSize::new(800.0, 450.0)),
            )
            .map_err(|e| format!("cannot open a window: {e}"))?;
        let window = Arc::new(window);
        self.gpu = Some(Gpu::for_window(window.clone())?);
        self.window = Some(window);
        Ok(())
    }

    fn fail(&mut self, events: &ActiveEventLoop, message: String) {
        self.failure = Some(message);
        events.exit();
    }

    fn start_sound(&mut self) {
        if !self.pending.as_ref().is_some_and(|p| p.is_finished()) {
            return;
        }
        let Some(thread) = self.pending.take() else {
            return;
        };
        // The game is fully playable without sound, so this is not fatal.
        self.stream = thread
            .join()
            .map_err(|_| "synthesis failed".to_string())
            .and_then(|bank| start_audio(&mut self.app, bank))
            .map_err(|e| eprintln!("warning: audio disabled: {e}"))
            .ok();
    }

    fn key(&mut self, events: &ActiveEventLoop, key: Key, pressed: bool) {
        if !pressed {
            self.down.retain(|&k| k != key);
            return;
        }
        if !self.down.contains(&key) {
            self.down.push(key);
        }
        let held = |a: Key, b: Key| self.down.contains(&a) || self.down.contains(&b);
        // Shortcuts with Cmd belong to the system, never to the game.
        if !held(Key::LeftSuper, Key::RightSuper) {
            self.input.pressed.push(key);
        } else if key == Key::W {
            events.exit();
        } else if key == Key::F && held(Key::LeftCtrl, Key::RightCtrl) {
            // The standard Mac full screen shortcut; F11 is taken by macOS.
            self.input.pressed.push(Key::F11);
        }
    }

    fn frame(&mut self) -> Result<(), String> {
        let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) else {
            return Ok(());
        };
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();

        let physical = window.inner_size();
        let points = physical.to_logical::<f64>(window.scale_factor());
        let size = platform::canvas_size((points.width as usize, points.height as usize));
        if size != (self.canvas.w, self.canvas.h) {
            self.canvas = Canvas::new(size.0, size.1);
            self.app.view = self.canvas.size();
        }

        let mut input = std::mem::take(&mut self.input);
        self.input.mouse = input.mouse;
        let command = [Key::LeftSuper, Key::RightSuper]
            .iter()
            .any(|k| self.down.contains(k));
        if !command {
            input.down.clone_from(&self.down);
        }
        input.background = !self.focused;
        (input.held_left, input.held_right) = self.held;
        self.grab
            .update(window, self.focused && self.app.wants_capture());
        self.app.captured = self.grab.held();
        if !self.app.captured {
            input.look = (0.0, 0.0);
        }
        self.app.update(dt, &input);

        let full = window.fullscreen().is_some();
        match self.fullscreen.step(dt, self.app.fullscreen(), full) {
            Fullscreen::Keep => {}
            Fullscreen::Toggle => {
                window
                    .set_fullscreen((!full).then_some(winit::window::Fullscreen::Borderless(None)));
            }
            Fullscreen::Adopt(on) => self.app.set_fullscreen(on),
        }

        self.app.draw(&mut self.canvas);
        gpu.show(
            self.app.world().as_ref(),
            &self.canvas,
            (physical.width, physical.height),
        )
    }
}

impl ApplicationHandler for Session {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(e) = self.open(events) {
                self.fail(events, e);
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(on) => {
                self.focused = on;
                if !on {
                    // Key releases now go to another app.
                    self.down.clear();
                    self.held = (false, false);
                    self.input.focus_lost = true;
                }
            }
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if let Some(key) = platform::key(code) {
                        self.key(events, key, event.state.is_pressed());
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(window) = &self.window {
                    let size = window.inner_size();
                    self.input.mouse = Some(platform::to_canvas(
                        (position.x, position.y),
                        (size.width as usize, size.height as usize),
                        (self.canvas.w, self.canvas.h),
                    ));
                }
            }
            WindowEvent::CursorLeft { .. } => self.input.mouse = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                // The click that brings the window forward must not press a button.
                let press = down && self.focused;
                match button {
                    MouseButton::Left => {
                        self.input.left |= press;
                        self.held.0 = press;
                    }
                    MouseButton::Right => {
                        self.input.right |= press;
                        self.held.1 = press;
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                self.start_sound();
                if let Err(e) = self.frame() {
                    self.fail(events, e);
                } else if self.app.quit {
                    events.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.input.look.0 += delta.0 as f32;
            self.input.look.1 += delta.1 as f32;
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.stream = None;
        self.app.store.write();
    }
}

fn run_window(args: &Args) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| format!("cannot start: {e}"))?;
    let mut session = Session::new(args);
    events
        .run_app(&mut session)
        .map_err(|e| format!("stopped: {e}"))?;
    match session.failure.or(session.app.store.error) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn main() -> ExitCode {
    let result = parse(std::env::args().skip(1)).and_then(|args| match args {
        None => Ok(()),
        Some(args) => match (&args.screenshot, &args.play) {
            (Some(path), _) => screenshot(&args, path),
            (_, Some(script)) => play::play(script, args.size.unwrap_or((WIDTH, HEIGHT))),
            _ => run_window(&args),
        },
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
