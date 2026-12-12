//! The Windows calls of [`super`].

use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, HWND, LPARAM, POINT, PROPERTYKEY, RECT, SetHandleInformation,
    WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow,
};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, STARTF_TITLEISAPPID, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, SendInput,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{SHStrDupW, SetCurrentProcessExplicitAppUserModelID};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, EnableMenuItem, EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetSystemMenu,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, ICON_BIG, ICON_SMALL,
    InternalGetWindowText, IsIconic, IsWindow, IsWindowVisible, IsZoomed, MB_ICONERROR, MB_OK, MF_BYCOMMAND,
    MF_ENABLED, MF_GRAYED, MessageBoxW, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
    SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetForegroundWindow, SetMenuDefaultItem, SetWindowLongPtrW, SetWindowPos, ShowWindowAsync, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_CLOSE, WM_SETICON, WM_SYSCOMMAND, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

use super::{Candidate, Hwnd, Rect, Shortcut};
use crate::freerdp::{Process, Started};

fn hwnd(h: Hwnd) -> HWND {
    HWND(h as *mut core::ffi::c_void)
}

fn number(h: HWND) -> Hwnd {
    h.0 as Hwnd
}

/// The title of `h`, read without a message to the window's thread (`InternalGetWindowText`;
/// `GetWindowTextW` would send `WM_GETTEXT` to our own windows and wait for the UI thread). The
/// buffer holds a title of `expected` UTF-16 units and more ([`super::title_capacity`]), so that an
/// exact comparison works for a title of any length.
fn title_of(h: HWND, expected: usize) -> Vec<u16> {
    let mut buf = vec![0u16; super::title_capacity(expected)];
    // SAFETY: `buf` is a valid buffer; the call writes at most its length and returns the count.
    let len = unsafe { InternalGetWindowText(h, &mut buf) };
    let len = usize::try_from(len).unwrap_or(0).min(buf.len());
    buf[..len].to_vec()
}

