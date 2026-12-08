# Review: Monitor mit 64×64 gemessen, Versuch 1

| | |
|---|---|
| Thema | Vollbild-Verbindung bricht im Pre-Connect ab, weil FreeRDP den Monitor mit 64×64 Pixeln misst |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-08 |
| Geprüfter Commit | `50c2468` („Doku: Grenze der Ausweichmessung vor FreeRDP 3.34“) auf `claude/project-thread-v6sv9d`, Diff `a4d641c..50c2468` (Basis `dev`), drei Commits, 5 Dateien |
| Ergebnis | **8.4 – nicht bestanden** (bestanden ab 8.5) |

Maßstab für die Vollständigkeit ist der Auftrag: Auf einem zweiten Windows-PC brach eine
Vollbild-Verbindung (`/f /monitors:2 /w:1920 /h:1080 /window-position:0x0 /dynamic-resolution
+clipboard /audio-mode:2 "/t:<Name> - Fenestra"`) im Pre-Connect ab: „Monitor configuration
virtual desktop width must be 200 <= 64 <= 32766“ (ebenso die Höhe), Monitorliste
`[0] [primary] {0x0-64x64} [2] {64x64, … desktopScale: 100, deviceScale: 100}`, danach
`[preConnect]: Update size to 64x64`. Ursache finden und beheben; die FreeRDP-Version auf dem PC
ist nicht sicher bekannt (vermutlich 3.2x bis 3.34).

Gelesen: CLAUDE.md, docs/reviews/README.md, `vollbild-taskleiste-attempt-2.md` (Vorbild), der Diff
ganz; dazu in `src/platform/windows.rs` `title_of`, `windows_of`, `session_candidates`,
`session_windows`, `minimize`, `close`, `adopt_window`, `spawn_as_fenestra` und die Tests, in
`src/session.rs` `minimize`, `handle_requests`, `watch_window`, `adopt_with` und `launch`, in
`src/freerdp.rs` `command`, `start` und `version`, `CHANGELOG.md`, `docs/architecture.md`, README.
FreeRDP-Quellen (Scratchpad, Tags): `client/SDL/SDL3/sdl_window.cpp` aller Tags von 3.22.0 bis
3.34.1 (dazu die Kopie von 3.34.2), `sdl_monitor.cpp` (3.24.0, 3.30.0, 3.34.1), `sdl_context.cpp`
(`preConnect`, `updateWindow`, `updateWindowList`, `drawToWindow`, Fensterereignisse,
`addOrUpdateDisplay`), `sdl_disp.cpp`, `libfreerdp/core/settings.c` (`log_monitor`). SDL3
(master, Scratchpad): `SDL_windowsvideo.c` (DPI-Bewusstsein), `SDL_windowsmodes.c`
(`WIN_GetDisplayBounds`, `WIN_GetContentScale`), `SDL_windowswindow.c` (`WIN_SetWindowFullscreen`),
`SDL_video.c` (`SDL_SetWindowFullscreen`, `SDL_ShouldMinimizeOnFocusLoss`). Aus dem Cargo-Cache:
`winit` 0.30.13 (`become_dpi_aware`) und die Bindung von `SetThreadDpiAwarenessContext` in
`windows` 0.62.2. Windows steht nicht zur Verfügung: Die Windows-Teile sind gelesen und für
`x86_64-pc-windows-gnu` übersetzt und gelinkt, nicht ausgeführt.

## Prüfbefehle

Im Repository auf `50c2468` (Arbeitsbaum sauber):

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 136 Tests bestanden, 0 fehlgeschlagen (vier neue in `platform::tests`) |
| `cargo test --target x86_64-pc-windows-gnu --no-run` | übersetzt und gelinkt, mit dem neuen Windows-Test `a_started_program_gets_the_environment_and_the_monitor_fallback`; nicht ausgeführt |

