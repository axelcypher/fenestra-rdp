# Review: Monitor mit 64×64 gemessen, Versuch 2

| | |
|---|---|
| Thema | Vollbild-Verbindung bricht im Pre-Connect ab, weil FreeRDP den Monitor mit 64×64 Pixeln misst |
| Versuch | 2 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-08 |
| Geprüfter Commit | `4d42cdc` („Review Versuch 1 (8.4): Protokollzeile, nur bei Vollbild, Versionsgrenzen“) auf `claude/project-thread-v6sv9d`, Diff `a4d641c..4d42cdc` (Basis `dev`), Schwerpunkt `git show 4d42cdc`. Der Branch steht inzwischen auf `e6a2cc2` (zwei Merges alter, schon gemergter Branch-Stände); `git diff 4d42cdc e6a2cc2` ist leer, der geprüfte Baum ist also derselbe. |
| Ergebnis | **8.7 – bestanden** (bestanden ab 8.5) |

Maßstab für die Vollständigkeit ist der Auftrag aus Versuch 1: Auf einem zweiten Windows-PC brach
eine Vollbild-Verbindung (`/f /monitors:2 …`) im Pre-Connect ab, weil FreeRDP den Monitor mit
64×64 Pixeln maß („virtual desktop width must be 200 <= 64“). Ursache finden und beheben; die
FreeRDP-Version auf dem PC ist nicht sicher bekannt. Für Versuch 2 zusätzlich: die Befunde M1-M1
und M1-N1 bis M1-N4 aus [monitor-64x64-attempt-1.md](monitor-64x64-attempt-1.md).

Gelesen: CLAUDE.md, docs/reviews/README.md, der Bericht von Versuch 1, der Diff `a4d641c..4d42cdc`
ganz und `git show 4d42cdc`; dazu ganz `args::arguments` und `args::measures_monitors`,
`MonitorFallback` und die Tests in `src/platform/mod.rs`, in `src/session.rs` `launch`,
`check_and_launch` und den neuen Test samt `#[cfg(unix)]` des Testmoduls, in `src/ui/mod.rs` die
Stelle des Verbindens und `check_program`, in `src/import.rs` die Übernahme von `/f` und
`/multimon`, `CHANGELOG.md`, `docs/architecture.md`. FreeRDP-Quellen (Scratchpad, Tags 3.22.0 bis
3.34.1): `client/common/cmdline.c` und `cmdline.h` (Optionen `f`, `multimon`, `span`, `workarea`,
`app`, `args-from`, `enable_remote_app`, `parse_app_option_program`, `parse_on_off_argument`,
`option_equals`, Parser-Flags), `winpr/libwinpr/utils/cmdline.c` (Sigillen, Werte von Flag- und
Bool-Optionen; 3.24.0, 3.30.0, 3.34.1), `client/common/client.c` (`/span` und `/multimon` setzen
Vollbild), `client/SDL/SDL3/sdl_monitor.cpp` (`sdl_apply_display_properties`,
`sdl_detect_monitors`, `sdl_detect_single_window`, `sdl_apply_max_size`; 3.23.0, 3.28.0, 3.32.0,
3.33.0, 3.34.1), `sdl_context.cpp` (`preConnect`, `detectDisplays`, `addOrUpdateDisplay`),
`sdl_freerdp.cpp` (Aufruf von `detectDisplays`; 3.23.0, 3.30.0, 3.33.1, 3.34.1), `sdl_window.cpp`
(`createDummy`, `query`, `rect`, `tryFallback`; 3.23.0, 3.24.0, 3.33.1, 3.34.0, 3.34.1),
`libfreerdp/core/settings.c` (`freerdp_settings_check_client_after_preconnect`, Prüfung bei leerer
Liste). Windows steht nicht zur Verfügung: Die Windows-Teile sind gelesen und für
`x86_64-pc-windows-gnu` übersetzt und gelinkt, nicht ausgeführt.

## Prüfbefehle

Im Repository auf `e6a2cc2` (= Baum von `4d42cdc`, Arbeitsbaum sauber bis auf meine Review-Tests):

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 141 Tests bestanden, 0 fehlgeschlagen (fünf neue: `args` 1, `platform` 3, `session` 1) |
| `cargo test --target x86_64-pc-windows-gnu --no-run` | übersetzt und gelinkt, mit dem erweiterten Windows-Test `a_started_program_gets_the_environment_and_the_monitor_fallback`; nicht ausgeführt |

