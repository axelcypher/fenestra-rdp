# Review: Auto-Update, Versuch 1

| | |
|---|---|
| Thema | Auto-Update |
| Versuch | 1 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-02 |
| Geprüfter Commit | PR #3, Endstand `fbae948`: `a858498` („Auto-Update nach dem Latinum-Konzept“, Basis `aba629f`, 21 Dateien), `09a6de0` („Signieren mit dem Latinum-Zertifikat“, Diff `a858498..09a6de0`) und `fbae948` („Restpunkte aus Review Versuch 2“); die Merges von `dev` dazwischen nicht |
| Ergebnis | **8.7 – bestanden** (bestanden ab 8.5) |

Gelesen: CLAUDE.md, docs/reviews/README.md, docs/reviews/initial-attempt-2.md (Vorbild), das
Latinum-Konzept `auto-update/konzept.md` (Stand 28.11.2026), der Diff `aba629f..a858498`, der
Diff `a858498..09a6de0` (`packaging/sign.ps1` vollständig, Schritt *Sign* in `package.yml`,
`secrets: inherit` in `testbuild.yml`/`release.yml`, README „Signatur“, `docs/releasing.md`
„Signieren“) und `git show fbae948` (dazu `docs/reviews/fix-list-connect-attempt-2.md` für
FR2-N1/N2).
Vollständig gelesen: `src/update/mod.rs`, `http.rs`, `replace.rs`, `updater.rs`, beide
Testdateien, `src/platform/http.rs`, `src/ui/updates.rs`; in den betroffenen Teilen:
`src/ui/mod.rs`, `src/credentials.rs`, `src/config.rs`, `src/platform/mod.rs`,
`src/platform/windows.rs`, `.github/workflows/package.yml` und `release.yml` (lädt `dist/*` mit
`fail_on_unmatched_files` hoch, die `.exe` kommt also ins Release). Die Windows-Teile (WinHTTP,
`ShellExecuteW`, Austausch einer laufenden `.exe`) sind nur gelesen und kompiliert, nicht
ausgeführt. PowerShell kann hier nicht laufen: `sign.ps1` und der Schritt *Sign* sind nur
gelesen. Dass `packaging/latinum-codesign.cer` und die Secrets noch fehlen, ist bekannt und
kein Befund; beurteilt ist die Logik dafür.

## Prüfbefehle

Auf dem Endstand `fbae948` (auf `a858498` mit demselben Ergebnis, dort 112 Tests):

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 117 Tests bestanden, 0 fehlgeschlagen |

Eigene Tests: `review-tests/auto-update_attempt_1.rs` (nicht eingebunden; zum Ausführen nach
`tests/auto_update_attempt_1.rs` kopieren, dann `cargo test --test auto_update_attempt_1`).
4 Tests: zwei schlagen auf `a858498` und `fbae948` fehl und belegen AU1-N1 und AU1-N2; zwei bestehen
und belegen, dass ein nicht entfernbares `.old` nichts verändert und dass ein Token auch bei
Großschreibung des Hosts nicht an einen anderen Host geht.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Clippy sauber), jeder neue
`unsafe`-Block hat einen `// SAFETY:`-Kommentar (`platform/http.rs`, `platform/windows.rs`,
`credentials.rs`), das Token ist ein `Secret` hinter `Token` mit geschwärztem `Debug`, keine
internen Adressen, keine Modellnamen.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.5 | 2.550 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 9.0 | 1.800 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 9.0 | 1.350 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.7** |

Rechnung: 0.30 · 8.5 + 0.20 · 9.0 + 0.15 · 9.0 + 0.15 · 8.5 + 0.10 · 8.5 + 0.10 · 8.5
= 2.55 + 1.80 + 1.35 + 1.275 + 0.85 + 0.85 = 8.675 ≈ 8.7.

