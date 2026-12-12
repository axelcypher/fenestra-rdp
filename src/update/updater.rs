//! The updater thread: it checks on a schedule and on request, remembers what it found in
//! `update.json` next to the configuration, and downloads, checks and installs a release after
//! the user confirmed it. The window reads its [`Status`] and sends it commands ([`Handle`]).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::http::{Http, HttpRequest, HttpResponse, TOKEN_HOST, Token};
use super::{
    CHECK_DEADLINE, CHECKSUM_FILE, CREDENTIAL, DOWNLOAD_DEADLINE, MAX_API_SIZE, MAX_CHECKSUM_SIZE, MAX_PROGRAM_SIZE,
    RELEASES_API_URL, REPOSITORY, ReleaseInfo, STARTUP_DELAY, Version, expected_sha256, interval_secs,
    is_storage_redirect, moved, parse_https_url, refused, replace, select_release, sha256_hex,
};
use crate::config::UpdateSettings;
use crate::credentials::CredentialStore;

/// `Accept` of the list of releases.
const API_JSON: &str = "application/vnd.github+json";
/// `Accept` of a file of a release (the API answers with a redirect to it).
const API_FILE: &str = "application/octet-stream";
/// Format version of `update.json`.
const STATE_VERSION: u32 = 1;
/// Largest `update.json` read.
const MAX_STATE_SIZE: u64 = 1024 * 1024;
/// A last check this far in the future means the clock was set back: check again.
const CLOCK_SKEW_SECS: u64 = 86_400;
/// The first retry after a failed check; every further failure doubles it, up to the interval.
const FIRST_RETRY_SECS: u64 = 300;
/// The thread looks at the clock at least this often (sleep and clock changes).
const MAX_WAIT: Duration = Duration::from_secs(3600);
/// Progress is shown at most this often.
const PROGRESS_STEP: Duration = Duration::from_millis(100);

/// What the updater is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Activity {
    /// Waiting for the next check.
    #[default]
    Idle,
    /// Asking GitHub for the releases.
    Checking,
    /// Downloading and checking the new program.
    Downloading,
    /// Putting it in place of the running one.
    Installing,
}

/// What the window shows about updates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub activity: Activity,
    /// The newest release that is newer than the running version (from the last good check).
    pub available: Option<ReleaseInfo>,
    /// A version this process found that was never announced before: the window says so once,
    /// until it is dismissed ([`Handle::dismiss`]).
    pub announce: Option<String>,
    /// When the last check succeeded (Unix time).
    pub last_check: Option<u64>,
    /// When the next automatic check is due (`None` while they are off).
    pub next_check: Option<u64>,
    /// Why the last check failed (cleared by the next good one).
    pub last_error: Option<String>,
    /// Why the last installation failed.
    pub install_error: Option<String>,
    /// Bytes of the program downloaded so far, and its size once known.
    pub downloaded: u64,
    pub total: Option<u64>,
    /// Whether the last request sent the token of [`CREDENTIAL`]; `None` before the first.
    pub token: Option<bool>,
    /// Why this copy cannot put a new version in place of itself (the release page is offered
    /// instead); `None` when it can.
    pub not_installable: Option<String>,
    /// The new program is in place: the window starts it and closes.
    pub restart: Option<PathBuf>,
}

/// What the updater needs from the system (a fake one in the tests).
pub trait System: Send {
    /// The token of [`CREDENTIAL`], read anew for every request (it can be stored meanwhile).
    fn token(&self) -> Option<Token>;
    /// Now, as Unix time.
    fn now(&self) -> u64;
    /// Why this copy cannot replace itself; `None` when it can.
    fn not_installable(&self) -> Option<String>;
    /// Puts `data` (with the checksum `sha256`) in place of the running program and returns the
    /// program to start.
    fn install(&mut self, data: &[u8], sha256: &str) -> Result<PathBuf, String>;
}

/// The real system: the Credential Manager, the clock and the running program's file.
#[derive(Debug)]
pub struct LocalSystem {
    store: Arc<dyn CredentialStore>,
    program: Option<PathBuf>,
}

