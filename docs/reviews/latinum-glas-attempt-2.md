# Review: Aussehen Latinum Glas, Versuch 2

| | |
|---|---|
| Thema | Umstellung der ganzen Oberfläche auf das Designsystem *Latinum Glas* (Schleier über Acryl, Liniensymbole, eigene Titelleiste, Bausteine auf allen Seiten, Dialogen und der Toolbar, App-Symbol F1), dazu die seit 12.12.2026 verbindlichen einheitlichen Größen (`designsystem/groessen.md`, Abschnitt Windows) |
| Versuch | 2 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-12 |
| Geprüfter Commit | `02981f7` („Latinum Glas: Befunde aus Review 1, einheitliche Größen des Designsystems“), ganze Änderung `git diff c1fccbd..HEAD`, Schwerpunkt `git diff HEAD~1` |
| Ergebnis | **8.4 – nicht bestanden** (bestanden ab 8.5) |

Maßstab: der Auftrag aus Versuch 1 (Mockups 1:1, ganze App, App-Symbol F1), die Farben aus
`designsystem/tokens-windows.md` und die Größen aus `designsystem/groessen.md` (ersetzt die Ecken
8/12 der Tokens). Die Vorschaubilder unter `/root/ld/preview/` stammen aus der Zeit vor den neuen
Größen; größere Knöpfe und Titelleiste dort sind kein Befund.

Gelesen: CLAUDE.md, docs/reviews/README.md, der Bericht von Versuch 1, der ganze Diff des zweiten
Commits und die betroffenen Stellen des ersten; ganz `src/ui/chrome.rs`, in `src/ui/kit.rs`
`row`, `action`, `modal`, `marked`, `choice`, `combo`, `menu_item`, `separator`, in
`src/ui/theme.rs` die Größen und `styled`, in `src/ui/icons.rs` `outlines`, `paint_app_symbol`
und die Tests, `src/platform/windows.rs` (`prepare_main_window`, `set_backdrop`,
`build_number`), `src/platform/mod.rs`, `docs/architecture.md` (Design, Titelleiste, Glas),
`CHANGELOG.md`, `README.md`. Designsystem: `groessen.md`, `tokens-windows.md`, die Klassen in
`baukasten/gen/lib.py` (`WIN_CSS`: `.row`, `.btn`, `.mi`, `.menu`, `.tb`, `.wb`, `.sw`, `.chk`).
Abhängigkeit: egui 0.33.3 (`Area`: Anheben nach vorn, `Memory`/Modal-Ebene, Trefferprüfung bei
überlappenden Flächen). Windows steht nicht zur Verfügung: Die Windows-Teile sind gelesen und mit
Clippy für `x86_64-pc-windows-gnu` geprüft, nicht ausgeführt.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 157 Tests bestanden, 0 fehlgeschlagen (sechs neue: `chrome` 2, `icons` 4; zwei davon aus den Review-Tests von Versuch 1 übernommen) |

Sichtprüfung unter Xvfb (eigener Bildschirm `:79`, eigene Kopie der Testkonfiguration, am Ende
nur die eigenen Prozesse per PID beendet): Liste, Menü „…“, Dialog „„Homeserver“ entfernen?“ mit
dem Zeiger über „ד, *Allgemein* oben und unten, offene Auswahlliste „Suchen“. Bei offenem
Dialog ist nur die Seite abgedunkelt, die Titelleiste bleibt hell, „ד färbt sich rot und zeigt
„Schließen“. Die Auswahlliste zeigt beim gewählten Eintrag Fläche und Häkchen. Die Einträge
„Installiert“, „Stand“ und „Zugang“ stehen 36 px auseinander.

Sonden in einer Kopie von `02981f7` unter `/tmp` (das Repository blieb unverändert): zusätzliche
Tests in den privaten Testmodulen von `chrome` und `kit` (Text in
`review-tests/latinum-glas_attempt_2.rs`, Modul `paste_into_src`). Ergebnisse:

* Der obere Rand ändert die Größe vor und nach einem Druck auf die Titelleiste, mit und ohne
  Dialog (`BeginResize(North)`); die Leiste beginnt ein Ziehen (`StartDrag`). Die eigene Ebene
  der Titelleiste schadet den Ziehkanten also nicht (beide Flächen haben `Sense::hover()`, keine
  wird beim Klick nach vorn geholt).
* Die Ecken geben nur im inneren Quadrat die Diagonale: bei 800 × 600 ergibt `(1, 1)` `West`,
  `(10, 3)` `North`, `(798, 2)` `East`, `(797, 598)` `East`, `(2, 598)` `West`; erst `(8, 8)`,
  `(790, 8)`, `(790, 592)` und `(8, 592)` geben `NorthWest`, `NorthEast`, `SouthEast`,
  `SouthWest` (LG2-M1).
