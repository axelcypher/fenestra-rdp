//! A running connection: the FreeRDP process, its window and the toolbar over it.
//!
//! [`Session::start`] starts a watcher thread. Before every start of FreeRDP (also for *Neu
//! verbinden*) it checks that the computer answers on its port ([`reachable`], unless a gateway
//! is in between), then starts `freerdp-sdl3.exe /args-from:stdin`, writes the arguments (with
//! the password) to its standard input and closes it. Then it looks at the process every
//! [`TICK`]: whether it still runs, where its window is, whether the toolbar is to be shown and
//! where. The connection counts as connected only once the session window is open (the SDL
//! client opens it after the connection stands), never because of a dialog of the client.
//!
//! The watcher does the window work itself (Windows calls work from any thread), so the toolbar
//! follows the session even while Fenestra's main window is minimized and not drawn.
//!
//! The user interface reads the [`State`] and asks for actions through a [`Control`], which the
//! toolbar holds as well.

use std::collections::VecDeque;
use std::io::{BufRead as _, BufReader, ErrorKind, Read, Write as _};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::args::{ARGS_FROM_STDIN, redact};
use crate::config::ToolbarMode;
use crate::freerdp::{Process, Started};
use crate::platform::{self, Candidate, Hwnd, Shortcut};

/// How often the watcher looks at the process and its window.
pub const TICK: Duration = Duration::from_millis(150);

/// How long FreeRDP may take to end after it was asked to close, before it is stopped.
pub const CLOSE_GRACE: Duration = Duration::from_secs(5);

/// How long the check before the start waits for each address of the computer.
pub const REACH_TIMEOUT: Duration = Duration::from_secs(5);

/// How many lines of FreeRDP's output are kept for the error details.
const LOG_LINES: usize = 200;

/// How often the watcher tries to give a window of FreeRDP Fenestra's identity before it gives up.
const ADOPT_TRIES: u8 = 3;

/// How often the toolbar is put back on top while it is shown (another topmost window, such as
/// the full-screen session itself, may have moved above it).
const RAISE_EVERY: Duration = Duration::from_secs(1);

/// Produces the text FreeRDP reads from stdin: called for every start, so that a reconnection
/// reads the password from the Credential Manager again instead of keeping it in memory.
pub type Payload = Box<dyn Fn() -> Result<Zeroizing<String>, String> + Send>;

/// Called by the watcher when something changed that the user interface shows.
pub type Notify = Arc<dyn Fn(Event) + Send + Sync>;

/// What the watcher reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The state changed (window moved, …).
    Changed,
    /// The session window opened: the connection stands.
    Connected,
    /// The connection ended.
    Ended,
}

/// Where a connection is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Fenestra checks that the computer answers; FreeRDP does not run yet.
    Checking,
    /// FreeRDP runs, but no session window is open yet (connecting, asking for a password or
    /// about the certificate).
    Starting,
    /// The session window is open.
    Connected { since: Instant },
    /// FreeRDP has ended.
    Ended(Ending),
}

/// How a connection ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    /// FreeRDP's exit code; `None` when it could not be started or its end not be read.
    pub code: Option<i32>,
    /// Whether the user ended it (toolbar, main window).
    pub by_user: bool,
    /// Why FreeRDP could not be started or watched.
    pub error: Option<String>,
}

/// What the user interface and the toolbar ask the watcher to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Disconnect,
    Reconnect,
}

/// The state of a session, shared by the watcher, the main window and the toolbar.
#[derive(Debug)]
pub struct State {
    pub phase: Phase,
    /// The session window, when there is one.
    pub window: Option<Candidate>,
    /// The process id of the running FreeRDP.
    pub pid: Option<u32>,
    /// The last lines FreeRDP printed (passwords hidden).
    pub log: VecDeque<String>,
    /// Whether the toolbar stays open (the user pinned it).
    pub pinned: bool,
    /// The toolbar's window (the toolbar registers it from the UI thread,
    /// [`Control::set_toolbar_window`]) and whether the watcher shows it.
    pub toolbar: Option<Hwnd>,
    pub toolbar_shown: bool,
    /// How many times FreeRDP was started (1 + reconnections).
    pub starts: u32,
    requests: Vec<Request>,
    /// Whether a shortcut is being typed ([`Control::toggle_fullscreen`]).
    typing: bool,
}

impl State {
    fn push_log(&mut self, line: &str) {
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log.push_back(redact(line.trim_end()));
    }
}

/// The handle to a session's state and actions; cheap to clone (the toolbar holds one).
#[derive(Clone)]
pub struct Control {
    state: Arc<Mutex<State>>,
    notify: Notify,
}

impl std::fmt::Debug for Control {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Control").finish_non_exhaustive()
    }
}

impl Control {
    /// The state (locked while the guard lives; keep it short).
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn request(&self, request: Request) {
        self.state().requests.push(request);
    }