impl LocalSystem {
    pub fn new(store: Arc<dyn CredentialStore>) -> Self {
        Self { store, program: std::env::current_exe().ok() }
    }
}

impl System for LocalSystem {
    fn token(&self) -> Option<Token> {
        let blob = self.store.read_raw(CREDENTIAL).ok().flatten()?;
        Token::from_credential_blob(&blob)
    }

    fn now(&self) -> u64 {
        unix_now()
    }

    fn not_installable(&self) -> Option<String> {
        if cfg!(debug_assertions) || !cfg!(windows) {
            Some("Diese Fenestra ist ein Entwicklungsbuild und ersetzt sich nicht selbst.".into())
        } else if self.program.is_none() {
            Some("Der Ordner von Fenestra ist unbekannt.".into())
        } else {
            None
        }
    }

    fn install(&mut self, data: &[u8], sha256: &str) -> Result<PathBuf, String> {
        let program = self.program.clone().ok_or("Der Ordner von Fenestra ist unbekannt.")?;
        replace::replace_program(&program, data, sha256)?;
        Ok(program)
    }
}

/// Now, as Unix time.
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// What `update.json` keeps between two starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct SavedState {
    version: u32,
    /// The release offered.
    release: Option<ReleaseInfo>,
    /// The last version announced (each is announced once).
    announced: Option<String>,
    /// When the last check succeeded.
    last_check: Option<u64>,
    /// The `ETag` of the last list of releases, and the channel and running version it was
    /// selected for (an older copy with the same file must not take its 304 as „up to date“).
    etag: Option<String>,
    etag_channel: Option<crate::config::UpdateChannel>,
    etag_version: Option<String>,
}

impl SavedState {
    fn load(path: &Path) -> Self {
        let read = std::fs::File::open(path).and_then(|file| {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::Read::take(file, MAX_STATE_SIZE), &mut text)?;
            Ok(text)
        });
        read.ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    /// Writes the file through a temporary one (a crash leaves the old one); errors only cost a
    /// second announcement or an early check.
    fn save(&self, path: &Path) {
        let Ok(text) = serde_json::to_string_pretty(&Self { version: STATE_VERSION, ..self.clone() }) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// When the next check is due (Unix time; a time `<= now` means now): an interval after the last
/// good one, at once without one (or when the clock was set back behind it). After failures the
/// next try comes [`retry_delay`] after the last one. Never before `not_before` (the delay after
/// the start).
pub fn next_check(
    interval: u64,
    last_check: Option<u64>,
    failures: u32,
    last_failure: Option<u64>,
    not_before: u64,
    now: u64,
) -> u64 {
    let due = match last_check {
        Some(t) if t <= now.saturating_add(CLOCK_SKEW_SECS) => t.saturating_add(interval),
        _ => 0,
    };
    let due = match last_failure {
        Some(failed) if failures > 0 && failed >= due => failed.saturating_add(retry_delay(failures, interval)),
        _ => due,
    };
    due.max(not_before)
}

/// The wait after `failures` failed checks in a row: 5 minutes, doubled for each further one, at
/// most the interval.
pub fn retry_delay(failures: u32, interval: u64) -> u64 {
    (FIRST_RETRY_SECS << failures.saturating_sub(1).min(16)).min(interval)
}

fn lock(shared: &Mutex<Status>) -> MutexGuard<'_, Status> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `status` is a redirect.
fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// What the window asks of the updater.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Check now.
    Check,
    /// The settings changed.
    Configure(UpdateSettings),
    /// Download and install this version (the user confirmed it).
    Install(String),
}

/// The updater's state; it runs on its own thread ([`Handle::start`]).
pub struct Updater {
    http: Box<dyn Http>,
    system: Box<dyn System>,
    state_path: Option<PathBuf>,
    saved: SavedState,
    settings: UpdateSettings,
    current: Version,
    shared: Arc<Mutex<Status>>,
    notify: Arc<dyn Fn() + Send + Sync>,
    failures: u32,
    last_failure: Option<u64>,
    not_before: u64,
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater").field("current", &self.current).finish_non_exhaustive()
    }
}

