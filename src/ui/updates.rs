//! Updates in the window ([`crate::update`]): the announcement on the list, the button in its
//! header, the section on the general page, the confirmation dialog and the restart after an
//! installation.

use std::path::Path;
use std::sync::Arc;

use eframe::egui::{self, RichText, ViewportCommand};

use super::icons::Icon;
use super::kit::{self, Kind, Tone};
use super::theme::{self, palette};
use super::{App, Notice, version};
use crate::config::{UpdateChannel, UpdateSettings};
use crate::credentials::CredentialStore;
use crate::platform;
use crate::update::updater::{Activity, Handle, LocalSystem, Status, Updater, unix_now};
use crate::update::{self, CREDENTIAL, CREDENTIAL_COMMAND, RELEASES_PAGE, Version};

/// The intervals offered (hours, label).
const INTERVALS: [(u32, &str); 7] = [
    (1, "jede Stunde"),
    (3, "alle 3 Stunden"),
    (6, "alle 6 Stunden"),
    (12, "alle 12 Stunden"),
    (24, "täglich"),
    (72, "alle 3 Tage"),
    (168, "wöchentlich"),
];

/// Starts the updater; `config_path` is the configuration file (`update.json` goes next to it).
pub(super) fn start(
    settings: UpdateSettings,
    store: Arc<dyn CredentialStore>,
    config_path: Option<&Path>,
    ctx: &egui::Context,
) -> Handle {
    let ctx = ctx.clone();
    let state = config_path.and_then(Path::parent).map(|dir| dir.join("update.json"));
    Handle::start(Updater::new(
        settings,
        Version::running(),
        platform::http_client(),
        Box::new(LocalSystem::new(store)),
        state,
        Arc::new(move || ctx.request_repaint()),
    ))
}

/// What the header of the list offers for updates.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Offer {
    Nothing,
    /// A new version to look at.
    Update(String),
    /// An installed version waits for the restart; usable once no connection runs.
    Restart {
        usable: bool,
    },
}

/// The offer for the header: after an installation only the restart (no second download of the
/// same version), else the version found.
fn offer(restart_pending: bool, connections: bool, available: Option<&str>) -> Offer {
    match (restart_pending, available) {
        (true, _) => Offer::Restart { usable: !connections },
        (false, Some(version)) => Offer::Update(version.to_owned()),
        (false, None) => Offer::Nothing,
    }
}

/// The label of an interval.
fn interval_label(hours: u32) -> String {
    INTERVALS
        .iter()
        .find(|(h, _)| *h == hours)
        .map_or_else(|| format!("alle {hours} Stunden"), |(_, l)| (*l).to_owned())
}

/// What the activity shows: a line, and the progress of a download.
fn activity_line(status: &Status) -> Option<(String, Option<f32>)> {
    match status.activity {
        Activity::Idle => None,
        Activity::Checking => Some(("Sucht nach einer neuen Version …".to_owned(), None)),
        Activity::Downloading => {
            // German numbers: a decimal comma.
            let mb = |b: u64| format!("{:.1}", b as f64 / (1024.0 * 1024.0)).replace('.', ",");
            Some(match status.total.filter(|t| *t > 0) {
                Some(total) => (
                    format!("Lädt {} von {} MB …", mb(status.downloaded), mb(total)),
                    Some((status.downloaded as f64 / total as f64).clamp(0.0, 1.0) as f32),
                ),
                None => (format!("Lädt {} MB …", mb(status.downloaded)), Some(0.0)),
            })
        }
        Activity::Installing => Some(("Setzt die neue Version ein …".to_owned(), Some(1.0))),
    }
}

fn show_activity(ui: &mut egui::Ui, status: &Status) {
    if let Some((line, progress)) = activity_line(status) {
        match progress {
            Some(p) => {
                kit::progress(ui, &line, p, 320.0);
            }
            None => {
                ui.horizontal(|ui| {
                    kit::spinner(ui);
                    ui.label(line);
                });
            }
        }
    }
}

