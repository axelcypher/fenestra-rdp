//! The Windows calls of [`super`].

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, HWND_TOPMOST, InternalGetWindowText, IsIconic, IsWindow, IsWindowVisible, MB_ICONERROR,
    MB_OK, MessageBoxW, PostMessageW, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync,
    WM_CLOSE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use super::{Candidate, Hwnd, RIGHT_SHIFT_SCAN, Rect, Shortcut};

fn hwnd(h: Hwnd) -> HWND {
    HWND(h as *mut core::ffi::c_void)
}

fn number(h: HWND) -> Hwnd {
    h.0 as Hwnd
}

/// The title of `h`, read without a message to the window's thread (`InternalGetWindowText`;
/// `GetWindowTextW` would send `WM_GETTEXT` to our own windows and wait for the UI thread).
fn title_of(h: HWND) -> Vec<u16> {
    let mut buf = [0u16; 256];
    // SAFETY: `buf` is a valid buffer; the call writes at most its length and returns the count.
    let len = unsafe { InternalGetWindowText(h, &mut buf) };
    let len = usize::try_from(len).unwrap_or(0).min(buf.len());
    buf[..len].to_vec()
}

/// The visible top-level windows of the process `pid`.
fn windows_of(pid: u32) -> Vec<HWND> {
    struct Search {
        pid: u32,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn visit(h: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the `Search` that `windows_of` keeps alive during
        // `EnumWindows`, which calls this function on the same thread.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut owner = 0u32;
        // SAFETY: `h` is a window handle EnumWindows passes; `owner` is a valid out pointer.
        unsafe { GetWindowThreadProcessId(h, Some(&raw mut owner)) };
        // SAFETY: as above.
        if owner == search.pid && unsafe { IsWindowVisible(h) }.as_bool() {
            search.found.push(h);
        }
        BOOL(1)
    }
    let mut search = Search { pid, found: Vec::new() };
    // SAFETY: `visit` only touches `search` through the pointer, which outlives the call.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    search.found
}

/// The client area of `h` in screen pixels.
fn client_rect(h: HWND) -> Option<Rect> {
    let mut r = RECT::default();
    // SAFETY: `r` is a valid out pointer; a vanished window makes the call fail.
    unsafe { GetClientRect(h, &raw mut r) }.ok()?;
    let mut origin = POINT { x: 0, y: 0 };
    // SAFETY: `origin` is a valid in/out pointer.
    if !unsafe { ClientToScreen(h, &raw mut origin) }.as_bool() {
        return None;
    }
    Some(Rect::new(origin.x, origin.y, origin.x + r.right, origin.y + r.bottom))
}

/// The monitor rectangle of the monitor `h` is mostly on.
fn monitor_rect(h: HWND) -> Option<Rect> {
    // SAFETY: MonitorFromWindow accepts any handle and returns the nearest monitor.
    let monitor = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..MONITORINFO::default() };
    // SAFETY: `info` has its size set and is a valid out pointer.
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return None;
    }
    let m = info.rcMonitor;
    Some(Rect::new(m.left, m.top, m.right, m.bottom))
}

/// The windows of the FreeRDP process `pid`; `titled` when the title is the session's
/// ([`super::is_session_title`]).
pub fn session_candidates(pid: u32, title: &str) -> Vec<Candidate> {
    windows_of(pid)
        .into_iter()
        .filter_map(|h| {
            // SAFETY: plain query of a window handle.
            let minimized = unsafe { IsIconic(h) }.as_bool();
            let client = if minimized { Rect::default() } else { client_rect(h)? };
            let fullscreen = !minimized && monitor_rect(h).is_some_and(|m| m == client);
            let titled = super::is_session_title(&String::from_utf16_lossy(&title_of(h)), title);
            Some(Candidate { hwnd: number(h), client, minimized, fullscreen, titled })
        })
        .collect()
}

/// All visible top-level windows of `pid` (to minimize every window of a session over several
/// monitors).
pub fn session_windows(pid: u32) -> Vec<Hwnd> {
    windows_of(pid).into_iter().map(number).collect()
}

/// The process of the window in the foreground.
pub fn foreground_pid() -> Option<u32> {
    // SAFETY: no arguments; may return a null handle.
    let h = unsafe { GetForegroundWindow() };
    if h.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: valid out pointer.
    unsafe { GetWindowThreadProcessId(h, Some(&raw mut pid)) };
    (pid != 0).then_some(pid)
}

/// Minimizes `h`.
pub fn minimize(h: Hwnd) {
    // SAFETY: ShowWindowAsync accepts any handle; a vanished window is ignored. Asynchronous: a
    // hanging FreeRDP must not hang Fenestra.
    let _ = unsafe { ShowWindowAsync(hwnd(h), SW_MINIMIZE) };
}

