# Review: Vollbild-Knopf und Taskleiste, Versuch 2

| | |
|---|---|
| Thema | Vollbild-Knopf der Toolbar, nur Fenestra in der Taskleiste (PR #4) |
| Versuch | 2 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-02 |
| Geprüfter Commit | `1eefdf1` („Fenstertitel ohne FreeRDP, Kennung ab dem Start, Latinum-Zertifikat“); ganzer PR `10b9c0e..1eefdf1` (= `origin/dev`), neu seit Versuch 1 `afe2356..1eefdf1` (der Merge `aae0374` ändert keinen Inhalt) |
| Ergebnis | **9.0 – bestanden** (bestanden ab 8.5) |

Maßstab für die Vollständigkeit ist der Auftrag des Nutzers: „Das Wechseln zwischen Vollbild und
Fenster geht nicht. Und wenn FreeRDP läuft, wird ein extra Icon in der Taskleiste angezeigt, das
will ich nicht. Es soll nur das Fenestra-Icon gezeigt werden, man soll gar nicht mitbekommen, dass
FreeRDP darunter läuft.“

Gelesen: CLAUDE.md, docs/reviews/README.md, der Bericht von Versuch 1 (Vorbild und Befunde
VT1-*), der Diff `afe2356..1eefdf1` ganz, dazu im ganzen `src/platform/windows.rs`, die neuen Teile
von `src/platform/mod.rs`, `src/args.rs` (Titel, `arguments`, `name_value`), `src/freerdp.rs`
(`Process`, `start`, `find`, `query`), `src/session.rs` (`launch`, Wächter, `adopt_with`, Tests),
`src/ui/toolbar.rs`, `src/ui/kit.rs` (`single_click`), `src/validate.rs` (Name), die Stelle in
`src/ui/mod.rs`, an der `Launch` entsteht, `ui::updates::restart`, `docs/architecture.md`,
`docs/releasing.md`, README, CHANGELOG. FreeRDP-Quellen aus dem Scratchpad: `sdl_context.cpp`
(`windowTitle`, Verbindungsdialog, `setMetadata`, `addDisplayWindow`), `sdl_utils.cpp`,
`sdl_window.cpp`, `cmdline.c` (`args_from_fp`, `/t`), `cmdline.h`, WinPRs `cmdline.c`
(Wertzuweisung, Aliasse), `sdl_freerdp-3.0.0.cpp`; SDL3s Windows-Quellen (`SDL_windows*.c`) auf
eine Kennung durchsucht. Windows steht nicht zur Verfügung: Die Windows-Teile sind gelesen und für
`x86_64-pc-windows-gnu` übersetzt und gelinkt, nicht ausgeführt.

## Prüfbefehle

Im eigenen Worktree auf `1eefdf1`:

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 129 Tests bestanden, 0 fehlgeschlagen |
| `cargo test --no-run --target x86_64-pc-windows-gnu` | übersetzt und gelinkt (mit den drei Windows-Tests für `spawn_as_fenestra`); nicht ausgeführt |

Review-Tests:

* `review-tests/vollbild-taskleiste_attempt_1.rs` (nach `tests/` kopiert, ausgeführt, wieder
  entfernt): 6 von 6 bestehen, auch `the_session_window_does_not_name_freerdp`, der VT1-M1 belegte.
* `review-tests/vollbild-taskleiste_attempt_2.rs` (neu; zum Ausführen nach
  `tests/vollbild_taskleiste_attempt_2.rs` kopieren, `cargo test --test vollbild_taskleiste_attempt_2`,
  Kopie wieder entfernen): 4 Tests. Bestehen: `command_lines_split_back_into_the_same_arguments`
  (jede Zeichenfolge bis vier Zeichen aus Leerzeichen, Tab, Anführungszeichen, Backslash, Buchstabe
  und Umlaut kommt nach den Regeln der C-Laufzeit unverändert zurück, einzeln und paarweise) und
  `the_title_freerdp_gets_is_the_title_fenestra_looks_for` (der letzte `/t:`, den FreeRDP liest, ist
  in zehn üblichen Fällen genau der gesuchte Titel). Schlagen fehl und belegen niedrige Befunde:
  `a_long_name_still_fits_the_title_buffer` (VT2-N1) und
  `an_empty_title_after_an_own_one_is_what_freerdp_takes` (VT2-N2).

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), jeder `unsafe`-Block
hat einen `// SAFETY:`-Kommentar (alle neuen in `spawn_as_fenestra`, `AppProcess`,
`AttributeList` geprüft), keine Passwörter berührt, keine internen Adressen (Beispiele mit
`example.internal`), keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 9.0 | 2.700 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 9.0 | 1.800 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 9.0 | 0.900 |
| Dokumentation | 10 % | 9.0 | 0.900 |
| **Gesamt** | 100 % | | **9.0** |

