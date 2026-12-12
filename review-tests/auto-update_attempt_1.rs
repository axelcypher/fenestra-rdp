//! Tests of the review "Auto-Update", attempt 1 (docs/reviews/auto-update-attempt-1.md).
//!
//! Not part of the build. To run them: copy this file to `tests/auto_update_attempt_1.rs`, then
//! `cargo test --test auto_update_attempt_1`.
//!
//! * `an_etag_is_only_reused_for_the_same_running_version` fails on a858498 and fbae948 (AU1-N1).
//! * `a_tag_with_two_vs_is_not_offered` fails on a858498 and fbae948 (AU1-N2).
//! * the other tests pass and document behaviour the report relies on.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fenestra::config::{UpdateChannel, UpdateSettings};
use fenestra::update::http::{Http, HttpRequest, HttpResponse, Token};
use fenestra::update::replace::{replace_program, sibling};
use fenestra::update::updater::{System, Updater};
use fenestra::update::{
    ASSET_API_PREFIX, DOWNLOAD_PREFIX, RELEASES_API_URL, REPOSITORY, Version, program_name, select_release, sha256_hex,
};

const NOW: u64 = 1_800_000_000;

#[derive(Debug, Default)]
struct Net {
    answers: VecDeque<HttpResponse>,
    seen: Vec<(String, Option<String>)>,
}

#[derive(Debug, Clone, Default)]
struct FakeHttp(Arc<Mutex<Net>>);

impl Http for FakeHttp {
    fn get(&mut self, r: &HttpRequest, _: &mut dyn FnMut(u64, Option<u64>)) -> Result<HttpResponse, String> {
        let mut net = self.0.lock().unwrap();
        net.seen.push((r.url.clone(), r.etag.clone()));
        net.answers.pop_front().ok_or_else(|| "unexpected request".to_owned())
    }
}

#[derive(Debug)]
struct FakeSystem;

impl System for FakeSystem {
    fn token(&self) -> Option<Token> {
        Token::parse("ghp_secret")
    }
    fn now(&self) -> u64 {
        NOW
    }
    fn not_installable(&self) -> Option<String> {
        None
    }
    fn install(&mut self, _: &[u8], _: &str) -> Result<PathBuf, String> {
        Ok(PathBuf::from("fenestra.exe"))
    }
}

fn release(tag: &str, version: &str) -> serde_json::Value {
    let base = format!("{DOWNLOAD_PREFIX}{tag}/");
    serde_json::json!({
        "tag_name": tag, "name": format!("Fenestra {version}"), "body": "Notes", "draft": false,
        "prerelease": false, "html_url": format!("https://github.com/{REPOSITORY}/releases/tag/{tag}"),
        "assets": [
            {"name": program_name(version), "browser_download_url": format!("{base}{}", program_name(version)),
             "url": format!("{ASSET_API_PREFIX}101"), "size": 3},
            {"name": "SHA256SUMS.txt", "browser_download_url": format!("{base}SHA256SUMS.txt"),
             "url": format!("{ASSET_API_PREFIX}102"), "size": 2},
        ],
    })
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fenestra-review-au1-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn updater(current: &str, http: &FakeHttp, state: &std::path::Path) -> Updater {
    Updater::new(
        UpdateSettings::default(),
        Version::parse(current).unwrap(),
        Box::new(http.clone()),
        Box::new(FakeSystem),
        Some(state.to_path_buf()),
        Arc::new(|| {}),
    )
}

/// AU1-N1: two copies of Fenestra share `%APPDATA%\Fenestra\update.json`. The copy on 0.2.0 saves
/// the ETag of a list in which nothing is newer than itself; the older copy on 0.1.0 then gets 304
/// for the same list and is told it is up to date, although 0.2.0 is newer than 0.1.0.
#[test]
fn an_etag_is_only_reused_for_the_same_running_version() {
    let state = folder("etag").join("update.json");
    let body = serde_json::to_vec(&[release("v0.2.0", "0.2.0")]).unwrap();
    let http = FakeHttp::default();
    http.0.lock().unwrap().answers.push_back(HttpResponse {
        status: 200,
        etag: Some("\"e1\"".into()),
        body,
        ..HttpResponse::default()
    });
    let mut newer = updater("0.2.0", &http, &state);
    newer.check();
    assert_eq!(newer.shared().lock().unwrap().available, None);

    // GitHub answers 304 to the same ETag (the list did not change).
    http.0.lock().unwrap().answers.push_back(HttpResponse { status: 304, ..HttpResponse::default() });
    let mut older = updater("0.1.0", &http, &state);
    older.check();
    let seen = http.0.lock().unwrap().seen.clone();
    let offered = older.shared().lock().unwrap().available.clone().map(|r| r.version);
    assert!(
        seen[1].1.is_none() || offered.as_deref() == Some("0.2.0"),
        "0.1.0 sent the ETag of 0.2.0 ({:?}) and is offered {offered:?}",
        seen[1].1
    );
}

/// AU1-N2: `select_release` strips one `v` and `Version::parse` a second one, so the tag `vv0.2.0`
/// is offered as 0.2.0. `is_genuine` rejects the same release, so after a restart the offer is gone.
#[test]
fn a_tag_with_two_vs_is_not_offered() {
    let json = serde_json::to_vec(&[release("vv0.2.0", "0.2.0")]).unwrap();
    let selected = select_release(&json, UpdateChannel::Stable, &Version::parse("0.1.0").unwrap()).unwrap();
    assert!(selected.as_ref().is_none_or(fenestra::update::ReleaseInfo::is_genuine), "{selected:?}");
}

/// Passes: a `.old` that cannot be removed (here a folder; on Windows the previous version still
/// running) leaves the running program in place and no `.new` behind.
#[test]
fn an_old_program_that_cannot_be_removed_changes_nothing() {
    let dir = folder("old");
    let program = dir.join("fenestra.exe");
    std::fs::write(&program, b"old").unwrap();
    std::fs::create_dir_all(sibling(&program, "old").join("busy")).unwrap();
    let e = replace_program(&program, b"new", &sha256_hex(b"new")).unwrap_err();
    assert!(e.contains("Läuft die vorige Version noch?"), "{e}");
    assert_eq!(std::fs::read(&program).unwrap(), b"old");
    assert!(!sibling(&program, "new").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Passes: a token never goes into a request to another host, also with the host in capitals
/// (the address is lower-cased before the comparison).
#[test]
fn a_token_never_goes_to_another_host() {
    let request = HttpRequest {
        url: "https://objects.githubusercontent.com/x".into(),
        token: Token::parse("ghp_secret"),
        ..HttpRequest::default()
    };
    assert!(fenestra::update::http::request_headers(&request, "objects.githubusercontent.com").is_err());
    let url = fenestra::update::parse_https_url("https://API.GITHUB.COM/repos").unwrap();
    assert_eq!(url.host, "api.github.com");
    assert!(!fenestra::update::is_storage_redirect("https://objects.githubusercontent.com./x"));
}
