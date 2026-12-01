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

## Offene Punkte

Erstfassung (PR #1), nach Versuch 1: alle Befunde (I1-H1, I1-M1, I1-M2, I1-N1 bis I1-N9) sind
behoben und warten auf die erneute Prüfung. Die Tests des Reviewers stecken jetzt in den
regulären Tests (`credentials`: nur die Schreibweise geändert; `import`/`validate`:
Gateway-Passwort).