Review-Tests: `review-tests/monitor-64x64_attempt_1.rs` (zum Ausführen nach
`tests/monitor_64x64_attempt_1.rs` kopieren, `cargo test --test monitor_64x64_attempt_1`, Kopie
wieder entfernen; so geprüft, Clippy sauber), 3 Tests. Bestehen:
`the_block_splits_back_into_the_environment_freerdp_gets` (ein Umgebungsblock mit `=C:`,
`=ExitCode`, Umlaut im Namen, `=` im Wert und leerem Wert zerfällt nach den Regeln von Windows
wieder in genau die Variablen, sortiert, Fenestras Variable genau einmal) und
`an_empty_own_value_is_still_the_users_choice` (ein leerer eigener Wert bleibt; FreeRDP liest ihn
als „an“, wie ohne Fenestra). Schlägt fehl und belegt M1-N4:
`a_session_named_like_a_measuring_window_is_still_a_session`.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), jeder neue
`unsafe`-Block hat einen `// SAFETY:`-Kommentar (`monitor_dpis`: Rückruf, `GetDpiForMonitor`,
beide `SetThreadDpiAwarenessContext`, `EnumDisplayMonitors`; `CreateProcessW` erweitert), keine
Passwörter berührt (sie gehen weiter über stdin), keine Modellnamen. Ein echter Rechnername steht
neu in einem Test (M1-N3).

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.5 | 2.550 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 7.5 | 1.500 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 9.0 | 0.900 |
| Dokumentation | 10 % | 7.5 | 0.750 |
| **Gesamt** | 100 % | | **8.4** |

Rechnung: 0.30 · 8.5 + 0.20 · 7.5 + 0.15 · 9.5 + 0.15 · 8.5 + 0.10 · 9.0 + 0.10 · 7.5
= 2.55 + 1.50 + 1.425 + 1.275 + 0.90 + 0.75 = 8.40.

**Begründung in Kürze.** Der Mechanismus ist richtig erkannt: Unter Windows misst der SDL-Client
(ab 3.23) jeden Monitor mit einem 64×64-Fenster `SdlWindow::query(<id>)`, das Vollbild werden
soll; bleibt es klein, scheitert die Prüfung der Monitorliste. Die Ausweichmessung über
`FREERDP_WLROOTS_HACK` ist der einzige Hebel, den FreeRDP von außen bietet, `1` ist der richtige
Wert, und die Bedingung „alle Monitore 96 DPI“ ist mit dem SDL3-Quelltext belegt (Bounds in
Pixeln, Faktor = effektive DPI / 96). Der Umgebungsblock ist sorgfältig gebaut (versteckte
`=C:`-Variablen, Sortierung ohne Groß-/Kleinschreibung, ungültige Einträge, eigener Wert des
Nutzers in jeder Schreibweise), die reinen Funktionen sind gut getestet, die DPI-Abfrage ist
vorsichtig (jeder Fehler heißt: keine Variable). Was fehlt: Die eigentliche Ursache ist offen, die
Wirkung hängt an FreeRDP-Version und Skalierung, und Fenestra schreibt weder seine Entscheidung
noch die Version ins Protokoll. Schlägt es beim nächsten Test des Auftraggebers wieder fehl, ist
nicht zu sehen, warum; das CHANGELOG meldet es trotzdem ohne Bedingung als behoben (M1-M1). Die
Versionsangaben in Kommentar und Doku sind unvollständig, vor 3.34 sogar zu pessimistisch (M1-N1).
Dazu kommen seltene Nebenwirkungen, weil die Variable für jede Verbindung und die ganze Sitzung
gilt (M1-N2), ein Rechnername in einem Test (M1-N3) und Kleinigkeiten (M1-N4). Vorschlag für die
Schulnote im Pull Request: **3 (befriedigend)**: sauber gebauter, gut begründeter Ausweg, aber die
Ursache bleibt offen, und ein Fehlschlag wäre nicht zu diagnostizieren.

## Status früherer Befunde

Erster Versuch dieses Themas; keine früheren Befunde.

## Geprüft und ohne Befund

* **Verhalten der Variable in FreeRDP:** `SdlWindow::tryFallback` liest `FREERDP_WLROOTS_HACK`
  vor jeder Plattformprüfung, also auch unter Windows: `0` schaltet aus, jeder andere Wert (auch
  ein leerer) ein, `force` setzt zusätzlich `isFullscreen`. Ab 3.34.0 ruft `rect()` sie als
  `placeholder && tryFallback(true)` auf (Breite oder Höhe unter 200), in 3.24.0 bis 3.33.1 als
  `tryFallback(fs)` mit dem Vollbild-Flag des Fensters und ohne Größenbedingung, vor 3.24 gibt es
  sie nicht. `1` ist die richtige Wahl: `force` würde vor 3.34 jedes Fenster erfassen, auch ein
  Sitzungsfenster im Fenstermodus, dessen Größe dann bei jeder Änderung (`updateWindow` aus
  `sdl_disp`) durch die des Monitors ersetzt würde.
