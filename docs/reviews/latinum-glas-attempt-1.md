# Review: Aussehen Latinum Glas, Versuch 1

| | |
|---|---|
| Thema | Umstellung der ganzen Oberfläche auf das Designsystem *Latinum Glas*: Schleier über Acryl, Weiß als einziger Akzent, Liniensymbole, eigene Titelleiste, neue Bausteine auf allen Seiten, in allen Dialogen und in der Toolbar, App-Symbol F1 |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-12 |
| Geprüfter Commit | `5f671f7` („Aussehen nach Latinum Glas: Schleier, Liniensymbole, eigene Titelleiste, App-Symbol F1“) auf `claude/project-thread-cxzk7j`, Diff `git diff HEAD~1` (Basis `c1fccbd`) |
| Ergebnis | **8.1 – nicht bestanden** (bestanden ab 8.5) |

Maßstab für die Vollständigkeit ist der Auftrag: die freigegebenen Mockups 1:1 umsetzen, für die
ganze App (alle Seiten, Dialoge, Toolbar), mit neuem App-Symbol F1 (Fenster im Fenster). Verbindlich
sind die Windows-Tokens (`designsystem/tokens-windows.md`, Stand 12.12.2026) und die Vorgaben zum
Glas aus der Abstimmung: Acryl über `DWMWA_SYSTEMBACKDROP_TYPE` = 3 ab Build 22621, eigene Tönung
`#161616` zu 72 %, Rückfall deckend `#161616`, Einstellung „Durchscheinender Fensterhintergrund“
(Standard an), Vorsicht mit den nativen Titelleistenknöpfen bei voll erweitertem Rahmen.

Gelesen: CLAUDE.md, docs/reviews/README.md, als Formatvorlage `monitor-64x64-attempt-2.md`, der
ganze Diff; ganz `src/ui/chrome.rs`, `src/ui/icons.rs`, `src/ui/theme.rs`, `src/ui/kit.rs`, in
`src/ui/mod.rs`, `editor.rs`, `updates.rs` und `toolbar.rs` die geänderten Stellen samt Umfeld,
`src/platform/windows.rs` (`prepare_main_window`, `set_backdrop`, `show_window_menu`,
`prepare_toolbar`) und der Rückfall in `src/platform/mod.rs`. Designsystem: `tokens-windows.md`, der
Mockup-Generator `designsystem/fenestra/gen/fenestra.py` (alle zwölf Tafeln) samt Baukasten
`gen/lib.py` (Tabelle `I` der Symbole, CSS der Bausteine, `titlebar`, `appic`) und `appicons.json`,
die Vorschaubilder `Fenestra-01`, `-07` und `-12`, `app-icons/svg/fenestra-symbol.svg` und
`fenestra-kachel.svg`. Abhängigkeiten: `winit` 0.30.13 (`WM_NCCALCSIZE` ohne Rahmen,
`to_window_styles`, `drag_window`/`drag_resize_window`, durchsichtige Fenster über
`DwmEnableBlurBehindWindow`), `egui` 0.33.3 (`Sense`, Fokusregeln in `Context::create_widget` und
`Memory::interested_in_focus`). Windows steht nicht zur Verfügung: Die Windows-Teile sind gelesen und
mit Clippy für `x86_64-pc-windows-gnu` geprüft, nicht ausgeführt; das Glas selbst ist ungeprüft.

## Prüfbefehle

Im Repository auf `5f671f7` (Arbeitsbaum sauber bis auf meine Review-Tests):

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 151 Tests bestanden, 0 fehlgeschlagen (neun neue: `chrome` 3, `icons` 5, `theme` 1) |
| `cargo test --target x86_64-pc-windows-gnu --no-run` | im Container nicht baubar (`x86_64-w64-mingw32-dlltool` fehlt, Fehler in `parking_lot_core`, nicht im Produktcode); den Windows-Job der CI abwarten |

