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
    /// Whether the title is the title of the session window ([`is_session_title`]); the
    /// client's dialogs (connecting, error, certificate, password) have other titles.
    pub titled: bool,
}

/// Whether a window titled `window` is the session window for the expected `title`
/// ([`crate::args::window_title`]). Fenestra always passes a title (`/t:`, its own `<name> -
/// Fenestra` or the user's), and the SDL client uses it as it is (`SdlContext::windowTitle`, in
/// every release since 3.0), so it must match exactly: a short one like `C` would otherwise match
/// the client's dialog „Certificate for …“, and the connecting dialog is `Connecting to '<title>'`.
/// The client opens the session window only once the connection stands (`postConnect`).
pub fn is_session_title(window: &str, title: &str) -> bool {
    window == title
}

/// The longest window title Fenestra reads, in UTF-16 units; a longer expected title never matches.
pub const MAX_TITLE: usize = 32_768;

/// How many UTF-16 units Fenestra reads of a window title when it looks for a title of `expected`
/// units: at least 256, more than `expected` (so that a longer title never looks equal after being
/// cut; review vollbild-taskleiste VT2-N1, a long profile name), at most [`MAX_TITLE`].
pub fn title_capacity(expected: usize) -> usize {
    expected.saturating_add(2).clamp(256, MAX_TITLE)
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

/// The pause between the key events of a shortcut. Up to FreeRDP 3.32 the SDL client reads the
/// modifiers when it handles a key (`SDL_GetModState`), after it has taken in every event already
/// queued: sent in one go, right Shift was already up again when Enter was handled, and the
/// shortcut reached the remote computer as plain keys instead of switching full screen. From 3.33
/// on the client reads the modifiers of the key event itself; the pauses do no harm there.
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

/// Types right Shift + `key` with `send(scan code, up)`, calling `pause` ([`KEY_GAP`]) between the
/// events. Stops when `in_front` says that FreeRDP is no longer in the foreground once right Shift
/// is down (then the keys would reach another program); right Shift is released on every way out.
pub fn type_shortcut(
    key: u16,
    mut send: impl FnMut(u16, bool),
    mut pause: impl FnMut(),
    mut in_front: impl FnMut() -> bool,
) -> Result<(), String> {
    send(RIGHT_SHIFT_SCAN, false);
    pause();
    if !in_front() {
        send(RIGHT_SHIFT_SCAN, true);
        return Err("Ein anderes Programm kam in den Vordergrund; das Tastenkürzel wurde abgebrochen.".to_owned());
    }
    send(key, false);
    pause();
    send(key, true);
    pause();
    send(RIGHT_SHIFT_SCAN, true);
    Ok(())
}

/// The pixels of a 32-bit Windows icon (`CreateIcon`) from RGBA pixels: BGRA in the same row
/// order (top row first), and the AND mask with one bit per pixel, each row padded to 16 bits.
/// A fully transparent pixel is black with its mask bit set, so that it stays transparent where
/// the icon is drawn without its alpha channel. `None` when the size does not fit.
pub fn icon_bits(rgba: &[u8], width: u32, height: u32) -> Option<(Vec<u8>, Vec<u8>)> {
    let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
    let pixels = w.checked_mul(h)?;
    if pixels == 0 || rgba.len() != pixels.checked_mul(4)? {
        return None;
    }
    let row = w.div_ceil(16) * 2;
    let mut mask = vec![0u8; row.checked_mul(h)?];
    let mut bgra = Vec::with_capacity(rgba.len());
    for (i, p) in rgba.chunks_exact(4).enumerate() {
        if p[3] == 0 {
            bgra.extend_from_slice(&[0, 0, 0, 0]);
            let (y, x) = (i / w, i % w);
            mask[y * row + x / 8] |= 0x80 >> (x % 8);
        } else {
            bgra.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    Some((bgra, mask))
}

/// The command line of `program args` for `CreateProcessW`, quoted as the C runtime splits it:
/// the program in quotes (a Windows path holds none), an argument with a space, tab, line break
/// or quote, or an empty one, in quotes with `\"` for a quote and backslashes doubled before a
/// quote or the end.
pub fn command_line(program: &str, args: &[&str]) -> String {
    let mut line = format!("\"{program}\"");
    for arg in args {
        line.push(' ');
        if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
            line.push_str(arg);
            continue;
        }
        line.push('"');
        let mut backslashes = 0;
        for c in arg.chars() {
            match c {
                '\\' => backslashes += 1,
                '"' => {
                    line.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                    backslashes = 0;
                }
                _ => {
                    line.extend(std::iter::repeat_n('\\', backslashes));
                    backslashes = 0;
                }
            }
            if c != '\\' {
                line.push(c);
            }
        }
        line.extend(std::iter::repeat_n('\\', backslashes * 2));
        line.push('"');
    }
    line
}

/// The start of the title of the windows the SDL client opens for a moment to measure a monitor
/// (`SdlWindow::query(<display>)`, FreeRDP's `createDummy`): a small window that goes full screen
/// on the monitor, whose size then counts as the monitor's. Fenestra leaves them alone
/// ([`is_probe_title`]): a window minimized or changed while it is measured gives FreeRDP a
/// wrong monitor size.
pub const PROBE_TITLE: &str = "SdlWindow::query(";

/// Whether a window titled `title` is one of the SDL client's measuring windows ([`PROBE_TITLE`]).
pub fn is_probe_title(title: &str) -> bool {
    title.starts_with(PROBE_TITLE)
}

/// What Fenestra adds to FreeRDP's environment when [`fallback_is_exact`] and the user's
/// environment does not set it already: `FREERDP_WLROOTS_HACK=1` switches on the SDL client's
/// fallback for a measuring window that stays at its first size of 64×64 pixels instead of going
/// full screen ([`PROBE_TITLE`]): the client then takes the size of the monitor from the system.
/// Without it a session over such a monitor ends before it starts („virtual desktop width must be
/// 200 <= 64“). The client reads the variable on every system (despite the name, which comes from
/// the compositors the fallback was first written for); from 3.34 it applies the fallback to every
/// window smaller than 200 pixels, before that only to a window marked full screen (so not to a
/// measuring window that never went full screen). `0` switches it off.
pub const FREERDP_ENV: (&str, &str) = ("FREERDP_WLROOTS_HACK", "1");

/// Whether the SDL client's fallback ([`FREERDP_ENV`]) measures exactly on monitors of these
/// effective DPI: only when every monitor runs at 100 % (96 DPI). The fallback multiplies the
/// monitor's bounds by its scale, but under Windows SDL gives the bounds in pixels already; at
/// 150 % a monitor of 2560×1440 would count as 3840×2160. No monitor known: no fallback.
pub fn fallback_is_exact(dpis: &[u32]) -> bool {
    !dpis.is_empty() && dpis.iter().all(|&dpi| dpi == 96)
}

/// `name` in upper case one character at a time, as Windows compares the names of variables (a
/// character whose upper case is longer, like `ß`, stays as it is).
fn env_key(name: &std::ffi::OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        })
        .collect()
}

