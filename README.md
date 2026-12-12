# Fenestra

Leichter Starter für [FreeRDP](https://www.freerdp.com/) (`freerdp-sdl3.exe`) unter Windows:
gespeicherte Verbindungen statt `.bat`, ein Einstellungsdialog und eine kleine Toolbar während
der Verbindung. Teil der Latinum-Familie (Tessera, Castellan, Cavea, Scry) und im selben Design.

Passwörter liegen nie in der Konfiguration und nie in einer Befehlszeile, sondern in der
Windows-Anmeldeinformationsverwaltung.

## Einrichten

1. Den Zip-Ordner entpacken, zum Beispiel nach `F:\Tools\Fenestra`.
2. `fenestra.exe` starten. Liegt `freerdp-sdl3.exe` daneben oder im `PATH`, findet Fenestra es
   selbst; sonst den Pfad unter **Allgemein** eintragen. Fenestra braucht FreeRDP 3 oder neuer
   (geprüft mit 3.26).
3. **Aus .bat importieren**: die Zeile aus der bisherigen `.bat` einfügen, etwa
   `start .\freerdp-sdl3.exe /monitors:2 /f /w:1915 /h:1000 /window-position:1920x0 /v:pc.example.internal /u:user@example.com`.
   Fenestra übernimmt Rechner, Benutzer, Monitore, Größe, Position und die übrigen Schalter;
   Unbekanntes landet unter *Weitere Argumente*, ein Passwort (`/p:`, auch für Gateway oder
   Proxy) wird nie übernommen.
4. **Verbinden** (oder Doppelklick auf die Verbindung): Beim ersten Mal fragt Fenestra einmal
   nach dem Passwort und legt es in der Anmeldeinformationsverwaltung ab (Eintrag
   `fenestra/<benutzer>@<rechner>`). Vor dem Start prüft Fenestra, ob der Rechner antwortet;
   „verbunden“ steht erst, wenn das Fenster der Sitzung offen ist.

## Während der Verbindung

Oben mittig über der Sitzung sitzt die Toolbar. Sie zeigt Name und Dauer der Verbindung und hat
Knöpfe für Vollbild, Minimieren, Tastatur und Maus fangen oder freigeben, Neu verbinden,
Einstellungen, Anheften und Trennen. Ohne Anheften schrumpft sie kurz nach dem Verlassen zu
einem schmalen Griff und öffnet sich wieder, wenn der Mauszeiger ihn berührt. Sie erscheint nur,
solange die Sitzung im Vordergrund ist, und nimmt der Sitzung nie die Tastatur weg.

Vollbild und Fangen schickt die Toolbar als FreeRDPs Tastenkürzel (rechte Umschalttaste + Enter
bzw. + G). Wer diese Kürzel in `sdl-freerdp.json` geändert hat, nutzt dafür die eigenen Tasten.

In der Taskleiste erscheint nur Fenestra: Die Fenster von FreeRDP liegen von Anfang an unter
Fenestras Knopf, tragen Fenestras Symbol und heißen wie die Verbindung („Arbeit - Fenestra“, oder
der eigene `/t:` aus den weiteren Argumenten). Wer Fenestra vor dieser Version angeheftet hat, löst
die alte Anheftung und heftet Fenestra neu an (Fenestra hat jetzt eine eigene Kennung in der
Taskleiste).

Pro Verbindung einstellbar: Toolbar automatisch ausblenden, immer zeigen oder aus.

## Signatur

`fenestra.exe` ist mit dem Latinum-Zertifikat signiert, einem selbst ausgestellten Zertifikat
für alle Latinum-Apps. Damit Windows den Herausgeber „Latinum“ kennt und nicht mehr nach einem
unbekannten Herausgeber fragt, vertraut man ihm einmal, in einer PowerShell **als
Administrator** im entpackten Ordner (dort liegt `latinum-codesign.cer`):

```powershell
Import-Certificate -FilePath .\latinum-codesign.cer -CertStoreLocation Cert:\LocalMachine\Root
Import-Certificate -FilePath .\latinum-codesign.cer -CertStoreLocation Cert:\LocalMachine\TrustedPublisher
```

Was das erlaubt: Der PC vertraut danach Programmen, die mit diesem Zertifikat signiert sind. Es
taugt nur zum Signieren von Programmen (einziger Zweck Code-Signing, kein CA-Zertifikat, das
Zertifikate für Webseiten ausstellen könnte; `packaging/sign.ps1` signiert mit keinem anderen).
Wer den privaten Schlüssel hätte, könnte Programme signieren, denen dieser PC vertraut; er liegt
deshalb nur auf helen und als Secret der Latinum-Repositorys. Rückgängig: das Zertifikat
„Latinum“ in `certlm.msc` unter *Vertrauenswürdige Stammzertifizierungsstellen* und
*Vertrauenswürdige Herausgeber* löschen.

SmartScreen kann eine aus dem Browser geladene Datei trotzdem noch einmal anhalten, weil es nur
gekaufte Zertifikate mit Ruf kennt; Updates, die Fenestra selbst lädt, betrifft das nicht.

## Verknüpfung auf dem Desktop

`fenestra.exe --connect "Arbeitsplatz"` verbindet sofort; endet die Verbindung normal, schließt
sich Fenestra wieder. Die fertige Zeile steht in den Einstellungen der Verbindung unter
*Erweitert → Verknüpfung*.

## Passwort

* **Gespeichert** (Standard): Fenestra liest es beim Verbinden aus der
  Anmeldeinformationsverwaltung und gibt es FreeRDP über die Standardeingabe
  (`/args-from:stdin`), nicht über die Befehlszeile, die andere Programme sehen könnten.
* **Jedes Mal fragen**: Fenestra speichert nichts; FreeRDP fragt selbst. Ein vorher gespeichertes
  Passwort entfernt Fenestra beim Speichern, wenn keine andere Verbindung es nutzt.
* Meldet der Server eine falsche Anmeldung, bietet Fenestra *Passwort ändern* an.

## Updates

Fenestra fragt GitHub alle 6 Stunden nach einer neuen Version (einstellbar unter *Allgemein*:
aus, nur Releases oder auch Vorabversionen; Abstand von stündlich bis wöchentlich). Eine neue
Version wird einmal oben in der Liste angekündigt und bleibt danach als Knopf *Update X.Y.Z*
im Kopf der Liste. Geladen wird erst, wenn du bestätigst: Fenestra prüft die Prüfsumme,
ersetzt `fenestra.exe` und startet neu (dafür müssen alle Verbindungen getrennt sein).

Das Repository ist privat. Fenestra braucht deshalb das Lese-Token
`latinum/github/releases` in der Anmeldeinformationsverwaltung; Castellan legt es an. Von Hand
(fragt nach dem Token, es landet nicht in der Befehlszeile):

```bat
cmdkey /generic:latinum/github/releases /user:latinum /pass
```

## Konfiguration

`%APPDATA%\Fenestra\config.toml`, von Fenestra geschrieben und von Hand lesbar:

```toml
minimize-on-connect = true
transparent-background = true   # Glas: der Desktop scheint verschwommen durch (ab Windows 11 22H2)

[update]
enabled = true
channel = "stable"         # oder "prerelease"
interval-hours = 6

[[profiles]]
name = "Arbeitsplatz"
host = "pc.example.internal"
username = "user@example.com"
password = "stored"        # oder "ask"
certificate = "ask"        # "tofu" oder "ignore"
toolbar = "auto-hide"      # "pinned" oder "off"
extra-args = ["/gfx:AVC444"]

[profiles.display]
mode = "fullscreen"        # oder "window"
monitors = [2]
width = 1915
height = 1000
position = { x = 1920, y = 0 }
dynamic-resolution = true

[profiles.resources]
clipboard = true
audio = "local"            # "remote" oder "off"
```

## Entwicklung

Rust 2024 (MSRV 1.89) mit eframe/egui. Aufbau und Entscheidungen:
[docs/architecture.md](docs/architecture.md), Releases: [docs/releasing.md](docs/releasing.md),
Reviews: [docs/reviews/README.md](docs/reviews/README.md), Arbeitsregeln: [CLAUDE.md](CLAUDE.md).
