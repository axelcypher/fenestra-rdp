# Review-Protokoll

Jede wesentliche Änderung wird von einem unabhängigen Review-Agenten auf einer Skala von 1–10
bewertet ([CLAUDE.md](../../CLAUDE.md)). Bestanden ist sie ab **8.5**. Liegt die Note darunter,
werden die Befunde behoben und erneut geprüft, höchstens vier Runden. Jeder Bericht wird hier
unverändert abgelegt und begründet die vergebene Note. Zusätzlich steht im Pull Request eine
Schulnote (1–6) mit kurzer Begründung (Regel des Projekts).

## Kriterien

| Kriterium | Gewicht |
|---|---|
| Korrektheit & Robustheit | 30 % |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % |
| Testqualität & Abdeckung | 15 % |
| Codequalität & Architektur | 10 % |
| Dokumentation | 10 % |

Schweregrade der Befunde: **Hoch** (falsches Verhalten, Datenverlust, Sicherheitslücke),
**Mittel** (spürbare Mängel, fehlende zugesagte Funktion), **Niedrig** (Kleinigkeiten, Politur).

## Berichte

| Thema | Versuch | Note | Ergebnis | Bericht |
|-------|---------|------|----------|---------|
| Erstfassung (PR #1) | 1 | 7.8 | nicht bestanden | [initial-attempt-1.md](initial-attempt-1.md) |
| Erstfassung (PR #1) | 2 | 8.6 | bestanden | [initial-attempt-2.md](initial-attempt-2.md) |
| Knöpfe der Liste, Status beim Verbinden (PR #2) | 1 | 8.2 | nicht bestanden | [fix-list-connect-attempt-1.md](fix-list-connect-attempt-1.md) |
| Knöpfe der Liste, Status beim Verbinden (PR #2) | 2 | 8.8 | bestanden | [fix-list-connect-attempt-2.md](fix-list-connect-attempt-2.md) |
| Auto-Update und Signieren (PR #3) | 1 | 8.7 | bestanden | [auto-update-attempt-1.md](auto-update-attempt-1.md) |
| Vollbild-Knopf und Taskleiste (PR #4) | 1 | 8.4 | nicht bestanden | [vollbild-taskleiste-attempt-1.md](vollbild-taskleiste-attempt-1.md) |
| Vollbild-Knopf und Taskleiste (PR #4) | 2 | 9.0 | bestanden | [vollbild-taskleiste-attempt-2.md](vollbild-taskleiste-attempt-2.md) |
| Monitor mit 64×64 gemessen | 1 | 8.4 | nicht bestanden | [monitor-64x64-attempt-1.md](monitor-64x64-attempt-1.md) |
| Monitor mit 64×64 gemessen | 2 | 8.7 | bestanden | [monitor-64x64-attempt-2.md](monitor-64x64-attempt-2.md) |
| Aussehen Latinum Glas | 1 | 8.1 | nicht bestanden | [latinum-glas-attempt-1.md](latinum-glas-attempt-1.md) |
| Aussehen Latinum Glas | 2 | 8.4 | nicht bestanden | [latinum-glas-attempt-2.md](latinum-glas-attempt-2.md) |

## Offene Punkte

Erstfassung (PR #1): bestanden mit 8.6 in Versuch 2. Die dort genannten niedrigen Befunde sind
danach mitgenommen worden: I2-N1 (Aliasse `/gw:`, `/pass-the-hash:`, `bearer:`, dazu `/gat:`
und `/reconnect-cookie:`), I2-N2 (der Import lässt ein Argument mit Geheimnis ganz weg), I2-N3
(Statustext folgt dem Plan, *Entfernen* nur bei bestehenden Profilen, *Behalten* nimmt es
zurück), I2-N4 (Warnung nach dem Speichern bleibt beim Verbinden stehen) und der Rest von I1-N9
(Passwortdialog ohne Rückgängig-Verlauf). Das Code-Review dieses Nachtrags (Schulnote 2) fand
vier niedrige Punkte, die ebenfalls behoben sind: Schlüssel in Anführungszeichen oder mit `\`
(`"p:…"`, `\p:…`) werden erkannt, der Hinweis beim Import sagt, dass das Argument ohne Geheimnis
neu einzutragen ist, die Warnung nach dem Speichern bleibt sichtbar (Fenster wird dann nicht
minimiert), und der Statustext des Passworts ist gegen den Plan getestet. Die Tests beider
Reviews stecken in den regulären Tests. Keine Punkte offen.

Knöpfe der Liste und Status beim Verbinden (PR #2): bestanden mit 8.8 in Versuch 2. Behoben für
Versuch 2 (Versuch 1: 8.2): FR1-M1 (der zweite Klick eines Doppelklicks auf „Verbinden“ trennt
nicht, `kit::single_click`), FR1-M2 (die Labels der Karte sind nicht auswählbar, ein Doppelklick auf
den Namen verbindet), FR1-N1 (*Neu verbinden* prüft den Rechner erneut; der Beenden-Dialog nennt
Verbindungen in der Prüfung), FR1-N2 (`/port:` gilt für die Prüfung, ein eigenes `/v:` lässt sie
aus, ein eigener `/t:` muss genau passen) und FR1-N3 (Doku). Die zwei niedrigen Befunde aus Versuch
2 sind im PR des Auto-Updates (#3) behoben: FR2-N1 (ein Dreifachklick oder ein langsamer Doppelklick
auf „Verbinden“ trennt nicht mehr gleich wieder: `kit::single_click` verwirft auch Dreifachklicks,
die Doppelklickzeit kommt aus Windows, `platform::double_click_time`; beide Fälle stehen in den
Tests von `ui::kit`) und FR2-N2 (Kommentare zu `Launch::title` und `args::reach`, Umbrüche und der
ungültige `/port:` in `docs/architecture.md`). Die Tests aus Versuch 2 bauen Code nach, den die
regulären Tests abdecken; sie bleiben unter `review-tests/`. Keine Punkte offen.

Auto-Update und Signieren (PR #3): bestanden mit 8.7 in Versuch 1 (geprüft auf `fbae948`). Die
niedrigen Befunde sind danach mitgenommen worden: AU1-N1 (ETag nur für dieselbe laufende
Version), AU1-N2 (Tag genau `v<version>`), AU1-N3 (*Neu starten* nach einer Installation während
einer Verbindung), AU1-N5 (Größe genau wie im Release, 1 Byte bis 128 MiB), AU1-N6 (Kopfzeilen
mit Token in einem gelöschten Puffer ohne Kopien), AU1-N7 (ungenutzte Konstante mit falschem
Vault-Pfad entfernt), AU1-N8 (schon in `fbae948`), AU1-N9 (Dezimalkomma, Optionsknöpfe in der
Doku begründet, Speicher-Hosts genannt, Umbrüche), AU1-N10 (`sign.ps1` nimmt nur ein Zertifikat
mit einzigem Zweck Code-Signing und ohne CA-Recht; das README sagt, was der Vertrauensschritt
erlaubt und wie man ihn zurücknimmt), AU1-N11 (ein Release wird nur mit Zeitstempel signiert)
und AU1-N12 (nur die zwei Signatur-Secrets werden weitergereicht). Die Tests zu AU1-N1, AU1-N2
und AU1-N5 stecken in den regulären Tests; die vier Review-Tests bestehen jetzt alle. Bewusst
offen bleibt AU1-N4 zur Hälfte: `.new` wird zwischen Prüfung und Umbenennen nicht gesperrt (wer
in den Programmordner schreiben kann, kann auch `fenestra.exe` selbst ersetzen); das Umbenennen
wird jetzt wiederholt. Das Code-Review dieses Nachtrags (Schulnote 2) fand vier niedrige Punkte,
die ebenfalls behoben sind: `docs/releasing.md` nennt die Anforderungen an das Zertifikat und die
Zeitstempel-Pflicht für Releases, die Fehlermeldung von `sign.ps1 -RequireTimestamp` sagt, dass
das Signieren zweimal scheiterte, und zeigt die Ausgabe, die Entscheidung im Kopf der Liste nach
einer Installation ist als reine Funktion getestet (`ui::updates::offer`), und ein von Hand
gestarteter Testbuild signiert nur `dev`.

Vollbild-Knopf und Taskleiste (PR #4): bestanden mit 9.0 in Versuch 2 (geprüft auf `1eefdf1`;
Versuch 1 auf `afe2356`: 8.4). Für Versuch 2 behoben: VT1-M1 (das Sitzungsfenster heißt `<Name> - Fenestra`, Fenestra übergibt
den Titel als `/t:`, ein eigener `/t:` bleibt; `args::window_title`, Vergleich nur noch exakt),
VT1-M2 (FreeRDP startet über einen eigenen `CreateProcessW` mit `STARTF_TITLEISAPPID` und hat
Fenestras Kennung vom ersten Fenster an, `platform::spawn_as_fenestra`; nur die drei Pipe-Enden
werden geerbt), VT1-N1 (Versionsangabe „bis 3.32, ab 3.33 `ev.mod`“), VT1-N2 (`kit::single_click`
für die Knöpfe der Toolbar), VT1-N5 (Tastenfolge `platform::type_shortcut`, Symbolpuffer
`platform::icon_bits` und Befehlszeile `platform::command_line` als reine Funktionen mit Tests;
Start, Ende und Abbruch des Prozesses mit Tests unter Windows), VT1-N6 (bis zu drei Versuche, im
Protokoll nur der letzte Fehlschlag eines noch offenen Fensters) und VT1-N7 (alte Anheftung lösen,
AND-Maske aus dem Alphakanal, „150 ms“). VT1-N4 ist in `docs/architecture.md` begründet (eine
Kennung für Testbuilds und Releases). Offen bleibt VT1-N3 (Symbol als Ressource in der `.exe` für
angeheftete Knöpfe; braucht einen Ressourcen-Compiler im Build). Die Tests aus Versuch 1 stecken
in den regulären Tests (`args`, `platform`) und bestehen alle. Die niedrigen Befunde aus Versuch 2
sind danach mitgenommen worden: VT2-N1 (der Titel wird in einen Puffer gelesen, der zum erwarteten
Titel passt, `platform::title_capacity`, höchstens 32 768 Einheiten), VT2-N2 (es zählt der letzte
`/t:`/`/title:` wie bei FreeRDP; ist er leer, gewinnt Fenestras Titel) und VT2-N4 (Kommentar,
`TITLE_SUFFIX` privat). VT2-N3 (bis zu 150 ms FreeRDPs Symbol in der Vorschau eines neuen
Fensters) bleibt wie dokumentiert; ein WinEvent-Hook nur, falls es auf Windows auffällt. Die Tests
aus Versuch 2 stecken in den regulären Tests (`args`: Titel in allen Fällen und langer Name,
`platform`: Rundweg der Befehlszeile). Der Review-Test `a_long_name_still_fits_the_title_buffer`
setzt den alten festen Puffer von 255 Einheiten voraus und ist durch den angepassten Puffer
überholt; er schlägt deshalb weiter fehl und bleibt unverändert unter `review-tests/`. Das
Code-Review dieses Nachtrags (Schulnote 2) fand einen älteren Fehler und drei Kleinigkeiten, alle
behoben: Ein eigener Titel zählt nur genau als `/t:` oder `/title:` (FreeRDP unterscheidet
Groß- und Kleinschreibung; bei `/T:` oder `-t:` übergibt Fenestra seinen Titel), der Lesepuffer
hat eine Obergrenze, und die Tests aus Versuch 2 sind übernommen.

Monitor mit 64×64 gemessen: bestanden mit 8.7 in Versuch 2 (Versuch 1: 8.4). Behoben für Versuch 2: M1-M1 (das
Protokoll der Verbindung beginnt mit FreeRDP-Version, DPI je Monitor und der Entscheidung über
die Ausweichmessung, `platform::MonitorFallback`; das CHANGELOG nennt die Bedingungen), M1-N1
(Versionsgrenzen in `FREERDP_ENV` und `docs/architecture.md`: ab 3.24, bis 3.33 jedes
Vollbildfenster auch der Sitzung, ab 3.34 Breite oder Höhe unter 200), M1-N2 (die Variable nur,
wenn FreeRDP die Monitore misst, `args::measures_monitors`; dass die DPI nur beim Start gelesen
werden, steht in der Doku), M1-N3 (neutraler Name im Test) und M1-N4 (`is_probe_title` verlangt
genau `SdlWindow::query(<Zahl>)`, der Windows-Test prüft beide Fälle der Weitergabe, der
Doc-Kommentar von `spawn_as_fenestra` nennt die Ausnahme). Die drei Review-Tests stecken in den
regulären Tests (`platform`). Die drei niedrigen Befunde aus Versuch 2 sind danach mitgenommen
worden: M2-N1 (`args::measures_monitors`: `-f`, `-span` und `-workarea` schalten wie bei FreeRDP
ein, bei `multimon` zählt ein Wert vor dem Zeichen, `/app:` zählt mit), M2-N2 (Doku: FreeRDP misst
bei jedem Start, die Optionen entscheiden nur, ob die Messung in die geprüfte Liste geht;
`/app:` genannt) und M2-N3 (eine unlesbare DPI heißt im Protokoll „unbekannt“). Die Review-Tests
aus Versuch 2 stecken in den regulären Tests (`args`, `platform`). Offen bleibt die eigentliche
Ursache.

Aussehen Latinum Glas: nicht bestanden mit 8.4 in Versuch 2 (geprüft auf `02981f7`; Versuch 1
auf `5f671f7`: 8.1). Behoben für Versuch 2: LG1-M2 (Titelleiste in eigener Ebene über Dialogen,
Abdunklung nur der Seite, Test), LG1-M3 (keine unsichtbaren Tab-Stopps, Fensterknöpfe mit Namen,
Test), LG1-N1 (Symbol ohne Kachel, Test) und LG1-N5. Teilweise: LG1-M1 (Glas erst ab Build 22621
über `RtlGetVersion`, Weg ohne erweiterten Rahmen begründet, deckender Rückfall und Schalter;
der Nachweis unter Windows 11 22H2+ steht bis zum Testbuild aus), LG1-N2 (offen: „Release-Seite“
ohne Fläche, Papierkorb beim Laufwerk, Tönung der Leiste „Speichern …“, durchgestrichener Pin),
LG1-N3 (Doku sagt „offen“, Entscheidung des Auftraggebers fehlt) und LG1-N4 (Tests für Doppelklick,
Ziehen, Min/Max, maximiert und die Bausteine fehlen). Offen für Versuch 3: LG2-M1 (die Ecken der
Ziehkanten verlieren gegen die Kanten; an den äußersten Pixeln einer Ecke zieht das Fenster nur in
einer Richtung), LG2-N1 (Einstellungszeilen 36 statt mindestens 40, Menüeinträge 32 statt 28
auseinander), LG2-N2 (Knopftext 12 links, 16 rechts), LG2-N3 (Test für `acrylic_supported`,
Prüfpunkt Glas im Testbuild) und LG2-N4 (Doku `icons::paint_app`, ungenutztes `MARK_SIZE`).
Review-Tests: `review-tests/latinum-glas_attempt_2.rs` (beide bestehen; dazu die Sonden für die
privaten Module). `review-tests/latinum-glas_attempt_1.rs` baut nicht mehr, weil
`icons::paint_app` umbenannt ist; sein Inhalt steckt in den regulären Tests (`icons`, `chrome`).