    /// Ends the connection: asks the session window to close (FreeRDP disconnects cleanly) and
    /// stops FreeRDP after [`CLOSE_GRACE`] when it is still running.
    pub fn disconnect(&self) {
        self.request(Request::Disconnect);
    }

    /// Ends the connection and starts it again with the same arguments (the password read anew).
    pub fn reconnect(&self) {
        self.request(Request::Reconnect);
    }

    /// Minimizes every window of the session.
    pub fn minimize(&self) {
        let Some(pid) = self.state().pid else { return };
        for h in platform::session_windows(pid) {
            platform::minimize(h);
        }
    }

    /// Switches between full screen and window (FreeRDP's shortcut).
    pub fn toggle_fullscreen(&self) {
        self.shortcut(Shortcut::Fullscreen);
    }

    /// Switches the grab of keyboard and mouse (FreeRDP's shortcut).
    pub fn toggle_grab(&self) {
        self.shortcut(Shortcut::Grab);
    }

    /// Sends `shortcut` on a thread of its own ([`platform::send_shortcut`] waits between the
    /// keys); a second click while one is being typed is ignored, so the keys never mix. A
    /// shortcut that could not be sent is noted in the log.
    fn shortcut(&self, shortcut: Shortcut) {
        let target = {
            let mut s = self.state();
            match (s.window.filter(|w| !w.minimized), s.pid) {
                (Some(w), Some(pid)) if !s.typing => {
                    s.typing = true;
                    Some((w.hwnd, pid))
                }
                _ => None,
            }
        };
        let Some((hwnd, pid)) = target else { return };
        let control = self.clone();
        let typing = std::thread::Builder::new().name("fenestra-shortcut".into()).spawn(move || {
            let result = platform::send_shortcut(hwnd, pid, shortcut);
            let mut s = control.state();
            s.typing = false;
            if let Err(e) = result {
                s.push_log(&e);
            }
        });
        if typing.is_err() {
            self.state().typing = false;
        }
    }

    /// The toolbar's own window, found and prepared by the toolbar on the UI thread; the watcher
    /// only moves and hides it, asynchronously.
    pub fn set_toolbar_window(&self, hwnd: Hwnd) {
        self.state().toolbar = Some(hwnd);
    }

    /// Pins the toolbar open or lets it hide again.
    pub fn set_pinned(&self, pinned: bool) {
        self.state().pinned = pinned;
        (self.notify)(Event::Changed);
    }
}

/// A connection started by Fenestra.
#[derive(Debug)]
pub struct Session {
    /// A number unique in this run of Fenestra (for the toolbar's window).
    pub id: u64,
    /// The name of the profile.
    pub profile: String,
    /// The toolbar of this session.
    pub toolbar: ToolbarMode,
    control: Control,
}

/// What a session starts.
pub struct Launch {
    /// `freerdp-sdl3.exe`.
    pub program: PathBuf,
    /// The lines FreeRDP reads from stdin, with the password.
    pub payload: Payload,
    /// Host and port checked before FreeRDP starts; `None` skips the check (gateway, proxy).
    pub reach: Option<(String, u16)>,
    /// The title of the session window ([`crate::args::window_title`]), matched exactly.
    pub title: String,
    /// Whether FreeRDP uses and checks its measurement of the monitors for these arguments
    /// ([`crate::args::measures_monitors`]).
    pub measures_monitors: bool,
    /// FreeRDP's version when known, for the log ([`platform::MonitorFallback::log_line`]).
    pub version: Option<(u32, u32, u32)>,
}

impl std::fmt::Debug for Launch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Not the payload: it produces the password.
        f.debug_struct("Launch")
            .field("program", &self.program)
            .field("reach", &self.reach)
            .field("title", &self.title)
            .field("measures_monitors", &self.measures_monitors)
            .field("version", &self.version)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Starts the watcher, which checks the computer and then starts FreeRDP
    /// (`program /args-from:stdin`) with what the payload produces. An error when the program
    /// is missing or the watcher cannot start; later errors end the session ([`Ending::error`]).
    pub fn start(
        id: u64,
        profile: String,
        toolbar: ToolbarMode,
        launch: Launch,
        notify: Notify,
    ) -> Result<Self, String> {
        let Launch { program, payload, reach, title, measures_monitors, version } = launch;
        if !program.is_file() {
            return Err(format!("{} wurde nicht gefunden.", program.display()));
        }
        let state = Arc::new(Mutex::new(State {
            phase: if reach.is_some() { Phase::Checking } else { Phase::Starting },
            window: None,
            pid: None,
            log: VecDeque::new(),
            pinned: toolbar == ToolbarMode::Pinned,
            toolbar: None,
            toolbar_shown: false,
            starts: 0,
            requests: Vec::new(),
            typing: false,
        }));
        let control = Control { state, notify };
        let watcher = Watcher {
            control: control.clone(),
            program,
            payload,
            reach,
            title,
            measures_monitors,
            version,
            toolbar_enabled: toolbar != ToolbarMode::Off,
        };
        std::thread::Builder::new()
            .name(format!("fenestra-session-{id}"))
            .spawn(move || watcher.begin())
            .map_err(|e| format!("Die Überwachung der Verbindung lässt sich nicht starten: {e}"))?;
        Ok(Self { id, profile, toolbar, control })
    }

    /// The handle to state and actions.
    pub fn control(&self) -> &Control {
        &self.control
    }

    /// The title of this session's toolbar window (how the toolbar finds its own window).
    pub fn toolbar_title(&self) -> String {
        toolbar_title(self.id)
    }
}

