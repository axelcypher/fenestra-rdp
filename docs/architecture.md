# Aufbau

Fenestra ist ein Programm (`fenestra.exe`, eine Bibliothek `src/lib.rs` plus `src/main.rs`).
Alles außer `ui` und `platform` ist Logik ohne Fenster und wird mit `cargo test` auch unter
Linux geprüft.

| Modul | Zweck |
|---|---|
| `config` | Die Datei `%APPDATA%\Fenestra\config.toml`: Profile, Anzeige, lokale Geräte. Schlüssel mit Bindestrich wie bei Tessera; unbekannte Schlüssel werden ignoriert, eine kaputte Datei ist ein Fehler (dann speichert Fenestra nichts). Geschrieben wird über eine temporäre Datei und Umbenennen. |
| `validate` | Prüft ein Profil vor dem Speichern und Verbinden (Name eindeutig, Rechner ohne Leerzeichen, kein `/p:` in den weiteren Argumenten usw.). |
| `args` | Macht aus einem Profil die Argumente für FreeRDP, die Zeilen für die Standardeingabe und die Vorschau ohne Passwort. |
| `import` | Liest eine Zeile aus einer `.bat` (cmd-Anführungszeichen, `^`) in ein Profil. |
| `secret` | `Secret`: ein Passwort, das beim Verwerfen überschrieben wird und in `Debug` nie erscheint. |
| `credentials` | Die Anmeldeinformationsverwaltung (`CredReadW`/`CredWriteW`/`CredDeleteW`), Ziel `fenestra/<benutzer>@<rechner>`; unter Linux ein Speicher im Arbeitsspeicher für Tests. |
| `freerdp` | Findet `freerdp-sdl3.exe`, liest Version und Monitorliste (`/version`, `/list:monitor`), immer ohne Konsolenfenster. |
| `monitors` | Liest die Ausgabe von `/list:monitor`. |
| `exit_code` | Beschreibt FreeRDPs Exitcodes in Klartext (aus `client/SDL/SDL3/sdl_utils.hpp`). |
| `session` | Startet FreeRDP und überwacht eine Verbindung in einem eigenen Thread (Wächter). |
| `update` | Updates von GitHub (siehe „Updates“): Versionen und Releases (`mod.rs`), Anfragen und Token (`http`), Austausch des Programms (`replace`), Zeitplan und Zustand im eigenen Thread (`updater`). Ohne Fenster und ohne Netz testbar. |
| `platform` | Die Fensteraufrufe von Win32 (Sitzungsfenster finden, Toolbar platzieren, Tastenkürzel senden, Release-Seite öffnen) und der HTTP-Client für Updates (WinHTTP, `http.rs`); unter Linux leere Stellvertreter. |
| `ui` | Hauptfenster (Liste, Einstellungen, Import, Allgemein, Dialoge), Toolbar, Updates (`updates`), Design (`theme`, `kit`). |

## Verbinden

1. `ui::App::connect` prüft das Profil und FreeRDP (Version ≥ 3) und bestimmt die Quelle des
   Passworts: gespeichert (Ziel in der Anmeldeinformationsverwaltung), einmal eingegeben oder
   keins (*Jedes Mal fragen*). Fehlt ein gespeichertes Passwort, fragt Fenestra einmal danach.
2. `session::Session::start` startet den Wächter. Der prüft vor jedem Start von FreeRDP (auch
   bei *Neu verbinden*), ob der Rechner auf seinem Port antwortet (`session::reachable`, TCP,
   5 Sekunden je Adresse; Zustand *Prüft, ob der Rechner antwortet*; *Trennen* bricht sofort
   ab). Antwortet er nicht, endet die Verbindung mit einer klaren Meldung (unbekannter Name,
   abgelehnt, keine Antwort), und FreeRDP startet gar nicht. Ein `/port:` in den weiteren
   Argumenten gilt für die Prüfung; ausgelassen wird sie, wenn die weiteren Argumente ein
   Gateway, einen Proxy, `/vmconnect`, ein eigenes `/v:` oder einen ungültigen `/port:` nennen
   (`args::reach`); dann merkt FreeRDP selbst, ob der Rechner antwortet. Danach startet der
   Wächter FreeRDP mit genau einem Argument, `/args-from:stdin`, und schreibt die Argumente
   zeilenweise in die Standardeingabe; das Passwort steht dort als
   `/p:` hinter Benutzer und Domäne. Danach wird die Standardeingabe geschlossen. Das Passwort
   erscheint so nie in einer Befehlszeile, die andere Prozesse lesen können.
