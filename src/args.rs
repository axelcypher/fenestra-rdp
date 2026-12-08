//! The FreeRDP arguments of a profile, and how they reach FreeRDP.
//!
//! Fenestra starts `freerdp-sdl3.exe /args-from:stdin` and writes the arguments to its standard
//! input, one per line ([`stdin_payload`]). The password is one of these lines, so it never
//! appears in the command line of the process, which every program of the user could read.
//!
//! FreeRDP reads a line up to its line break and stops at the first empty line; it removes only
//! the line break. An argument therefore must not be empty and must not contain a line break,
//! which [`crate::validate`] checks before a connection starts.

use zeroize::Zeroizing;

use crate::config::{Audio, CertificateMode, DEFAULT_PORT, DisplayMode, Profile};
use crate::secret::Secret;

/// The only command-line argument Fenestra passes: everything else comes through stdin.
pub const ARGS_FROM_STDIN: &str = "/args-from:stdin";

/// What a password looks like in [`preview`].
const HIDDEN: &str = "••••••";

/// The value of `/v:`: the host, in brackets when it is an IPv6 address and a port follows, and
/// the port when it is not 3389.
pub fn server(profile: &Profile) -> String {
    let host = profile.host.trim();
    if profile.port() == DEFAULT_PORT {
        host.to_owned()
    } else if host.contains(':') {
        format!("[{host}]:{}", profile.port())
    } else {
        format!("{host}:{}", profile.port())
    }
}

/// Name (lowercase, without `/`, `+` or `-`) and value of an argument (`/name:value`).
fn name_value(arg: &str) -> (String, Option<&str>) {
    let rest = arg.trim().trim_start_matches(['/', '+', '-']);
    match rest.split_once(':') {
        Some((name, value)) => (name.to_lowercase(), Some(value)),
        None => (rest.to_lowercase(), None),
    }
}

/// What Fenestra appends to the profile's name in the title of the session window.
const TITLE_SUFFIX: &str = " - Fenestra";

/// The title of the last `/t:` (`/title:`) of the extra arguments, as FreeRDP takes the last one;
/// `None` when there is none or its value is empty (then Fenestra's own `/t:` follows and wins).
/// Spelled exactly so: FreeRDP reads option names case-sensitively, so `/T:` or `-t:` is no title
/// for it, and Fenestra's own `/t:` must still come.
fn own_title(profile: &Profile) -> Option<String> {
    profile
        .extra_args
        .iter()
        .rev()
        .find_map(|arg| {
            let arg = arg.trim();
            arg.strip_prefix("/t:").or_else(|| arg.strip_prefix("/title:"))
        })
        .filter(|value| !value.trim().is_empty())
        .map(str::to_owned)
}

/// The title of the session window: the `/t:` (`/title:`) of the extra arguments, otherwise
/// `<name> - Fenestra`, which [`arguments`] passes as `/t:` (the host when the name is empty).
/// FreeRDP's own title `FreeRDP: <host>` would show in the taskbar preview, in Alt+Tab and in the
/// title bar of a windowed session, where nothing should name FreeRDP. FreeRDP uses a `/t:` as it
/// is, and its connecting dialog is titled `Connecting to '<title>'`, so the session window is
/// found by the exact title ([`crate::platform::is_session_title`]).
pub fn window_title(profile: &Profile) -> String {
    own_title(profile).unwrap_or_else(|| default_title(profile))
}

/// `<name> - Fenestra`, or `<host> - Fenestra` for a profile without a name.
fn default_title(profile: &Profile) -> String {
    let name = profile.name.trim();
    let name = if name.is_empty() { profile.host.trim() } else { name };
    format!("{name}{TITLE_SUFFIX}")
}

/// Where Fenestra checks, before FreeRDP starts, that the computer answers: host and port of `/v:`,
/// or the port of a `/port:` in the extra arguments (FreeRDP applies `/port:` after everything
/// else, so it always wins). `None` when the extra arguments route the connection through a gateway
/// or proxy, to a Hyper-V console (`/vmconnect`) or to another computer (`/v:`), or name a port
/// FreeRDP would not take: then FreeRDP itself finds out.
pub fn reach(profile: &Profile) -> Option<(String, u16)> {
    let mut port = profile.port();
    for arg in &profile.extra_args {
        let (name, value) = name_value(arg);
        if name == "g"
            || name.starts_with("gateway")
            || ["gw", "gt", "gu", "gd", "gp", "gat", "proxy", "vmconnect", "v"].contains(&name.as_str())
        {
            return None;
        }
        if name == "port" {
            port = value.and_then(|v| v.trim().parse::<u16>().ok()).filter(|p| *p != 0)?;
        }
    }
    Some((profile.host.trim().to_owned(), port))
}