Review-Tests: `review-tests/monitor-64x64_attempt_2.rs` (zum Ausführen nach
`tests/monitor_64x64_attempt_2.rs` kopieren, `cargo test --test monitor_64x64_attempt_2`, Kopie
wieder entfernen; so geprüft, Clippy und rustfmt sauber), 4 Tests. Bestehen:
`a_dash_switches_multimon_off_without_a_value` (`-multimon` ohne Wert und `/multimon:OFF` schalten
aus, wie bei FreeRDP) und `the_decision_and_the_environment_agree` (`MonitorFallback::decide` und
`child_environment` passen zusammen: nur bei `On` steht die Variable im Block). Schlagen fehl und
belegen M2-N1: `a_dash_switches_a_flag_on_as_for_freerdp` und `a_remote_app_measures_the_work_area`.
Die drei Review-Tests aus Versuch 1 (`review-tests/monitor-64x64_attempt_1.rs`) bestehen jetzt
alle, auch `a_session_named_like_a_measuring_window_is_still_a_session`.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), kein neuer
`unsafe`-Block (`monitor_dpis` ist nur `pub` geworden), keine Passwörter berührt (sie gehen weiter
über stdin; die neue Protokollzeile enthält nur Version, DPI und den Wert von
`FREERDP_WLROOTS_HACK`), keine Modellnamen. Der Rechnername im Test ist durch „Büro - Fenestra“
ersetzt; im Diff stehen keine Hostnamen oder Adressen mehr.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.5 | 2.550 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.5 | 1.700 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 9.0 | 0.900 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.7** |

Rechnung: 0.30 · 8.5 + 0.20 · 8.5 + 0.15 · 9.5 + 0.15 · 8.5 + 0.10 · 9.0 + 0.10 · 8.5
= 2.55 + 1.70 + 1.425 + 1.275 + 0.90 + 0.85 = 8.70.

**Begründung in Kürze.** Der mittlere Befund aus Versuch 1 ist sauber behoben: Vor FreeRDPs
eigenen Zeilen steht jetzt eine Zeile mit FreeRDP-Version, DPI je Monitor und der Entscheidung
über die Ausweichmessung (an, aus wegen Skalierung oder unbekannter DPI, Wert des Nutzers), bei
jedem Start und Neustart. Kommt die 64×64-Meldung wieder, ist zu unterscheiden, ob die Variable
fehlte, FreeRDP zu alt war oder die Ursache woanders liegt; das CHANGELOG nennt die Bedingungen.
Die Entscheidung ist als reiner Typ `MonitorFallback` gebaut, liest die DPI nur, wenn sie zählen,
und wird über `Launch` → `Watcher` → `launch` → `freerdp::start` → `spawn_as_fenestra` an genau
einer Stelle weitergereicht. Die Versionsgrenzen in Kommentar und Doku stimmen mit dem Quelltext
aller Tags überein. Neu ist eine Lücke im Gegenstück zu M1-N2: `args::measures_monitors` liest
FreeRDPs Syntax an zwei Stellen falsch. `-f`, `-span` und `-workarea` schalten bei FreeRDP *ein*,
nicht aus, und `/app:` (RemoteApp) schaltet die Arbeitsfläche ein, wodurch FreeRDP die gemessene
Liste prüft. Für diese Eingaben bekommt FreeRDP die Variable nicht mehr, die es in Versuch 1 noch
bekam, und das Protokoll schweigt (M2-N1). Das kommt nur über *Weitere Argumente* oder einen Import
herein. Die Einstellungen der Oberfläche erzeugen nur `/f` und `/multimon`, und die sind richtig.
Dazu beschreibt die Doku die Messung ungenau: FreeRDP misst bei jedem Start, nur Verwendung und
Prüfung hängen an den Optionen (M2-N2). Vorschlag für die Schulnote im Pull Request: **2 (gut)**:
Der Ausweg ist jetzt nachvollziehbar und bedingt richtig gemeldet. Die Ursache bleibt offen, und
die Erkennung der Optionen hat zwei kleine, leicht zu schließende Lücken.

## Status früherer Befunde