Sichtprüfung unter Xvfb (eigener Bildschirm `:78`, eigene Kopie der Testkonfiguration): Liste,
Menü „…“, Allgemein mit Auswahlliste, Einstellungen einer Verbindung und der Dialog „entfernen?“.
Das Bild entspricht den Tafeln 01, 03 und 07 weitgehend (Karten, Knöpfe, Schalter, Optionsfelder,
Banner, Menü mit Trennlinie und rotem „Entfernen …“). Dabei aufgefallen: LG1-M2 (Titelleiste unter
einem Dialog gesperrt), LG1-M3 (unsichtbare Tab-Stopps) und LG1-N1 (Symbol in der Titelleiste).

Review-Tests: `review-tests/latinum-glas_attempt_1.rs` (zum Ausführen nach
`tests/latinum_glas_attempt_1.rs` kopieren, `cargo test --test latinum_glas_attempt_1`, Kopie wieder
entfernen; so geprüft, Clippy und rustfmt sauber), 5 Tests. Bestehen:
`the_drawn_icons_have_the_boxes_of_the_design_system` (die als Bögen geschriebenen Kreise und
Rechtecke decken dieselben Flächen wie in der Tabelle `I`), `the_app_icon_shows_the_symbol_at_every_size`
(16 bis 256 Pixel: Ecken frei, Kachel deckend, Symbol sichtbar),
`a_drag_zone_takes_the_tab_focus_unless_it_drops_focusable` (Beleg der egui-Regel hinter LG1-M3 und
der Ausweg `Sense::DRAG`) und `a_modal_blocks_a_top_panel` (Beleg der egui-Regel hinter LG1-M2).
Schlägt fehl und belegt LG1-N1: `the_title_bar_shows_the_bare_symbol_as_in_the_mockup`.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), jeder neue
`unsafe`-Block hat einen `// SAFETY:`-Kommentar (`prepare_main_window`, `set_backdrop`,
`show_window_menu`), keine Passwörter berührt (`kit::password_field` hält weiter keinen
Rückgängig-Verlauf), keine internen Adressen oder Hostnamen (Beispiele `example.internal`,
`192.0.2.10`), keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 7.5 | 2.250 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 8.0 | 1.600 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.5 | 1.425 |
| Testqualität & Abdeckung | 15 % | 7.5 | 1.125 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.0 | 0.800 |
| **Gesamt** | 100 % | | **8.1** |

Rechnung: 0.30 · 7.5 + 0.20 · 8.0 + 0.15 · 9.5 + 0.15 · 7.5 + 0.10 · 8.5 + 0.10 · 8.0
= 2.25 + 1.60 + 1.425 + 1.125 + 0.85 + 0.80 = 8.05, gerundet 8.1.

**Begründung in Kürze.** Die Umstellung ist gründlich und sauber gebaut. Die Farben stimmen mit den
Tokens überein (Weißstufen vormultipliziert, deckende Entsprechungen über `#161616` per Test auf ±1
geprüft, Kontraste 4.5:1 getestet). Die Symbole sind die Formen der Tabelle `I` als SVG-Pfade mit
einem kleinen, getesteten Parser. Das App-Symbol F1 ist genau die Vorlage, um 18 verschoben, samt
Kachel, Rand und Punkt. Seiten, Dialoge und Toolbar nutzen nur noch die Bausteine aus `kit`; ein
`ui.checkbox`, `ui.radio`, `egui::ProgressBar` oder `ui.spinner` ist nicht übrig. Die Win32/DWM-Aufrufe
sind typrichtig und fallen auf älterem Windows still zurück. Drei mittlere Punkte verhindern die
Abnahme. Erstens: Der Weg zum Glas weicht von der verbindlichen Vorgabe ab (Rahmen nur 1 px unten
statt ganz erweitert, keine Build-Prüfung) und ist nirgends belegt. Ob das Acryl überhaupt hinter
dem Inhalt erscheint oder der Desktop scharf, ohne Unschärfe, durch den Schleier scheint, ist offen (LG1-M1).
Zweitens: Jeder Dialog dimmt und sperrt auch die eigene Titelleiste. Solange ein Dialog offen ist,
lässt sich das Fenster weder verschieben noch minimieren, maximieren oder über „ד schließen.
Die Mockups dimmen nur die Seite, und mit der Windows-Titelleiste ging das vorher (LG1-M2).
Drittens: Titelleiste, Fensterknöpfe und acht Ziehkanten sind unsichtbare Tab-Stopps ohne Fokusring
und ohne Namen für Screenreader, gemessen 16 unsichtbare von 28 Stopps je Runde auf der Liste
(LG1-M3). Dazu kommen kleine Abweichungen von den Mockups und Lücken in den Tests der
Titelleiste. Vorschlag für die Schulnote im Pull Request: **3 (befriedigend)**: optisch nah an den
Mockups und sauber gebaut, aber die eigene Titelleiste kostet Bedienbarkeit, und das Glas ist
unbelegt.

