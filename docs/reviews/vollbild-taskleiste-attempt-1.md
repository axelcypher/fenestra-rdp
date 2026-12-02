# Review: Vollbild-Knopf und Taskleiste, Versuch 1

| | |
|---|---|
| Thema | Vollbild-Knopf der Toolbar, nur Fenestra in der Taskleiste (PR #4) |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-02 |
| Geprüfter Commit | `afe2356` („Vollbild-Knopf reparieren, nur Fenestra in der Taskleiste“), Diff `10b9c0e..afe2356` (= `origin/dev`), 8 Dateien |
| Ergebnis | **8.4 – nicht bestanden** (bestanden ab 8.5) |

Maßstab für die Vollständigkeit ist der Auftrag des Nutzers: „Das Wechseln zwischen Vollbild und
Fenster geht nicht. Und wenn FreeRDP läuft, wird ein extra Icon in der Taskleiste angezeigt, das
will ich nicht. Es soll nur das Fenestra-Icon gezeigt werden, man soll gar nicht mitbekommen, dass
FreeRDP darunter läuft.“

Gelesen: CLAUDE.md, docs/reviews/README.md, docs/reviews/auto-update-attempt-1.md (Vorbild), der
ganze Diff. Vollständig gelesen: `src/platform/windows.rs`, `src/platform/mod.rs`; in den
betroffenen Teilen: `src/session.rs` (Control, Watcher, Tests), `src/ui/toolbar.rs` (Knöpfe),
`src/ui/mod.rs` (`run`, `app_icon`, Beenden), `src/args.rs` (`window_title`, `arguments`),
`src/freerdp.rs` (`CREATE_NO_WINDOW`), `build.rs`. FreeRDP-Quellen: `kbd-3.16.0.cpp` und
`sdl_input.cpp` (master) aus dem Scratchpad, `sdl_freerdp.cpp` (Ereignisschleife),
`sdl_context.cpp` (Fenstertitel, Verbindungsdialog); dazu von GitHub die Tastaturdateien der Tags
3.17.0 bis 3.34.0 und master (master ist identisch mit der Datei im Scratchpad). Im Crate
`windows` 0.62.2 nachgesehen: `PROPVARIANT` ist die rohe Struktur ohne `Drop`; in `egui-winit`
0.33.3 wirkt `with_app_id` nur unter Linux. Windows steht nicht zur Verfügung: Die Windows-Teile
sind gelesen und für `x86_64-pc-windows-gnu` übersetzt, nicht ausgeführt. Was davon nur nach
Microsoft-Doku und bekannter Praxis beurteilt ist, steht unter „Unsicherheiten“.

## Prüfbefehle

Im eigenen Worktree auf `afe2356`:

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 122 Tests bestanden, 0 fehlgeschlagen |

Eigene Tests: `review-tests/vollbild-taskleiste_attempt_1.rs` (nicht eingebunden; zum Ausführen
nach `tests/vollbild_taskleiste_attempt_1.rs` kopieren, dann
`cargo test --test vollbild_taskleiste_attempt_1`). 6 Tests: `the_session_window_does_not_name_freerdp`
schlägt fehl und belegt VT1-M1 (Titel `FreeRDP:`, kein `/t:`); die übrigen fünf bestehen und
belegen Scancodes, Pausen, die Form der AppUserModelID, die Fallbacks außerhalb von Windows und
dass die Sperre `typing` kürzer ist als ein Doppelklick (VT1-N2).

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy mit `unwrap_used`/`expect_used`
= deny sauber), jeder neue `unsafe`-Block hat einen `// SAFETY:`-Kommentar (`send_key`,
`send_shortcut`, `set_app_identity`, `create_icon`, `Com`, `set_text`, `adopt_window`), keine
Passwörter berührt, keine internen Adressen, keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.5 | 2.550 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 7.5 | 1.500 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.0 | 1.200 |
| Codequalität & Architektur | 10 % | 9.0 | 0.900 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.4** |