Rechnung: 0.30 · 9.0 + 0.20 · 9.0 + 0.15 · 9.5 + 0.15 · 8.5 + 0.10 · 9.0 + 0.10 · 9.0
= 2.70 + 1.80 + 1.425 + 1.275 + 0.90 + 0.90 = 9.0.

**Begründung in Kürze.** Beide mittleren Befunde sind behoben. Das Sitzungsfenster heißt jetzt
„<Name> - Fenestra“: Fenestra übergibt den Titel als letzten `/t:`, FreeRDP nimmt ihn in allen
3.x-Fassungen unverändert (`SdlContext::windowTitle`), und der Verbindungsdialog heißt in master
„Connecting to '<Titel>'“, in älteren Fassungen „Connecting to '<Rechner>'“; FreeRDP steht damit
weder in der Vorschau noch in Alt+Tab noch in der Titelleiste. FreeRDP startet über einen eigenen
`CreateProcessW` mit `STARTF_TITLEISAPPID`; nach Microsoft-Doku trägt der Prozess damit Fenestras
Kennung vom Start an, und kein Fenster bekommt mehr einen eigenen Knopf. Der Aufruf ist sauber:
Attributliste mit `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` in einem auf 8 Byte ausgerichteten Puffer,
Lebensdauern über die Reihenfolge der Deklarationen richtig, die Kind-Enden werden nach dem Start
geschlossen, stdin bekommt EOF, Fehler kommen mit ihrem Win32-Code als `io::Error` zurück. Die
Liste der vererbten Handles ist sogar besser als vorher: FreeRDP erbt nie die Pipe einer
gleichzeitigen Abfrage. Die niedrigen Befunde aus Versuch 1 sind bis auf das bewusst offene VT1-N3
erledigt, die reinen Funktionen sind getestet. Übrig bleiben niedrige Kanten beim exakten
Titelvergleich (sehr lange Namen, ein leerer `/t:` nach einem eigenen) und, wie dokumentiert, bis
zu 150 ms FreeRDPs Symbol in der Vorschau eines neuen Fensters. Die Windows-Tests sind übersetzt,
aber nirgends gelaufen (für `1eefdf1` gab es bei der Prüfung noch keinen CI-Lauf). Vorschlag für
die Schulnote im Pull Request: **2 (gut)**: Auftrag erfüllt, Prozessstart sorgfältig gebaut und
begründet, nur Randfälle offen.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| VT1-M1 – Sitzungsfenster heißt „FreeRDP: <Rechner>“ | **behoben** | `src/args.rs:47-70` (`own_title`, `window_title`, `default_title`), `src/args.rs:151-155` (`/t:` nach den weiteren Argumenten, gewinnt auch über einen leeren `/t:` davor), `src/platform/mod.rs:80-82` (nur noch exakt), `SESSION_TITLE` entfällt; Tests `src/args.rs:304` und `src/platform/mod.rs` (`the_title_must_match_exactly`). Randfälle: VT2-N1, VT2-N2 |
| VT1-M2 – neues Fenster zeigt kurz eigenen Knopf | **behoben** (Wirkung nur nach Microsoft-Doku beurteilt, siehe „Unsicherheiten“) | `src/platform/windows.rs:410-488` (`spawn_as_fenestra`, `STARTF_TITLEISAPPID`, `lpTitle = APP_ID`), `src/freerdp.rs:81-102` (`start`), `src/session.rs:350-370`; `docs/architecture.md:89-104`. Rest: Symbol in der Vorschau bis zu 150 ms (VT2-N3) |
| VT1-N1 – „bis FreeRDP 3.16“ | **behoben** | `src/platform/mod.rs:111-116`, `docs/architecture.md:79-82` („bis 3.32, ab 3.33 …“) |
| VT1-N2 – Doppelklick schaltet zweimal | **behoben** | `src/ui/toolbar.rs:173-174` (`kit::single_click` für alle Knöpfe der Toolbar); die Doppelklickzeit kommt aus Windows und gilt für den ganzen `egui::Context`, also auch für das Fenster der Toolbar |
| VT1-N3 – angeheftet ohne Fenestras Symbol | **offen** (bewusst) | `docs/architecture.md:150-152` nennt es als offen (braucht einen Ressourcen-Compiler) |
| VT1-N4 – eine Kennung für alle Kopien | **behoben** (als Entscheidung begründet) | `docs/architecture.md:147-149` |
| VT1-N5 – Tastenfolge und Symbolpuffer ungetestet | **behoben** | `src/platform/mod.rs:148-166` (`type_shortcut`), `:172-190` (`icon_bits`), `:197-225` (`command_line`), Tests `:320`, `:356`, `:373`; Windows-Tests `src/platform/windows.rs:675-701` (nur übersetzt) |
| VT1-N6 – gescheiterte Zuordnung nie wiederholt | **behoben** | `src/session.rs:45`, `:559-593` (`adopt_with`, drei Versuche, Protokoll nur beim letzten Fehlschlag eines noch offenen Fensters), Test `:770` |
| VT1-N7 – Kleinigkeiten | **behoben** | „lösen und neu anheften“ in `README.md:38-40`, `CHANGELOG.md:22-24`, `docs/architecture.md:146-147`; AND-Maske aus dem Alphakanal in `icon_bits`; „drei Pausen (150 ms)“ in `src/platform/windows.rs:196-197` |

