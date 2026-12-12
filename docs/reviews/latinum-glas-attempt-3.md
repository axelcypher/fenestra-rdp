# Review: Aussehen Latinum Glas, Versuch 3

| | |
|---|---|
| Thema | Umstellung der ganzen Oberfläche auf das Designsystem *Latinum Glas* (Schleier über Acryl, Liniensymbole, eigene Titelleiste, Bausteine auf allen Seiten, Dialogen und der Toolbar, App-Symbol F1) mit den einheitlichen Größen aus `designsystem/groessen.md` (Windows) |
| Versuch | 3 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-12 |
| Geprüfter Commit | `305895e` („Latinum Glas: Befunde aus Review 2“), ganze Änderung `git diff c1fccbd..HEAD`, Schwerpunkt `git diff HEAD~1` |
| Ergebnis | **8.8 – bestanden** (bestanden ab 8.5) |

Maßstab wie in Versuch 2: Auftrag aus Versuch 1 (Mockups, ganze App, App-Symbol F1), Farben aus
`designsystem/tokens-windows.md`, Größen aus `designsystem/groessen.md`, Klassen des Baukastens
(`baukasten/gen/lib.py`). Die Mockups (`fenestra/gen/fenestra.py`, `/root/ld/preview/*.png`)
sind älter als die Größen; wo sie davon abweichen (Karten 8/16, Formularzeilen 36), gilt
`groessen.md`.

Gelesen: CLAUDE.md, docs/reviews/README.md, die Berichte von Versuch 1 und 2, der ganze Diff des
letzten Commits; in `src/ui/chrome.rs` Titelleiste, Ziehkanten und Tests, in `src/ui/kit.rs`
`row`, `card`, `action`, `marked`, `combo`, `menu_item`, `choice`, `menu_separator` und die
Tests, `src/ui/toolbar.rs` (`bar`, `tool_button`), `src/platform/mod.rs`
(`acrylic_supported` samt Test), `docs/architecture.md` (Design, Titelleiste, Glas),
`CHANGELOG.md`. Designsystem: `groessen.md`, `.row`, `.btn`, `.mi`, `.msep`, `.menu`, `.card`
im Baukasten; im Fenestra-Mockup Laufwerkszeile, „Release-Seite“, Toolbar (angeheftet),
Fußleiste des Editors. Abhängigkeit: egui 0.33.3 (`hit_test.rs`: Suchradius
`interact_radius` 5 px, Gleichstand an die oberste Ebene). Windows steht nicht zur Verfügung:
Die Windows-Teile sind mit Clippy für `x86_64-pc-windows-gnu` geprüft, nicht ausgeführt.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 160 Tests bestanden, 0 fehlgeschlagen (neu: `chrome` 1, `kit` 1, `platform` 1; ein `chrome`-Test umgeschrieben) |

Sichtprüfung unter Xvfb (eigener Bildschirm `:80`, eigene Kopie der Testkonfiguration
`/tmp/ui/cfg3`, am Ende nur die eigenen Prozesse per PID beendet): Liste, Menü „…“, *Allgemein*
(unten: Updates), Editor mit neuem Laufwerk. Die Einträge des Menüs „…“ stehen 28 auseinander
(„Bearbeiten“, „Duplizieren“), die Trennlinie hat 4 über und unter sich. Auf *Allgemein* stehen
„Installiert“, „Stand“, „Zugang“ und die Knopfzeile 40 auseinander. „Jetzt prüfen“ und
„Release-Seite“ sind beide normale Knöpfe mit Fläche und Rand, der Text sitzt mittig. Die neue
Laufwerkszeile zeigt „Name“, „D:\Daten“ und „Entfernen“ in Rot mit Fläche wie im Mockup.

Sonden in Kopien von `305895e` und `02981f7` unter `/tmp` (das Repository blieb unverändert),
gleiches Gerüst wie die Tests in `chrome` (800 × 600, Titelleiste, Seite, Ziehkanten):

