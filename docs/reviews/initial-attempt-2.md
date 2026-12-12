# Review: Erstfassung (PR #1), Versuch 2

| | |
|---|---|
| Thema | Erstfassung (PR #1) |
| Versuch | 2 |
| Reviewer | unabhängiger Review-Agent, Reasoning high |
| Datum | 2026-12-01 |
| Geprüfter Commit | `d28a2e9` („Befunde aus Review 1 beheben“), Basis `5cfc3d2`; Änderungen seit Versuch 1: `0f11837..d28a2e9` |
| Ergebnis | **8.6 – bestanden** (bestanden ab 8.5) |

Gelesen: CLAUDE.md, README.md, CHANGELOG.md, docs/architecture.md, docs/reviews/README.md,
docs/reviews/initial-attempt-1.md, der Diff `0f11837..d28a2e9` und der ganze Stand unter `src/`
(vollständig: `session.rs`, `credentials.rs`, `platform/`, `ui/toolbar.rs`, `validate.rs`,
`import.rs`; in den betroffenen Teilen: `config.rs`, `ui/mod.rs`, `ui/editor.rs`, `ui/kit.rs`).
`.github/` ist seit Versuch 1 unverändert. Die Win32-Teile sind nur durch Lesen beurteilt; dazu
habe ich die Quellen von winit 0.30.13 und eframe 0.33.3 (Erzeugen der Viewports, Fensterstile)
sowie FreeRDP 3.17 (`client/common/cmdline.h`, `winpr/libwinpr/utils/cmdline.c`) nachgelesen.

## Prüfbefehle

| Befehl | Ergebnis |
|---|---|
| `cargo fmt --all -- --check` | sauber |
| `cargo clippy --all-targets -- -D warnings` | sauber |
| `cargo clippy --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | sauber |
| `cargo test` | 75 Tests bestanden, 0 fehlgeschlagen |

Eigene Tests: `review-tests/initial_attempt_2.rs` (nicht eingebunden; zum Ausführen nach `tests/`
kopieren, dann `cargo test --test initial_attempt_2`). 7 Tests: zwei schlagen auf dem geprüften
Stand fehl und belegen I2-N1 und I2-N2; fünf bestehen und belegen die Behebung von I1-M2, I1-N4
(genannte Formen) und I1-N5 sowie das Verhalten hinter I2-N3.

Harte Vorgaben: kein `unwrap`/`expect` außerhalb von Tests (Lint `deny`, Clippy sauber), jeder
`unsafe`-Block hat einen `// SAFETY:`-Kommentar (auch die neuen in `platform/windows.rs`), das
RDP-Passwort geht nur über die Standardeingabe und wird im Protokoll geschwärzt.

## Bewertung

| Kriterium | Gewicht | Note | gewichtet |
|---|---|---|---|
| Korrektheit & Robustheit | 30 % | 8.5 | 2.550 |
| Feature-Vollständigkeit (gemessen am Auftrag) | 20 % | 9.0 | 1.800 |
| Sicherheit (Passwörter, Rechte, Eingaben) | 15 % | 8.5 | 1.275 |
| Testqualität & Abdeckung | 15 % | 8.5 | 1.275 |
| Codequalität & Architektur | 10 % | 8.5 | 0.850 |
| Dokumentation | 10 % | 8.5 | 0.850 |
| **Gesamt** | 100 % | | **8.6** |

Rechnung: 0.30 · 8.5 + 0.20 · 9.0 + 0.15 · 8.5 + 0.15 · 8.5 + 0.10 · 8.5 + 0.10 · 8.5
= 2.55 + 1.80 + 1.275 + 1.275 + 0.85 + 0.85 = 8.60.

**Begründung in Kürze.** Der hohe und die beiden mittleren Befunde sind sauber behoben, nicht nur
behauptet. Der Wächter hält die Zustandssperre bei keinem Fensteraufruf mehr; seine Aufrufe auf
das Toolbar-Fenster sind asynchron (`SWP_ASYNCWINDOWPOS`, `ShowWindowAsync`), Titel werden mit
`InternalGetWindowText` gelesen, und das Vorbereiten der Toolbar ist auf den UI-Thread gewandert,
dem das Fenster gehört. Alle übrigen Aufrufe des Wächters (`IsWindow`, `GetWindowRect`,
`GetClientRect`, `ClientToScreen`, `MonitorFromWindow`, `GetForegroundWindow`, `PostMessageW`)
warten auf keinen anderen Thread. Die Logik der Anmeldeinformationen ist als
`credentials::PasswordChange::plan` und `credentials::apply` testbar herausgezogen, mit
Rücknahme beim Fehlschlag und Vergleich ohne Groß-/Kleinschreibung; die Tests decken Verschieben,
geteilt, Entfernen, *Jedes Mal fragen*, neues Profil, Fehlschlag beim Speichern und Fehlschlag
beim Entfernen ab. Alle niedrigen Befunde sind angegangen, zwei nur teilweise. Neu gefunden habe
ich nur niedrige Punkte: Lücken in der Geheimniserkennung bei FreeRDP-Aliassen und
Kommalisten (I2-N1, I2-N2) und Statustexte, die in Randfällen etwas anderes ansagen, als der
Plan tut (I2-N3, I2-N4). Vorschlag für die Schulnote im Pull Request: **2 (gut)**: robust und
durchdacht, kleine Lücken bei exotischen FreeRDP-Argumenten und Randfällen der Anzeige.

## Status früherer Befunde

| Befund | Status | Beleg |
|---|---|---|
| I1-H1 (Verklemmung Wächter/UI-Thread) | behoben | `src/session.rs:399-434`: Handle wird unter der Sperre kopiert, Fensteraufrufe danach; Temporäre in den `if`-Bedingungen (Zeile 409, 417) enden vor dem Rumpf, `hide_toolbar` sperrt also nicht doppelt. `src/platform/windows.rs:232-242` asynchron, `:35-41` `InternalGetWindowText`. Suchen und `prepare_toolbar` laufen im UI-Thread (`src/ui/toolbar.rs:135-144`) und melden das Handle über `Control::set_toolbar_window` (`src/session.rs:174-176`). `notify` wird nie unter der Zustandssperre aufgerufen, keine Umkehr der Sperrfolge mit dem egui-Kontext. |
| I1-M1 (Logik ungetestet in der Oberfläche, Reihenfolge) | behoben | `src/credentials.rs:60-191` (`PasswordChange`, `Step`, `apply`): Anlegen vor dem Schreiben der Konfiguration und bei Fehlschlag zurückgenommen, Entfernen erst danach, Fehlschlag dort als Warnung. Tests `src/credentials.rs:374-495`. `save_editor` (`src/ui/mod.rs:531-582`) ist nur noch Aufbereitung. |
| I1-M2 (nur Schreibweise + neues Passwort löscht) | behoben | `credentials::same_target` (`src/credentials.rs:56-58`), `replaced_in_place` (`:113`); Test `a_change_of_case_only_keeps_the_entry`; Gegenprobe `case_only_change_with_a_new_password_keeps_it` besteht. |
| I1-N1 (*Fragen*/*Entfernen* lassen Passwort stehen) | behoben | *Jedes Mal fragen* und *Entfernen* planen `Delete`, wenn kein anderes Profil den Eintrag nutzt; geteilte Einträge zeigen „„X“ nutzt dasselbe Passwort“ (`src/ui/editor.rs:269`, `:299-310`). Zwei Randfälle der Anzeige stimmen nicht, siehe I2-N3. |
| I1-N2 (Einstellungen verwirft offene Seite) | behoben | `pending_settings` (`src/ui/mod.rs:493-507`, `:1181-1186`). |
| I1-N3 (Umbenennen trennt Sitzung) | behoben | `src/ui/mod.rs:573-580` zieht `Session::profile` nach; die Toolbar wird jedes Bild neu mit dem Namen gebaut. |
| I1-N4 (Gateway-Passwort im Klartext) | teilweise | Die genannten Formen (`/gp:`, `/gateway:`/`/g:` mit `p:`/`password:`/`access-token:`, `/pth:`, dazu Proxy, Remoteunterstützung, Smartcard-PIN) werden erkannt (`src/validate.rs:73-106`, `src/import.rs:120-124`, Tests in beiden Modulen). Die Aliasse `/gw:` und `/pass-the-hash:` und `bearer:` nicht (I2-N1); Kommas in Werten lassen beim Import einen Teil stehen (I2-N2). |
| I1-N5 (ungültiges UTF-8 beendet Protokoll) | behoben | `read_log` mit `read_until` und `from_utf8_lossy` (`src/session.rs:283-293`); `a_line_that_is_not_utf8_does_not_end_the_log` besteht. Ein regulärer Test fehlt. |
| I1-N6 (Sitzungsfenster über Mindestgröße) | behoben | `config::MIN_SIZE` (`src/config.rs:18`) ist Untergrenze der Validierung und `MIN_SESSION_SIZE` (`src/platform/mod.rs:66`); Fenster mit Titel `FreeRDP:` werden bevorzugt (`:72-80`), Test vorhanden. |
| I1-N7 (synchrone Aufrufe an FreeRDP aus dem UI-Thread) | behoben | `minimize`/`restore` mit `ShowWindowAsync` (`src/platform/windows.rs:130-134`, `:261-270`); `connect` kopiert das Fenster vor dem Aufruf (`src/ui/mod.rs:342-345`). |
| I1-N8 (zwei Instanzen überschreiben sich) | behoben | `Stamp`/`save_checked` (`src/config.rs:263-283`, `:339-344`), alle Speicherwege über `save_config` (`src/ui/mod.rs:299-306`); Test `a_save_does_not_overwrite_changes_made_meanwhile`. Danach hilft nur ein Neustart, das ist in der Meldung gesagt. |
| I1-N9 (Kopien des Passworts in egui) | teilweise | `kit::password_field` leert den Rückgängig-Verlauf (`src/ui/kit.rs:75-83`), genutzt im Editor (`src/ui/editor.rs:293`). Der Passwortdialog beim Verbinden und bei „Passwort ändern“ nutzt weiter `kit::field(…).password(true)` mit Verlauf (`src/ui/mod.rs:919`); egui legt dort, sobald die Eingabe eine Sekunde ruht, eine Klartextkopie in den Verlauf, die im Speicher von egui bleibt. `docs/architecture.md:87-91` liest sich, als gälte das Leeren für alle Passwortfelder. |

Geprüft und ohne Befund: winit 0.30.13 setzt die Fensterstile nur neu, wenn sich seine eigenen
Fensterflags ändern (`apply_diff` endet bei leerem Unterschied); `ViewportCommand::InnerSize`
der Toolbar ändert keine, `WS_EX_NOACTIVATE` bleibt also. Der Toolbar-Viewport startet sichtbar
außerhalb des Bildschirms, sein erstes Bild läuft also und meldet das Fenster an. Beim Neu
verbinden schließt egui den Viewport während *verbindet*; das neue Fenster meldet sich selbst
wieder an, das alte Handle verwirft der Wächter über `IsWindow`.

## Neue Befunde

### I2-N1 – Niedrig – Geheimniserkennung kennt die Aliasse `/gw:` und `/pass-the-hash:` und den Gateway-Teil `bearer:` nicht

`src/validate.rs:83-89`, Folgen in `src/import.rs:120-124`; Zusagen in `README.md:19-20` und
`docs/architecture.md:84-86`

FreeRDP 3 definiert `/gateway:` mit dem Alias `gw` und den geheimen Teilen `p:`, `access-token:`
und `bearer:<oauth2-bearer-token>`, dazu `/pth:` mit dem Alias `pass-the-hash`
(`client/common/cmdline.h`); Name und Alias gelten beim Zerlegen gleich
(`winpr/libwinpr/utils/cmdline.c`). `validate::secret` prüft nur die Namen `gateway`/`g` und
`pth` und bei `/gateway:` nur `p:`, `password:` und `access-token:`.

Folge: `/gw:g:gw.example.internal,u:u,p:geheim`, `/gateway:g:gw.example.internal,bearer:geheim`
und `/pass-the-hash:geheim` bestehen die Validierung und stehen im Klartext in `config.toml`. Der
Import übernimmt `/gw:…` als weiteres Argument und zeigt es im Hinweis „Als weitere Argumente
übernommen: …“ im Klartext an. Das README sagt dagegen, ein Passwort „auch für Gateway oder Proxy“
werde nie übernommen. Belegt durch `secret_aliases_are_recognised` (schlägt fehl). Für den
Auftraggeber derzeit ohne Gateway, deshalb niedrig.

Vorschlag: `gw` und `pass-the-hash` als Namen, `bearer:` als Gateway-Schlüssel aufnehmen; die
Liste mit einem Test gegen die Optionen aus `cmdline.h` absichern. Zu erwägen: `/gat:` (veraltetes
Access-Token, nur mit `WITH_FREERDP_DEPRECATED_COMMANDLINE`) und `/reconnect-cookie:`
(Sitzungs-Cookie).

### I2-N2 – Niedrig – Beim Import bleibt ein Gateway-Passwort mit Komma teilweise stehen

`src/validate.rs:76-81`, `src/import.rs:120-124`

FreeRDP erlaubt in Kommalisten Werte mit Komma, wenn sie in `'…'` oder `"…"` stehen oder das
Komma mit `\` maskiert ist (`CommandLineParseCommaSeparatedValuesEx` in
`winpr/libwinpr/utils/cmdline.c`). `secret` trennt an jedem Komma und entfernt nur das Element,
das mit `p:` beginnt; der Rest bleibt.

Fehlerszenario: Import von `/gateway:g:gw.example.internal,p:'ge,heim'` ergibt das weitere
Argument `/gateway:g:gw.example.internal,heim'`; es besteht die Validierung und wird gespeichert,
ein Teil des Passworts steht in `config.toml`. Ebenso mit `p:ge\,heim`, und mit `p:"ge,heim"`,
weil `import::split` die doppelten Anführungszeichen schon entfernt. In der Einstellungsseite
wird das ganze Argument abgelehnt, dort entsteht kein Leck. Belegt durch
`import_never_keeps_part_of_a_gateway_password` (schlägt fehl).

Vorschlag: Beim Import das ganze Argument verwerfen, sobald es ein Geheimnis enthält (einfach und
sicher), oder beim Zerlegen Anführungszeichen und `\` wie FreeRDP beachten.

### I2-N3 – Niedrig – Statusanzeige des gespeicherten Passworts widerspricht in zwei Fällen dem Plan

`src/ui/editor.rs:269-270`, `src/ui/editor.rs:294-298`, `src/credentials.rs:102-117`,
`src/ui/mod.rs:548-549`

* *Entfernen* geklickt, danach ein neues Passwort eingegeben: Die Seite zeigt weiter „Wird beim
  Speichern entfernt.“ (`forget_password` hat in der Statuswahl Vorrang). `plan` schreibt aber das
  neue Passwort an dasselbe Ziel und entfernt nichts. Zurücknehmen lässt sich *Entfernen* auf der
  Seite nicht.
* Neues Profil (Import, `index == None`), dessen Ziel schon einen Eintrag hat, den kein anderes
  Profil nutzt (etwa nach einem fehlgeschlagenen Entfernen oder aus einem zweiten Fenestra): Die
  Seite bietet *Entfernen* an und meldet „Wird beim Speichern entfernt.“; `save_editor` setzt
  `old` nur für bestehende Profile, der Plan entfernt nichts.

Belegt durch `forget_and_a_typed_password_store_the_password` und
`forget_on_a_new_profile_removes_nothing` (beide bestehen und zeigen den Plan). Ursache: Die
Statustexte bilden die Entscheidung von `PasswordChange::plan` ein zweites Mal nach, ohne Test.

Vorschlag: Den Status aus dem Plan ableiten (etwa eine getestete Beschreibung je `Step`), oder das
Passwortfeld nach *Entfernen* sperren und *Entfernen* nur bei bestehenden Profilen anbieten.

### I2-N4 – Niedrig – Warnung „Gespeichert, aber nicht entfernt“ verschwindet bei „Speichern und verbinden“

`src/ui/mod.rs:1136-1137`, `src/ui/mod.rs:1086-1090`, `src/ui/mod.rs:413`

`save_editor` gibt die Warnung zurück, wenn ein alter Eintrag nicht entfernt werden konnte, und
sie landet in `self.notice`. Bei *Speichern und verbinden* startet das nächste Bild über
`pending_connect` die Verbindung, und `connect` setzt bei Erfolg `self.notice = None`. Der Nutzer
erfährt nicht, dass der alte Eintrag liegen geblieben ist.

Vorschlag: Die Warnung beim Verbinden nicht überschreiben (etwa nur Fehlermeldungen löschen).

## Was für 8.5 fehlt

Keine Punkte offen.

Empfohlen, ohne Einfluss auf das Bestehen: I2-N1 und der Rest von I1-N9 (Passwortdialog mit
`kit::password_field`) sind mit wenig Aufwand mitzunehmen; I2-N2 durch Verwerfen des ganzen
Arguments beim Import. Die Tests aus `review-tests/initial_attempt_2.rs` gehören in die
regulären Suites, besonders der zu I1-N5 (`read_log`), für den es noch keinen regulären Test gibt.