fn error_line(ui: &mut egui::Ui, text: &str, tone: Tone) {
    ui.add(egui::Label::new(RichText::new(text).size(theme::SMALL_SIZE).color(tone.color())).wrap());
}

impl App {
    /// Opens the confirmation dialog (the announcement counts as seen).
    fn ask_update(&mut self) {
        self.update_dialog = true;
        self.updates.dismiss();
    }

    /// The announcement of a version found for the first time, on top of the list.
    pub(super) fn update_notice(&mut self, ui: &mut egui::Ui) {
        if self.restart_pending.is_some() {
            return;
        }
        let Some(version) = self.updates.status().announce else { return };
        kit::notice(ui, Tone::Info, |ui| {
            ui.label(format!("Fenestra {version} ist da."));
            ui.horizontal(|ui| {
                if kit::primary(ui, "Ansehen …").clicked() {
                    self.ask_update();
                }
                if kit::button(ui, "Später").clicked() {
                    self.updates.dismiss();
                }
            });
        });
        ui.add_space(6.0);
    }

    /// The button in the header of the list while a new version is offered, or installed and
    /// waiting for a restart.
    pub(super) fn update_button(&mut self, ui: &mut egui::Ui) {
        let available = self.updates.status().available.map(|r| r.version);
        match offer(self.restart_pending.is_some(), !self.sessions.is_empty(), available.as_deref()) {
            Offer::Nothing => {}
            Offer::Update(version) => {
                if kit::icon_text_button(ui, Icon::Refresh, &format!("Update {version}"))
                    .on_hover_text("Neue Version ansehen")
                    .clicked()
                {
                    self.ask_update();
                }
            }
            Offer::Restart { usable } => {
                if restart_button(ui, usable) {
                    self.restart_now(ui.ctx());
                }
            }
        }
    }

    /// The section „Updates“ of the general page; changes go into `settings`. Returns whether
    /// something was changed.
    pub(super) fn update_section(&mut self, ui: &mut egui::Ui, settings: &mut UpdateSettings) -> bool {
        let status = self.updates.status();
        let mut changed = false;
        kit::section_title(ui, "Updates");
        kit::card(ui, |ui| {
            kit::row(
                ui,
                "Neue Versionen",
                Some("Fenestra fragt GitHub; geladen wird erst, wenn du bestätigst."),
                None,
                |ui| {
                    let before = settings.clone();
                    if kit::radio(ui, !settings.enabled, "Aus").clicked() {
                        settings.enabled = false;
                    }
                    let stable = settings.enabled && settings.channel == UpdateChannel::Stable;
                    if kit::radio(ui, stable, "Releases").clicked() {
                        settings.enabled = true;
                        settings.channel = UpdateChannel::Stable;
                    }
                    let pre = settings.enabled && settings.channel == UpdateChannel::Prerelease;
                    if kit::radio(ui, pre, "Auch Vorabversionen").clicked() {
                        settings.enabled = true;
                        settings.channel = UpdateChannel::Prerelease;
                    }
                    changed |= *settings != before;
                },
            );
            if settings.enabled {
                kit::row(ui, "Suchen", None, None, |ui| {
                    let selected = interval_label(settings.interval_hours);
                    kit::combo(ui, "update-interval", &selected, 180.0, |ui| {
                        for (hours, label) in INTERVALS {
                            changed |= kit::choice(ui, &mut settings.interval_hours, hours, label).changed();
                        }
                    });
                });
            }
        });
        ui.add_space(6.0);
        kit::card(ui, |ui| {
            kit::row(ui, "Installiert", None, None, |ui| {
                ui.label(version());
            });
            let installed = self.restart_pending.as_ref().map(|(_, v)| v.clone());
            kit::row(ui, "Stand", None, None, |ui| match (&status.available, status.last_check) {
                _ if installed.is_some() => {
                    let version = installed.as_deref().unwrap_or_default();
                    ui.label(
                        RichText::new(format!("Version {version} ist installiert und gilt nach dem Neustart"))
                            .color(palette().accent),
                    );
                    if restart_button(ui, self.sessions.is_empty()) {
                        self.restart_now(ui.ctx());
                    }
                }
                (Some(release), _) => {
                    ui.label(RichText::new(format!("Version {} ist da", release.version)).color(palette().accent));
                    if kit::primary(ui, "Ansehen …").clicked() {
                        self.ask_update();
                    }
                }
                (None, Some(checked)) => {
                    ui.label(format!("Aktuell (geprüft {})", update::ago(checked, unix_now())));
                }
                (None, None) => {
                    ui.label(RichText::new("Noch nicht geprüft").color(palette().weak));
                }
            });
            if status.activity != Activity::Idle || status.last_error.is_some() {
                kit::row(ui, "", None, None, |ui| {
                    ui.vertical(|ui| {
                        show_activity(ui, &status);
                        if let Some(e) = &status.last_error {
                            error_line(ui, e, Tone::Warning);
                        }
                    });
                });
            }
            kit::row(ui, "Zugang", None, None, |ui| match status.token {
                Some(true) => {
                    ui.label(format!("Token aus {CREDENTIAL} wird genutzt"));
                }
                Some(false) => {
                    ui.vertical(|ui| {
                        ui.label(format!("Kein Token unter {CREDENTIAL}. Castellan legt es an, oder von Hand:"));
                        let mut command = CREDENTIAL_COMMAND.to_owned();
                        ui.add(kit::field(&mut command).desired_width(420.0).font(egui::TextStyle::Monospace));
                    });
                }
                None => {
                    ui.label(RichText::new("Wird bei der ersten Prüfung gelesen").color(palette().weak));
                }
            });
            kit::row(ui, "", None, None, |ui| {
                let idle = status.activity == Activity::Idle;
                if ui
                    .add_enabled_ui(idle, |ui| kit::icon_text_button(ui, Icon::Refresh, "Jetzt prüfen"))
                    .inner
                    .clicked()
                {
                    self.updates.check();
                }
                if kit::action(ui, Kind::Normal, Some(Icon::External), "Release-Seite", "").clicked() {
                    platform::open_url(RELEASES_PAGE);
                }
            });
        });
        changed
    }