/// The FreeRDP arguments of `profile`, without the password.
pub fn arguments(profile: &Profile) -> Vec<String> {
    let mut args = vec![format!("/v:{}", server(profile))];
    if !profile.username.trim().is_empty() {
        args.push(format!("/u:{}", profile.username.trim()));
    }
    if !profile.domain.trim().is_empty() {
        args.push(format!("/d:{}", profile.domain.trim()));
    }
    let d = &profile.display;
    if d.mode == DisplayMode::Fullscreen {
        args.push("/f".to_owned());
    }
    if !d.monitors.is_empty() {
        let ids: Vec<String> = d.monitors.iter().map(u32::to_string).collect();
        args.push(format!("/monitors:{}", ids.join(",")));
    }
    if d.span {
        args.push("/multimon".to_owned());
    }
    if let Some(w) = d.width {
        args.push(format!("/w:{w}"));
    }
    if let Some(h) = d.height {
        args.push(format!("/h:{h}"));
    }
    if let Some(p) = d.position {
        args.push(format!("/window-position:{}x{}", p.x, p.y));
    }
    if d.dynamic_resolution {
        args.push("/dynamic-resolution".to_owned());
    }
    if d.smart_sizing {
        args.push("/smart-sizing".to_owned());
    }
    let r = &profile.resources;
    args.push(if r.clipboard { "+clipboard" } else { "-clipboard" }.to_owned());
    match r.audio {
        Audio::Local => args.push("/sound".to_owned()),
        Audio::Remote => args.push("/audio-mode:1".to_owned()),
        Audio::Off => args.push("/audio-mode:2".to_owned()),
    }
    if r.microphone {
        args.push("/microphone".to_owned());
    }
    if r.home_drive {
        args.push("+home-drive".to_owned());
    }
    for drive in &r.drives {
        args.push(format!("/drive:{},{}", drive.name.trim(), drive.path.trim()));
    }
    match profile.certificate {
        CertificateMode::Ask => {}
        CertificateMode::Tofu => args.push("/cert:tofu".to_owned()),
        CertificateMode::Ignore => args.push("/cert:ignore".to_owned()),
    }
    args.extend(profile.extra_args.iter().map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()));
    // After the extra arguments, so that it also wins over an empty `/t:` of the user's (FreeRDP
    // takes the last one).
    if own_title(profile).is_none() {
        args.push(format!("/t:{}", default_title(profile)));
    }
    args
}

/// Whether FreeRDP uses its measurement of the monitors for a session with `args` and checks the
/// list it measured (see `platform::FREERDP_ENV`). The SDL client measures at every start (from
/// 3.23), but uses the measurement only in full screen (`/f`), over several monitors
/// (`/multimon`, `/span`, both full screen), for the work area (`/workarea`) and for a RemoteApp
/// (`/app:`, which takes the work area). `f`, `span`, `workarea` and `app` are flags: FreeRDP
/// switches them on whatever sign comes first, also `-`. `multimon` is on or off: its value
/// decides (`off` in any case switches it off), without one its sign, and the last one counts.
/// Names are read case-sensitively. A file of settings (an argument without `/`, `+` or `-`) or
/// arguments from elsewhere (`/args-from:`) may switch any of them on, so they count too.
pub fn measures_monitors(args: &[String]) -> bool {
    let mut multimon = false;
    for arg in args.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
        let Some(rest) = arg.strip_prefix(['/', '+', '-']) else { return true };
        let (name, value) = rest.split_once(':').map_or((rest, None), |(n, v)| (n, Some(v)));
        match name {
            "f" | "span" | "workarea" | "app" | "args-from" => return true,
            "multimon" => {
                multimon = value.map_or(!arg.starts_with('-'), |v| !v.eq_ignore_ascii_case("off"));
            }
            _ => {}
        }
    }
    multimon
}

/// Whether `arg` names the computer or the account (`/v:`, `/u:`, `/d:`): the password follows
/// these.
fn is_identity(arg: &str) -> bool {
    arg.starts_with("/v:") || arg.starts_with("/u:") || arg.starts_with("/d:")
}

