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
