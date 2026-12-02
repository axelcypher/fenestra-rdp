# Review: Knöpfe in der Liste und Status beim Verbinden, Versuch 2

| | |
|---|---|
| Thema | Fehlerbehebung nach dem ersten Test (Knöpfe der Liste, „verbunden“ zu früh) |
| Versuch | 2 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-02 |
| Geprüfter Commit | `527743f` („Befunde aus Review fix-list-connect 1 beheben“), Nachbesserung gegenüber `b5a754b`; ganzer PR gegen `origin/dev` (`b6dc6f6`), der Merge-Commit `aba629f` ändert keine Dateien |
| Ergebnis | **8.8 – bestanden** (bestanden ab 8.5) |

Anlass, vom Auftraggeber nach dem ersten Test gemeldet: (1) „Ich kann eine Verbindung nicht
bearbeiten, die Buttons gehen nicht.“ (2) „Es wird nicht geprüft, ob die Gegenstelle erreichbar
ist, es steht sofort verbunden, und erst danach kommt die Prüfung und der Fehler.“ Versuch 1
bekam 8.2 (FR1-M1, FR1-M2 mittel; FR1-N1 bis FR1-N3 niedrig).

Gelesen: CLAUDE.md, docs/reviews/README.md, docs/reviews/fix-list-connect-attempt-1.md, der
Diff `b5a754b..527743f` und zur Einordnung `origin/dev..HEAD`; vollständig `src/session.rs`
(ohne Tests), `src/args.rs` (`server`, `name_value`, `window_title`, `reach`, `arguments`); in
den betroffenen Teilen `src/ui/kit.rs`, `src/ui/mod.rs` (`notify`, `collect_ended`,
`list_page`, `quit_window`, `ending_notice`, `connect`), `src/platform/mod.rs`,
`src/platform/windows.rs` (`title_of`, `session_candidates`); README.md, CHANGELOG.md,
docs/architecture.md, `.github/workflows/ci.yml`. Nachgelesen: egui 0.33.3
(`Response::double_clicked_by`, `InputState::button_double_clicked`, Zählung der Klicks in
`PointerState`, `InputOptions::max_double_click_delay`; eframe und egui-winit 0.33.3 übernehmen
die Doppelklickzeit des Systems nicht) und FreeRDP (`client/common/cmdline.c`: `/port:` wird erst
nach allen anderen Argumenten ausgewertet, `parse_host_options`, `value_to_int`; `cmdline.h`;
`SdlContext::windowTitle` in `sdl_context.cpp` 3.26). Oberfläche und Win32 konnte ich nicht
ausführen; egui habe ich headless mit `egui::Context::run` und simulierten Zeigerereignissen
geprüft.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 88 Tests bestanden, 0 fehlgeschlagen (zweimal wiederholt, stabil) |
| CI des Commits (GitHub, Check-Runs) | Format, Linux, Windows, MSRV grün |

Eigene Tests: `review-tests/fix-list-connect_attempt_2.rs` (nicht eingebunden; zum Ausführen
nach `tests/fix_list_connect_attempt_2.rs` kopieren, dann
`cargo test --test fix_list_connect_attempt_2`; nur Unix; mit Clippy `-D warnings` sauber).
9 Tests, alle bestehen auf dem geprüften Stand (dreimal wiederholt). Gegenprobe: Mit den alten
Mustern (`clicked()` statt `single_click`, auswählbare Labels) schlagen die Tests zu FR1-M1 und
FR1-M2 fehl. Dreifachklick und langsamen Doppelklick habe ich zusätzlich in einer Kopie des Repos
direkt gegen `kit::single_click` und `kit::clickable_card` geprüft (gleiches Ergebnis). Der Test
`a_reconnect_skips_the_check` aus Versuch 1 schlägt auf diesem Stand erwartungsgemäß fehl
(kein zweiter Start), die nachgebauten Oberflächentests aus Versuch 1 bilden den alten Code nach
und sagen über diesen Stand nichts.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), kein neuer
`unsafe`-Block; das Passwort geht weiter nur über die Standardeingabe, `Launch` zeigt die Payload
in `Debug` nicht.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 9.0 | 2.700 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 9.0 | 1.800 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.0 | 1.350 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.8** |

Rechnung: 0.30 · 9.0 + 0.20 · 9.0 + 0.15 · 9.0 + 0.15 · 8.5 + 0.10 · 8.5 + 0.10 · 8.5
= 2.70 + 1.80 + 1.35 + 1.275 + 0.85 + 0.85 = 8.825, gerundet 8.8.

