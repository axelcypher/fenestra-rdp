# Review: Aussehen Latinum Glas (Nachtrag), Versuch 4

| | |
|---|---|
| Thema | Nachtrag zu *Aussehen Latinum Glas* (bestanden mit 8.8 in Versuch 3 auf `305895e`): Ziehkanten nur, solange der Zeiger auf dem Rand liegt, Dialoge dimmen einmal je Frame, gesperrte Knöpfe leuchten nicht, Hilfetext zum Glas nach gespeicherter Einstellung, kürzere Hinweise der Toolbar |
| Versuch | 4 (Nachtrags-Review) |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-12 |
| Geprüfter Commit | `0cac411` („Latinum Glas: Befunde aus dem Code-Review“), geprüft `git diff 305895e..HEAD -- src` (mit `f01098f`) |
| Ergebnis | **8.8 – bestanden** (bestanden ab 8.5) |

Gelesen: CLAUDE.md, docs/reviews/README.md, der Bericht von Versuch 3, der Diff beider Commits
in `src`, in `src/ui/chrome.rs` Ziehkanten und Tests, in `src/ui/kit.rs` `modal` und `action`,
in `src/ui/mod.rs` `general`/`general_sections` (Speichern und Hilfetext), in
`src/ui/toolbar.rs` das Statusfeld, `docs/architecture.md` (Titelleiste, Glas). Abhängigkeit:
egui 0.33.3 (`context.rs`: `begin_pass` macht die Trefferprüfung mit `prev_pass.widgets`;
`hit_test.rs`: Suchradius 5 px). Windows steht nicht zur Verfügung: die Windows-Teile sind mit
Clippy für `x86_64-pc-windows-gnu` geprüft, nicht ausgeführt.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 161 Tests bestanden, 0 fehlgeschlagen (neu: `chrome::a_press_next_to_the_edge_is_not_lost`) |

Sonden in Kopien von `0cac411` und `305895e` unter `/tmp` (das Repository blieb bis auf diesen
Bericht, die README-Zeile und `review-tests/` unverändert), Gerüst wie die Tests in `chrome`
(800 × 600, Titelleiste, Seite, Ziehkanten, wahlweise Dialog). Jede Sonde: Zeiger hin, ein
leerer Frame, Druck; einmal mit Loslassen am selben Ort (Klick), einmal mit Bewegung um
(−20, +20) und Loslassen (Ziehen).

* **Kein toter Streifen mehr (LG3-N1):** Bei y = 18 schließt ein Klick von x = 788 bis 795.0,
  ab 795.5 `BeginResize(East)`; bei x = 400 zieht y = 0–4.5 die Größe (`North`), ab y = 5 zieht
  die Leiste (`StartDrag`). Mit Dialog gleich. Die Lücke von 793.5–795 und y = 5 ist weg, die
  wirksame Ziehkante wieder 5 px.
* **Ecken und Kanten:** `(0, 0)`, `(1, 1)`, `(4, 11)`, `(11, 4)` → `NorthWest`, `(799, 1)` →
  `NorthEast`, `(2, 598)` → `SouthWest`, `(799.9, 599.9)` → `SouthEast`, `(12.5, 2)` → `North`,
  `(400, 597)` → `South`; `(8, 8)` zieht die Leiste, `(400, 594)` tut nichts. Mit Dialog gleich.
* **Zeiger:** Im Frame, in dem der Zeiger den Rand erreicht, ist der Streifen noch nicht in der
  Trefferprüfung, der Zeiger bleibt `Default`; egui fordert nach einer Bewegung sofort einen
  weiteren Frame an (`repaint_delay` 0), ab dort `ResizeHorizontal` bzw. `ResizeNwSe`, auch mit
  Dialog. Nach `PointerGone` `Default`. Ein Frame Verzug ist unter Windows nicht zu sehen.
* **Druck nach Ankunft:** Liegt zwischen Ankunft am Rand und Druck mindestens ein Frame, kommt
  genau ein `BeginResize` in der richtigen Richtung (auch mit Dialog). Bei der Maus ist das der
  Normalfall, weil jede Bewegung einen Frame auslöst.