* Die äußersten Pixel aller Ecken ergeben die Diagonale, mit und ohne Dialog: `(1, 1)`,
  `(4, 11)`, `(11, 4)` → `NorthWest`, `(799, 1)` → `NorthEast`; `(12.5, 2)` → `North`;
  `(8, 8)` → nichts. Der Zeiger folgt (`ResizeNwSe`, `ResizeHorizontal`, `ResizeVertical`).
  LG2-M1 ist damit behoben.
* Am inneren Rand der Streifen geht ein Druck verloren (LG3-N1): auf „ד bei y = 18 schließt
  ein Klick bis x = 793.0, von 793.5 bis 795.0 geschieht nichts, ab 795.5 `BeginResize(East)`;
  auf der Leiste bei x = 400 zieht y = 3–4 die Größe, y = 5 tut nichts, ab y = 6 `StartDrag`.
  In `02981f7` zogen dieselben Punkte die Größe (793.5–795 → `East`, y = 5 → `North`).

Review-Tests: `review-tests/latinum-glas_attempt_3.rs`. Weil `chrome` privat ist, steht der Test
`a_press_next_to_the_edge_is_not_lost` in einem Modul zum Einfügen in `mod tests` von
`src/ui/chrome.rs` (so geprüft: schlägt auf `305895e` fehl, `(794, 18)` und `(400, 5)` tun
nichts; die Datei selbst baut nach `tests/` kopiert, rustfmt und Clippy sauber). Der Test
`glass_starts_with_build_22621` aus Versuch 2 steckt jetzt als `acrylic_from_windows_11_22h2`
in den regulären Tests; der zweite Test aus Versuch 2 (egui-Regel) besteht weiter und braucht
keine Übernahme mehr, weil die Richtung nicht mehr von der Reihenfolge abhängt.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests, kein neuer `unsafe`-Block, keine
Passwörter berührt, keine internen Adressen, keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.7 | 2.610 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.8 | 1.760 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 8.7 | 0.870 |
| Dokumentation | 10 % | 8.7 | 0.870 |
| **Gesamt** | 100 % | | **8.8** |

Rechnung: 0.30 · 8.7 + 0.20 · 8.8 + 0.15 · 9.5 + 0.15 · 8.5 + 0.10 · 8.7 + 0.10 · 8.7
= 2.61 + 1.76 + 1.425 + 1.275 + 0.87 + 0.87 = 8.81, gerundet 8.8.

