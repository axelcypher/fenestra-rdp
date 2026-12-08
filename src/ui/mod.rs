//! The main window: the list of connections, the settings of one connection, the import of a
//! `.bat` line and the general settings; the toolbars of the running sessions; and updates.

mod editor;
mod kit;
pub mod theme;
pub mod toolbar;
mod updates;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::{self, Margin, RichText, ViewportCommand, ViewportId};

use self::editor::{Action, Editor, MonitorList};
use self::kit::Tone;
use self::theme::{icon, palette};
use self::toolbar::{Inbox, Toolbar};
use crate::config::{Config, DisplayMode, PasswordMode, Profile, Stamp, ToolbarMode};
use crate::credentials::{self, CredentialStore};
use crate::exit_code::{self, Kind};
use crate::platform::{self, Hwnd};
use crate::secret::Secret;
use crate::session::{Ending, Event, Launch, Notify, Payload, Phase, Session};
use crate::{args, freerdp, import, validate};

/// The version shown in the window: `0.1.0 (build 12)`.
pub fn version() -> String {
    match option_env!("FENESTRA_BUILD") {
        Some(build) if !build.is_empty() => format!("{} (build {build})", env!("CARGO_PKG_VERSION")),
        _ => env!("CARGO_PKG_VERSION").to_owned(),
    }
}

/// What the command line asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `--connect <name>`: connect at once; Fenestra ends when that connection ends normally.
    pub connect: Option<String>,
    /// `--updated`: started by the update of the previous version.
    pub updated: bool,
    /// Arguments Fenestra does not know.
    pub unknown: Vec<String>,
}

impl Options {
    /// Reads the arguments (without the program name).
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if let Some(name) = arg.strip_prefix("--connect=") {
                options.connect = Some(name.to_owned());
            } else if arg == "--updated" {
                options.updated = true;
            } else if arg == "--connect" || arg == "-c" {
                match args.next() {
                    Some(name) => options.connect = Some(name),
                    None => options.unknown.push(arg),
                }
            } else {
                options.unknown.push(arg);
            }
        }
        options
    }
}

/// Opens the main window and runs until it closes.
pub fn run(options: Options) -> eframe::Result<()> {
    let icon = app_icon();
    // Before the first window: FreeRDP's windows join Fenestra's taskbar button.
    platform::set_app_identity(&icon.rgba, icon.width, icon.height);
    let viewport = egui::ViewportBuilder::default()
        .with_title("Fenestra")
        .with_app_id("fenestra")
        .with_inner_size([800.0, 620.0])
        .with_min_inner_size([600.0, 420.0])
        .with_icon(Arc::new(icon));
    let native = eframe::NativeOptions { viewport, centered: true, ..eframe::NativeOptions::default() };
    eframe::run_native("Fenestra", native, Box::new(move |cc| Ok(Box::new(App::new(cc, options)))))
}

/// The window icon: a light tile with four dark panes (a window, *fenestra*).
pub fn app_icon() -> egui::IconData {
    const N: u32 = 64;
    let light = [0xe6, 0xe6, 0xe6, 0xff];
    let dark = [0x16, 0x16, 0x16, 0xff];
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    let inside_rounded = |x: f32, y: f32, lo: f32, hi: f32, r: f32| {
        let cx = x.clamp(lo + r, hi - r);
        let cy = y.clamp(lo + r, hi - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r && (lo..=hi).contains(&x) && (lo..=hi).contains(&y)
    };
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let pane = |v: f32| (14.0..30.0).contains(&v) || (34.0..50.0).contains(&v);
            let px = if !inside_rounded(fx, fy, 4.0, 60.0, 12.0) {
                [0, 0, 0, 0]
            } else if pane(fx) && pane(fy) {
                dark
            } else {
                light
            };
            rgba.extend_from_slice(&px);
        }
    }
    egui::IconData { rgba, width: N, height: N }
}

/// The page shown in the main window.
#[derive(Debug)]
enum Page {
    List,
    Edit(Box<Editor>),
    Import(String),
    General(String),
}

/// A remark at the top of the list: how the last connection ended, or an error.
#[derive(Debug, Clone)]
struct Notice {
    tone: Tone,
    text: String,
    details: Vec<String>,
    /// The profile whose stored password may be wrong.
    password_of: Option<String>,
}

impl Notice {
    fn error(text: impl Into<String>) -> Self {
        Self { tone: Tone::Error, text: text.into(), details: Vec::new(), password_of: None }
    }
}

/// Fenestra asks for the password of a profile once, when none is stored.
#[derive(Debug)]
struct Prompt {
    profile: String,
    summary: String,
    secret: Secret,
    save: bool,
    error: Option<String>,
}

/// Where the password of a connection comes from.
#[derive(Debug, Clone)]
enum PasswordSource {
    /// Read from the Credential Manager at every start.
    Stored(String),
    /// Typed in for this connection only (not stored); kept in memory while it runs.
    Once(Secret),
    /// FreeRDP asks.
    None,
}

/// The result of asking FreeRDP for its version.
type ProgramCheck = Arc<Mutex<Option<Result<(u32, u32, u32), String>>>>;

/// What the user does on the list.
enum ListAction {
    Connect(String),
    Disconnect(String),
    Edit(usize),
    Duplicate(usize),
    AskRemove(usize),
    New,
    Import,
    General,
}

