//! Checks a profile before it is saved or connected: every problem with the field it belongs to,
//! so that the settings can show it next to that field.

use crate::config::{Config, MAX_SIZE, MIN_SIZE, PasswordMode, Profile};

/// The field a problem belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Host,
    Username,
    Domain,
    Size,
    Drives,
    ExtraArgs,
}

/// One problem of a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub field: Field,
    pub message: String,
}

impl Problem {
    fn new(field: Field, message: impl Into<String>) -> Self {
        Self { field, message: message.into() }
    }
}

/// Arguments Fenestra sets itself.
const RESERVED: [(&str, &str); 2] = [
    ("args-from", "Fenestra übergibt die Argumente selbst über /args-from."),
    ("from-stdin", "Fenestra übergibt die Anmeldedaten selbst."),
];

const RDP_PASSWORD: &str = "Das Passwort gehört in die Anmeldeinformationsverwaltung, nicht in die Argumente.";
const GATEWAY_PASSWORD: &str = "Ein Gateway-Passwort oder -Token gehört nicht in die Argumente.";

/// Name of a FreeRDP argument (`/name:value`, also with `+` or `-`) and its value.
fn name_value(arg: &str) -> (&str, Option<&str>) {
    let rest = arg.trim().trim_start_matches(['/', '+', '-']);
    match rest.split_once(':') {
        Some((name, value)) => (name, Some(value)),
        None => (rest, None),
    }
}

/// Why `arg` holds a secret that must never reach the configuration, or `None`: the RDP
/// password (`/p:`, `/password:`), the gateway password or token (`/gp:`, `/gat:`, or `p:`,
/// `password:`, `access-token:`, `bearer:` in `/gateway:`, `/gw:` or `/g:`), a password hash
/// (`/pth:`, `/pass-the-hash:`), a reconnect cookie, the password of a proxy (`user:password@`
/// in `/proxy:`) or of a remote assistance (`/assistance:`), and a smart card PIN (`pin:` in
/// `/smartcard-logon:`). Names as in FreeRDP 3 (`client/common/cmdline.h`), aliases included.
///
/// The whole argument counts: FreeRDP allows quoted or escaped commas inside a value, so
/// cutting out only the secret part could leave a piece of it behind.
pub fn secret(arg: &str) -> Option<&'static str> {
    let (name, value) = name_value(arg);
    // FreeRDP drops quotes around a list element and a `\` before it, so they do not hide a key.
    let has_part = |keys: &[&str]| {
        value.is_some_and(|v| {
            v.split(',').any(|part| {
                let part = part.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '\\'));
                keys.iter().any(|k| part.to_lowercase().starts_with(k))
            })
        })
    };
    match name.to_lowercase().as_str() {
        "p" | "password" => Some(RDP_PASSWORD),
        "gp" | "gat" => Some(GATEWAY_PASSWORD),
        "gateway" | "gw" | "g" if has_part(&["p:", "password:", "access-token:", "bearer:"]) => Some(GATEWAY_PASSWORD),
        "pth" | "pass-the-hash" => Some("Ein Passwort-Hash gehört nicht in die Argumente."),
        "reconnect-cookie" => Some("Ein Sitzungs-Cookie gehört nicht in die Argumente."),
        "assistance" if value.is_some_and(|v| !v.is_empty()) => {
            Some("Das Passwort der Remoteunterstützung gehört nicht in die Argumente.")
        }
        "smartcard-logon" if has_part(&["pin:"]) => Some("Die PIN der Smartcard gehört nicht in die Argumente."),
        "proxy" => {
            let rest = value?.split_once("://").map_or(value?, |(_, r)| r);
            let (user_info, _host) = rest.rsplit_once('@')?;
            user_info.contains(':').then_some("Ein Proxy-Passwort gehört nicht in die Argumente.")
        }
        _ => None,
    }
}

/// Whether `text` holds a line break or another control character, which would break the
/// one-argument-per-line format FreeRDP reads ([`crate::args`]).
fn has_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

