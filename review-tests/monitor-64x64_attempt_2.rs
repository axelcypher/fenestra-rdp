//! Tests of the review "Monitor mit 64×64 gemessen", attempt 2
//! (docs/reviews/monitor-64x64-attempt-2.md).
//!
//! Not part of the build. To run them: copy this file to `tests/monitor_64x64_attempt_2.rs`,
//! then `cargo test --test monitor_64x64_attempt_2`, and remove the copy again.
//!
//! * `a_dash_switches_a_flag_on_as_for_freerdp` fails on 4d42cdc (M2-N1): for the flag options
//!   `f`, `span` and `workarea` FreeRDP's parser sets the value to "on" whatever the sigil
//!   (`winpr/libwinpr/utils/cmdline.c`, `COMMAND_LINE_VALUE_FLAG`: `cur->Value = (LPSTR)1`), and
//!   for `multimon` with a value only the value counts; `args::measures_monitors` reads every `-`
//!   as "off".
//! * `a_remote_app_measures_the_work_area` fails on 4d42cdc (M2-N1): `/app:program:…` switches on
//!   `FreeRDP_Workarea` (`enable_remote_app`, `parse_app_option_program`), so the SDL client puts
//!   the measured monitor into the list it checks (`sdl_apply_display_properties`), from 3.33
//!   every monitor (RemoteApp sets `UseMultimon` in `sdl_detect_monitors`).
//! * `a_dash_switches_multimon_off_without_a_value` and
//!   `the_decision_and_the_environment_agree` pass on 4d42cdc.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::ffi::OsString;

use fenestra::args::measures_monitors;
use fenestra::platform::{self, MonitorFallback};

fn measures(args: &[&str]) -> bool {
    measures_monitors(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
}

#[test]
fn a_dash_switches_a_flag_on_as_for_freerdp() {
    // FreeRDP 3.24 to 3.34: `-f` is full screen like `/f` and `+f`, and so are `-span` and
    // `-workarea`; `-multimon:force` and `-multimon:on` switch multimon on.
    for args in [
        &["/v:pc", "-f"][..],
        &["/v:pc", "/f", "-f"],
        &["/v:pc", "-span"],
        &["/v:pc", "-workarea"],
        &["/v:pc", "-multimon:force"],
        &["/v:pc", "-multimon:on"],
    ] {
        assert!(measures(args), "{args:?}");
    }
}

#[test]
fn a_remote_app_measures_the_work_area() {
    for args in [&["/v:pc", "/app:program:||notepad"][..], &["/v:pc", r"/app:program:C:\Tools\x.exe,name:X"]] {
        assert!(measures(args), "{args:?}");
    }
}

#[test]
fn a_dash_switches_multimon_off_without_a_value() {
    // `multimon` is a bool option: without a value `-` is "off", and `off` in any case.
    for args in [&["/v:pc", "/multimon", "-multimon"][..], &["/v:pc", "/multimon", "/multimon:OFF"]] {
        assert!(!measures(args), "{args:?}");
    }
}

#[test]
fn the_decision_and_the_environment_agree() {
    let parent: Vec<(OsString, OsString)> = vec![("Path".into(), r"C:\Windows".into())];
    let on = MonitorFallback::decide(true, None, || vec![96, 96]);
    let child = platform::child_environment(parent.clone(), on.adds_variable());
    assert!(child.iter().any(|(n, v)| n == "FREERDP_WLROOTS_HACK" && v == "1"), "{child:?}");
    for off in [
        MonitorFallback::decide(false, None, || vec![96]),
        MonitorFallback::decide(true, None, || vec![96, 120]),
        MonitorFallback::decide(true, None, || vec![0, 96]),
    ] {
        assert_eq!(platform::child_environment(parent.clone(), off.adds_variable()), parent, "{off:?}");
    }
}