struct App {
    config: Config,
    config_path: Option<PathBuf>,
    /// Why the configuration could not be read; nothing is saved until it is repaired.
    config_error: Option<String>,
    /// What the file held when it was read or last written (a second Fenestra must not be
    /// overwritten).
    config_stamp: Stamp,
    store: Arc<dyn CredentialStore>,
    program: Option<PathBuf>,
    program_check: ProgramCheck,
    monitors: Arc<Mutex<MonitorList>>,
    sessions: Vec<Session>,
    next_id: u64,
    page: Page,
    notice: Option<Notice>,
    show_details: bool,
    prompt: Option<Prompt>,
    remove: Option<usize>,
    confirm_quit: bool,
    quit_when_closed: bool,
    quit_confirmed: bool,
    /// Connect to this profile as soon as no session of it runs any more.
    pending_connect: Option<String>,
    /// The settings a toolbar asked for while another page was open; shown when it closes.
    pending_settings: Option<String>,
    /// Started with `--connect`: end when the connection ends normally.
    exit_after: bool,
    inbox: Inbox,
    main_window: Option<Hwnd>,
    minimized_by_us: Arc<AtomicBool>,
    has_icons: bool,
    dark: Option<bool>,
    /// The updater in the background.
    updates: crate::update::updater::Handle,
    /// The confirmation dialog of an update is open.
    update_dialog: bool,
    /// An update is installed (program and version) and waits for the restart.
    restart_pending: Option<(PathBuf, String)>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

/// The id of the toolbar window of session `id`.
fn toolbar_id(id: u64) -> ViewportId {
    ViewportId::from_hash_of(("fenestra-toolbar", id))
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, options: Options) -> Self {
        theme::install(&cc.egui_ctx);
        if let Some(delay) = platform::double_click_time() {
            cc.egui_ctx.options_mut(|o| o.input_options.max_double_click_delay = delay);
        }
        let has_icons = theme::install_fonts(&cc.egui_ctx, &theme::windows_font_dir());
        let main_window = main_window_handle(cc);
        let config_path = crate::config::config_path();
        let (config, config_stamp, config_error) = match config_path.as_deref().map(Config::load_stamped) {
            Some(Ok((config, stamp))) => (config, stamp, None),
            Some(Err(e)) => (Config::default(), Stamp::default(), Some(e.to_string())),
            None => (Config::default(), Stamp::default(), Some("Der Ordner %APPDATA% ist unbekannt.".to_owned())),
        };
        let program = freerdp::find(config.freerdp.as_deref());
        let store = credentials::system_store();
        let updates = updates::start(config.update.clone(), store.clone(), config_path.as_deref(), &cc.egui_ctx);
        if let Ok(exe) = std::env::current_exe() {
            crate::update::replace::clean_up_later(exe);
        }
        let mut app = Self {
            config,
            config_path,
            config_error,
            config_stamp,
            store,
            program,
            program_check: Arc::new(Mutex::new(None)),
            monitors: Arc::new(Mutex::new(MonitorList::Unknown)),
            sessions: Vec::new(),
            next_id: 1,
            page: Page::List,
            notice: None,
            show_details: false,
            prompt: None,
            remove: None,
            confirm_quit: false,
            quit_when_closed: false,
            quit_confirmed: false,
            pending_connect: None,
            pending_settings: None,
            exit_after: false,
            inbox: Arc::new(Mutex::new(Vec::new())),
            main_window,
            minimized_by_us: Arc::new(AtomicBool::new(false)),
            has_icons,
            dark: None,
            updates,
            update_dialog: false,
            restart_pending: None,
        };
        app.check_program(&cc.egui_ctx);
        if !options.unknown.is_empty() {
            app.notice = Some(Notice::error(format!(
                "Unbekannte Argumente: {}. Fenestra kennt nur --connect \"Name\".",
                options.unknown.join(" ")
            )));
        } else if options.updated {
            app.notice = Some(Notice {
                tone: Tone::Ok,
                ..Notice::error(format!("Fenestra ist jetzt auf Version {}.", version()))
            });
        }
        if let Some(name) = options.connect {
            app.exit_after = true;
            app.pending_connect = Some(name);
        }
        app
    }

    /// Asks FreeRDP for its version in the background.
    fn check_program(&mut self, ctx: &egui::Context) {
        *self.program_check.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let Some(program) = self.program.clone() else { return };
        let check = self.program_check.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("fenestra-version".into()).spawn(move || {
            let result = freerdp::version(&program);
            *check.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            ctx.request_repaint();
        });
    }

    /// Asks FreeRDP for the monitors in the background.
    fn query_monitors(&mut self, ctx: &egui::Context) {
        let Some(program) = self.program.clone() else {
            *self.monitors.lock().unwrap_or_else(PoisonError::into_inner) =
                MonitorList::Failed("freerdp-sdl3.exe wurde nicht gefunden.".into());
            return;
        };
        *self.monitors.lock().unwrap_or_else(PoisonError::into_inner) = MonitorList::Loading;
        let list = self.monitors.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("fenestra-monitors".into()).spawn(move || {
            let result = match freerdp::list_monitors(&program) {
                Ok(found) => MonitorList::Loaded(found),
                Err(e) => MonitorList::Failed(e),
            };
            *list.lock().unwrap_or_else(PoisonError::into_inner) = result;
            ctx.request_repaint();
        });
    }

    fn save_config(&mut self) -> Result<(), String> {
        if let Some(e) = &self.config_error {
            return Err(format!("Nicht gespeichert, weil die Konfiguration fehlerhaft ist: {e}"));
        }
        let path = self.config_path.as_deref().ok_or("Der Ordner für die Konfiguration ist unbekannt.")?;
        self.config_stamp = self.config.save_checked(path, &self.config_stamp).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn running(&self, profile: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.profile.to_lowercase() == profile.to_lowercase())
    }

    /// Another profile than `index` that uses the Credential Manager entry `target`.
    fn target_shared(&self, target: &str, index: Option<usize>) -> Option<&Profile> {
        self.config.profiles.iter().enumerate().find_map(|(i, p)| {
            (Some(i) != index
                && p.password == PasswordMode::Stored
                && credentials::same_target(&credentials::target(p), target))
            .then_some(p)
        })
    }

    /// The settings page of `profile` (`index`: its place, `None` for a new one).
    fn editor(&self, index: Option<usize>, profile: Profile) -> Editor {
        let mut editor = Editor::new(index, profile, &self.store);
        editor.running = self.running(&editor.original.name).is_some();
        editor.shared_with = self.target_shared(&credentials::target(&editor.original), index).map(|p| p.name.clone());
        editor
    }