/// The title of the toolbar window of session `id`.
pub fn toolbar_title(id: u64) -> String {
    format!("Fenestra Toolbar {id}")
}

/// Whether `host` takes connections on `port`: a TCP connection to each of its addresses, at
/// most `timeout` each. The error says in plain words what failed.
pub fn reachable(host: &str, port: u16, timeout: Duration) -> Result<(), String> {
    let shown = if port == crate::config::DEFAULT_PORT { host.to_owned() } else { format!("{host}:{port}") };
    let addresses: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|_| format!("{host} ist unbekannt: Der Name lässt sich nicht auflösen."))?
        .collect();
    let mut last = None;
    for address in &addresses {
        match TcpStream::connect_timeout(address, timeout) {
            Ok(_) => return Ok(()),
            Err(e) => last = Some(e),
        }
    }
    Err(match last {
        None => format!("{host} ist unbekannt: Der Name lässt sich nicht auflösen."),
        Some(e) if e.kind() == ErrorKind::ConnectionRefused => format!(
            "{shown} lehnt die Verbindung ab: Auf Port {port} nimmt niemand an. Ist Remotedesktop dort eingeschaltet?"
        ),
        Some(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => format!(
            "{shown} antwortet nicht (nach {} Sekunden). Ist der Rechner eingeschaltet und im Netz erreichbar?",
            timeout.as_secs()
        ),
        Some(e) => format!("{shown} ist nicht erreichbar: {e}"),
    })
}

/// Starts FreeRDP and hands it the arguments; its output goes to the log of `control`, after a
/// line on the monitor `fallback` (with FreeRDP's `version`).
fn launch(
    program: &std::path::Path,
    payload: &Payload,
    fallback: &platform::MonitorFallback,
    version: Option<(u32, u32, u32)>,
    control: &Control,
) -> Result<Box<dyn Process>, String> {
    let text = payload()?;
    if let Some(line) = fallback.log_line(version) {
        control.state().push_log(&line);
    }
    let Started { process, mut stdin, stdout, stderr } =
        crate::freerdp::start(program, &[ARGS_FROM_STDIN], fallback.adds_variable())
            .map_err(|e| format!("{} lässt sich nicht starten: {e}", program.display()))?;
    if let Err(e) = stdin.write_all(text.as_bytes()).and_then(|()| stdin.flush()) {
        control.state().push_log(&format!("Die Argumente ließen sich nicht übergeben: {e}"));
    }
    // Closing stdin ends the arguments (FreeRDP reads to the end of the input).
    drop(stdin);
    drop(text);
    for stream in [stdout, stderr] {
        let log = control.clone();
        let _ = std::thread::Builder::new().name("fenestra-log".into()).spawn(move || read_log(stream, &log));
    }
    let mut state = control.state();
    state.pid = Some(process.id());
    state.starts += 1;
    state.phase = Phase::Starting;
    state.window = None;
    Ok(process)
}

/// Reads FreeRDP's output into the log line by line until the stream ends; a line that is not
/// UTF-8 (a Windows message in the ANSI code page) is kept with replacement characters.
fn read_log(stream: impl Read, log: &Control) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => log.state().push_log(&String::from_utf8_lossy(&line)),
        }
    }
}

/// The watcher thread of one session.
struct Watcher {
    control: Control,
    program: PathBuf,
    payload: Payload,
    reach: Option<(String, u16)>,
    title: String,
    measures_monitors: bool,
    version: Option<(u32, u32, u32)>,
    toolbar_enabled: bool,
}

/// What the watcher remembers between ticks.
#[derive(Default)]
struct Tick {
    close_asked: Option<Instant>,
    by_user: bool,
    reconnect: bool,
    placed: Option<(i32, i32)>,
    raised: Option<Instant>,
    /// FreeRDP's windows already given Fenestra's identity ([`platform::adopt_window`]), or
    /// given up on after [`ADOPT_TRIES`] failures.
    adopted: Vec<Hwnd>,
    /// FreeRDP's windows whose adoption failed so far, with the number of failures.
    failed: Vec<(Hwnd, u8)>,
}