/// The visible top-level windows of the process `pid`, without the SDL client's measuring windows
/// ([`super::is_probe_title`]): Fenestra neither adopts nor minimizes a window that is measuring a
/// monitor.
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
        if owner != search.pid {
            return BOOL(1);
        }
        // SAFETY: as above.
        let visible = unsafe { IsWindowVisible(h) }.as_bool();
        if visible && !super::is_probe_title(&String::from_utf16_lossy(&title_of(h, 0))) {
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
    let expected = title.encode_utf16().count();
    windows_of(pid)
        .into_iter()
        .filter_map(|h| {
            // SAFETY: plain query of a window handle.
            let minimized = unsafe { IsIconic(h) }.as_bool();
            let client = if minimized { Rect::default() } else { client_rect(h)? };
            let fullscreen = !minimized && monitor_rect(h).is_some_and(|m| m == client);
            let titled = super::is_session_title(&String::from_utf16_lossy(&title_of(h, expected)), title);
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
/// right Shift + key with [`super::KEY_GAP`] between the events ([`super::type_shortcut`]).
/// Blocks for three pauses (150 ms), plus the wait for the foreground, so it runs on a thread of
/// its own.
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
    super::type_shortcut(
        shortcut.scan_code(),
        send_key,
        || std::thread::sleep(super::KEY_GAP),
        || foreground_pid() == Some(pid),
    )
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

/// A 32-bit icon from RGBA pixels ([`super::icon_bits`]).
fn create_icon(rgba: &[u8], width: u32, height: u32) -> Option<isize> {
    let (bgra, mask) = super::icon_bits(rgba, width, height)?;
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

/// A FreeRDP process started by [`spawn_as_fenestra`].
#[derive(Debug)]
struct AppProcess {
    handle: OwnedHandle,
    pid: u32,
}

impl AppProcess {
    fn raw(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }
}

impl Process for AppProcess {
    fn id(&self) -> u32 {
        self.pid
    }

    fn try_wait(&mut self) -> io::Result<Option<Option<i32>>> {
        // SAFETY: the handle is the process handle `self` owns; a timeout of 0 only polls.
        let event = unsafe { WaitForSingleObject(self.raw(), 0) };
        if event == WAIT_TIMEOUT {
            return Ok(None);
        }
        if event != WAIT_OBJECT_0 {
            return Err(io::Error::last_os_error());
        }
        let mut code = 0u32;
        // SAFETY: as above; `code` is a valid place for the exit code.
        unsafe { GetExitCodeProcess(self.raw(), &raw mut code) }.map_err(io_error)?;
        // As `ExitStatus::code` on Windows: the 32 bits as they are.
        Ok(Some(Some(i32::from_ne_bytes(code.to_ne_bytes()))))
    }

    fn kill(&mut self) -> io::Result<()> {
        // SAFETY: as in `try_wait`; terminating an ended process fails, which counts as done.
        match unsafe { TerminateProcess(self.raw(), 1) } {
            Ok(()) => Ok(()),
            Err(_) if self.try_wait()?.is_some() => Ok(()),
            Err(e) => Err(io_error(e)),
        }
    }
}

/// A Windows error as an `io::Error` with its Win32 code (`HRESULT_FROM_WIN32` undone), so that its
/// kind and its message are the usual ones (a missing program is `NotFound`).
fn io_error(e: windows::core::Error) -> io::Error {
    let code = u32::from_ne_bytes(e.code().0.to_ne_bytes());
    match i32::try_from(code & 0xFFFF) {
        Ok(win32) if code & 0xFFFF_0000 == 0x8007_0000 => io::Error::from_raw_os_error(win32),
        _ => io::Error::other(e.message()),
    }
}

/// A process attribute list, deleted when dropped (the buffer it lives in must outlive it).
struct AttributeList(LPPROC_THREAD_ATTRIBUTE_LIST);

impl Drop for AttributeList {
    fn drop(&mut self) {
        // SAFETY: the list was initialized by InitializeProcThreadAttributeList and its buffer
        // is still alive (declared before this guard).
        unsafe { DeleteProcThreadAttributeList(self.0) };
    }
}

/// `text` as a NUL-terminated UTF-16 string; an inner NUL would cut it short, so it is refused.
fn wide_z(text: &std::ffi::OsStr) -> io::Result<Vec<u16>> {
    let mut wide: Vec<u16> = text.encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Der Text enthält ein NUL-Zeichen."));
    }
    wide.push(0);
    Ok(wide)
}

/// The effective DPI of every monitor (the value SDL scales by), read as a per-monitor DPI aware
/// thread (so the values are real whatever awareness the process has); a monitor whose DPI
/// cannot be read counts as 0. For [`super::MonitorFallback::decide`].
pub fn monitor_dpis() -> Vec<u32> {
    unsafe extern "system" fn visit(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of the vector `monitor_dpis` keeps alive during
        // `EnumDisplayMonitors`, which calls this function on the same thread.
        let dpis = unsafe { &mut *(data.0 as *mut Vec<u32>) };
        let (mut x, mut y) = (0u32, 0u32);
        // SAFETY: `monitor` comes from EnumDisplayMonitors; `x` and `y` are valid out pointers.
        let read = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut x, &raw mut y) };
        dpis.push(if read.is_ok() { x } else { 0 });
        BOOL(1)
    }
    // SAFETY: only this thread's DPI awareness changes; it is set back below.
    let previous = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut dpis: Vec<u32> = Vec::new();
    // SAFETY: `visit` only touches `dpis` through the pointer, which outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(visit), LPARAM(&raw mut dpis as isize)) };
    if !previous.0.is_null() {
        // SAFETY: `previous` is the awareness this thread had before.
        unsafe { SetThreadDpiAwarenessContext(previous) };
    }
    dpis
}

/// Starts `program args` with its standard streams piped and without a console window
/// (`CREATE_NO_WINDOW`), as `std::process::Command` would, and hands it [`super::APP_ID`] from its
/// start (`STARTF_TITLEISAPPID`, `lpTitle`): every window FreeRDP opens joins Fenestra's taskbar
/// button at once, before [`adopt_window`] gets to it, so no button of FreeRDP flashes up.
///
/// FreeRDP gets Fenestra's environment, and [`super::FREERDP_ENV`] when `fallback`
/// ([`super::MonitorFallback::adds_variable`]) and the environment does not set it already.
///
/// Only the three pipe ends are inherited (`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`), never another
/// inheritable handle that a different thread of Fenestra holds at that moment (a query of
/// [`crate::freerdp::query`] keeping FreeRDP's pipe open would never see its end). The other way
/// round, a query started in the same instant may inherit an end of these pipes; that only
/// delays the end of FreeRDP's log by that query (at most ten seconds).
pub fn spawn_as_fenestra(program: &Path, args: &[&str], fallback: bool) -> io::Result<Started> {
    let (stdin_child, stdin) = io::pipe()?;
    let (stdout, stdout_child) = io::pipe()?;
    let (stderr, stderr_child) = io::pipe()?;
    let handles = [
        HANDLE(stdin_child.as_raw_handle()),
        HANDLE(stdout_child.as_raw_handle()),
        HANDLE(stderr_child.as_raw_handle()),
    ];
    for h in handles {
        // SAFETY: `h` is an open pipe handle this function owns; only its inherit flag changes.
        unsafe { SetHandleInformation(h, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }.map_err(io_error)?;
    }
    let mut size = 0usize;
    // SAFETY: only asks for the size of a list with one attribute; this first call fails by
    // design (ERROR_INSUFFICIENT_BUFFER) and sets `size`.
    let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &raw mut size) };
    let mut buffer = vec![0u64; size.div_ceil(size_of::<u64>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
    // SAFETY: `buffer` holds at least `size` bytes, aligned for the list.
    unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &raw mut size) }.map_err(io_error)?;
    let _list = AttributeList(list);
    // SAFETY: the list is initialized; `handles` is declared before the guard, so the array the
    // attribute points to lives until the list is deleted.
    unsafe {
        UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            Some(handles.as_ptr().cast()),
            size_of_val(&handles),
            None,
            None,
        )
    }
    .map_err(io_error)?;
    let application = wide_z(program.as_os_str())?;
    let mut command = wide_z(super::command_line(&program.to_string_lossy(), args).as_ref())?;
    let mut app_id = wide_z(super::APP_ID.as_ref())?;
    let vars: Vec<(Vec<u16>, Vec<u16>)> = super::child_environment(std::env::vars_os(), fallback)
        .into_iter()
        .map(|(name, value)| (name.encode_wide().collect(), value.encode_wide().collect()))
        .collect();
    let environment = super::environment_block(&vars);
    let mut info = STARTUPINFOEXW::default();
    info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    info.StartupInfo.dwFlags = STARTF_USESTDHANDLES | STARTF_TITLEISAPPID;
    info.StartupInfo.lpTitle = PWSTR(app_id.as_mut_ptr());
    info.StartupInfo.hStdInput = handles[0];
    info.StartupInfo.hStdOutput = handles[1];
    info.StartupInfo.hStdError = handles[2];
    info.lpAttributeList = list;
    let mut started = PROCESS_INFORMATION::default();
    // SAFETY: every string is NUL-terminated and lives until the call returns, the command line
    // is writable as CreateProcessW requires, the environment is a complete UTF-16 block (hence
    // CREATE_UNICODE_ENVIRONMENT) that lives until the call returns, `info` is a
    // complete STARTUPINFOEXW (hence EXTENDED_STARTUPINFO_PRESENT) and `started` receives the
    // handles.
    unsafe {
        CreateProcessW(
            PCWSTR(application.as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            true,
            CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
            Some(environment.as_ptr().cast()),
            PCWSTR::null(),
            &raw const info.StartupInfo,
            &raw mut started,
        )
    }
    .map_err(io_error)?;
    // SAFETY: the thread handle belongs to this function and is not needed.
    let _ = unsafe { CloseHandle(started.hThread) };
    // SAFETY: the process handle belongs to this function; OwnedHandle closes it.
    let handle = unsafe { OwnedHandle::from_raw_handle(started.hProcess.0) };
    // The child has its own copies now; closing ours lets FreeRDP see the end of its input.
    drop((stdin_child, stdout_child, stderr_child));
    Ok(Started {
        process: Box::new(AppProcess { handle, pid: started.dwProcessId }),
        stdin: Box::new(stdin),
        stdout: Box::new(stdout),
        stderr: Box::new(stderr),
    })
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
        if title_of(h, search.title.len()) == search.title {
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
    // Fenestra draws the toolbar's rounded lower corners itself; the upper ones touch the edge.
    let corner = DWMWCP_DONOTROUND;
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

/// The frame of the main window, which draws its own title bar: dark, rounded corners, the edge
/// of Latinum Glas (white at 10 % over `#161616`) and DWM's shadow (a frame of one pixel at the
/// bottom is enough for it; the top stays free, else Windows would draw its window buttons there).
pub fn prepare_main_window(h: Hwnd) {
    let h = hwnd(h);
    let dark = BOOL::from(true);
    let corner = DWMWCP_ROUND;
    // COLORREF is 0x00BBGGRR.
    let border: u32 = 0x002d_2d2d;
    let margins = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 };
    // SAFETY: each attribute takes a value of the size passed and `margins` lives for the call;
    // Windows 10 refuses the corner and the edge colour, which is fine.
    unsafe {
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of_val(&dark) as u32,
        );
        let _ = DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        );
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, (&raw const border).cast(), size_of_val(&border) as u32);
        let _ = DwmExtendFrameIntoClientArea(h, &raw const margins);
    }
}