| Befund | Schweregrad | Status |
|---|---|---|
| M1-M1 – Wirkung an Version und Skalierung gebunden, aber nirgends sichtbar | Mittel | **behoben.** `MonitorFallback::log_line` (`src/platform/mod.rs:304-334`) schreibt „Monitore messen: FreeRDP x.y.z, Monitore mit … DPI, Ausweichmessung an (…)“ bzw. „aus (genau nur, wenn alle Monitore mit 100 % laufen)“ bzw. „… aus der Umgebung bleibt“, mit „Version unbekannt“, „DPI der Monitore unbekannt“ und dem Hinweis „wirkt erst ab FreeRDP 3.24“ für ältere Fassungen. `session::launch` (`src/session.rs:359-372`) schreibt sie vor dem Start, `check_and_launch` (`:476-480`) entscheidet bei jedem Start neu. Die Version kommt aus der Prüfung beim Start von Fenestra (`src/ui/mod.rs:424-425`). Das CHANGELOG (`CHANGELOG.md:27-33`) nennt Ursache offen, Bedingungen (Vollbild, 100 %, keine eigene Variable, ab 3.24, sicher ab 3.34) und die Protokollzeile. Für die Eingaben aus M2-N1 fehlt die Zeile. |
| M1-N1 – Versionsgrenzen unvollständig | Niedrig | **behoben.** `FREERDP_ENV` (`src/platform/mod.rs:256-267`) und `docs/architecture.md:113-117` sagen: ab 3.24, bis 3.33 jedes Fenster mit Vollbild-Flag gleich welcher Größe, also auch die Sitzung, und das Flag steht unter Windows schon nach dem Versuch; ab 3.34 Breite *oder* Höhe unter 200. Geprüft: `tryFallback` fehlt in 3.23.0, `tryFallback(fs)` in 3.24.0 und 3.33.1, `placeholder && tryFallback(true)` in 3.34.0 und 3.34.1. Die DPI-Bedingung ist zusätzlich mit der Vollbild-Sitzung bis 3.33 begründet. |
| M1-N2 – Variable für jede Verbindung und die ganze Sitzung | Niedrig | **behoben, mit neuer Lücke.** Die Variable kommt nur noch, wenn FreeRDP die gemessene Liste verwendet (`args::measures_monitors`, `MonitorFallback::NotNeeded`). Dass die DPI nur beim Start gelesen werden, steht in der Doku (`docs/architecture.md:129-130`) und im Doc-Kommentar von `decide`. Die Erkennung übersieht aber Fälle, in denen FreeRDP die Liste doch prüft (M2-N1). |
| M1-N3 – echter Rechnername in einem Test | Niedrig | **behoben** (`src/platform/mod.rs`, Test `measuring_windows_are_told_apart_by_their_title`: „Büro - Fenestra“). |
| M1-N4 – Kleinigkeiten | Niedrig | **behoben.** `is_probe_title` verlangt genau `SdlWindow::query(` + Ziffern + `)` (`src/platform/mod.rs:246-254`, Test mit Präfix-, Suffix-, Leer- und Teilfällen; `createDummy` schreibt die `SDL_DisplayID` als Zahl). Der Windows-Test prüft beide Fälle der Weitergabe und sagt im Kommentar, dass er die Entscheidung nicht prüft. Der Doc-Kommentar von `spawn_as_fenestra` nennt die Ausnahme des eigenen Werts. |

Die drei Review-Tests aus Versuch 1 stecken in den regulären Tests (`platform::tests`:
`the_block_splits_back_into_the_environment_freerdp_gets`, `an_empty_own_value_is_still_the_users_choice`,
der Fall „SdlWindow::query(Büro) - Fenestra“ in `measuring_windows_are_told_apart_by_their_title`)
und bestehen.

## Geprüft und ohne Befund

* **Entscheidung:** `decide` gibt `NotNeeded` ohne Messung zurück, dann `User` bei eigenem Wert
  (auch leer), sonst `On`/`Inexact` nach `fallback_is_exact`; die DPI werden nur im letzten Fall
  gelesen (Test mit `panic!` im Leser). `adds_variable` ist nur bei `On` wahr. Unter Windows sucht
  `std::env::var_os` ohne Groß-/Kleinschreibung, ebenso `child_environment`; beide sehen also
  denselben eigenen Wert. Ohne Windows hängt `freerdp::start` die Variable nur an, wenn
  `fallback` und kein eigener Wert (`src/freerdp.rs:89-94`).
* **Weitergabe:** `Launch` wird nur in `src/ui/mod.rs:449` gebaut; `measures_monitors` läuft auf
  genau der Liste, die `stdin_payload` an FreeRDP gibt (ohne `/args-from:stdin`, das erst
  `launch` anhängt; sonst wäre jede Verbindung „messend“). `freerdp::start` ist der einzige Weg zu
  `spawn_as_fenestra`; `/version` und `/list:monitor` laufen weiter ohne die Variable. Ein
  Neustart entscheidet neu, mit derselben Messung und Version.
