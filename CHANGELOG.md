# Changelog

Alle nennenswerten Änderungen an Fenestra. Format nach
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/), Versionen nach
[Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

### Hinzugefügt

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