* **Bewegung und Druck im selben Frame:** siehe LG4-N1. `(400, 300)` → `(798, 300)` mit Druck
  im selben Frame: nichts (auf `305895e`: `BeginResize(East)`); ebenso ein Touch-Tipp auf
  `(798, 300)` oder `(400, 2)` (egui-winit liefert `Touch`, `PointerMoved` und den Druck
  zusammen): nichts, auf `305895e` `East` bzw. `North`. Vom Rand `(797, 18)` auf „ד `(794, 18)`
  mit Druck im selben Frame: kein `Close` (wie schon auf `305895e`, keine Verschlechterung).
* **Dimmen:** zwei Dialoge zugleich ergeben ein Rechteck mit `DIM` (auf `305895e` zwei, also
  doppelt dunkel), ohne Dialog keins, mit verworfenem Durchgang (`request_discard`) eins.
* **Hinweise der Toolbar** bei 12 px (egui-Standardschrift): „Lösen (automatisch ausblenden)“
  171.7, „Eingabe fangen oder freigeben“ 165.8, längster übriger „Einstellungen dieser
  Verbindung“ 172.9; alle unter den 180 des Statusfelds. LG3-N2 ist behoben.

Review-Tests: `review-tests/latinum-glas_attempt_4.rs` (Modul zum Einfügen in `mod tests` von
`src/ui/chrome.rs`, so geprüft, Clippy sauber). `a_press_that_arrives_with_the_move_still_resizes`
schlägt auf `0cac411` fehl und besteht auf `305895e` (LG4-N1);
`the_resize_cursor_follows_in_the_next_frame` besteht; `two_dialogs_dim_once` besteht auf
`0cac411` und schlägt auf `305895e` fehl (belegt die Änderung am Dimmen).

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests, kein neuer `unsafe`-Block, keine
Passwörter berührt, keine internen Adressen, keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.6 | 2.580 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.8 | 1.760 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.4 | 1.260 |
| Codequalität & Architektur | 10 % | 8.7 | 0.870 |
| Dokumentation | 10 % | 8.6 | 0.860 |
| **Gesamt** | 100 % | | **8.8** |

Rechnung: 0.30 · 8.6 + 0.20 · 8.8 + 0.15 · 9.5 + 0.15 · 8.4 + 0.10 · 8.7 + 0.10 · 8.6
= 2.58 + 1.76 + 1.425 + 1.26 + 0.87 + 0.86 = 8.755, gerundet 8.8.

**Begründung in Kürze.** Der Nachtrag erfüllt, was er verspricht: Neben dem Rand behalten
Schließen-Knopf und Titelleiste ihre Klicks, am Rand zieht jeder Druck in der richtigen
Richtung, auch in den Ecken und mit Dialog; der Zeiger stimmt ab dem Frame nach der Ankunft.
Zwei Dialoge dimmen nicht mehr doppelt, gesperrte Knöpfe leuchten nicht, die Hinweise der
Toolbar passen ins Feld. Der Preis der Lösung ist, dass ein Streifen erst einen Frame nach der
Ankunft des Zeigers in egui's Trefferprüfung steht: Kommen Bewegung und Druck im selben Frame
(Touch-Tipp, schneller Klick bei einem langsamen Frame), geht der Druck am Rand verloren, wo er
vorher zog (LG4-N1, niedrig). Die Änderungen an `modal` und `action` haben keinen Test, der
Kommentar zum Hilfetext beschreibt eine Wirkung, die der Code nicht hat (LG4-N2). Gegenüber
Versuch 3 gleich gut; die Note bleibt 8.8.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| LG3-N1 – toter Streifen am inneren Rand der Ziehkanten | behoben | `src/ui/chrome.rs:211-218`: der Streifen wird nur angemeldet, wenn `latest_pos` auf ihm liegt und `resize_direction` eine Richtung gibt. Test `a_press_next_to_the_edge_is_not_lost` (`:381`) verlangt jetzt `Close` bzw. `StartDrag` (strenger als der Review-Test, der nur „irgendetwas“ verlangte). Sonden: keine Lücke mehr, mit und ohne Dialog. Nebenwirkung siehe LG4-N1. |
| LG3-N2 – Hinweise der Toolbar gekürzt | behoben | `src/ui/toolbar.rs:202`, `:219`; gemessen 171.7 und 165.8 bei 180 verfügbar. |
| LG3-N3 – Karten oben und unten 6 höher | unverändert offen (niedrig) | `src/ui/kit.rs` `card_frame` unverändert. |
| LG3-N4 – Test und Aufbau der Menühöhe | unverändert offen (niedrig) | Null weiter an zwei Stellen, Prüfpunkt Glas weiter nicht in `docs/architecture.md`. |
| LG1-M1/LG2-N3 – Glas unter Windows 11 22H2+ | Restrisiko unverändert | erst mit dem Testbuild belegbar; im Pull Request als Prüfpunkt nennen. |
| LG1-N3 – Andock-Menü | unverändert teilweise | Entscheidung des Auftraggebers fehlt weiter. |
| LG1-N4 – Tests der Titelleiste und Bausteine | teilweise | neu getestet: Druck neben dem Rand (Close, StartDrag). Weiter ohne Test u. a. Abdunklung von `modal` (jetzt mit neuer Logik) und der Zustand gesperrter Knöpfe, siehe LG4-N2. |