**Begründung in Kürze.** Das Konzept ist vollständig und sorgfältig umgesetzt, die Abweichung
(Austausch von `fenestra.exe` statt Installer) ist begründet und sauber gebaut. Die
Sicherheitsschwerpunkte halten: Das Token geht nur an `api.github.com` (geprüft in
`request_headers` gegen denselben zerlegten Host, mit dem WinHTTP verbindet), WinHTTP folgt
keinen Weiterleitungen (`WINHTTP_DISABLE_REDIRECTS`), der Updater folgt genau einer Weiterleitung
und nur zu den drei Speicher-Hosts über HTTPS/443 ohne Token; Größe und SHA-256 werden vor dem
Schreiben geprüft und die geschriebene Datei noch einmal; ein Release aus `update.json` zählt nur
mit `is_genuine`, und die Prüfsummendatei bindet die Asset-Nummern an den Programmnamen.
`ShellExecuteW` öffnet nur Release-Seiten. Der Updater-Thread hält die Status-Sperre nie während
Netz- oder Dateizugriffen und ruft den Repaint außerhalb der Sperre; die Oberfläche liest nur
Kopien des Status und blockiert nicht (Anmeldeinformationen und Netz laufen im Updater-Thread).
SemVer-Vergleich, Kanalwahl, Zeitplan mit wachsender Wartezeit, ETag/304 und die Texte zu
401/403/404/429 sind getestet. Gefunden habe ich nur niedrige Punkte: ein ETag, das nicht an die
laufende Version gebunden ist (AU1-N1), eine Unstimmigkeit beim Tag `vv…` (AU1-N2), ein
angebotenes Update nach „gilt ab dem nächsten Start“ (AU1-N3) und Politur. Das Signieren ist
sorgfältig gebaut (Fingerabdruck gegen die `.cer`, Release scheitert ohne passende Signatur, PFX
im Temp-Ordner mit `finally` gelöscht, Passwort aus der Ausgabe geschwärzt, signiert vor Zip und
Prüfsummen); offen sind dort nur niedrige Punkte zur Tragweite des Vertrauensschritts und zu den
Secrets (AU1-N10 bis AU1-N12). `fbae948` behebt FR2-N1/N2 mit Tests und nebenbei AU1-N8.
Vorschlag für die
Schulnote im Pull Request: **2 (gut)**: durchdacht und sicher, kleine Lücken in Randfällen.

## Status früherer Befunde

Erster Versuch zu diesem Thema; keine früheren Befunde.

## Weitere Commits im PR

* **`09a6de0` Signieren:** Ohne Secret wird `LATINUM_SIGN_PFX` nicht gesetzt und
  `-PropertiesFile ''` schaltet die Datei des Runner-Nutzers ab, `sign.ps1` gibt dann nichts
  zurück: Testbuild warnt, Release (`channel: release`) bricht mit „…fehlt“ ab; ebenso, wenn die
  `.cer` fehlt oder der Fingerabdruck nicht passt (`package.yml:68-100`). `sign.ps1` schreibt nur
  den Fingerabdruck in die Pipeline (sonst `Write-Host`), prüft privaten Schlüssel, Zweck
  Code-Signing und Ablauf, signiert SHA-256 mit RFC-3161-Zeitstempel und prüft danach mit
  `Get-AuthenticodeSignature` genau diesen Fingerabdruck. *Sign* läuft vor *Pack*, Zip, `.exe`
  und `SHA256SUMS.txt` enthalten also dieselbe signierte Datei; das Update in Fenestra bleibt
  unverändert gültig. Die `.cer` kommt nur ins Zip, wenn sie existiert. Der Testbuild läuft nur
  bei Push auf `dev` oder von Hand, Secrets erreichen also keine fremden Pull Requests.
* **`fbae948` FR2-N1/N2:** `kit::single_click` verwirft auch Dreifachklicks, die Doppelklickzeit
  kommt aus `GetDoubleClickTime` (`platform/windows.rs:324-329`, Fallback `None`) und wird in
  `App::new` als `max_double_click_delay` gesetzt; Tests decken 3 und 4 Klicks sowie einen
  langsamen Doppelklick mit und ohne Windows-Zeit ab (`ui/kit.rs`, bestehen). Doku zu
  `Launch::title`, `args::reach` und ungültigem `/port:` ergänzt. Ohne Befund bis auf zwei lange
  Zeilen (AU1-N9).

## Geprüft und ohne Befund

* **Token:** wird bei jeder Prüfung neu gelesen (`LocalSystem::token`), UTF-16LE zuerst, dann
  UTF-8; eine UTF-8-Zeichenfolge kann nicht als druckbares UTF-16 durchgehen. Es steht nicht in
  `update.json` (Test vorhanden), nicht in Fehlertexten und nicht im `Debug` von `HttpRequest`
  oder `Updater`. Kopfzeilen mit Steuerzeichen (ETag mit Zeilenumbruch) werden abgelehnt.
