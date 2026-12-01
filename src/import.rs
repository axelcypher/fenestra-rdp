//! Turns an existing FreeRDP command line (the line of a `.bat`) into a profile, so that moving
//! from the `.bat` to Fenestra is one paste.
//!
//! Known arguments become the matching settings, unknown ones go to the extra arguments. A
//! password (`/p:`) is never taken over: it belongs in the Credential Manager. Other secrets
//! (gateway or proxy password, ..., see [`validate::secret`]) are left out as well.

use crate::config::{Audio, CertificateMode, DisplayMode, Drive, PasswordMode, Position, Profile, Resources};
use crate::validate;

/// A profile read from a command line, and what the reader noticed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub profile: Profile,
    /// Remarks for the user (a dropped password, arguments that were not understood).
    pub notes: Vec<String>,
}

/// Splits a command line into words like `cmd.exe` does for a program: at spaces, with double
/// quotes grouping a word (the quotes are removed). A `^` line continuation and line breaks
/// count as spaces.
pub fn split(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '^' if !quoted && matches!(chars.peek(), Some('\r' | '\n') | None) => {}
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Whether `word` is a FreeRDP argument (`/x`, `+x`, `-x`).
fn is_argument(word: &str) -> bool {
    word.starts_with('/') || word.starts_with('+') || (word.starts_with('-') && word.len() > 1)
}

/// The value after `name:` of `arg` (`/v:host` with `name` `v`), ignoring the case of the name.
fn value<'a>(arg: &'a str, name: &str) -> Option<&'a str> {
    let rest = arg.strip_prefix('/')?;
    let (key, value) = rest.split_once(':')?;
    key.eq_ignore_ascii_case(name).then_some(value)
}

/// Whether `arg` is the switch `name` (`/f`, `+clipboard`).
fn is_switch(arg: &str, name: &str) -> bool {
    arg.get(1..).is_some_and(|rest| rest.eq_ignore_ascii_case(name))
}

/// Splits `/v:` into host and port: `host`, `host:port`, `[v6]`, `[v6]:port`.
fn host_port(server: &str) -> (String, Option<u16>) {
    if let Some(rest) = server.strip_prefix('[')
        && let Some((host, after)) = rest.split_once(']')
    {
        let port = after.strip_prefix(':').and_then(|p| p.parse().ok());
        return (host.to_owned(), port);
    }
    match server.rsplit_once(':') {
        // One colon: host and port. More: an IPv6 address without a port.
        Some((host, port)) if !host.contains(':') => match port.parse() {
            Ok(port) => (host.to_owned(), Some(port)),
            Err(_) => (server.to_owned(), None),
        },
        _ => (server.to_owned(), None),
    }
}