/// The problems of `profile`. `others` are the other profiles of the configuration (for the
/// unique name): the configuration without the profile being edited.
pub fn problems(profile: &Profile, others: &[Profile]) -> Vec<Problem> {
    let mut out = Vec::new();
    let name = profile.name.trim();
    if name.is_empty() {
        out.push(Problem::new(Field::Name, "Die Verbindung braucht einen Namen."));
    } else if others.iter().any(|o| o.name.trim().to_lowercase() == name.to_lowercase()) {
        out.push(Problem::new(Field::Name, "Eine andere Verbindung heißt schon so."));
    } else if has_control(name) {
        out.push(Problem::new(Field::Name, "Der Name enthält ein Steuerzeichen."));
    }

    let host = profile.host.trim();
    if host.is_empty() {
        out.push(Problem::new(Field::Host, "Die Adresse des Rechners fehlt."));
    } else if host.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '[' | ']')) {
        out.push(Problem::new(
            Field::Host,
            "Die Adresse darf keine Leerzeichen, Schrägstriche oder Klammern enthalten.",
        ));
    } else if profile.port.is_none() && host.matches(':').count() == 1 {
        out.push(Problem::new(Field::Host, "Den Port bitte in das Feld Port eintragen, nicht an die Adresse hängen."));
    }
    if profile.port == Some(0) {
        out.push(Problem::new(Field::Host, "Der Port muss zwischen 1 und 65535 liegen."));
    }

    if has_control(&profile.username) {
        out.push(Problem::new(Field::Username, "Der Benutzername enthält ein Steuerzeichen."));
    } else if profile.password == PasswordMode::Stored && profile.username.trim().is_empty() {
        out.push(Problem::new(
            Field::Username,
            "Für ein gespeichertes Passwort braucht die Verbindung einen Benutzernamen.",
        ));
    }
    if has_control(&profile.domain) {
        out.push(Problem::new(Field::Domain, "Die Domäne enthält ein Steuerzeichen."));
    }

    let d = &profile.display;
    for (value, min, what) in [(d.width, MIN_SIZE.0, "Breite"), (d.height, MIN_SIZE.1, "Höhe")] {
        if let Some(v) = value
            && !(min..=MAX_SIZE).contains(&v)
        {
            out.push(Problem::new(
                Field::Size,
                format!("Die {what} muss zwischen {min} und {MAX_SIZE} Pixeln liegen."),
            ));
        }
    }

    for drive in &profile.resources.drives {
        let (n, p) = (drive.name.trim(), drive.path.trim());
        if n.is_empty() || p.is_empty() {
            out.push(Problem::new(Field::Drives, "Jedes Laufwerk braucht einen Namen und einen Ordner."));
        } else if n.contains(',') || p.contains(',') || has_control(n) || has_control(p) {
            out.push(Problem::new(Field::Drives, "Name und Ordner eines Laufwerks dürfen kein Komma enthalten."));
        }
    }

    for arg in &profile.extra_args {
        let a = arg.trim();
        if a.is_empty() {
            continue;
        }
        if has_control(a) {
            out.push(Problem::new(
                Field::ExtraArgs,
                "Ein Argument enthält einen Zeilenumbruch oder ein Steuerzeichen.",
            ));
            continue;
        }
        let (name, _) = name_value(a);
        if let Some(why) = secret(a) {
            // Only the name: the value is the secret.
            out.push(Problem::new(Field::ExtraArgs, format!("/{name}: {why}")));
        } else if let Some((_, why)) = RESERVED.iter().find(|(reserved, _)| name.eq_ignore_ascii_case(reserved)) {
            out.push(Problem::new(Field::ExtraArgs, format!("{a}: {why}")));
        } else if !(a.starts_with('/') || a.starts_with('+') || a.starts_with('-')) {
            out.push(Problem::new(Field::ExtraArgs, format!("{a}: FreeRDP-Argumente beginnen mit /, + oder -.")));
        }
    }
    out
}