/// The environment FreeRDP starts with: `parent`, and [`FREERDP_ENV`] when `fallback` and `parent`
/// does not name that variable already (in any case: Windows ignores the case of names). Sorted
/// by name without regard to case, as Windows keeps an environment block.
pub fn child_environment(
    parent: impl IntoIterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
    fallback: bool,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let mut vars: Vec<_> = parent.into_iter().collect();
    let (name, value) = FREERDP_ENV;
    if fallback && !vars.iter().any(|(n, _)| env_key(n) == name) {
        vars.push((name.into(), value.into()));
    }
    vars.sort_by_cached_key(|(n, _)| env_key(n));
    vars
}

/// `vars` (names and values in UTF-16) as an environment block for `CreateProcessW`
/// (`CREATE_UNICODE_ENVIRONMENT`): `name=value` for each, each ended by a NUL, and a NUL after the
/// last (two for no variable at all). A variable Windows could not hold is left out: an empty
/// name, a name with `=` after its first character (Windows names some hidden variables `=C:`),
/// or a NUL in name or value. Windows hands a process none of these, so none is lost in practice.
pub fn environment_block(vars: &[(Vec<u16>, Vec<u16>)]) -> Vec<u16> {
    const NUL: u16 = 0;
    const EQUALS: u16 = b'=' as u16;
    let valid = |(name, value): &&(Vec<u16>, Vec<u16>)| {
        !name.is_empty() && !name[1..].contains(&EQUALS) && !name.contains(&NUL) && !value.contains(&NUL)
    };
    let mut block = Vec::with_capacity(vars.iter().map(|(n, v)| n.len() + v.len() + 2).sum::<usize>() + 2);
    for (name, value) in vars.iter().filter(valid) {
        block.extend_from_slice(name);
        block.push(EQUALS);
        block.extend_from_slice(value);
        block.push(NUL);
    }
    if block.is_empty() {
        block.push(NUL);
    }
    block.push(NUL);
    block
}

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
    use std::ffi::OsString;

    use super::*;

    fn c(hwnd: Hwnd, w: i32, h: i32, minimized: bool) -> Candidate {
        Candidate { hwnd, client: Rect::new(0, 0, w, h), minimized, fullscreen: false, titled: false }
    }

    #[test]
    fn a_long_title_fits_the_buffer_it_is_read_into() {
        assert_eq!(title_capacity(0), 256);
        // A name of 250 characters with " - Fenestra": the whole title and one unit more.
        assert!(title_capacity(261) > 261);
        assert_eq!(title_capacity(usize::MAX), MAX_TITLE);
    }

    #[test]
    fn the_title_must_match_exactly() {
        assert!(is_session_title("Arbeit - Fenestra", "Arbeit - Fenestra"));
        assert!(!is_session_title("Connecting to 'Arbeit - Fenestra'", "Arbeit - Fenestra"));
        assert!(!is_session_title("FreeRDP: pc.example.internal:3390", "Arbeit - Fenestra"));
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

    /// Right Shift goes down first and up last, with a pause between all events; when another
    /// program comes to the front, right Shift is released and nothing else is typed.
    #[test]
    fn a_shortcut_is_typed_key_by_key_and_shift_is_always_released() {
        #[derive(Debug, PartialEq)]
        enum Step {
            Key(u16, bool),
            Pause,
        }
        let typed = |in_front: bool| {
            let steps = std::cell::RefCell::new(Vec::new());
            let result = type_shortcut(
                Shortcut::Fullscreen.scan_code(),
                |scan, up| steps.borrow_mut().push(Step::Key(scan, up)),
                || steps.borrow_mut().push(Step::Pause),
                || in_front,
            );
            (result, steps.into_inner())
        };
        let (result, steps) = typed(true);
        assert_eq!(result, Ok(()));
        assert_eq!(
            steps,
            [
                Step::Key(RIGHT_SHIFT_SCAN, false),
                Step::Pause,
                Step::Key(0x1c, false),
                Step::Pause,
                Step::Key(0x1c, true),
                Step::Pause,
                Step::Key(RIGHT_SHIFT_SCAN, true),
            ]
        );
        let (result, steps) = typed(false);
        assert!(result.is_err());
        assert_eq!(steps, [Step::Key(RIGHT_SHIFT_SCAN, false), Step::Pause, Step::Key(RIGHT_SHIFT_SCAN, true)]);
    }

    #[test]
    fn icon_pixels_are_bgra_with_a_mask_from_the_alpha_channel() {
        // 17 × 2 pixels: rows of the mask take 4 bytes (17 bits padded to 32).
        let mut rgba = Vec::new();
        for i in 0..34u8 {
            rgba.extend_from_slice(&[i, 100, 200, if i == 1 || i == 16 || i == 33 { 0 } else { 255 }]);
        }
        let (bgra, mask) = icon_bits(&rgba, 17, 2).unwrap();
        assert_eq!(bgra.len(), 34 * 4);
        assert_eq!(&bgra[..4], [200, 100, 0, 255]);
        assert_eq!(&bgra[4..8], [0, 0, 0, 0], "a transparent pixel is black");
        assert_eq!(mask, [0b0100_0000, 0, 0b1000_0000, 0, 0, 0, 0b1000_0000, 0]);
        assert_eq!(icon_bits(&rgba, 16, 2), None);
        assert_eq!(icon_bits(&[], 0, 0), None);
        assert_eq!(icon_bits(&rgba, u32::MAX, u32::MAX), None);
    }

    #[test]
    fn command_lines_are_quoted_as_the_c_runtime_splits_them() {
        let program = r"C:\Program Files\FreeRDP\freerdp-sdl3.exe";
        assert_eq!(command_line(program, &["/args-from:stdin"]), format!("\"{program}\" /args-from:stdin"));
        assert_eq!(command_line("x.exe", &[]), "\"x.exe\"");
        assert_eq!(command_line("x", &["a b", ""]), r#""x" "a b" """#);
        assert_eq!(command_line("x", &[r#"say "hi""#]), r#""x" "say \"hi\"""#);
        assert_eq!(command_line("x", &[r"C:\a b\"]), r#""x" "C:\a b\\""#);
        assert_eq!(command_line("x", &[r#"a\"b c"#]), r#""x" "a\\\"b c""#);
        assert_eq!(command_line("x", &[r"C:\no\space"]), r#""x" C:\no\space"#);
    }

    /// From the review vollbild-taskleiste (attempt 1): FreeRDP's default shortcut keys, pauses
    /// that give every key its own pump of the SDL client, and an AppUserModelID by Microsoft's
    /// rules (at most 128 characters, no spaces, parts separated by dots).
    #[test]
    fn shortcut_keys_pauses_and_app_id_follow_the_rules() {
        assert_eq!(RIGHT_SHIFT_SCAN, 0x36);
        assert_eq!(Shortcut::Fullscreen.scan_code(), 0x1c);
        assert_eq!(Shortcut::Grab.scan_code(), 0x22);
        assert!(KEY_GAP >= std::time::Duration::from_millis(30));
        assert!(FOREGROUND_WAIT > KEY_GAP);
        assert!(APP_ID.len() <= 128 && !APP_ID.contains(' '));
        assert!(APP_ID.split('.').count() >= 2 && APP_ID.split('.').all(|part| !part.is_empty()));
    }

    #[cfg(not(windows))]
    #[test]
    fn outside_windows_adopting_does_nothing_and_a_shortcut_is_an_error() {
        assert_eq!(adopt_window(1), Ok(()));
        assert!(send_shortcut(1, 7, Shortcut::Fullscreen).is_err());
    }

    /// Splits a command line as the C runtime (since VS 2008) and `CommandLineToArgvW` do: the program
    /// up to the next quote when it starts with one, then arguments separated by spaces or tabs;
    /// 2n backslashes before a quote give n and the quote toggles, 2n+1 give n and a literal quote,
    /// `""` inside quotes is a literal quote, other backslashes are literal.
    fn split(line: &str) -> (String, Vec<String>) {
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut program = String::new();
        if c.first() == Some(&'"') {
            i = 1;
            while i < c.len() && c[i] != '"' {
                program.push(c[i]);
                i += 1;
            }
            i += 1;
        } else {
            while i < c.len() && c[i] != ' ' && c[i] != '\t' {
                program.push(c[i]);
                i += 1;
            }
        }
        let mut args = Vec::new();
        loop {
            while i < c.len() && (c[i] == ' ' || c[i] == '\t') {
                i += 1;
            }
            if i >= c.len() {
                break;
            }
            let mut arg = String::new();
            let mut quoted = false;
            while i < c.len() {
                match c[i] {
                    ' ' | '\t' if !quoted => break,
                    '\\' => {
                        let start = i;
                        while i < c.len() && c[i] == '\\' {
                            i += 1;
                        }
                        let n = i - start;
                        if i < c.len() && c[i] == '"' {
                            arg.extend(std::iter::repeat_n('\\', n / 2));
                            if n % 2 == 1 {
                                arg.push('"');
                                i += 1;
                            }
                        } else {
                            arg.extend(std::iter::repeat_n('\\', n));
                        }
                    }
                    '"' => {
                        if quoted && c.get(i + 1) == Some(&'"') {
                            arg.push('"');
                            i += 2;
                        } else {
                            quoted = !quoted;
                            i += 1;
                        }
                    }
                    other => {
                        arg.push(other);
                        i += 1;
                    }
                }
            }
            args.push(arg);
        }
        (program, args)
    }

    /// From the review vollbild-taskleiste (attempt 2): every string of up to four characters from an alphabet with the hard cases (space, tab,
    /// quote, backslash, a letter, an umlaut), alone and in pairs, comes back unchanged.
    #[test]
    fn command_lines_split_back_into_the_same_arguments() {
        let alphabet = ['a', ' ', '\t', '"', '\\', 'ü'];
        let mut words = vec![String::new()];
        let mut last = vec![String::new()];
        for _ in 0..4 {
            last = last.iter().flat_map(|w| alphabet.iter().map(move |c| format!("{w}{c}"))).collect();
            words.extend(last.iter().cloned());
        }
        let program = r"C:\Program Files\FreeRDP\freerdp-sdl3.exe";
        for w in &words {
            let line = command_line(program, &[w]);
            assert_eq!(split(&line), (program.to_owned(), vec![w.clone()]), "{w:?} as {line}");
        }
        for (a, b) in words.iter().step_by(7).zip(words.iter().rev().step_by(5)) {
            let line = command_line(program, &[a, b, "/args-from:stdin"]);
            let expected = vec![a.clone(), b.clone(), "/args-from:stdin".to_owned()];
            assert_eq!(split(&line), (program.to_owned(), expected), "{a:?} {b:?} as {line}");
        }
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

    /// The measuring windows of the SDL client are left alone (monitor-64x64): only their title
    /// counts, not a title that merely contains it.
    #[test]
    fn measuring_windows_are_told_apart_by_their_title() {
        for title in ["SdlWindow::query(2)", "SdlWindow::query(4294967295)"] {
            assert!(is_probe_title(title), "{title}");
        }
        for title in ["helen - Fenestra", "Connecting to 'SdlWindow::query(2)'", "sdlwindow::query(2)", ""] {
            assert!(!is_probe_title(title), "{title}");
        }
    }

    fn env(vars: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        vars.iter().map(|(n, v)| ((*n).into(), (*v).into())).collect()
    }

    /// FreeRDP gets the fallback for a monitor measured at 64×64 (monitor-64x64) when it measures
    /// exactly, unless the user set the variable himself, in any case; the result is sorted
    /// without regard to case.
    #[test]
    fn freerdp_gets_the_monitor_fallback_unless_the_user_chose_otherwise() {
        let parent = env(&[("Path", r"C:\Windows"), ("=C:", r"C:\Users"), ("APPDATA", r"C:\x")]);
        let expected =
            env(&[("=C:", r"C:\Users"), ("APPDATA", r"C:\x"), ("FREERDP_WLROOTS_HACK", "1"), ("Path", r"C:\Windows")]);
        assert_eq!(child_environment(parent.clone(), true), expected);
        let sorted = env(&[("=C:", r"C:\Users"), ("APPDATA", r"C:\x"), ("Path", r"C:\Windows")]);
        assert_eq!(child_environment(parent, false), sorted);
        for own in [("FREERDP_WLROOTS_HACK", "0"), ("freerdp_wlroots_hack", "force")] {
            let parent = env(&[("Path", r"C:\Windows"), own]);
            assert_eq!(child_environment(parent.clone(), true), env(&[own, ("Path", r"C:\Windows")]), "{own:?}");
        }
        assert_eq!(child_environment(Vec::new(), true), env(&[FREERDP_ENV]));
        // One character at a time, as Windows compares names: ß has no single upper case.
        let parent = env(&[("Straße", "b"), ("STRASSE", "a"), ("straSSe", "c")]);
        let names: Vec<_> = child_environment(parent, false).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["STRASSE", "straSSe", "Straße"]);
    }

    /// The fallback multiplies by the monitor's scale, which is only exact at 100 % (96 DPI).
    #[test]
    fn the_fallback_is_only_used_where_it_measures_exactly() {
        assert!(fallback_is_exact(&[96]));
        assert!(fallback_is_exact(&[96, 96, 96]));
        for dpis in [&[][..], &[144], &[96, 120], &[0]] {
            assert!(!fallback_is_exact(dpis), "{dpis:?}");
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn an_environment_block_is_built_as_windows_expects() {
        let vars = vec![(wide("=C:"), wide(r"C:\Users")), (wide("A"), wide("")), (wide("Bä"), wide("1=2"))];
        let expected: Vec<u16> = wide("=C:=C:\\Users\0A=\0Bä=1=2\0\0");
        assert_eq!(environment_block(&vars), expected);
        assert_eq!(environment_block(&[]), vec![0, 0]);
        // What Windows cannot hold is left out; the rest stays.
        for bad in
            [(wide(""), wide("x")), (wide("A=B"), wide("x")), (wide("A\0"), wide("x")), (wide("A"), wide("x\0y"))]
        {
            assert_eq!(environment_block(&[bad.clone(), (wide("B"), wide("2"))]), wide("B=2\0\0"), "{bad:?}");
            assert_eq!(environment_block(std::slice::from_ref(&bad)), vec![0, 0], "{bad:?}");
        }
    }
}