## Geprüft und ohne Befund

* **Titel und FreeRDP:** `args_from_fp` nimmt jede Zeile wörtlich (nur Zeilenende entfernt), WinPRs
  Parser trennt am ersten `:` (`/t:Büro: Haupt - Fenestra` ergibt den ganzen Titel), entfernt keine
  Anführungszeichen, kennt `title` als Alias von `t` und überschreibt den Wert mit jedem späteren
  Vorkommen, auch einem leeren. Fenestras `/t:` steht deshalb zu Recht am Ende. `setTitle("Connecting
  to '%s'", title)` übergibt den Titel als Argument, nicht als Formatstring. Der Name hat laut
  `validate` keine Steuerzeichen und ist nicht leer, eine Zeile kann also nicht brechen. Umlaute:
  Fenestra schreibt UTF-8, FreeRDP reicht die Bytes an `SDL_CreateWindowWithProperties` (UTF-8)
  weiter, so wie bisher schon Benutzername und Laufwerke; der Test vergleicht beides.
* **Abgrenzung der Fenster:** Exakter Vergleich: „Connecting to '<Titel>'“, „Certificate for …“,
  „Credentials required for …“ zählen nie als Sitzung; ein eigener kurzer `/t:` des Nutzers ebenso
  wenig (FR1-N2 bleibt erfüllt).
* **Keine andere Kennung:** Weder FreeRDP (`setMetadata` setzt nur SDL-Metadaten) noch SDL3s
  Windows-Treiber (`SDL_windows.c`, `SDL_windowsvideo.c`, `SDL_windowswindow.c`) rufen
  `SetCurrentProcessExplicitAppUserModelID` oder setzen eine Fenster-Kennung; die Kennung aus
  `STARTF_TITLEISAPPID` wird also nicht überschrieben. FreeRDP setzt auch kein eigenes Fenstersymbol
  nach (`SDL_SetWindowIcon` kommt nicht vor), `WM_SETICON` bleibt also stehen.
* **`spawn_as_fenestra` im Einzelnen:** `std::io::pipe` entspricht laut std-Doku `CreatePipe` ohne
  Sicherheitsattribute, also nicht vererbbar und synchron; nur die drei Kind-Enden werden vererbbar
  gemacht und stehen in der Handle-Liste (verschieden, vererbbar, wie verlangt); die Ziel-Handles
  von `STARTF_USESTDHANDLES` sind genau diese. `bInheritHandles = TRUE` mit
  `EXTENDED_STARTUPINFO_PRESENT`, `cb = size_of::<STARTUPINFOEXW>()`, Zeiger auf
  `info.StartupInfo` (gleiche Adresse wie die erweiterte Struktur). `buffer`, `handles` und
  `app_id` leben bis nach `DeleteProcThreadAttributeList` (Drop in umgekehrter Reihenfolge der
  Deklaration; `for h in handles` kopiert das Array, `handles.as_ptr()` zeigt auf das Original).
  Befehlszeile beschreibbar, `lpApplicationName` gesetzt (keine Suche im `PATH`; `freerdp::find`
  prüft denselben Pfad vorher mit `is_file`). Fehlerpfade: Jede `?`-Rückkehr schließt die Pipes über
  ihre Drops. Das Thread-Handle wird geschlossen, das Prozess-Handle lebt als `OwnedHandle` so lange
  wie der Wächter, die PID wird so lange nicht neu vergeben.
