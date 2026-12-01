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
- Jeder Push auf `dev` baut einen Testbuild („X.Y.Z (build N)“, auf helen im Buildordner
  `F:\Repositories\Builds`); dem Auftraggeber Bescheid geben.
- CI läuft auf den eigenen Runnern auf helen, solange die Repo-Variable `CI_RUNNER` `helen` ist,
  sonst auf GitHub.

## Vorgaben des Auftraggebers

- **Design wie Tessera** (maßgeblich für Latinum): dunkle und helle Flächen, Schriften und Größen
  aus Tesseras Einstellungen. Ändert sich das Design dort, wird es hier nachgezogen.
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