/// Switches DWM's acrylic backdrop (the blurred desktop behind the window, Windows 11 22H2 and
/// later) on or off; returns whether the window has it now. Builds before [`super::ACRYLIC_BUILD`]
/// get no backdrop (some accept the attribute and draw nothing).
pub fn set_backdrop(h: Hwnd, on: bool) -> bool {
    let on = on && super::acrylic_supported(build_number());
    let kind = if on { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
    // SAFETY: the attribute takes a DWM_SYSTEMBACKDROP_TYPE of the size passed.
    unsafe {
        DwmSetWindowAttribute(hwnd(h), DWMWA_SYSTEMBACKDROP_TYPE, (&raw const kind).cast(), size_of_val(&kind) as u32)
    }
    .is_ok()
        && on
}

/// Windows' build number, from `RtlGetVersion` (unlike `GetVersionExW` not shimmed for
/// programs without a manifest); 0 when it fails.
fn build_number() -> u32 {
    let mut info = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    // SAFETY: `info` is a writable OSVERSIONINFOW whose size field is set, as the call expects.
    let status = unsafe { RtlGetVersion(&raw mut info) };
    if status.is_ok() { info.dwBuildNumber } else { 0 }
}

/// Shows the window menu of `h` (Wiederherstellen, Verschieben, … Schließen) at `x, y` (screen
/// pixels), as a right click on a title bar of Windows does, and runs the chosen entry.
pub fn show_window_menu(h: Hwnd, x: i32, y: i32) {
    let h = hwnd(h);
    // SAFETY: the window menu belongs to our own window; the menu calls accept its handle, and the
    // chosen command goes to the window as WM_SYSCOMMAND like a click in a Windows title bar.
    unsafe {
        let menu = GetSystemMenu(h, false);
        if menu.is_invalid() {
            return;
        }
        let maximized = IsZoomed(h).as_bool();
        let state = |enabled: bool| MF_BYCOMMAND | if enabled { MF_ENABLED } else { MF_GRAYED };
        let _ = EnableMenuItem(menu, SC_RESTORE, state(maximized));
        let _ = EnableMenuItem(menu, SC_MOVE, state(!maximized));
        let _ = EnableMenuItem(menu, SC_SIZE, state(!maximized));
        let _ = EnableMenuItem(menu, SC_MINIMIZE, state(true));
        let _ = EnableMenuItem(menu, SC_MAXIMIZE, state(!maximized));
        let _ = SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let command = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, x, y, None, h, None);
        if command.0 != 0 {
            let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(command.0 as usize), LPARAM(0));
        }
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

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::*;

    /// `sort.exe`, which every Windows has: it reads its input to the end and prints it sorted.
    fn sort() -> PathBuf {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join("System32").join("sort.exe")
    }

    fn wait_for_end(process: &mut dyn Process) -> Option<i32> {
        let since = Instant::now();
        loop {
            if let Some(code) = process.try_wait().unwrap() {
                return code;
            }
            assert!(since.elapsed() < Duration::from_secs(10), "the process did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_started_program_reads_its_input_to_the_end_and_its_output_comes_back() {
        let Started { mut process, mut stdin, mut stdout, stderr: _ } = spawn_as_fenestra(&sort(), &[], false).unwrap();
        assert!(process.id() > 0);
        stdin.write_all(b"b\r\na\r\n").unwrap();
        drop(stdin);
        let mut out = String::new();
        stdout.read_to_string(&mut out).unwrap();
        assert_eq!(out.split_whitespace().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(wait_for_end(process.as_mut()), Some(0));
    }

    #[test]
    fn a_running_program_is_stopped_and_stopping_it_again_is_no_error() {
        let Started { mut process, stdin, .. } = spawn_as_fenestra(&sort(), &[], false).unwrap();
        assert_eq!(process.try_wait().unwrap(), None, "sort waits for the end of its input");
        process.kill().unwrap();
        assert_eq!(wait_for_end(process.as_mut()), Some(1));
        process.kill().unwrap();
        drop(stdin);
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let error = spawn_as_fenestra(Path::new(r"C:\does\not\exist.exe"), &[], false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
    }

    /// The started program sees Fenestra's environment, and the monitor fallback (monitor-64x64)
    /// exactly when asked for, unless the user set it already. Only the passing on is tested
    /// here; the decision is [`super::super::MonitorFallback::decide`].
    #[test]
    fn a_started_program_gets_the_environment_and_the_monitor_fallback() {
        let root = std::env::var_os("SystemRoot");
        let windows = root.clone().unwrap_or_else(|| r"C:\Windows".into());
        let cmd = PathBuf::from(windows).join("System32").join("cmd.exe");
        let args = ["/d", "/c", "echo", "%FREERDP_WLROOTS_HACK%", "&", "echo", "%SystemRoot%"];
        let own = std::env::var("FREERDP_WLROOTS_HACK").ok();
        // cmd prints `%NAME%` itself for a variable that is not set.
        let root = root.map_or_else(|| "%SystemRoot%".to_owned(), |r| r.to_string_lossy().into_owned());
        for (fallback, added) in [(true, "1"), (false, "%FREERDP_WLROOTS_HACK%")] {
            let Started { mut process, stdin, mut stdout, stderr: _ } =
                spawn_as_fenestra(&cmd, &args, fallback).unwrap();
            drop(stdin);
            let mut out = String::new();
            stdout.read_to_string(&mut out).unwrap();
            let expected = own.as_deref().unwrap_or(added);
            let lines: Vec<&str> = out.lines().map(str::trim).collect();
            assert_eq!(lines, [expected, root.as_str()], "{fallback} {out:?}");
            assert_eq!(wait_for_end(process.as_mut()), Some(0));
        }
    }
}