* **`try_wait`/`kill`:** `WaitForSingleObject(…, 0)`, erst danach `GetExitCodeProcess` (kein
  Verwechseln mit `STILL_ACTIVE`), `WAIT_FAILED` mit `last_os_error`. Der Code wird wie bei
  `ExitStatus::code` als 32 Bit übernommen. `kill` mit Code 1 wie std; ein schon beendeter Prozess
  gilt als gestoppt. `io_error` macht aus `HRESULT_FROM_WIN32` wieder den Win32-Code (fehlender Pfad
  wird `NotFound`, auch `ERROR_PATH_NOT_FOUND`).
* **Gleichzeitige Prozessstarts:** Zwei Verbindungen, die gleichzeitig starten, erben einander
  nichts (beide mit Handle-Liste). Eine gleichzeitige `freerdp::query` (std, ohne Liste) kann die
  Kind-Enden erben; das verzögert nur das EOF des Protokolls bis zu ihrem Ende (höchstens zehn
  Sekunden), das Ende der Sitzung erkennt der Wächter am Prozess, nicht am EOF. Das schreibende Ende
  von stdin ist nie vererbbar, das EOF für FreeRDP kommt also immer. `ui::updates::restart` startet
  nur, wenn keine Verbindung läuft.
* **`command_line`:** Programm in Anführungszeichen (ein Windows-Pfad enthält keine), Argumente nach
  den Regeln der C-Laufzeit; der Review-Test bestätigt den Rundweg auch für Umlaute und leere
  Argumente. Übergeben wird ohnehin nur `/args-from:stdin`.
* **Trait `freerdp::Process`:** schlank, `Send`, gleiche Bedeutung für `Child` und `AppProcess`;
  die Tests mit dem Ersatz-FreeRDP unter Linux laufen über `freerdp::start`.
* **Zuordnung mit Wiederholung:** jedes Fenster bis zu drei Runden, ein inzwischen geschlossenes
  Fenster wird ohne Protokoll vergessen, ein Fenster, das verschwindet und wiederkommt, beginnt neu.