Rechnung: 0.30 · 8.5 + 0.20 · 7.5 + 0.15 · 9.5 + 0.15 · 8.0 + 0.10 · 9.0 + 0.10 · 8.5
= 2.55 + 1.50 + 1.425 + 1.20 + 0.90 + 0.85 = 8.425 ≈ 8.4.

**Begründung in Kürze.** Der Vollbild-Fehler ist richtig erkannt und sauber behoben: FreeRDP liest
in allen Releases bis 3.32 die Modifikatoren mit `SDL_GetModState()`, und SDL3 holt beim Pumpen
alle schon anstehenden Fensternachrichten auf einmal in seine Schlange; in einem `SendInput`
gesendet war die Umschalttaste beim Enter also schon los. Mit 50 ms Pause bekommt jede Taste ihren
eigenen Durchlauf; ab 3.33 (`ev.mod`) wirkt das genauso. Die Tasten gehen nur noch an FreeRDP im
Vordergrund, die Umschalttaste wird auf jedem Weg wieder losgelassen, ein zweiter Klick während des
Sendens wird verworfen. Der Taskleisten-Teil ist handwerklich korrekt (`PROPVARIANT` mit
`SHStrDupW`/`PropVariantClear`, COM-Gleichgewicht, `CreateIcon` mit richtig aufgefüllter Maske,
`WM_SETICON` gepostet) und gruppiert FreeRDPs Fenster unter Fenestras Knopf. Am Auftrag „man soll
gar nicht mitbekommen, dass FreeRDP darunter läuft“ fehlt aber zweierlei: Das Sitzungsfenster heißt
weiter „FreeRDP: <Rechner>“ und steht so in der Vorschau von Fenestras Knopf, in Alt+Tab und in der
Titelleiste der Sitzung im Fenster (VT1-M1), und jedes neue Fenster von FreeRDP (Verbindungsdialog,
Sitzung) zeigt bis zur nächsten Runde des Wächters, bis zu 150 ms, seinen eigenen Knopf (VT1-M2).
Dazu niedrige Punkte: falsche Versionsangabe in Kommentar und Doku, ein Doppelklick auf „Eingabe“
schaltet zweimal, angeheftet zeigt die Taskleiste das leere Standardsymbol. Vorschlag für die
Schulnote im Pull Request: **3 (befriedigend)**: Ursache gründlich belegt und sauber gelöst, die
Taskleiste im Kern richtig, aber FreeRDP bleibt sichtbar.

## Status früherer Befunde

Erster Versuch zu diesem Thema; keine früheren Befunde.

## Geprüft und ohne Befund

* **Ursache Vollbild:** `kbd-3.16.0.cpp:545` liest `SDL_GetModState()`; ebenso alle Tags von 3.17.0
  bis 3.32.0, erst 3.33.0, 3.34.0 und master nehmen `ev.mod`. Die Schleife in
  `sdl_freerdp.cpp:171-176` (`SDL_WaitEventTimeout(nullptr, …)`, dann `SDL_PeepEvents` je ein
  Ereignis) pumpt erst wieder, wenn die Schlange samt Sentinel abgearbeitet ist. Vier Ereignisse in
  einem `SendInput` landen deshalb in einem Durchlauf, der Modifikatorstand ist beim Enter schon
  „ohne Umschalttaste“, und das Enter ging als normale Taste an die Gegenstelle: plausibel und
  deterministisch, passt zur Meldung des Nutzers. Mit 50 ms Pause wird das Enter in einem eigenen
  Durchlauf gepumpt und behandelt, bevor das Loslassen der Umschalttaste gepumpt wird. Restrisiko:
  Steht der SDL-Hauptthread von FreeRDP mehr als etwa 100 ms (zwischen Enter und Loslassen), kommt
  das Kürzel wieder als Taste an; das ist hinnehmbar. SDLs Tastatur-Hook beim Fangen lässt
  Umschalttaste und Enter durch.