* **FreeRDPs Bedingungen:** `sdl_apply_display_properties` baut die Liste nur bei `Fullscreen`
  oder `UseMultimon` (alle Monitore aus `monitorIds`) oder bei `Workarea` (ein Monitor); sonst
  bleibt sie leer, und `freerdp_settings_client_monitors_check_primary_and_origin` lässt eine leere
  Liste durch („Monitor configuration empty“). `sdl_apply_max_size` läuft über die leere Liste
  und ändert die Größe nicht. `/span` setzt in `client.c` `UseMultimon` und `Fullscreen`. Ab 3.33
  setzt `sdl_detect_monitors` für RemoteApp ohne `/monitors:` `UseMultimon` (siehe M2-N1).
  Groß- und Kleinschreibung: FreeRDP vergleicht Namen mit `strncmp`, wie `measures_monitors`;
  `/F` ist bei FreeRDP ein unbekanntes Argument und bricht ab. Werte von `multimon` vergleicht
  `option_equals` ohne Groß-/Kleinschreibung, wie `eq_ignore_ascii_case("off")`. Ein Argument
  ohne Sigille kann bei Fenestra nie FreeRDPs erstes sein (das ist immer `/v:`), FreeRDP bricht
  dann mit „Invalid sigil“ ab; dass `measures_monitors` es als „misst“ zählt, schadet nicht.
* **Protokoll:** Die Zeile steht vor FreeRDPs eigenen Zeilen (synchron vor dem Start, die
  Lese-Threads starten danach), auch nach einer Erreichbarkeitsprüfung, die bei Erfolg nichts
  schreibt. Der Test dazu läuft nur unter Unix (`#[cfg(unix)]` des Testmoduls) und erwartet dort
  „DPI der Monitore unbekannt“; unter Windows würde er echte DPI sehen, läuft dort aber nicht.
* **Version:** `program_check` hält das Ergebnis von `/version` für das eingestellte Programm;
  ist die Prüfung noch nicht fertig oder gescheitert, steht „Version unbekannt“.

## Unsicherheiten

* **Ursache:** weiter offen. Die neue Protokollzeile ist das Werkzeug, sie beim nächsten Versuch
  des Auftraggebers einzugrenzen.
* **Windows-Test und CI:** `a_started_program_gets_the_environment_and_the_monitor_fallback` ist
  nur übersetzt. Den CI-Lauf für `4d42cdc`/`e6a2cc2` habe ich nicht abgefragt (kein Netzzugriff
  erlaubt). Vor dem Merge sollte der Windows-Job grün sein.
* **SDL-Fassung:** Wie in Versuch 1 nicht geprüft, welche SDL3-Fassung im Windows-Build von
  FreeRDP steckt.

## Neue Befunde

### M2-N1 – Niedrig – `measures_monitors` übersieht Fälle, in denen FreeRDP die gemessene Liste prüft

`src/args.rs:168-187` (Doc-Kommentar `:171`, Regel `:184`), Test `src/args.rs:459`

Der Doc-Kommentar verspricht „As for FreeRDP, the last of each option counts, `-` or the value
`off` switches it off“. Das stimmt nur für `multimon` ohne Wert:

* `f`, `span` und `workarea` sind bei FreeRDP Flag-Optionen (`COMMAND_LINE_VALUE_FLAG`).
  WinPRs Parser setzt für sie unabhängig von der Sigille `cur->Value = (LPSTR)1`
  (`winpr/libwinpr/utils/cmdline.c`, gleich in 3.24.0, 3.30.0 und 3.34.1), und
  `parse_command_line` nimmt `enable = (arg->Value != nullptr)`. `-f` ist also Vollbild wie `/f`
  und `+f`; `/f -f` bleibt Vollbild. `/f:off` ist kein Ausschalten, sondern ein Fehler
  („Unexpected value“), FreeRDP startet dann gar nicht. Fenestras eigener Import liest `-f`
  übrigens richtig als Vollbild (`src/import.rs:66-67`, `:129`).
* Bei `multimon` mit Wert zählt nur der Wert: `-multimon:force` und `-multimon:on` schalten
  ein; `measures_monitors` nimmt jedes führende `-` als „aus“.