* **Zertifikat:** `packaging/latinum-codesign.cer` ist ein einzelnes DER-Zertifikat, 1034 Byte,
  ohne privaten Schlüssel (`openssl x509 -inform DER … -text`; kein PKCS#12): `CN=Latinum`,
  selbst ausgestellt, RSA 3072, SHA-256, gültig 02.12.2026 bis 29.11.2036,
  `Basic Constraints: critical, CA:FALSE`, `Key Usage: critical, Digital Signature`, EKU nur
  *Code Signing*. SHA-1-Fingerabdruck `ACBC5CA4…4D5233E3` stimmt mit `docs/releasing.md` überein.
  `package.yml` erwartete die Datei schon seit PR #3.
* **Keine Secrets im Repo:** `docs/releasing.md` nennt Ablageort der PFX, Repository-Secrets und den
  Vault-Pfad mit Schlüsselnamen, keine Werte; das Repository ist privat, und `helen` steht schon in
  CLAUDE.md. Keine internen Adressen.
* **Vollbild:** unverändert gegenüber Versuch 1 (dort ohne Befund), jetzt mit Test der Folge.

## Unsicherheiten

Ohne Windows nicht nachprüfbar:

* **`STARTF_TITLEISAPPID`:** Microsoft dokumentiert das Flag für `CreateProcess` („The lpTitle
  member contains an AppUserModelID. This identifier controls how the taskbar and Start menu present
  the application …“). Dass die Taskleiste es bei einem Konsolenprogramm mit `CREATE_NO_WINDOW` und
  ohne Verknüpfung genauso auswertet, ist nach Doku zu erwarten, aber nur auf Windows zu sehen.
  Wirkt es nicht, bleibt die Lage von Versuch 1 (Zuordnung nach bis zu 150 ms durch den Wächter).
* **Windows-Tests:** Die drei Tests mit `sort.exe` sind übersetzt und gelinkt, aber nicht
  ausgeführt; für `1eefdf1` gab es bei der Prüfung noch keinen CI-Lauf (GitHub-Actions-API). Vor
  dem Merge sollte der Windows-Job grün sein.
* **Umlaute im Titel:** Dass FreeRDP die Zeilen aus stdin unter Windows als UTF-8 und nicht in der
  ANSI-Codepage behandelt, folgt aus dem Quelltext (Bytes unverändert an SDL); kämen sie verändert
  an, passte der exakte Vergleich nicht, und die Verbindung bliebe auf *verbindet*. Einmal mit einem
  Namen wie „Büro“ auf Windows prüfen.
* **Bildschirm angesteckt während der Sitzung:** In FreeRDP master gibt `sdl::utils::windowTitle`
  bei gesetztem `/t:` einen leeren Titel zurück (`sdl_utils.cpp`, genutzt von `addDisplayWindow`).
  Ein so entstehendes Fenster heißt leer statt „FreeRDP: …“; es zählt nicht als Sitzung, nennt aber
  auch FreeRDP nicht. Ein Fehler von FreeRDP, für Fenestra ohne Folgen.
* **Taskleiste „Nie zusammenfassen“:** Dann hat jedes Fenster seinen eigenen Knopf, auch das der
  Sitzung (mit Fenestras Titel und, nach der Zuordnung, Fenestras Symbol). Das ist Windows'
  Darstellung und kein Fehler, aber dort sieht der Nutzer zwei Knöpfe.

## Neue Befunde

### VT2-N1 – Niedrig – Ein sehr langer Name wird nie als Sitzung erkannt

`src/platform/windows.rs:61-67`, `src/validate.rs:98-104`, `src/args.rs:66-70`

`title_of` liest höchstens 255 UTF-16-Einheiten (`InternalGetWindowText` mit 256er-Puffer), der
Vergleich ist jetzt für jede Verbindung exakt, und der Name hat keine Längengrenze. Ab etwa 245
Zeichen Name passt der gelesene Titel nie zum erwarteten: Die Verbindung bleibt auf *verbindet*,
die Toolbar erscheint nicht, das Hauptfenster wird nicht minimiert. Vorher betraf das nur einen
langen eigenen `/t:`. Belegt durch `a_long_name_still_fits_the_title_buffer`. Vorschlag: den Namen
in `validate` begrenzen (etwa 100 Zeichen) oder den Puffer so groß machen, dass jeder erlaubte Titel
hineinpasst.

### VT2-N2 – Niedrig – Ein leerer `/t:` nach einem eigenen passt nicht zu FreeRDP

`src/args.rs:47-53`

`own_title` nimmt den letzten `/t:`/`/title:` *mit Wert*, FreeRDP nimmt den letzten überhaupt.
Steht in den weiteren Argumenten `/t:Erster` und danach `/title:`, sucht Fenestra „Erster“,
FreeRDP setzt einen leeren Titel, und die Verbindung bleibt auf *verbindet*. Ein Bedienfehler,
aber leicht zu vermeiden. Belegt durch `an_empty_title_after_an_own_one_is_what_freerdp_takes`.
Vorschlag: den letzten `/t:`/`/title:` nehmen; ist sein Wert leer, gilt `None` (dann hängt Fenestra
seinen Titel an und gewinnt).

### VT2-N3 – Niedrig – Bis zu 150 ms FreeRDPs Symbol in der Vorschau

`src/session.rs:552-554`, `src/platform/windows.rs:302-310`, `docs/architecture.md:100-101`

Die Gruppierung stimmt jetzt ab dem Start, das Symbol kommt aber weiter erst mit der nächsten Runde
des Wächters (`WM_SETICON`). Bis dahin zeigt ein neues Fenster (Verbindungsdialog, Sitzung) in der
Vorschau des Taskleistenknopfs und in Alt+Tab FreeRDPs Symbol, mit „Nie zusammenfassen“ auch auf
seinem Knopf. Die Doku sagt das offen; im Alltag ist es kaum zu sehen. Vorschlag, falls es auf
Windows auffällt: ein `SetWinEventHook` (`EVENT_OBJECT_SHOW`, `WINEVENT_OUTOFCONTEXT`, gefiltert
auf FreeRDPs PID) setzt das Symbol in Millisekunden; sonst hinnehmen.

### VT2-N4 – Niedrig – Kleinigkeiten

* `src/session.rs:549-551`: Der Kommentar von `adopt_windows` sagt noch „each window once, a
  failure is noted in the log once“; seit VT1-N6 sind es bis zu drei Versuche, protokolliert wird
  nur der letzte Fehlschlag eines noch offenen Fensters (so steht es richtig bei `adopt_with`).
* `src/args.rs:45`: `TITLE_SUFFIX` ist `pub`, wird aber nur in `args` gebraucht.

## Was für 8.5 fehlt

Keine Punkte offen.

Empfohlen, ohne Einfluss auf das Bestehen: vor dem Merge den Windows-Job der CI abwarten (die
Tests von `spawn_as_fenestra` liefen noch nirgends) und einmal auf Windows sehen, dass beim
Verbinden kein Knopf von FreeRDP aufblitzt und ein Name mit Umlaut verbindet. VT2-N1 und VT2-N2
sind je wenige Zeilen; die Tests aus `review-tests/vollbild-taskleiste_attempt_2.rs` gehören nach
der Behebung in die regulären Suites (`args`). VT1-N3 bleibt wie begründet offen.

Vorschlag für die Schulnote im Pull Request: **2 (gut)**.
