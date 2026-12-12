# Releases

## Branches

* `main` ist der Release-Kanal: Jeder Stand von `main` ist ein Release mit Tag `vX.Y.Z`. `main`
  bekommt Änderungen nur per Release-PR von `dev`, gemergt als Merge-Commit.
* `dev` ist der Entwicklungszweig. Feature-, Fix- und Dependabot-PRs gehen nach `dev` und werden
  nach Review und grüner CI per Automerge übernommen. Nichts direkt auf `main` oder `dev` pushen.

## Build-Nummern

Die Build-Nummer ist die Zahl der Commits (`git rev-list --count`). Ein Release, gebaut aus dem
Merge-Commit auf `main`, zählt ab dessen zweitem Elternteil (dem Stand von `dev`), hat also die
Nummer des Testbuilds desselben Codes. Das Fenster zeigt `0.1.0 (build 12)`; gesetzt wird die
Nummer über die Umgebungsvariable `FENESTRA_BUILD` (`build.rs`), lokal sonst aus Git.

## Testbuilds

Jeder Push auf `dev` baut einen Testbuild (`.github/workflows/testbuild.yml`):
`Fenestra-<version>.<build>-windows-x64.zip` und `Fenestra-<version>.<build>-SHA256SUMS.txt`.
Die Version bleibt, nur die Build-Nummer wächst. Der Testbuild bleibt 14 Tage als Artefakt und
liegt, wenn der Lauf auf helen war, im Buildordner (`vars.TESTBUILD_DIR`, Standard
`F:\Repositories\Builds`). Veröffentlicht wird nichts.

## Signieren

`fenestra.exe` wird in `package.yml` mit dem **Latinum-Zertifikat** signiert, demselben für
alle Latinum-Apps: selbst ausgestellt (`CN=Latinum`, Code-Signing, SHA-256), kostenlos. Der
öffentliche Teil liegt als [`packaging/latinum-codesign.cer`](../packaging/latinum-codesign.cer)
im Repository (Fingerabdruck `ACBC5CA496DA5A78048D7257EFC973874D5233E3`, gültig bis
29.11.2036). Die PFX liegt auf helen unter `F:\Repositories\.latinum-codesign\latinum-codesign.pfx`
(Passwort in `latinum-codesign.properties` daneben, der Ordner ist nur für SYSTEM,
Administratoren, den Nutzer und die Agenten-Konten lesbar), als Repository-Secrets
`LATINUM_SIGN_PFX_BASE64` und `LATINUM_SIGN_PASSWORD` und als Sicherung in Vault unter
`apps/windows/latinum/agent` (`CODESIGN_PFX_BASE64`, `CODESIGN_PASSWORD`, `CODESIGN_THUMBPRINT`).

* Signiert wird mit `packaging/sign.ps1` (aus Castellan übernommen): signtool aus dem Windows
  SDK, SHA-256, Zeitstempel nach RFC 3161. Ein Release wird nur mit Zeitstempel signiert
  (`-RequireTimestamp`, sonst bricht der Lauf ab); ein Testbuild signiert ohne Antwort des
  Dienstes ohne Zeitstempel und warnt. Lokal auf helen:
  `.\packaging\sign.ps1 -Files target\release\fenestra.exe -PropertiesFile
  F:\Repositories\.latinum-codesign\latinum-codesign.properties`.
* **Anforderungen an das Zertifikat** (Nutzer tragen es in `LocalMachine\Root` ein):
  einziger Zweck Code-Signing (EKU `1.3.6.1.5.5.7.3.3`), kein CA-Recht, privater Schlüssel in
  der PFX, nicht abgelaufen. `sign.ps1` lehnt alles andere ab. Das jetzige ist am 02.12.2026
  mit openssl (aus Git for Windows) entstanden: RSA 3072, SHA-256, 10 Jahre, `CA:FALSE` und
  Key Usage *digitale Signatur* (beide kritisch), EKU nur Code-Signing; die PFX mit AES-256.
  `New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Latinum' -KeyAlgorithm RSA
  -KeyLength 3072 -HashAlgorithm SHA256` ergibt dasselbe, wo der Windows-Schlüsselspeicher
  erreichbar ist. Prüfen: `certutil -dump latinum-codesign.cer` zeigt unter *Erweiterte
  Schlüsselverwendung* nur *Codesignatur* und unter *Basiseinschränkungen*
  *Subjekttyp=Endeinheit*.
* Die Secrets gehen nur dorthin, wo signiert wird: `testbuild.yml` gibt sie nur auf `dev`
  weiter, `release.yml` nur auf `main` (ein Tag startet hier kein Release, und ein Tag kann auf
  jeden Commit zeigen). Ein von Hand gestarteter Testbuild eines anderen Branches bleibt deshalb
  unsigniert (Warnung), ein von Hand gestarteter Probelauf des Releases auf einem anderen Branch
  oder Tag bricht beim Signieren ab. GitHub bietet dafür
  Umgebungen mit Branch-Regel, die das auf dem Server erzwingen, für private Repositorys aber nur
  in bezahlten Tarifen; die Sperre in den Workflows schützt vor so einem Lauf aus Versehen, nicht
  vor einem absichtlich geänderten Workflow. Der CI-Job *Signing certificate and docs*
  (`.github/scripts/check-signing.sh`) prüft bei jedem PR, dass beide Sperren bleiben, kein
  anderer Workflow die Secrets liest, die `.cer` den Anforderungen oben entspricht (`CN=Latinum`,
  nur Code-Signing, kein CA-Recht) und dieses Dokument ihren Fingerabdruck nennt und keinen
  anderen. Branch-Schutz mit Pflicht-Checks gibt es für private Repositorys im kostenlosen Tarif
  nicht; gemergt wird deshalb erst, wenn alle Checks grün sind.