    /// The confirmation dialog: installed and new version, the notes, and the installation.
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        if !self.update_dialog || self.restart_pending.is_some() {
            self.update_dialog = false;
            return;
        }
        let status = self.updates.status();
        let Some(release) = status.available.clone() else {
            self.update_dialog = false;
            return;
        };
        let busy = status.activity != Activity::Idle;
        let sessions = !self.sessions.is_empty();
        let mut close = false;
        kit::modal(ctx, "update").show(ctx, |ui| {
            ui.set_width(460.0);
            kit::dialog_title(ui, &format!("Fenestra {} installieren?", release.version));
            kit::weak(ui, &format!("Installiert: {} · Neu: {}", version(), release.version));
            if !release.notes.is_empty() {
                ui.add_space(8.0);
                kit::inset(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        ui.add(egui::Label::new(release.notes.as_str()).wrap());
                    });
                });
            }
            ui.add_space(8.0);
            if let Some(why) = &status.not_installable {
                kit::weak(ui, &format!("{why} Die neue Version gibt es auf der Release-Seite."));
            } else {
                kit::weak(
                    ui,
                    "Fenestra lädt die neue Version von GitHub, prüft ihre Prüfsumme, ersetzt fenestra.exe und \
                     startet neu.",
                );
                if sessions && !busy {
                    error_line(ui, "Erst alle Verbindungen trennen: Fenestra startet dafür neu.", Tone::Warning);
                }
            }
            show_activity(ui, &status);
            if let Some(e) = &status.install_error {
                error_line(ui, e, Tone::Error);
            }
            kit::dialog_buttons(ui, |ui| {
                if status.not_installable.is_none() {
                    let can = !busy && !sessions;
                    if ui.add_enabled_ui(can, |ui| kit::primary(ui, "Installieren")).inner.clicked() {
                        self.updates.install(&release.version);
                    }
                }
                if kit::action(ui, Kind::Normal, Some(Icon::External), "Release-Seite", "").clicked() {
                    platform::open_url(&release.page);
                }
                let label = if busy { "Im Hintergrund weiter" } else { "Später" };
                if kit::button(ui, label).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
            });
        });
        if close {
            self.update_dialog = false;
        }
    }

    /// After an installation: starts the new program and closes this one. With a connection
    /// open (it started during the download), the restart waits for a click on *Neu starten*
    /// once all connections are closed; otherwise the new version counts from the next start.
    pub(super) fn restart_after_update(&mut self, ctx: &egui::Context) {
        let Some(program) = self.updates.take_restart() else { return };
        let new = self.updates.status().available.map_or_else(String::new, |r| r.version);
        self.update_dialog = false;
        self.restart_pending = Some((program, new.clone()));
        if self.sessions.is_empty() {
            self.restart_now(ctx);
        } else {
            self.notice = Some(Notice {
                tone: Tone::Ok,
                ..Notice::error(format!(
                    "Fenestra {new} ist installiert. „Neu starten“ oben rechts geht, sobald alle Verbindungen getrennt \
                     sind; sonst gilt die neue Version ab dem nächsten Start."
                ))
            });
        }
    }

    /// Starts the installed version and closes this one.
    fn restart_now(&mut self, ctx: &egui::Context) {
        let Some((program, new)) = &self.restart_pending else { return };
        match restart(program) {
            Ok(()) => {
                self.quit_confirmed = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(e) => {
                self.notice = Some(Notice {
                    tone: Tone::Warning,
                    ..Notice::error(format!(
                        "Fenestra {new} ist installiert, startet aber nicht von selbst ({e}). Bitte Fenestra neu starten."
                    ))
                });
            }
        }
    }
}

