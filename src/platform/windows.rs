//! The Windows calls of [`super`].

use std::sync::OnceLock;
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{SHStrDupW, SetCurrentProcessExplicitAppUserModelID};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, HWND_TOPMOST, ICON_BIG, ICON_SMALL, InternalGetWindowText, IsIconic, IsWindow,
    IsWindowVisible, MB_ICONERROR, MB_OK, MessageBoxW, PostMessageW, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindowAsync, WM_CLOSE, WM_SETICON, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING};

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

/// Types one key event (scan code, down or up).
fn send_key(scan: u16, up: bool) {
    let inputs = [key(scan, up)];
    // SAFETY: `inputs` is a valid slice of INPUT structures of the size passed.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

/// Sends FreeRDP's shortcut to the session of the FreeRDP process `pid`: brings its window `h` to
/// the foreground if another program is there (the click on the toolbar does not take it away,
/// the toolbar never activates), waits up to [`super::FOREGROUND_WAIT`] for it, and then types
/// right Shift + key with [`super::KEY_GAP`] between the events. Blocks for about 200 ms, so it
/// runs on a thread of its own.
///
/// Sends nothing while another program is in the foreground, so that the keys never reach it;
/// once right Shift is down it is always released again.
pub fn send_shortcut(h: Hwnd, pid: u32, shortcut: Shortcut) -> Result<(), String> {
    if foreground_pid() != Some(pid) {
        // SAFETY: SetForegroundWindow accepts any handle; Windows may refuse it.
        let _ = unsafe { SetForegroundWindow(hwnd(h)) };
        let since = Instant::now();
        while foreground_pid() != Some(pid) {
            if since.elapsed() > super::FOREGROUND_WAIT {
                return Err(
                    "Die Sitzung ließ sich nicht in den Vordergrund holen; das Tastenkürzel wurde nicht gesendet."
                        .to_owned(),
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    let scan = shortcut.scan_code();
    send_key(RIGHT_SHIFT_SCAN, false);
    std::thread::sleep(super::KEY_GAP);
    if foreground_pid() != Some(pid) {
        send_key(RIGHT_SHIFT_SCAN, true);
        return Err("Ein anderes Programm kam in den Vordergrund; das Tastenkürzel wurde abgebrochen.".to_owned());
    }
    send_key(scan, false);
    std::thread::sleep(super::KEY_GAP);
    send_key(scan, true);
    std::thread::sleep(super::KEY_GAP);
    send_key(RIGHT_SHIFT_SCAN, true);
    Ok(())
}

/// Fenestra's icon as a Windows icon, made once by [`set_app_identity`]; kept until Fenestra ends
/// (icons are shared by all programs of the session, FreeRDP's windows show it).
static ICON: OnceLock<isize> = OnceLock::new();

/// Takes [`super::APP_ID`] for this process and makes Fenestra's icon (RGBA, `width` × `height`)
/// for FreeRDP's windows. Called once before the first window opens.
pub fn set_app_identity(rgba: &[u8], width: u32, height: u32) {
    let id = HSTRING::from(super::APP_ID);
    // SAFETY: `id` lives until the call returns; a refusal leaves Windows' own grouping.
    let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&id) };
    if let Some(icon) = create_icon(rgba, width, height) {
        let _ = ICON.set(icon);
    }
}

/// A 32-bit icon from RGBA pixels (the alpha channel makes the shape, the AND mask is empty).
fn create_icon(rgba: &[u8], width: u32, height: u32) -> Option<isize> {
    let pixels = usize::try_from(width).ok()?.checked_mul(usize::try_from(height).ok()?)?;
    if pixels == 0 || rgba.len() != pixels.checked_mul(4)? {
        return None;
    }
    let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    // The AND mask has one bit per pixel, each row padded to 16 bits.
    let row = usize::try_from(width.div_ceil(16) * 2).ok()?;
    let mask = vec![0u8; row.checked_mul(usize::try_from(height).ok()?)?];
    let (w, h) = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
    // SAFETY: both buffers have the sizes CreateIcon reads for a 32-bit icon of w × h pixels.
    let icon = unsafe { CreateIcon(None, w, h, 1, 32, mask.as_ptr(), bgra.as_ptr()) }.ok()?;
    Some(icon.0 as isize)
}

/// COM for the calls of one function on this thread; uninitialized again when dropped if this
/// call initialized it.
struct Com(bool);

impl Com {
    fn init() -> Self {
        // SAFETY: plain initialization for this thread; an apartment of another kind already set
        // up (RPC_E_CHANGED_MODE) is left as it is.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        Self(initialized)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balances the successful CoInitializeEx of `init` on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Sets the text property `key` of a window's property store.
fn set_text(store: &IPropertyStore, key: &PROPERTYKEY, value: &str) -> windows::core::Result<()> {
    let wide = HSTRING::from(value);
    // SAFETY: SHStrDupW copies the string into memory from CoTaskMemAlloc, which PropVariantClear
    // frees below.
    let copy = unsafe { SHStrDupW(&wide) }?;
    let mut value = PROPVARIANT::default();
    // SAFETY: writes type and string of a zeroed PROPVARIANT (plain data, nothing to drop); the
    // PROPVARIANT owns the copy from here on.
    unsafe {
        (*value.Anonymous.Anonymous).vt = VT_LPWSTR;
        (*value.Anonymous.Anonymous).Anonymous.pwszVal = copy;
    }
    // SAFETY: key and value are valid for the call; the store keeps its own copy.
    let result = unsafe { store.SetValue(key, &raw const value) };
    // SAFETY: frees the copy; `value` is not used afterwards.
    let _ = unsafe { PropVariantClear(&raw mut value) };
    result
}

/// `"<path of fenestra.exe>"`, what a pinned session window starts.
fn relaunch_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// Makes the FreeRDP window `h` look like Fenestra's in the taskbar: [`super::APP_ID`] (its
/// button joins Fenestra's), Fenestra as what pinning it starts, and Fenestra's icon.
///
/// The properties are not removed when the window closes (Microsoft asks for that to free them):
/// FreeRDP closes its windows itself, and removing them before Fenestra asks it to close would
/// show FreeRDP's own button for a moment. What stays is a few bytes per window.
pub fn adopt_window(h: Hwnd) -> Result<(), String> {
    let h = hwnd(h);
    if let Some(&icon) = ICON.get() {
        for size in [ICON_SMALL, ICON_BIG] {
            // SAFETY: posting WM_SETICON with our icon to a window of another process; the icon
            // lives until Fenestra ends. Posted, so a hanging FreeRDP cannot hold the watcher.
            let _ = unsafe { PostMessageW(Some(h), WM_SETICON, WPARAM(size as usize), LPARAM(icon)) };
        }
    }
    let _com = Com::init();
    let named = || -> windows::core::Result<()> {
        // SAFETY: SHGetPropertyStoreForWindow accepts any window handle and fails for a vanished
        // one; COM is initialized above and outlives the store.
        let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(h) }?;
        if let Some(command) = relaunch_command() {
            set_text(&store, &PKEY_AppUserModel_RelaunchCommand, &command)?;
            set_text(&store, &PKEY_AppUserModel_RelaunchDisplayNameResource, super::APP_NAME)?;
        }
        set_text(&store, &PKEY_AppUserModel_ID, super::APP_ID)
    };
    named().map_err(|e| format!("Das Fenster von FreeRDP ließ sich nicht Fenestra zuordnen: {e}"))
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
