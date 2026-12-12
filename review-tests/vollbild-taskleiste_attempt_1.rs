//! Tests of the review "Vollbild-Knopf und Taskleiste", attempt 1
//! (docs/reviews/vollbild-taskleiste-attempt-1.md).
//!
//! Not part of the build. To run them: copy this file to `tests/vollbild_taskleiste_attempt_1.rs`,
//! then `cargo test --test vollbild_taskleiste_attempt_1`.
//!
//! * `the_session_window_does_not_name_freerdp` fails on afe2356 (VT1-M1).
//! * the other tests pass and document behaviour the report relies on (VT1-N2 among them).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use fenestra::args;
use fenestra::config::Profile;
use fenestra::platform::{self, Shortcut};

fn profile() -> Profile {
    Profile { name: "Arbeit".into(), host: "pc.example.internal".into(), ..Profile::default() }
}

/// VT1-M1: without a `/t:` of the user's own, FreeRDP titles the session window
/// `FreeRDP: <host>`. The title shows in the thumbnail of Fenestra's taskbar button, in Alt+Tab
/// and in the title bar of the windowed session.
#[test]
fn the_session_window_does_not_name_freerdp() {
    let p = profile();
    let title = args::window_title(&p);
    let given = args::arguments(&p).iter().any(|a| a.starts_with("/t:") || a.starts_with("/title:"));
    assert!(given && !title.starts_with("FreeRDP"), "title {title:?}, /t: passed: {given}");
}

/// The shortcut is FreeRDP's default: right Shift (0x36, not extended) + Enter (0x1c) or G (0x22).
#[test]
fn the_shortcuts_are_freerdps_defaults() {
    assert_eq!(platform::RIGHT_SHIFT_SCAN, 0x36);
    assert_eq!(Shortcut::Fullscreen.scan_code(), 0x1c);
    assert_eq!(Shortcut::Grab.scan_code(), 0x22);
}

/// The pause between the keys lets the SDL client pump each key on its own, and the wait for the
/// foreground is longer than one pause.
#[test]
fn the_pauses_leave_one_pump_per_key() {
    assert!(platform::KEY_GAP >= Duration::from_millis(30));
    assert!(platform::FOREGROUND_WAIT > platform::KEY_GAP);
}

/// VT1-N2 (documents it, passes): the lock `State::typing` lasts as long as the four keys, three
/// pauses (150 ms), which is far shorter than Windows' default double-click time (500 ms). The
/// second click of an ordinary double click on "Eingabe" therefore toggles again.
#[test]
fn the_typing_lock_is_shorter_than_a_double_click() {
    assert!(platform::KEY_GAP * 3 < Duration::from_millis(500));
}

/// The AppUserModelID follows Microsoft's rules: at most 128 characters, no spaces, dotted parts.
#[test]
fn the_app_id_is_a_valid_app_user_model_id() {
    let id = platform::APP_ID;
    assert!(id.len() <= 128, "{id}");
    assert!(!id.contains(' '), "{id}");
    assert!(id.split('.').count() >= 2 && id.split('.').all(|part| !part.is_empty()), "{id}");
}

/// Outside Windows adopting a window does nothing and a shortcut is an error (the session tests
/// rely on that error to see the thread end).
#[cfg(not(windows))]
#[test]
fn the_fallbacks_do_nothing() {
    assert_eq!(platform::adopt_window(1), Ok(()));
    assert!(platform::send_shortcut(1, 7, Shortcut::Fullscreen).is_err());
}
