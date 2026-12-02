# Review: Knöpfe in der Liste und Status beim Verbinden, Versuch 1

| | |
|---|---|
| Thema | Fehlerbehebung nach dem ersten Test (Knöpfe der Liste, „verbunden“ zu früh) |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-02 |
| Geprüfter Commit | `b5a754b` („Knöpfe in der Liste und Status beim Verbinden beheben“), Basis `b6dc6f6` (`origin/dev`); der Merge-Commit `aba629f` ändert keine Dateien |
| Ergebnis | **8.2 – nicht bestanden** (bestanden ab 8.5) |

Anlass, vom Auftraggeber nach dem ersten Test gemeldet: (1) „Ich kann eine Verbindung nicht
bearbeiten, die Buttons gehen nicht.“ (2) „Es wird nicht geprüft, ob die Gegenstelle erreichbar
ist, es steht sofort verbunden, und erst danach kommt die Prüfung und der Fehler.“

Gelesen: CLAUDE.md, docs/reviews/README.md, docs/reviews/initial-attempt-2.md, der Diff
`origin/dev..HEAD`, vollständig `src/session.rs`, `src/ui/kit.rs`, `src/platform/mod.rs`,
`src/args.rs`; in den betroffenen Teilen `src/ui/mod.rs` (`connect`, `notify`, `collect_ended`,
`show_toolbars`, `list_page`, `update`/`apply`, Beenden-Dialog, `ending_notice`),
`src/ui/editor.rs` (`show`), `src/ui/toolbar.rs`, `src/ui/theme.rs`, `src/validate.rs`,
`src/import.rs`, `src/config.rs`, `src/platform/windows.rs`; README.md, CHANGELOG.md,
docs/architecture.md. Nachgelesen: egui 0.33.3 (`Ui::new_child`, `Ui::scope_dyn`,
`Ui::remember_min_rect`, `WidgetRects::insert`, `containers::frame::Prepared::end`,
`Label::layout_in_ui`, `Context::send_viewport_cmd_to`), winit 0.30.13 (`set_minimized`) und
FreeRDP 3.26.0 (`client/SDL/SDL3/sdl_context.cpp`, `dialogs/sdl_connection_dialog.cpp`,
`dialogs/sdl_dialogs.cpp`, `sdl_freerdp.cpp`, `client/common/cmdline.h`). Oberfläche und Win32
konnte ich nicht ausführen; egui habe ich headless mit `egui::Context::run` und simulierten
Zeigerereignissen geprüft.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 83 Tests bestanden, 0 fehlgeschlagen |

Eigene Tests: `review-tests/fix-list-connect_attempt_1.rs` (nicht eingebunden; zum Ausführen
nach `tests/fix_list_connect_attempt_1.rs` kopieren, dann
`cargo test --test fix_list_connect_attempt_1`; nur Unix). 7 Tests, alle bestehen auf dem
geprüften Stand. Weil `ui::kit` privat ist, bauen die Oberflächentests die Muster und die Zeile
der Liste mit egui nach. Sie belegen die Ursache von (1) samt Gegenprobe, die Behebung auch für
das Menü der Karte, den Abbruch während der Prüfung, die Meldung bei Zeitüberschreitung und
halten FR1-M1, FR1-M2 und FR1-N1 fest (diese Tests bestehen, solange der Mangel besteht).

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), kein neuer
`unsafe`-Block ohne `// SAFETY:`, das Passwort geht weiter nur über die Standardeingabe;
`Launch` zeigt die Payload in `Debug` nicht.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 7.5 | 2.250 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.5 | 1.700 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.0 | 1.350 |
| Testqualität & Abdeckung | 15 % | 8.0 | 1.200 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.0 | 0.800 |
| **Gesamt** | 100 % | | **8.2** |

Rechnung: 0.30 · 7.5 + 0.20 · 8.5 + 0.15 · 9.0 + 0.15 · 8.0 + 0.10 · 8.5 + 0.10 · 8.0
= 2.25 + 1.70 + 1.35 + 1.20 + 0.85 + 0.80 = 8.15, gerundet 8.2.