3. Die Zeilen entstehen in einer Funktion (`Payload`), die das Passwort erst beim Start aus der
   Anmeldeinformationsverwaltung liest; *Neu verbinden* ruft sie erneut auf. Alle Zwischenwerte
   von Fenestra werden nach Gebrauch überschrieben (`zeroize`); zu den Grenzen bei
   Passwortfeldern siehe *Passwortfelder ohne Rückgängig* unten.
4. Die Ausgabe von FreeRDP landet (mit unkenntlich gemachten Passwörtern) in einem Protokoll von
   200 Zeilen, das Fenestra beim Fehlschlag unter *Details* zeigt.

## Wächter und Toolbar

Der Wächter (`session::Watcher`) läuft alle 150 ms: Er wartet auf das Ende des Prozesses, sucht das
Sitzungsfenster, führt die Wünsche der Toolbar aus und legt die Toolbar oben mittig über die
Sitzung. Sitzungsfenster ist nur ein Fenster des Prozesses mit genau dem Titel der Sitzung
(`args::window_title`, `platform::is_session_title`); bei mehreren das größte. Der Titel ist der
`/t:` aus den weiteren Argumenten oder sonst `<Name> - Fenestra`, den Fenestra selbst als `/t:`
übergibt: FreeRDPs eigener Titel `FreeRDP: <Rechner>` stünde in der Vorschau der Taskleiste, in
Alt+Tab und in der Titelleiste der Sitzung im Fenster. Der SDL-Client öffnet es erst, wenn die
Verbindung steht (`postConnect`). Seine Dialoge (Verbinden, Fehler, Zertifikat) haben andere Titel
und zählen nie, auch wenn sie auf einem skalierten Bildschirm groß sind; bis zum Sitzungsfenster
gilt die Verbindung als *verbindet*. Erst dann minimiert Fenestra das Hauptfenster (*Nach dem
Verbinden minimieren*, `Event::Connected`), damit eine fehlschlagende Verbindung es nicht versteckt.
Die Toolbar wird versteckt, wenn die Sitzung nicht im Vordergrund oder minimiert ist, und jede
Sekunde wieder nach oben geholt. Trennen schickt `WM_CLOSE` (FreeRDP trennt sauber); nach 5 Sekunden
ohne Ende wird der Prozess beendet.

Die Toolbar ist ein eigenes egui-Fenster (deferred viewport), damit sie auch gezeichnet wird,
während das Hauptfenster minimiert ist. Sie sucht ihr eigenes Fenster im UI-Thread an ihrem
eindeutigen Titel (`Fenestra Toolbar <n>`), gibt ihm dort `WS_EX_NOACTIVATE`, damit ein Klick der
Sitzung nicht die Tastatur nimmt, und meldet es dem Wächter (`Control::set_toolbar_window`).

**Keine Verklemmung zwischen Wächter und UI-Thread:** Der Wächter hält den gemeinsamen Zustand
(`Mutex<State>`) nie während eines Fensteraufrufs; er kopiert die Handles und lässt die Sperre
vorher los. Fensteraufrufe des Wächters auf Fenster anderer Threads warten nicht auf deren
Nachrichtenschleife (`ShowWindowAsync`, `SWP_ASYNCWINDOWPOS`, Titel über
`InternalGetWindowText`). Sonst könnte der UI-Thread, der beim Zeichnen der Toolbar die Sperre
braucht, und der Wächter, der auf eine Antwort des UI-Threads wartet, einander blockieren.