/// Where the password goes among `args`: after the leading identity arguments.
fn password_index(args: &[String]) -> usize {
    args.iter().position(|a| !is_identity(a)).unwrap_or(args.len())
}

/// What Fenestra writes to FreeRDP's standard input: every argument on a line of its own, the
/// password (`/p:`) after the user name. The buffer is wiped when it is dropped.
pub fn stdin_payload(args: &[String], password: Option<&Secret>) -> Zeroizing<String> {
    let password = password.filter(|p| !p.is_empty());
    let extra = password.map_or(0, |p| p.expose().len() + 4);
    let mut payload = Zeroizing::new(String::with_capacity(args.iter().map(|a| a.len() + 1).sum::<usize>() + extra));
    let at = password_index(args);
    for (i, arg) in args.iter().enumerate() {
        if i == at
            && let Some(secret) = password
        {
            push_password(&mut payload, secret);
        }
        payload.push_str(arg);
        payload.push('\n');
    }
    if at == args.len()
        && let Some(secret) = password
    {
        push_password(&mut payload, secret);
    }
    payload
}

/// Appends the line `/p:<password>`.
fn push_password(payload: &mut String, secret: &Secret) {
    payload.push_str("/p:");
    payload.push_str(secret.expose());
    payload.push('\n');
}

/// The command line as a person would type it, with the password hidden: for the preview in the
/// settings. Arguments with spaces are quoted.
pub fn preview(program: &str, args: &[String], with_password: bool) -> String {
    let quote = |a: &str| if a.contains(' ') { format!("\"{a}\"") } else { a.to_owned() };
    let mut parts: Vec<String> = args.iter().map(|a| quote(a)).collect();
    if with_password {
        parts.insert(password_index(args), format!("/p:{HIDDEN}"));
    }
    parts.insert(0, quote(program));
    parts.join(" ")
}