* `/app:program:…` (RemoteApp) setzt in allen Fassungen ab 3.23 `FreeRDP_Workarea`
  (`parse_app_option_program` bzw. ab 3.34 `enable_remote_app`). Damit baut
  `sdl_apply_display_properties` die Liste aus dem gemessenen Monitor und prüft sie. Ab 3.33
  nimmt `sdl_detect_monitors` für RemoteApp ohne `/monitors:` sogar alle Monitore (`UseMultimon`).

Für diese Eingaben setzt Fenestra die Variable nicht und schreibt keine Protokollzeile
(`NotNeeded`). Auf dem betroffenen Rechner käme also genau der alte Abbruch zurück, ohne die
Diagnose aus M1-M1. In Versuch 1 bekam FreeRDP die Variable hier noch, das ist für diese Eingaben
ein Rückschritt. Die Oberfläche erzeugt nur `/f` und `/multimon`. Die übrigen Fälle kommen nur über
*Weitere Argumente* oder einen Import, bei dem `/app:`, `/span` und `/workarea` in die weiteren
Argumente wandern. Der Test schreibt das falsche Verhalten fest (`&["/f", "-f"]` als „misst nicht“).
Belegt durch `a_dash_switches_a_flag_on_as_for_freerdp` und `a_remote_app_measures_the_work_area`.

Vorschlag: `f`, `span` und `workarea` mit jeder Sigille als „an“ zählen (einen Wert hat FreeRDP für
sie nicht). Bei `multimon` gilt: mit Wert entscheidet der Wert, ohne Wert die Sigille. `app` als
messend zählen. Den Doc-Kommentar entsprechend fassen und die Fälle in den Test übernehmen.

### M2-N2 – Niedrig – Doku: FreeRDP misst bei jedem Start, nicht nur bei `/f` und Co.

`docs/architecture.md:106-108` und `:120-121`, `src/args.rs:168`, `src/session.rs:249`

„Unter Windows misst der SDL-Client (ab 3.23) für `/f`, `/multimon`, `/span` und `/workarea`
jeden Monitor mit einem kleinen Fenster“ trifft den Quelltext nicht. `detectDisplays()` läuft in
`sdl_freerdp.cpp` bei jedem Start vor `freerdp_client_start`, gleich mit welchen Argumenten (3.23.0,
3.30.0, 3.33.1, 3.34.1), und misst jeden Monitor mit `SdlWindow::query`. Nur ob FreeRDP das Ergebnis
in die Monitorliste übernimmt und prüft, hängt an `/f`, `/multimon` (auch über `/span`), `/workarea`
und `/app:`. Die Entscheidung in Fenestra ist damit richtig begründet, der Satz und der Name
`measures_monitors` („Whether FreeRDP measures the monitors“) aber nicht. Praktisch heißt das auch:
Messfenster erscheinen in jeder Sitzung. Dass der Wächter sie immer in Ruhe lässt, ist also auch im
Fenstermodus nötig. In der Liste der messenden Optionen fehlt `/app:` (M2-N1).

Vorschlag: „Unter Windows misst der SDL-Client (ab 3.23) bei jedem Start jeden Monitor mit einem
kleinen Fenster …; die Größen übernimmt er in die geprüfte Monitorliste bei `/f`, `/multimon`,
`/span`, `/workarea` und `/app:`“. Im Doc-Kommentar „uses and checks the monitors it measured“
statt „measures“; den Namen kann man lassen.

### M2-N3 – Niedrig – Kleinigkeit

* `src/platform/mod.rs:312-318`: Ein Monitor, dessen DPI sich nicht lesen ließen, erscheint in
  der Protokollzeile als „0“ („Monitore mit 0, 96 DPI, Ausweichmessung aus …“). „unbekannt“ an
  dieser Stelle wäre für den Auftraggeber verständlicher.

## Was für 8.5 fehlt

Keine Punkte offen. Empfohlen vor dem Merge, weil billig und nah am Zweck der Änderung: M2-N1 (die
Regel für Flag-Optionen und `/app:` richtigstellen, Test anpassen) und M2-N2 (zwei Sätze Doku).
M2-N3 nach Belieben. Die zwei bestehenden Tests aus `review-tests/monitor-64x64_attempt_2.rs` können
in die regulären Tests (`args`, `platform`), die zwei fehlschlagenden nach der Behebung von M2-N1.
Vor dem Merge den Windows-Job der CI abwarten.

Vorschlag für die Schulnote im Pull Request: **2 (gut)**.