**Tastenkürzel:** Vollbild und Fangen sendet die Toolbar als FreeRDPs Tastenkürzel (rechte
Umschalttaste + Enter bzw. G, Scancodes, `platform::send_shortcut`), in einem eigenen Thread und
mit 50 ms Pause zwischen den vier Tastenereignissen (`KEY_GAP`, Reihenfolge in
`platform::type_shortcut`). Der SDL-Client liest die Umschalttaste bis FreeRDP 3.32 mit
`SDL_GetModState()`, also nach allen schon eingereihten Ereignissen: In einem Zug gesendet war sie
beim Enter schon wieder los, und das Kürzel kam als normale Tasten in der Sitzung an. Ab 3.33
liest er die Modifikatoren des Tastenereignisses; die Pausen schaden dort nicht. Gesendet wird nur, solange ein Fenster des FreeRDP-Prozesses im
Vordergrund ist (bis zu 400 ms nach `SetForegroundWindow`), damit die Tasten nie in einem anderen
Programm landen; eine einmal gedrückte Umschalttaste wird immer wieder losgelassen. Die Knöpfe
der Toolbar zählen nur einfache Klicks (`kit::single_click`), damit der zweite Klick eines
Doppelklicks nicht zurückschaltet; ein Klick während des Sendens wird ignoriert, ein Fehlschlag
steht im Protokoll.

**Taskleiste:** Fenestra nimmt beim Start die Kennung `Latinum.Fenestra`
(`SetCurrentProcessExplicitAppUserModelID`, `platform::APP_ID`) und gibt sie dem FreeRDP-Prozess
schon beim Start mit (`freerdp::start` → `platform::spawn_as_fenestra`: eigener `CreateProcessW`
mit `STARTF_TITLEISAPPID` und der Kennung in `lpTitle`, was `std::process::Command` nicht kann).
Jedes Fenster von FreeRDP (Verbindungsdialog, Sitzung, ein Fenster je Monitor, Zertifikats- und
Anmeldedialog) liegt so vom ersten Augenblick an unter Fenestras Taskleistenknopf; einen eigenen
Knopf von FreeRDP gibt es nie. Geerbt werden nur die drei Pipe-Enden
(`PROC_THREAD_ATTRIBUTE_HANDLE_LIST`), damit FreeRDP nie die Pipe einer gleichzeitigen Abfrage
(`/version`) offen hält. Sobald der Wächter ein Fenster sieht, bekommt es außerdem Fenestras
Symbol (`WM_SETICON`) und als Fenster-Eigenschaften die Kennung und `RelaunchCommand` auf
`fenestra.exe` (`platform::adopt_window`, `SHGetPropertyStoreForWindow`; bis zu drei Versuche, im
Protokoll nur der letzte Fehlschlag eines noch offenen Fensters). Bis dahin, höchstens 150 ms,
zeigt die Vorschau dieses Fensters noch FreeRDPs Symbol. Angeheftet startet ein Sitzungsfenster
Fenestra. Die Eigenschaften werden beim Schließen nicht entfernt (Microsoft empfiehlt es, um sie
freizugeben): FreeRDP schließt seine Fenster selbst, und vorher entfernt würde das Fenster aus
Fenestras Gruppe fallen; übrig bleiben einige Bytes je Fenster.

**Monitore messen:** Unter Windows misst der SDL-Client (ab 3.23) bei jedem Start jeden Monitor
mit einem kleinen Fenster (`SdlWindow::query(<Monitor>)`, 64×64 Pixel), das auf dem Monitor
Vollbild wird; dessen Größe gilt als die des Monitors. Für `/f`, `/multimon` (auch über `/span`),
`/workarea` und `/app:` (RemoteApp, nimmt die Arbeitsfläche) geht diese Messung in die
Monitorliste, die FreeRDP vor dem Verbinden prüft. Bleibt das Fenster dann bei 64×64, bricht die
Verbindung vor dem Start ab („virtual desktop width must be 200 <= 64“). Zwei Vorkehrungen:

* Fenestra startet FreeRDP dann mit `FREERDP_WLROOTS_HACK=1` (`platform::FREERDP_ENV`, eigener
  Umgebungsblock in `spawn_as_fenestra`). Damit nimmt der Client die Größe des Monitors vom
  System, ab 3.24: bis 3.33 für jedes Fenster, das SDL als Vollbild führt, auch die
  Sitzungsfenster bei `/f` (unter Windows gilt ein Fenster schon nach dem Versuch als Vollbild,
  ein hängengebliebenes Messfenster also auch); ab 3.34 für jedes Fenster, das schmaler oder
  niedriger als 200 Pixel ist. Der Name stammt von den Wayland-Compositors, für die der Ausweg
  zuerst gebaut wurde; gelesen wird die Variable auf jedem System. Die Entscheidung fällt bei
  jedem Start (`platform::MonitorFallback::decide`):
  * nur, wenn FreeRDP die Messung verwendet (`args::measures_monitors`: `/f`, `/multimon`,
    `/span`, `/workarea`, `/app:`, oder eine Datei bzw. `/args-from:`, die alles enthalten kann;
    `-f` schaltet bei FreeRDP wie `/f` ein). Im Fenstermodus nicht: Dort würde ab 3.34 ein
    Sitzungsfenster unter 200 Pixeln mit der Größe des Monitors gerechnet und mit
    `/dynamic-resolution` so an den Server gemeldet;
  * nicht, wenn die Umgebung des Nutzers die Variable schon setzt (`0` schaltet sie ab);
  * nur, wenn alle Monitore mit 100 % laufen (`platform::fallback_is_exact`, effektive DPI je
    Monitor über `GetDpiForMonitor`, `platform::monitor_dpis`): Der Client rechnet die Größe des
    Monitors mal dessen Skalierung, unter Windows liefert SDL sie aber schon in Pixeln. Bei 150 %
    würde ein Monitor mit 2560×1440 als 3840×2160 gelten, bis 3.33 auch bei jeder gelungenen
    Vollbild-Sitzung. Die DPI werden beim Start gelesen; stellt der Nutzer die Skalierung während
    der Sitzung um, gilt die Entscheidung bis zum nächsten Start weiter.

  Fenestras Protokoll der Verbindung beginnt mit einer Zeile dazu, etwa „Monitore messen:
  FreeRDP 3.34.1, DPI der Monitore: 96, 96, Ausweichmessung an (FREERDP_WLROOTS_HACK=1).“ Bricht
  eine Verbindung trotzdem mit 64×64 ab, zeigt sie, ob die Ausweichmessung aus war (Skalierung,
  eigener Wert), FreeRDP sie nicht kennt (vor 3.24) oder die Ursache woanders liegt.
* Der Wächter lässt diese Messfenster in Ruhe (`platform::is_probe_title`: genau
  `SdlWindow::query(<Zahl>)`): Er gibt ihnen weder Symbol noch Kennung und minimiert sie nicht mit
  der Sitzung (auch beim erneuten Messen, wenn während der Sitzung ein Monitor dazukommt).

Warum das Messfenster auf einem Rechner nicht Vollbild wird, ist offen; es trat zuerst am
08.12.2026 auf einem zweiten Rechner mit `/f /monitors:2` auf.

## Updates

Nach dem Latinum-Konzept für Auto-Updates. Der Updater (`update::updater::Updater`) läuft in
einem eigenen Thread; die Oberfläche liest nur seinen `Status` und schickt Befehle über
`Handle` (prüfen, Einstellungen, installieren, Ankündigung gesehen).

* **Wann:** 60 Sekunden nach dem Start, dann im eingestellten Abstand (`[update]` in der
  Konfiguration, 1–720 Stunden, Standard 6). Nach einem Fehler erneut nach 5 Minuten, dann
  doppelt so lange, höchstens bis zum normalen Abstand. Letzte Prüfung, ETag und gefundene
  Version stehen in `%APPDATA%\Fenestra\update.json`; eine Version wird nur einmal angekündigt.
* **Woher:** `GET /repos/axelcypher/fenestra-rdp/releases` mit dem Lese-Token aus der
  Anmeldeinformationsverwaltung (`latinum/github/releases`, legt Castellan an; UTF-16 oder
  UTF-8). Das Token geht nur an `api.github.com`. Angeboten wird die höchste Version des Kanals
  (Releases oder auch Vorabversionen), ohne Entwürfe und nur mit beiden Dateien
  (`Fenestra-<v>-windows-x64.exe`, `SHA256SUMS.txt`) unter der Adresse dieses Tags.