## Status früherer Befunde

Erster Versuch dieses Themas; keine früheren Befunde. Unberührt offen aus anderen Reviews:
VT1-N3 (Symbol als Ressource in der `.exe`). Das neue Symbol F1 gilt damit weiter nur für das
laufende Fenster und die Taskleiste, ein angehefteter Knopf zeigt ohne laufendes Fenestra das
Standardsymbol (`docs/architecture.md:189-191`).

## Geprüft und ohne Befund

* **Tokens:** `theme::GLASS` hat jeden Wert der Tabelle (Fenster, Schleier `#B8161616`, Fläche,
  Erhöht, Schwebe, Gedrückt, Menü/Dialog `#F20C0C0C`, Rand, Rand.Fein, Rand.Feld, Rand.Stark,
  Textstufen, Akzent und Akzent.Dunkel, Text.AufAkzent, Status mit Fläche 12 % und Rand 30 %,
  Schließen `#C42B1C`). Maße: Steuerelemente 28, Titelleiste 40, Knöpfe 46 × 40, Ecken 8/12/6,
  Schalter 36 × 20 (aus: Umriss 35 % mit grauem Knopf, an: weiß mit dunklem Knopf), Schrift 13/12/15/20,
  Cascadia Mono, dünne Bildlaufleisten 20 %/35 %, Tooltips in Menüfläche mit Rand und Ecken 8.
  `disabled_alpha` 0.45 wie `.btn.x`. Nur das dunkle Schema; ein helles Windows ändert nichts
  (`theme::install`).
* **Symbole:** Alle 27 Pfade entsprechen der Tabelle `I` (Kreise und Rechtecke als Bögen; Review-Test
  der Flächen). Der Parser liest M/L/H/V/A/Z absolut und relativ, implizite Folgepaare und Zahlen ohne
  Trenner; die Bogenformel folgt SVG F.6.5; Fehler sind `PathError`, keine Panik. Runde Enden und
  Knicke über Punkte, ein Linienstück unter 0.5 Einheiten wird ein Punkt (`h.01`).
* **App-Symbol:** `SYMBOL` und `SYMBOL_DOT` sind die Pfade aus `fenestra-symbol.svg` minus 18; Kachel
  `#0C0C0C`, Ecken 14, Rand Weiß 16 % mit 1.6 nur innen sichtbar (wie der `clipPath` der Kachel-SVG).
  Die Rasterung glättet über Abstandsfelder und bleibt bei 16 px lesbar.
* **Win32/DWM:** `DWMWA_USE_IMMERSIVE_DARK_MODE` (BOOL), `DWMWA_WINDOW_CORNER_PREFERENCE`
  (`DWMWCP_ROUND`, bei der Toolbar `DWMWCP_DONOTROUND`), `DWMWA_BORDER_COLOR` (COLORREF `0x2D2D2D`,
  die deckende Entsprechung von „Rand“), `DWMWA_SYSTEMBACKDROP_TYPE` (`DWMSBT_TRANSIENTWINDOW` = 3
  bzw. `DWMSBT_NONE`), jeweils mit `size_of_val` des übergebenen Werts; `MARGINS` lebt über den
  Aufruf. Windows 10 und Windows 11 vor 22H2 lehnen Ecke, Randfarbe bzw. Hintergrundtyp ab; das
  Ergebnis wird beim Hintergrund ausgewertet (`set_backdrop` → `Look::Solid`), sonst bewusst
  verworfen.