**Begründung in Kürze.** Beide Ursachen sind richtig gefunden und an der Wurzel behoben. Die
Doppelklick-Fläche der Karte lag tatsächlich über den Knöpfen (egui registriert die Fläche von
`Frame::show` nach dem Inhalt, `Response::interact` macht sie klickbar und lässt sie oben);
`kit::clickable_card` registriert den Hintergrund vor dem Inhalt. „Verbunden“ zählt nur noch für
das Fenster mit dem Sitzungstitel, das der SDL-Client erst in `postConnect` öffnet; minimiert
wird erst dann, und vor dem Start prüft der Wächter per TCP, ob der Rechner antwortet, mit
Abbruch per *Trennen*. Der Umbau ist sauber (`Launch`, `Watcher::begin`, `reachable` als reine
Funktion) und gut getestet, die headless egui-Tests sind ein guter Griff. Abzug gibt es, weil der
Doppelklick auf der Karte jetzt zwei neue spürbare Mängel im gemeldeten Bereich hat: Ein
Doppelklick auf „Verbinden“ trennt sofort wieder (FR1-M1), und ein Doppelklick auf den Namen der
Verbindung kommt nicht mehr an (FR1-M2); beides wird der Auftraggeber beim nächsten Test
wahrscheinlich treffen, zumal das README den Doppelklick jetzt ausdrücklich nennt. Dazu kleinere
Lücken der Prüfung und der Doku. Vorschlag für die Schulnote im Pull Request: **3
(befriedigend)**: Ursachen sauber behoben, aber der Doppelklick bringt zwei neue Mängel genau dort,
wo der Fehler gemeldet wurde.

## Status früherer Befunde