* Drei `kit::row` mit einem Feld von 26 px liegen 36 px auseinander (Oberkanten 18, 54, 90),
  nicht mindestens 40 (LG2-N1).

Review-Tests: `review-tests/latinum-glas_attempt_2.rs` (zum Ausführen nach
`tests/latinum_glas_attempt_2.rs` kopieren, `cargo test --test latinum_glas_attempt_2`, Kopie
wieder entfernen; so geprüft, rustfmt und Clippy sauber), 2 Tests, beide bestehen:
`glass_starts_with_build_22621` (die Grenze von `platform::acrylic_supported`) und
`the_zone_registered_last_wins_where_two_overlap` (egui-Regel hinter LG2-M1: von zwei
überlappenden Flächen einer Ebene bekommt die zuletzt angemeldete den Druck). Die Tests aus
Versuch 1 lassen sich nicht mehr bauen, weil `icons::paint_app` in `paint_app_symbol` aufgegangen
ist; ihr Inhalt steckt jetzt in den regulären Tests (`icons`: Flächen der Symbole, App-Symbol in
allen Größen, Symbol ohne Kachel; `chrome`: Leiste bei offenem Dialog, keine Tab-Stopps).

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests, der neue `unsafe`-Block in
`build_number` hat einen `// SAFETY:`-Kommentar (`OSVERSIONINFOW` mit gesetzter Größe), keine
Passwörter berührt, keine internen Adressen, keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.0 | 2.400 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.5 | 1.700 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.0 | 1.200 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.4** |

Rechnung: 0.30 · 8.0 + 0.20 · 8.5 + 0.15 · 9.5 + 0.15 · 8.0 + 0.10 · 8.5 + 0.10 · 8.5
= 2.40 + 1.70 + 1.425 + 1.20 + 0.85 + 0.85 = 8.425, gerundet 8.4.