* **Fenstermenü:** `show_window_menu` holt das Systemmenü, setzt Wiederherstellen, Verschieben,
  Größe, Minimieren und Maximieren nach `IsZoomed`, macht Schließen fett und schickt die Wahl als
  `WM_SYSCOMMAND`. `TrackPopupMenu` blockiert innerhalb von `update`; winit puffert die Nachrichten
  in dieser Zeit (wie bei `MessageBoxW`). Die Bildschirmposition rechnet `inner_rect` und
  `pixels_per_point` richtig zurück (ohne Rahmen sind innere und äußere Position gleich).
* **Rahmenlos mit winit:** `with_decorations(false)` behält `WS_CAPTION | WS_SYSMENU | WS_SIZEBOX`,
  `WM_NCCALCSIZE` macht das ganze Fenster zum Client-Bereich und begrenzt ein maximiertes Fenster
  auf die Arbeitsfläche. Ziehen (`StartDrag` → `WM_NCLBUTTONDOWN`/`HTCAPTION`) und Größe ändern
  (`BeginResize`) laufen über Windows' eigene Schleife, also mit Andocken und Wiederherstellen beim
  Ziehen; winit schickt danach das fehlende `WM_LBUTTONUP`. Alt+F4 und Alt+Leertaste bleiben bei
  Windows. Maximiert gibt es keine Ziehkanten; Doppelklick schaltet maximiert/wiederhergestellt.
* **Einstellung:** `transparent-background` mit Standard an, im TOML mit Bindestrich, getestet;
  der Schalter steht unter *Allgemein → Darstellung*, wirkt sofort (`apply_look`) und fällt nach
  einem Speicherfehler mit der Konfiguration zurück. Ist sie an und Windows lehnt ab, sagt der
  Hilfetext das.
* **Toolbar:** 452 × 36, Menüfläche mit Rand 12 % und unteren Ecken 10, Griff 128 × 8 mit Ecken 6,
  Name halbfett und Dauer gedimmt, der Hinweis ersetzt beides, „Trennen“ rot, angeheftet hinterlegt.
  Ohne Symbolschrift gibt es keine Wörter-Fassung mehr; sie ist mit den gezeichneten Symbolen
  überflüssig (Doku sagt das).
* **Bausteine:** Knöpfe (primär, normal, Gefahr, ohne Fläche) mit `widget_info`, 2-px-Fokusring
  und Leertaste/Enter über egui; Schalter, Kontrollkästchen und Optionsfelder melden ihren Zustand
  (`WidgetInfo::selected`); Banner mit Symbol, Fläche 12 % und Rand 30 %; Dialoge in der
  Dialogfläche über 45 % Schwarz; Fortschritt und Drehring statt `ProgressBar`/`spinner`.

## Unsicherheiten

* **Glas unter Windows:** nicht ausführbar. Siehe LG1-M1; das Ergebnis entscheidet, ob M1 ein
  Doku-Punkt bleibt oder ein echter Fehler ist.
* **Kontrast mit Glas:** Der Kontrasttest legt den Schleier über Schwarz. Über einem hellen
  Hintergrund ohne eigene Tönung von DWM hätte `#A6A6A6` auf 72 % `#161616` nur etwa 3:1; das
  Acryl von DWM dunkelt im dunklen Modus selbst ab. Der Kommentar `src/ui/theme.rs:399` behauptet
  mehr, als der Test zeigt.
* **OpenGL mit durchsichtigem Fenster:** Manche Treiber zeigen bei `with_transparent(true)` schwarze
  oder flackernde Ränder beim Ziehen der Größe. Nicht prüfbar.
* **Andere Instanz unter `:77`:** Zum Aufräumen habe ich meine Instanz über ein Muster auf den
  Prozessnamen beendet; falls unter `:77` eine Fenestra-Instanz eines anderen Agenten lief, ist sie
  mit beendet worden.

## Neue Befunde

### LG1-M1 – Mittel – Glas weicht von der verbindlichen Vorgabe ab und ist unbelegt

`src/platform/windows.rs:646-673` (`prepare_main_window`, `cyBottomHeight: 1` in `:655`),
`:676-684` (`set_backdrop`), `src/ui/chrome.rs:43-47` (`apply_look`), `docs/architecture.md:211-216`

