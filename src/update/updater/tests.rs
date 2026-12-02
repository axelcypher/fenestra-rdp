use std::collections::VecDeque;

use super::*;
use crate::config::UpdateChannel;
use crate::update::tests::release;
use crate::update::{ASSET_API_PREFIX, sha256_hex};

/// One request as the fake network saw it: address, whether it carried the token, its `ETag`.
type Seen = (String, bool, Option<String>);

#[derive(Debug, Default)]
struct Net {
    answers: VecDeque<(String, Result<HttpResponse, String>)>,
    seen: Vec<Seen>,
}

/// A network that answers from a script and records what was asked.
#[derive(Debug, Clone, Default)]
struct FakeHttp(Arc<Mutex<Net>>);

impl FakeHttp {
    fn answer(&self, url: &str, answer: Result<HttpResponse, String>) {
        self.0.lock().unwrap().answers.push_back((url.to_owned(), answer));
    }
    fn ok(&self, url: &str, body: &[u8]) {
        self.answer(url, Ok(HttpResponse { status: 200, body: body.to_vec(), ..HttpResponse::default() }));
    }
    fn status(&self, url: &str, status: u16, location: Option<&str>) {
        self.answer(url, Ok(HttpResponse { status, location: location.map(str::to_owned), ..HttpResponse::default() }));
    }
    fn seen(&self) -> Vec<Seen> {
        self.0.lock().unwrap().seen.clone()
    }
    fn left(&self) -> usize {
        self.0.lock().unwrap().answers.len()
    }
}

impl Http for FakeHttp {
    fn get(&mut self, r: &HttpRequest, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<HttpResponse, String> {
        let mut net = self.0.lock().unwrap();
        net.seen.push((r.url.clone(), r.token.is_some(), r.etag.clone()));
        let (url, answer) = net.answers.pop_front().expect("an unexpected request");
        assert_eq!(url, r.url);
        if let Ok(a) = &answer {
            // As the real client: never more than the limit.
            if a.body.len() > r.max_size {
                return Err(crate::update::http::too_large(r.max_size));
            }
            progress(a.body.len() as u64, Some(a.body.len() as u64));
        }
        answer
    }
}

#[derive(Debug, Default)]
struct Machine {
    token: bool,
    now: u64,
    broken_copy: bool,
    installed: Option<(Vec<u8>, String)>,
}

#[derive(Debug, Clone, Default)]
struct FakeSystem(Arc<Mutex<Machine>>);

impl System for FakeSystem {
    fn token(&self) -> Option<Token> {
        self.0.lock().unwrap().token.then(|| Token::parse("ghp_secret")).flatten()
    }
    fn now(&self) -> u64 {
        self.0.lock().unwrap().now
    }
    fn not_installable(&self) -> Option<String> {
        self.0.lock().unwrap().broken_copy.then(|| "Entwicklungsbuild".to_owned())
    }
    fn install(&mut self, data: &[u8], sha256: &str) -> Result<PathBuf, String> {
        self.0.lock().unwrap().installed = Some((data.to_vec(), sha256.to_owned()));
        Ok(PathBuf::from(r"C:\Fenestra\fenestra.exe"))
    }
}

const NOW: u64 = 1_800_000_000;
const SUMS: &str = "https://objects.githubusercontent.com/sums?sig=1";
const EXE: &str = "https://release-assets.githubusercontent.com/exe?sig=2";

fn list(releases: &[serde_json::Value]) -> Vec<u8> {
    serde_json::to_vec(releases).unwrap()
}

fn state_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fenestra-updater-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("update.json")
}

struct Rig {
    http: FakeHttp,
    system: FakeSystem,
    updater: Updater,
}

fn rig(current: &str, settings: UpdateSettings, state: Option<PathBuf>, token: bool) -> Rig {
    let http = FakeHttp::default();
    let system = FakeSystem::default();
    {
        let mut m = system.0.lock().unwrap();
        m.token = token;
        m.now = NOW;
    }
    let updater = Updater::new(
        settings,
        Version::parse(current).unwrap(),
        Box::new(http.clone()),
        Box::new(system.clone()),
        state,
        Arc::new(|| {}),
    );
    Rig { http, system, updater }
}

fn status(r: &Rig) -> Status {
    r.updater.shared().lock().unwrap().clone()
}

