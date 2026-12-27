//! What minifb lacks or gets wrong on macOS: focus, full screen, view layout,
//! cursor position and relative mouse capture.

use minifb::Window;

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void, CStr};

    pub type Id = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct CgRect {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub fn CGGetLastMouseDelta(dx: *mut i32, dy: *mut i32);
        pub fn CGAssociateMouseAndMouseCursorPosition(connected: i32) -> i32;
        pub fn CGWarpMouseCursorPosition(p: Point) -> i32;
        pub fn CGMainDisplayID() -> u32;
        pub fn CGDisplayBounds(display: u32) -> CgRect;
    }

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Id;
        fn objc_msgSend();
        #[cfg(target_arch = "x86_64")]
        fn objc_msgSend_stret();
    }

    // Every helper casts objc_msgSend to the exact signature of the method it
    // calls. Callers must pass a live object that responds to the selector.

    pub unsafe fn class(name: &CStr) -> Id {
        objc_getClass(name.as_ptr())
    }

    /// An autoreleased NSString.
    pub unsafe fn string(text: &CStr) -> Id {
        let f: unsafe extern "C" fn(Id, Id, *const c_char) -> Id =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(
            class(c"NSString"),
            sel_registerName(c"stringWithUTF8String:".as_ptr()),
            text.as_ptr(),
        )
    }

    pub unsafe fn get(obj: Id, sel: &CStr) -> Id {
        let f: unsafe extern "C" fn(Id, Id) -> Id =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()))
    }

    pub unsafe fn at(obj: Id, index: usize) -> Id {
        let f: unsafe extern "C" fn(Id, Id, usize) -> Id =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(c"objectAtIndex:".as_ptr()), index)
    }

    pub unsafe fn set(obj: Id, sel: &CStr, value: usize) {
        let f: unsafe extern "C" fn(Id, Id, usize) =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()), value)
    }

    pub unsafe fn set_size(obj: Id, sel: &CStr, size: Point) {
        let f: unsafe extern "C" fn(Id, Id, Point) =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()), size)
    }

    pub unsafe fn set_rect(obj: Id, sel: &CStr, rect: CgRect) {
        let f: unsafe extern "C" fn(Id, Id, CgRect) =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()), rect)
    }

    pub unsafe fn point(obj: Id, sel: &CStr) -> Point {
        let f: unsafe extern "C" fn(Id, Id) -> Point =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()))
    }

    #[cfg(not(target_arch = "x86_64"))]
    pub unsafe fn rect(obj: Id, sel: &CStr) -> CgRect {
        let f: unsafe extern "C" fn(Id, Id) -> CgRect =
            std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
        f(obj, sel_registerName(sel.as_ptr()))
    }

    /// Intel returns large structs through a hidden pointer.
    #[cfg(target_arch = "x86_64")]
    pub unsafe fn rect(obj: Id, sel: &CStr) -> CgRect {
        let f: unsafe extern "C" fn(*mut CgRect, Id, Id) =
            std::mem::transmute(objc_msgSend_stret as unsafe extern "C" fn());
        let mut out = std::mem::MaybeUninit::uninit();
        f(out.as_mut_ptr(), obj, sel_registerName(sel.as_ptr()));
        out.assume_init()
    }
}

/// Where the cursor sits inside the window: position from the top left, then the
/// view size, all in the same units.
pub type Cursor = (f32, f32, f32, f32);

/// The native window behind a minifb window.
pub struct NativeWindow {
    #[cfg(target_os = "macos")]
    id: mac::Id,
}

// SAFETY, for every block in this impl: `id` is the NSWindow minifb created, the
// minifb window outlives this value (both live in `main::play`), and all calls
// happen on the main thread.
#[cfg(target_os = "macos")]
impl NativeWindow {
    pub fn new(window: &Window) -> Self {
        let id = window.get_window_handle();
        unsafe {
            // Allow minimizing and native full screen, keep the picture readable
            // and remember where the player put the window.
            let style = mac::get(id, c"styleMask") as usize;
            mac::set(id, c"setStyleMask:", style | 1 << 2);
            mac::set(id, c"setCollectionBehavior:", 1 << 7);
            mac::set_size(id, c"setContentMinSize:", mac::Point { x: 800.0, y: 450.0 });
            let name = mac::string(c"liminal-backrooms");
            mac::set(id, c"setFrameAutosaveName:", name as usize);
        }
        NativeWindow { id }
    }

    /// Keeps minifb's views the size of the window. Its own layout is off by the
    /// title bar height after any resize it did not see as a mouse drag.
    pub fn fit(&self) {
        unsafe {
            let view = mac::get(self.id, c"contentView");
            let frame = mac::get(view, c"superview");
            if frame.is_null() {
                return;
            }
            let want = mac::rect(frame, c"bounds");
            if mac::rect(view, c"frame") != want {
                mac::set_rect(view, c"setFrame:", want);
            }
            let inner = mac::rect(view, c"bounds");
            let children = mac::get(view, c"subviews");
            for i in 0..mac::get(children, c"count") as usize {
                let child = mac::at(children, i);
                if mac::rect(child, c"frame") != inner {
                    mac::set_rect(child, c"setFrame:", inner);
                }
            }
        }
    }