Die Tokens nennen für das Glas `DwmExtendFrameIntoClientArea` mit −1 und als bekannte Falle die
nativen Knöpfe, die DWM dann hinter den Inhalt zeichnet; Abhilfe: `WS_SYSMENU` aus dem Stil nehmen
und Andock-Menü, Alt+F4 und Rechtsklick prüfen, „sonst andere Lösung“. Fenestra erweitert den
Rahmen nur um 1 px unten (für den Schatten) und setzt dann `DWMWA_SYSTEMBACKDROP_TYPE`. Das
Systemmaterial zeichnet DWM in den Rahmenbereich; winit macht das Fenster nur über
`DwmEnableBlurBehindWindow` mit leerer Region durchsichtig. Ob das Acryl so hinter dem ganzen
Inhalt liegt oder der Desktop scharf, ohne Unschärfe, durch den 72-%-Schleier scheint, ist
nicht belegt: weder im Code, noch in der Doku, noch durch einen Lauf unter Windows 11. Bei der
zweiten Möglichkeit wäre der Effekt falsch und die Lesbarkeit über unruhigen Hintergründen
schlechter. Der Hilfetext sagt trotzdem „Der Desktop scheint verschwommen durch“. Außerdem verlangt
die Vorgabe, dass die Logik „ob Glas möglich ist, Build-Nummer, Einstellung“ ohne Fenster testbar
ist. `Look::choose` prüft Wunsch und Antwort von Windows, eine Build-Prüfung (22621) gibt es nicht.
Dass Windows vor 22H2 das Attribut ablehnt, ist plausibel, aber ebenfalls nicht belegt.

Vorschlag: Unter Windows 11 22H2+ mit hellem, unruhigem Hintergrund prüfen und das Ergebnis in
`docs/architecture.md` festhalten. Reicht das Acryl nicht in den Inhalt, den Rahmen ganz erweitern
und die Knöpfe nach der Vorgabe behandeln oder eine andere, begründete Lösung wählen. Eine reine
Funktion `glass_possible(build, wanted)` mit Test, und `set_backdrop` nur ab 22621 aufrufen.

### LG1-M2 – Mittel – Ein offener Dialog sperrt die eigene Titelleiste

`src/ui/kit.rs:167-169` (`modal`), `src/ui/mod.rs:1158-1162` (Titelleiste als `TopBottomPanel`),
Dialoge in `src/ui/mod.rs` und `src/ui/updates.rs`

Die Titelleiste ist ein gewöhnliches Panel der Hintergrundebene. `egui::Modal` legt seinen Schleier
über den ganzen Inhalt und lässt darunter keine Eingabe durch. Bei jedem Dialog (Passwort,
Entfernen, Beenden, Update) wird die Titelleiste also mit abgedunkelt, und sie reagiert nicht mehr.
Ziehen, Doppelklick, Rechtsklick, Minimieren, Maximieren und „ד gehen erst nach dem Dialog. Unter
Xvfb nachgesehen: Bei offenem „„Homeserver“ entfernen?“ ist die Leiste dunkel, und „ד färbt sich
unter dem Zeiger nicht. Belegt durch den Review-Test `a_modal_blocks_a_top_panel`. Vorher stand
dort die Titelleiste von Windows, die immer ging. Spürbar ist das vor allem beim Update-Dialog
während des Downloads und beim Passwortdialog. In den Mockups liegt die Abdunklung (`dlg()`) nur
über dem Seiteninhalt, nicht über der Titelleiste. Alt+F4, Alt+Leertaste und Win+Pfeil gehen weiter.

Vorschlag: die Titelleiste in eine Ebene über dem Dialog legen (etwa eine `Area` mit
`Order::Foreground`/`Tooltip`, nach den Dialogen gezeichnet) oder den Dialog samt Abdunklung auf
den Bereich unter der Leiste begrenzen. Dazu ein Test, dass die Fensterknöpfe bei offenem Dialog
reagieren.

### LG1-M3 – Mittel – Unsichtbare Tab-Stopps in Titelleiste und Ziehkanten

`src/ui/chrome.rs:83` (`Sense::click_and_drag` der Leiste), `:59-73` (Fensterknöpfe: `Sense::click`,
kein `widget_info`, kein Fokusring), `:156-161` (Ziehkanten: `Sense::drag`, dazu die `Area` selbst)

