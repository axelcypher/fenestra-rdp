# Changelog

Alle nennenswerten Änderungen an Fenestra. Format nach
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach
[Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

## [0.2.0] – 2026-12-12

Erstes veröffentlichtes Release; 0.1.0 gab es nur als Testbuild.

### Geändert

- Neues Aussehen nach dem gemeinsamen Designsystem *Latinum Glas*: dunkler Schleier über dem
  verschwommenen Desktop (ab Windows 11 22H2), Weiß als einziger Akzent, Liniensymbole statt der
  Symbolschrift, eigene Titelleiste, neue Knöpfe, Schalter, Auswahllisten und Banner auf allen
  Seiten, in allen Dialogen und in der Toolbar. Neues App-Symbol (Fenster im Fenster).
- Fenestra bleibt dunkel, auch wenn Windows hell eingestellt ist.

### Behoben

- Die Knöpfe einer Verbindung in der Liste (Verbinden, Bearbeiten, Menü) reagierten nicht: die
  Fläche für den Doppelklick lag über ihnen. Ein Doppelklick verbindet jetzt auch auf dem Namen,
  und ein Doppelklick auf „Verbinden“ trennt nicht gleich wieder.
- „Verbunden“ stand sofort, auch wenn der Rechner nicht erreichbar war: Fenestra hielt Dialoge
  von FreeRDP für die Sitzung. Jetzt prüft Fenestra vor jedem Start (auch bei „Neu verbinden“),
  ob der Rechner antwortet, zählt nur das Sitzungsfenster als verbunden und minimiert sich erst
  dann.
- Der Knopf „Vollbild“ der Toolbar wechselte nicht zwischen Vollbild und Fenster: FreeRDP las die
  Umschalttaste erst, als sie schon wieder losgelassen war. Die Tasten kommen jetzt mit kurzer
  Pause und nur, solange die Sitzung im Vordergrund ist.
- Während einer Verbindung zeigte die Taskleiste einen eigenen Knopf von FreeRDP. Die Fenster von
  FreeRDP liegen jetzt von Anfang an unter Fenestras Knopf, tragen Fenestras Symbol und heißen
  „<Verbindung> - Fenestra“ statt „FreeRDP: <Rechner>“. Eine früher angeheftete Fenestra lösen und
  neu anheften.
- Ein Doppelklick auf „Vollbild“ oder „Eingabe“ der Toolbar schaltete gleich wieder zurück; jetzt
  zählt nur der erste Klick.
- Im Vollbild auf einem bestimmten Monitor brach die Verbindung vor dem Start ab („virtual desktop
  width must be 200 <= 64“): FreeRDP hatte den Monitor mit 64×64 Pixeln gemessen. Die Ursache ist
  offen; Fenestra umgeht den Fehler unter Bedingungen: Für Verbindungen im Vollbild, über mehrere
  Monitore, auf der Arbeitsfläche oder als RemoteApp schaltet es FreeRDPs Ausweichmessung ein
  (`FREERDP_WLROOTS_HACK=1`), wenn alle Monitore mit 100 % laufen (nur dort misst sie genau) und
  die Variable nicht schon gesetzt ist. Sie wirkt ab FreeRDP 3.24, sicher erst ab 3.34. Das
  Protokoll der Verbindung nennt Version, DPI der Monitore und die Entscheidung. Dazu lässt
  Fenestra FreeRDPs Messfenster in Ruhe.

### Hinzugefügt

- Einstellung *Durchscheinender Fensterhintergrund* (*Allgemein → Darstellung*,
  `transparent-background`, Standard an); aus: deckender dunkler Hintergrund.
- Updates von GitHub: Fenestra sucht im eingestellten Abstand nach einer neuen Version (aus,
  Releases oder auch Vorabversionen), kündigt sie einmal an und installiert sie nach
  Bestätigung (Prüfsumme, `fenestra.exe` ersetzen, Neustart). Zugang über das Lese-Token
  `latinum/github/releases` aus der Anmeldeinformationsverwaltung.
- Verbindungsliste mit Verbinden, Bearbeiten, Duplizieren und Entfernen.
- Einstellungen je Verbindung: Rechner und Port, Benutzer und Domäne, Passwort (gespeichert oder
  jedes Mal fragen), Zertifikat, Vollbild oder Fenster, Monitore (von FreeRDP abgefragt), über
  alle Monitore, Größe, Fensterposition, Auflösung anpassen, Skalieren, Zwischenablage, Ton,
  Mikrofon, persönlicher Ordner, weitere Laufwerke, Toolbar und weitere Argumente; Vorschau der
  Befehlszeile ohne Passwort.
- Import einer Zeile aus der bisherigen `.bat`.
- Passwörter in der Windows-Anmeldeinformationsverwaltung (`fenestra/<benutzer>@<rechner>`);
  FreeRDP bekommt sie über die Standardeingabe, nie über die Befehlszeile.
- Toolbar über der Sitzung: Vollbild, Minimieren, Eingabe fangen, Neu verbinden, Einstellungen,
  Anheften, Trennen; blendet sich automatisch aus.
- Meldungen in Klartext, wie eine Verbindung endete, mit dem Protokoll von FreeRDP (Passwörter
  darin unkenntlich).
- `--connect <Name>` für Verknüpfungen.
- Schutz vor zwei gleichzeitig laufenden Fenestra: Wer die Konfiguration inzwischen geändert hat,
  wird nicht überschrieben.