/// Asks `h` to close: the SDL client then ends the RDP session cleanly.
pub fn close(h: Hwnd) {
    // SAFETY: posting WM_CLOSE to a handle; a vanished window makes the call fail harmlessly.
    let _ = unsafe { PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

/// One keyboard event with a scan code.
fn key(scan: u16, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP } else { KEYEVENTF_SCANCODE };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: Default::default(),
                wScan: scan,
                dwFlags: flags | KEYBD_EVENT_FLAGS(0),
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// Sends FreeRDP's shortcut to the session window `h`: brings it to the foreground (the click on
/// the toolbar did not take it away, the toolbar never activates) and types right Shift + key.
pub fn send_shortcut(h: Hwnd, shortcut: Shortcut) {
    // SAFETY: SetForegroundWindow accepts any handle; it may refuse, then the keys go to the
    // window in the foreground, which is the session window when the toolbar is shown.
    let _ = unsafe { SetForegroundWindow(hwnd(h)) };
    let scan = shortcut.scan_code();
    let inputs = [key(RIGHT_SHIFT_SCAN, false), key(scan, false), key(scan, true), key(RIGHT_SHIFT_SCAN, true)];
    // SAFETY: `inputs` is a valid slice of INPUT structures of the size passed.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

/// A visible or hidden top-level window of this process titled exactly `title`.
pub fn own_window(title: &str) -> Option<Hwnd> {
    struct Search {
        pid: u32,
        title: Vec<u16>,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(h: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the `Search` that `own_window` keeps alive during
        // `EnumWindows`, which calls this function on the same thread.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut owner = 0u32;
        // SAFETY: valid handle from EnumWindows, valid out pointer.
        unsafe { GetWindowThreadProcessId(h, Some(&raw mut owner)) };
        if owner != search.pid {
            return BOOL(1);
        }
        if title_of(h) == search.title {
            search.found = Some(h);
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut search = Search { pid: std::process::id(), title: title.encode_utf16().collect(), found: None };
    // SAFETY: `visit` only touches `search` through the pointer, which outlives the call.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    search.found.map(number)
}

/// Makes `h` a toolbar: no taskbar button, never activated by a click (the session keeps the
/// keyboard), rounded corners. Called on the UI thread that owns `h` (`SetWindowLongPtrW` sends
/// messages to the owning thread and waits for them).
pub fn prepare_toolbar(h: Hwnd) {
    let h = hwnd(h);
    // SAFETY: reading and writing the extended style of our own window.
    unsafe {
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let wanted =
            (style | WS_EX_NOACTIVATE.0 as isize | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        if wanted != style {
            SetWindowLongPtrW(h, GWL_EXSTYLE, wanted);
        }
    }
    let corner = DWMWCP_ROUND;
    // SAFETY: the attribute takes a DWM_WINDOW_CORNER_PREFERENCE of the size passed; older
    // Windows versions refuse it, which is fine.
    let _ = unsafe {
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        )
    };
}

/// Moves the toolbar `h` to `x, y` (screen pixels), above all other windows, without activating
/// it, and shows it.
///
/// Asynchronous (`SWP_ASYNCWINDOWPOS`): the watcher thread calls it for a window of the UI
/// thread and must never wait for that thread.
pub fn place_toolbar(h: Hwnd, x: i32, y: i32) {
    let flags = SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS;
    // SAFETY: SetWindowPos accepts any handle; failures (a closed window) are ignored.
    let _ = unsafe { SetWindowPos(hwnd(h), Some(HWND_TOPMOST), x, y, 0, 0, flags) };
}

/// Hides `h` without waiting for the thread that owns it.
pub fn hide(h: Hwnd) {
    // SAFETY: ShowWindowAsync accepts any handle.
    let _ = unsafe { ShowWindowAsync(hwnd(h), SW_HIDE) };
}

/// The outer rectangle of `h`.
pub fn window_rect(h: Hwnd) -> Option<Rect> {
    let mut r = RECT::default();
    // SAFETY: valid out pointer.
    unsafe { GetWindowRect(hwnd(h), &raw mut r) }.ok()?;
    Some(Rect::new(r.left, r.top, r.right, r.bottom))
}

/// Whether `h` is still a window.
pub fn is_window(h: Hwnd) -> bool {
    // SAFETY: IsWindow accepts any handle.
    unsafe { IsWindow(Some(hwnd(h))) }.as_bool()
}

/// Shows `h` again when it is minimized and brings it to the front. Asynchronous, because it is
/// called for windows of other threads (the main window from a watcher, FreeRDP's window from
/// the UI thread).
pub fn restore(h: Hwnd) {
    let h = hwnd(h);
    // SAFETY: plain window calls that accept any handle.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// The Windows frame of the main window in Latinum's colours: dark or light title bar in the
/// colour of the page.
pub fn style_main_window(h: Hwnd, dark: bool) {
    let h = hwnd(h);
    let dark_mode = BOOL::from(dark);
    // COLORREF is 0x00BBGGRR: #161616 or #f5f5f5, the page colour of the theme.
    let caption: u32 = if dark { 0x0016_1616 } else { 0x00f5_f5f5 };
    // SAFETY: each attribute takes a value of the size passed; Windows 10 refuses the caption
    // colour, which is fine.
    unsafe {
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_mode).cast(),
            size_of_val(&dark_mode) as u32,
        );
        let _ =
            DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, (&raw const caption).cast(), size_of_val(&caption) as u32);
    }
}

/// A message box for an error before or without the main window.
pub fn error_box(title: &str, text: &str) {
    let title = windows::core::HSTRING::from(title);
    let text = windows::core::HSTRING::from(text);
    // SAFETY: both strings live until the call returns; no owner window.
    unsafe {
        let _ = MessageBoxW(None, &text, &title, MB_OK | MB_ICONERROR);
    }
}

/// Opens a release page of Fenestra in the default browser; any other address is ignored
/// ([`crate::update::is_release_page`]).
pub fn open_url(url: &str) {
    if !crate::update::is_release_page(url) {
        return;
    }
    let url = windows::core::HSTRING::from(url);
    // SAFETY: the strings live until the call returns; no owner window, no parameters.
    unsafe {
        let _ = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            windows::core::w!("open"),
            &url,
            windows::core::PCWSTR::null(),
            windows::core::PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// How long a double click may take, in seconds, as set in Windows (500 ms by default).
pub fn double_click_time() -> Option<f64> {
    // SAFETY: GetDoubleClickTime takes no arguments and only reads a setting of the user.
    let ms = unsafe { GetDoubleClickTime() };
    (ms > 0).then(|| f64::from(ms) / 1000.0)
}