* **Laden erst nach Bestätigung:** Die Dateien kommen über die API-Adresse des Assets
  (`Accept: application/octet-stream`). Weiterleitungen folgt Fenestra selbst und nur zu
  GitHubs Speicher (`objects`, `release-assets` und `github-releases.githubusercontent.com`,
  HTTPS, Port 443) und dann ohne Token. Geprüft wird, bevor etwas auf die Platte kommt: SHA-256
  aus `SHA256SUMS.txt`, die Größe genau wie im Release angegeben (1 Byte bis 128 MiB) und die
  Grenzen für die Liste (4 MiB) und die Prüfsummen (64 KiB).
* **Austausch:** `fenestra.exe.new` schreiben und erneut prüfen, `fenestra.exe` →
  `fenestra.exe.old`, `.new` → `fenestra.exe` (bei einem Fehler zurück). Dann startet die neue
  Version mit `--updated` und entfernt `.old`. Läuft gerade eine Verbindung, wartet *Neu
  starten*, bis sie getrennt ist (sonst gilt die neue Version ab dem nächsten Start). Ein
  Umbenennen, das scheitert (Virenscanner), wird bis zu fünfmal in einer Sekunde wiederholt.
  Ohne Schreibrecht im Ordner verweist Fenestra auf die Release-Seite.
* **ETag** gilt nur für denselben Kanal und dieselbe laufende Version: Eine ältere Kopie mit
  derselben `update.json` fragt ohne und bekommt die ganze Liste.
* **Ohne Token** (Repository privat) meldet Fenestra, wo der Eintrag hingehört, und zeigt den
  `cmdkey`-Befehl ohne Wert; Fehler von GitHub (401, 403, 404, 429) erklären sich im Klartext.

## Entscheidungen und Annahmen

* **Standardeingabe statt `/p:`**: FreeRDP 3 liest Argumente mit `/args-from:stdin`; ältere
  Versionen werden abgelehnt.
* **Nur `freerdp-sdl3.exe`**: dessen Tastenkürzel (Standard: rechte Umschalttaste) und Exitcodes
  sind bekannt. Geänderte Kürzel in `sdl-freerdp.json` kennt Fenestra nicht.
* **Eigene Kennung in der Taskleiste** (`Latinum.Fenestra`) statt der, die Windows aus dem Pfad
  von `fenestra.exe` bildet: Nur eine feste Kennung lässt sich auch FreeRDPs Fenstern geben. Eine
  vor dieser Version angeheftete Fenestra gehört deshalb nicht mehr zum laufenden Programm: die
  alte Anheftung lösen und Fenestra neu anheften. Testbuilds und Releases teilen die Kennung
  bewusst: Ein angehefteter Knopf bleibt so über Updates und Ordner hinweg gültig. Laufen ein
  Testbuild und ein Release gleichzeitig, liegen beide unter einem Knopf; das ist hingenommen.
* **Angeheftet ohne eigenes Symbol:** `fenestra.exe` trägt (noch) kein Symbol als Ressource; ein
  angehefteter Knopf zeigt deshalb das Standardsymbol, solange Fenestra nicht läuft. Dafür
  bräuchte der Build einen Ressourcen-Compiler (offen, Review vollbild-taskleiste VT1-N3).
* **Design Latinum Glas** (gemeinsames Designsystem aller Latinum-Apps, Windows-Tokens wie
  Cavea): `ui/theme.rs` hält die Farben (Schleier `#161616` zu 72 %, Flächen als Weißstufen 4/8/12/16 %,
  Linien Weiß 10 %, Text `#F2F2F2`/`#A6A6A6`/`#8B8B8B`, Weiß als einziger Akzent, gedämpfte
  Statusfarben), Größen nach `groessen.md` des Designsystems (Bedienelemente 26 hoch, Einstellungszeilen ab 40, Ecken 6, Karten und Menüs 8, Seitentitel 18/600, Abschnittsköpfe 12/600) und Schriften (Segoe UI Variable,
  Cascadia Mono). Es gibt nur das dunkle Schema; ein helles Windows ändert nichts.