#[test]
fn a_check_offers_the_newest_release_and_announces_it_once() {
    let path = state_file("announce");
    let mut r = rig("0.1.0", UpdateSettings::default(), Some(path.clone()), true);
    r.http.answer(
        RELEASES_API_URL,
        Ok(HttpResponse {
            status: 200,
            etag: Some("\"e1\"".into()),
            body: list(&[release("v0.2.0", false, false, true)]),
            ..HttpResponse::default()
        }),
    );
    r.updater.check();
    let s = status(&r);
    assert_eq!(s.available.as_ref().map(|a| a.version.as_str()), Some("0.2.0"));
    assert_eq!(s.announce.as_deref(), Some("0.2.0"));
    assert_eq!((s.token, s.last_check, s.last_error, s.activity), (Some(true), Some(NOW), None, Activity::Idle));
    // The next check sends the ETag; "not modified" keeps the release.
    r.http.status(RELEASES_API_URL, 304, None);
    r.updater.check();
    assert_eq!(r.http.seen()[1], (RELEASES_API_URL.to_owned(), true, Some("\"e1\"".to_owned())));
    assert_eq!(status(&r).available.map(|a| a.version), Some("0.2.0".into()));
    // After a restart the release is there at once, without a second announcement.
    let again = rig("0.1.0", UpdateSettings::default(), Some(path.clone()), true);
    let s = status(&again);
    assert_eq!(s.available.map(|a| a.version), Some("0.2.0".into()));
    assert_eq!(s.announce, None);
    // The token is never written to the state file.
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("ghp_secret"), "{text}");
    // The running new version is not offered its own release.
    let mut newer = rig("0.2.0", UpdateSettings::default(), Some(path), true);
    assert_eq!(status(&newer).available, None);
    // The ETag belongs to the version that read the list: another one asks without it (a 304
    // would otherwise keep what the other version found).
    newer.http.ok(RELEASES_API_URL, &list(&[release("v0.2.0", false, false, true)]));
    newer.updater.check();
    assert_eq!(newer.http.seen()[0].2, None);
}

#[test]
fn refusals_are_explained_and_retried_later() {
    let mut r = rig("0.1.0", UpdateSettings::default(), None, false);
    r.http.status(RELEASES_API_URL, 404, None);
    r.updater.check();
    let s = status(&r);
    assert!(s.last_error.as_deref().is_some_and(|e| e.contains("privat")), "{s:?}");
    assert_eq!(s.token, Some(false));
    assert_eq!(r.updater.next_due(NOW), Some(NOW + 300));
    r.http.status(RELEASES_API_URL, 301, Some("https://api.github.com/repositories/1/releases"));
    r.updater.check();
    assert!(status(&r).last_error.is_some_and(|e| e.contains("umbenannt")));
    assert_eq!(r.updater.next_due(NOW), Some(NOW + 600));
    r.http.answer(RELEASES_API_URL, Err("keine Verbindung".into()));
    r.updater.check();
    assert_eq!(status(&r).last_error.as_deref(), Some("keine Verbindung"));
    // A good check clears the error.
    r.http.ok(RELEASES_API_URL, b"[]");
    r.updater.check();
    let s = status(&r);
    assert_eq!((s.last_error, s.available), (None, None));
    assert_eq!(r.updater.next_due(NOW), Some(NOW + 6 * 3600));
}

/// A rig with the release 0.2.0 offered.
fn offered(token: bool) -> Rig {
    let mut r = rig("0.1.0", UpdateSettings::default(), None, token);
    r.http.ok(RELEASES_API_URL, &list(&[release("v0.2.0", false, false, true)]));
    r.updater.check();
    assert!(status(&r).available.is_some());
    r
}

#[test]
fn the_download_follows_the_redirect_without_the_token_and_installs() {
    let mut r = offered(true);
    let sums = format!("{}  Fenestra-0.2.0-windows-x64.exe\n", sha256_hex(b"new"));
    r.http.status(&format!("{ASSET_API_PREFIX}102"), 302, Some(SUMS));
    r.http.ok(SUMS, sums.as_bytes());
    r.http.status(&format!("{ASSET_API_PREFIX}101"), 302, Some(EXE));
    r.http.ok(EXE, b"new");
    r.updater.install("0.2.0");
    let seen = r.http.seen();
    assert_eq!(
        seen[1..].iter().map(|(u, t, _)| (u.as_str(), *t)).collect::<Vec<_>>(),
        [
            (format!("{ASSET_API_PREFIX}102").as_str(), true),
            (SUMS, false),
            (format!("{ASSET_API_PREFIX}101").as_str(), true),
            (EXE, false)
        ]
    );
    let installed = r.system.0.lock().unwrap().installed.clone();
    assert_eq!(installed, Some((b"new".to_vec(), sha256_hex(b"new"))));
    let s = status(&r);
    assert_eq!((s.install_error, s.downloaded, s.activity), (None, 3, Activity::Idle));
    assert_eq!(s.restart, Some(PathBuf::from(r"C:\Fenestra\fenestra.exe")));
}

