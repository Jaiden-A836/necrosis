mod platform;

use liminal_backrooms::app::{App, Input};
use liminal_backrooms::audio::Mixer;
use liminal_backrooms::gfx::{Canvas, Key, KeyRepeat, MouseButton};
use liminal_backrooms::save::{self, Store};
use liminal_backrooms::synth::Bank;
use liminal_backrooms::{HEIGHT, WIDTH};
use platform::{Fullscreen, FullscreenSync, MouseGrab, NativeWindow};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

const HELP: &str = "Liminal Backrooms - first-person stealth horror

Usage: liminal-backrooms [OPTIONS]

Options:
  --no-audio             Run without opening an audio device
  --save FILE            Save file (default: the user data directory)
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
                println!("liminal-backrooms {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            other => return Err(format!("unknown option '{other}' (see --help)")),
        }
    }
    if args.screenshot.is_none()
        && (args.scene.is_some() || args.frames.is_some() || args.size.is_some())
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
    for _ in 1..args.frames.unwrap_or(1) {
        app.update(1.0 / 60.0, &idle);
    }
    app.draw(&mut canvas);
    canvas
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

fn open_window() -> Result<minifb::Window, String> {
    let mut window = minifb::Window::new(
        "Liminal Backrooms",
        WIDTH,
        HEIGHT,
        minifb::WindowOptions {
            resize: true,
            // The picture is drawn at the window's own size. minifb's aspect
            // modes place it using a stale view size.
            scale_mode: minifb::ScaleMode::Stretch,
            ..Default::default()
        },
    )
    .map_err(|e| format!("cannot open a window: {e}"))?;
    window.set_target_fps(60);
    Ok(window)
}

fn play(args: &Args) -> Result<(), String> {
    let store = match args.save.clone().or_else(save::default_path) {
        Some(p) => Store::open(&p),
        None => Store::memory(),
    };
    let mut app = App::new(store, fastrand::u64(..));
    // Sound takes a moment to synthesize; the window does not wait for it.
    let mut pending = (!args.no_audio).then(|| std::thread::spawn(Bank::synthesize));
    let mut stream = None;

    let mut window = open_window()?;
    let native = NativeWindow::new(&window);
    let mut fullscreen = FullscreenSync::new();
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    let mut grab = MouseGrab::default();
    let mut last = std::time::Instant::now();
    let (mut was_left, mut was_right, mut was_focused) = (false, false, false);
    // Keys that were down when focus left. Their release goes to another app,
    // so they are ignored until seen up again.
    let mut stale: Vec<Key> = Vec::new();

    while window.is_open() && !app.quit {
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = std::time::Instant::now();

        if pending.as_ref().is_some_and(|p| p.is_finished()) {
            // The game is fully playable without sound, so this is not fatal.
            let started = pending
                .take()
                .map(|p| p.join().map_err(|_| "synthesis failed".to_string()));
            stream = started.and_then(|bank| {
                bank.and_then(|bank| start_audio(&mut app, bank))
                    .map_err(|e| eprintln!("warning: audio disabled: {e}"))
                    .ok()
            });
        }

        native.fit();
        let size = platform::canvas_size(native.size(&window));
        if size != (canvas.w, canvas.h) {
            canvas = Canvas::new(size.0, size.1);
            app.view = canvas.size();
        }
        let focused = native.is_focused(&mut window);
        let left = window.get_mouse_down(MouseButton::Left);
        let right = window.get_mouse_down(MouseButton::Right);
        let mut down = window.get_keys();
        let mut pressed = window.get_keys_pressed(KeyRepeat::No);
        if was_focused && !focused {
            stale.clone_from(&down);
        }
        stale.retain(|k| down.contains(k));
        down.retain(|k| !stale.contains(k));

        // Shortcuts with Cmd belong to the system, never to the game.
        let held = |a: Key, b: Key| down.contains(&a) || down.contains(&b);
        if held(Key::LeftSuper, Key::RightSuper) {
            // Cmd+Q and Cmd+W leave like any other Mac app.
            if down.contains(&Key::Q) || down.contains(&Key::W) {
                break;
            }
            // The standard Mac full screen shortcut; F11 is taken by macOS.
            let toggle = held(Key::LeftCtrl, Key::RightCtrl) && pressed.contains(&Key::F);
            down.clear();
            pressed.clear();
            if toggle {
                pressed.push(Key::F11);
            }
        }

        let mut input = Input {
            down,
            pressed,
            mouse: native.cursor(&window).map(|c| platform::to_canvas(c, size)),
            // The click that brings the window forward must not press a button.
            left: left && !was_left && was_focused,
            right: right && !was_right && was_focused,
            look: (0.0, 0.0),
            focus_lost: was_focused && !focused,
            background: !focused,
        };
        (was_left, was_right, was_focused) = (left, right, focused);

        let capture = focused && app.wants_capture();
        input.look = grab.update(&mut window, &native, capture);
        app.captured = grab.held();
        app.update(dt, &input);
        app.draw(&mut canvas);

        match fullscreen.step(dt, app.fullscreen(), native.is_fullscreen()) {
            Fullscreen::Keep => {}
            Fullscreen::Toggle => native.toggle_fullscreen(),
            Fullscreen::Adopt(on) => app.set_fullscreen(on),
        }
        window
            .update_with_buffer(&canvas.px, canvas.w, canvas.h)
            .map_err(|e| format!("cannot draw: {e}"))?;
    }
    drop(stream);
    app.store.write();
    match app.store.error {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn main() -> ExitCode {
    let result = parse(std::env::args().skip(1)).and_then(|args| match args {
        None => Ok(()),
        Some(args) => match &args.screenshot {
            Some(path) => screenshot(&args, path),
            None => play(&args),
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