    // -----------------------------------------------------------------------------------------
    // Connecting.
    // -----------------------------------------------------------------------------------------

    /// Starts the connection `name` (the password typed in the prompt, if any, as `once`).
    fn connect(&mut self, ctx: &egui::Context, name: &str, once: Option<Secret>) {
        let Some(index) = self.config.profiles.iter().position(|p| p.name.to_lowercase() == name.to_lowercase()) else {
            self.notice = Some(Notice::error(format!("Es gibt keine Verbindung „{name}“.")));
            return;
        };
        let profile = self.config.profiles[index].clone();
        if let Some(session) = self.running(&profile.name) {
            let window = session.control().state().window;
            if let Some(w) = window {
                platform::restore(w.hwnd);
            }
            return;
        }
        let problems = validate::problems_in(&self.config, index);
        if let Some(first) = problems.first() {
            self.notice = Some(Notice::error(format!("„{}“ ist unvollständig: {}", profile.name, first.message)));
            self.page = Page::Edit(Box::new(self.editor(Some(index), profile)));
            return;
        }
        let Some(program) = self.program.clone() else {
            self.notice =
                Some(Notice::error("freerdp-sdl3.exe wurde nicht gefunden. Den Pfad unter Allgemein eintragen."));
            return;
        };
        if let Some(Ok(v)) = self.program_check.lock().unwrap_or_else(PoisonError::into_inner).as_ref()
            && !freerdp::supports_stdin(*v)
        {
            self.notice = Some(Notice::error(format!(
                "FreeRDP {}.{}.{} ist zu alt: Fenestra braucht Version 3 oder neuer.",
                v.0, v.1, v.2
            )));
            return;
        }
        let source = match (profile.password, once) {
            (PasswordMode::Ask, _) => PasswordSource::None,
            (PasswordMode::Stored, Some(secret)) => PasswordSource::Once(secret),
            (PasswordMode::Stored, None) => {
                let target = credentials::target(&profile);
                match self.store.exists(&target) {
                    Ok(true) => PasswordSource::Stored(target),
                    Ok(false) => {
                        self.prompt = Some(Prompt {
                            profile: profile.name.clone(),
                            summary: profile.summary(),
                            secret: Secret::with_capacity(),
                            save: true,
                            error: None,
                        });
                        return;
                    }
                    Err(e) => {
                        self.notice = Some(Notice::error(e.to_string()));
                        return;
                    }
                }
            }
        };
        let arguments = args::arguments(&profile);
        let measures_monitors = args::measures_monitors(&arguments);
        let version =
            self.program_check.lock().unwrap_or_else(PoisonError::into_inner).as_ref().and_then(|r| r.clone().ok());
        let store = self.store.clone();
        let payload: Payload = Box::new(move || {
            let password = match &source {
                PasswordSource::Stored(target) => Some(
                    store
                        .read(target)
                        .map_err(|e| e.to_string())?
                        .ok_or_else(|| format!("In der Anmeldeinformationsverwaltung fehlt {target}."))?,
                ),
                PasswordSource::Once(secret) => Some(secret.clone()),
                PasswordSource::None => None,
            };
            Ok(args::stdin_payload(&arguments, password.as_ref()))
        });
        let id = self.next_id;
        self.next_id += 1;
        // An old error goes; a warning from saving (an entry left behind) stays, and the window
        // is then not minimized, so that it can be read.
        if self.notice.as_ref().is_some_and(|n| n.tone != Tone::Warning) {
            self.notice = None;
        }
        let minimize = self.config.minimize_on_connect && self.notice.is_none();
        let notify = self.notify(ctx, id, minimize);
        let launch = Launch {
            program,
            payload,
            reach: args::reach(&profile),
            title: args::window_title(&profile),
            measures_monitors,
            version,
        };
        match Session::start(id, profile.name.clone(), profile.toolbar, launch, notify) {
            Ok(session) => self.sessions.push(session),
            Err(e) => self.notice = Some(Notice::error(e)),
        }
    }