* Ein Release wird nur veröffentlicht, wenn die Signatur vom Zertifikat aus
  `packaging/latinum-codesign.cer` stammt; ein Testbuild ohne Secrets warnt nur.
* Signiert wird vor Zip und Prüfsummen; das Update in Fenestra lädt also dieselbe signierte
  Datei. Das Zip enthält zusätzlich `latinum-codesign.cer` für den Vertrauensschritt.
* Ein neues Zertifikat: PFX und Secrets in allen fünf Repositorys tauschen und die `.cer` hier
  ersetzen. Wer dem alten vertraut hat, braucht einmal den Admin-Befehl aus dem README.

## Wann ein Release fällig ist

Claude entscheidet nach dieser Regel, ohne den Auftraggeber zu fragen (wie bei Tessera).

**Voraussetzungen** (alle):

* CI auf `dev` ist grün, und jede Änderung seit dem letzten Release hat ihr Review mit Note.
* Ein Testbuild des aktuellen Stands von `dev` liegt vor (Actions-Artefakt), und der
  Auftraggeber hat keinen offenen Einwand.
* Kein halbfertiges Feature auf `dev`.

**Anlass** (mindestens einer):

* Ein vom Auftraggeber gemeldeter Fehler ist behoben und im Testbuild bestätigt: Patch sofort.
* Eine Sicherheitslücke ist behoben: Patch sofort.
* Ein Feature ist auf `dev` fertig und im Testbuild bestätigt.
* Unveröffentlichte Änderungen liegen seit mindestens 7 Tagen auf `dev`.

„Bestätigt“ heißt: Der Auftraggeber hat den Testbuild ausdrücklich abgenommen, oder seit der
Meldung des Testbuilds sind 48 Stunden ohne Einwand vergangen.

### Welche Version

* Patch: Fehlerbehebungen, kleine Verbesserungen ohne neue Einstellungen, Abhängigkeiten.
* Minor: neue Funktionen, neue Einstellungen oder Konfigurationsschlüssel, geändertes Verhalten.
* Major: nur auf Entscheidung des Auftraggebers.
* Ein Release hebt immer die Version. Eine Version, die schon veröffentlicht wurde, wird nie
  erneut veröffentlicht. Das erste Release war `0.2.0`: Die Testbuilds liefen als `0.1.0`, ein
  Release `0.1.0` hätte ihnen das Update nicht angeboten.

## Ein Release machen

1. Auf einem Branch von `dev`: `version` in `Cargo.toml` setzen, `cargo check` (aktualisiert
   `Cargo.lock`), in `CHANGELOG.md` den Abschnitt `## [Unreleased]` zu `## [X.Y.Z] - JJJJ-MM-TT`
   machen (Bindestrich) und darüber einen leeren `## [Unreleased]` anlegen. PR nach `dev`, Review,
   Merge. `CHANGELOG.md` ist englisch und folgt [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/):
   unter einer Version nur `### Added`, `### Changed`, `### Deprecated`, `### Removed`,
   `### Fixed`, `### Security` in dieser Reihenfolge (leere weglassen), Einträge als `- …`.
2. PR `dev` → `main`. Die CI prüft im Job *Release check*, dass die Version gültig, größer als
   das letzte Tag und noch nicht vergeben ist und dass `CHANGELOG.md` ihren Abschnitt hat.
3. Nach grüner CI als Merge-Commit mergen. Der Workflow `release.yml` baut das Zip, setzt das
   Tag `vX.Y.Z` und veröffentlicht das GitHub-Release über den gemeinsamen Baustein
   `axelcypher/ci-workflows/.github/actions/github-release@v1` der Latinum-Apps. Der Text des
   Release ist immer der Abschnitt `## [X.Y.Z]` aus `CHANGELOG.md` (ohne die Überschrift); fehlt
   er oder ist er leer, bricht der Schritt vor dem Veröffentlichen ab. Titel ist das Tag, ein `-`
   in der Version macht eine Vorabversion, ein zweiter Lauf ergänzt nur fehlende Dateien.
   Prüfen lässt sich der Text vorher mit `bash release.sh notes X.Y.Z CHANGELOG.md` aus dem
   Ordner des Bausteins im Repository `ci-workflows`.
   Zum Release gehören `Fenestra-X.Y.Z-windows-x64.zip`, `Fenestra-X.Y.Z-windows-x64.exe` und
   `SHA256SUMS.txt` mit den Prüfsummen beider Dateien. Das Update in Fenestra sucht genau diese
   Namen; ein Release ohne die `.exe` oder ihre Prüfsumme wird nicht angeboten.
