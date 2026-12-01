# Review: Erstfassung (PR #1), Versuch 1

| | |
|---|---|
| Thema | Erstfassung (PR #1) |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-01 |
| Geprüfter Commit | `0f11837` („feat: Fenestra, a light launcher for FreeRDP's SDL3 client“), Basis `5cfc3d2` |
| Ergebnis | **7.8 – nicht bestanden** (bestanden ab 8.5) |

Gelesen: CLAUDE.md, README.md, CHANGELOG.md, docs/architecture.md, docs/releasing.md,
docs/reviews/README.md, der ganze Code unter `src/`, `build.rs`, `Cargo.toml`, `clippy.toml`,
`.github/workflows/*.yml`, `.github/dependabot.yml`, `.github/scripts/release.sh`. Die Win32-Teile
sind nur durch Lesen beurteilt (Windows-Programme lassen sich hier nicht starten).

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 64 Tests bestanden, 0 fehlgeschlagen |

Eigene Tests: `review-tests/initial_attempt_1.rs` (nicht eingebunden; zum Ausführen nach `tests/`
kopieren). Zwei der drei Tests schlagen auf dem geprüften Stand fehl und belegen I1-M2 und I1-N4.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 6.5 | 1.950 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 9.0 | 1.800 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 8.5 | 1.275 |
| Testqualität & Abdeckung | 15 % | 7.5 | 1.125 |
| Codequalität & Architektur | 10 % | 8.0 | 0.800 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **7.8** |

Rechnung: 0.30 · 6.5 + 0.20 · 9.0 + 0.15 · 8.5 + 0.15 · 7.5 + 0.10 · 8.0 + 0.10 · 8.5
= 1.95 + 1.80 + 1.275 + 1.125 + 0.80 + 0.85 = 7.80.

**Begründung in Kürze.** Für ein kleines Werkzeug ist die Erstfassung sehr vollständig und
sorgfältig: Profile statt `.bat`, Import der `.bat`-Zeile, Einstellungsseite mit Validierung je
Feld, Toolbar mit allen gewünschten Knöpfen, `--connect` für Verknüpfungen, Klartext-Meldungen zu
den Exitcodes. Der Passwortfluss ist gut gelöst (nur ein Argument `/args-from:stdin`, Payload in
`Zeroizing` mit exakt vorab berechneter Kapazität, Blobs von `CredReadW`/`CredWriteW` werden
überschrieben, `Secret` ohne Klartext-`Debug`, Protokoll mit Schwärzung, Passwort im Speicher nur
bei *nicht speichern*). Workflows und `release.sh` sind stimmig (Runner-Wahl, Build-Nummer aus
`HEAD^2`, Testbuild-Kopie nur auf selbst gehosteten Runnern, Release-Check, Tag-Idempotenz).
Die Note drückt vor allem ein Verklemmungsrisiko im Sitzungswächter (I1-H1), das genau die
Toolbar trifft, und Lücken in der Behandlung der Anmeldeinformationen beim Speichern, die ohne
Tests in der Oberfläche liegen (I1-M1, I1-M2).

## Status früherer Befunde

Keine (erster Versuch).

## Befunde

### I1-H1 – Hoch – Wächter hält die Sperre des Zustands über synchrone Fensteraufrufe an den UI-Thread: Verklemmung möglich

`src/session.rs:387-393`, `src/session.rs:422-428` (auch über `end`, `src/session.rs:431`),
`src/platform/windows.rs:351`, `src/platform/windows.rs:402`

Der Wächter-Thread ruft unter gehaltener `Mutex<State>`-Sperre zwei Win32-Funktionen auf, die auf
den UI-Thread warten:

* `place_toolbar` sperrt den Zustand und ruft darin `platform::own_window` auf. Das zählt mit
  `EnumWindows` alle Fenster des eigenen Prozesses auf und liest ihren Titel mit
  `GetWindowTextW`. Für Fenster des eigenen Prozesses schickt `GetWindowTextW` laut Dokumentation
  synchron `WM_GETTEXT` an den besitzenden Thread – hier den UI-Thread (Hauptfenster,
  Toolbar-Viewport, Hilfsfenster von winit). `own_window` läuft bei jedem Takt (150 ms), solange
  die Toolbar noch nicht gefunden ist, also während der ganzen Phase *verbindet* und nach jedem
  Neu-Verbinden.
* `hide_toolbar` sperrt den Zustand und ruft `ShowWindow(SW_HIDE)` für das Toolbar-Fenster auf,
  das dem UI-Thread gehört. `ShowWindow` auf ein Fenster eines anderen Threads wartet, bis dieser
  die Nachricht verarbeitet (deshalb gibt es `ShowWindowAsync`). `hide_toolbar` läuft bei jedem
  Wechsel der Sitzung aus dem Vordergrund, beim Minimieren, nach *Trennen* und am Ende.

Der UI-Thread sperrt denselben Zustand in fast jedem Frame (`ui/toolbar.rs:94`,
`ui/mod.rs:427`, `ui/mod.rs:456`, `ui/mod.rs:666`). winit ruft die Frames aus der
Fensterprozedur (`WM_PAINT`) auf; ein Thread, der auf eine `std::sync::Mutex` wartet, verarbeitet
keine gesendeten Nachrichten.

Fehlerszenario: Die Toolbar ist offen und zeichnet (Hover, Uhr alle 500 ms). Der Nutzer klickt
*Einstellungen* oder *Minimieren*; die Sitzung verliert den Vordergrund. Der Wächter nimmt die
Sperre und ruft `ShowWindow(SW_HIDE)` – der UI-Thread ist gerade mitten im Frame der Toolbar und
will in `Toolbar::show` die Sperre nehmen. Beide warten aufeinander: Hauptfenster und Toolbar
frieren ein, *Trennen* und das Ende der Verbindung werden nie mehr gemeldet; nur das Beenden des
Prozesses hilft. Dasselbe beim Verbinden, wenn der Wächter `WM_GETTEXT` an das Hauptfenster
schickt, während dieses einen Frame zeichnet (z. B. Mausbewegung über der Liste, Wiederholung
jede Sekunde wegen `request_repaint_after`). Nicht ausgeführt (kein Windows), aber aus der
dokumentierten Semantik der Aufrufe und der Sperrfolge im Code belegt.

Vorschlag: Keine Fensteraufrufe unter der Sperre. Handle aus dem Zustand kopieren, Sperre lösen,
dann aufrufen; `toolbar_shown` danach setzen. Für Fenster des eigenen UI-Threads asynchrone
Varianten nutzen (`ShowWindowAsync`, `SetWindowPos` mit `SWP_ASYNCWINDOWPOS`), den Titel mit
`InternalGetWindowText` lesen (schickt keine Nachricht) oder – besser – das HWND der Toolbar
direkt aus dem Viewport holen (eframe/raw-window-handle im Toolbar-Callback) und über den
`Control` an den Wächter geben, statt per Titel zu suchen. Auch `prepare_toolbar`
(`SetWindowLongPtrW`) und `place_toolbar` warten auf den UI-Thread; sie laufen zwar ohne Sperre,
sollten aber ebenfalls asynchron sein.

### I1-M1 – Mittel – Logik der Anmeldeinformationen beim Speichern liegt ungetestet in der Oberfläche

`src/ui/mod.rs:505-557`

`App::save_editor` enthält die heikelste Logik des Werkzeugs: Passwort verschieben bei geändertem
Benutzer oder Rechner, geteilte Einträge (`target_shared`), *Entfernen*, neues Passwort, Kopie
statt Verschieben bei geteilten Einträgen. Sie hängt an `App` (braucht ein eframe-Kontext) und
hat keinen einzigen Test; getestet ist nur der Baustein `credentials::rename`. Dazu kommt, dass
die Änderungen an der Anmeldeinformationsverwaltung **vor** dem Speichern der Konfiguration
passieren und beim Rückrollen (`self.config = before`, Zeile 551-554) nicht zurückgenommen werden.

Fehlerszenario: Benutzer eines Profils ändern, kein neues Passwort; `credentials::rename`
verschiebt den Eintrag nach `fenestra/<neu>@…`. `config.toml` lässt sich nicht schreiben
(Datei von einem Editor, Virenscanner oder Sync-Programm gesperrt). Die Konfiguration wird
zurückgerollt und nennt den alten Benutzer, dessen Eintrag aber gelöscht ist: Beim nächsten
Verbinden fragt Fenestra erneut, der verschobene Eintrag bleibt verwaist. Ebenso bleibt bei einem
neuen Profil ein geschriebenes Passwort ohne Profil zurück. Der Fehler I1-M2 ist genau in dieser
ungetesteten Logik entstanden.

Vorschlag: Die Entscheidung als reine Funktion nach `credentials` ziehen (Eingaben: altes Profil,
neues Profil, neues Passwort, *Entfernen*, geteilt ja/nein; Ausgabe: Liste von Schritten) und mit
`MemoryStore` testen; erst die Konfiguration speichern, dann die Einträge ändern (oder beim
Fehlschlag die Schritte umkehren).

### I1-M2 – Mittel – Nur geänderte Groß-/Kleinschreibung des Benutzers plus neues Passwort löscht das Passwort

`src/ui/mod.rs:529-533`, `src/credentials.rs:185-187`

`credentials::target` schreibt den Rechner klein, den Benutzer aber wie eingegeben.
`save_editor` vergleicht `old != new` als Zeichenkette, die Anmeldeinformationsverwaltung
vergleicht Zielnamen ohne Groß-/Kleinschreibung.

Fehlerszenario: Profil mit Benutzer `User@example.com` und gespeichertem Passwort. Der Nutzer
korrigiert auf `user@example.com` und gibt ein neues Passwort ein. `store.write(new)` überschreibt
den (für Windows identischen) Eintrag, danach löscht `store.delete(old)` ihn wieder, weil
`old != new`. Das eben eingegebene Passwort ist weg; beim nächsten Verbinden fragt Fenestra
erneut. Belegt durch `review-tests/initial_attempt_1.rs`
(`case_only_user_change_with_new_password_keeps_the_password`, schlägt fehl; der `MemoryStore`
bildet die Windows-Semantik bereits nach).

Vorschlag: Ziele ohne Groß-/Kleinschreibung vergleichen (`eq_ignore_ascii_case` bzw. beide
kleinschreiben, auch in `credentials::rename`), oder den Benutzer im Ziel ebenfalls klein
schreiben (mit Übernahme bestehender Einträge).

### I1-N1 – Niedrig – „Jedes Mal fragen“ und „Entfernen“ bei geteiltem Eintrag lassen das Passwort stehen

`src/ui/editor.rs:260`, `src/ui/editor.rs:273-284`, `src/ui/mod.rs:525-528`

Wechselt ein Profil von *Gespeichert* auf *Jedes Mal fragen*, bleibt der Eintrag in der
Anmeldeinformationsverwaltung liegen; der Knopf *Entfernen* ist in diesem Modus gar nicht mehr
sichtbar. README und Seite sagen „Fenestra speichert nichts“. Beim Duplikat eines Profils (oder
einem anderen Profil mit demselben Benutzer und Rechner) zeigt *Entfernen* „Wird beim Speichern
entfernt“, gelöscht wird wegen `old_shared` aber nichts, ohne Hinweis.

Vorschlag: Beim Wechsel auf *Fragen* anbieten bzw. standardmäßig den nicht geteilten Eintrag
entfernen; bei geteiltem Eintrag den Text anpassen („wird von „X“ weiter genutzt“).

### I1-N2 – Niedrig – „Einstellungen“ in der Toolbar verwirft eine offene, ungespeicherte Seite

`src/ui/mod.rs:474-487`, `src/ui/mod.rs:1060`, `src/ui/mod.rs:1078`

`handle_inbox` läuft vor dem Zeichnen der Seite und setzt `self.page` hart auf den Editor des
Sitzungsprofils. Ist gerade ein anderes Profil in Bearbeitung oder der Import mit eingefügter
Zeile offen, gehen diese Eingaben ohne Rückfrage verloren. (Der Kommentar in Zeile 1149 beschreibt
einen anderen Fall und greift hier nicht.)

Vorschlag: Bei offener, geänderter Seite nachfragen oder die Anfrage zurückstellen.

### I1-N3 – Niedrig – Umbenennen eines verbundenen Profils trennt die Zuordnung zur Sitzung

`src/ui/mod.rs:300-302`, `src/ui/mod.rs:481`, `src/ui/mod.rs:1102`, `src/ui/mod.rs:1113`

Sitzungen werden über den Profilnamen zugeordnet (`Session::profile`). Wird ein Profil während
der Verbindung umbenannt und nur gespeichert, zeigt die Liste es als nicht verbunden (*Verbinden*
startet eine zweite Sitzung), *Einstellungen* in der Toolbar findet kein Profil mehr (exakter
Vergleich mit dem alten Namen) und `--connect`-Ende/Meldung nennen den alten Namen.

Vorschlag: Sitzungen an eine stabile Profilkennung binden oder `Session::profile` beim Speichern
nachziehen.

### I1-N4 – Niedrig – Gateway-Passwörter landen im Klartext in `config.toml`

`src/import.rs:417`, `src/import.rs:488-490`, `src/validate.rs:473-478`

Import und Validierung kennen nur `/p:` und `/password`. `/gp:<passwort>` und
`/gateway:…,p:<passwort>` (ebenso `/pth:`) werden beim Import als weitere Argumente übernommen
und gespeichert; die Validierung lässt sie durch. Belegt durch
`review-tests/initial_attempt_1.rs` (`a_gateway_password_never_reaches_the_configuration`).
Für den Auftraggeber derzeit ohne Gateway, deshalb niedrig; die Vorgabe „Passwörter nie in der
Konfiguration“ gilt aber allgemein.

Vorschlag: `/gp:`, `/gateway:`/`/g:` mit `p:`/`password:` und `/pth:` in `RESERVED` bzw. im
Import erkennen und verwerfen (mit Hinweis).

### I1-N5 – Niedrig – Ausgabe von FreeRDP: erste ungültige UTF-8-Zeile beendet das Protokoll

`src/session.rs:270`

`BufReader::lines().map_while(Result::ok)` endet bei der ersten Zeile, die kein gültiges UTF-8
ist (etwa eine Windows-Fehlermeldung in der ANSI-Codepage mit Umlauten). Danach fehlen alle
weiteren Zeilen unter *Details*, und das Lese-Ende der Pipe wird geschlossen.

Vorschlag: `read_until(b'\n')` und `String::from_utf8_lossy`.

### I1-N6 – Niedrig – Erkennung des Sitzungsfensters über die Mindestgröße

`src/platform/mod.rs:58`, `src/platform/mod.rs:63-71`, `src/config.rs:16`

Die Validierung erlaubt Fenstergrößen ab 200 Pixeln, das Sitzungsfenster muss aber mindestens
480 × 320 groß sein. Ein Profil im Fenstermodus mit z. B. `/w:400 /h:300` bleibt dauerhaft
*verbindet*, ohne Toolbar und mit Abbruch statt `WM_CLOSE` beim Trennen. Vermutung (nicht
geprüft): Zertifikats- oder Anmeldedialoge des SDL3-Clients mit langem Text können größer als
480 × 320 sein und würden dann als Sitzung gelten (Toolbar über dem Dialog, Uhr läuft).

Vorschlag: Untergrenze der Validierung an `MIN_SESSION_SIZE` angleichen oder die Erkennung an
die erwartete Größe (Profil, Monitor) knüpfen.

### I1-N7 – Niedrig – Synchrone Fensteraufrufe an FreeRDP aus dem UI-Thread

`src/session.rs:147-152`, `src/platform/windows.rs:292-295`, `src/platform/windows.rs:420-429`,
`src/ui/mod.rs:325-327`

*Minimieren* (Toolbar) und das Hervorholen einer laufenden Sitzung rufen `ShowWindow` auf Fenster
des FreeRDP-Prozesses aus dem UI-Thread auf; hängt FreeRDP (etwa beim Verbindungsabbruch), hängt
Fenestra mit. In `connect` geschieht das zudem innerhalb des `if let` mit der noch gehaltenen
Zustandssperre.

Vorschlag: `ShowWindowAsync` für fremde Fenster; Fensterhandle vor dem Aufruf kopieren.

### I1-N8 – Niedrig – Zwei Instanzen überschreiben gegenseitig die Konfiguration

`src/config.rs:303-315`, `src/ui/mod.rs:66-75`

Eine Desktop-Verknüpfung mit `--connect` startet bei offenem Hauptfenster eine zweite Instanz mit
eigener Kopie der Konfiguration. Speichert jede etwas (z. B. über *Einstellungen* in der Toolbar
der zweiten), gewinnt der letzte Schreiber, Änderungen der anderen gehen verloren.

Vorschlag: Vor dem Speichern prüfen, ob sich die Datei seit dem Laden geändert hat (Zeitstempel
oder Inhalt), oder eine einzige Instanz mit Weitergabe von `--connect`.

### I1-N9 – Niedrig – Kopien des Passworts in egui (Vermutung)

`src/ui/mod.rs:894`, `src/ui/editor.rs:272`

`Secret::with_capacity` vermeidet Umlagerungen, aber `TextEdit` legt nach meinem Kenntnisstand
auch im Passwortmodus eine Rückgängig-Historie mit Kopien des Textes im Speicher von egui an, die
nicht überschrieben werden. Nur im Arbeitsspeicher, nie auf Platte (keine `persistence`); nicht
geprüft. Die Doku („Alle Zwischenwerte werden nach Gebrauch überschrieben“) sollte das
einschränken oder das Feld ohne Historie gebaut werden.

## Was für 8.5 fehlt

1. **I1-H1 beheben**: keine Fensteraufrufe unter der Zustandssperre; asynchrone Aufrufe für
   Fenster des UI-Threads; Toolbar nicht per `GetWindowTextW` suchen.
2. **I1-M1 und I1-M2 beheben**: Entscheidung über die Anmeldeinformationen beim Speichern als
   testbare Funktion mit Tests (Verschieben, geteilt, Entfernen, neues Profil, Fehlschlag beim
   Speichern, nur Groß-/Kleinschreibung geändert); Ziele ohne Groß-/Kleinschreibung vergleichen;
   Reihenfolge Konfiguration/Einträge so, dass ein Fehlschlag nichts verwaist.
3. Die Tests aus `review-tests/initial_attempt_1.rs` in die regulären Suites übernehmen.

Die niedrigen Befunde verhindern das Bestehen nicht; I1-N1 und I1-N4 sind mit wenig Aufwand
mitzunehmen.