* **Scancodes:** rechte Umschalttaste `0x36` ohne Erweiterung, Enter `0x1c` (nicht Ziffernblock),
  G `0x22`; unabhängig vom Tastaturlayout. Kein Autorepeat bei eingespeisten Tasten.
* **Fokus und hängende Taste:** Gesendet wird nur, wenn ein Fenster des FreeRDP-Prozesses im
  Vordergrund ist; der Vergleich über die PID nimmt jedes Fenster der Sitzung, auch eines je
  Monitor. `SetForegroundWindow` aus dem Hilfsthread ist erlaubt, weil Fenestra die letzte Eingabe
  bekam (der Klick auf die Toolbar). Nach dem Drücken der Umschalttaste gibt es keinen Weg ohne
  Loslassen (kein `?`, kein Panik-Pfad); geht der Vordergrund verloren, wird losgelassen und
  abgebrochen. Ein Wechsel in den Mikrosekunden zwischen Prüfung und `SendInput` ist hinnehmbar.
  Die alte Fassung sendete auch dann, wenn ein anderes Programm vorn war; das ist jetzt besser.
* **Sperre `typing`:** unter der Sperre gesetzt, im Thread und bei gescheitertem `spawn`
  zurückgesetzt; die Sperre wird während Pausen und `SendInput` nicht gehalten. Endet die Sitzung
  während des Sendens, scheitert die Vordergrund-Prüfung.
* **PID:** Fenestra hält das Prozess-Handle von FreeRDP (`Child`), solange der Wächter läuft;
  Windows vergibt die PID so lange nicht neu. Die Tasten und die Taskleisten-Eigenschaften
  treffen also nur FreeRDPs Fenster.
* **`PROPVARIANT`:** In `windows` 0.62.2 ist `StructuredStorage::PROPVARIANT` die rohe Struktur ohne
  `Drop`; `VT_LPWSTR` mit einer Kopie aus `SHStrDupW` (CoTaskMem) und danach `PropVariantClear` ist
  richtig, ohne Doppelfreigabe; `SetValue` kopiert den Wert.
* **COM:** `CoInitializeEx` mit `S_FALSE` zählt als Erfolg und wird mit `CoUninitialize`
  ausgeglichen, `RPC_E_CHANGED_MODE` nicht. Der Store endet mit der Closure vor `_com`. STA ohne
  Nachrichtenschleife reicht für das prozessinterne Objekt.
* **Symbol:** `CreateIcon` mit 32 bpp: BGRA, Zeilen von oben nach unten wie in `IconData`; die
  AND-Maske hat je Zeile `ceil(w/16)·2` Bytes (Monochrom-DDB, auf 16 Bit aufgefüllt), alle Größen
  mit `checked_mul`/`try_from`. Das Symbol lebt bis zum Ende von Fenestra; beim Beenden trennt
  Fenestra die Verbindungen. `WM_SETICON` trägt ein Handle, keinen Zeiger, darf also gepostet
  werden; der Wächter wartet nicht auf FreeRDP.
* **Kennung:** `SetCurrentProcessExplicitAppUserModelID` vor dem ersten Fenster (`ui::run`);
  `with_app_id("fenestra")` wirkt in `egui-winit` 0.33.3 nur unter Linux, also kein Widerspruch.
  `Latinum.Fenestra` erfüllt die Regeln (höchstens 128 Zeichen, keine Leerzeichen, mit Punkt).
  `RelaunchCommand` und `RelaunchDisplayNameResource` werden zusammen und vor der ID gesetzt.
* **Buchführung im Wächter:** jedes Fenster einmal, vergessene Fenster (geschlossen oder
  versteckt) werden beim Wiedererscheinen erneut zugeordnet; nach „Neu verbinden“ beginnt die Liste
  neu (`Tick::default()`).
* **Angeheftete Verknüpfungen:** Eine alte Anheftung trägt die aus dem Pfad gebildete Kennung und
  passt nicht mehr zur festen; das ist in README, Architektur und CHANGELOG genannt (Wortlaut siehe
  VT1-N7). Fenestra legt selbst keine Verknüpfungen an.