impl Updater {
    /// The updater of the running version `current`. It reads `state_path`; a release kept
    /// there counts only when it is genuine and still offered (no second announcement).
    pub fn new(
        settings: UpdateSettings,
        current: Version,
        http: Box<dyn Http>,
        system: Box<dyn System>,
        state_path: Option<PathBuf>,
        notify: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let mut saved = state_path.as_deref().map(SavedState::load).unwrap_or_default();
        saved.release = saved.release.take().filter(|r| r.is_genuine() && r.offered(&current, settings.channel));
        let not_before = system.now().saturating_add(STARTUP_DELAY.as_secs());
        let shared = Arc::new(Mutex::new(Status { not_installable: system.not_installable(), ..Status::default() }));
        let mut updater = Self {
            http,
            system,
            state_path,
            saved,
            settings,
            current,
            shared,
            notify,
            failures: 0,
            last_failure: None,
            not_before,
        };
        updater.publish();
        updater
    }

    /// The status the window reads.
    pub fn shared(&self) -> Arc<Mutex<Status>> {
        Arc::clone(&self.shared)
    }

    /// When the next automatic check is due (`None` while they are off).
    pub fn next_due(&self, now: u64) -> Option<u64> {
        self.settings.enabled.then(|| {
            next_check(
                interval_secs(self.settings.interval_hours),
                self.saved.last_check,
                self.failures,
                self.last_failure,
                self.not_before,
                now,
            )
        })
    }

    /// Copies what the window shows to the shared status and wakes the window.
    fn publish(&mut self) {
        let next = self.next_due(self.system.now());
        {
            let mut s = lock(&self.shared);
            s.available.clone_from(&self.saved.release);
            s.last_check = self.saved.last_check;
            s.next_check = next;
        }
        (self.notify)();
    }

    fn set_activity(&mut self, activity: Activity) {
        lock(&self.shared).activity = activity;
        self.publish();
    }

    fn save(&self) {
        if let Some(path) = &self.state_path {
            self.saved.save(path);
        }
    }

    /// Sets the release offered; a version never announced before is announced.
    fn set_release(&mut self, release: Option<ReleaseInfo>) {
        let after = release.as_ref().map(|r| r.version.clone());
        self.saved.release = release;
        let mut s = lock(&self.shared);
        if after.is_some() && self.saved.announced != after {
            self.saved.announced.clone_from(&after);
            s.announce.clone_from(&after);
        } else if s.announce.is_some() && s.announce != after {
            s.announce = None;
        }
    }

    /// Applies changed settings. Another channel selects the list anew at the next check.
    pub fn configure(&mut self, settings: UpdateSettings) {
        if settings.channel != self.settings.channel {
            self.saved.last_check = None;
            self.saved.etag = None;
            let keep = self.saved.release.clone().filter(|r| r.offered(&self.current, settings.channel));
            self.set_release(keep);
            self.failures = 0;
            self.last_failure = None;
        }
        self.settings = settings;
        self.save();
        self.publish();
    }

    /// Asks GitHub for the releases (on the schedule or on request).
    pub fn check(&mut self) {
        self.set_activity(Activity::Checking);
        let now = self.system.now();
        match self.fetch() {
            Ok(release) => {
                self.saved.last_check = Some(now);
                self.failures = 0;
                self.last_failure = None;
                lock(&self.shared).last_error = None;
                self.set_release(release);
            }
            Err(e) => {
                self.failures = self.failures.saturating_add(1);
                self.last_failure = Some(now);
                lock(&self.shared).last_error = Some(e);
            }
        }
        self.save();
        self.set_activity(Activity::Idle);
    }

    /// The token for this request; the status says whether one is used (never which).
    fn token(&mut self) -> Option<Token> {
        let token = self.system.token();
        lock(&self.shared).token = Some(token.is_some());
        token
    }

