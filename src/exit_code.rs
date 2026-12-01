//! What FreeRDP's exit code means, in words for the user. The numbers are those of the SDL
//! client (`client/SDL/SDL3/sdl_utils.hpp`, `sdl::error::EXIT_CODE`).

/// How a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Ended normally: disconnected, logged off, closed by the user.
    Normal,
    /// Ended with an error.
    Error,
}

/// The meaning of an exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ending {
    pub kind: Kind,
    pub text: String,
}

/// The meaning of `code`.
pub fn describe(code: i32) -> Ending {
    let normal = |t: &str| Ending { kind: Kind::Normal, text: t.to_owned() };
    let error = |t: &str| Ending { kind: Kind::Error, text: t.to_owned() };
    match code {
        0 => normal("Die Verbindung wurde beendet."),
        1 => normal("Die Verbindung wurde getrennt."),
        2 => normal("Die Sitzung wurde abgemeldet."),
        3 => normal("Die Sitzung wurde wegen Untätigkeit getrennt."),
        4 => error("Die Anmeldung hat zu lange gedauert."),
        5 => normal("Eine andere Verbindung hat die Sitzung übernommen."),
        6 | 129 => error("Dem Server oder FreeRDP fehlt Arbeitsspeicher."),
        7 | 8 => error("Der Server hat die Verbindung abgelehnt."),
        9 | 144 => error("Dem Konto fehlen die Rechte für eine Remoteverbindung."),
        10 => error("Der Server verlangt neue Anmeldedaten."),
        11 | 12 => normal("Die Sitzung wurde vom Server getrennt."),
        16..=31 => error("Der Server meldet einen Lizenzfehler."),
        32..=127 => error("Die Verbindung brach mit einem RDP-Protokollfehler ab."),
        128 => error("FreeRDP hat die Argumente nicht verstanden (Details unten)."),
        130 => error("Die Verbindung brach mit einem Protokollfehler ab."),
        131 | 137 | 141 | 142 => error("Die Verbindung ist fehlgeschlagen."),
        132 => error("Die Anmeldung ist fehlgeschlagen."),
        133 => error("Client und Server konnten sich nicht auf ein Sicherheitsprotokoll einigen."),
        134 => error("Die Anmeldung wurde abgelehnt. Stimmen Benutzername und Passwort?"),
        135 => error("Das Konto ist gesperrt."),
        136 | 138 => error("FreeRDP konnte die Verbindung nicht vorbereiten."),
        139 | 140 => error("Die Adresse des Rechners wurde nicht gefunden."),
        143 => error("Die gesicherte Verbindung (TLS) ist fehlgeschlagen."),
        145 => normal("Die Verbindung wurde abgebrochen."),
        147 => error("Der Rechner ist nicht erreichbar."),
        148 | 149 | 152 => error("Das Passwort ist abgelaufen und muss geändert werden."),
        150 => error("Der Kerberos-Server ist nicht erreichbar."),
        151 => error("Das Konto ist deaktiviert."),
        153 => error("Das Zertifikat des Clients wurde widerrufen."),
        154 => error("Das Passwort ist falsch."),
        155 => error("Der Zugriff wurde verweigert."),
        156 => error("Für das Konto gelten Anmeldebeschränkungen."),
        157 => error("Das Konto ist abgelaufen."),
        158 => error("Das Konto darf sich so nicht anmelden."),
        159 => error("Es fehlen Anmeldedaten."),
        160 => error("Der Rechner startet gerade."),
        161 => error("Der Server verlangt eine hybride Anmeldung (NLA)."),
        _ => error(&format!("FreeRDP wurde mit Code {code} beendet.")),
    }
}

/// Whether `code` hints at a wrong or missing password, so that Fenestra offers to change the
/// stored one.
pub fn credentials_suspect(code: i32) -> bool {
    matches!(code, 10 | 132 | 134 | 154 | 159)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_endings_and_errors() {
        for code in [0, 1, 2, 11, 145] {
            assert_eq!(describe(code).kind, Kind::Normal, "{code}");
        }
        for code in [128, 131, 134, 147, 154, 255, -1] {
            assert_eq!(describe(code).kind, Kind::Error, "{code}");
        }
        assert!(describe(999).text.contains("999"));
    }

    #[test]
    fn password_problems_are_recognised() {
        assert!(credentials_suspect(154));
        assert!(credentials_suspect(134));
        assert!(!credentials_suspect(147));
        assert!(!credentials_suspect(0));
    }
}
