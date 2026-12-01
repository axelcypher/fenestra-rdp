//! The settings of one connection: a page with a card per area (connection, display, local
//! devices, toolbar, more) and the command line it results in.

use std::sync::Arc;

use eframe::egui::{self, RichText, Ui};

use super::kit::{self, Tone};
use super::theme::{self, palette};
use crate::config::{
    Audio, CertificateMode, DEFAULT_PORT, DisplayMode, Drive, PasswordMode, Position, Profile, ToolbarMode,
};
use crate::credentials::{self, CredentialStore};
use crate::monitors::Monitor;
use crate::secret::Secret;
use crate::validate::{self, Field, Problem};

/// What the user chose at the bottom of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Cancel,
    Save,
    SaveAndConnect,
    /// Asks FreeRDP for the monitors.
    QueryMonitors,
}

/// The monitors as far as they are known.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MonitorList {
    #[default]
    Unknown,
    Loading,
    Loaded(Vec<Monitor>),
    Failed(String),
}

/// A profile being edited.
#[derive(Debug)]
pub struct Editor {
    /// Its place in the list; `None` for a new profile.
    pub index: Option<usize>,
    /// The profile as it was when the page opened.
    pub original: Profile,
    pub profile: Profile,
    port: String,
    extra: String,
    monitors: String,
    width: String,
    height: String,
    pos_x: String,
    pos_y: String,
    /// A new password, stored on save.
    pub password: Secret,
    /// Whether the stored password is removed on save.
    pub forget_password: bool,
    /// Whether a password is stored for the user and host the page opened with.
    stored: Result<bool, String>,
    /// Another profile that uses the same stored password (it then stays when this one lets go).
    pub shared_with: Option<String>,
    /// Whether a session of this profile runs (offers "save and reconnect").
    pub running: bool,
    /// A remark after an action (for example a failed save).
    pub message: Option<(Tone, String)>,
}