/// Reads a command line such as
/// `start .\freerdp-sdl3.exe /monitors:2 /f /v:pc /u:user`.
pub fn import(line: &str) -> Imported {
    let mut p = Profile {
        display: crate::config::Display {
            mode: DisplayMode::Window,
            dynamic_resolution: false,
            ..crate::config::Display::default()
        },
        // FreeRDP's defaults when the line does not say: clipboard on, no sound.
        resources: Resources { clipboard: true, audio: Audio::Off, ..Resources::default() },
        ..Profile::default()
    };
    let mut notes = Vec::new();
    let words = split(line);
    // Everything before the first argument is `start`, a window title or the program.
    for arg in words.iter().skip_while(|w| !is_argument(w)) {
        let arg = arg.as_str();
        if let Some(v) = value(arg, "v") {
            (p.host, p.port) = host_port(v);
        } else if let Some(v) = value(arg, "u") {
            match v.split_once('\\') {
                Some((domain, user)) if !domain.is_empty() => {
                    p.domain = domain.to_owned();
                    p.username = user.to_owned();
                }
                _ => p.username = v.to_owned(),
            }
        } else if let Some(v) = value(arg, "d") {
            p.domain = v.to_owned();
        } else if value(arg, "p").is_some() || value(arg, "password").is_some() {
            notes.push("Das Passwort aus der Befehlszeile wurde nicht übernommen. Fenestra speichert es in der Anmeldeinformationsverwaltung.".to_owned());
        } else if let Some(why) = validate::secret(arg) {
            // Any other secret (gateway, proxy, ...): the whole argument is left out, and the
            // note names only the argument, not its value.
            let name = arg.split(':').next().unwrap_or(arg);
            notes.push(format!(
                "{name} wurde weggelassen: {why} Bei Bedarf ohne das Geheimnis unter Weitere Argumente neu eintragen."
            ));
        } else if let Some(v) = value(arg, "port") {
            p.port = v.parse().ok();
        } else if is_switch(arg, "f") {
            p.display.mode = DisplayMode::Fullscreen;
        } else if let Some(v) = value(arg, "monitors") {
            p.display.monitors = v.split(',').filter_map(|m| m.trim().parse().ok()).collect();
        } else if is_switch(arg, "multimon") || value(arg, "multimon").is_some() {
            p.display.span = true;
        } else if let Some(v) = value(arg, "w") {
            p.display.width = v.parse().ok();
        } else if let Some(v) = value(arg, "h") {
            p.display.height = v.parse().ok();
        } else if let Some(v) = value(arg, "size") {
            if let Some((w, h)) = v.split_once('x') {
                p.display.width = w.parse().ok();
                p.display.height = h.parse().ok();
            } else {
                p.extra_args.push(arg.to_owned());
            }
        } else if let Some(v) = value(arg, "window-position") {
            let pos = v.split_once('x').and_then(|(x, y)| Some(Position { x: x.parse().ok()?, y: y.parse().ok()? }));
            match pos {
                Some(pos) => p.display.position = Some(pos),
                None => p.extra_args.push(arg.to_owned()),
            }
        } else if is_switch(arg, "dynamic-resolution") || arg.eq_ignore_ascii_case("+dynamic-resolution") {
            p.display.dynamic_resolution = true;
        } else if is_switch(arg, "smart-sizing") {
            p.display.smart_sizing = true;
        } else if arg.eq_ignore_ascii_case("+clipboard") || arg.eq_ignore_ascii_case("/clipboard") {
            p.resources.clipboard = true;
        } else if arg.eq_ignore_ascii_case("-clipboard") {
            p.resources.clipboard = false;
        } else if is_switch(arg, "sound") || value(arg, "sound").is_some() {
            p.resources.audio = Audio::Local;
        } else if let Some(v) = value(arg, "audio-mode") {
            p.resources.audio = match v.to_lowercase().as_str() {
                "0" | "redirect" => Audio::Local,
                "1" | "server" => Audio::Remote,
                _ => Audio::Off,
            };
        } else if is_switch(arg, "microphone") || is_switch(arg, "mic") || value(arg, "microphone").is_some() {
            p.resources.microphone = true;
        } else if is_switch(arg, "home-drive") {
            p.resources.home_drive = arg.starts_with(['+', '/']);
        } else if let Some(v) = value(arg, "drive") {
            match v.split_once(',') {
                Some((name, path)) if !path.contains(',') => {
                    p.resources.drives.push(Drive { name: name.to_owned(), path: path.to_owned() });
                }
                _ => p.extra_args.push(arg.to_owned()),
            }
        } else if let Some(v) = value(arg, "cert") {
            match v.to_lowercase().as_str() {
                "tofu" => p.certificate = CertificateMode::Tofu,
                "ignore" => p.certificate = CertificateMode::Ignore,
                _ => p.extra_args.push(arg.to_owned()),
            }
        } else if is_switch(arg, "cert-ignore") {
            p.certificate = CertificateMode::Ignore;
        } else if is_switch(arg, "cert-tofu") {
            p.certificate = CertificateMode::Tofu;
        } else if let Some(v) = value(arg, "t") {
            p.name = v.to_owned();
        } else if value(arg, "args-from").is_some()
            || is_switch(arg, "from-stdin")
            || value(arg, "from-stdin").is_some()
        {
            notes.push(format!("{arg} wurde weggelassen: Fenestra übergibt Argumente und Anmeldedaten selbst."));
        } else {
            p.extra_args.push(arg.to_owned());
        }
    }
    if p.host.is_empty() {
        notes.push("Die Zeile nennt keinen Rechner (/v:).".to_owned());
    }
    if p.username.is_empty() {
        p.password = PasswordMode::Ask;
    }
    if p.name.is_empty() {
        p.name = p.host.clone();
    }
    if !p.extra_args.is_empty() {
        notes.push(format!("Als weitere Argumente übernommen: {}", p.extra_args.join(" ")));
    }
    Imported { profile: p, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bat_line_of_the_client_is_read_completely() {
        let line = r"start .\freerdp-sdl3.exe /monitors:2 /f /w:1915 /h:1000 /window-position:1920x0 /v:192.0.2.10 /u:user@example.com";
        let Imported { profile: p, notes } = import(line);
        assert_eq!(p.host, "192.0.2.10");
        assert_eq!(p.port, None);
        assert_eq!(p.username, "user@example.com");
        assert_eq!(p.name, "192.0.2.10");
        assert_eq!(p.password, PasswordMode::Stored);
        assert_eq!(p.display.mode, DisplayMode::Fullscreen);
        assert_eq!(p.display.monitors, [2]);
        assert_eq!((p.display.width, p.display.height), (Some(1915), Some(1000)));
        assert_eq!(p.display.position, Some(Position { x: 1920, y: 0 }));
        assert!(!p.display.dynamic_resolution);
        assert!(p.extra_args.is_empty());
        assert!(notes.is_empty(), "{notes:?}");
        // The same arguments come out again, plus FreeRDP's defaults written out.
        let args = crate::args::arguments(&p);
        for a in ["/monitors:2", "/f", "/w:1915", "/h:1000", "/window-position:1920x0", "/v:192.0.2.10"] {
            assert!(args.contains(&a.to_owned()), "{a} missing in {args:?}");
        }
        assert!(args.contains(&"+clipboard".to_owned()));
        assert!(args.contains(&"/audio-mode:2".to_owned()));
    }

    #[test]
    fn a_password_is_dropped_with_a_note() {
        let Imported { profile, notes } = import("freerdp-sdl3.exe /v:pc /u:u /p:geheim");
        assert!(!format!("{profile:?}").contains("geheim"));
        assert_eq!(notes.len(), 1);
        assert!(!notes[0].contains("geheim"));
    }

    #[test]
    fn other_secrets_are_left_out_whole() {
        let lines = [
            "freerdp-sdl3.exe /v:pc.example.internal /u:u /gp:s3cr3t /gateway:g:gw.example.internal,u:u,p:s3cr3t2",
            "freerdp-sdl3.exe /v:pc.example.internal /u:u /gw:g:gw.example.internal,p:'s3,cr3t'",
            "freerdp-sdl3.exe /v:pc.example.internal /u:u /gateway:g:gw.example.internal,p:s3\\,cr3t",
            "freerdp-sdl3.exe /v:pc.example.internal /u:u /gateway:g:gw.example.internal,\\p:s3cr3t",
            "freerdp-sdl3.exe /v:pc.example.internal /u:u /gateway:g:gw.example.internal,p:\"s3,cr3t\"",
        ];
        for line in lines {
            let Imported { profile, notes } = import(line);
            assert!(profile.extra_args.is_empty(), "{line}: {:?}", profile.extra_args);
            assert!(notes.iter().all(|n| !n.contains("cr3t")), "{notes:?}");
            assert!(notes.iter().any(|n| n.contains("Gateway")), "{notes:?}");
            let mut config = crate::config::Config::default();
            config.profiles.push(Profile { name: "A".into(), ..profile });
            assert!(!config.to_toml().is_ok_and(|t| t.contains("cr3t")));
            assert!(crate::validate::problems_in(&config, 0).is_empty());
        }
    }

    #[test]
    fn quotes_ports_domains_and_unknown_arguments() {
        let line = "\"C:\\Program Files\\FreeRDP\\freerdp-sdl3.exe\" /v:[fe80::1]:3390 /u:FIRMA\\anna \
                    \"/drive:Daten,D:\\Meine Daten\" +clipboard /sound:sys:wasapi /cert:tofu /gfx:AVC444 /t:Büro";
        let Imported { profile: p, notes } = import(line);
        assert_eq!((p.host.as_str(), p.port), ("fe80::1", Some(3390)));
        assert_eq!((p.domain.as_str(), p.username.as_str()), ("FIRMA", "anna"));
        assert_eq!(p.resources.drives, [Drive { name: "Daten".into(), path: r"D:\Meine Daten".into() }]);
        assert!(p.resources.clipboard);
        assert_eq!(p.resources.audio, Audio::Local);
        assert_eq!(p.certificate, CertificateMode::Tofu);
        assert_eq!(p.extra_args, ["/gfx:AVC444"]);
        assert_eq!(p.name, "Büro");
        assert_eq!(notes.len(), 1);
    }

    #[test]
    fn host_and_port_forms() {
        assert_eq!(host_port("pc"), ("pc".into(), None));
        assert_eq!(host_port("pc:3390"), ("pc".into(), Some(3390)));
        assert_eq!(host_port("fe80::1"), ("fe80::1".into(), None));
        assert_eq!(host_port("[fe80::1]"), ("fe80::1".into(), None));
        assert_eq!(host_port("pc:abc"), ("pc:abc".into(), None));
    }

    #[test]
    fn split_handles_quotes_and_continuations() {
        assert_eq!(split("a \"b c\" d"), ["a", "b c", "d"]);
        assert_eq!(split("a ^\r\n b"), ["a", "b"]);
        assert_eq!(split("  "), Vec::<String>::new());
        assert_eq!(split("\"\""), [""]);
    }

    #[test]
    fn a_line_without_host_says_so_and_without_user_asks_for_the_password() {
        let Imported { profile, notes } = import("/f");
        assert!(notes.iter().any(|n| n.contains("/v:")));
        assert_eq!(profile.password, PasswordMode::Ask);
    }
}