* **Skalierung:** SDL3 erklärt den Prozess ohne Hint per-monitor-v2-aware
  (`WIN_InitDPIAwareness`), `WIN_GetDisplayBounds` liefert `rcMonitor` in Pixeln, die
  `pixel_density` der Modi ist unter Windows 1.0, `content_scale` ist effektive DPI / 96
  (`WIN_GetContentScale`, ebenfalls `GetDpiForMonitor(MDT_EFFECTIVE_DPI)`). Die Ausweichmessung
  multipliziert in 3.24–3.33 mit `content_scale`, ab 3.34 mit `pixel_density` und, weil die 1.0
  ist, wieder mit `content_scale`. Bei 96 DPI ist der Faktor 1 und das Ergebnis genau, bei 150 %
  wird aus 2560×1440 3840×2160, wie dokumentiert. Fenestra fragt genau den Wert ab, den SDL nimmt.
* **Log des Nutzers:** `desktopScale: 100` ist `SDL_GetWindowDisplayScale` des Messfensters mal
  100 (`makeMonitor`). Das Messfenster für Monitor 2 lag also auf einem Monitor mit 100 %; die
  Bedingung ist dort plausibel erfüllt. `/monitors:2` ist eine gültige Kennung: Eine ungültige
  bricht in `sdl_detect_monitors` früher und mit anderer Meldung ab („Supplied monitor ID … is
  invalid“, 3.24 bis 3.34).
* **DPI-Abfrage:** Der Thread wird für die Abfrage per-monitor-v2-aware und danach zurückgesetzt,
  nur wenn der Wechsel gelang (ein Rückgabewert `NULL` heißt: nichts geändert). Ein Monitor ohne
  lesbare DPI zählt als 0, kein Monitor als leere Liste; beides heißt: keine Variable. Scheitert
  der Wechsel (Windows vor 10 1703), bleibt der Prozess dank `winit` (`become_dpi_aware`:
  per-monitor v2, sonst v1) per-monitor-aware und liest echte Werte; nur ein DPI-unaware Prozess
  bekäme überall 96, das ist Fenestra nicht. `SetThreadDpiAwarenessContext` wird zur Ladezeit
  importiert (ab Windows 10 1607); Rust setzt ohnehin Windows 10 voraus.
* **Umgebungsblock:** `std::env::vars_os` liefert unter Windows auch die versteckten
  `=C:`-Variablen (Name endet am ersten `=` nach dem ersten Zeichen), `environment_block` behält
  sie, die Sortierung legt sie nach vorn. Sortiert wird Zeichen für Zeichen in Großbuchstaben wie
  bei Windows (`ß` bleibt), stabil; leere Namen, `=` ab dem zweiten Zeichen und NUL fallen weg; ein
  leerer Block sind zwei NUL. `CREATE_UNICODE_ENVIRONMENT` ist gesetzt, der Puffer lebt bis nach
  `CreateProcessW`. Ohne Variable bekommt FreeRDP genau Fenestras Umgebung, wie zuvor mit `None`.
  Ein Wert des Nutzers bleibt in jeder Schreibweise und auch leer; das entspricht dem Verhalten
  ohne Fenestra.
* **Messfenster in Ruhe:** `windows_of` liest den Titel nur sichtbarer Fenster der PID und lässt
  `SdlWindow::query(…)` weg; das wirkt auf Zuordnung (`adopt_with`), Auswahl der Sitzung,
  Minimieren und Schließen (`session_windows`). Als Sitzung zählten Messfenster schon vorher nie
  (Titelvergleich). Der Titel ist von 3.23 bis 3.34 gleich; 3.22 und älter haben keine
  Messfenster. Ein Fenster, dem Fenestra nie `WM_CLOSE` schickt, schließt FreeRDP selbst.
* **Abfragen:** `/version` und `/list:monitor` laufen weiter über `std::process::Command` ohne die
  Variable; `/list:monitor` nutzt nur `SDL_GetDisplayBounds`, keine Messfenster.

## Unsicherheiten

* **Ursache:** Warum das Messfenster nicht Vollbild wird, bleibt offen. Ausgeschlossen habe ich
  eine ungültige Monitor-Kennung (siehe oben), das Minimieren beim Fokusverlust
  (`SDL_ShouldMinimizeOnFocusLoss` gilt ohne Hint nur für exklusives Vollbild, das Messfenster ist
  Desktop-Vollbild) und eine falsche Skalierung (`desktopScale: 100`). Der Wächter vor dieser
  Änderung kommt als Ursache kaum in Frage: Er handelt höchstens alle 150 ms und ändert nur Symbol
  und Fenster-Eigenschaften, nicht die Größe. Das In-Ruhe-Lassen ist eine Vorsichtsmaßnahme.