* **Bausteine** in `ui/kit.rs`: Knöpfe (primär weiß, normal, Gefahr, ohne Fläche) werden selbst
  gezeichnet, ebenso Schalter, Auswahlkästchen, Optionsfelder, Banner, Fortschritt und Drehring;
  Seiten und Dialoge nutzen nur diese Bausteine.
* **Liniensymbole** statt der Symbolschrift: `ui/icons.rs` zeichnet Lucide-artige Pfade
  (Raster 24, Strich 1,75, runde Enden) als egui-Linien; die Pfade sind SVG-Daten, ein kleiner
  Parser (M/L/H/V/A/Z) flacht sie ab. Damit braucht Fenestra keine Segoe Fluent Icons mehr, und
  Toolbar und Knöpfe sehen auf jedem Windows gleich aus. Das App-Symbol (F1, Fenster im Fenster)
  kommt aus denselben Pfaden: `icons::app_icon_rgba` rastert das Symbol ohne Kachel als weiße
  Linien auf durchsichtigem Grund (wie bei Tessera; Fenster, Taskleiste und die Fenster von
  FreeRDP), mit einem Rand von je einem Sechzehntel und auf ganze Pixel ausgerichtet, damit es auch mit 16 px scharf
  bleibt; `icons::paint_app_symbol` zeichnet dasselbe Symbol in die Titelleiste.
* **Eigene Titelleiste** (`ui/chrome.rs`): das Hauptfenster ist ohne Rahmen
  (`with_decorations(false)`, durchsichtig), Fenestra zeichnet Titelleiste (36 hoch, Knöpfe 44 × 36,
  Schließen rot) und Ziehkanten selbst. Windows behält die Rahmenstile: Andocken, Alt+F4, das
  Fenstermenü (Rechtsklick auf die Leiste, `platform::show_window_menu`) und der Schatten bleiben.
  Der eigene Maximieren-Knopf zeigt das Andock-Menü von Windows 11 nicht (offen: dafür müsste
  Fenestra `WM_NCHITTEST` mit `HTMAXBUTTON` beantworten, also winits Fensterprozedur umleiten;
  Win+Z und das Ziehen an den Bildschirmrand gehen). Die Ziehkanten (5 px, Ecken 12) entstehen
  nur, solange der Zeiger auf dem Rand liegt, damit Schließen-Knopf und Titelleiste daneben ihre
  Klicks behalten; ein Touch-Tipp direkt auf den Rand ohne vorherige Bewegung zieht deshalb nicht
  (Review latinum-glas-attempt-4, LG4-N1, hingenommen). Die Titelleiste liegt in einer eigenen Ebene
  über Dialogen: ein Dialog dimmt und sperrt nur die Seite, das Fenster bleibt verschieb- und
  schließbar. Leiste, Fensterknöpfe und Ziehkanten sind keine Tab-Stopps (wie bei Windows;
  Alt+Leertaste öffnet das Fenstermenü).
* **Glas:** ab Windows 11 22H2 (Build 22621, per `RtlGetVersion` geprüft; ältere Builds nehmen
  das Attribut teils an und zeichnen nichts) legt DWM den verschwommenen Desktop hinter das
  Fenster (`DWMWA_SYSTEMBACKDROP_TYPE` = Acryl, `platform::set_backdrop`), die Seiten malen den
  Schleier darüber. Der Rahmen wird nicht ins Fenster erweitert (nur 1 px unten für den Schatten):
  so zeichnet DWM keine eigenen Titelleistenknöpfe hinter den Inhalt; das Acryl wirkt wie bei
  `window-vibrancy` über das durchsichtige Fenster (winit: `DwmEnableBlurBehindWindow`). Belegt
  ist das erst mit dem Testbuild unter Windows 11. Lehnt Windows ab (ältere Version, Fehler) oder ist die Einstellung
  `transparent-background` (*Allgemein → Darstellung*) aus, ist das Fenster deckend `#161616`
  (`chrome::Look`). Die Toolbar bleibt deckend (`#0C0C0C` zu 95 %), damit sie über der Sitzung
  lesbar ist.