Die Erstfassung (PR #1) ist mit „keine Punkte offen“ abgeschlossen. Status der gemeldeten Fehler:

| Fehler | Status | Beleg |
|---|---|---|
| (1) Knöpfe der Liste reagieren nicht | behoben | Ursache bestätigt: `Prepared::end` meldet die Fläche der Karte mit `allocate_rect` nach dem Inhalt an, `Response::interact` aktualisiert dieses Widget an seiner Stelle (`WidgetRects::insert`, Zweig `Occupied` behält den Index), der Hit-Test nimmt das oberste Klick-Widget. `kit::clickable_card` (`src/ui/kit.rs:42-44`) registriert den Hintergrund in `Ui::new_child` vor dem Inhalt; `remember_min_rect` aktualisiert ihn an derselben Stelle. Tests `src/ui/kit.rs:291-299`; Gegenprobe mit dem alten Muster und Test für das Menü in den Review-Tests. Neue Mängel beim Doppelklick: FR1-M1, FR1-M2. |
| (2) „verbunden“ sofort, Fehler erst danach | behoben | Vorher zählte das größte Fenster ab 480 × 320 auch ohne Titel; der Verbindungsdialog des SDL-Clients ist 600 × 300 logisch, bei 125 % Skalierung also 750 × 375, und galt als Sitzung; minimiert wurde schon beim Start. Jetzt: `pick_session_window` nur mit Titel (`src/platform/mod.rs:68-76`), Titel aus `args::window_title` (`src/args.rs:45-57`), `Event::Connected` beim Übergang `Starting` → `Connected` (`src/session.rs:483-503`), Minimieren erst dann (`src/ui/mod.rs:427-449`), Prüfung vorher (`src/session.rs:384-414`, `:287-311`). Lücken: FR1-N1, FR1-N2. |

Geprüft und ohne Befund:

* **FreeRDP 3.26.0:** Sitzungsfenster entstehen nur in `SdlContext::createWindows` (über
  `waitForWindowsCreated` aus `postConnect`) und bei neu angesteckten Bildschirmen
  (`addDisplayWindow`); der Titel ist `FreeRDP: <name>[:port]` oder der `/t:`-Wert unverändert
  (`SdlContext::windowTitle`). Die Dialoge heißen leer (Verbinden, Fehler), „Retry connection to
  …“, „Credentials required for …“, „Certificate for …“, „[gateway]“ oder „[<rechner>] info“;
  keiner beginnt mit `FreeRDP:`. `/t:` hat den Alias `title` (`cmdline.h:485`); das letzte
  Vorkommen gilt, wie in `window_title`. Die Annahmen tragen (Einschränkung zu `/t:` in FR1-N2).
* **Wächter:** `begin` fragt alle 150 ms nach *Trennen* und wartet sonst auf das Ergebnis der
  Prüfung; der Prüf-Thread läuft im Hintergrund aus. *Trennen* während der Prüfung endet sofort
  als „getrennt“, FreeRDP startet nicht (Review-Test, Abbruch nach unter 1 s). Ein Fehler beim
  Lesen des Passworts oder beim Start endet die Sitzung mit Meldung (`ending_notice` zeigt
  `error`). Die Sperre wird bei keinem Fensteraufruf gehalten, `notify` nie unter der Sperre.
* **Minimieren aus dem Wächter-Thread:** `send_viewport_cmd_to` schreibt unter der Sperre des
  Kontexts in `viewport_for(ROOT).commands` und fordert ein Neuzeichnen an, ist also
  threadsicher. winit minimiert mit `SW_MINIMIZE`; da das Sitzungsfenster dann vorn ist, ist
  Fenestras Fenster nicht aktiv, und es wird kein anderes Fenster aktiviert (nur durch Lesen
  beurteilt). `minimized_by_us` wird erst bei `Connected` gesetzt, ein Fehlschlag stellt also
  nichts unnötig her.
* **Weitere Stellen in `src/ui/`:** kein weiteres `interact` nach dem Inhalt. Die Einstellungsseite
  hat ihre Knöpfe in `TopBottomPanel::bottom(…).show_inside` vor der `ScrollArea`, nichts liegt
  darüber; *Speichern* ist bei Problemen absichtlich gesperrt und nennt das erste. Modale Dialoge
  erscheinen nur bei gesetztem Zustand. Die Karten haben eindeutige Auto-IDs
  (`advance_cursor_after_rect` zählt weiter). Die Toolbar zeichnet nur bei `Connected`.

## Neue Befunde

### FR1-M1 – Mittel – Ein Doppelklick auf „Verbinden“ verbindet und trennt sofort wieder

`src/ui/mod.rs:752-758`; beworben in `README.md:21`

„Verbinden“ (`kit::primary`) und „Trennen“ (`kit::danger`) stehen an derselben Stelle,
rechtsbündig neben „Bearbeiten“; „Trennen“ ist schmaler. Der erste Klick eines Doppelklicks
startet die Verbindung (`ListAction::Connect`; die Sitzung steht noch im selben Bild in
`self.sessions`). Im nächsten Bild steht dort „Trennen“, mit derselben Auto-ID, und der zweite
Klick trifft es, sobald er auf dem rechten Teil von „Verbinden“ liegt. Die Verbindung endet
sofort mit „„X“ wurde getrennt.“, während *Prüft, ob der Rechner antwortet* (bzw. FreeRDP wird
beendet). Angelegt ist das seit PR #1, erreichbar aber erst mit dieser Behebung, weil vorher kein
Knopf Klicks bekam; das README lädt jetzt ausdrücklich zum Doppelklick ein. Für den Auftraggeber
sieht das wieder aus wie „Verbinden geht nicht“. Belegt (Nachbau der Zeile) durch
`a_double_click_on_connect_lands_on_disconnect`.

Vorschlag: den zweiten Klick eines Doppelklicks auf „Trennen“ verwerfen (`clicked() &&
!double_clicked()`) oder „Trennen“ kurz nach dem Start sperren bzw. an anderer Stelle zeigen; mit
einem regulären Test.

### FR1-M2 – Mittel – Ein Doppelklick auf den Namen der Verbindung verbindet nicht mehr

`src/ui/kit.rs:42-44`, `src/ui/mod.rs:714-726`; Test `src/ui/kit.rs:297-298`

egui macht Labels standardmäßig auswählbar (`Interaction::selectable_labels`, Fenestras Theme
ändert das nicht), und auswählbare Labels nehmen Klick und Ziehen an (`Label::layout_in_ui`). Mit
`clickable_card` liegt der Hintergrund der Karte unter ihnen: Ein Doppelklick auf den Namen, auf
`benutzer@rechner` oder auf den Status markiert ein Wort und erreicht die Karte nicht. Nur ein
Doppelklick auf eine freie Stelle der Karte verbindet. Vorher ging der Doppelklick auf den Namen,
der natürlichste Ort dafür. `a_double_click_on_the_card_itself_is_seen` klickt nur in die freie
Ecke unten rechts und deckt das nicht ab. Belegt durch
`a_double_click_on_the_name_does_not_reach_the_card` (mit Gegenprobe auf freier Fläche).

Vorschlag: die Labels der Karte mit `.selectable(false)` zeichnen (oder `selectable_labels` im
Theme abschalten; die Details sind ohnehin ein `TextEdit`); Test mit Doppelklick auf den Namen.

### FR1-N1 – Niedrig – Keine Prüfung bei *Neu verbinden*; Beenden während der Prüfung verliert die Verbindung

`src/session.rs:432`, `src/ui/mod.rs:1026`; Zusagen in `README.md:23` und `docs/architecture.md:27-32`

* *Neu verbinden* (Toolbar) startet FreeRDP in `Watcher::run` direkt über `launch`, ohne
  `reachable`. Ist der Rechner inzwischen weg, zeigt wieder FreeRDP seinen Dialog, Fenestra
  „Verbindet …“. README und Architektur sagen „Vor dem Start prüft Fenestra“ ohne Ausnahme.
  Belegt durch `a_reconnect_skips_the_check`.
* Wer während *Prüft, ob der Rechner antwortet* Fenestra mit „Offen lassen und beenden“ schließt,
  verliert diese Verbindung: FreeRDP startet erst im Wächter-Thread nach der Prüfung und mit dem
  Prozess nie. Der Dialog sagt „Ohne Fenestra laufen sie weiter“. Enges Zeitfenster (bis 5 s je
  Adresse).

Vorschlag: vor dem Neustart dieselbe Prüfung wie in `begin` (oder die Ausnahme dokumentieren);
Sitzungen in `Checking` beim Beenden wie getrennt behandeln oder im Dialog nennen.

### FR1-N2 – Niedrig – Ziel und Titel aus den weiteren Argumenten nur teilweise erkannt

`src/args.rs:62-70`, `src/args.rs:45-57`, `src/platform/windows.rs:104`

* `args::reach` prüft immer `profile.host` und `profile.port()`. FreeRDP 3 kennt `/port:<number>`
  (`cmdline.h:393`; Fenestras Import übernimmt es selbst, `src/import.rs:127`), und ein `/v:` in
  den weiteren Argumenten steht hinter Fenestras `/v:` und gilt. Mit `/port:3390` in den weiteren
  Argumenten prüft Fenestra 3389, meldet „lehnt die Verbindung ab“ und startet FreeRDP nicht,
  obwohl FreeRDP verbinden würde. Abschalten lässt sich die Prüfung nicht.
* Mit `/t:` vergleicht `session_candidates` den Titel als Anfang (`starts_with`), FreeRDP setzt
  ihn aber genau so. Ein kurzer Titel wie `/t:C` passt auf „Credentials required for …“ und
  „Certificate for …“ (`sdl_dialogs.cpp`); der Dialog gälte als Sitzung (verbunden zu früh,
  Toolbar über dem Dialog). Selten.

Vorschlag: `/port:` und `/v:` der weiteren Argumente berücksichtigen oder dann nicht prüfen; bei
eigenem `/t:` auf Gleichheit vergleichen.

### FR1-N3 – Niedrig – Doku stellenweise veraltet oder unklar

* `src/config.rs:16-17`: „Fenestra tells the session window by its size
  ([`crate::platform::pick_session_window`])“ stimmt nicht mehr; die Größe zählt nicht mehr.
* `docs/architecture.md:53`: Nach dem eingefügten Satz über das Minimieren bezieht sich „Sie wird
  versteckt, wenn …“ nicht mehr erkennbar auf die Toolbar; die Zeile ist nicht umbrochen.
* `src/session.rs:9`: überlange Zeile im Moduldoc; „It does the window work itself“ bezieht sich
  nach dem Einschub nicht mehr klar auf den Wächter.

## Was für 8.5 fehlt

FR1-M1 und FR1-M2 beheben, jeweils mit einem regulären Test (Doppelklick auf „Verbinden“ trennt
nicht; Doppelklick auf den Namen verbindet), und den Abbruch während der Prüfung als regulären
Test übernehmen (`a_disconnect_during_the_check_ends_at_once_without_freerdp`). Damit stiegen
Korrektheit auf 8.5, Feature-Vollständigkeit auf 9.0 und Tests auf 8.5, gesamt 8.6. FR1-N1 bis
FR1-N3 sind dafür nicht nötig, aber schnell erledigt.