* **Vollbild-Flag vor 3.34:** Im SDL3-Quelltext setzt der Windows-Treiber das Flag schon beim
  Versuch (`WIN_SetWindowFullscreen` sendet `SDL_EVENT_WINDOW_ENTER_FULLSCREEN` vor
  `SetWindowPos`). Es fehlt nur, wenn SDL den Wechsel gar nicht versucht (verstecktes Fenster,
  Fehler vorher). Vor 3.34 hilft die Variable also wahrscheinlich in mehr Fällen, als die Doku
  sagt. Welche SDL-Fassung im Windows-Build von FreeRDP steckt, ist nicht geprüft.
* **Windows-Test und CI:** `a_started_program_gets_the_environment_and_the_monitor_fallback` ist
  nur übersetzt. Den CI-Lauf für `50c2468` habe ich nicht abgefragt (kein Netzzugriff erlaubt).
  Vor dem Merge sollte der Windows-Job grün sein.

## Neue Befunde

### M1-M1 – Mittel – Wirkung an Version und Skalierung gebunden, aber nirgends sichtbar

`src/platform/windows.rs:490-495`, `src/session.rs:350-367`, `CHANGELOG.md:27-31`,
`docs/architecture.md:125-126`

Die Ursache ist nicht gefunden, die Änderung ist ein Ausweg mit Bedingungen: Er wirkt sicher nur,
wenn FreeRDP 3.34 oder neuer ist und alle Monitore mit 100 % laufen. Bei 3.24–3.33 wirkt er nur,
wenn SDL das Messfenster als Vollbild führt; vor 3.24 gar nicht. Bei einem skalierten Monitor setzt
Fenestra die Variable bewusst nicht, dann bleibt der Fehler. Die Version auf dem PC des
Auftraggebers ist unbekannt. Er testet die Testbuilds selbst; ob der Ausweg dort greift, zeigt
also erst sein nächster Versuch. Fenestra kennt alle drei Größen (`freerdp::version`, die DPI je
Monitor aus `monitor_dpis`, ob die Variable gesetzt, ausgelassen oder vom Nutzer vorgegeben ist),
schreibt aber keine davon ins Protokoll. Kommt die Meldung „virtual desktop width must be 200 <=
64“ wieder, ist nicht zu unterscheiden, ob die Variable fehlte (Skalierung), ob FreeRDP zu alt war
oder ob sie wirkte und die Ursache woanders liegt. Das CHANGELOG führt den Punkt ohne jede
Bedingung unter „Behoben“.

Vorschlag: beim Start eine Zeile in Fenestras Protokoll der Verbindung, etwa „Monitore: 96, 96
DPI; FreeRDP 3.30.0; Ausweichmessung an (`FREERDP_WLROOTS_HACK=1`)“ bzw. „aus (Monitor mit 120
DPI)“ bzw. „vom Nutzer gesetzt: …“. Das CHANGELOG nennt die Bedingungen („ab FreeRDP 3.34 sicher,
bei 100 % Skalierung“). Hilfreich, aber für 8.5 nicht nötig: die Meldung im Protokoll von FreeRDP
erkennen und im Status einen deutschen Hinweis zeigen (FreeRDP aktualisieren, Skalierung).

### M1-N1 – Niedrig – Versionsgrenzen der Ausweichmessung unvollständig

`src/platform/mod.rs:251-259`, `docs/architecture.md:111-120`

* Vor 3.24 gibt es `tryFallback` nicht, die Variable wirkt dort nicht (3.23 misst schon mit
  Messfenstern). Die Doku sagt nur „davor“.
* In 3.24–3.33 ersetzt die Ausweichmessung die Größe *jedes* Fensters mit Vollbild-Flag, gleich
  wie groß: nicht nur die von zu klein gemessenen Messfenstern, sondern auch die der
  Sitzungsfenster bei `/f` und `/multimon`. Bei 96 DPI ist das gleichwertig (Monitor gleich
  Fenster), bei Skalierung würde auch jede gelungene Sitzung zu groß gerechnet. Das ist ein
  zweiter, gewichtigerer Grund für die DPI-Bedingung; die Doku nennt nur das Messfenster.
* „für Fenster, die als Vollbild gelten, also nicht für ein Messfenster, das gar nicht Vollbild
  wurde“: Unter Windows gilt ein Fenster für SDL schon nach dem Versuch als Vollbild (siehe
  „Unsicherheiten“); die Grenze verläuft beim Flag, nicht bei der erreichten Größe.
* „unter 200 Pixeln“ heißt: Breite *oder* Höhe unter 200.