impl Watcher {
    /// Checks the computer, starts FreeRDP and watches it.
    fn begin(self) {
        match self.check_and_launch() {
            Ok(child) => {
                (self.control.notify)(Event::Changed);
                self.run(child);
            }
            Err((by_user, error)) => self.end(None, by_user, error),
        }
    }

    /// Checks that the computer answers (unless a gateway is in between) and starts FreeRDP.
    /// `Err` says how the session ends instead: disconnected in the meantime (`true`, FreeRDP is
    /// not started) or with an error (the computer does not answer, FreeRDP does not start).
    fn check_and_launch(&self) -> Result<Box<dyn Process>, (bool, Option<String>)> {
        if let Some((host, port)) = self.reach.clone() {
            {
                let mut s = self.control.state();
                s.phase = Phase::Checking;
                s.window = None;
            }
            (self.control.notify)(Event::Changed);
            let (tx, rx) = mpsc::channel();
            let check = std::thread::Builder::new()
                .name("fenestra-reach".into())
                .spawn(move || drop(tx.send(reachable(&host, port, REACH_TIMEOUT))));
            // Without a thread for the check, FreeRDP itself finds out.
            if check.is_ok() {
                loop {
                    if self.disconnect_asked() {
                        return Err((true, None));
                    }
                    match rx.recv_timeout(TICK) {
                        Ok(Ok(())) | Err(RecvTimeoutError::Disconnected) => break,
                        Ok(Err(e)) => return Err((false, Some(e))),
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                }
            }
        }
        if self.disconnect_asked() {
            return Err((true, None));
        }
        let fallback = platform::MonitorFallback::decide(
            self.measures_monitors,
            std::env::var_os(platform::FREERDP_ENV.0).as_deref(),
            platform::monitor_dpis,
        );
        launch(&self.program, &self.payload, &fallback, self.version, &self.control).map_err(|e| (false, Some(e)))
    }

    /// Whether the user asked to disconnect before FreeRDP runs (other requests are void then).
    fn disconnect_asked(&self) -> bool {
        let mut s = self.control.state();
        let asked = s.requests.contains(&Request::Disconnect);
        s.requests.clear();
        asked
    }

    fn run(self, mut child: Box<dyn Process>) {
        let mut t = Tick::default();
        loop {
            match child.try_wait() {
                Ok(Some(code)) => {
                    if t.reconnect {
                        t = Tick::default();
                        self.hide_toolbar();
                        match self.check_and_launch() {
                            Ok(next) => {
                                child = next;
                                (self.control.notify)(Event::Changed);
                                continue;
                            }
                            Err((by_user, error)) => return self.end(None, by_user, error),
                        }
                    }
                    return self.end(code, t.by_user, None);
                }
                Ok(None) => {}
                Err(e) => return self.end(None, t.by_user, Some(e.to_string())),
            }
            self.handle_requests(child.as_mut(), &mut t);
            if let Some(asked) = t.close_asked
                && asked.elapsed() > CLOSE_GRACE
            {
                let _ = child.kill();
            }
            self.watch_window(&mut t);
            std::thread::sleep(TICK);
        }
    }

    fn handle_requests(&self, child: &mut dyn Process, t: &mut Tick) {
        let (requests, window, pid) = {
            let mut s = self.control.state();
            (std::mem::take(&mut s.requests), s.window, s.pid)
        };
        for request in requests {
            t.by_user = true;
            t.reconnect = request == Request::Reconnect;
            if t.close_asked.is_some() {
                continue;
            }
            t.close_asked = Some(Instant::now());
            match (window, pid) {
                (Some(_), Some(pid)) => {
                    for h in platform::session_windows(pid) {
                        platform::close(h);
                    }
                }
                // Still connecting: nothing to close, so FreeRDP is stopped.
                _ => {
                    let _ = child.kill();
                }
            }
        }
    }

    fn watch_window(&self, t: &mut Tick) {
        let Some(pid) = self.control.state().pid else { return };
        let candidates = platform::session_candidates(pid, &self.title);
        self.adopt_windows(&candidates, t);
        let window = platform::pick_session_window(&candidates);
        let event = {
            let mut s = self.control.state();
            let moved = s.window.map(|w| (w.client, w.minimized)) != window.map(|w| (w.client, w.minimized));
            s.window = window;
            if window.is_some() && s.phase == Phase::Starting {
                s.phase = Phase::Connected { since: Instant::now() };
                Some(Event::Connected)
            } else {
                moved.then_some(Event::Changed)
            }
        };
        if let Some(event) = event {
            (self.control.notify)(event);
        }
        if self.toolbar_enabled {
            self.place_toolbar(pid, window, t);
        }
    }

    /// Gives every new window of FreeRDP (session, dialogs, one per monitor) Fenestra's icon and
    /// identity in the taskbar ([`Self::adopt_with`]).
    fn adopt_windows(&self, candidates: &[Candidate], t: &mut Tick) {
        self.adopt_with(candidates, t, platform::adopt_window, platform::is_window);
    }

    /// Gives every window of FreeRDP Fenestra's icon and identity once (`adopt`), with up to
    /// [`ADOPT_TRIES`] tries a tick apart. Only the last failure goes to the log, and only while
    /// the window still exists (`exists`): a dialog that closed in between is no error.
    fn adopt_with(
        &self,
        candidates: &[Candidate],
        t: &mut Tick,
        adopt: impl Fn(Hwnd) -> Result<(), String>,
        exists: impl Fn(Hwnd) -> bool,
    ) {
        let open = |h: Hwnd| candidates.iter().any(|c| c.hwnd == h);
        t.adopted.retain(|h| open(*h));
        t.failed.retain(|(h, _)| open(*h));
        for c in candidates {
            if t.adopted.contains(&c.hwnd) {
                continue;
            }
            let error = adopt(c.hwnd).err();
            let failures = match (&error, t.failed.iter_mut().find(|(h, _)| *h == c.hwnd)) {
                (None, _) => 0,
                (Some(_), Some((_, n))) => {
                    *n += 1;
                    *n
                }
                (Some(_), None) => {
                    t.failed.push((c.hwnd, 1));
                    1
                }
            };
            if error.is_none() || failures >= ADOPT_TRIES {
                t.failed.retain(|(h, _)| *h != c.hwnd);
                t.adopted.push(c.hwnd);
            }
            if let Some(e) = error.filter(|_| failures >= ADOPT_TRIES && exists(c.hwnd)) {
                self.control.state().push_log(&e);
            }
        }
    }

    /// Shows the toolbar centered at the top of the session while the session is in the
    /// foreground and not minimized; hides it otherwise (it must not float over other programs).
    ///
    /// The toolbar belongs to the UI thread, which takes the state's lock in every frame: the
    /// lock is never held during a window call, and the calls on the toolbar are asynchronous.
    fn place_toolbar(&self, pid: u32, window: Option<Candidate>, t: &mut Tick) {
        let toolbar = self.control.state().toolbar;
        let Some(tb) = toolbar.filter(|h| platform::is_window(*h)) else { return };
        let foreground = platform::foreground_pid();
        let show = window.filter(|w| !w.minimized && t.close_asked.is_none()).filter(|_| foreground == Some(pid));
        match show {
            Some(w) => {
                let size = platform::window_rect(tb).map_or((0, 0), |r| (r.width(), r.height()));
                let origin = platform::toolbar_origin(w.client, size);
                let due = t.raised.is_none_or(|at| at.elapsed() > RAISE_EVERY);
                if t.placed != Some(origin) || due || !self.control.state().toolbar_shown {
                    platform::place_toolbar(tb, origin.0, origin.1);
                    t.placed = Some(origin);
                    t.raised = Some(Instant::now());
                    self.control.state().toolbar_shown = true;
                }
            }
            None => {
                if self.control.state().toolbar_shown {
                    self.hide_toolbar();
                    t.placed = None;
                }
            }
        }
    }

    fn hide_toolbar(&self) {
        let toolbar = {
            let mut s = self.control.state();
            s.toolbar_shown = false;
            s.toolbar
        };
        if let Some(tb) = toolbar {
            platform::hide(tb);
        }
    }

    fn end(&self, code: Option<i32>, by_user: bool, error: Option<String>) {
        self.hide_toolbar();
        {
            let mut s = self.control.state();
            if let Some(e) = &error {
                s.push_log(e);
            }
            s.phase = Phase::Ended(Ending { code, by_user, error });
            s.window = None;
            s.pid = None;
        }
        (self.control.notify)(Event::Ended);
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    /// A stand-in for FreeRDP: writes its arguments and stdin to `out`, prints a log line with a
    /// password in it and exits with `code`.
    fn fake_freerdp(dir: &std::path::Path, code: i32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let script = dir.join("fake-freerdp");
        let out = dir.join("out");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho \"argv: $*\" > '{o}'\ncat >> '{o}'\necho 'log /p:geheim'\nexit {code}\n",
                o = out.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    fn idle_state() -> State {
        State {
            phase: Phase::Starting,
            window: None,
            pid: None,
            log: VecDeque::new(),
            pinned: false,
            toolbar: None,
            toolbar_shown: false,
            starts: 0,
            requests: Vec::new(),
            typing: false,
        }
    }

    fn control_of(state: State) -> Control {
        Control { state: Arc::new(Mutex::new(state)), notify: Arc::new(|_| {}) }
    }

    fn session_window(hwnd: Hwnd, minimized: bool) -> Candidate {
        Candidate {
            hwnd,
            client: crate::platform::Rect::new(0, 0, 800, 600),
            minimized,
            fullscreen: false,
            titled: true,
        }
    }

    /// Waits until no shortcut is being typed any more (the thread of `Control::shortcut`).
    fn wait_until_typed(control: &Control) {
        let since = Instant::now();
        while control.state().typing {
            assert!(since.elapsed() < Duration::from_secs(5), "the shortcut thread did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_shortcut_needs_an_open_session_window() {
        for (window, pid) in
            [(None, Some(7)), (Some(session_window(1, true)), Some(7)), (Some(session_window(1, false)), None)]
        {
            let control = control_of(State { window, pid, ..idle_state() });
            control.toggle_fullscreen();
            let s = control.state();
            assert!(!s.typing && s.log.is_empty(), "{window:?} {pid:?}");
        }
    }

    #[test]
    fn a_shortcut_is_typed_on_a_thread_and_a_failure_is_logged() {
        let control = control_of(State { window: Some(session_window(1, false)), pid: Some(7), ..idle_state() });
        control.toggle_fullscreen();
        wait_until_typed(&control);
        // Outside Windows there are no shortcuts: the error ends up in the log.
        let log: Vec<String> = control.state().log.iter().cloned().collect();
        assert_eq!(log, ["Tastenkürzel gibt es nur unter Windows."]);
    }

    #[test]
    fn a_second_click_while_typing_is_ignored() {
        let control =
            control_of(State { window: Some(session_window(1, false)), pid: Some(7), typing: true, ..idle_state() });
        control.toggle_grab();
        std::thread::sleep(Duration::from_millis(50));
        let s = control.state();
        assert!(s.typing && s.log.is_empty());
    }

    #[test]
    fn every_window_of_freerdp_is_adopted_once() {
        let watcher = Watcher {
            control: control_of(idle_state()),
            program: PathBuf::new(),
            payload: Box::new(|| Ok(Zeroizing::new(String::new()))),
            reach: None,
            title: "Test - Fenestra".to_owned(),
            measures_monitors: false,
            version: None,
            toolbar_enabled: false,
        };
        let mut t = Tick::default();
        let dialog = Candidate { titled: false, ..session_window(1, false) };
        watcher.adopt_windows(&[dialog], &mut t);
        assert_eq!(t.adopted, [1]);
        watcher.adopt_windows(&[dialog, session_window(2, false)], &mut t);
        assert_eq!(t.adopted, [1, 2]);
        // The dialog closed: it is forgotten, the session window stays adopted.
        watcher.adopt_windows(&[session_window(2, false)], &mut t);
        assert_eq!(t.adopted, [2]);
        assert!(watcher.control.state().log.is_empty());
    }

    /// VT1-N6: a failed adoption is tried again; only the last failure of a window that still
    /// exists goes to the log, once.
    #[test]
    fn a_failed_adoption_is_retried_and_only_the_last_failure_is_logged() {
        let watcher = Watcher {
            control: control_of(idle_state()),
            program: PathBuf::new(),
            payload: Box::new(|| Ok(Zeroizing::new(String::new()))),
            reach: None,
            title: "Test - Fenestra".to_owned(),
            measures_monitors: false,
            version: None,
            toolbar_enabled: false,
        };
        let windows = [session_window(1, false), session_window(2, false), session_window(3, false)];
        let calls = std::cell::RefCell::new(Vec::new());
        // Window 1 succeeds on the second try, 2 never (but exists), 3 never (and closed).
        let adopt = |h: Hwnd| {
            calls.borrow_mut().push(h);
            let tries = calls.borrow().iter().filter(|c| **c == h).count();
            if h == 1 && tries == 2 { Ok(()) } else { Err(format!("Fenster {h} nicht zugeordnet")) }
        };
        let exists = |h: Hwnd| h != 3;
        let mut t = Tick::default();
        for _ in 0..5 {
            watcher.adopt_with(&windows, &mut t, adopt, exists);
        }
        assert_eq!(t.adopted, [1, 2, 3]);
        assert!(t.failed.is_empty());
        let tries = |h: Hwnd| calls.borrow().iter().filter(|c| **c == h).count();
        assert_eq!((tries(1), tries(2), tries(3)), (2, usize::from(ADOPT_TRIES), usize::from(ADOPT_TRIES)));
        let log: Vec<String> = watcher.control.state().log.iter().cloned().collect();
        assert_eq!(log, ["Fenster 2 nicht zugeordnet"]);
    }

    /// I1-N5: a line in the ANSI code page does not end the log.
    #[test]
    fn a_line_that_is_not_utf8_does_not_end_the_log() {
        let control = control_of(idle_state());
        read_log(&b"Fehler \xe4\ndanach /p:geheim\n"[..], &control);
        let log: Vec<String> = control.state().log.iter().cloned().collect();
        assert_eq!(log.len(), 2, "{log:?}");
        assert!(log[0].starts_with("Fehler "));
        assert!(log[1].starts_with("danach") && !log[1].contains("geheim"), "{log:?}");
    }

    fn launch(program: impl Into<PathBuf>, payload: Payload) -> Launch {
        Launch {
            program: program.into(),
            payload,
            reach: None,
            title: "Test - Fenestra".to_owned(),
            measures_monitors: false,
            version: None,
        }
    }

    fn wait_end(control: &Control) -> Ending {
        let started = Instant::now();
        loop {
            if let Phase::Ended(e) = &control.state().phase {
                return e.clone();
            }
            assert!(started.elapsed() < Duration::from_secs(10), "the session did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn the_password_goes_through_stdin_never_the_command_line() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = fake_freerdp(&dir, 154);
        let ended = Arc::new(Mutex::new(0));
        let seen = ended.clone();
        let notify: Notify = Arc::new(move |e| {
            if e == Event::Ended {
                *seen.lock().unwrap() += 1;
            }
        });
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n/u:u\n/p:geheim\n/f\n".to_owned())));
        let session =
            Session::start(1, "Test".into(), ToolbarMode::AutoHide, launch(program, payload), notify).unwrap();
        let ending = wait_end(session.control());
        assert_eq!(ending, Ending { code: Some(154), by_user: false, error: None });
        let out = std::fs::read_to_string(dir.join("out")).unwrap();
        assert_eq!(out, "argv: /args-from:stdin\n/v:pc\n/u:u\n/p:geheim\n/f\n");
        // The log threads may still be reading for a moment.
        std::thread::sleep(Duration::from_millis(200));
        let log: Vec<String> = session.control().state().log.iter().cloned().collect();
        assert!(log.iter().any(|l| l == "log /p:••••••"), "{log:?}");
        assert!(!log.iter().any(|l| l.contains("geheim")));
        assert_eq!(*ended.lock().unwrap(), 1);
        assert_eq!(session.toolbar_title(), "Fenestra Toolbar 1");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Before FreeRDP's own lines, the log says what Fenestra decided about the monitor fallback
    /// (monitor-64x64), only for a session in which FreeRDP measures the monitors. Elsewhere than
    /// on Windows no DPI are known, so the fallback stays off.
    #[test]
    fn the_log_starts_with_the_monitor_fallback_when_freerdp_measures() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-fallback-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = fake_freerdp(&dir, 0);
        for measures_monitors in [true, false] {
            let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n/f\n".to_owned())));
            let launch = Launch { measures_monitors, version: Some((3, 34, 1)), ..launch(&program, payload) };
            let session = Session::start(1, "Test".into(), ToolbarMode::Off, launch, Arc::new(|_| {})).unwrap();
            wait_end(session.control());
            std::thread::sleep(Duration::from_millis(200));
            let log: Vec<String> = session.control().state().log.iter().cloned().collect();
            let line = "Monitore messen: FreeRDP 3.34.1, DPI der Monitore unbekannt, Ausweichmessung aus \
                        (genau nur, wenn alle Monitore mit 100 % laufen).";
            if measures_monitors {
                assert_eq!(log.first().map(String::as_str), Some(line), "{log:?}");
            } else {
                assert!(!log.iter().any(|l| l.starts_with("Monitore messen")), "{log:?}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_program_is_an_error_at_start() {
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Ok(Zeroizing::new(String::new())));
        let err =
            Session::start(2, "x".into(), ToolbarMode::Off, launch("/does/not/exist", payload), notify).unwrap_err();
        assert!(err.contains("/does/not/exist"));
    }

    #[test]
    fn a_payload_error_ends_the_session_before_freerdp_runs() {
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Err("kein Passwort".to_owned()));
        let session = Session::start(3, "x".into(), ToolbarMode::Off, launch("/bin/true", payload), notify).unwrap();
        let ending = wait_end(session.control());
        assert_eq!(ending, Ending { code: None, by_user: false, error: Some("kein Passwort".into()) });
        assert_eq!(session.control().state().starts, 0);
    }

    /// The computer is checked before FreeRDP starts: an unreachable one ends the session with a
    /// plain message, and FreeRDP (here a script that would write a file) never runs.
    #[test]
    fn an_unreachable_computer_ends_the_session_before_freerdp_starts() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-reach-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = fake_freerdp(&dir, 0);
        // A port nobody listens on: bound once, then released.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = events.clone();
        let notify: Notify = Arc::new(move |e| seen.lock().unwrap().push(e));
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
        let launch = Launch { reach: Some(("127.0.0.1".into(), port)), ..launch(program, payload) };
        let session = Session::start(6, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
        assert!(matches!(session.control().state().phase, Phase::Checking | Phase::Ended(_)));
        let ending = wait_end(session.control());
        let error = ending.error.unwrap_or_default();
        assert!(error.contains("lehnt die Verbindung ab"), "{error}");
        assert!(!dir.join("out").exists(), "FreeRDP must not start");
        assert!(!events.lock().unwrap().contains(&Event::Connected));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_reachable_computer_starts_freerdp() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-reach-ok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = fake_freerdp(&dir, 0);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
        let launch = Launch { reach: Some(("127.0.0.1".into(), port)), ..launch(program, payload) };
        let session = Session::start(7, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
        let ending = wait_end(session.control());
        assert_eq!(ending, Ending { code: Some(0), by_user: false, error: None });
        assert!(dir.join("out").exists());
        drop(listener);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A port on 127.0.0.1 that takes no new connection: a listener that never accepts, its
    /// queue filled; further attempts hang until their timeout (Linux drops the SYN).
    fn silent_port() -> (std::net::TcpListener, Vec<TcpStream>, u16) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let mut held = Vec::new();
        for _ in 0..400 {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(50)) {
                Ok(s) => held.push(s),
                Err(_) => break,
            }
        }
        (listener, held, addr.port())
    }

    /// *Trennen* during the check ends the session at once as disconnected by the user, without
    /// waiting for the check; FreeRDP does not start. (From the review fix-list-connect 1.)
    #[test]
    fn a_disconnect_during_the_check_ends_at_once_without_freerdp() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = fake_freerdp(&dir, 0);
        let (_listener, _held, port) = silent_port();
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
        let launch = Launch { reach: Some(("127.0.0.1".into(), port)), ..launch(program, payload) };
        let session = Session::start(8, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(session.control().state().phase, Phase::Checking, "the check still runs");
        let asked = Instant::now();
        session.control().disconnect();
        let ending = wait_end(session.control());
        assert!(asked.elapsed() < Duration::from_secs(1), "ended at once, not after the check");
        assert_eq!(ending, Ending { code: None, by_user: true, error: None });
        assert!(!dir.join("out").exists(), "FreeRDP must not start");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// *Neu verbinden* checks the computer again: when it no longer answers, FreeRDP is not
    /// started a second time and the session ends with the message.
    #[test]
    fn a_reconnect_checks_the_computer_again() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-recheck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("hang");
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::write(&script, "#!/bin/sh\ncat > /dev/null\nexec sleep 30\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
        let launch = Launch { reach: Some(("127.0.0.1".into(), port)), ..launch(script, payload) };
        let session = Session::start(9, "x".into(), ToolbarMode::Off, launch, notify).unwrap();
        let started = Instant::now();
        while session.control().state().starts < 1 {
            assert!(started.elapsed() < Duration::from_secs(10), "no first start");
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(listener);
        session.control().reconnect();
        let ending = wait_end(session.control());
        assert!(ending.error.as_deref().is_some_and(|e| e.contains("lehnt die Verbindung ab")), "{ending:?}");
        assert_eq!(session.control().state().starts, 1, "FreeRDP must not start again");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reachability_messages_say_what_failed() {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let refused = reachable("127.0.0.1", port, REACH_TIMEOUT).unwrap_err();
        assert!(refused.starts_with(&format!("127.0.0.1:{port} lehnt")), "{refused}");
        let unknown = reachable("does-not-exist.invalid", 3389, REACH_TIMEOUT).unwrap_err();
        assert!(unknown.contains("does-not-exist.invalid"), "{unknown}");
    }

    #[test]
    fn disconnect_while_connecting_stops_freerdp() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-hang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("hang");
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::write(&script, "#!/bin/sh\ncat > /dev/null\nexec sleep 30\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(|| Ok(Zeroizing::new("/v:pc\n".to_owned())));
        let session = Session::start(4, "x".into(), ToolbarMode::Off, launch(script, payload), notify).unwrap();
        session.control().disconnect();
        let ending = wait_end(session.control());
        assert!(ending.by_user);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reconnect_starts_freerdp_again() {
        let dir = std::env::temp_dir().join(format!("fenestra-session-re-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("hang");
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::write(&script, "#!/bin/sh\ncat > /dev/null\nexec sleep 30\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let calls = Arc::new(Mutex::new(0));
        let counted = calls.clone();
        let notify: Notify = Arc::new(|_| {});
        let payload: Payload = Box::new(move || {
            *counted.lock().unwrap() += 1;
            Ok(Zeroizing::new("/v:pc\n".to_owned()))
        });
        let session = Session::start(5, "x".into(), ToolbarMode::Off, launch(script, payload), notify).unwrap();
        // FreeRDP starts in the watcher thread; a reconnect before that is void.
        let started = Instant::now();
        while session.control().state().starts < 1 {
            assert!(started.elapsed() < Duration::from_secs(10), "no first start");
            std::thread::sleep(Duration::from_millis(20));
        }
        session.control().reconnect();
        let started = Instant::now();
        while session.control().state().starts < 2 {
            assert!(started.elapsed() < Duration::from_secs(10), "no second start");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(*calls.lock().unwrap(), 2, "the payload (and the password) is produced anew");
        session.control().disconnect();
        let ending = wait_end(session.control());
        assert!(ending.by_user);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