In egui 0.33 enthalten `Sense::click()`, `Sense::drag()` und `Sense::click_and_drag()` das Flag
`FOCUSABLE`. Damit ist jede dieser Flächen ein Tab-Stopp: die Fläche der Titelleiste, die drei
Fensterknöpfe, die acht Ziehkanten und deren `Area`. Keiner zeigt einen Fokusring. Unter Xvfb auf der
Liste mit drei Verbindungen gemessen: Eine Tab-Runde hat 28 Stopps, davon sind nur 12 sichtbar
(Kopf 3, je Karte 3); die ersten vier Tabs und neun Tabs am Ende landen unsichtbar. Drei der
unsichtbaren Stopps sind die Karten selbst, die gab es schon vorher; die übrigen sind neu. Ein
unsichtbar fokussiertes „Schließen“ schließt auf Enter oder Leertaste das Fenster. Die
Fensterknöpfe haben außerdem kein `widget_info`; ein Screenreader bekommt für sie keinen Namen
(der Tooltip ist keiner). Die Tokens verlangen für den Fokus 2 px im Akzent.

Vorschlag: Ziehkanten mit `Sense::DRAG` ohne `FOCUSABLE` (Review-Test zeigt den Unterschied), die
Fläche der Leiste mit `Sense::CLICK | Sense::DRAG`, die `Area` nicht fokussierbar. Die
Fensterknöpfe aus der Tab-Folge nehmen (Windows' eigene Leiste ist auch nicht per Tab erreichbar;
Alt+Leertaste bleibt) oder mit `widget_info` und Fokusring ausstatten. Ein Test, der die
Tab-Folge einer Seite prüft.

### LG1-N1 – Niedrig – Symbol in der Titelleiste anders als im Mockup

`src/ui/chrome.rs:95-96`, `src/ui/icons.rs:428-441` (`paint_app`)

Die Mockups zeigen in der Titelleiste nur das Symbol, ohne Kachel: `appic('fenestra', 18)` mit dem
Ausschnitt 26–82 des 108er-Rasters, Linien in der Textfarbe, Strich 5.2. Fenestra zeichnet die ganze
Kachel (`#0C0C0C`, Rand, Ecken 14) auf 18 px. Das Symbol wird dadurch kleiner (rund 11 statt 14 px
breit) und sitzt auf einem dunklen Quadrat. Belegt durch
`the_title_bar_shows_the_bare_symbol_as_in_the_mockup`. Für das Fenstersymbol (Taskleiste, Alt+Tab)
ist die Kachel richtig.

Vorschlag: `paint_app` für die Titelleiste ohne Kachel, mit Ausschnitt 26–82 und Linien in
`palette().text`; `app_icon_rgba` bleibt.

### LG1-N2 – Niedrig – Kleine Abweichungen von den Mockups

* `src/ui/updates.rs:154`: „Update 0.2.0“ trägt `Download`, im Mockup `refresh`.
* `src/ui/updates.rs:389`: „Neu starten“ ohne Symbol, im Mockup primär mit `refresh`.
* `src/ui/updates.rs:274`: „Release-Seite“ auf *Allgemein* ohne Fläche (`Kind::Ghost`), im Mockup ein
  normaler Knopf mit Rand.
* `src/ui/editor.rs:479`: Ein weiteres Laufwerk entfernt ein Papierkorb ohne Fläche; im Mockup ist es
  der Knopf „Entfernen“ in Rot.
* `src/ui/editor.rs:337`, `src/ui/updates.rs:204`: Die Einträge der Auswahllisten sind egui-Einträge
  (`selectable_value`) ohne Häkchen rechts; im Mockup `.mi` mit Häkchen beim gewählten Eintrag. Für
  die Liste „…“ gibt es mit `kit::menu_item` schon den passenden Baustein.
* `src/ui/theme.rs:190`: Der Fokusrahmen eines Textfelds ist 1 px (`selection.stroke`), Tokens und
  Mockup (`pwfield(focus=True)`) haben 2 px.
* `src/ui/editor.rs:238-240`: Die Leiste „Speichern …“ hat keine eigene Tönung (Mockup
  `rgba(0,0,0,.12)` mit Linie oben).