    fn fetch(&mut self) -> Result<Option<ReleaseInfo>, String> {
        let channel = self.settings.channel;
        let running = self.current.to_string();
        let etag =
            self.saved.etag.clone().filter(|_| {
                self.saved.etag_channel == Some(channel) && self.saved.etag_version.as_ref() == Some(&running)
            });
        let token = self.token();
        let signed_in = token.is_some();
        let request = HttpRequest {
            url: RELEASES_API_URL.to_owned(),
            etag,
            accept: Some(API_JSON),
            token,
            max_size: MAX_API_SIZE,
            deadline: CHECK_DEADLINE,
        };
        let response = self.http.get(&request, &mut |_, _| {})?;
        match response.status {
            200 => {
                let release = select_release(&response.body, channel, &self.current)?;
                self.saved.etag = response.etag;
                self.saved.etag_channel = Some(channel);
                self.saved.etag_version = Some(running);
                Ok(release)
            }
            304 => Ok(self.saved.release.clone().filter(|r| r.offered(&self.current, channel))),
            status if is_redirect(status) => Err(moved(status)),
            status => Err(refused(status, signed_in, &format!("die Releases von {REPOSITORY}"))
                .unwrap_or_else(|| format!("GitHub antwortet mit Status {status}."))),
        }
    }

    /// Downloads a file of a release from its API address `url`: with the token and
    /// `Accept: application/octet-stream`. GitHub answers with a redirect to its storage (or,
    /// rarely, with the file); the redirect is followed only to [`is_storage_redirect`]
    /// addresses, without the token (the address is signed), and must answer with the file.
    fn fetch_asset(
        &mut self,
        url: &str,
        file: &str,
        max_size: usize,
        deadline: Duration,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<HttpResponse, String> {
        let started = Instant::now();
        let token = self.token();
        let signed_in = token.is_some();
        let request =
            HttpRequest { url: url.to_owned(), accept: Some(API_FILE), token, max_size, deadline, etag: None };
        let response = self.http.get(&request, progress)?;
        if let Some(e) = refused(response.status, signed_in, &format!("{file} des Releases")) {
            return Err(e);
        }
        if !is_redirect(response.status) {
            return Ok(response);
        }
        let location = response.location.unwrap_or_default();
        if !is_storage_redirect(&location) {
            let host = parse_https_url(&location).map_or(location.clone(), |u| u.host);
            if host == TOKEN_HOST {
                return Err(moved(response.status));
            }
            return Err(format!(
                "GitHub schickt den Download von {file} an „{host}“, das ist nicht GitHubs Speicher. Nichts wurde \
                 installiert."
            ));
        }
        let left = deadline.saturating_sub(started.elapsed());
        if left.is_zero() {
            return Err(format!("{file} kam nicht innerhalb von {} Sekunden an.", deadline.as_secs()));
        }
        let request = HttpRequest { url: location, max_size, deadline: left, ..HttpRequest::default() };
        self.http.get(&request, progress)
    }

    /// Downloads, checks and installs `version`, which the user confirmed.
    pub fn install(&mut self, version: &str) {
        if lock(&self.shared).restart.is_some() {
            return;
        }
        let release = self.saved.release.clone().filter(|r| r.version == version);
        let result = match (release, self.system.not_installable()) {
            (_, Some(why)) => Err(why),
            (None, None) => Err(format!("Version {version} wird nicht mehr angeboten.")),
            (Some(release), None) => self.download_and_install(&release),
        };
        match result {
            Ok(program) => {
                let mut s = lock(&self.shared);
                s.install_error = None;
                s.restart = Some(program);
            }
            Err(e) => lock(&self.shared).install_error = Some(e),
        }
        self.set_activity(Activity::Idle);
    }

    fn download_and_install(&mut self, release: &ReleaseInfo) -> Result<PathBuf, String> {
        {
            let mut s = lock(&self.shared);
            s.install_error = None;
            s.downloaded = 0;
            s.total = (release.program_size > 0).then_some(release.program_size);
        }
        self.set_activity(Activity::Downloading);
        let sums = self.fetch_asset(
            &release.checksums_asset,
            CHECKSUM_FILE,
            MAX_CHECKSUM_SIZE,
            CHECK_DEADLINE,
            &mut |_, _| {},
        )?;
        if sums.status != 200 {
            return Err(format!("{CHECKSUM_FILE} ließ sich nicht laden (Status {}).", sums.status));
        }
        let expected = expected_sha256(&String::from_utf8_lossy(&sums.body), &release.program)
            .ok_or_else(|| format!("{CHECKSUM_FILE} nennt keine Prüfsumme für {}.", release.program))?;
        let shared = Arc::clone(&self.shared);
        let notify = Arc::clone(&self.notify);
        let mut shown = Instant::now();
        let mut progress = |done: u64, total: Option<u64>| {
            {
                let mut s = lock(&shared);
                s.downloaded = done;
                if total.is_some() {
                    s.total = total;
                }
            }
            if shown.elapsed() >= PROGRESS_STEP {
                shown = Instant::now();
                notify();
            }
        };
        // Never more than the size the release names (is_genuine: 1 byte up to MAX_PROGRAM_SIZE).
        let limit = usize::try_from(release.program_size).unwrap_or(MAX_PROGRAM_SIZE).min(MAX_PROGRAM_SIZE);
        let program =
            self.fetch_asset(&release.program_asset, &release.program, limit, DOWNLOAD_DEADLINE, &mut progress)?;
        if program.status != 200 {
            return Err(format!("{} ließ sich nicht laden (Status {}).", release.program, program.status));
        }
        lock(&self.shared).downloaded = program.body.len() as u64;
        if program.body.len() as u64 != release.program_size {
            return Err(format!(
                "{} hat {} Bytes statt {}; nichts wurde installiert.",
                release.program,
                program.body.len(),
                release.program_size
            ));
        }
        let actual = sha256_hex(&program.body);
        if actual != expected {
            return Err(format!(
                "{} passt nicht zu seiner Prüfsumme in {CHECKSUM_FILE}; nichts wurde installiert.",
                release.program
            ));
        }
        self.set_activity(Activity::Installing);
        self.system.install(&program.body, &expected)
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Check => self.check(),
            Command::Configure(settings) => self.configure(settings),
            Command::Install(version) => self.install(&version),
        }
    }