/// *Neu starten*, usable once no connection runs; whether it was clicked.
fn restart_button(ui: &mut egui::Ui, usable: bool) -> bool {
    ui.add_enabled_ui(usable, |ui| kit::action(ui, Kind::Primary, Some(Icon::Refresh), "Neu starten", ""))
        .inner
        .on_hover_text("Fenestra mit der neuen Version neu starten")
        .on_disabled_hover_text("Erst alle Verbindungen trennen")
        .clicked()
}

/// Starts the new program with `--updated` (it says so and removes the old file).
fn restart(program: &Path) -> std::io::Result<()> {
    std::process::Command::new(program).arg("--updated").spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_an_installation_only_the_restart_is_offered() {
        assert_eq!(offer(false, false, None), Offer::Nothing);
        assert_eq!(offer(false, true, Some("0.2.0")), Offer::Update("0.2.0".into()));
        // Installed: no second download of the same version, the restart waits for the connections.
        assert_eq!(offer(true, true, Some("0.2.0")), Offer::Restart { usable: false });
        assert_eq!(offer(true, false, Some("0.2.0")), Offer::Restart { usable: true });
        assert_eq!(offer(true, false, None), Offer::Restart { usable: true });
    }

    #[test]
    fn intervals_have_words() {
        assert_eq!(interval_label(24), "täglich");
        assert_eq!(interval_label(48), "alle 48 Stunden");
        assert!(INTERVALS.iter().any(|(h, _)| *h == UpdateSettings::default().interval_hours));
    }

    #[test]
    fn the_activity_shows_the_progress() {
        let mut status = Status::default();
        assert_eq!(activity_line(&status), None);
        status.activity = Activity::Checking;
        assert_eq!(activity_line(&status).map(|(_, p)| p), Some(None));
        status.activity = Activity::Downloading;
        status.downloaded = 3 * 1024 * 1024;
        status.total = Some(12 * 1024 * 1024);
        assert_eq!(activity_line(&status), Some(("Lädt 3,0 von 12,0 MB …".to_owned(), Some(0.25))));
        status.total = None;
        assert_eq!(activity_line(&status), Some(("Lädt 3,0 MB …".to_owned(), Some(0.0))));
        status.total = Some(1);
        assert_eq!(activity_line(&status).and_then(|(_, p)| p), Some(1.0), "never more than all");
        status.activity = Activity::Installing;
        assert_eq!(activity_line(&status).and_then(|(_, p)| p), Some(1.0));
    }
}