* **URL-Prüfung:** `parse_https_url` lehnt Benutzernamen, Fragmente, Leer- und Steuerzeichen und
  IPv6-Klammern ab, vergleicht Hosts klein geschrieben und exakt (`…githubusercontent.com.evil`,
  `…githubusercontent.com.` und Port 8443 werden abgelehnt). WinHTTP bekommt dieselben Teile,
  es gibt also keinen Unterschied zwischen Prüfen und Verbinden.
* **WinHTTP:** Handles schließen in umgekehrter Reihenfolge (Request vor Connection, Session
  getrennt), nach einem Fehler wird die Session verworfen. Zeitlimits je Schritt 30 s, Frist
  zwischen den Schritten geprüft; `Content-Length` über der Grenze bricht vor dem Lesen ab, sonst
  beim Lesen. Fehlertexte von WinHTTP kommen aus `winhttp.dll`.
* **Austausch:** `.new` mit `create_new`, `sync_all`, erneute Prüfsumme, `.old` entfernen,
  umbenennen, bei Fehler zurück; ein nicht entfernbares `.old` (vorige Version läuft noch) ändert
  nichts (Review-Test). Alle Namen im selben Ordner, also ein Laufwerk. Das neue Programm
  räumt `.old` bis zu 30 s lang auf.
* **Laufende Verbindungen:** *Installieren* ist gesperrt, solange Verbindungen offen sind; beginnt
  eine während des Downloads, startet Fenestra nicht neu (siehe aber AU1-N3).
* **Zeitplan:** erste Prüfung 60 s nach dem Start, dann `interval-hours` (auf 1–720 begrenzt),
  nach Fehlern 5 min, verdoppelt bis zum Intervall; eine Uhr, die zurückgestellt wurde, löst eine
  Prüfung aus; eine fehlgeschlagene Prüfung von Hand verschiebt die reguläre nicht. *Jetzt prüfen*
  geht auch bei ausgeschalteter Suche. Kanalwechsel verwirft ETag und letzte Prüfung.
* **Workflow:** `SHA256SUMS.txt` nennt Zip und `.exe` im `sha256sum`-Format (CRLF wird beim Lesen
  getrimmt), der Name `Fenestra-<v>-windows-x64.exe` passt zu `program_name`.

## Neue Befunde

### AU1-N1 – Niedrig – Das ETag ist nicht an die laufende Version gebunden

`src/update/updater.rs:150-152`, `:381`, `:400`

`update.json` liegt im gemeinsamen Datenordner (`%APPDATA%\Fenestra`), gilt also für jede Kopie
von Fenestra des Nutzers. Gespeichert wird das ETag nur mit dem Kanal. Bei 304 nimmt `fetch` das
gespeicherte Release, gefiltert auf die laufende Version; die Auswahl hing aber auch von der
Version ab, für die die Liste damals ausgewertet wurde.

Fehlerszenario: Eine Kopie auf 0.2.0 prüft, findet nichts Neueres und speichert ETag `e1` mit
`release: null`. Danach startet eine ältere Kopie auf 0.1.0 (etwa aus einem zweiten Zip): Sie
schickt `If-None-Match: e1`, bekommt 304 und meldet „Aktuell“, obwohl 0.2.0 neuer ist, bis sich
die Release-Liste ändert. Ebenso nach einem Downgrade. Belegt durch
`an_etag_is_only_reused_for_the_same_running_version` (schlägt fehl).

Vorschlag: Neben `etag_channel` die Version speichern, für die ausgewählt wurde, und das ETag nur
bei gleicher Version senden.

### AU1-N2 – Niedrig – Ein Tag `vv0.2.0` wird angeboten, aber nach dem Neustart verworfen

`src/update/mod.rs:99`, `:367-368`, `:289-291`

`select_release` entfernt ein `v`, `Version::parse` ein zweites. Ein Release mit dem Tag
`vv0.2.0` (und passenden Dateien unter diesem Tag) wird deshalb als 0.2.0 angeboten;
`is_genuine` verlangt `tag == "v" + version` und verwirft dasselbe Release beim nächsten Start,
danach liefert der 304-Weg nichts mehr. Kein Sicherheitsproblem (nur wer Releases anlegen darf,
kann so ein Tag setzen), aber Auswahl und `is_genuine` sollten dieselbe Regel haben. Belegt durch
`a_tag_with_two_vs_is_not_offered` (schlägt fehl).

Vorschlag: in `select_release` zusätzlich `r.tag_name == format!("v{version}")` verlangen (oder
das ausgewählte Release mit `is_genuine` prüfen).