**Begründung in Kürze.** Der Mangel aus Versuch 2 ist behoben: Die Richtung einer Ziehkante
folgt aus der Zeigerposition (`chrome::resize_direction`), nicht mehr aus der Reihenfolge
überlappender Flächen; die Ecken greifen bis zum äußersten Pixel, mit Test für alle acht
Richtungen. Die Größen stimmen jetzt mit `groessen.md` überein (Einstellungszeilen 40,
Menüeinträge 28 ohne Lücke, Knopftext 12 auf beiden Seiten), getestet und unter Xvfb gesehen.
Die Reste aus LG1-N2 sind erledigt („Release-Seite“ mit Fläche, „Entfernen“ beim Laufwerk, Pin
im Ein-Zustand hell statt durchgestrichen), die Tönung der Fußleiste ist begründet weggelassen.
Die Build-Grenze des Glases hat einen Test, der Hilfetext nennt die Voraussetzung. Neu ist ein
schmaler toter Streifen von etwa 1,5 px am inneren Rand der Ziehkanten (LG3-N1), dazu kleine
Abweichungen ohne Bedienfolgen (LG3-N2 bis LG3-N4). Nichts davon hält die Abnahme auf. Vorschlag
für die Schulnote im Pull Request: **2 (gut)**.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| LG1-M1 – Glas abweichend und unbelegt | Restrisiko sauber behandelt (Nachweis im Container nicht möglich) | `src/platform/mod.rs:32-52`: Grenze 22621 mit Test `acrylic_from_windows_11_22h2` (0, 19045, 22000 nein; 22621, 26100 ja). `src/ui/mod.rs:955`: Hilfetext „(ab Windows 11 22H2)“, bei verweigertem Glas „das Fenster bleibt deckend“. `docs/architecture.md:219-224` sagt „Belegt ist das erst mit dem Testbuild unter Windows 11“; Rückfall deckend `#161616`, Schalter mit Standard an. Offen bleibt nur der Lauf unter Windows 11 22H2+ (siehe LG2-N3). |
| LG1-M2 – Dialog sperrt die Titelleiste | behoben (Versuch 2) | Sonden: mit Dialog ziehen die Ecken diagonal, „ד schließt. |
| LG1-M3 – unsichtbare Tab-Stopps | behoben (Versuch 2) | unverändert; die Streifen haben weiter `Sense::DRAG` (`chrome.rs:209`). |
| LG1-N1 – Symbol mit Kachel | behoben (Versuch 2) | unverändert. |
| LG1-N2 – kleine Abweichungen von den Mockups | behoben | `src/ui/updates.rs:274` „Release-Seite“ als `Kind::Normal` (Mockup `btn('Release-Seite', '', 'ext')`); `src/ui/editor.rs:481` `kit::danger(ui, "Entfernen")` (Mockup `btn('Entfernen', 'd')`); `src/ui/toolbar.rs:201-203` Pin bleibt Pin, angeheftet hell (`on`), Hinweis „Lösen: …“ (Mockup `pinned` → `.tbtn.on`, Wort „Lösen“); `Icon::Unpin` entfernt. Die Tönung der Fußleiste ist begründet weggelassen (`editor.rs:240-241`: sie endete an den Seitenrändern). Unter Xvfb bestätigt. |
| LG1-N3 – Andock-Menü | unverändert teilweise | `docs/architecture.md:211-213` nennt es „offen“ mit Grund und Ausweichwegen; die Entscheidung des Auftraggebers fehlt weiter. Kein Hindernis für die Abnahme. |
| LG1-N4 – Tests der Titelleiste und Bausteine | teilweise behoben | Neu: Richtung der Ziehkanten an allen acht Stellen (`chrome.rs:346-372`), Mitte und Innenecke ohne Wirkung (`:329-341`), Zeilen- und Menühöhen (`kit.rs:692-723`), Build-Grenze. Weiter ohne Test: Doppelklick → `Maximized`, Ziehen der Leiste → `StartDrag`, Minimieren/Maximieren, keine Ziehkanten bei maximiert, Knopfbreite, `switch`, `checkbox`, `radio_value`, `choice`, Abdunklung von `modal`. |
| LG1-N5 – Doku und Kleinigkeiten | behoben (Versuch 2) | – |
| LG2-M1 – Ecken verlieren gegen die Kanten | behoben | `src/ui/chrome.rs:164-190` `resize_direction`: innerhalb 12 einer Ecke und 5 einer Kante die Diagonale, sonst die Kante, innen `None`; `:208-222` die vier Streifen nehmen nur den Zeiger. Test `a_press_on_the_edge_resizes_in_its_direction` (`:346`) drückt an `(1, 1)`, `(798, 2)`, `(1, 598)`, `(799, 599)` und auf die Kantenmitten und erwartet genau ein `BeginResize` in der richtigen Richtung. Sonden mit Dialog ebenso. Nebenwirkung am inneren Rand siehe LG3-N1. |
| LG2-N1 – Zeilen 36 statt 40, Menüeinträge 32 statt 28 | behoben | `src/ui/kit.rs:97-98` oben `room` (7), `:125` unten `room − item_spacing.y`; `:482-483` Auswahllisten und `src/ui/mod.rs:764` Menü „…“ ohne Zeilenabstand. Test `rows_and_menu_entries_have_the_shared_heights` (`kit.rs:692`): drei Zeilen und die Kante danach je 40 auseinander. Unter Xvfb 40 und 28. Zum Menüteil des Tests siehe LG3-N4. |
| LG2-N2 – Knopftext 12 links, 16 rechts | behoben | `src/ui/kit.rs:253-262` Breite mit `theme::BUTTON_PADDING` auf beiden Seiten, Inhalt ab `BUTTON_PADDING` (`:295`). Unter Xvfb mittig. Ohne Test. |
| LG2-N3 – Glas: Grenze ohne Test, Versprechen ohne Vorbehalt | weitgehend behoben | Test in den regulären Tests (`platform/mod.rs:42-52`), Hilfetext mit Voraussetzung. Offen: Der Prüfpunkt „Desktop verschwommen?“ für den Testbuild und was gilt, wenn er scharf durchscheint (Standard aus oder Rahmen erweitern), stehen nirgends; das gehört in den Pull Request und danach in `docs/architecture.md`. |
| LG2-N4 – Doku und Kleinigkeiten | behoben | `docs/architecture.md:205` nennt `icons::paint_app_symbol`; `theme::MARK_SIZE` wird in `kit::marked` benutzt (`kit.rs:397`, `:401`); `docs/reviews/README.md` vermerkt, dass `latinum-glas_attempt_1.rs` durch reguläre Tests ersetzt ist. |