/// A number field as text: empty for `None`.
fn text_of<T: ToString>(value: Option<T>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

impl Editor {
    pub fn new(index: Option<usize>, profile: Profile, store: &Arc<dyn CredentialStore>) -> Self {
        let stored = if profile.username.trim().is_empty() || profile.host.trim().is_empty() {
            Ok(false)
        } else {
            store.exists(&credentials::target(&profile)).map_err(|e| e.to_string())
        };
        let d = &profile.display;
        Self {
            index,
            original: profile.clone(),
            port: text_of(profile.port),
            extra: profile.extra_args.join("\n"),
            monitors: d.monitors.iter().map(u32::to_string).collect::<Vec<_>>().join(","),
            width: text_of(d.width),
            height: text_of(d.height),
            pos_x: text_of(d.position.map(|p| p.x)),
            pos_y: text_of(d.position.map(|p| p.y)),
            profile,
            password: Secret::with_capacity(),
            forget_password: false,
            stored,
            shared_with: None,
            running: false,
            message: None,
        }
    }

    /// Whether the stored password moves along when user or host change: an existing profile
    /// that had its password stored (as `old` in `credentials::PasswordChange`).
    fn can_move(&self) -> bool {
        self.index.is_some() && self.original.password == PasswordMode::Stored
    }

    /// Whether the page offers *Entfernen*: only an existing profile has an entry of its own to
    /// remove (the plan removes nothing for a new one), and a typed password replaces it anyway.
    fn can_remove(&self) -> bool {
        self.can_move() && matches!(self.stored, Ok(true)) && self.password.is_empty()
    }

    /// What happens to the stored password on save, in the words of the page. Follows
    /// `credentials::PasswordChange::plan`: a typed password wins over *Entfernen*, an entry
    /// another profile uses stays.
    fn password_status(&self) -> (Tone, String) {
        let can_move = self.can_move();
        let kept_for = |name: &String| format!("„{name}“ nutzt dasselbe Passwort; es bleibt gespeichert.");
        if self.profile.password == PasswordMode::Ask {
            return match (&self.stored, &self.shared_with) {
                (Ok(true), Some(other)) if can_move => (Tone::Info, kept_for(other)),
                (Ok(true), None) if can_move => (
                    Tone::Warning,
                    "Das gespeicherte Passwort wird beim Speichern entfernt; FreeRDP fragt dann bei jeder Verbindung."
                        .to_owned(),
                ),
                _ => (Tone::Info, "FreeRDP fragt bei jeder Verbindung nach dem Passwort.".to_owned()),
            };
        }
        let target = credentials::target(&self.profile);
        let same_place = credentials::same_target(&credentials::target(&self.original), &target);
        match (&self.stored, &self.shared_with) {
            _ if !self.password.is_empty() => {
                (Tone::Info, format!("Das neue Passwort wird beim Speichern als {target} abgelegt."))
            }
            (_, Some(other)) if self.forget_password => (Tone::Info, kept_for(other)),
            _ if self.forget_password => (Tone::Warning, "Wird beim Speichern entfernt.".to_owned()),
            (Err(e), _) => (Tone::Error, e.clone()),
            (Ok(true), _) if same_place => (Tone::Ok, format!("In der Anmeldeinformationsverwaltung als {target}")),
            (Ok(true), Some(other)) if can_move => (
                Tone::Info,
                format!("Wird beim Speichern nach {target} kopiert; „{other}“ nutzt weiter den bisherigen Eintrag."),
            ),
            (Ok(true), None) if can_move => (Tone::Info, format!("Wird beim Speichern nach {target} verschoben.")),
            _ => (Tone::Warning, "Noch nicht gespeichert. Fenestra fragt beim Verbinden einmal.".to_owned()),
        }
    }

    /// Takes the text fields into the profile; problems of the number fields are returned.
    pub fn apply_fields(&mut self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let p = &mut self.profile;
        p.port = match self.port.trim() {
            "" => None,
            t => match t.parse::<u16>() {
                Ok(DEFAULT_PORT) => None,
                Ok(port) => Some(port),
                Err(_) => {
                    problems.push(Problem {
                        field: Field::Host,
                        message: "Der Port ist keine Zahl zwischen 1 und 65535.".into(),
                    });
                    p.port
                }
            },
        };
        p.extra_args = self.extra.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
        let number = |text: &str, problems: &mut Vec<Problem>, what: &str| -> Option<u32> {
            let t = text.trim();
            if t.is_empty() {
                return None;
            }
            t.parse().map_or_else(
                |_| {
                    problems.push(Problem { field: Field::Size, message: format!("{what} ist keine Zahl.") });
                    None
                },
                Some,
            )
        };
        p.display.width = number(&self.width, &mut problems, "Die Breite");
        p.display.height = number(&self.height, &mut problems, "Die Höhe");
        p.display.position = match (self.pos_x.trim().parse::<i32>(), self.pos_y.trim().parse::<i32>()) {
            (Ok(x), Ok(y)) => Some(Position { x, y }),
            _ if self.pos_x.trim().is_empty() && self.pos_y.trim().is_empty() => None,
            _ => {
                problems
                    .push(Problem { field: Field::Size, message: "Die Position braucht X und Y als Zahlen.".into() });
                p.display.position
            }
        };
        let mut ids = Vec::new();
        for part in self.monitors.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match part.parse::<u32>() {
                Ok(id) if !ids.contains(&id) => ids.push(id),
                Ok(_) => {}
                Err(_) => problems
                    .push(Problem { field: Field::Size, message: format!("Monitor „{part}“ ist keine Nummer.") }),
            }
        }
        p.display.monitors = ids;
        problems
    }

    /// All problems: the number fields, the profile, the new password.
    pub fn problems(&mut self, others: &[Profile]) -> Vec<Problem> {
        let mut found = self.apply_fields();
        found.extend(validate::problems(&self.profile, others));
        if let Some(why) = self.password.problem() {
            found.push(Problem { field: Field::Username, message: why.to_owned() });
        }
        found
    }

    /// Draws the page; returns what the user chose.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        others: &[Profile],
        monitors: &MonitorList,
        program: &str,
        exe: &str,
        has_icons: bool,
    ) -> Option<Action> {
        let mut action = None;
        let problems = self.problems(others);
        let problem = |field: Field| problems.iter().find(|p| p.field == field).map(|p| p.message.as_str());
        ui.horizontal(|ui| {
            if kit::icon_button(ui, theme::icon::BACK, "‹", "Zurück zur Liste", has_icons).clicked() {
                action = Some(Action::Cancel);
            }
            let title = if self.profile.name.trim().is_empty() { "Neue Verbindung" } else { self.profile.name.trim() };
            kit::page_header(ui, title, "");
        });
        if let Some((tone, text)) = &self.message {
            kit::notice(ui, *tone, |ui| ui.label(text.as_str()));
        }

        let bottom = egui::TopBottomPanel::bottom("editor-actions")
            .frame(egui::Frame::new().fill(palette().bg).inner_margin(egui::Margin::symmetric(0, 8)));
        bottom.show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                let ok = problems.is_empty();
                ui.add_enabled_ui(ok, |ui| {
                    let label = if self.running { "Speichern und neu verbinden" } else { "Speichern und verbinden" };
                    if kit::primary(ui, label).clicked() {
                        action = Some(Action::SaveAndConnect);
                    }
                    if kit::button(ui, "Speichern").clicked() {
                        action = Some(Action::Save);
                    }
                });
                if kit::button(ui, "Verwerfen").clicked() {
                    action = Some(Action::Cancel);
                }
                if let Some(first) = problems.first() {
                    let more = if problems.len() > 1 {
                        format!(" (und {} weitere)", problems.len() - 1)
                    } else {
                        String::new()
                    };
                    ui.label(
                        RichText::new(format!("{}{more}", first.message))
                            .size(theme::SMALL_SIZE)
                            .color(palette().error),
                    );
                }
            });
        });

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(theme::CONTENT_MAX_WIDTH));
            self.connection(ui, &problem);
            if let Some(a) = self.display(ui, monitors, &problem) {
                action = Some(a);
            }
            self.resources(ui, &problem);
            self.toolbar(ui);
            self.more(ui, &problem, program, exe);
            ui.add_space(theme::GROUP_GAP * 2.0);
        });
        action
    }

    fn connection<'a>(&mut self, ui: &mut Ui, problem: &impl Fn(Field) -> Option<&'a str>) {
        kit::section_title(ui, "Verbindung");
        kit::card(ui, |ui| {
            let p = &mut self.profile;
            kit::row(ui, "Name", Some("So heißt die Verbindung in der Liste."), problem(Field::Name), |ui| {
                ui.add(kit::field(&mut p.name).desired_width(280.0));
            });
            kit::row(ui, "Rechner", Some("Name oder IP-Adresse"), problem(Field::Host), |ui| {
                ui.add(kit::field(&mut p.host).desired_width(220.0).hint_text("pc.example.internal"));
                ui.label("Port");
                ui.add(kit::field(&mut self.port).desired_width(60.0).hint_text("3389"));
            });
            kit::row(ui, "Benutzer", Some("user, user@domäne oder DOMÄNE\\user"), problem(Field::Username), |ui| {
                ui.add(kit::field(&mut p.username).desired_width(280.0));
            });
            kit::row(ui, "Domäne", Some("Leer lassen, wenn keine nötig ist."), problem(Field::Domain), |ui| {
                ui.add(kit::field(&mut p.domain).desired_width(280.0));
            });
            kit::separator(ui);
            kit::row(ui, "Passwort", None, None, |ui| {
                ui.radio_value(&mut p.password, PasswordMode::Stored, "Gespeichert");
                ui.radio_value(&mut p.password, PasswordMode::Ask, "Jedes Mal fragen");
            });
            let (tone, text) = self.password_status();
            let color = if tone == Tone::Info && self.profile.password == PasswordMode::Ask {
                palette().weak
            } else {
                tone.color()
            };
            kit::row(ui, "", None, None, |ui| {
                ui.label(RichText::new(text).size(theme::SMALL_SIZE).color(color));
            });
            if self.profile.password == PasswordMode::Stored {
                kit::row(ui, "Neues Passwort", Some("Leer lassen, um das gespeicherte zu behalten."), None, |ui| {
                    kit::password_field(ui, &mut self.password, 220.0);
                    if !self.password.is_empty() {
                        self.forget_password = false;
                    }
                    if self.can_remove() {
                        if !self.forget_password && kit::danger(ui, "Entfernen").clicked() {
                            self.forget_password = true;
                        } else if self.forget_password && kit::button(ui, "Behalten").clicked() {
                            self.forget_password = false;
                        }
                    }
                });
            }
            let p = &mut self.profile;
            kit::separator(ui);
            kit::row(ui, "Zertifikat", Some(certificate_help(p.certificate)), None, |ui| {
                egui::ComboBox::from_id_salt("certificate")
                    .selected_text(certificate_label(p.certificate))
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for mode in [CertificateMode::Ask, CertificateMode::Tofu, CertificateMode::Ignore] {
                            ui.selectable_value(&mut p.certificate, mode, certificate_label(mode));
                        }
                    });
            });
        });
    }

    fn display<'a>(
        &mut self,
        ui: &mut Ui,
        monitors: &MonitorList,
        problem: &impl Fn(Field) -> Option<&'a str>,
    ) -> Option<Action> {
        let mut action = None;
        kit::section_title(ui, "Anzeige");
        kit::card(ui, |ui| {
            let d = &mut self.profile.display;
            kit::row(ui, "Modus", None, None, |ui| {
                ui.radio_value(&mut d.mode, DisplayMode::Fullscreen, "Vollbild");
                ui.radio_value(&mut d.mode, DisplayMode::Window, "Fenster");
            });
            kit::row(
                ui,
                "Monitore",
                Some("FreeRDPs Nummern, mehrere mit Komma. Leer: der Monitor, den FreeRDP wählt."),
                None,
                |ui| {
                    ui.add(kit::field(&mut self.monitors).desired_width(120.0).hint_text("z. B. 2"));
                    match monitors {
                        MonitorList::Unknown | MonitorList::Failed(_) => {
                            if kit::button(ui, "Monitore abfragen").clicked() {
                                action = Some(Action::QueryMonitors);
                            }
                        }
                        MonitorList::Loading => {
                            ui.spinner();
                        }
                        MonitorList::Loaded(_) => {}
                    }
                },
            );
            match monitors {
                MonitorList::Loaded(list) => {
                    let mut chosen: Vec<u32> = self.monitors.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    let mut changed = false;
                    for m in list {
                        let mut on = chosen.contains(&m.id);
                        kit::row(ui, "", None, None, |ui| {
                            if ui.checkbox(&mut on, m.label()).changed() {
                                changed = true;
                            }
                        });
                        if on && !chosen.contains(&m.id) {
                            chosen.push(m.id);
                        } else if !on {
                            chosen.retain(|id| *id != m.id);
                        }
                    }
                    if changed {
                        chosen.sort_unstable();
                        self.monitors = chosen.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
                    }
                }
                MonitorList::Failed(e) => {
                    kit::row(ui, "", None, None, |ui| {
                        ui.label(RichText::new(e).size(theme::SMALL_SIZE).color(palette().warning));
                    });
                }
                _ => {}
            }
            kit::switch_row(
                ui,
                "Über alle Monitore",
                Some("Eine Sitzung über alle gewählten Monitore (/multimon)."),
                &mut d.span,
            );
            kit::separator(ui);
            kit::row(ui, "Größe", Some("In Pixeln; leer: Standard von FreeRDP."), problem(Field::Size), |ui| {
                ui.add(kit::field(&mut self.width).desired_width(64.0).hint_text("Breite"));
                ui.label("×");
                ui.add(kit::field(&mut self.height).desired_width(64.0).hint_text("Höhe"));
            });
            kit::row(
                ui,
                "Fensterposition",
                Some("Linke obere Ecke auf dem Bildschirm; leer: Windows entscheidet."),
                None,
                |ui| {
                    ui.add(kit::field(&mut self.pos_x).desired_width(64.0).hint_text("X"));
                    ui.label(",");
                    ui.add(kit::field(&mut self.pos_y).desired_width(64.0).hint_text("Y"));
                },
            );
            kit::switch_row(
                ui,
                "Auflösung anpassen",
                Some("Die Sitzung folgt der Fenstergröße (/dynamic-resolution)."),
                &mut d.dynamic_resolution,
            );
            kit::switch_row(
                ui,
                "Skalieren",
                Some("Das Bild wird ins Fenster skaliert (/smart-sizing)."),
                &mut d.smart_sizing,
            );
        });
        action
    }

    fn resources<'a>(&mut self, ui: &mut Ui, problem: &impl Fn(Field) -> Option<&'a str>) {
        kit::section_title(ui, "Lokale Geräte");
        kit::card(ui, |ui| {
            let r = &mut self.profile.resources;
            kit::switch_row(
                ui,
                "Zwischenablage",
                Some("Kopieren und Einfügen zwischen den Rechnern."),
                &mut r.clipboard,
            );
            kit::row(ui, "Ton", None, None, |ui| {
                ui.radio_value(&mut r.audio, Audio::Local, "Hier abspielen");
                ui.radio_value(&mut r.audio, Audio::Remote, "Am entfernten Rechner");
                ui.radio_value(&mut r.audio, Audio::Off, "Aus");
            });
            kit::switch_row(ui, "Mikrofon", Some("Das Mikrofon dieses Rechners in der Sitzung."), &mut r.microphone);
            kit::switch_row(ui, "Persönlicher Ordner", Some("Als Laufwerk in der Sitzung."), &mut r.home_drive);
            kit::row(
                ui,
                "Weitere Laufwerke",
                Some("Name in der Sitzung und lokaler Ordner."),
                problem(Field::Drives),
                |ui| {
                    if kit::button(ui, "Laufwerk hinzufügen").clicked() {
                        r.drives.push(Drive::default());
                    }
                },
            );
            let mut remove = None;
            for (i, drive) in r.drives.iter_mut().enumerate() {
                kit::row(ui, "", None, None, |ui| {
                    ui.add(kit::field(&mut drive.name).desired_width(100.0).hint_text("Name"));
                    ui.add(kit::field(&mut drive.path).desired_width(240.0).hint_text(r"D:\Daten"));
                    if kit::danger(ui, "Entfernen").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                r.drives.remove(i);
            }
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        kit::section_title(ui, "Toolbar");
        kit::card(ui, |ui| {
            let t = &mut self.profile.toolbar;
            kit::row(ui, "Während der Verbindung", Some("Oben mittig über der Sitzung."), None, |ui| {
                ui.radio_value(t, ToolbarMode::AutoHide, "Automatisch ausblenden");
                ui.radio_value(t, ToolbarMode::Pinned, "Immer zeigen");
                ui.radio_value(t, ToolbarMode::Off, "Aus");
            });
        });
    }

    fn more<'a>(&mut self, ui: &mut Ui, problem: &impl Fn(Field) -> Option<&'a str>, program: &str, exe: &str) {
        kit::section_title(ui, "Erweitert");
        kit::card(ui, |ui| {
            kit::row(
                ui,
                "Weitere Argumente",
                Some("Eines pro Zeile, z. B. /gfx:AVC444"),
                problem(Field::ExtraArgs),
                |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.extra)
                            .desired_rows(3)
                            .desired_width(360.0)
                            .font(egui::TextStyle::Monospace),
                    );
                },
            );
            kit::separator(ui);
            let with_password = self.profile.password == PasswordMode::Stored;
            let line = crate::args::preview(program, &crate::args::arguments(&self.profile), with_password);
            kit::row(
                ui,
                "Befehlszeile",
                Some("So startet Fenestra FreeRDP; das Passwort geht über stdin, nicht über die Befehlszeile."),
                None,
                |ui| {
                    let mut shown = line.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut shown)
                            .desired_rows(2)
                            .desired_width(420.0)
                            .font(egui::TextStyle::Monospace)
                            .interactive(true),
                    );
                },
            );
            if !self.profile.name.trim().is_empty() {
                let shortcut = format!("\"{exe}\" --connect \"{}\"", self.profile.name.trim());
                kit::row(
                    ui,
                    "Verknüpfung",
                    Some("Ziel für eine Desktop-Verknüpfung, die direkt verbindet."),
                    None,
                    |ui| {
                        let mut shown = shortcut.clone();
                        ui.add(kit::field(&mut shown).desired_width(360.0).font(egui::TextStyle::Monospace));
                        if kit::button(ui, "Kopieren").clicked() {
                            ui.ctx().copy_text(shortcut.clone());
                        }
                    },
                );
            }
        });
    }
}