## Unsicherheiten

Ohne Windows nicht nachprüfbar, nach Microsoft-Doku und bekannter Praxis plausibel:

* Dass die Taskleiste ein schon sichtbares Fenster eines fremden Prozesses umgruppiert, wenn dessen
  `PKEY_AppUserModel_ID` gesetzt wird. Chromium und Electron (`setAppDetails`) ändern die Kennung
  sichtbarer Fenster zur Laufzeit, und Werkzeuge zum Umgruppieren fremder Fenster nutzen denselben
  Weg; der Fensterspeicher liegt in Fenstereigenschaften und ist prozessübergreifend.
* Dass `SHGetPropertyStoreForWindow`/`SetValue` keine Nachricht an das Zielfenster schickt und
  wartet. Die Doku sagt dazu nichts; hinge es, stünde der Wächter (Doku: „Fensteraufrufe des
  Wächters … warten nicht“).
* Dass ein `HICON` aus Fenestra in FreeRDPs Fenster gezeigt wird (USER-Objekte gelten in der
  ganzen Sitzung; Explorer zeigt Symbole fremder Prozesse auf demselben Weg).
* Das Verhalten angehefteter Knöpfe in VT1-N3 und der Vorschlag `STARTF_TITLEISAPPID` in VT1-M2.

## Neue Befunde

### VT1-M1 – Mittel – Das Sitzungsfenster heißt weiter „FreeRDP: <Rechner>“

`src/args.rs:47-59`, `src/args.rs:84-150`, `src/platform/mod.rs:77`

Ohne eigenes `/t:` übergibt Fenestra keinen Titel, und FreeRDP nennt das Sitzungsfenster
`FreeRDP: <Rechner>[:Port]` (`SdlContext::windowTitle`). Dieser Titel steht in der Vorschau, wenn
der Nutzer auf Fenestras Taskleistenknopf zeigt (dort liegt die Sitzung jetzt), in Alt+Tab und in
der Titelleiste der Sitzung im Fenster, die der jetzt funktionierende Vollbild-Knopf gerade
herbeiführt. Der Auftrag sagt ausdrücklich, man solle gar nicht mitbekommen, dass FreeRDP darunter
läuft. Belegt durch `the_session_window_does_not_name_freerdp` (schlägt fehl: Titel `FreeRDP:`,
kein `/t:`).

Vorschlag: Ohne eigenes `/t:`/`/title:` in den zusätzlichen Argumenten `/t:<Profilname>` (oder
„<Profilname> – Fenestra“) mitgeben und `args::window_title` diesen Titel liefern lassen;
`platform::is_session_title` vergleicht eigene Titel schon exakt, und FreeRDPs Dialog heißt dann
(Stand master) „Connecting to '<Titel>'“, wird also nicht verwechselt. Test und Doku (`SESSION_TITLE`,
Architektur) nachziehen.

### VT1-M2 – Mittel – Jedes neue Fenster von FreeRDP zeigt kurz einen eigenen Knopf

`src/session.rs:33`, `src/session.rs:532-536`, `src/session.rs:559-570`,
`src/platform/windows.rs:301-322`, `docs/architecture.md:89-90`

Die Kennung wird erst gesetzt, wenn der Wächter das Fenster sichtbar findet, also bis zu 150 ms
(`TICK`) nach dem Erscheinen. In der Zeit legt die Taskleiste einen Knopf für FreeRDP an (mit
FreeRDPs Symbol, samt Einblend-Animation) und nimmt ihn beim Umgruppieren wieder weg. Das passiert
bei jedem Verbinden mindestens zweimal (FreeRDPs Dialog „Connecting to …“, dann die Sitzung),
ebenso bei „Neu verbinden“ und bei Zertifikats- oder Anmeldedialogen. Die Doku nennt das, der
Auftrag will aber gerade keinen Knopf von FreeRDP sehen.

