//! Window details: key names, picture size, full screen and mouse capture.

use necrosis::gfx::Key;
use winit::keyboard::KeyCode;
use winit::window::{CursorGrabMode, Window};

/// The game's name for a physical key, or `None` for keys it ignores.
pub fn key(code: KeyCode) -> Option<Key> {
    Some(match code {
        KeyCode::KeyA => Key::A,
        KeyCode::KeyC => Key::C,
        KeyCode::KeyD => Key::D,
        KeyCode::KeyE => Key::E,
        KeyCode::KeyF => Key::F,
        KeyCode::KeyG => Key::G,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyH => Key::H,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyW => Key::W,
        KeyCode::Digit1 => Key::Key1,
        KeyCode::Digit2 => Key::Key2,
        KeyCode::Digit3 => Key::Key3,
        KeyCode::Digit4 => Key::Key4,
        KeyCode::Digit5 => Key::Key5,
        KeyCode::F1 => Key::F1,
        KeyCode::F11 => Key::F11,
        KeyCode::ArrowUp => Key::Up,
        KeyCode::ArrowDown => Key::Down,
        KeyCode::ArrowLeft => Key::Left,
        KeyCode::ArrowRight => Key::Right,
        KeyCode::Space => Key::Space,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Tab => Key::Tab,
        KeyCode::ShiftLeft => Key::LeftShift,
        KeyCode::ShiftRight => Key::RightShift,
        KeyCode::ControlLeft => Key::LeftCtrl,
        KeyCode::ControlRight => Key::RightCtrl,
        KeyCode::AltLeft => Key::LeftAlt,
        KeyCode::AltRight => Key::RightAlt,
        KeyCode::SuperLeft => Key::LeftSuper,
        KeyCode::SuperRight => Key::RightSuper,
        _ => return None,
    })
}

/// Picture size for a window: its own size, divided by a whole number on large
/// displays so that type stays crisp and readable.
pub fn canvas_size((w, h): (usize, usize)) -> (usize, usize) {
    let zoom = ((h + 360) / 720).max(1);
    ((w / zoom).max(1), (h / zoom).max(1))
}

/// Cursor position in canvas pixels. The picture fills the window.
pub fn to_canvas((x, y): (f64, f64), window: (usize, usize), canvas: (usize, usize)) -> (i32, i32) {
    (
        (x / window.0.max(1) as f64 * canvas.0 as f64) as i32,
        (y / window.1.max(1) as f64 * canvas.1 as f64) as i32,
    )
}

/// Longer than the macOS full screen animation, during which toggles are ignored.
const TRANSITION_SECS: f32 = 1.2;

/// Keeps the full screen setting and the window in step, whichever changed.
#[derive(Default)]
pub struct FullscreenSync {
    setting: bool,
    actual: bool,
    pending: bool,
    wait: f32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fullscreen {
    Keep,
    /// Ask the window to enter or leave full screen.
    Toggle,
    /// The player used the window's own controls: update the setting.
    Adopt(bool),
}

impl FullscreenSync {
    pub fn new() -> Self {
        // Give a new window a moment on screen before the first toggle.
        FullscreenSync {
            wait: 0.3,
            ..Default::default()
        }
    }

    pub fn step(&mut self, dt: f32, setting: bool, actual: bool) -> Fullscreen {
        self.wait = (self.wait - dt).max(0.0);
        if setting != self.setting {
            self.setting = setting;
            self.pending = true;
        }
        if actual != self.actual {
            self.actual = actual;
            if actual != setting && !self.pending {
                self.setting = actual;
                return Fullscreen::Adopt(actual);
            }
        }
        if !self.pending || self.wait > 0.0 {
            return Fullscreen::Keep;
        }
        self.pending = false;
        if setting == actual {
            return Fullscreen::Keep;
        }
        self.wait = TRANSITION_SECS;
        Fullscreen::Toggle
    }
}

/// Hides the cursor and holds it in place while the player looks around.
#[derive(Default)]
pub struct MouseGrab {
    held: bool,
}

impl MouseGrab {
    pub fn held(&self) -> bool {
        self.held
    }

    pub fn update(&mut self, window: &Window, capture: bool) {
        if capture == self.held {
            return;
        }
        let done = if capture {
            // Not every system can lock the cursor; some can only fence it in.
            window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            window.set_cursor_grab(CursorGrabMode::None)
        };
        // A refused grab is tried again next frame.
        if done.is_ok() {
            self.held = capture;
            window.set_cursor_visible(!capture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_follows_the_window() {
        assert_eq!(canvas_size((1280, 720)), (1280, 720));
        assert_eq!(canvas_size((2560, 1440)), (1280, 720));
        assert_eq!(canvas_size((1919, 1079)), (1919, 1079));
        assert_eq!(canvas_size((2560, 1387)), (1280, 693));
        assert_eq!(
            to_canvas((200.0, 100.0), (2560, 1440), (1280, 720)),
            (100, 50)
        );
    }

    #[test]
    fn full_screen_follows_the_setting_and_the_window() {
        let mut s = FullscreenSync::new();
        // A saved full screen setting is applied once the window is up.
        assert_eq!(s.step(0.1, true, false), Fullscreen::Keep);
        assert_eq!(s.step(0.3, true, false), Fullscreen::Toggle);
        assert_eq!(s.step(0.1, true, true), Fullscreen::Keep);
        // Leaving with the green button updates the setting.
        assert_eq!(s.step(2.0, true, false), Fullscreen::Adopt(false));
        assert_eq!(s.step(0.1, false, false), Fullscreen::Keep);
        // A second change during the animation waits its turn.
        assert_eq!(s.step(0.1, true, false), Fullscreen::Toggle);
        assert_eq!(s.step(0.1, false, true), Fullscreen::Keep);
        assert_eq!(s.step(2.0, false, true), Fullscreen::Toggle);
    }
}
