# Arbeitsregeln für dieses Repository

Fenestra ist ein leichter Starter für FreeRDPs SDL3-Client unter Windows: gespeicherte
Verbindungen, ein Einstellungsdialog und eine Toolbar während der Verbindung. Teil der
Latinum-Familie (Tessera, Castellan, Cavea, Scry). Aufbau: [docs/architecture.md](docs/architecture.md).

## Abnahme durch Review-Agenten (verbindlich)

Jede wesentliche Änderung gilt erst als fertig, wenn ein **unabhängiger Review-Agent** sie
abgenommen hat. Wesentlich sind neue Module, Umbauten der Oberfläche und geändertes Verhalten.
Kleine Doku- oder Tippfehler-Korrekturen brauchen keine Abnahme.

- **Bewertung:** Note von 1–10 nach den Kriterien in [docs/reviews/README.md](docs/reviews/README.md).
  **Bestanden ab 8.5.** Zusätzlich steht im Pull Request eine Schulnote (1–6) mit kurzer
  Begründung.
- **Durchgefallen:** Befunde beheben, dann prüft ein neuer Review-Agent erneut. Höchstens vier
  Runden; liegt die Note danach noch unter 8.5, stehen die offenen Befunde unter „Offene Punkte“
  und werden dem Auftraggeber gemeldet.
- **Berichte:** unverändert als `docs/reviews/<thema>-attempt-<n>.md` (Deutsch, Kriterientabelle,
  gewichtete Rechnung, Status früherer Befunde, neue Befunde mit Schweregrad und Datei:Zeile, was
  für 8.5 fehlt); dazu eine Zeile in `docs/reviews/README.md` und der Stand unter „Offene Punkte“.
- **Unabhängigkeit:** Der Reviewer ändert keinen Produktcode. Eigene Tests legt er unter
  `review-tests/` ab; wer die Befunde behebt, übernimmt sie in die regulären Tests.

## Branches und Releases

- `main` ist Standard-Branch und Release-Kanal, `dev` der Entwicklungszweig. Alle PRs gehen nach
  `dev`; `main` bekommt Änderungen nur per Release-PR von `dev` (Merge-Commit). Nichts direkt auf
  `main` oder `dev` pushen.
- Gemergt wird nach bestandenem Review und grüner CI (Automerge, CI-PRs zuerst). Den Release-PR
  öffnet und merged Claude nach der Regel in [docs/releasing.md](docs/releasing.md#wann-ein-release-fällig-ist).
- Jeder Push auf `dev` baut einen Testbuild („X.Y.Z (build N)“, 14 Tage als Actions-Artefakt);
  dem Auftraggeber Bescheid geben und den Artefakt-Link nennen.
- CI und Testbuilds laufen nur auf GitHub-Runnern (Repo öffentlich, seit 03.12.2026), nicht auf
  helen.

## Vorgaben des Auftraggebers

- **Design nach dem gemeinsamen Designsystem *Latinum Glas*** (seit 12.12.2026, gilt für alle
  Latinum-Apps): Farben, Größen und Schriften der Windows-Tokens des Designsystems, nur dunkel.
  Ändert sich das Designsystem, wird es hier nachgezogen.
- **Passwörter** nur in der Windows-Anmeldeinformationsverwaltung, nie in der Konfiguration, nie
  in einer Befehlszeile, nie im Log.
- Interne Adressen, Hostnamen und Zugangsdaten gehören **nicht** ins Repository; Beispiele nutzen
  `example.internal` und `user@example.com`.
- Auf helen nichts als Administrator starten und keine gebauten Programme starten; der
  Auftraggeber testet die Testbuilds selbst.
- **Keine Modellnamen** in Code, Doku oder Commit-Nachrichten. Commits enden mit
  `Co-Authored-By: Claude <noreply@anthropic.com>`.

## Technische Regeln

- **Toolchain:** Rust 2024, MSRV 1.89, `windows` 0.62, eframe/egui 0.33 (glow).
- **Lints:** `unwrap`/`expect` sind außerhalb von Tests verboten. Jeder `unsafe`-Block braucht
  einen `// SAFETY:`-Kommentar. Passwörter nur als `Secret`.
- **Schichten:** Logik ohne Fenster (alles außer `ui` und `platform`) ist unter Linux testbar.
- **Prüfungen vor jedem Commit:**
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets -- -D warnings`, zusätzlich mit `--target x86_64-pc-windows-gnu`
  - `cargo test`

## CI: lokal prüfen, einmal pushen, nur grün mergen (verbindlich seit 11.12.2026)

Agenten pushen mit dem Konto des Auftraggebers; jeder rote **oder abgebrochene** CI-Lauf geht
als Mail an ihn. Branch-Schutz mit Pflicht-Checks gibt es nicht, die Regel hängt an jedem
Agenten.

- **Vor jedem Push lokal prüfen**, mit den Prüfungen oben. Was im Container nicht läuft (etwa
  Windows-Teile), vor dem Push nennen und im CI-Lauf abwarten.
- **Commits sammeln und einmal pushen.** Ein weiterer Push kann den laufenden Lauf abbrechen
  (`cancel-in-progress`), auch das gibt eine Mail.
- **Nie Commit und Merge direkt nacheinander.** Gemergt wird erst, wenn alle Checks des letzten
  Commits grün sind.
- Werkzeugversionen in der CI pinnen (Actions, Toolchains, SDKs).

## helen (PC des Auftraggebers)

- Repositories liegen auf helen **nur unter `F:\Repositories\GitHub\<repo>`**. Direkt unter
  `F:\Repositories` sind Repositories verboten, auch temporäre Klone, Test-Klone und Worktrees.
  Vor jedem `git clone`, `gh repo clone` oder `git worktree add` den Zielpfad ausschreiben, auch
  in Anweisungen an andere Sitzungen; Pfade nie raten.
- helen hat kein Wake-on-LAN. Eingeschaltet wird sie über Home Assistant (Homelab-Doku im
  Obsidian-Vault), danach meldet sich der Auftraggeber selbst an.
- Bei Fragen zum Homelab zuerst die Doku im Vault (`homelab-docs/`) lesen, Logs zuerst über den
  zentralen Logserver, erst danach auf den Systemen selbst nachsehen.