**Begründung in Kürze.** Die beiden Bedienmängel aus Versuch 1 sind sauber behoben und getestet:
Die Titelleiste liegt in einer eigenen Ebene über Dialogen, ein Dialog dimmt nur die Seite, und
weder Leiste noch Fensterknöpfe noch Ziehkanten sind Tab-Stopps (die Knöpfe melden trotzdem ihren
Namen). Das Glas wird erst ab Build 22621 versucht, der Weg ohne erweiterten Rahmen ist in der
Doku begründet, der Rückfall bleibt deckend, und die Doku sagt offen, dass der Nachweis erst mit
dem Testbuild unter Windows 11 kommt. Das Symbol der Titelleiste ist jetzt das nackte Symbol wie
im Mockup. Die neuen Größen sind weitgehend übernommen (26 hoch, Ecken 6/8/4, Titelleiste 36 mit
Knöpfen 44 × 36 und Symbol 16, Schalter 32 × 18, Seitenrand 16, Schrift 18/14/12). Gegen die
Abnahme steht ein Fehler, der schon seit Versuch 1 im Code steckt und dort übersehen wurde: Die
Ecken der Ziehkanten verlieren gegen die Kanten, sodass sich das Fenster an den äußeren Pixeln
einer Ecke nur in einer Richtung ziehen lässt (LG2-M1). Der Kommentar behauptet das Gegenteil, und
der zugehörige Test prüft nur die Reihenfolge im Feld. Dazu kommen kleine Abweichungen von
`groessen.md` (Einstellungszeilen 36 statt mindestens 40, Knopftext 12 links und 16 rechts), ein
ungetestetes `acrylic_supported` und Reste aus LG1-N2 und LG1-N4. Die Behebung von LG2-M1 ist
klein (Ecken zuletzt anmelden, mit Test); danach reicht es für 8.5. Vorschlag für die Schulnote im
Pull Request: **3 (befriedigend)**, nach Behebung von LG2-M1 eine 2.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| LG1-M1 – Glas abweichend und unbelegt | teilweise behoben (Rest im Container nicht prüfbar) | `src/platform/windows.rs:681-700`: `set_backdrop` versucht das Acryl nur, wenn `acrylic_supported(build_number())`; `build_number` liest `RtlGetVersion` (nicht vom Kompatibilitätsmodus verfälscht), 0 bei Fehler, dann kein Glas. Die Grenze 22621 ist eine reine Funktion (`src/platform/mod.rs:32-40`), aber ohne Test (LG2-N3). `docs/architecture.md:216-226` begründet, warum der Rahmen nicht ganz erweitert wird (keine nativen Knöpfe hinter dem Inhalt), nennt den Weg über das durchsichtige Fenster und sagt „Belegt ist das erst mit dem Testbuild unter Windows 11“. Rückfall deckend `#161616` (`chrome::Look`), Schalter *Durchscheinender Fensterhintergrund* mit Standard an. Das Restrisiko ist damit sauber benannt und im schlimmsten Fall mit einem Schalter abzustellen; offen bleibt der Nachweis unter Windows 11 22H2+ (siehe LG2-N3). |
| LG1-M2 – Dialog sperrt die Titelleiste | behoben | `src/ui/chrome.rs:83-95`: Leiste als `Area` mit `Order::Tooltip` über der Modal-Ebene; `src/ui/kit.rs:170-179`: Abdunklung als eigene Fläche ab `TITLE_HEIGHT`, der Modal-Hintergrund durchsichtig. Test `the_title_bar_works_while_a_dialog_is_open` (`chrome.rs:261`, „ד schließt mit und ohne Dialog). Unter Xvfb bestätigt. Die Ziehkanten liegen ebenfalls darüber und gehen auch mit Dialog (Sonde). |
| LG1-M3 – unsichtbare Tab-Stopps | behoben | `chrome.rs:62` `Sense::CLICK`, `:101` `Sense::CLICK \| Sense::DRAG`, `:190` `Sense::DRAG`, beide Flächen mit `Sense::hover()`; `:63` `widget_info` mit Namen. Test `the_frame_of_the_window_takes_no_tab_focus` (`chrome.rs:282`). Die Doku nennt Alt+Leertaste als Weg zum Fenstermenü. |
| LG1-N1 – Symbol mit Kachel in der Titelleiste | behoben | `src/ui/icons.rs:430` `paint_app_symbol`: Ausschnitt 26–82, Linien in `palette().text`, 16 px (`theme::TITLE_SYMBOL`). Test `the_symbol_alone_has_no_tile_and_stays_in_its_box` (`icons.rs:549`). Der Review-Test aus Versuch 1 baut nicht mehr (Funktion umbenannt), ist aber inhaltlich ersetzt. |
| LG1-N2 – kleine Abweichungen von den Mockups | teilweise behoben | Behoben: „Update …“ und „Neu starten“ mit `Refresh` (`updates.rs:154`, `:389`), Auswahllisten mit `kit::choice` samt Häkchen (`editor.rs:337`, `updates.rs:204`), Fokusrahmen der Textfelder 2 px (`theme.rs:205`). Offen: „Release-Seite“ auf *Allgemein* ohne Fläche (`updates.rs:274`), Papierkorb ohne Fläche statt „Entfernen“ beim Laufwerk (`editor.rs:479`), Leiste „Speichern …“ ohne eigene Tönung (`editor.rs:238-240`), durchgestrichener Pin in der Toolbar (`toolbar.rs:202`). |
| LG1-N3 – Andock-Menü „hingenommen“ | teilweise behoben | `docs/architecture.md:211-213` nennt es jetzt „offen“ mit Grund (`WM_NCHITTEST`/`HTMAXBUTTON` hieße, winits Fensterprozedur umzuleiten) und den Ausweichwegen. Die Entscheidung des Auftraggebers bzw. die Meldung an den Designsystem-Thread ist im Repository nicht belegt. |
| LG1-N4 – Tests der Titelleiste und Bausteine | teilweise behoben | Neu: Leiste bei offenem Dialog, Tab-Folge, `Icon::ALL`, Flächen der Symbole, App-Symbol, Symbol ohne Kachel. Weiter ohne Test: Doppelklick → `Maximized`, Ziehen → `StartDrag`, Minimieren/Maximieren, keine Ziehkanten bei maximiert, die Richtung der Ziehzonen (LG2-M1), die Bausteine `switch`, `checkbox`, `radio_value`, `choice` und die Abdunklung von `modal`, `acrylic_supported`. |
| LG1-N5 – Doku und Kleinigkeiten | behoben | `CLAUDE.md:39-41` „Design nach dem gemeinsamen Designsystem *Latinum Glas*“; Glas-Hinweis in `docs/architecture.md:221-222`; Kontrastkommentar samt Test über hellem Desktop (`theme.rs:413-436`); `outlines` zeichnet bei fehlender Variante nichts, Test `all_lists_every_icon` (`icons.rs:499`). Neu veraltet: `docs/architecture.md:205` (LG2-N4). |

Unberührt offen aus anderen Reviews: VT1-N3 (Symbol als Ressource in der `.exe`).

## Geprüft und ohne Befund

