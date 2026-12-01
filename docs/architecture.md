# Aufbau

Fenestra ist ein Programm (`fenestra.exe`, eine Bibliothek `src/lib.rs` plus `src/main.rs`).
Alles außer `ui` und `platform` ist Logik ohne Fenster und wird mit `cargo test` auch unter
Linux geprüft.

| Modul | Zweck |
|---|---|
| `config` | Die Datei `%APPDATA%\Fenestra\config.toml`: Profile, Anzeige, lokale Geräte. Schlüssel mit Bindestrich wie bei Tessera; unbekannte Schlüssel werden ignoriert, eine kaputte Datei ist ein Fehler (dann speichert Fenestra nichts). Geschrieben wird über eine temporäre Datei und Umbenennen. |
| `validate` | Prüft ein Profil vor dem Speichern und Verbinden (Name eindeutig, Rechner ohne Leerzeichen, kein `/p:` in den weiteren Argumenten usw.). |
| `args` | Macht aus einem Profil die Argumente für FreeRDP, die Zeilen für die Standardeingabe und die Vorschau ohne Passwort. |
| `import` | Liest eine Zeile aus einer `.bat` (cmd-Anführungszeichen, `^`) in ein Profil. |
| `secret` | `Secret`: ein Passwort, das beim Verwerfen überschrieben wird und in `Debug` nie erscheint. |
| `credentials` | Die Anmeldeinformationsverwaltung (`CredReadW`/`CredWriteW`/`CredDeleteW`), Ziel `fenestra/<benutzer>@<rechner>`; unter Linux ein Speicher im Arbeitsspeicher für Tests. |
| `freerdp` | Findet `freerdp-sdl3.exe`, liest Version und Monitorliste (`/version`, `/list:monitor`), immer ohne Konsolenfenster. |
| `monitors` | Liest die Ausgabe von `/list:monitor`. |
| `exit_code` | Beschreibt FreeRDPs Exitcodes in Klartext (aus `client/SDL/SDL3/sdl_utils.hpp`). |
| `session` | Startet FreeRDP und überwacht eine Verbindung in einem eigenen Thread (Wächter). |
| `platform` | Die Fensteraufrufe von Win32 (Sitzungsfenster finden, Toolbar platzieren, Tastenkürzel senden); unter Linux leere Stellvertreter. |
| `ui` | Hauptfenster (Liste, Einstellungen, Import, Allgemein, Dialoge), Toolbar, Design (`theme`, `kit`). |

## Verbinden

1. `ui::App::connect` prüft das Profil und FreeRDP (Version ≥ 3) und bestimmt die Quelle des
   Passworts: gespeichert (Ziel in der Anmeldeinformationsverwaltung), einmal eingegeben oder
   keins (*Jedes Mal fragen*). Fehlt ein gespeichertes Passwort, fragt Fenestra einmal danach.
2. `session::Session::start` startet FreeRDP mit genau einem Argument, `/args-from:stdin`, und
   schreibt die Argumente zeilenweise in die Standardeingabe; das Passwort steht dort als
   `/p:` hinter Benutzer und Domäne. Danach wird die Standardeingabe geschlossen. Das Passwort
   erscheint so nie in einer Befehlszeile, die andere Prozesse lesen können.
3. Die Zeilen entstehen in einer Funktion (`Payload`), die das Passwort erst beim Start aus der
   Anmeldeinformationsverwaltung liest; *Neu verbinden* ruft sie erneut auf. Alle Zwischenwerte
   werden nach Gebrauch überschrieben (`zeroize`).
4. Die Ausgabe von FreeRDP landet (mit unkenntlich gemachten Passwörtern) in einem Protokoll von
   200 Zeilen, das Fenestra beim Fehlschlag unter *Details* zeigt.

## Wächter und Toolbar

Der Wächter (`session::Watcher`) läuft alle 150 ms: Er wartet auf das Ende des Prozesses, sucht
das Sitzungsfenster (das größte sichtbare Fenster des Prozesses, mindestens 480 × 320; vorher gilt
die Verbindung als *verbindet*), führt die Wünsche der Toolbar aus und legt die Toolbar oben
mittig über die Sitzung. Sie wird versteckt, wenn die Sitzung nicht im Vordergrund oder minimiert
ist, und jede Sekunde wieder nach oben geholt. Trennen schickt `WM_CLOSE` (FreeRDP trennt
sauber); nach 5 Sekunden ohne Ende wird der Prozess beendet.

Die Toolbar ist ein eigenes egui-Fenster (deferred viewport), damit sie auch gezeichnet wird,
während das Hauptfenster minimiert ist. Sie wird an ihrem eindeutigen Titel
(`Fenestra Toolbar <n>`) gefunden und bekommt `WS_EX_NOACTIVATE`, damit ein Klick der Sitzung
nicht die Tastatur nimmt. Vollbild und Fangen sendet sie als FreeRDPs Tastenkürzel (rechte
Umschalttaste + Enter bzw. G, Scancodes) an das Sitzungsfenster.

## Entscheidungen und Annahmen

* **Standardeingabe statt `/p:`**: FreeRDP 3 liest Argumente mit `/args-from:stdin`; ältere
  Versionen werden abgelehnt.
* **Nur `freerdp-sdl3.exe`**: dessen Tastenkürzel (Standard: rechte Umschalttaste) und Exitcodes
  sind bekannt. Geänderte Kürzel in `sdl-freerdp.json` kennt Fenestra nicht.
* **Titelleiste von Windows**, per DWM im Farbton der Seite (dunkel oder hell), statt einer
  eigenen gezeichneten Titelleiste wie bei Tessera: weniger Code für ein kleines Werkzeug.
* **Design** wie Tessera: Farben, Größen und Schriften (Segoe UI Variable, Segoe Fluent Icons)
  sind aus Tesseras Einstellungen übernommen (`ui/theme.rs`). Fehlt die Symbolschrift, zeigen
  Toolbar und Knöpfe kurze Wörter.
* **Profile werden nach Namen gefunden** (ohne Groß-/Kleinschreibung); `--connect <Name>` nutzt
  dasselbe.