Unberührt offen aus anderen Reviews: VT1-N3 (Symbol als Ressource in der `.exe`).

## Geprüft und ohne Befund

* **Ein Druck, ein Befehl:** In einer Ecke liegen zwei Streifen unter dem Zeiger; egui gibt den
  Druck nur einem, die Richtung kommt vorab aus der Position (`chrome.rs:212`). Genau ein
  `BeginResize`.
* **Grenzen stimmen überein:** `resize_strips` ist genau `EDGE` breit und `resize_direction`
  verlangt `< EDGE`; an der Grenze (x = 795.0) gibt `resize_direction` `None` und der Streifen
  entsteht nicht. Kein Punkt, an dem ein Streifen ohne Richtung angemeldet wird.
* **Dimmen einmal je Durchgang:** `cumulative_pass_nr` zählt jeden Durchgang, auch verworfene;
  im neuen Durchgang wird wieder gedimmt (Sonde mit `request_discard`: ein Rechteck). Der Merker
  liegt in den gemeinsamen `temp`-Daten; Dialoge gibt es nur im Hauptfenster, eine Kollision
  mit dem Zähler eines anderen Viewports ist deshalb ausgeschlossen.
* **Gesperrte Knöpfe:** `kit::action` nimmt Fläche wie im Ruhezustand, wenn `ui.is_enabled()`
  falsch ist; egui meldet `hovered()` auch für gesperrte Widgets, die Abfrage ist also nötig.
  Betroffen sind alle Aufrufer mit `add_enabled_ui` (Editor, Import, Updates).
* **Hilfetext zum Glas:** `glass` wird in jedem Frame aus `self.config.transparent_background`
  belegt (`src/ui/mod.rs:875`) und der Hilfetext vor dem Schalter berechnet; ein Umschalten
  speichert und wendet das Aussehen im selben Frame an (`:883-900`). Der Text ist also vor wie
  nach der Änderung derselbe, die Änderung ist ohne Wirkung (zum Kommentar siehe LG4-N2).

## Unsicherheiten

* **Windows:** Ob der eine Frame Verzug beim Zeiger und LG4-N1 unter Windows spürbar sind, zeigt
  erst der Testbuild. Wie oft Bewegung und Druck in einem Frame zusammenfallen, hängt von der
  Bildrate ab; mit der Maus bei 60 Hz selten.
* **Breite der Hinweise:** gemessen mit egui-Standardschrift; „Einstellungen dieser Verbindung“
  hat mit 172.9 nur etwa 7 px Luft, mit Segoe UI Variable nicht nachgemessen.

## Neue Befunde

### LG4-N1 – Niedrig – Druck am Rand geht verloren, wenn Bewegung und Druck im selben Frame kommen