* **Titelleiste in eigener Ebene:** `Order::Tooltip` liegt über `Order::Foreground` des Modals;
  egui lässt Eingaben an Ebenen über der Modal-Ebene durch. Die Leiste wird nicht nach vorn
  geholt (`Sense::hover()` an der `Area`), Tooltips der Seite erscheinen weiter darüber. Ein
  Klick auf die Leiste trifft nicht den Hintergrund des Modals, schließt also keinen Dialog.
* **Abdunklung:** 45 % Schwarz in einer eigenen Ebene `Order::Middle` von `TITLE_HEIGHT` bis
  unten; die Seite (Hintergrund) liegt darunter, Dialog und Leiste darüber. Zwei gleichzeitige
  Dialoge dunkeln doppelt ab, wie vorher mit egui.
* **Build-Prüfung:** `OSVERSIONINFOW` mit `dwOSVersionInfoSize`, `NTSTATUS::is_ok`,
  `set_backdrop` meldet `false`, wenn das Glas nicht gewollt oder nicht möglich ist; `apply_look`
  wählt dann `Look::Solid`. Der Hilfetext sagt bei gewünschtem, aber verweigertem Glas, dass das
  Fenster deckend bleibt.
* **Größen gegen `groessen.md`:** Knopf, Feld, Aufklappliste und Symbolknopf 26 hoch
  (`theme::INPUT_HEIGHT`, Toolbar-Knöpfe `Vec2::splat(INPUT_HEIGHT)`), Feld-Innenabstand 8,
  Ecken 6 (Steuerelement), 8 (Karte, Menü, Dialog, Toolbar), 4 (Menüeintrag, Kontrollkästchen),
  Titelleiste 36, Fensterknöpfe 44 × 36, App-Symbol 16, Menüeintrag 28 mit Menü-Innenabstand 4,
  Schalter 32 × 18, Kontrollkästchen 16, Seitenrand 16, Abstand zwischen Karten 12, Symbole 16
  mit Strich 1.75, Seitentitel 18/600, Karten- und Dialogtitel 14/600, Abschnittsköpfe 12/600 in
  `weak`. Abweichungen siehe LG2-N1 und LG2-N2.
* **Toolbar:** 424 × 36 (sieben Knöpfe je 4 px schmaler), untere Ecken 8.

## Unsicherheiten

* **Glas unter Windows:** weiter nicht ausführbar. Ob DWM das Acryl ohne erweiterten Rahmen
  hinter den ganzen Inhalt legt, zeigt erst der Testbuild. Der Vergleich mit `window-vibrancy`
  in der Doku ist plausibel, aber hier nicht nachgeprüft.
* **Ziehkanten über den Fensterknöpfen:** Die rechten 5 px von „ד und die oberen 5 px aller
  drei Knöpfe ändern die Größe statt zu klicken (Ebene `Tooltip` über der Leiste). Das ähnelt
  Windows' eigener Leiste und ist kein Befund.

## Neue Befunde

### LG2-M1 – Mittel – Ecken der Ziehkanten verlieren gegen die Kanten

`src/ui/chrome.rs:188-190` (Kommentar „Corners first: they win over the edges they touch.“),
`:158-169` (`resize_zones`), Test `:304` (`the_zones_lie_on_the_edges_and_corners_come_first`)

egui gibt einen Druck auf überlappende Flächen derselben Ebene der zuletzt angemeldeten Fläche
(Review-Test `the_zone_registered_last_wins_where_two_overlap`). `resize_edges` meldet die vier
Ecken (12 × 12) zuerst an und die Kanten (5 px) danach. Dort, wo sich beide überlagern, gewinnt
also die Kante: In der Sonde ergibt die äußerste Ecke `(1, 1)` `West`, `(798, 2)` `East`,
`(797, 598)` `East`, `(2, 598)` `West`, `(10, 3)` `North`. Die Diagonale gibt es nur im inneren
Quadrat von 7 × 7 px, das eine Hand an der sichtbaren Ecke kaum trifft. Auch der Zeiger zeigt in
der Ecke den Pfeil der Kante. Wer das Fenster an einer Ecke zieht, ändert so meist nur Breite oder
Höhe. Der Fehler steckt seit dem ersten Commit im Code (in Versuch 1 übersehen); der Test prüft nur
die Reihenfolge im Feld, nicht die Wirkung.

Vorschlag: die Ecken zuletzt anmelden (oder Kanten um die Ecken kürzen) und den Kommentar
richtigstellen; ein Test mit dem vorhandenen Gerüst (`chrome::tests::window`), dass ein Druck auf
die äußersten Pixel jeder Ecke `BeginResize` in der Diagonale sendet.