/// `line` with the value of a `/p:` or `/password:` argument hidden, for log lines of FreeRDP
/// that Fenestra shows.
pub fn redact(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    loop {
        let found = ["/p:", "/password:", "-p:"].iter().filter_map(|m| rest.find(m).map(|i| (i, m.len()))).min();
        let Some((at, len)) = found else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..at + len]);
        out.push_str(HIDDEN);
        let after = &rest[at + len..];
        let end = after.find(char::is_whitespace).unwrap_or(after.len());
        rest = &after[end..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Display, Drive, Position, Resources};

    /// The profile of the `.bat` this tool replaces.
    fn bat_profile() -> Profile {
        Profile {
            name: "Rechner".into(),
            host: "192.0.2.10".into(),
            username: "user@example.com".into(),
            display: Display {
                monitors: vec![2],
                width: Some(1915),
                height: Some(1000),
                position: Some(Position { x: 1920, y: 0 }),
                dynamic_resolution: false,
                ..Display::default()
            },
            ..Profile::default()
        }
    }

    #[test]
    fn the_session_title_and_the_reachability_check_follow_the_extra_arguments() {
        let p = Profile { host: " pc.example.internal ".into(), port: Some(3390), ..Profile::default() };
        assert_eq!(window_title(&p), "pc.example.internal - Fenestra");
        assert_eq!(reach(&p), Some(("pc.example.internal".to_owned(), 3390)));
        let p = Profile { extra_args: vec!["/t:Arbeit".into(), "/gfx:AVC444".into()], ..p };
        assert_eq!(window_title(&p), "Arbeit");
        assert!(!arguments(&p).iter().any(|a| a.contains("Fenestra")), "the user's own /t: stays alone");
        assert!(reach(&p).is_some());
        for routed in [
            "/gateway:g:gw.example.internal",
            "/g:gw.example.internal",
            "/gw:g:gw",
            "/proxy:http://proxy:8080",
            "/vmconnect",
            "/v:other.example.internal",
            "/port:x",
        ] {
            let p = Profile { extra_args: vec![routed.into()], ..Profile::default() };
            assert_eq!(reach(&p), None, "{routed}");
        }
        // A /port: of the extra arguments comes after Fenestra's /v: and wins.
        let p = Profile { host: "pc".into(), extra_args: vec!["/port:3391".into()], ..Profile::default() };
        assert_eq!(reach(&p), Some(("pc".to_owned(), 3391)));
    }

    #[test]
    fn the_bat_command_line_becomes_these_arguments() {
        assert_eq!(
            arguments(&bat_profile()),
            [
                "/v:192.0.2.10",
                "/u:user@example.com",
                "/f",
                "/monitors:2",
                "/w:1915",
                "/h:1000",
                "/window-position:1920x0",
                "+clipboard",
                "/sound",
                "/t:Rechner - Fenestra",
            ]
        );
    }

    /// Nothing in the taskbar, in Alt+Tab or in the title bar names FreeRDP (review
    /// vollbild-taskleiste VT1-M1): without a `/t:` of the user's, Fenestra passes its own title,
    /// and the session window is looked for under exactly that title.
    #[test]
    fn the_session_window_is_titled_after_the_profile() {
        let p = Profile { name: " Büro: Haupt ".into(), host: "pc.example.internal".into(), ..Profile::default() };
        assert_eq!(window_title(&p), "Büro: Haupt - Fenestra");
        assert_eq!(arguments(&p).last().map(String::as_str), Some("/t:Büro: Haupt - Fenestra"));
        // An empty /t: of the user's does not count: Fenestra's comes after it and wins.
        let p = Profile { extra_args: vec!["/title: ".into()], ..p };
        assert_eq!(window_title(&p), "Büro: Haupt - Fenestra");
        assert_eq!(arguments(&p).last().map(String::as_str), Some("/t:Büro: Haupt - Fenestra"));
        // /title: is the long name of /t:.
        let p = Profile { extra_args: vec!["/title:Arbeit".into()], ..p };
        assert_eq!(window_title(&p), "Arbeit");
        assert_eq!(arguments(&p).iter().filter(|a| a.starts_with("/t")).count(), 1);
        // VT2-N1: a long name gives a long title, which is read into a buffer that holds it.
        let p = Profile { name: "x".repeat(250), extra_args: Vec::new(), ..p };
        let units = window_title(&p).encode_utf16().count();
        assert_eq!(units, 261);
        assert!(crate::platform::title_capacity(units) > units);
    }

    /// The title FreeRDP sets for these arguments: the value of the last `/t:` or `/title:`, an
    /// empty one included (review vollbild-taskleiste VT2-N2).
    fn freerdp_title(args: &[String]) -> Option<&str> {
        args.iter().rev().find_map(|a| {
            let (name, value) = a.strip_prefix('/')?.split_once(':')?;
            (name == "t" || name == "title").then_some(value)
        })
    }

    #[test]
    fn the_title_freerdp_gets_is_the_title_fenestra_looks_for() {
        for extra in [
            &[][..],
            &["/t:Eigen"],
            &["  /title:Eigen mit Leerzeichen  "],
            &["/t: vorn"],
            &["/t:"],
            &["/title: "],
            &["/t:", "/title:Zweiter"],
            &["/t:Erster", "/title:Zweiter"],
            &["/t:Erster", "/title:"],
            &["/T:Groß"],
            &["-t:Minus"],
        ] {
            let p = Profile {
                name: "Ä'\"ß €".into(),
                host: "pc.example.internal".into(),
                extra_args: extra.iter().map(|s| (*s).to_owned()).collect(),
                ..Profile::default()
            };
            assert_eq!(freerdp_title(&arguments(&p)), Some(window_title(&p).as_str()), "{extra:?}");
        }
    }

    #[test]
    fn every_option_has_its_argument() {
        let p = Profile {
            host: "fe80::1".into(),
            port: Some(3390),
            username: "u".into(),
            domain: "D".into(),
            certificate: CertificateMode::Tofu,
            display: Display {
                mode: DisplayMode::Window,
                monitors: vec![1, 2],
                span: true,
                smart_sizing: true,
                ..Display::default()
            },
            resources: Resources {
                clipboard: false,
                audio: Audio::Off,
                microphone: true,
                home_drive: true,
                drives: vec![Drive { name: "Daten".into(), path: r"D:\Daten".into() }],
            },
            extra_args: vec!["/gfx:AVC444".into(), "  ".into()],
            ..Profile::default()
        };
        assert_eq!(
            arguments(&p),
            [
                "/v:[fe80::1]:3390",
                "/u:u",
                "/d:D",
                "/monitors:1,2",
                "/multimon",
                "/dynamic-resolution",
                "/smart-sizing",
                "-clipboard",
                "/audio-mode:2",
                "/microphone",
                "+home-drive",
                r"/drive:Daten,D:\Daten",
                "/cert:tofu",
                "/gfx:AVC444",
                "/t:fe80::1 - Fenestra",
            ]
        );
        let remote = Profile { resources: Resources { audio: Audio::Remote, ..Resources::default() }, ..p };
        assert!(arguments(&remote).contains(&"/audio-mode:1".to_owned()));
    }

    /// FreeRDP uses its measurement of the monitors only in full screen, over several monitors,
    /// for the work area and for a RemoteApp (monitor-64x64); a flag is on whatever its sign,
    /// for `multimon` its value or sign counts, the last one (review monitor-64x64, attempt 2).
    #[test]
    fn the_monitors_are_measured_only_where_freerdp_needs_them() {
        let measures = |args: &[&str]| measures_monitors(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        for args in [
            &["/v:pc", "/f"][..],
            &["+f"],
            &["/multimon"],
            &["/multimon:force"],
            &["/multimon:on"],
            &["/span"],
            &["/workarea"],
            &["/f", "-f", "/f"],
            &["/v:pc", "-f"],
            &["/f", "-f"],
            &["-span"],
            &["-workarea"],
            &["-multimon:force"],
            &["-multimon:on"],
            &["/multimon:off", "/multimon"],
            &["/v:pc", "/app:program:||notepad"],
            &["/v:pc", r"/app:program:C:\Tools\x.exe,name:X"],
            &["/v:pc", "C:\\x\\büro.rdp"],
            &["/args-from:file.txt"],
        ] {
            assert!(measures(args), "{args:?}");
        }
        for args in [
            &["/v:pc", "/w:1920", "/h:1080", "/dynamic-resolution"][..],
            &[],
            &["/multimon", "/multimon:off"],
            &["/multimon", "/multimon:OFF"],
            &["/multimon", "-multimon"],
            &["/F", "/Multimon", "/fullscreen", "/floatbar", "/t:/f"],
            &["", "  "],
        ] {
            assert!(!measures(args), "{args:?}");
        }
    }

    #[test]
    fn the_password_follows_the_user_name_on_its_own_line() {
        let args = arguments(&bat_profile());
        let secret = Secret::new("p ä ss!".into());
        let payload = stdin_payload(&args, Some(&secret));
        let lines: Vec<&str> = payload.lines().collect();
        assert_eq!(&lines[..3], ["/v:192.0.2.10", "/u:user@example.com", "/p:p ä ss!"]);
        assert_eq!(lines.len(), args.len() + 1);
        assert!(payload.ends_with('\n'));
        assert!(!payload.contains("\n\n"), "an empty line would end FreeRDP's arguments");
    }

    #[test]
    fn without_a_password_the_lines_are_the_arguments() {
        let args = arguments(&bat_profile());
        let payload = stdin_payload(&args, None);
        assert_eq!(payload.lines().collect::<Vec<_>>(), args);
        let empty = Secret::default();
        assert_eq!(*stdin_payload(&args, Some(&empty)), *payload);
    }

    #[test]
    fn a_password_is_added_even_when_only_identity_arguments_exist() {
        let args = vec!["/v:h".to_owned(), "/u:u".to_owned()];
        let payload = stdin_payload(&args, Some(&Secret::new("x".into())));
        assert_eq!(payload.lines().collect::<Vec<_>>(), ["/v:h", "/u:u", "/p:x"]);
    }

    #[test]
    fn the_preview_hides_the_password() {
        let args = arguments(&bat_profile());
        let shown = preview("freerdp-sdl3.exe", &args, true);
        assert!(shown.starts_with("freerdp-sdl3.exe /v:192.0.2.10 /u:user@example.com /p:•••••• /f"));
        assert!(!preview("freerdp-sdl3.exe", &args, false).contains("/p:"));
        assert!(preview(r"C:\Program Files\x.exe", &args, false).starts_with("\"C:\\Program Files\\x.exe\""));
    }

    #[test]
    fn log_lines_never_show_a_password() {
        assert_eq!(redact("args: /v:h /p:geheim /f"), "args: /v:h /p:•••••• /f");
        assert_eq!(redact("/password:abc"), "/password:••••••");
        assert_eq!(redact("nothing here"), "nothing here");
        assert_eq!(redact("/p:a /p:b"), "/p:•••••• /p:••••••");
    }
}
