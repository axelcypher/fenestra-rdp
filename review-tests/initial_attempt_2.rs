//! Tests des unabhängigen Reviews „Erstfassung (PR #1)“, Versuch 2.
//!
//! Nicht eingebunden. Zum Ausführen in ein Testverzeichnis kopieren (z. B. `tests/`), dann
//! `cargo test --test initial_attempt_2`. Wer die Befunde behebt, übernimmt die Tests in die
//! regulären Suites.
//!
//! Auf dem geprüften Stand (`d28a2e9`) schlagen `secret_aliases_are_recognised` (I2-N1) und
//! `import_never_keeps_part_of_a_gateway_password` (I2-N2) fehl. Die übrigen Tests bestehen und
//! belegen behobene Befunde bzw. das Verhalten hinter I2-N3.

use fenestra::config::{Config, PasswordMode, Profile, ToolbarMode};
use fenestra::credentials::{self, CredentialStore, MemoryStore, PasswordChange, Step};
use fenestra::secret::Secret;
use fenestra::{import, validate};

fn profile_with(extra: &str) -> Profile {
    Profile {
        name: "A".into(),
        host: "pc.example.internal".into(),
        username: "u".into(),
        password: PasswordMode::Stored,
        extra_args: vec![extra.into()],
        ..Profile::default()
    }
}

/// I2-N1: FreeRDP 3 kennt `/gw:` als Alias von `/gateway:`, `bearer:` als weiteren geheimen
/// Teil von `/gateway:` und `/pass-the-hash:` als Alias von `/pth:` (`client/common/cmdline.h`).
/// `validate::secret` erkennt sie nicht; die Validierung lässt sie durch, sie landen im Klartext
/// in `config.toml`.
#[test]
fn secret_aliases_are_recognised() {
    for arg in [
        "/gw:g:gw.example.internal,u:u,p:geheim",
        "/gateway:g:gw.example.internal,bearer:geheim",
        "/pass-the-hash:geheim",
    ] {
        assert!(validate::secret(arg).is_some(), "{arg}: Geheimnis nicht erkannt");
        assert!(!validate::problems(&profile_with(arg), &[]).is_empty(), "{arg}: würde gespeichert");
    }
}

/// I2-N2: FreeRDP erlaubt Kommas in Werten von Kommalisten, wenn sie in `'…'`/`"…"` stehen
/// oder mit `\` maskiert sind (`winpr/libwinpr/utils/cmdline.c`). `validate::secret` trennt
/// stumpf am Komma; beim Import bleibt der Rest des Passworts als eigenes Listenelement stehen
/// und besteht danach die Validierung.
#[test]
fn import_never_keeps_part_of_a_gateway_password() {
    for line in [
        "freerdp-sdl3.exe /v:pc.example.internal /u:u /gateway:g:gw.example.internal,p:'ge,heim'",
        "freerdp-sdl3.exe /v:pc.example.internal /u:u /gateway:g:gw.example.internal,p:ge\\,heim",
    ] {
        let imported = import::import(line);
        let mut config = Config::default();
        config.profiles.push(Profile { name: "A".into(), ..imported.profile });
        let refused = !validate::problems_in(&config, 0).is_empty();
        let text = config.to_toml().unwrap();
        assert!(refused || !text.contains("heim"), "Teil des Passworts in config.toml ({line}):\n{text}");
    }
}

/// Gegenprobe zu I1-N4 (besteht): die im ersten Bericht genannten Formen werden erkannt.
#[test]
fn the_forms_named_in_attempt_1_are_recognised() {
    for arg in ["/gp:geheim", "/gateway:g:gw.example.internal,u:u,p:geheim", "/pth:geheim", "/g:p:geheim"] {
        assert!(validate::secret(arg).is_some(), "{arg}");
        let found = validate::problems(&profile_with(arg), &[]);
        assert_eq!(found.len(), 1, "{arg}: {found:?}");
        assert!(!found[0].message.contains("geheim"));
    }
}

/// Gegenprobe zu I1-M2 (besteht): nur die Schreibweise des Benutzers geändert und ein neues
/// Passwort eingegeben: das neue Passwort bleibt.
#[test]
fn case_only_change_with_a_new_password_keeps_it() {
    let store = MemoryStore::default();
    let original = Profile {
        name: "A".into(),
        host: "pc.example.internal".into(),
        username: "User@example.com".into(),
        ..Profile::default()
    };
    let edited = Profile { username: "user@example.com".into(), ..original.clone() };
    store.write(&credentials::target(&original), "User@example.com", &Secret::new("alt".into())).unwrap();
    let change = PasswordChange {
        old: Some(credentials::target(&original)),
        old_shared: false,
        new: Some((credentials::target(&edited), "user@example.com".into())),
        typed: true,
        forget: false,
    };
    credentials::apply(&store, &change.plan(), &Secret::new("neu".into()), || Ok(())).unwrap();
    assert_eq!(store.read(&credentials::target(&edited)).unwrap().map(|s| s.expose().to_owned()).as_deref(), Some("neu"));
}

/// Beleg zu I2-N3 (besteht): *Entfernen* und danach ein neues Passwort: die Seite meldet „Wird
/// beim Speichern entfernt.“ (`src/ui/editor.rs`), der Plan schreibt aber das neue Passwort und
/// entfernt nichts.
#[test]
fn forget_and_a_typed_password_store_the_password() {
    let c = PasswordChange {
        old: Some("fenestra/u@a".into()),
        old_shared: false,
        new: Some(("fenestra/u@a".into(), "u".into())),
        typed: true,
        forget: true,
    };
    assert_eq!(c.plan(), [Step::Write { target: "fenestra/u@a".into(), username: "u".into() }]);
}

/// Beleg zu I2-N3 (besteht): ein neues Profil (Import), dessen Ziel schon einen verwaisten
/// Eintrag hat. Die Seite bietet *Entfernen* an und meldet danach „Wird beim Speichern
/// entfernt.“; der Plan kennt kein altes Ziel und entfernt nichts.
#[test]
fn forget_on_a_new_profile_removes_nothing() {
    let c = PasswordChange {
        old: None,
        old_shared: false,
        new: Some(("fenestra/u@a".into(), "u".into())),
        typed: false,
        forget: true,
    };
    assert!(c.plan().is_empty());
}

/// Gegenprobe zu I1-N5 (besteht): eine Zeile, die kein UTF-8 ist, beendet das Protokoll nicht.
#[cfg(unix)]
#[test]
fn a_line_that_is_not_utf8_does_not_end_the_log() {
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use fenestra::session::{Notify, Payload, Phase, Session};

    let dir = std::env::temp_dir().join(format!("fenestra-review-2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("fake");
    std::fs::write(&script, "#!/bin/sh\ncat > /dev/null\nprintf 'Fehler \\344\\n'\necho danach\nexit 0\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let notify: Notify = Arc::new(|_| {});
    let payload: Payload = Box::new(|| Ok(zeroize::Zeroizing::new("/v:pc\n".to_owned())));
    let session = Session::start(90, "x".into(), ToolbarMode::Off, script, payload, notify).unwrap();
    let started = Instant::now();
    while !matches!(session.control().state().phase, Phase::Ended(_)) {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(200));
    let log: Vec<String> = session.control().state().log.iter().cloned().collect();
    assert!(log.iter().any(|l| l.starts_with("Fehler ")), "{log:?}");
    assert!(log.iter().any(|l| l == "danach"), "{log:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