### LG2-N1 – Niedrig – Einstellungszeilen 36 statt mindestens 40 hoch

`src/ui/kit.rs:95-98` und `:124` (`row`), `docs/architecture.md:195`

`groessen.md` verlangt für eine Einstellungszeile mindestens 40 (im Baukasten `.row`
`min-height:40px; padding:6px 14px`). `row` rechnet `room = (40 − 26) / 2 = 7` und zieht davon
`item_spacing.y` ab, oben wie unten. egui fügt den Abstand aber nur *nach* einem Element ein,
nicht davor; so ergibt sich 3 + 26 + 4 + 3 = 36 (Sonde: Oberkanten 18, 54, 90; unter Xvfb auf
*Allgemein* ebenso). Die Doku sagt „Einstellungszeilen ab 40“. Ähnlich stehen die Einträge der
Menüs und Auswahllisten 32 statt 28 auseinander, weil zwischen den 28 px hohen Einträgen noch
`item_spacing.y` liegt (Mockup `.mi` ohne Lücke).

Vorschlag: oben `room` (7), unten `room − item_spacing.y` (3); in Menüs `item_spacing.y = 0`;
ein Test der Zeilenhöhe.

### LG2-N2 – Niedrig – Knopftext links 12, rechts 16

`src/ui/kit.rs:253` (Breite) und `:287-288` (Lage des Inhalts)

Die Breite eines Knopfs rechnet weiter mit 14 + Inhalt + 14, der Inhalt beginnt aber jetzt bei
`theme::BUTTON_PADDING` (12). Jeder Knopf mit Text ist 4 px breiter als im Designsystem
(`.btn` `padding:0 12px`), und der Text sitzt 2 px links von der Mitte (12 links, 16 rechts),
etwa bei „Jetzt prüfen“ sichtbar.

Vorschlag: die Breite mit `BUTTON_PADDING` auf beiden Seiten rechnen.

### LG2-N3 – Niedrig – Restrisiko Glas: Grenze ohne Test, Versprechen ohne Vorbehalt

`src/platform/mod.rs:32-40`, `src/ui/mod.rs:954`, `CHANGELOG.md:11-13`, `README.md:105`

Die Grenze 22621 ist eine reine Funktion, wie in Versuch 1 vorgeschlagen, hat aber keinen Test
(der Review-Test `glass_starts_with_build_22621` zeigt, dass er billig ist). Solange der Lauf unter
Windows 11 aussteht, versprechen Hilfetext („Der Desktop scheint verschwommen durch“), CHANGELOG
und README die Unschärfe ohne Vorbehalt; scheint im Testbuild der Desktop scharf durch, ist der
Standard *an* falsch. Die Doku benennt das Risiko; es fehlt nur, dass der Punkt beim Testbuild
ausdrücklich abgefragt wird (etwa im Pull Request als Prüfpunkt für den Auftraggeber) und was
dann gilt (Standard aus oder Rahmen erweitern).

Vorschlag: Test der Grenze in die regulären Tests übernehmen; den Prüfpunkt im Pull Request
nennen und das Ergebnis in `docs/architecture.md` nachtragen.

### LG2-N4 – Niedrig – Doku und Kleinigkeiten

* `docs/architecture.md:205`: „`icons::paint_app` zeichnet es in die Titelleiste“; die Funktion
  heißt jetzt `paint_app_symbol` und zeichnet das Symbol ohne Kachel.
* `src/ui/theme.rs:161`: `MARK_SIZE` wird nirgends benutzt; `kit::marked` (`kit.rs:390-394`)
  schreibt die 16 weiter als Zahl.
* `review-tests/latinum-glas_attempt_1.rs` baut nicht mehr (`icons::paint_app`); in
  `docs/reviews/README.md` vermerken, dass er durch die regulären Tests ersetzt ist.

## Was für 8.5 fehlt

* LG2-M1 beheben: Ecken gewinnen über die Kanten, mit Test der Richtung an den äußersten Pixeln.
* Dazu empfohlen, weil billig: LG2-N1 und LG2-N2 (Größen nach `groessen.md`), der Test aus LG2-N3
  und die Doku-Zeile aus LG2-N4. Die Reste aus LG1-N2 und LG1-N4 nach Belieben; LG1-M1 bleibt bis
  zum Testbuild unter Windows 11 offen und ist in der Doku richtig als ungeprüft benannt.

Vorschlag für die Schulnote im Pull Request: **3 (befriedigend)**: Dialoge und Tastatur sind jetzt
in Ordnung und die Größen weitgehend übernommen, aber die Ecken der Ziehkanten ziehen nur in einer
Richtung.