/// The problems of the profile at `index` of `config` (the others are the rest of the list).
pub fn problems_in(config: &Config, index: usize) -> Vec<Problem> {
    let Some(profile) = config.profiles.get(index) else { return Vec::new() };
    let others: Vec<Profile> =
        config.profiles.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, p)| p.clone()).collect();
    problems(profile, &others)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Display, Drive, Resources};

    fn ok_profile() -> Profile {
        Profile { name: "A".into(), host: "pc.example.internal".into(), username: "u".into(), ..Profile::default() }
    }

    fn fields(p: &Profile, others: &[Profile]) -> Vec<Field> {
        problems(p, others).into_iter().map(|p| p.field).collect()
    }

    #[test]
    fn a_complete_profile_has_no_problems() {
        assert!(problems(&ok_profile(), &[]).is_empty());
        let v6 = Profile { host: "fe80::1".into(), ..ok_profile() };
        assert!(problems(&v6, &[]).is_empty());
    }

    #[test]
    fn name_and_host_are_required_and_the_name_unique() {
        let p = Profile { name: " ".into(), host: String::new(), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Name, Field::Host]);
        assert_eq!(fields(&ok_profile(), &[Profile { name: "a".into(), ..Profile::default() }]), [Field::Name]);
    }

    #[test]
    fn a_port_on_the_address_is_refused() {
        let p = Profile { host: "pc:3390".into(), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Host]);
        let p = Profile { host: "pc 2".into(), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Host]);
        let p = Profile { port: Some(0), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Host]);
    }

    #[test]
    fn a_stored_password_needs_a_user_name() {
        let p = Profile { username: String::new(), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Username]);
        let p = Profile { username: String::new(), password: PasswordMode::Ask, ..ok_profile() };
        assert!(fields(&p, &[]).is_empty());
    }

    #[test]
    fn line_breaks_would_break_the_argument_lines() {
        let p = Profile { username: "a\nb".into(), domain: "c\rd".into(), ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Username, Field::Domain]);
    }

    #[test]
    fn sizes_and_drives_are_checked() {
        let p =
            Profile { display: Display { width: Some(50), height: Some(1000), ..Display::default() }, ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Size]);
        // The smallest window Fenestra still recognizes as the session (I1-N6).
        let size = |w, h| Profile {
            display: Display { width: Some(w), height: Some(h), ..Display::default() },
            ..ok_profile()
        };
        assert!(fields(&size(MIN_SIZE.0, MIN_SIZE.1), &[]).is_empty());
        assert_eq!(fields(&size(MIN_SIZE.0 - 1, MIN_SIZE.1), &[]), [Field::Size]);
        assert_eq!(fields(&size(MIN_SIZE.0, MIN_SIZE.1 - 1), &[]), [Field::Size]);
        let drives = vec![Drive { name: "a,b".into(), path: "C:\\".into() }, Drive::default()];
        let p = Profile { resources: Resources { drives, ..Resources::default() }, ..ok_profile() };
        assert_eq!(fields(&p, &[]), [Field::Drives, Field::Drives]);
    }

    #[test]
    fn extra_arguments_must_not_carry_a_password() {
        let p = Profile {
            extra_args: vec![
                "/p:geheim".into(),
                "/Password:x".into(),
                "/args-from:file:x".into(),
                "gfx".into(),
                "/gfx:AVC444".into(),
                "-wallpaper".into(),
                "".into(),
            ],
            ..ok_profile()
        };
        let found = problems(&p, &[]);
        assert_eq!(found.len(), 4, "{found:?}");
        assert!(found.iter().all(|f| f.field == Field::ExtraArgs));
    }

    #[test]
    fn no_secret_reaches_the_configuration_or_a_message() {
        let secrets = [
            "/p:geheim",
            "/gp:geheim",
            "/gat:geheim",
            "/pth:geheim",
            "/pass-the-hash:geheim",
            "/reconnect-cookie:geheim",
            "/assistance:geheim",
            "/gateway:g:gw.example.internal,u:u,p:geheim",
            "/gw:g:gw.example.internal,u:u,p:geheim",
            "/g:p:geheim",
            "/gateway:g:gw,access-token:geheim,type:http",
            "/gateway:g:gw.example.internal,bearer:geheim",
            "/gateway:g:gw.example.internal,p:'ge,heim'",
            "/gateway:g:gw.example.internal,\"p:geheim\"",
            "/gateway:'p:geheim',g:gw.example.internal",
            "/gateway:g:gw.example.internal,\\p:geheim",
            "/smartcard-logon:cert:c,\"pin:geheim\"",
            "/smartcard-logon:cert:c,pin:geheim",
            "/proxy:http://u:geheim@proxy.example.internal:8080",
        ];
        for arg in secrets {
            let why = secret(arg).unwrap_or_else(|| panic!("{arg} holds a secret"));
            assert!(!why.contains("geheim"));
            let p = Profile { extra_args: vec![arg.into()], ..ok_profile() };
            let found = problems(&p, &[]);
            assert_eq!(found.len(), 1, "{arg}: {found:?}");
            assert!(!found[0].message.contains("geheim") && !found[0].message.contains("heim"), "{}", found[0].message);
        }
        for arg in ["/password-is-pin", "/gateway:g:gw,u:u", "/proxy:http://proxy.example.internal:8080", "/assistance"]
        {
            assert_eq!(secret(arg), None, "{arg}");
        }
    }

    #[test]
    fn problems_in_skips_the_profile_itself() {
        let config =
            Config { profiles: vec![ok_profile(), Profile { name: "B".into(), ..ok_profile() }], ..Config::default() };
        assert!(problems_in(&config, 0).is_empty());
        assert!(problems_in(&config, 5).is_empty());
    }
}
