//! Tests des unabhängigen Reviews „Erstfassung (PR #1)“, Versuch 1.
//!
//! Nicht eingebunden. Zum Ausführen in ein Testverzeichnis kopieren (z. B. `tests/`), dann
//! `cargo test --test initial_attempt_1`. Wer die Befunde behebt, übernimmt die Tests in die
//! regulären Suites.

use fenestra::config::{Config, PasswordMode, Profile};
use fenestra::credentials::{self, CredentialStore, MemoryStore};
use fenestra::secret::Secret;
use fenestra::{import, validate};

/// I1-M2: `App::save_editor` schreibt bei neuem Passwort zuerst `new` und löscht danach `old`,
/// wenn `old != new`. Unterscheiden sich die Ziele nur in der Groß-/Kleinschreibung des
/// Benutzers, ist das für die Anmeldeinformationsverwaltung (und den MemoryStore) derselbe
/// Eintrag: das eben gespeicherte Passwort wird gelöscht.
#[test]
fn case_only_user_change_with_new_password_keeps_the_password() {
    let store = MemoryStore::default();
    let original = Profile { name: "A".into(), host: "pc.example.internal".into(), username: "User@example.com".into(), ..Profile::default() };
    let edited = Profile { username: "user@example.com".into(), ..original.clone() };
    let old = credentials::target(&original);
    let new = credentials::target(&edited);
    store.write(&old, "User@example.com", &Secret::new("alt".into())).unwrap();
    assert_ne!(old, new, "die Ziele unterscheiden sich nur in der Schreibweise");

    // Ablauf von save_editor (src/ui/mod.rs:529-533) mit einem neuen Passwort:
    store.write(&new, "user@example.com", &Secret::new("neu".into())).unwrap();
    let had_old = true;
    let old_shared = false;
    if had_old && old != new && !old_shared {
        store.delete(&old).unwrap();
    }
    // Erwartet: das neue Passwort ist gespeichert. Tatsächlich: kein Eintrag mehr.
    assert!(store.exists(&new).unwrap(), "das neue Passwort wurde mit dem alten Eintrag gelöscht");
}

/// I1-N4: Ein Gateway-Passwort aus der .bat landet als weiteres Argument im Klartext in der
/// Konfiguration; die Validierung lässt es durch.
#[test]
fn a_gateway_password_never_reaches_the_configuration() {
    let imported = import::import("freerdp-sdl3.exe /v:pc.example.internal /u:u /gp:geheim /gateway:g:gw.example.internal,u:u,p:geheim2");
    let mut config = Config::default();
    config.profiles.push(Profile { name: "A".into(), ..imported.profile });
    let problems = validate::problems_in(&config, 0);
    let text = config.to_toml().unwrap();
    assert!(
        !problems.is_empty() || !(text.contains("geheim")),
        "Gateway-Passwort im Klartext in config.toml:\n{text}"
    );
}

/// Gegenprobe (besteht): /p: wird beim Import verworfen und von der Validierung abgelehnt.
#[test]
fn the_rdp_password_is_dropped_and_refused() {
    let imported = import::import("freerdp-sdl3.exe /v:pc /u:u /p:geheim");
    assert!(!imported.profile.extra_args.iter().any(|a| a.contains("geheim")));
    let p = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), password: PasswordMode::Stored, extra_args: vec!["/p:x".into()], ..Profile::default() };
    assert!(!validate::problems(&p, &[]).is_empty());
}