    /// Checks when due and carries out commands until the window is gone.
    pub fn run(mut self, commands: &Receiver<Command>) {
        loop {
            let now = self.system.now();
            let wait = match self.next_due(now) {
                Some(due) if due <= now => {
                    self.check();
                    continue;
                }
                Some(due) => Duration::from_secs(due - now).min(MAX_WAIT),
                None => MAX_WAIT,
            };
            match commands.recv_timeout(wait) {
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

/// The window's side of the updater.
#[derive(Debug, Clone)]
pub struct Handle {
    commands: Sender<Command>,
    shared: Arc<Mutex<Status>>,
}

impl Handle {
    /// Starts the updater on its own thread.
    pub fn start(updater: Updater) -> Self {
        let (commands, rx) = mpsc::channel();
        let shared = updater.shared();
        let started = std::thread::Builder::new().name("fenestra-update".into()).spawn(move || updater.run(&rx));
        if let Err(e) = started {
            lock(&shared).last_error = Some(format!("Die Suche nach Updates ließ sich nicht starten: {e}"));
        }
        Self { commands, shared }
    }

    /// The current status.
    pub fn status(&self) -> Status {
        lock(&self.shared).clone()
    }

    pub fn check(&self) {
        let _ = self.commands.send(Command::Check);
    }

    pub fn configure(&self, settings: UpdateSettings) {
        let _ = self.commands.send(Command::Configure(settings));
    }

    /// Downloads and installs `version` (confirmed by the user).
    pub fn install(&self, version: &str) {
        let _ = self.commands.send(Command::Install(version.to_owned()));
    }

    /// The announcement of a new version was seen.
    pub fn dismiss(&self) {
        lock(&self.shared).announce = None;
    }

    /// The program to start after an installation, once.
    pub fn take_restart(&self) -> Option<PathBuf> {
        lock(&self.shared).restart.take()
    }
}

#[cfg(test)]
mod tests;
