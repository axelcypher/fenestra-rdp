//! Tests of the review "Vollbild-Knopf und Taskleiste", attempt 2
//! (docs/reviews/vollbild-taskleiste-attempt-2.md).
//!
//! Not part of the build. To run them: copy this file to `tests/vollbild_taskleiste_attempt_2.rs`,
//! then `cargo test --test vollbild_taskleiste_attempt_2`, and remove the copy again.
//!
//! * `command_lines_split_back_into_the_same_arguments` and
//!   `the_title_freerdp_gets_is_the_title_fenestra_looks_for` pass on 1eefdf1: the quoting of
//!   `platform::command_line` survives the C runtime's splitting, and in the usual cases the last
//!   `/t:` FreeRDP reads is exactly the title the watcher looks for.
//! * `an_empty_title_after_an_own_one_is_what_freerdp_takes` fails on 1eefdf1 (VT2-N2): FreeRDP
//!   takes the last `/t:` even when it is empty, `args::window_title` skips it.
//! * `a_long_name_still_fits_the_title_buffer` fails on 1eefdf1 (VT2-N1): a title of more than
//!   255 UTF-16 units is cut by `InternalGetWindowText` and never matches exactly.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use fenestra::args;
use fenestra::config::Profile;
use fenestra::platform;

/// The title FreeRDP gives its session window for these arguments (`/args-from:stdin`: one
/// argument per line; WinPR's parser overwrites the value of `t`/`title` with every later one,
/// an empty value included; `SdlContext::windowTitle` uses a set value as it is).
fn freerdp_title(arguments: &[String]) -> Option<String> {
    arguments.iter().rev().find_map(|a| {
        let rest = a.strip_prefix('/')?;
        let (name, value) = rest.split_once(':')?;
        (name == "t" || name == "title").then(|| value.to_owned())
    })
}

fn profile(name: &str, extra: &[&str]) -> Profile {
    Profile {
        name: name.into(),
        host: "pc.example.internal".into(),
        extra_args: extra.iter().map(|s| (*s).to_owned()).collect(),
        ..Profile::default()
    }
}

#[test]
fn the_title_freerdp_gets_is_the_title_fenestra_looks_for() {
    for p in [
        profile("Arbeit", &[]),
        profile(" Büro: Haupt ", &[]),
        profile("Ä'\"ß €", &[]),
        profile("Arbeit", &["/t:Eigen"]),
        profile("Arbeit", &["  /title:Eigen mit Leerzeichen  "]),
        profile("Arbeit", &["/t: vorn"]),
        profile("Arbeit", &["/t:"]),
        profile("Arbeit", &["/title: "]),
        profile("Arbeit", &["/t:", "/title:Zweiter"]),
        profile("Arbeit", &["/t:Erster", "/title:Zweiter"]),
    ] {
        let given = freerdp_title(&args::arguments(&p));
        assert_eq!(given.as_deref(), Some(args::window_title(&p).as_str()), "{:?}", p.extra_args);
        assert!(!args::window_title(&p).contains("FreeRDP"));
    }
}

/// VT2-N2: `/t:Erster` followed by an empty `/title:` gives FreeRDP an empty title (the last one
/// wins), while Fenestra waits for a window titled `Erster`, and the session never counts as
/// connected.
#[test]
fn an_empty_title_after_an_own_one_is_what_freerdp_takes() {
    let p = profile("Arbeit", &["/t:Erster", "/title:"]);
    let given = freerdp_title(&args::arguments(&p));
    assert_eq!(given.as_deref(), Some(args::window_title(&p).as_str()));
}

/// VT2-N1: `platform::windows::title_of` reads at most 255 UTF-16 units; the profile name has no
/// length limit, so a long name never matches exactly.
#[test]
fn a_long_name_still_fits_the_title_buffer() {
    let p = profile(&"x".repeat(250), &[]);
    let title = args::window_title(&p);
    assert!(title.encode_utf16().count() <= 255, "{} UTF-16 units", title.encode_utf16().count());
}

/// Splits a command line as the C runtime (since VS 2008) and `CommandLineToArgvW` do: the program
/// up to the next quote when it starts with one, then arguments separated by spaces or tabs;
/// 2n backslashes before a quote give n and the quote toggles, 2n+1 give n and a literal quote,
/// `""` inside quotes is a literal quote, other backslashes are literal.
fn split(line: &str) -> (String, Vec<String>) {
    let c: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut program = String::new();
    if c.first() == Some(&'"') {
        i = 1;
        while i < c.len() && c[i] != '"' {
            program.push(c[i]);
            i += 1;
        }
        i += 1;
    } else {
        while i < c.len() && c[i] != ' ' && c[i] != '\t' {
            program.push(c[i]);
            i += 1;
        }
    }
    let mut args = Vec::new();
    loop {
        while i < c.len() && (c[i] == ' ' || c[i] == '\t') {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        let mut arg = String::new();
        let mut quoted = false;
        while i < c.len() {
            match c[i] {
                ' ' | '\t' if !quoted => break,
                '\\' => {
                    let start = i;
                    while i < c.len() && c[i] == '\\' {
                        i += 1;
                    }
                    let n = i - start;
                    if i < c.len() && c[i] == '"' {
                        arg.extend(std::iter::repeat_n('\\', n / 2));
                        if n % 2 == 1 {
                            arg.push('"');
                            i += 1;
                        }
                    } else {
                        arg.extend(std::iter::repeat_n('\\', n));
                    }
                }
                '"' => {
                    if quoted && c.get(i + 1) == Some(&'"') {
                        arg.push('"');
                        i += 2;
                    } else {
                        quoted = !quoted;
                        i += 1;
                    }
                }
                other => {
                    arg.push(other);
                    i += 1;
                }
            }
        }
        args.push(arg);
    }
    (program, args)
}

/// Every string of up to four characters from an alphabet with the hard cases (space, tab,
/// quote, backslash, a letter, an umlaut), alone and in pairs, comes back unchanged.
#[test]
fn command_lines_split_back_into_the_same_arguments() {
    let alphabet = ['a', ' ', '\t', '"', '\\', 'ü'];
    let mut words = vec![String::new()];
    let mut last = vec![String::new()];
    for _ in 0..4 {
        last = last.iter().flat_map(|w| alphabet.iter().map(move |c| format!("{w}{c}"))).collect();
        words.extend(last.iter().cloned());
    }
    let program = r"C:\Program Files\FreeRDP\freerdp-sdl3.exe";
    for w in &words {
        let line = platform::command_line(program, &[w]);
        assert_eq!(split(&line), (program.to_owned(), vec![w.clone()]), "{w:?} as {line}");
    }
    for (a, b) in words.iter().step_by(7).zip(words.iter().rev().step_by(5)) {
        let line = platform::command_line(program, &[a, b, "/args-from:stdin"]);
        let expected = vec![a.clone(), b.clone(), "/args-from:stdin".to_owned()];
        assert_eq!(split(&line), (program.to_owned(), expected), "{a:?} {b:?} as {line}");
    }
}
