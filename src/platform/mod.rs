//! What Fenestra does with windows: find the window of a FreeRDP process, minimize or close it,
//! send it FreeRDP's shortcuts, and keep the toolbar over it.
//!
//! The geometry ([`toolbar_origin`], [`pick_session_window`]) is plain code, tested on every
//! system. The Windows calls are in `windows.rs`; elsewhere (development builds) the functions do
//! nothing.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use self::windows::*;

/// A window handle as a number (it is sent between threads).
pub type Hwnd = isize;

/// A rectangle in screen pixels; `right` and `bottom` are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }

    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// The area in pixels (0 for an empty rectangle).
    pub fn area(&self) -> i64 {
        i64::from(self.width().max(0)) * i64::from(self.height().max(0))
    }
}

/// A top-level window of a FreeRDP process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub hwnd: Hwnd,
    /// The client area (the remote desktop) in screen pixels.
    pub client: Rect,
    pub minimized: bool,
    /// Whether the client area covers its whole monitor.
    pub fullscreen: bool,
    /// Whether the title is the SDL client's title of a session (`FreeRDP: <host>`, see
    /// [`SESSION_TITLE`]); its dialogs have other titles.
    pub titled: bool,
}

/// The start of the SDL client's session window title (`sdl_window_get_title`: `FreeRDP: ` and
/// the host, unless `/title:` sets another one).
pub const SESSION_TITLE: &str = "FreeRDP:";

/// FreeRDP's connection, password and certificate dialogs are small windows of the same process;
/// the session window is at least this large (the settings do not allow a smaller session,
/// [`crate::config::MIN_SIZE`]).
pub const MIN_SESSION_SIZE: (i32, i32) = (crate::config::MIN_SIZE.0 as i32, crate::config::MIN_SIZE.1 as i32);

/// The session window among the windows of a FreeRDP process: the largest one that is at least
/// [`MIN_SESSION_SIZE`], preferring windows with the session title (a large dialog of the client
/// is not the session); a minimized window counts (its last size is unknown, so it wins only
/// when nothing else qualifies).
pub fn pick_session_window(candidates: &[Candidate]) -> Option<Candidate> {
    let big = |c: &&Candidate| c.client.width() >= MIN_SESSION_SIZE.0 && c.client.height() >= MIN_SESSION_SIZE.1;
    let largest = |titled: bool| {
        candidates.iter().filter(big).filter(|c| !titled || c.titled).max_by_key(|c| c.client.area()).copied()
    };
    largest(true)
        .or_else(|| largest(false))
        .or_else(|| candidates.iter().filter(|c| c.minimized).max_by_key(|c| c.titled).copied())
}

/// Where the toolbar of `size` goes over the session's client area: centered at its top edge.
pub fn toolbar_origin(client: Rect, size: (i32, i32)) -> (i32, i32) {
    (client.left + (client.width() - size.0) / 2, client.top)
}

/// FreeRDP's shortcuts that the toolbar sends (with the SDL client's modifier, right Shift by
/// default: `SDL_KeyModMask` in `sdl-freerdp.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Full screen on and off (`SDL_Fullscreen`, Enter).
    Fullscreen,
    /// Keyboard and mouse grab on and off (`SDL_Grab`, G).
    Grab,
}

impl Shortcut {
    /// The scan code of the key (set 1).
    pub const fn scan_code(self) -> u16 {
        match self {
            Self::Fullscreen => 0x1c,
            Self::Grab => 0x22,
        }
    }
}

/// The scan code of the right Shift key, the SDL client's default modifier.
pub const RIGHT_SHIFT_SCAN: u16 = 0x36;

#[cfg(not(windows))]
mod fallback {
    //! Development builds on other systems: no window management.

    use super::{Candidate, Hwnd, Rect, Shortcut};

    pub fn session_candidates(_pid: u32) -> Vec<Candidate> {
        Vec::new()
    }
    pub fn session_windows(_pid: u32) -> Vec<Hwnd> {
        Vec::new()
    }
    pub fn foreground_pid() -> Option<u32> {
        None
    }
    pub fn minimize(_hwnd: Hwnd) {}
    pub fn close(_hwnd: Hwnd) {}
    pub fn send_shortcut(_hwnd: Hwnd, _shortcut: Shortcut) {}
    pub fn own_window(_title: &str) -> Option<Hwnd> {
        None
    }
    pub fn prepare_toolbar(_hwnd: Hwnd) {}
    pub fn place_toolbar(_hwnd: Hwnd, _x: i32, _y: i32) {}
    pub fn hide(_hwnd: Hwnd) {}
    pub fn window_rect(_hwnd: Hwnd) -> Option<Rect> {
        None
    }
    pub fn is_window(_hwnd: Hwnd) -> bool {
        false
    }
    pub fn restore(_hwnd: Hwnd) {}
    pub fn style_main_window(_hwnd: Hwnd, _dark: bool) {}
    /// Elsewhere the error goes to stderr.
    #[allow(clippy::print_stderr)]
    pub fn error_box(title: &str, text: &str) {
        eprintln!("{title}: {text}");
    }
}

#[cfg(not(windows))]
pub use fallback::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hwnd: Hwnd, w: i32, h: i32, minimized: bool) -> Candidate {
        Candidate { hwnd, client: Rect::new(0, 0, w, h), minimized, fullscreen: false, titled: false }
    }

    #[test]
    fn a_large_dialog_does_not_beat_the_titled_session_window() {
        let dialog = c(1, 900, 700, false);
        let session = Candidate { titled: true, ..c(2, 640, 480, false) };
        assert_eq!(pick_session_window(&[dialog, session]).map(|w| w.hwnd), Some(2));
        // With /title: the session has another title: the largest window counts.
        assert_eq!(pick_session_window(&[dialog, c(3, 640, 480, false)]).map(|w| w.hwnd), Some(1));
        // The smallest session the settings allow is found.
        let smallest = c(4, MIN_SESSION_SIZE.0, MIN_SESSION_SIZE.1, false);
        assert_eq!(pick_session_window(&[smallest]).map(|w| w.hwnd), Some(4));
    }

    #[test]
    fn the_session_window_is_the_largest_big_one() {
        let dialog = c(1, 400, 200, false);
        let session = c(2, 1915, 1000, false);
        let second = c(3, 1280, 720, false);
        assert_eq!(pick_session_window(&[dialog, session, second]).map(|w| w.hwnd), Some(2));
        assert_eq!(pick_session_window(&[dialog]), None);
        assert_eq!(pick_session_window(&[]), None);
        let minimized = c(4, 0, 0, true);
        assert_eq!(pick_session_window(&[dialog, minimized]).map(|w| w.hwnd), Some(4));
    }

    #[test]
    fn the_toolbar_sits_centered_at_the_top() {
        assert_eq!(toolbar_origin(Rect::new(1920, 0, 3840, 1080), (400, 40)), (2680, 0));
        assert_eq!(toolbar_origin(Rect::new(-1920, -100, 0, 980), (401, 40)), (-1161, -100));
    }

    #[test]
    fn rect_measures() {
        let r = Rect::new(10, 20, 30, 60);
        assert_eq!((r.width(), r.height(), r.area()), (20, 40, 800));
        assert_eq!(Rect::new(5, 5, 0, 0).area(), 0);
    }
}