### AU1-N3 – Niedrig – Nach „gilt ab dem nächsten Start“ bleibt das Update angeboten

`src/ui/updates.rs:296-306`, `src/update/updater.rs:452-455`, `src/update/replace.rs:247-253`

Beginnt während des Downloads eine Verbindung, meldet die Oberfläche „Fenestra X ist installiert
und gilt ab dem nächsten Start“, nimmt `restart` aber schon weg. Knopf *Update X* und Dialog
*Installieren* bleiben. Trennt der Nutzer die Verbindung und klickt erneut, lädt Fenestra
dieselbe Version noch einmal und scheitert unter Windows an `.old` (das laufende Programm) mit
„Läuft die vorige Version noch?“. Einen Weg, jetzt neu zu starten, gibt es nicht.

Vorschlag: Nach dem Austausch einen Zustand „installiert, Neustart ausstehend“ halten und im
Dialog *Jetzt neu starten* statt *Installieren* anbieten (sobald keine Verbindung mehr offen ist).

### AU1-N4 – Niedrig – Zwischen Prüfung und Umbenennen ist `.new` nicht gesperrt

`src/update/replace.rs:230-257`

Die Datei wird geschrieben, geschlossen, neu gelesen und geprüft, danach umbenannt. In der Zeit
dazwischen kann ein anderes Programm sie ändern; das Konzept verlangt für den Installer, die
Datei bis zum Ende ohne Schreib-/Lösch-Freigabe geöffnet zu halten. Eine Rechtegrenze wird
nicht überschritten (wer in den Ordner schreiben darf, kann auch `fenestra.exe` ersetzen), daher
niedrig. Dazu: Schlägt das letzte Umbenennen vorübergehend fehl (etwa weil ein Virenscanner die
neue Datei gerade geöffnet hat), wird zwar sauber zurückgenommen, die Meldung sagt aber „kann in …
nicht schreiben“, und es gibt keinen zweiten Versuch.

Vorschlag: Prüfen über einen offenen Handle (ohne `FILE_SHARE_WRITE`, mit `FILE_SHARE_DELETE`,
damit das Umbenennen geht) und ihn bis nach dem Umbenennen halten; Umbenennen bei
Zugriffsverletzung kurz wiederholen.

### AU1-N5 – Niedrig – Größenprüfung entfällt bei Größe 0, Grenze ist nicht die gemeldete Größe

`src/update/updater.rs:511`, `:519`

Meldet das Release `size: 0` (oder fehlt das Feld), wird die Größe nicht geprüft; geschützt ist
der Download dann nur durch die Prüfsumme. Außerdem liest der Client bis 128 MiB, auch wenn
GitHub eine viel kleinere Datei nennt. Vorschlag: Releases ohne Größe nicht anbieten und
`max_size` auf die gemeldete Größe setzen.

### AU1-N6 – Niedrig – Kopien des Tokens werden nicht gelöscht

`src/update/http.rs:108-116`, `:131`

`request_headers` baut `format!("Bearer {}", …)` als temporären `String`, der ohne Löschen
freigegeben wird, und `headers` wächst mit `push_str`, wobei beim Vergrößern alte Puffer ohne
Löschen freigegeben werden. Erst das fertige Ergebnis landet in `Zeroizing`. Vorschlag: den Puffer
vorab mit ausreichender Kapazität anlegen und direkt in `Zeroizing<String>` schreiben, ohne
temporäres `format!`.

### AU1-N7 – Niedrig – `CREDENTIAL_SOURCE` ist ungenutzt und widerspricht Konzept und Castellan

`src/update/mod.rs:52-53`

Die Konstante nennt `apps/extern/github/latinum-releases-read#TOKEN`; Konzept und Castellan
(`docs/protocol.md`, `SECURITY.md` dort) nutzen `kv/latinum/github-releases`, Feld `token`.
Sie wird nirgends verwendet. Vorschlag: entfernen oder an den tatsächlichen Pfad angleichen.

### AU1-N8 – Niedrig – Doc-Kommentar und `#[allow]` hängen an der falschen Funktion (in `fbae948` behoben)

`src/platform/mod.rs:152-157` (Stand `a858498`)