Vorschlag: FreeRDP gleich mit Fenestras Kennung starten: `STARTUPINFOW.lpTitle = "Latinum.Fenestra"`
mit `dwFlags |= STARTF_TITLEISAPPID` (dokumentiert für `CreateProcessW`; dann trägt der Prozess die
Kennung von Anfang an, und kein Fenster bekommt einen eigenen Knopf). `std::process::Command` kann
`lpTitle` nicht setzen, das braucht einen eigenen `CreateProcessW`-Aufruf mit den drei Pipes. Das
Symbol per `WM_SETICON` bleibt nötig. Ohne diesen Umbau wenigstens die Lücke verkleinern: ein
`SetWinEventHook` (`EVENT_OBJECT_CREATE`/`EVENT_OBJECT_SHOW`, `WINEVENT_OUTOFCONTEXT`, gefiltert
auf FreeRDPs PID) auf einem Thread mit Nachrichtenschleife ordnet ein Fenster in Millisekunden zu.
Auf Windows prüfen, ob noch etwas aufblitzt.

### VT1-N1 – Niedrig – „bis FreeRDP 3.16“ stimmt nicht

`src/platform/mod.rs:114-118`, `docs/architecture.md:76-79`

Kommentar und Doku sagen, der SDL-Client lese die Umschalttaste „bis FreeRDP 3.16“ mit
`SDL_GetModState()`. Tatsächlich tun das alle Releases bis 3.32.0 (geprüft an den Tags x.y.0:
3.16, 3.17 bis 3.21 `sdl_kbd.cpp`, 3.22 bis 3.32 `sdl_input.cpp`); erst ab 3.33.0 nimmt der Client
`ev.mod`. Die Lösung ist für beide richtig, die Angabe führt aber in die Irre (etwa zur Annahme,
mit einem aktuellen FreeRDP brauche es die Pausen nicht mehr). Vorschlag: „bis FreeRDP 3.32; ab
3.33 liest der Client die Modifikatoren des Ereignisses, die Pausen schaden dort nicht“.

### VT1-N2 – Niedrig – Der zweite Klick eines Doppelklicks schaltet erneut

`src/ui/toolbar.rs:167-182`, `src/session.rs:185-209`

Die Sperre `typing` gilt nur, solange die Tasten gesendet werden (drei Pausen, 150 ms). Die Toolbar
zählt jeden Klick (`clicked.clicked()`), nicht `kit::single_click`. Ein gewöhnlicher Doppelklick
(zweiter Klick nach 150 bis 500 ms) auf „Eingabe“ fängt die Tastatur und gibt sie gleich wieder frei;
bei „Vollbild“ trifft der zweite Klick, solange der Wächter die Toolbar noch nicht verschoben hat,
denselben Knopf und schaltet zurück. In der Liste ist genau das mit `kit::single_click` gelöst
(FR1-M1, FR2-N1). Belegt (dokumentierend) durch `the_typing_lock_is_shorter_than_a_double_click`.
Vorschlag: `kit::single_click` für Vollbild und Eingabe.

### VT1-N3 – Niedrig – Angeheftet zeigt die Taskleiste nicht Fenestras Symbol

`build.rs`, `src/platform/windows.rs:315-318`, `README.md:37-39`

Ein angehefteter Knopf zeigt das Symbol seiner Verknüpfung, also das der `.exe`. `fenestra.exe`
hat kein Symbol als Ressource, und `PKEY_AppUserModel_RelaunchIconResource` wird nicht gesetzt.
Wer Fenestra wie im README beschrieben neu anheftet, sieht in der Taskleiste das leere
Standardsymbol, nicht Fenestras. Das gab es schon vorher, betrifft aber das Ziel „nur das
Fenestra-Icon“. Vorschlag: das Symbol als `.ico` in die `.exe` einbetten (Ressource in `build.rs`)
und `RelaunchIconResource` auf `"<fenestra.exe>",0` setzen.