Unberührt offen aus anderen Reviews: VT1-N3 (Symbol als Ressource in der `.exe`).

## Geprüft und ohne Befund

* **Ein Druck, ein Befehl:** In der Ecke überlappen zwei Streifen; egui gibt Zeiger und Druck nur
  einem davon (dem zuletzt angemeldeten), die Richtung kommt aus der Position. Der Test zählt
  genau ein `BeginResize`.
* **Zeiger:** `set_cursor_icon` nur, wenn der Streifen den Zeiger hat und eine Richtung gibt;
  in der Sonde `ResizeNwSe` an `(1, 1)`, `ResizeHorizontal` an `(3, 300)`, sonst `Default`.
* **Menüs:** Trennlinie in Menüs mit 4 über und unter sich (`menu_separator`, 9 ohne
  Zeilenabstand), passend zu `.msep{margin:4px 6px}`. Das Weglassen von `button_padding` in
  `combo` ändert nichts, `choice` rechnet mit festen Abständen.
* **Toolbar angeheftet:** `tool_button` füllt im Ein-Zustand mit `p.hover` (Weiß 12 %) wie
  `.tbtn.on`; der Knopf bleibt ein Umschalter mit Hinweis je Zustand.
* **Laufwerk entfernen:** `kit::danger` mit Hinweis „Laufwerk entfernen“; eine Zeile mit Fehler
  zeigt den Text unter dem Knopf „Laufwerk hinzufügen“ (Xvfb).

## Unsicherheiten

* **Glas unter Windows:** weiter nicht ausführbar; siehe LG1-M1 und LG2-N3.
* **Breite der Hinweise in der Toolbar (LG3-N2):** gemessen mit egui-Standardschrift, nicht mit
  Segoe UI Variable; die Abschätzung mit Segoe-Breiten kommt auf dasselbe Ergebnis.

## Neue Befunde

### LG3-N1 – Niedrig – Am inneren Rand der Ziehkanten geht ein Druck verloren

`src/ui/chrome.rs:167-177` (`resize_direction`, Reichweite `d < EDGE`), `:208-216`
(`continue` bei `None`)

egui teilt einen Druck auch einer Fläche zu, die nur in der Nähe liegt (Suchradius 5 px), und
der Streifen liegt in der obersten Ebene. `resize_direction` sagt aber schon ab 5 px vom Rand
`None`, und dann tut der Streifen nichts. Wo der Streifen den Druck bekommt, die Position aber
außerhalb der 5 px liegt, geht der Druck verloren: auf „ד von x = 793.5 bis 795.0 (weder
Schließen noch Größe, „ד wird auch nicht rot), auf der Leiste bei y = 5 (weder Größe noch
Ziehen). In `02981f7` zogen dieselben Punkte die Größe. Der Streifen ist schmal (etwa 1,5 px) und
ein zweiter Klick trifft meist, darum niedrig; die wirksame Ziehkante ist zugleich von etwa 6,5
auf 4,5 px geschrumpft. Review-Test `a_press_next_to_the_edge_is_not_lost`.

