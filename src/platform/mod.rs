//! What Fenestra does with windows: find the window of a FreeRDP process, minimize or close it,
//! send it FreeRDP's shortcuts, keep the toolbar over it, and make its windows look like
//! Fenestra's in the taskbar ([`APP_ID`]).
//!
//! The geometry ([`toolbar_origin`], [`pick_session_window`]) is plain code, tested on every
//! system. The Windows calls are in `windows.rs` (and the updater's WinHTTP client in `http.rs`);
//! elsewhere (development builds) the functions do nothing.

#[cfg(windows)]
mod http;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use self::windows::*;

/// The HTTPS client of the updater: WinHTTP on Windows, elsewhere none.
pub fn http_client() -> Box<dyn crate::update::http::Http> {
    #[cfg(windows)]
    {
        Box::new(http::WinHttp::default())
    }
    #[cfg(not(windows))]
    {
        Box::new(crate::update::http::Unsupported)
    }
}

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
    /// Whether the title is the title of the session window (see [`SESSION_TITLE`]); the
    /// client's dialogs (connecting, error, certificate, password) have other titles.
    pub titled: bool,
}

/// The start of the SDL client's session window title (`SdlContext::windowTitle`: `FreeRDP: ` and
/// the host, unless `/t:` sets another one, see [`crate::args::window_title`]). The client opens
/// this window only once the connection stands (`postConnect`).
pub const SESSION_TITLE: &str = "FreeRDP:";

/// Whether a window titled `window` is the session window for the expected `title`
/// ([`crate::args::window_title`]): the client's own title starts with [`SESSION_TITLE`]; a title
/// set with `/t:` is used as it is, so it must match exactly (a short one like `C` would
/// otherwise match the client's dialog „Certificate for …“).
pub fn is_session_title(window: &str, title: &str) -> bool {
    if title == SESSION_TITLE { window.starts_with(SESSION_TITLE) } else { window == title }
}

/// The session window among the windows of a FreeRDP process: the largest window with the
/// session title, a minimized one only when no other is open (its size is unknown). Windows
/// without that title never count: the connecting or error dialog of the client can be large
/// on a scaled display, and taking it for the session made a failing connection look connected.
pub fn pick_session_window(candidates: &[Candidate]) -> Option<Candidate> {
    let titled = candidates.iter().filter(|c| c.titled);
    titled
        .clone()
        .filter(|c| !c.minimized)
        .max_by_key(|c| c.client.area())
        .or_else(|| titled.clone().find(|c| c.minimized))
        .copied()
}

/// Where the toolbar of `size` goes over the session's client area: centered at its top edge.
pub fn toolbar_origin(client: Rect, size: (i32, i32)) -> (i32, i32) {
    (client.left + (client.width() - size.0) / 2, client.top)
}

/// Fenestra's identity in the taskbar (`AppUserModelID`). Fenestra takes it for its own process
/// and gives it to every window of the FreeRDP processes it starts, so those windows sit under
/// Fenestra's taskbar button with Fenestra's icon instead of showing a button of FreeRDP.
pub const APP_ID: &str = "Latinum.Fenestra";

/// The name a pinned session window starts again under (it starts Fenestra, not FreeRDP).
pub const APP_NAME: &str = "Fenestra";

/// The pause between the key events of a shortcut. The SDL client reads the modifiers when it
/// handles a key, after it has taken in every event already queued (`SDL_GetModState` up to
/// FreeRDP 3.16): sent in one go, right Shift was already up again when Enter was handled, and
/// the shortcut reached the remote computer as plain keys instead of switching full screen.
pub const KEY_GAP: std::time::Duration = std::time::Duration::from_millis(50);

/// How long [`send_shortcut`] waits for the session to be in the foreground before it gives up
/// (the keys would otherwise go to another program).
pub const FOREGROUND_WAIT: std::time::Duration = std::time::Duration::from_millis(400);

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

    pub fn session_candidates(_pid: u32, _title: &str) -> Vec<Candidate> {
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
    pub fn send_shortcut(_hwnd: Hwnd, _pid: u32, _shortcut: Shortcut) -> Result<(), String> {
        Err("Tastenkürzel gibt es nur unter Windows.".to_owned())
    }
    pub fn set_app_identity(_rgba: &[u8], _width: u32, _height: u32) {}
    pub fn adopt_window(_hwnd: Hwnd) -> Result<(), String> {
        Ok(())
    }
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
    pub fn open_url(_url: &str) {}
    /// egui's own time.
    pub fn double_click_time() -> Option<f64> {
        None
    }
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
    fn a_title_of_its_own_must_match_exactly() {
        assert!(is_session_title("FreeRDP: pc.example.internal:3390", SESSION_TITLE));
        assert!(!is_session_title("Certificate for pc", SESSION_TITLE));
        assert!(is_session_title("C", "C"));
        assert!(!is_session_title("Certificate for pc", "C"));
        assert!(!is_session_title("Credentials required for pc", "C"));
        assert!(!is_session_title("FreeRDP: pc", "Arbeit"));
    }

    #[test]
    fn only_a_window_with_the_session_title_is_the_session() {
        let titled = |hwnd, w, h, minimized| Candidate { titled: true, ..c(hwnd, w, h, minimized) };
        // The connecting or error dialog, however large, is not the session.
        let dialog = c(1, 900, 450, false);
        assert_eq!(pick_session_window(&[dialog]), None);
        assert_eq!(pick_session_window(&[dialog, titled(2, 640, 480, false)]).map(|w| w.hwnd), Some(2));
        // Several monitors: the largest session window.
        let two = [titled(3, 1915, 1000, false), titled(4, 1280, 720, false)];
        assert_eq!(pick_session_window(&two).map(|w| w.hwnd), Some(3));
        // A minimized session counts when nothing else is open.
        assert_eq!(pick_session_window(&[dialog, titled(5, 0, 0, true)]).map(|w| w.hwnd), Some(5));
        assert_eq!(pick_session_window(&[titled(5, 0, 0, true), titled(6, 800, 600, false)]).map(|w| w.hwnd), Some(6));
        assert_eq!(pick_session_window(&[]), None);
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