**Begründung in Kürze.** Alle fünf Befunde aus Versuch 1 sind behoben, und zwar an der richtigen
Stelle: Der zweite Klick eines Doppelklicks zählt auf „Verbinden“/„Trennen“ nicht mehr
(`kit::single_click`), die Labels der Karte nehmen keine Klicks mehr an, *Neu verbinden* läuft
durch dieselbe Prüfung wie der erste Start (`Watcher::check_and_launch`), `/port:` und ein
eigenes `/v:` werden so behandelt, wie FreeRDP sie auswertet, und ein eigener `/t:` muss genau
passen. Der geforderte Test für den Abbruch während der Prüfung steckt in den regulären Tests,
dazu Tests für die erneute Prüfung, den Doppelklick auf Namen und Knopf, `/port:` und den Titel.
Neue Fehler hat die Nachbesserung nicht gebracht. Übrig sind zwei niedrige Punkte: Der Schutz vor
dem Trennen greift nur beim Doppelklick im Sinne von egui (nicht beim Dreifachklick und nicht beim
langsamen Doppelklick zwischen 0.3 und 0.5 s, FR2-N1), und die Doku hat zwei, drei Kleinigkeiten
(FR2-N2). Abzug bei den Tests, weil die Verdrahtung in `list_page` selbst ungetestet bleibt (die
`kit`-Tests prüfen das Muster an einem festen Knopf) und der Abbruch während der erneuten Prüfung
nur in den Review-Tests steht. Vorschlag für die Schulnote im Pull Request: **2 (gut)**: Beide
gemeldeten Fehler und alle Befunde aus Versuch 1 sind belegt behoben, offen sind nur zwei niedrige
Randfälle.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| FR1-M1 (Mittel): Doppelklick auf „Verbinden“ trennt sofort wieder | behoben | `kit::single_click` (`src/ui/kit.rs:55-57`) verwirft einen Klick, der zugleich Doppelklick ist; `list_page` nutzt es für „Verbinden“ und „Trennen“ (`src/ui/mod.rs:755`, `:758`). egui erkennt den Doppelklick nach Zeit, nicht nach Widget (`InputState::button_double_clicked`), also auch dann, wenn der zweite Klick auf dem neuen „Trennen“ landet. Belegt im Nachbau der Zeile mit Tausch der Knöpfe (`a_double_click_on_connect_connects_once`, Mitte und rechter Rand: 1 Verbinden, 0 Trennen) und regulär an einem festen Knopf (`src/ui/kit.rs`, `a_double_click_on_a_button_is_one_single_click`). Rest beim Dreifach- und langsamen Doppelklick: FR2-N1. |
| FR1-M2 (Mittel): Doppelklick auf den Namen verbindet nicht | behoben | `clickable_card` setzt im eigenen Scope `interaction.selectable_labels = false` (`src/ui/kit.rs:47`); die Änderung bleibt auf die Karte beschränkt (`style_mut` auf dem Kind-`Ui`). Ein Doppelklick auf Name, `benutzer@rechner`, Status und freie Fläche erreicht die Karte und verbindet genau einmal (`a_double_click_on_any_text_of_the_card_connects`); das Menü der Karte geht weiter (`the_menu_still_works_on_the_card`). Regulärer Test `a_double_click_on_the_name_reaches_the_card`. Kein Verlust: Vor PR #2 lag die Fläche der Karte über allem, auswählbar waren die Labels auch da nicht. |
| FR1-N1 (Niedrig): keine Prüfung bei *Neu verbinden*; Beenden während der Prüfung | behoben | `Watcher::check_and_launch` (`src/session.rs:405-435`) setzt `Checking`, prüft mit Abbruch per *Trennen* und startet erst dann; `run` ruft es beim Neustart auf (`:453`). Regulärer Test `a_reconnect_checks_the_computer_again`; Gegenprobe (Rechner antwortet → zweiter Start) und *Trennen* während der erneuten Prüfung (sofort „getrennt“, kein zweiter Start) in den Review-Tests. Der Beenden-Dialog nennt Verbindungen in der Prüfung (`src/ui/mod.rs:1024`, `:1032`). |
| FR1-N2 (Niedrig): `/port:`, `/v:` und `/t:` der weiteren Argumente | behoben | `args::reach` (`src/args.rs:66-81`) nimmt den Port des letzten `/port:` und lässt die Prüfung bei eigenem `/v:` oder ungültigem Port aus. Das passt zu FreeRDP: `/port:` wird nach allen anderen Argumenten ausgewertet (`cmdline.c`, `CommandLineFindArgumentA(largs, "port")` am Ende) und gewinnt auch gegen den Port in Fenestras `/v:host:port`; `/v:` ohne Port lässt `ServerPort` unberührt. `platform::is_session_title` (`src/platform/mod.rs:68-70`) vergleicht einen eigenen Titel genau; die Dialogtitel des SDL-Clients passen weder auf `FreeRDP:` noch auf einen kurzen eigenen Titel (Review-Tests `reach_follows_port_and_own_server`, `an_own_title_must_match_exactly`). |
| FR1-N3 (Niedrig): Doku stellenweise veraltet | behoben | `src/config.rs:15` ohne den falschen Verweis auf die Größe, `src/session.rs:1-12` umbrochen und eindeutig, `docs/architecture.md` beschreibt Titelregel, Minimieren und Toolbar getrennt. Zwei neue überlange Zeilen dort: FR2-N2. |

Geprüft und ohne Befund:

* **`check_and_launch` beim Neustart:** Die Sperre wird nie während eines Fensteraufrufs oder
  `notify` gehalten. Während der erneuten Prüfung bleibt `pid` auf dem beendeten Prozess stehen;
  gelesen wird es dann nirgends (`Control::minimize` nur aus der Toolbar, die nur bei
  `Connected` gezeichnet wird; `window` ist `None`). Ein Fehlschlag endet mit Meldung, stellt das
  von Fenestra minimierte Hauptfenster wieder her (`Event::Ended`) und zählt nicht als normales
  Ende (`exit_after` greift nicht). Ein *Neu verbinden* während der Prüfung verfällt wie beim
  ersten Start.
* **`single_click` an anderer Stelle:** Ein zweiter Klick auf „Trennen“ (Doppelklick) startet
  nicht neu, wenn dort schon wieder „Verbinden“ steht. Ein Doppelklick beim ersten Verbinden mit
  Passwortabfrage landet mit dem zweiten Klick auf dem Hintergrund des Dialogs; Fenestra wertet
  `should_close` nicht aus, der Dialog bleibt offen.
* **`/port:`-Werte:** Leerzeichen am Rand gelten wie bei FreeRDP (`strtoi64` überliest sie),
  `0`, über 65535 und Nicht-Zahlen lassen die Prüfung aus; FreeRDP selbst meldet dann den
  Fehler. Schreibweisen, die nur FreeRDP versteht (`0x0D3F`, führende Null als Oktalzahl), sind
  bedeutungslos.
* **Titel:** Länge bis 255 Zeichen (`InternalGetWindowText` mit 256er-Puffer) wie vorher; der
  Wert von `/t:` geht unverändert an FreeRDP und in den Vergleich, das letzte `/t:` gilt bei
  beiden.

## Neue Befunde

### FR2-N1 – Niedrig – Dreifachklick und langsamer Doppelklick auf „Verbinden“ trennen weiterhin

`src/ui/kit.rs:55-57`, `src/ui/mod.rs:755-758`

`single_click` verwirft nur den Klick, den egui als Doppelklick zählt: Zählung 2 und höchstens
0.3 s nach dem vorigen (`InputOptions::max_double_click_delay`; eframe übernimmt die
Doppelklickzeit von Windows nicht, deren Standard 500 ms ist). Daraus folgen zwei Reste von
FR1-M1:

* Dreifachklick: Der dritte Klick hat die Zählung 3, gilt also nicht als Doppelklick und trifft
  „Trennen“ als einfacher Klick. Wer bei „Verbinden geht nicht“ mehrfach schnell klickt, verbindet
  und trennt (weitere Klicks verbinden wieder). Belegt durch
  `a_triple_click_on_connect_still_disconnects` (1 Verbinden, 1 Trennen) und direkt gegen
  `kit::single_click`.
* Langsamer Doppelklick (0.3 bis 0.5 s): egui sieht zwei einfache Klicks, die Verbindung
  startet und endet sofort. Belegt durch `a_slow_double_click_on_connect_still_disconnects`.
  Derselbe Grenzwert lässt einen langsamen Doppelklick auf die Karte ins Leere gehen.

Beides ist seltener als der gemeldete Fall und mit dem nächsten Klick behoben, deshalb niedrig.

Vorschlag: zusätzlich `!response.triple_clicked()` prüfen (dann zählt in einer schnellen Folge nur
der erste Klick) und „Trennen“ für die Doppelklickzeit nach dem Start sperren, oder
`max_double_click_delay` beim Start aus `GetDoubleClickTime` setzen; mit Test.

### FR2-N2 – Niedrig – Doku-Kleinigkeiten

* `src/session.rs:220`: `Launch::title` heißt weiter „How the title of the session window
  starts“; mit eigenem `/t:` muss der Titel jetzt genau passen (`platform::is_session_title`).
* `docs/architecture.md:33` und `:50`: In den für FR1-N3 neu gefassten Absätzen stehen wieder
  zwei nicht umbrochene Zeilen (160 und 154 Zeichen); `:56-57` bricht dafür mitten in „FreeRDP
  trennt / sauber“ um.
* `docs/architecture.md:31-33` nennt als Ausnahmen der Prüfung Gateway, Proxy, `/vmconnect` und
  eigenes `/v:`, aber nicht den ungültigen `/port:`, den `args::reach` ebenfalls auslässt
  (`src/args.rs:77`). Der Doc-Kommentar von `reach` begründet den Vorrang von `/port:` mit der
  Reihenfolge („it comes after Fenestra's `/v:`“); tatsächlich wertet FreeRDP `/port:` immer
  zuletzt aus, das Ergebnis ist dasselbe.

## Was für 8.5 fehlt

Keine Punkte offen. FR2-N1 und FR2-N2 sind für das Bestehen nicht nötig, aber schnell erledigt;
wer sie behebt, übernimmt die Review-Tests zum Dreifach- und langsamen Doppelklick (mit
umgedrehter Erwartung) und den Abbruch während der erneuten Prüfung
(`a_disconnect_during_the_check_of_a_reconnect_ends_at_once`) in die regulären Tests.