`open_url` wurde zwischen `/// Elsewhere the error goes to stderr.` mit
`#[allow(clippy::print_stderr)]` und `error_box` eingefügt. Beide gehören jetzt zu `open_url`;
`error_box` hat keinen Kommentar mehr (Clippy schweigt nur, weil `print_stderr` nicht aktiv ist).
**Im Endstand behoben:** `fbae948` setzt Kommentar und Attribut wieder an `error_box`
(`src/platform/mod.rs:165-167`).

### AU1-N9 – Niedrig – Kleinigkeiten in Oberfläche und Doku

* `src/ui/updates.rs:63-69`: rechnet in MiB, zeigt „MB“ und einen Dezimalpunkt („Lädt 3.0 von
  12.0 MB“); im Deutschen „3,0“.
* `src/ui/updates.rs:142-157`: Das Konzept sieht die Schnellwahl als drei Karten vor, umgesetzt
  sind drei Optionsknöpfe; die Abweichung steht nicht in `docs/architecture.md`.
* `docs/architecture.md` (Abschnitt Updates, „Laden erst nach Bestätigung“): „`*.githubusercontent.com`“
  klingt nach allen Unterdomänen; zugelassen sind genau drei Hosts (`STORAGE_HOSTS`).
* `src/args.rs:63` und `docs/architecture.md:54` (aus `fbae948`, das „Umbrüche“ verspricht):
  je eine Zeile weit über der sonst eingehaltenen Breite von 100 Zeichen.

### AU1-N10 – Niedrig – Der Vertrauensschritt sagt nicht, was er erlaubt

`README.md:39-52`, `docs/releasing.md:25-42`, `packaging/sign.ps1:151`

Das README lässt das selbst ausgestellte Zertifikat als Administrator in
`LocalMachine\Root` und `TrustedPublisher` eintragen. Damit vertraut der PC allem, was mit dem
privaten Schlüssel signiert ist; der liegt laut `docs/releasing.md` auf helen und als Secret in
fünf Repositorys. Das ist eine Entscheidung für Latinum, aber README und Doku sagen weder das
noch, dass das Zertifikat nur den Zweck Code-Signing tragen und kein CA-Zertifikat sein darf
(Basic Constraints `CA=false`), damit es in `Root` nicht auch TLS-Zertifikate ausstellen kann.
`sign.ps1:151` lässt außerdem ein Zertifikat ganz ohne EKU durch. Vorschlag: im README einen Satz
zur Tragweite, in `docs/releasing.md` die Anforderungen an das Zertifikat (EKU nur
`1.3.6.1.5.5.7.3.3`, kein CA) und in `sign.ps1` eine fehlende EKU ablehnen.

### AU1-N11 – Niedrig – Ein Release kann ohne Zeitstempel signiert werden

`packaging/sign.ps1:168-171`, `.github/workflows/package.yml:68-100`

Antwortet der Zeitstempeldienst zweimal nicht, signiert `sign.ps1` ohne Zeitstempel und warnt
nur, auch im Kanal `release`. Die Signatur eines veröffentlichten Releases wird dann mit dem
Ablauf des Zertifikats ungültig. Dokumentiert, daher niedrig. Vorschlag: im Kanal `release`
ohne Zeitstempel abbrechen (der Lauf lässt sich wiederholen). Das Passwort auf der Befehlszeile
von signtool (`/p`) ist ebenfalls dokumentiert und auf dem eigenen Runner hingenommen.

### AU1-N12 – Niedrig – `secrets: inherit` gibt alle Secrets an den Paket-Workflow

`.github/workflows/testbuild.yml:23`, `.github/workflows/release.yml:45`

`package.yml` braucht zwei Secrets, bekommt aber alle des Repositorys. Dazu signiert ein von
Hand gestarteter Testbuild jeden beliebigen Branch mit dem Latinum-Zertifikat. Bei einem Repo
mit einem Auftraggeber kaum ein Risiko. Vorschlag: in `package.yml` unter `workflow_call` die
beiden Secrets deklarieren und in den Aufrufern ausdrücklich übergeben.

## Was für 8.5 fehlt

Keine Punkte offen.

Empfohlen, ohne Einfluss auf das Bestehen: AU1-N1 und AU1-N2 sind mit wenigen Zeilen zu beheben,
AU1-N3 verbessert den einzigen Weg, auf dem der Nutzer eine verwirrende Meldung sieht; AU1-N10
klärt die Tragweite des Vertrauensschritts, bevor das Zertifikat angelegt wird. Die Tests
aus `review-tests/auto-update_attempt_1.rs` gehören nach der Behebung in die regulären Suites.