    /// Whether keyboard input is coming here. minifb's `is_active` is inverted.
    pub fn is_focused(&self, _window: &mut Window) -> bool {
        unsafe {
            let app = mac::get(mac::class(c"NSApplication"), c"sharedApplication");
            mac::get(app, c"isActive") as usize & 0xff != 0
                && mac::get(self.id, c"isKeyWindow") as usize & 0xff != 0
        }
    }

    pub fn is_fullscreen(&self) -> bool {
        unsafe { mac::get(self.id, c"styleMask") as usize & 1 << 14 != 0 }
    }

    pub fn toggle_fullscreen(&self) {
        unsafe { mac::set(self.id, c"toggleFullScreen:", 0) }
    }

    /// Size of the area the picture fills, in points.
    pub fn size(&self, _window: &Window) -> (usize, usize) {
        unsafe {
            let view = mac::rect(mac::get(self.id, c"contentView"), c"bounds");
            (view.width as usize, view.height as usize)
        }
    }

    /// The cursor, when it is over the picture.
    pub fn cursor(&self, _window: &Window) -> Option<Cursor> {
        unsafe {
            let at = mac::point(self.id, c"mouseLocationOutsideOfEventStream");
            let view = mac::rect(mac::get(self.id, c"contentView"), c"bounds");
            let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < view.width && at.y < view.height;
            inside.then_some((
                at.x as f32,
                (view.height - at.y) as f32,
                view.width as f32,
                view.height as f32,
            ))
        }
    }

    /// Puts the cursor over the window so clicks cannot land elsewhere.
    fn center_cursor(&self) {
        unsafe {
            let window = mac::rect(self.id, c"frame");
            let screen = mac::CGDisplayBounds(mac::CGMainDisplayID());
            // Cocoa counts up from the bottom of the main display, CoreGraphics
            // counts down from its top.
            mac::CGWarpMouseCursorPosition(mac::Point {
                x: window.x + window.width / 2.0,
                y: screen.height - window.y - window.height / 2.0,
            });
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl NativeWindow {
    pub fn new(_window: &Window) -> Self {
        NativeWindow {}
    }
    pub fn fit(&self) {}
    pub fn is_focused(&self, window: &mut Window) -> bool {
        window.is_active()
    }
    pub fn is_fullscreen(&self) -> bool {
        false
    }
    pub fn toggle_fullscreen(&self) {}
    pub fn size(&self, window: &Window) -> (usize, usize) {
        window.get_size()
    }
    pub fn cursor(&self, window: &Window) -> Option<Cursor> {
        let (x, y) = window.get_unscaled_mouse_pos(minifb::MouseMode::Discard)?;
        let (w, h) = window.get_size();
        Some((x, y, w as f32, h as f32))
    }
    fn center_cursor(&self) {}
}

/// Picture size for a window: its own size, divided by a whole number on large
/// displays so that type stays crisp and readable.
pub fn canvas_size((w, h): (usize, usize)) -> (usize, usize) {
    let zoom = ((h + 360) / 720).max(1);
    ((w / zoom).max(1), (h / zoom).max(1))
}

/// Cursor position in canvas pixels. The picture fills the window.
pub fn to_canvas((x, y, w, h): Cursor, canvas: (usize, usize)) -> (i32, i32) {
    (
        (x / w * canvas.0 as f32) as i32,
        (y / h * canvas.1 as f32) as i32,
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

/// Holds the cursor still and reports mouse motion. Releases itself on drop.
#[derive(Default)]
pub struct MouseGrab {
    held: bool,
    #[cfg(not(target_os = "macos"))]
    last: Option<(f32, f32)>,
}

impl MouseGrab {
    pub fn held(&self) -> bool {
        self.held
    }

    /// Captures or releases as asked and returns motion since the last call.
    pub fn update(
        &mut self,
        window: &mut Window,
        native: &NativeWindow,
        capture: bool,
    ) -> (f32, f32) {
        if capture != self.held {
            self.held = capture;
            window.set_cursor_visibility(!capture);
            if capture {
                native.center_cursor();
            }
            set_associated(!capture);
            // Discard motion that built up before the grab.
            let _ = self.delta(window);
            return (0.0, 0.0);
        }
        if self.held {
            self.delta(window)
        } else {
            (0.0, 0.0)
        }
    }

    #[cfg(target_os = "macos")]
    fn delta(&mut self, _window: &Window) -> (f32, f32) {
        let (mut dx, mut dy) = (0, 0);
        // SAFETY: both pointers are valid for the duration of the call.
        unsafe { mac::CGGetLastMouseDelta(&mut dx, &mut dy) };
        (dx as f32, dy as f32)
    }

    #[cfg(not(target_os = "macos"))]
    fn delta(&mut self, window: &Window) -> (f32, f32) {
        let now = window.get_unscaled_mouse_pos(minifb::MouseMode::Pass);
        let d = match (now, self.last) {
            (Some(a), Some(b)) => (a.0 - b.0, a.1 - b.1),
            _ => (0.0, 0.0),
        };
        self.last = now;
        d
    }
}

impl Drop for MouseGrab {
    fn drop(&mut self) {
        if self.held {
            set_associated(true);
        }
    }
}

fn set_associated(connected: bool) {
    #[cfg(target_os = "macos")]
    // SAFETY: takes a boolean by value.
    unsafe {
        mac::CGAssociateMouseAndMouseCursorPosition(i32::from(connected));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = connected;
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
            to_canvas((200.0, 100.0, 2560.0, 1440.0), (1280, 720)),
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