`src/ui/chrome.rs:211-218` (Streifen nur bei `latest_pos` auf dem Rand)

egui prüft einen Druck gegen die Widget-Rechtecke des vorigen Durchgangs. Ein Streifen steht
dort nur, wenn der Zeiger schon im vorigen Frame auf dem Rand lag. Kommen die Bewegung auf den
Rand und der Druck im selben Frame, findet die Trefferprüfung keinen Streifen, und im Frame
selbst hat der neu angemeldete Streifen keinen Druck: nichts geschieht. Das betrifft einen
Touch-Tipp auf den Rand immer (egui-winit liefert `Touch`, `PointerMoved` und den Druck in einem
Frame) und einen schnellen Klick, wenn ein Frame länger dauert. Auf `305895e` zogen dieselben
Drucke die Größe (`(798, 300)` → `East`, `(400, 2)` → `North`). Mit der Maus ist der Fall selten,
ein zweiter Druck trifft, darum niedrig. Review-Test
`a_press_that_arrives_with_the_move_still_resizes`.

Vorschlag: im Frame eines Drucks die Richtung direkt aus `press_origin()` bestimmen, wenn kein
Streifen den Druck bekommen hat (nur Erstdruck, `primary_pressed()`), oder den Streifen schon
anmelden, wenn der Zeiger innerhalb `EDGE` des Rands liegt, und zusätzlich in dem Frame, in dem
ein Druck auf dem Rand ankommt. Den Review-Test übernehmen; den Test um den Fall „Bewegung und
Druck zusammen“ ergänzen.

### LG4-N2 – Niedrig – Neue Logik ohne Test, Kommentar zum Hilfetext irreführend

`src/ui/kit.rs:171-181` (`modal`), `:269-272` (`action`), `src/ui/mod.rs:951`,
`docs/architecture.md:206-215`

* Das einmalige Dimmen hängt an einem Merker in den `temp`-Daten und an `cumulative_pass_nr`;
  ein Test fehlt (Review-Test `two_dialogs_dim_once` belegt es). Ebenso ohne Test: gesperrter
  Knopf unter dem Zeiger behält die Ruhefläche.
* Der Kommentar „right after switching on, the look follows only after saving“ legt nahe, dass
  zwischen Umschalten und Speichern ein Zustand liegt, in dem der Hilfetext von der Wahl
  abweicht. Das Speichern geschieht aber im selben Frame, und `glass` ist beim Berechnen des
  Texts noch der gespeicherte Wert; die Änderung von `*glass` auf
  `self.config.transparent_background` ist wirkungslos.
* `docs/architecture.md` sagt nicht, dass die Ziehkanten nur entstehen, solange der Zeiger auf
  dem Rand liegt (und warum: Suchradius von egui).

Vorschlag: `two_dialogs_dim_once` übernehmen, einen Test für `action` im gesperrten Zustand
(Fläche `raised` unter dem Zeiger), den Kommentar auf „der gespeicherte Wert; ein Umschalten
speichert im selben Frame“ kürzen, einen Satz zu den Ziehkanten in die Doku.

## Was für 8.5 fehlt

Keine Punkte offen: Die Note liegt bei 8.8. Empfohlen: LG4-N1 (Druck im selben Frame wie die
Bewegung, Review-Test übernehmen) und LG4-N2 (Tests für Dimmen und gesperrte Knöpfe, Kommentar,
ein Satz Doku); LG3-N3, LG3-N4 und die Reste von LG1-N3/LG1-N4 nach Belieben. Für LG1-M1/LG2-N3
im Pull Request weiter den Prüfpunkt „Desktop verschwommen hinter dem Fenster (Windows 11
22H2+)?“ nennen.

Vorschlag für die Schulnote im Pull Request: **2 (gut)**: Der tote Rand ist weg, Klicks neben
dem Rand und das Ziehen am Rand verhalten sich richtig, Dimmen und gesperrte Knöpfe stimmen;
es bleibt ein seltener verlorener Druck, wenn Bewegung und Druck zusammen ankommen, und zwei
kleine Änderungen ohne Test.
