//! Checks a profile before it is saved or connected: every problem with the field it belongs to,
//! so that the settings can show it next to that field.

use crate::config::{Config, PasswordMode, Profile, SIZE_RANGE};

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

/// Arguments Fenestra sets itself or that would undo how it hands over the password.
const RESERVED: [(&str, &str); 4] = [
    ("/p:", "Das Passwort gehört in die Anmeldeinformationsverwaltung, nicht in die Argumente."),
    ("/password", "Das Passwort gehört in die Anmeldeinformationsverwaltung, nicht in die Argumente."),
    ("/args-from", "Fenestra übergibt die Argumente selbst über /args-from."),
    ("/from-stdin", "Fenestra übergibt die Anmeldedaten selbst."),
];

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
    for (value, what) in [(d.width, "Breite"), (d.height, "Höhe")] {
        if let Some(v) = value
            && !SIZE_RANGE.contains(&v)
        {
            out.push(Problem::new(
                Field::Size,
                format!("Die {what} muss zwischen {} und {} Pixeln liegen.", SIZE_RANGE.start(), SIZE_RANGE.end()),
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
        let lower = a.to_lowercase();
        if let Some((_, why)) = RESERVED.iter().find(|(prefix, _)| lower.starts_with(prefix)) {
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
    fn problems_in_skips_the_profile_itself() {
        let config =
            Config { profiles: vec![ok_profile(), Profile { name: "B".into(), ..ok_profile() }], ..Config::default() };
        assert!(problems_in(&config, 0).is_empty());
        assert!(problems_in(&config, 5).is_empty());
    }
}