* `src/ui/toolbar.rs:202`: Angeheftet zeigt die Toolbar ein durchgestrichenes Pin-Symbol; das Mockup
  behält den Pin und hinterlegt ihn (das Hinterlegen ist da).

### LG1-N3 – Niedrig – Andock-Menü am eigenen Maximieren-Knopf ohne Entscheidung „hingenommen“

`docs/architecture.md:210`, `src/ui/chrome.rs:111-114`

Die Tokens verlangen zu prüfen, dass das Andock-Menü von Windows 11 am eigenen Maximieren-Knopf
(`HTMAXBUTTON`) weiter geht, „sonst andere Lösung“. Die Doku nennt es „hingenommen“. Mit winit lässt
sich `WM_NCHITTEST` nicht beantworten, das ist verständlich; die Entscheidung gehört aber zum
Auftraggeber bzw. in den Designsystem-Thread („Abweichungen bitte melden“). Win+Z geht weiter.

### LG1-N4 – Niedrig – Tests der Titelleiste und der Bausteine fehlen

`src/ui/chrome.rs:173-211`, `src/ui/kit.rs` (Tests nur für Klickfolgen)

Getestet sind `Look::choose`, die Lage der Ziehkanten, Parser, App-Symbol und Tokens. Für die
Titelleiste fehlt jeder Test der Bedienung (Doppelklick → `Maximized`, Ziehen → `StartDrag`, Knöpfe
→ `Minimized`/`Maximized`/`Close`, keine Ziehkanten bei maximiert), obwohl das Testgerüst aus
`kit::tests` (`frame`, `press`) das ohne Fenster kann und die gesendeten `ViewportCommand`s in der
Ausgabe stehen. Ebenso fehlen Tests der neuen Bausteine (Schalter und Kontrollkästchen schalten,
`radio_value` setzt, `widget_info` meldet Rolle und Zustand). Für Windows gibt es keinen Test, dass
`set_backdrop` und `prepare_main_window` mit einem echten Fenster nicht scheitern.

### LG1-N5 – Niedrig – Doku und Kleinigkeiten

* `CLAUDE.md:39`: „Design wie Tessera (maßgeblich für Latinum): dunkle und helle Flächen …“ widerspricht
  jetzt dem Stand (Latinum Glas, nur dunkel). Die Vorgabe gehört dem Auftraggeber; ihn bitte fragen,
  ob sie angepasst wird.
* `docs/architecture.md:211-216` beschreibt das Glas als gegeben; bis LG1-M1 geprüft ist, ein Satz
  „unter Windows 11 noch zu prüfen“ oder das Ergebnis.
* `src/ui/theme.rs:399`: Kommentar zum Kontrast mit Glas (siehe Unsicherheiten).
* `src/ui/icons.rs:342-347`: Fehlt eine Variante in `Icon::ALL`, zeichnet `outlines` still das
  Plus (`unwrap_or(0)`). Robuster: Index über `icon as usize` oder ein Test, dass `ALL` jede
  Variante enthält.

## Was für 8.5 fehlt

* LG1-M2 beheben: Titelleiste bei offenem Dialog bedienbar, Abdunklung nur über der Seite, mit Test.
* LG1-M3 beheben: keine unsichtbaren Tab-Stopps (Ziehkanten und Leiste nicht fokussierbar,
  Fensterknöpfe aus der Tab-Folge oder mit Fokusring und `widget_info`), mit Test der Tab-Folge.
* LG1-M1 klären: Glas unter Windows 11 22H2+ prüfen und in der Doku festhalten; reicht das Acryl
  nicht in den Inhalt, den Rahmen nach der Vorgabe erweitern oder anders lösen; Build-Prüfung als
  testbare reine Funktion.
* Dazu empfohlen, weil billig: LG1-N1 (Symbol ohne Kachel), LG1-N4 (Tests der Titelleiste mit dem
  vorhandenen Gerüst) und aus LG1-N2 der 2-px-Fokusrahmen der Textfelder. Die übrigen Punkte aus
  LG1-N2, LG1-N3 und LG1-N5 nach Belieben bzw. nach Rückfrage beim Auftraggeber.

Vorschlag für die Schulnote im Pull Request: **3 (befriedigend)**.