fn certificate_label(mode: CertificateMode) -> &'static str {
    match mode {
        CertificateMode::Ask => "Nachfragen",
        CertificateMode::Tofu => "Beim ersten Mal vertrauen",
        CertificateMode::Ignore => "Nicht prüfen",
    }
}

fn certificate_help(mode: CertificateMode) -> &'static str {
    match mode {
        CertificateMode::Ask => "FreeRDP fragt bei einem unbekannten oder geänderten Zertifikat.",
        CertificateMode::Tofu => "Das erste Zertifikat gilt; fragt nur, wenn es sich ändert (/cert:tofu).",
        CertificateMode::Ignore => "Unsicher: kein Schutz gegen einen Angreifer dazwischen (/cert:ignore).",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemoryStore;

    fn store() -> Arc<dyn CredentialStore> {
        Arc::new(MemoryStore::default())
    }

    #[test]
    fn text_fields_go_into_the_profile() {
        let profile = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), ..Profile::default() };
        let mut e = Editor::new(None, profile, &store());
        e.port = "3390".into();
        e.width = "1915".into();
        e.height = "1000".into();
        e.pos_x = "1920".into();
        e.pos_y = "0".into();
        e.monitors = "2, 1, 2".into();
        e.extra = "/gfx:AVC444\n\n  -wallpaper  ".into();
        assert!(e.problems(&[]).is_empty());
        let d = &e.profile.display;
        assert_eq!(e.profile.port, Some(3390));
        assert_eq!((d.width, d.height), (Some(1915), Some(1000)));
        assert_eq!(d.position, Some(Position { x: 1920, y: 0 }));
        assert_eq!(d.monitors, [2, 1]);
        assert_eq!(e.profile.extra_args, ["/gfx:AVC444", "-wallpaper"]);
        e.port = "3389".into();
        e.apply_fields();
        assert_eq!(e.profile.port, None, "the default port is not written");
    }

    #[test]
    fn broken_numbers_are_problems() {
        let profile = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), ..Profile::default() };
        let mut e = Editor::new(None, profile, &store());
        e.port = "x".into();
        e.width = "breit".into();
        e.pos_x = "1".into();
        e.monitors = "a".into();
        let found = e.problems(&[]);
        assert_eq!(found.len(), 4, "{found:?}");
    }

    #[test]
    fn a_password_with_a_line_break_is_refused() {
        let profile = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), ..Profile::default() };
        let mut e = Editor::new(None, profile, &store());
        e.password.text_mut().push_str("a\nb");
        assert_eq!(e.problems(&[]).len(), 1);
    }

    /// I2-N3: the status says what `credentials::PasswordChange::plan` does.
    #[test]
    fn the_password_status_follows_the_plan() {
        let s = store();
        let profile = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), ..Profile::default() };
        s.write(&credentials::target(&profile), "u", &Secret::new("pw".into())).unwrap();

        let mut e = Editor::new(Some(0), profile.clone(), &s);
        assert_eq!(e.password_status().0, Tone::Ok);
        assert!(e.can_remove());
        e.forget_password = true;
        assert_eq!(e.password_status().1, "Wird beim Speichern entfernt.");
        e.shared_with = Some("B".into());
        assert!(e.password_status().1.contains("„B“"), "a shared entry stays");
        // A typed password wins over *Entfernen* (the plan writes it, removes nothing).
        e.password.text_mut().push_str("neu");
        assert!(e.password_status().1.starts_with("Das neue Passwort"));
        assert!(!e.can_remove());

        // A new profile offers no *Entfernen* (the plan has no old entry to remove).
        let e = Editor::new(None, profile.clone(), &s);
        assert!(!e.can_remove());

        // A changed user moves the entry; *Jedes Mal fragen* removes it.
        let mut e = Editor::new(Some(0), profile, &s);
        e.profile.username = "v".into();
        assert!(e.password_status().1.contains("verschoben"));
        e.profile.password = PasswordMode::Ask;
        assert_eq!(e.password_status().0, Tone::Warning);
    }

    #[test]
    fn the_stored_password_is_found() {
        let s = store();
        let profile = Profile { name: "A".into(), host: "pc".into(), username: "u".into(), ..Profile::default() };
        s.write(&credentials::target(&profile), "u", &Secret::new("pw".into())).unwrap();
        let e = Editor::new(Some(0), profile, &s);
        assert_eq!(e.stored, Ok(true));
    }
}