### VT1-N4 – Niedrig – Eine Kennung für alle Kopien von Fenestra

`src/platform/mod.rs:109`

Vorher bildete Windows die Kennung aus dem Pfad; jetzt teilen alle Kopien `Latinum.Fenestra`. Ein
Testbuild aus dem Buildordner und die angeheftete Release-Fassung landen unter einem Knopf, ein
Klick auf den angehefteten Knopf zeigt dann die Fenster des Testbuilds, und wer aus einem
Testbuild heraus anheftet, heftet dessen Pfad an. Vorschlag: für Testbuilds eine eigene Kennung
(etwa `Latinum.Fenestra.Dev`) oder die Entscheidung in `docs/architecture.md` begründen.

### VT1-N5 – Niedrig – Tastenfolge und Symbolpuffer sind ungetestet

`src/platform/windows.rs:186-214`, `src/platform/windows.rs:232-245`

Die neuen Tests decken den Thread, die Sperre und die Buchführung der Fenster ab. Die eigentlichen
Zusagen (Reihenfolge und Pausen, Abbruch bei Verlust des Vordergrunds, Umschalttaste immer
losgelassen) und die Puffergrößen für `CreateIcon` (BGRA, Maske je Zeile auf 16 Bit) liegen nur im
Windows-Code. Vorschlag: die Folge als reine Funktion über eingespeiste `send`/`sleep`/
`foreground` und die Puffer als `icon_bits(rgba, w, h)` herausziehen und unter Linux testen.

### VT1-N6 – Niedrig – Eine gescheiterte Zuordnung wird nie wiederholt

`src/session.rs:563-568`

Das Fenster wird vor dem Versuch als zugeordnet gemerkt. Scheitert `adopt_window` einmal, behält
das Fenster seinen eigenen Knopf, solange es lebt. Schließt sich ein Dialog zwischen Aufzählung und
Zuordnung, landet „ließ sich nicht Fenestra zuordnen“ im Protokoll und damit in den Fehlerdetails,
obwohl nichts schiefging. Vorschlag: nur bei Erfolg merken (mit wenigen Wiederholungen) und für ein
Fenster, das es nicht mehr gibt (`is_window`), nichts protokollieren.

### VT1-N7 – Niedrig – Kleinigkeiten

* `README.md:38`, `CHANGELOG.md:22-23`, `docs/architecture.md:135-136`: „einmal neu anheften“
  sagt nicht, dass die alte Anheftung zu lösen ist; sonst stehen der alte Knopf und das laufende
  Fenestra nebeneinander.
* `src/platform/windows.rs:238-240`: Die AND-Maske ist leer. Wo ein Symbol ohne Alphakanal
  gezeichnet wird, erscheinen die durchsichtigen Ecken schwarz; die Maske aus dem Alphakanal
  ableiten (Bit gesetzt bei Alpha 0).
* `src/platform/windows.rs:181`: „Blocks for about 200 ms“, es sind drei Pausen, 150 ms (plus
  höchstens 400 ms Warten auf den Vordergrund).

## Was für 8.5 fehlt

* **VT1-M1:** Das Sitzungsfenster darf nicht mehr „FreeRDP: …“ heißen (eigener Titel ohne `/t:`
  des Nutzers), mit Test und Doku.
* **VT1-M2:** Kein eigener Knopf von FreeRDP beim Erscheinen eines Fensters (am besten
  `STARTF_TITLEISAPPID` beim Start, sonst ein WinEvent-Hook statt der 150-ms-Runde), Doku
  nachziehen.

Empfohlen, ohne Einfluss auf das Bestehen: VT1-N1 (zwei Zeilen), VT1-N2 (eine Zeile je Knopf),
VT1-N3 (damit auch angeheftet Fenestras Symbol erscheint). Die Tests aus
`review-tests/vollbild-taskleiste_attempt_1.rs` gehören nach der Behebung in die regulären Suites.