Vorschlag: „wirkt ab 3.24: bis 3.33 für jedes Fenster, das SDL als Vollbild führt (auch die
Sitzung), ab 3.34 für jedes Fenster mit Breite oder Höhe unter 200 Pixeln“.

### M1-N2 – Niedrig – Die Variable gilt für jede Verbindung und die ganze Sitzung

`src/platform/windows.rs:490-495`, `src/freerdp.rs:81`

* Fenestra setzt sie für jede Verbindung, auch im Fenstermodus. Dort braucht FreeRDP die Messung
  der Monitore nicht: `sdl_apply_display_properties` kehrt ohne `/f`, `/multimon` und `/workarea`
  früh zurück. Ab 3.34 ersetzt `SdlWindow::rect()` dann die Größe eines Sitzungsfensters, das
  schmaler oder niedriger als 200 Pixel gezogen wird, durch die des Monitors. `updateWindow`
  übernimmt sie in die Monitorliste, mit `/dynamic-resolution` geht sie an den Server
  (`sdl_disp`), und `drawToWindow` rechnet damit. Ohne die Variable bliebe die echte Größe.
* Die DPI werden nur beim Start gelesen. Stellt der Nutzer während der Sitzung die Skalierung um
  oder steckt einen skalierten Monitor an, den FreeRDP neu misst (`addOrUpdateDisplay`), rechnet
  3.24–3.33 jedes Vollbildfenster und 3.34 jedes zu kleine Fenster mit dem neuen Faktor zu groß.

Beides ist selten und wiegt weniger als der Abbruch, den die Variable verhindert. Vorschlag: sie
nur für Verbindungen mit `/f`, `/multimon` oder `/workarea` setzen (Fenestra kennt die Argumente
vor dem Start; `freerdp::start` bräuchte dafür einen Schalter) und den Rest in der Doku nennen.

### M1-N3 – Niedrig – Echter Rechnername in einem Test

`src/platform/mod.rs:625`

Der neue Test `measuring_windows_are_told_apart_by_their_title` nimmt als Sitzungstitel den Namen
eines Rechners aus der Umgebung des Auftraggebers. Nach CLAUDE.md gehören Hostnamen nicht ins
Repository, Beispiele nutzen `example.internal`; das Repository ist seit `a4d641c` öffentlich.
Vorschlag: ein neutraler Name wie „Büro - Fenestra“.

### M1-N4 – Niedrig – Kleinigkeiten

* `src/platform/mod.rs:247-249`: `is_probe_title` prüft nur den Anfang. Beginnt der Name einer
  Verbindung mit `SdlWindow::query(`, überspringt der Wächter das Sitzungsfenster, und die
  Verbindung bleibt auf *verbindet*. Das ist abwegig, aber der Test (`:618-619`) verspricht „only
  their title counts“. Genauer wäre: `SdlWindow::query(`, Ziffern, `)`, Ende. Belegt durch
  `a_session_named_like_a_measuring_window_is_still_a_session`.
* `src/platform/windows.rs:764-767`: Der Windows-Test rechnet den erwarteten Wert mit derselben
  `monitor_dpis()`. Er prüft die Weitergabe der Umgebung, nicht die Entscheidung; ein Satz im
  Kommentar würde das sagen.
* `src/platform/windows.rs:443-444`: Der Doc-Kommentar von `spawn_as_fenestra` nennt die
  Ausnahme „außer der Nutzer setzt die Variable schon“ nicht (sie steht bei `child_environment`).

## Was für 8.5 fehlt

* **M1-M1:** eine Protokollzeile beim Start mit FreeRDP-Version, DPI je Monitor und der
  Entscheidung über die Variable (gesetzt, ausgelassen mit Grund, vom Nutzer vorgegeben); im
  CHANGELOG die Bedingungen statt eines unbedingten „behoben“.
* **M1-N1:** die Versionsgrenzen in `FREERDP_ENV` und `docs/architecture.md` richtigstellen (ab
  3.24; bis 3.33 jedes Vollbildfenster, auch die Sitzung; ab 3.34 Breite oder Höhe unter 200).

Empfohlen, ohne Einfluss auf das Bestehen: M1-N3 (ein Wort), M1-N2 und M1-N4. Die bestehenden
Tests aus `review-tests/monitor-64x64_attempt_1.rs` gehören nach der Behebung in die regulären
Tests (`platform`). Vor dem Merge den Windows-Job der CI abwarten.

Vorschlag für die Schulnote im Pull Request: **3 (befriedigend)**.