Vorschlag: Liefert `resize_direction` für den Streifen, der den Druck hat, `None`, die Richtung
seines Streifens nehmen (Index → `North`/`South`/`West`/`East`) und nur die Ecke aus der
Position bestimmen; oder die Reichweite in `resize_direction` um `interact_radius` erweitern.
Den Review-Test übernehmen.

### LG3-N2 – Niedrig – Hinweis „Lösen: Toolbar automatisch ausblenden“ wird abgeschnitten

`src/ui/toolbar.rs:202` (Text), `:176` (Breite des Statusfelds 180), `:182` (`truncate`)

Der Hinweis ersetzt Name und Zeit im 180 px breiten Feld. Der neue Text ist bei 12 px etwa
212 px breit (egui-Standardschrift; mit Segoe-Breiten geschätzt rund 211), wird also zu
„Lösen: Toolbar automatisch ausbl…“ gekürzt. Der alte Text „Toolbar automatisch ausblenden“
passte (174). Gleiches gilt schon vorher für „Tastatur und Maus fangen oder freigeben“ (222).

Vorschlag: kürzere Hinweise (etwa „Lösen: automatisch ausblenden“, „Tastatur und Maus fangen“)
oder das Feld bei einem Hinweis breiter.

### LG3-N3 – Niedrig – Karten oben und unten 6 höher als im Baukasten

`src/ui/kit.rs:44` (`card_frame(Margin::symmetric(14, 6))`), `:98`, `:125`

Seit die Zeile ihren Abstand oben voll nimmt (7), kommt der senkrechte Innenabstand der Karte
(6) noch dazu: Das erste Steuerelement sitzt 13 unter der Kante der Karte (unter Xvfb:
„Installiert“), im Baukasten 7 (`.card` ohne Innenabstand, `.row` mit 6/14 und mind. 40, also
Inhalt 28 und Steuerelement mittig). Jede Karte mit Zeilen ist so 12 höher. Keine Bedienfolge;
die Abstände bleiben gleichmäßig.

Vorschlag: Karten mit `row` senkrecht ohne Innenabstand (oder `room` um die 6 kürzen); den Test
um die Lage der ersten Zeile in der Karte ergänzen.

### LG3-N4 – Niedrig – Test und Aufbau der Menühöhe

`src/ui/kit.rs:709-715` (Test), `:483`, `src/ui/mod.rs:764`

Der Menüteil von `rows_and_menu_entries_have_the_shared_heights` setzt `item_spacing.y = 0`
selbst und prüft damit nur `MENU_ITEM_HEIGHT`, nicht dass die echten Menüs ohne Lücke gebaut
werden. Die Null steht an zwei Stellen (`combo`, Menü „…“); ein neues Menü bekäme wieder 32.
Dazu ein Doku-Rest: Was beim Testbuild für das Glas geprüft wird, steht nicht in
`docs/architecture.md` (LG2-N3).

Vorschlag: ein Baustein `kit::menu(ui, add)` (oder `menu_frame`), der den Abstand setzt und von
`combo` und dem Menü „…“ benutzt wird, mit Test über diesen Baustein.

## Was für 8.5 fehlt

Keine Punkte offen: Die Note liegt bei 8.8. Empfohlen, weil billig: LG3-N1 (Richtung des
Streifens als Rückfall, Review-Test übernehmen) und LG3-N2 (kürzere Hinweise); LG3-N3, LG3-N4,
die Reste von LG1-N3 und LG1-N4 nach Belieben. Für LG1-M1/LG2-N3 im Pull Request den Prüfpunkt
„Desktop verschwommen hinter dem Fenster (Windows 11 22H2+)?“ nennen und das Ergebnis in
`docs/architecture.md` nachtragen.

Vorschlag für die Schulnote im Pull Request: **2 (gut)**: Titelleiste, Ziehkanten, Dialoge und
Tastatur verhalten sich richtig, die Größen folgen dem Designsystem, die Mockup-Reste sind
erledigt; es bleiben ein schmaler toter Rand an den Ziehkanten und Kleinigkeiten, und das Glas
ist erst mit dem Testbuild belegt.