* **Profile werden nach Namen gefunden** (ohne Groß-/Kleinschreibung); `--connect <Name>` nutzt
  dasselbe.
* **Passwort-Einträge beim Speichern** plant `credentials::PasswordChange` (neu schreiben,
  kopieren bei geändertem Ziel, alten Eintrag entfernen, wenn ihn kein anderes Profil nutzt) und
  führt `credentials::apply` aus: Was einen Eintrag anlegt, geschieht vor dem Schreiben der
  Konfiguration und wird zurückgenommen, wenn das scheitert; Entfernen erst danach (scheitert es,
  bleibt der Eintrag und Fenestra warnt). Namen in der Anmeldeinformationsverwaltung sind ohne
  Groß-/Kleinschreibung gleich (`credentials::same_target`). *Jedes Mal fragen* und *Entfernen*
  löschen den Eintrag, wenn kein anderes Profil ihn nutzt.
* **Zwei Fenestra gleichzeitig**: Beim Lesen merkt sich Fenestra den Inhalt der Datei
  (`config::Stamp`); `Config::save_checked` schreibt nur, wenn die Datei noch so aussieht, und
  meldet sonst, dass ein anderes Fenestra sie geändert hat (nichts wird überschrieben).
* **Keine Geheimnisse in den weiteren Argumenten**: `validate::secret` erkennt nach den Namen
  und Aliassen von FreeRDP 3 Passwörter und Tokens für RDP und Gateway, Proxy- und
  Remoteunterstützungs-Passwörter, Passwort-Hashes, Sitzungs-Cookies und Smartcard-PINs. Die
  Prüfung lehnt solche Argumente ab, der Import lässt sie ganz weg: FreeRDP erlaubt Kommas in
  Werten (in Anführungszeichen oder mit `\`), nur den geheimen Teil herauszuschneiden könnte
  ein Stück davon übrig lassen.
* **Passwortfelder ohne Rückgängig**: egui merkt sich Eingaben für Strg+Z im Speicher des
  Textfelds; `kit::password_field` leert diesen Verlauf nach jeder Eingabe, damit kein Passwort
  dort liegen bleibt. Alle Passwortfelder (Einstellungen und Passwortdialog) nutzen es. Das
  Feld bearbeitet den `Secret` direkt; Kopien, die egui beim Zeichnen anlegt
  (Layout-Zwischenspeicher, nur Punkte bei verdeckter Eingabe), überschreibt Fenestra nicht.
  Das ist hingenommen.
* **Statustext des Passworts** in den Einstellungen (`Editor::password_status`) folgt
  `PasswordChange::plan` und ist dagegen getestet; *Entfernen* gibt es nur für bestehende
  Profile, *Behalten* nimmt es zurück.
* **Updates ersetzen das Programm selbst**, statt wie im Latinum-Konzept den Installer zu
  starten: Fenestra hat keinen Installer, nur ein Zip. Dateien, die Fenestra selbst lädt, tragen
  keine Markierung „aus dem Internet“; Windows fragt deshalb beim Neustart nicht nach.
  Debug-Builds und Linux installieren nichts (nur prüfen und anzeigen).
* **Einstellung als Optionsknöpfe** (Aus, Releases, auch Vorabversionen) mit Abstand darunter,
  statt der drei Karten aus dem Konzept: Die Seite *Allgemein* besteht aus Zeilen in Karten wie
  bei Tessera; drei Karten für eine Wahl passten nicht dazu.
* **Nach einer Installation während einer Verbindung** bleibt *Neu starten* im Kopf der Liste
  und unter *Allgemein*, nutzbar, sobald alle Verbindungen getrennt sind.
* **WinHTTP statt einer HTTP-Bibliothek**: TLS und Proxy von Windows, keine weitere
  Abhängigkeit. Weiterleitungen sind abgeschaltet, damit das Token nie mitreist.
* **Warnung nach dem Speichern** (ein alter Eintrag ließ sich nicht entfernen): Beim Verbinden
  bleibt sie stehen, und das Hauptfenster wird dann nicht minimiert, damit sie zu sehen ist.