#[test]
fn nothing_is_installed_from_a_foreign_host_or_with_a_wrong_checksum() {
    let sums_ok = format!("{}  Fenestra-0.2.0-windows-x64.exe\n", sha256_hex(b"new"));
    type Script = fn(&FakeHttp, &str);
    let cases: [(&str, Script); 5] = [
        ("nicht GitHubs Speicher", |h, _| {
            h.status(&format!("{ASSET_API_PREFIX}102"), 302, Some("https://evil.example/sums"));
        }),
        ("passt nicht zu seiner Prüfsumme", |h, sums| {
            h.ok(&format!("{ASSET_API_PREFIX}102"), sums.as_bytes());
            h.ok(&format!("{ASSET_API_PREFIX}101"), b"bad");
        }),
        ("größer als erwartet (mehr als 3 Bytes)", |h, sums| {
            h.ok(&format!("{ASSET_API_PREFIX}102"), sums.as_bytes());
            h.ok(&format!("{ASSET_API_PREFIX}101"), b"newer");
        }),
        ("Bytes statt", |h, sums| {
            h.ok(&format!("{ASSET_API_PREFIX}102"), sums.as_bytes());
            h.ok(&format!("{ASSET_API_PREFIX}101"), b"ne");
        }),
        ("keine Prüfsumme", |h, _| {
            h.ok(&format!("{ASSET_API_PREFIX}102"), b"0000  other.exe\n");
        }),
    ];
    for (expected, script) in cases {
        let mut r = offered(true);
        script(&r.http, &sums_ok);
        r.updater.install("0.2.0");
        let s = status(&r);
        assert!(s.install_error.as_deref().is_some_and(|e| e.contains(expected)), "{expected}: {s:?}");
        assert_eq!((s.restart, s.activity), (None, Activity::Idle));
        assert_eq!(r.system.0.lock().unwrap().installed, None);
        assert_eq!(r.http.left(), 0, "{expected}");
    }
}

#[test]
fn a_copy_that_cannot_replace_itself_downloads_nothing() {
    let mut r = offered(false);
    r.system.0.lock().unwrap().broken_copy = true;
    r.updater.install("0.2.0");
    assert_eq!(status(&r).install_error.as_deref(), Some("Entwicklungsbuild"));
    r.system.0.lock().unwrap().broken_copy = false;
    r.updater.install("0.3.0");
    assert!(status(&r).install_error.is_some_and(|e| e.contains("nicht mehr angeboten")));
    assert_eq!(r.http.seen().len(), 1, "only the check");
}

#[test]
fn another_channel_selects_the_list_again() {
    let mut r =
        rig("0.1.0", UpdateSettings { channel: UpdateChannel::Prerelease, ..UpdateSettings::default() }, None, true);
    r.http.ok(RELEASES_API_URL, &list(&[release("v0.2.0-rc.1", true, false, true)]));
    r.updater.check();
    assert_eq!(status(&r).available.map(|a| a.version), Some("0.2.0-rc.1".into()));
    r.updater.configure(UpdateSettings::default());
    let s = status(&r);
    assert_eq!((s.available, s.announce, s.last_check), (None, None, None));
    // Switched off: no automatic check is due.
    r.updater.configure(UpdateSettings { enabled: false, ..UpdateSettings::default() });
    assert_eq!(r.updater.next_due(NOW), None);
    assert_eq!(status(&r).next_check, None);
}

#[test]
fn a_tampered_state_file_is_ignored() {
    let path = state_file("tampered");
    let mut r = rig("0.1.0", UpdateSettings::default(), Some(path.clone()), true);
    r.http.ok(RELEASES_API_URL, &list(&[release("v0.2.0", false, false, true)]));
    r.updater.check();
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace(&format!("{ASSET_API_PREFIX}101"), "https://evil.example/101")).unwrap();
    assert_eq!(status(&rig("0.1.0", UpdateSettings::default(), Some(path.clone()), true)).available, None);
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(status(&rig("0.1.0", UpdateSettings::default(), Some(path), true)).available, None);
}

#[test]
fn checks_follow_the_schedule() {
    let hour = 3600;
    // The first check waits for the delay after the start.
    assert_eq!(next_check(6 * hour, None, 0, None, NOW + 60, NOW), NOW + 60);
    // Then an interval after the last good one.
    assert_eq!(next_check(6 * hour, Some(NOW), 0, None, 0, NOW), NOW + 6 * hour);
    // A last check far in the future: the clock was set back, so check now.
    assert_eq!(next_check(6 * hour, Some(NOW + 2 * 86_400), 0, None, 0, NOW), 0);
    // Failures wait longer each time, at most the interval.
    assert_eq!(next_check(6 * hour, Some(NOW - 7 * hour), 1, Some(NOW), 0, NOW), NOW + 300);
    assert_eq!(next_check(6 * hour, Some(NOW - 7 * hour), 3, Some(NOW), 0, NOW), NOW + 1200);
    assert_eq!(retry_delay(40, hour), hour);
    // A failure of an early check on request does not move the regular one.
    assert_eq!(next_check(6 * hour, Some(NOW), 1, Some(NOW + 60), 0, NOW + 60), NOW + 6 * hour);
}

#[test]
fn the_thread_checks_on_request_and_ends_with_the_window() {
    let r = rig("0.1.0", UpdateSettings { enabled: false, ..UpdateSettings::default() }, None, false);
    r.http.ok(RELEASES_API_URL, &list(&[release("v0.2.0", false, false, true)]));
    let handle = Handle::start(r.updater);
    handle.check();
    let deadline = Instant::now() + Duration::from_secs(5);
    while handle.status().available.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(handle.status().announce.as_deref(), Some("0.2.0"));
    handle.dismiss();
    assert_eq!(handle.status().announce, None);
    assert_eq!(handle.take_restart(), None);
}
