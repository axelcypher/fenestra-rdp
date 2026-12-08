//! Tests of the review "Monitor mit 64×64 gemessen", attempt 1
//! (docs/reviews/monitor-64x64-attempt-1.md).
//!
//! Not part of the build. To run them: copy this file to `tests/monitor_64x64_attempt_1.rs`,
//! then `cargo test --test monitor_64x64_attempt_1`, and remove the copy again.
//!
//! * `the_block_splits_back_into_the_environment_freerdp_gets` and
//!   `an_empty_own_value_is_still_the_users_choice` pass on 50c2468: the block holds every
//!   variable once, hidden `=C:` variables first, Fenestra's variable exactly once, and a value the
//!   user set (even an empty one, which FreeRDP reads as "on") is never replaced.
//! * `a_session_named_like_a_measuring_window_is_still_a_session` fails on 50c2468 (M1-N4):
//!   `platform::is_probe_title` matches the prefix only, so a connection whose name starts with
//!   `SdlWindow::query(` has a session window the watcher never sees.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;

use fenestra::platform;

fn env(vars: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    vars.iter().map(|(n, v)| ((*n).into(), (*v).into())).collect()
}

fn wide(s: &OsString) -> Vec<u16> {
    s.to_string_lossy().encode_utf16().collect()
}

/// Splits a block of `CREATE_UNICODE_ENVIRONMENT` back into `name=value` strings, as Windows
/// reads it: entries up to the first empty one; the name ends at the first `=` after its first
/// character.
fn split_block(block: &[u16]) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    for entry in block.split(|&u| u == 0) {
        if entry.is_empty() {
            break;
        }
        let text = String::from_utf16(entry).unwrap();
        let first = text.chars().next().unwrap().len_utf8();
        let at = text[first..].find('=').unwrap() + first;
        vars.push((text[..at].to_owned(), text[at + 1..].to_owned()));
    }
    vars
}

#[test]
fn the_block_splits_back_into_the_environment_freerdp_gets() {
    let parent = env(&[
        ("windir", r"C:\Windows"),
        ("=C:", r"C:\Users\x"),
        ("Path", r"C:\Windows;C:\Program Files\FreeRDP"),
        ("=ExitCode", "00000000"),
        ("ÄRGER", "a=b=c"),
        ("APPDATA", r"C:\Users\x\AppData\Roaming"),
        ("EMPTY", ""),
    ]);
    let child = platform::child_environment(parent, true);
    let vars: Vec<(Vec<u16>, Vec<u16>)> = child.iter().map(|(n, v)| (wide(n), wide(v))).collect();
    let back = split_block(&platform::environment_block(&vars));
    let names: Vec<&str> = back.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["=C:", "=ExitCode", "APPDATA", "EMPTY", "FREERDP_WLROOTS_HACK", "Path", "windir", "ÄRGER"]);
    assert_eq!(back.iter().filter(|(n, _)| n == "FREERDP_WLROOTS_HACK").count(), 1);
    assert!(back.contains(&("ÄRGER".to_owned(), "a=b=c".to_owned())));
    assert!(back.contains(&("EMPTY".to_owned(), String::new())));
}

#[test]
fn an_empty_own_value_is_still_the_users_choice() {
    // FreeRDP reads an empty value as "on" (`strcmp(value, "0") != 0`), just as without Fenestra.
    let parent = env(&[("FREERDP_WLROOTS_HACK", ""), ("Path", r"C:\Windows")]);
    assert_eq!(platform::child_environment(parent.clone(), true), parent);
}

#[test]
fn a_session_named_like_a_measuring_window_is_still_a_session() {
    // FreeRDP's measuring windows are titled `SdlWindow::query(<display id>)`, nothing more.
    assert!(platform::is_probe_title("SdlWindow::query(2)"));
    assert!(!platform::is_probe_title("SdlWindow::query(Büro) - Fenestra"));
}