    /// What a session's watcher calls: redraw its toolbar and the list; once the session window
    /// is open, minimize the main window (`minimize`, *Nach dem Verbinden minimieren*); when the
    /// session ended, show it again if Fenestra had minimized it. Minimizing waits for the
    /// session window, so that a failing connection never hides the main window.
    fn notify(&self, ctx: &egui::Context, id: u64, minimize: bool) -> Notify {
        let ctx = ctx.clone();
        let main = self.main_window;
        let restore = self.minimized_by_us.clone();
        Arc::new(move |event| {
            ctx.request_repaint_of(toolbar_id(id));
            ctx.request_repaint();
            match event {
                Event::Connected if minimize => {
                    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(true));
                    restore.store(true, Ordering::SeqCst);
                }
                Event::Ended => {
                    if restore.swap(false, Ordering::SeqCst)
                        && let Some(h) = main
                    {
                        platform::restore(h);
                    }
                }
                _ => {}
            }
        })
    }

    /// Takes ended sessions off the list and says how they ended.
    fn collect_ended(&mut self, ctx: &egui::Context) {
        let mut i = 0;
        while i < self.sessions.len() {
            let ending = match &self.sessions[i].control().state().phase {
                Phase::Ended(e) => Some(e.clone()),
                _ => None,
            };
            let Some(ending) = ending else {
                i += 1;
                continue;
            };
            let session = self.sessions.remove(i);
            let log: Vec<String> = session.control().state().log.iter().cloned().collect();
            let stored = self.config.profile(&session.profile).is_some_and(|p| p.password == PasswordMode::Stored);
            let (notice, normal) = ending_notice(&session.profile, &ending, log, stored);
            let pending =
                self.pending_connect.as_ref().is_some_and(|p| p.to_lowercase() == session.profile.to_lowercase());
            if !pending {
                self.notice = Some(notice);
            }
            if self.exit_after && normal && self.sessions.is_empty() && !pending {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if self.quit_when_closed && self.sessions.is_empty() {
            self.quit_confirmed = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn show_toolbars(&self, ctx: &egui::Context) {
        for s in &self.sessions {
            if s.toolbar == ToolbarMode::Off || !matches!(s.control().state().phase, Phase::Connected { .. }) {
                continue;
            }
            let bar = Toolbar {
                control: s.control().clone(),
                profile: s.profile.clone(),
                title: s.toolbar_title(),
                has_icons: self.has_icons,
                inbox: self.inbox.clone(),
                main_window: self.main_window,
            };
            ctx.show_viewport_deferred(
                toolbar_id(s.id),
                toolbar::viewport(s.toolbar_title(), self.has_icons),
                move |ctx, _class| bar.show(ctx),
            );
        }
    }

    fn handle_inbox(&mut self) {
        let requests: Vec<toolbar::Request> =
            std::mem::take(&mut *self.inbox.lock().unwrap_or_else(PoisonError::into_inner));
        for request in requests {
            match request {
                toolbar::Request::OpenSettings(name) => {
                    self.minimized_by_us.store(false, Ordering::SeqCst);
                    // A page in use is not thrown away: the settings open when it closes.
                    match &self.page {
                        Page::List => self.open_settings(&name),
                        Page::Edit(e) if e.index.is_some() && e.original.name == name => {}
                        _ => self.pending_settings = Some(name),
                    }
                }
            }
        }
    }

    fn open_settings(&mut self, name: &str) {
        if let Some(i) = self.config.profiles.iter().position(|p| p.name.to_lowercase() == name.to_lowercase()) {
            self.open_editor(Some(i));
        }
    }

    fn open_editor(&mut self, index: Option<usize>) {
        let profile = match index.and_then(|i| self.config.profiles.get(i)) {
            Some(p) => p.clone(),
            None => Profile { name: self.config.free_name("Verbindung"), ..Profile::default() },
        };
        self.page = Page::Edit(Box::new(self.editor(index, profile)));
    }

    // -----------------------------------------------------------------------------------------
    // Saving a profile.
    // -----------------------------------------------------------------------------------------

    /// Saves the profile of the editor (and its password); returns the name to connect to when
    /// asked. On failure the editor stays open with the reason.
    fn save_editor(&mut self, editor: &mut Editor) -> Result<(String, Option<String>), String> {
        let others: Vec<Profile> = self
            .config
            .profiles
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != editor.index)
            .map(|(_, p)| p.clone())
            .collect();
        if let Some(first) = editor.problems(&others).first() {
            return Err(first.message.clone());
        }
        let mut profile = editor.profile.clone();
        profile.name = profile.name.trim().to_owned();
        profile.host = profile.host.trim().to_owned();
        // What happens to the stored password (credentials::PasswordChange): adding steps
        // before the configuration is written and undone if that fails, removals after it.
        let old = (editor.index.is_some() && editor.original.password == PasswordMode::Stored)
            .then(|| credentials::target(&editor.original));
        let change = credentials::PasswordChange {
            old_shared: old.as_ref().is_some_and(|o| self.target_shared(o, editor.index).is_some()),
            old,
            new: (profile.password == PasswordMode::Stored)
                .then(|| (credentials::target(&profile), profile.username.trim().to_owned())),
            typed: !editor.password.is_empty(),
            forget: editor.forget_password,
        };
        let before = self.config.clone();
        match editor.index {
            Some(i) if i < self.config.profiles.len() => self.config.profiles[i] = profile.clone(),
            _ => self.config.profiles.push(profile.clone()),
        }
        let store = self.store.clone();
        let saved = credentials::apply(&*store, &change.plan(), &editor.password, || self.save_config());
        let warning = match saved {
            Ok(warning) => warning,
            Err(e) => {
                self.config = before;
                return Err(e);
            }
        };
        editor.password.wipe();
        // A running session keeps its profile under the new name.
        if editor.index.is_some() && !editor.original.name.is_empty() {
            for session in &mut self.sessions {
                if session.profile == editor.original.name {
                    session.profile.clone_from(&profile.name);
                }
            }
        }
        Ok((profile.name, warning))
    }

    fn remove_profile(&mut self, index: usize) {
        let Some(profile) = self.config.profiles.get(index).cloned() else { return };
        let target = credentials::target(&profile);
        let before = self.config.clone();
        self.config.profiles.remove(index);
        if let Err(e) = self.save_config() {
            self.config = before;
            self.notice = Some(Notice::error(e));
            return;
        }
        if profile.password == PasswordMode::Stored
            && self.target_shared(&target, None).is_none()
            && let Err(e) = self.store.delete(&target)
        {
            self.notice = Some(Notice::error(e.to_string()));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Pages.
    // -----------------------------------------------------------------------------------------

    fn list_page(&mut self, ui: &mut egui::Ui) -> Option<ListAction> {
        let mut action = None;
        let p = palette();
        ui.horizontal(|ui| {
            kit::page_header(ui, "Fenestra", "Verbindungen über FreeRDP");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let editable = self.config_error.is_none();
                if kit::icon_button(ui, icon::SETTINGS, "Allgemein", "Allgemeine Einstellungen", self.has_icons)
                    .clicked()
                {
                    action = Some(ListAction::General);
                }
                self.update_button(ui);
                ui.add_enabled_ui(editable, |ui| {
                    if kit::button(ui, "Aus .bat importieren").clicked() {
                        action = Some(ListAction::Import);
                    }
                    if kit::primary(ui, "Neue Verbindung").clicked() {
                        action = Some(ListAction::New);
                    }
                });
            });
        });
        ui.add_space(theme::GROUP_GAP);

        if let Some(e) = &self.config_error {
            kit::notice(ui, Tone::Error, |ui| {
                ui.label(e.as_str());
                kit::weak(ui, "Fenestra speichert nichts, bis die Datei repariert ist.");
            });
            ui.add_space(6.0);
        }
        self.program_notice(ui);
        self.update_notice(ui);
        if let Some(n) = self.notice.clone() {
            let mut close = false;
            kit::notice(ui, n.tone, |ui| {
                ui.label(n.text.as_str());
                ui.horizontal(|ui| {
                    if let Some(name) = &n.password_of
                        && kit::button(ui, "Passwort ändern").clicked()
                        && let Some(i) = self.config.profiles.iter().position(|p| &p.name == name)
                    {
                        action = Some(ListAction::Edit(i));
                        close = true;
                    }
                    if !n.details.is_empty() {
                        let label = if self.show_details { "Details ausblenden" } else { "Details" };
                        if kit::button(ui, label).clicked() {
                            self.show_details = !self.show_details;
                        }
                    }
                    if kit::button(ui, "Schließen").clicked() {
                        close = true;
                    }
                });
                if self.show_details && !n.details.is_empty() {
                    let mut text = n.details.join("\n");
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
                }
            });
            if close {
                self.notice = None;
                self.show_details = false;
            }
            ui.add_space(6.0);
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(theme::CONTENT_MAX_WIDTH));
            if self.config.profiles.is_empty() {
                kit::card(ui, |ui| {
                    ui.label(
                        RichText::new("Noch keine Verbindung").family(theme::semibold()).size(theme::SECTION_SIZE),
                    );
                    kit::weak(ui, "Lege eine neue Verbindung an oder übernimm die Zeile aus deiner .bat.");
                });
            }
            for (i, profile) in self.config.profiles.iter().enumerate() {
                let session = self.running(&profile.name);
                let state = session.map(|s| {
                    let st = s.control().state();
                    match st.phase {
                        Phase::Connected { since } => {
                            (format!("Verbunden seit {}", toolbar::duration(since.elapsed().as_secs())), p.ok)
                        }
                        Phase::Checking => ("Prüft, ob der Rechner antwortet …".to_owned(), p.weak),
                        Phase::Starting => ("Verbindet …".to_owned(), p.weak),
                        Phase::Ended(_) => ("Beendet".to_owned(), p.weak),
                    }
                });
                let response = kit::clickable_card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&profile.name)
                                    .family(theme::semibold())
                                    .size(theme::SECTION_SIZE)
                                    .color(p.text),
                            );
                            kit::weak(ui, &describe(profile));
                            if let Some((state, color)) = &state {
                                ui.horizontal(|ui| {
                                    let (dot, _) = ui.allocate_exact_size(egui::Vec2::splat(8.0), egui::Sense::hover());
                                    ui.painter().circle_filled(dot.center(), 4.0, *color);
                                    ui.label(RichText::new(state).size(theme::SMALL_SIZE).color(*color));
                                });
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.menu_button(
                                if self.has_icons {
                                    RichText::new(icon::MORE.to_string()).family(theme::icons())
                                } else {
                                    RichText::new("…")
                                },
                                |ui| {
                                    if ui.button("Bearbeiten").clicked() {
                                        action = Some(ListAction::Edit(i));
                                    }
                                    if ui.button("Duplizieren").clicked() {
                                        action = Some(ListAction::Duplicate(i));
                                    }
                                    if ui.button(RichText::new("Entfernen …").color(p.error)).clicked() {
                                        action = Some(ListAction::AskRemove(i));
                                    }
                                },
                            );
                            if kit::icon_button(ui, icon::EDIT, "Bearbeiten", "Einstellungen", self.has_icons).clicked()
                            {
                                action = Some(ListAction::Edit(i));
                            }
                            // *Trennen* takes the place of *Verbinden*: the second click of a
                            // double click on *Verbinden* must not disconnect again.
                            if session.is_some() {
                                if kit::single_click(&kit::danger(ui, "Trennen")) {
                                    action = Some(ListAction::Disconnect(profile.name.clone()));
                                }
                            } else if kit::single_click(&kit::primary(ui, "Verbinden")) {
                                action = Some(ListAction::Connect(profile.name.clone()));
                            }
                        });
                    });
                });
                if response.response.double_clicked() && session.is_none() {
                    action = Some(ListAction::Connect(profile.name.clone()));
                }
                ui.add_space(6.0);
            }
            ui.add_space(theme::GROUP_GAP);
            kit::weak(ui, &format!("Fenestra {}", version()));
        });
        action
    }

    fn program_notice(&self, ui: &mut egui::Ui) {
        let check = self.program_check.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let text = match (&self.program, check) {
            (None, _) => Some((
                Tone::Warning,
                "freerdp-sdl3.exe wurde nicht gefunden. Den Pfad unter Allgemein eintragen.".to_owned(),
            )),
            (Some(_), Some(Ok(v))) if !freerdp::supports_stdin(v) => Some((
                Tone::Error,
                format!("FreeRDP {}.{}.{} ist zu alt: Fenestra braucht Version 3 oder neuer.", v.0, v.1, v.2),
            )),
            _ => None,
        };
        if let Some((tone, text)) = text {
            kit::notice(ui, tone, |ui| ui.label(text));
            ui.add_space(6.0);
        }
    }

    fn import_page(&mut self, ui: &mut egui::Ui, text: &mut String) -> Option<Option<Profile>> {
        let mut result = None;
        ui.horizontal(|ui| {
            if kit::icon_button(ui, icon::BACK, "‹", "Zurück", self.has_icons).clicked() {
                result = Some(None);
            }
            kit::page_header(
                ui,
                "Aus .bat importieren",
                "Die Zeile mit freerdp-sdl3.exe einfügen; ein Passwort darin wird nicht übernommen.",
            );
        });
        ui.add_space(theme::GROUP_GAP);
        ui.add(
            egui::TextEdit::multiline(text)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace)
                .hint_text(r"start .\freerdp-sdl3.exe /f /v:pc.example.internal /u:user"),
        );
        let imported = import::import(text);
        if !text.trim().is_empty() {
            ui.add_space(theme::GROUP_GAP);
            kit::card(ui, |ui| {
                let p = &imported.profile;
                ui.label(RichText::new(if p.name.is_empty() { "?" } else { &p.name }).family(theme::semibold()));
                kit::weak(ui, &describe(p));
                for note in &imported.notes {
                    ui.label(RichText::new(note).size(theme::SMALL_SIZE).color(palette().warning));
                }
            });
        }
        ui.add_space(theme::GROUP_GAP);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!imported.profile.host.is_empty(), |ui| {
                if kit::primary(ui, "Übernehmen und prüfen").clicked() {
                    let mut profile = imported.profile.clone();
                    profile.name = self.config.free_name(&profile.name);
                    result = Some(Some(profile));
                }
            });
            if kit::button(ui, "Abbrechen").clicked() {
                result = Some(None);
            }
        });
        result
    }

    fn general_page(&mut self, ui: &mut egui::Ui, path: &mut String) -> bool {
        let mut done = false;
        ui.horizontal(|ui| {
            if kit::icon_button(ui, icon::BACK, "‹", "Zurück", self.has_icons).clicked() {
                done = true;
            }
            kit::page_header(ui, "Allgemein", "");
        });
        let mut changed = false;
        let mut minimize = self.config.minimize_on_connect;
        let mut update = self.config.update.clone();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(theme::CONTENT_MAX_WIDTH));
            changed |= self.general_sections(ui, path, &mut minimize);
            ui.add_space(theme::GROUP_GAP);
            changed |= self.update_section(ui, &mut update);
        });
        if changed || done {
            let configured = (!path.trim().is_empty()).then(|| PathBuf::from(path.trim()));
            let program_changed = configured != self.config.freerdp;
            if program_changed || minimize != self.config.minimize_on_connect || update != self.config.update {
                let before = self.config.clone();
                self.config.freerdp = configured;
                self.config.minimize_on_connect = minimize;
                self.config.update = update;
                if let Err(e) = self.save_config() {
                    self.config = before;
                    self.notice = Some(Notice::error(e));
                }
                // What is saved counts: after an error, the updater keeps the settings it had.
                self.updates.configure(self.config.update.clone());
                if program_changed {
                    self.program = freerdp::find(self.config.freerdp.as_deref());
                    *self.monitors.lock().unwrap_or_else(PoisonError::into_inner) = MonitorList::Unknown;
                    self.check_program(ui.ctx());
                }
            }
        }
        done
    }

    /// The cards of the general settings; returns whether something was changed.
    fn general_sections(&mut self, ui: &mut egui::Ui, path: &mut String, minimize: &mut bool) -> bool {
        let mut changed = false;
        kit::section_title(ui, "FreeRDP");
        kit::card(ui, |ui| {
            kit::row(ui, "Programm", Some("Leer: freerdp-sdl3.exe neben Fenestra oder im PATH."), None, |ui| {
                changed |= ui.add(kit::field(path).desired_width(380.0).hint_text(freerdp::PROGRAM)).lost_focus();
            });
            let check = self.program_check.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let (tone, status) = match (&self.program, check) {
                (None, _) => (Tone::Warning, "Nicht gefunden.".to_owned()),
                (Some(p), None) => (Tone::Info, format!("{} (Version wird geprüft …)", p.display())),
                (Some(p), Some(Ok(v))) => (Tone::Ok, format!("{}, Version {}.{}.{}", p.display(), v.0, v.1, v.2)),
                (Some(p), Some(Err(e))) => (Tone::Warning, format!("{}: {e}", p.display())),
            };
            kit::row(ui, "", None, None, |ui| {
                ui.add(egui::Label::new(RichText::new(status).size(theme::SMALL_SIZE).color(tone.color())).truncate());
            });
        });
        kit::section_title(ui, "Verhalten");
        kit::card(ui, |ui| {
            if kit::switch_row(
                ui,
                "Beim Verbinden minimieren",
                Some("Das Hauptfenster geht aus dem Weg, solange die Verbindung läuft."),
                minimize,
            ) {
                changed = true;
            }
        });
        kit::section_title(ui, "Dateien");
        kit::card(ui, |ui| {
            let shown =
                self.config_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "unbekannt".into());
            kit::row(ui, "Konfiguration", Some("Passwörter stehen nie darin."), None, |ui| {
                let mut shown = shown.clone();
                ui.add(kit::field(&mut shown).desired_width(380.0).font(egui::TextStyle::Monospace));
            });
        });
        changed
    }

    fn prompt_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.prompt.as_mut() else { return };
        let mut submit = false;
        let mut cancel = false;
        egui::Modal::new(egui::Id::new("password-prompt")).frame(kit::dialog_frame(ctx)).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(
                RichText::new(format!("Passwort für {}", prompt.profile))
                    .family(theme::semibold())
                    .size(theme::SECTION_SIZE),
            );
            kit::weak(ui, &prompt.summary);
            ui.add_space(8.0);
            let field = kit::password_field(ui, &mut prompt.secret, f32::INFINITY);
            if ui.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                submit = true;
            }
            ui.checkbox(&mut prompt.save, "In der Anmeldeinformationsverwaltung speichern");
            if let Some(e) = &prompt.error {
                ui.label(RichText::new(e).size(theme::SMALL_SIZE).color(palette().error));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if kit::primary(ui, "Verbinden").clicked() {
                    submit = true;
                }
                if kit::button(ui, "Abbrechen").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    cancel = true;
                }
            });
        });
        if cancel {
            self.prompt = None;
            return;
        }
        if !submit {
            return;
        }
        if prompt.secret.is_empty() {
            prompt.error = Some("Bitte das Passwort eingeben.".into());
            return;
        }
        if let Some(why) = prompt.secret.problem() {
            prompt.error = Some(why.into());
            return;
        }
        let name = prompt.profile.clone();
        let Some(profile) = self.config.profile(&name).cloned() else {
            self.prompt = None;
            return;
        };
        if prompt.save {
            if let Err(e) = self.store.write(&credentials::target(&profile), profile.username.trim(), &prompt.secret) {
                prompt.error = Some(e.to_string());
                return;
            }
            self.prompt = None;
            self.connect(ctx, &name, None);
        } else {
            let secret = std::mem::take(&mut prompt.secret);
            self.prompt = None;
            self.connect(ctx, &name, Some(secret));
        }
    }

    fn remove_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.remove else { return };
        let Some(name) = self.config.profiles.get(index).map(|p| p.name.clone()) else {
            self.remove = None;
            return;
        };
        let mut choice = None;
        egui::Modal::new(egui::Id::new("remove-profile")).frame(kit::dialog_frame(ctx)).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(format!("„{name}“ entfernen?")).family(theme::semibold()).size(theme::SECTION_SIZE));
            kit::weak(ui, "Das gespeicherte Passwort wird ebenfalls entfernt, wenn keine andere Verbindung es nutzt.");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if kit::danger(ui, "Entfernen").clicked() {
                    choice = Some(true);
                }
                if kit::button(ui, "Abbrechen").clicked() {
                    choice = Some(false);
                }
            });
        });
        match choice {
            Some(true) => {
                self.remove = None;
                self.remove_profile(index);
            }
            Some(false) => self.remove = None,
            None => {}
        }
    }

    fn quit_window(&mut self, ctx: &egui::Context) {
        if !self.confirm_quit {
            return;
        }
        let mut choice = None;
        // FreeRDP starts in the watcher thread after the check: such a connection ends with Fenestra.
        let checking = self.sessions.iter().any(|s| s.control().state().phase == Phase::Checking);
        egui::Modal::new(egui::Id::new("quit")).frame(kit::dialog_frame(ctx)).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(
                RichText::new("Es sind noch Verbindungen offen").family(theme::semibold()).size(theme::SECTION_SIZE),
            );
            kit::weak(ui, "Ohne Fenestra laufen sie weiter, aber ohne Toolbar.");
            if checking {
                kit::weak(ui, "Eine Verbindung, die noch prüft, ob der Rechner antwortet, startet dann nicht mehr.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if kit::danger(ui, "Trennen und beenden").clicked() {
                    choice = Some(0);
                }
                if kit::button(ui, "Offen lassen und beenden").clicked() {
                    choice = Some(1);
                }
                if kit::button(ui, "Abbrechen").clicked() {
                    choice = Some(2);
                }
            });
        });
        match choice {
            Some(0) => {
                self.confirm_quit = false;
                self.quit_when_closed = true;
                for s in &self.sessions {
                    s.control().disconnect();
                }
            }
            Some(1) => {
                self.confirm_quit = false;
                self.quit_confirmed = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Some(_) => self.confirm_quit = false,
            None => {}
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: ListAction) {
        match action {
            ListAction::Connect(name) => self.connect(ctx, &name, None),
            ListAction::Disconnect(name) => {
                if let Some(s) = self.running(&name) {
                    s.control().disconnect();
                }
            }
            ListAction::Edit(i) => self.open_editor(Some(i)),
            ListAction::Duplicate(i) => {
                if let Some(p) = self.config.profiles.get(i).cloned() {
                    let copy = Profile { name: self.config.free_name(&p.name), ..p };
                    let mut editor = self.editor(None, copy);
                    editor.original.name.clear();
                    self.page = Page::Edit(Box::new(editor));
                }
            }
            ListAction::AskRemove(i) => self.remove = Some(i),
            ListAction::New => self.open_editor(None),
            ListAction::Import => self.page = Page::Import(String::new()),
            ListAction::General => {
                let path = self.config.freerdp.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                self.page = Page::General(path);
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dark = theme::follow(ctx);
        if self.dark != Some(dark) {
            if let Some(h) = self.main_window {
                platform::style_main_window(h, dark);
            }
            self.dark = Some(dark);
        }
        self.collect_ended(ctx);
        self.handle_inbox();
        if let Some(name) = self.pending_connect.take() {
            if self.running(&name).is_some() {
                self.pending_connect = Some(name);
            } else {
                self.connect(ctx, &name, None);
            }
        }
        self.show_toolbars(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.sessions.is_empty() && !self.quit_confirmed {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.quit_when_closed {
                self.confirm_quit = true;
            }
        }

        let frame = egui::Frame::new().fill(palette().bg).inner_margin(Margin::symmetric(theme::EDGE as i8, 14));
        let page = std::mem::replace(&mut self.page, Page::List);
        let page = egui::CentralPanel::default().frame(frame).show(ctx, |ui| match page {
            Page::List => {
                if let Some(action) = self.list_page(ui) {
                    self.apply(ctx, action);
                    std::mem::replace(&mut self.page, Page::List)
                } else {
                    Page::List
                }
            }
            Page::Edit(mut editor) => {
                let others: Vec<Profile> = self
                    .config
                    .profiles
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != editor.index)
                    .map(|(_, p)| p.clone())
                    .collect();
                let monitors = self.monitors.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let program =
                    self.program.as_ref().map_or_else(|| freerdp::PROGRAM.to_owned(), |p| p.display().to_string());
                let exe =
                    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "fenestra.exe".into());
                editor.running = self.running(&editor.original.name).is_some();
                match editor.show(ui, &others, &monitors, &program, &exe, self.has_icons) {
                    Some(Action::Cancel) => Page::List,
                    Some(Action::QueryMonitors) => {
                        self.query_monitors(ctx);
                        Page::Edit(editor)
                    }
                    Some(action @ (Action::Save | Action::SaveAndConnect)) => match self.save_editor(&mut editor) {
                        Ok((name, warning)) => {
                            if let Some(w) = warning {
                                self.notice = Some(Notice { tone: Tone::Warning, ..Notice::error(w) });
                            }
                            if action == Action::SaveAndConnect {
                                let old = editor.original.name.clone();
                                match self.running(&old).or_else(|| self.running(&name)) {
                                    Some(s) => {
                                        s.control().disconnect();
                                        self.pending_connect = Some(name);
                                    }
                                    None => self.pending_connect = Some(name),
                                }
                            }
                            Page::List
                        }
                        Err(e) => {
                            editor.message = Some((Tone::Error, e));
                            Page::Edit(editor)
                        }
                    },
                    None => Page::Edit(editor),
                }
            }
            Page::Import(mut text) => match self.import_page(ui, &mut text) {
                Some(Some(profile)) => {
                    let mut editor = self.editor(None, profile);
                    editor.original.name.clear();
                    Page::Edit(Box::new(editor))
                }
                Some(None) => Page::List,
                None => Page::Import(text),
            },
            Page::General(mut path) => {
                if self.general_page(ui, &mut path) {
                    Page::List
                } else {
                    Page::General(path)
                }
            }
        });
        let page = page.inner;
        // A page the toolbar opened in the meantime wins over the page drawn.
        if matches!(self.page, Page::List) {
            self.page = page;
        }
        // Settings the toolbar asked for while another page was open.
        if matches!(self.page, Page::List)
            && let Some(name) = self.pending_settings.take()
        {
            self.open_settings(&name);
        }
        self.restart_after_update(ctx);
        self.prompt_window(ctx);
        self.remove_window(ctx);
        self.update_window(ctx);
        self.quit_window(ctx);
        if !self.sessions.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}

/// `user @ host · Vollbild · Monitor 2`.
fn describe(p: &Profile) -> String {
    let mut parts = vec![p.summary()];
    parts.push(match p.display.mode {
        DisplayMode::Fullscreen => "Vollbild".to_owned(),
        DisplayMode::Window => match (p.display.width, p.display.height) {
            (Some(w), Some(h)) => format!("Fenster {w} × {h}"),
            _ => "Fenster".to_owned(),
        },
    });
    match p.display.monitors.as_slice() {
        [] => {}
        [one] => parts.push(format!("Monitor {one}")),
        many => parts.push(format!("Monitore {}", many.iter().map(u32::to_string).collect::<Vec<_>>().join(", "))),
    }
    if p.display.span {
        parts.push("über alle".to_owned());
    }
    if p.password == PasswordMode::Ask {
        parts.push("Passwort wird abgefragt".to_owned());
    }
    parts.join(" · ")
}

/// The notice for a connection that ended, and whether it ended normally.
fn ending_notice(profile: &str, ending: &Ending, log: Vec<String>, stored: bool) -> (Notice, bool) {
    if let Some(e) = &ending.error {
        return (
            Notice { tone: Tone::Error, text: format!("„{profile}“: {e}"), details: log, password_of: None },
            false,
        );
    }
    if ending.by_user {
        return (
            Notice {
                tone: Tone::Ok,
                text: format!("„{profile}“ wurde getrennt."),
                details: Vec::new(),
                password_of: None,
            },
            true,
        );
    }
    let Some(code) = ending.code else {
        return (
            Notice {
                tone: Tone::Error,
                text: format!("„{profile}“ wurde abgebrochen."),
                details: log,
                password_of: None,
            },
            false,
        );
    };
    let meaning = exit_code::describe(code);
    let normal = meaning.kind == Kind::Normal;
    let password_of = (stored && exit_code::credentials_suspect(code)).then(|| profile.to_owned());
    let notice = Notice {
        tone: if normal { Tone::Info } else { Tone::Error },
        text: format!("„{profile}“: {}", meaning.text),
        details: if normal { Vec::new() } else { log.into_iter().rev().take(40).rev().collect() },
        password_of,
    };
    (notice, normal)
}

/// The window handle of the main window (Windows), for restoring it and styling its frame.
fn main_window_handle(cc: &eframe::CreationContext<'_>) -> Option<Hwnd> {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    match cc.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        let parse = |a: &[&str]| Options::parse(a.iter().map(|s| (*s).to_owned()));
        assert_eq!(parse(&[]), Options::default());
        assert_eq!(parse(&["--connect", "Büro"]).connect.as_deref(), Some("Büro"));
        assert_eq!(parse(&["--connect=Büro PC"]).connect.as_deref(), Some("Büro PC"));
        assert_eq!(parse(&["-c", "x"]).connect.as_deref(), Some("x"));
        assert_eq!(parse(&["--connect"]).unknown, ["--connect"]);
        assert_eq!(parse(&["/v:pc"]).unknown, ["/v:pc"]);
        assert!(parse(&["--updated"]).updated);
        assert!(parse(&["--updated"]).unknown.is_empty());
    }

    #[test]
    fn endings() {
        let normal = Ending { code: Some(0), by_user: false, error: None };
        assert!(ending_notice("A", &normal, vec!["x".into()], true).1);
        assert!(ending_notice("A", &normal, vec![], true).0.details.is_empty());
        let wrong = Ending { code: Some(154), by_user: false, error: None };
        let (n, ok) = ending_notice("A", &wrong, vec!["log".into()], true);
        assert!(!ok);
        assert_eq!(n.password_of.as_deref(), Some("A"));
        assert_eq!(n.details, ["log"]);
        assert!(ending_notice("A", &wrong, vec![], false).0.password_of.is_none());
        let user = Ending { code: Some(12), by_user: true, error: None };
        assert_eq!(ending_notice("A", &user, vec![], true).0.tone, Tone::Ok);
        let failed = Ending { code: None, by_user: false, error: Some("kaputt".into()) };
        assert!(ending_notice("A", &failed, vec![], true).0.text.contains("kaputt"));
    }

    #[test]
    fn descriptions() {
        let p = Profile {
            name: "A".into(),
            host: "pc".into(),
            username: "u".into(),
            display: crate::config::Display { monitors: vec![2], ..Default::default() },
            ..Profile::default()
        };
        assert_eq!(describe(&p), "u @ pc · Vollbild · Monitor 2");
    }

    #[test]
    fn the_icon_is_square_and_has_transparent_corners() {
        let icon = app_icon();
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
        assert_eq!(icon.rgba[3], 0, "the corner is transparent");
        let center = ((32 * icon.width + 32) * 4) as usize;
        assert_eq!(icon.rgba[center + 3], 0xff);
    }

    #[test]
    fn version_names_the_package() {
        assert!(version().starts_with(env!("CARGO_PKG_VERSION")));
    }
}
