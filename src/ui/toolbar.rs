//! The toolbar over a running session: a small window without frame, centered at the top edge
//! of the session (like the connection bar of Windows' own client).
//!
//! It is a deferred egui viewport, so it is drawn on its own, also while the main window is
//! minimized. Where it is, whether it is shown and that it stays on top is the session watcher's
//! job ([`crate::session`]); this module draws it, answers clicks and, on its first frame, finds
//! its own window and makes it a toolbar (`WS_EX_NOACTIVATE`, so a click never takes the keyboard
//! from the session). That happens here on the UI thread, which owns the window; the watcher only
//! moves and hides it asynchronously.
//!
//! Unless it is pinned, it shrinks to a handle at the top edge a moment after the pointer left it
//! and opens again when the pointer touches the handle.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2, ViewportCommand};

use super::kit;
use super::theme::{self, icon, palette};
use crate::platform::{self, Hwnd};
use crate::session::{Control, Phase};

/// The size of the open toolbar with icons, without them (short words instead), and of the
/// handle it shrinks to.
const OPEN_ICONS: Vec2 = Vec2::new(452.0, 36.0);
const OPEN_WORDS: Vec2 = Vec2::new(760.0, 36.0);
const HANDLE: Vec2 = Vec2::new(128.0, 8.0);

/// How long the toolbar stays open after the pointer left it, and after the connection opened.
const STAY_OPEN: f64 = 1.2;
const FIRST_OPEN: f64 = 3.0;

/// What the toolbar asks of the main window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Open the settings of this profile.
    OpenSettings(String),
}

/// Requests of the toolbars for the main window.
pub type Inbox = Arc<Mutex<Vec<Request>>>;

/// Everything the toolbar of one session needs (it lives in the viewport's callback).
#[derive(Debug, Clone)]
pub struct Toolbar {
    pub control: Control,
    pub profile: String,
    /// The title of its window ([`crate::session::toolbar_title`]), to find it.
    pub title: String,
    pub has_icons: bool,
    pub inbox: Inbox,
    pub main_window: Option<Hwnd>,
}

/// What the toolbar remembers between frames.
#[derive(Debug, Clone, Copy, Default)]
struct Memory {
    open_until: f64,
    started: bool,
    size: Option<Vec2>,
}

/// The window of the toolbar titled `title`. It starts outside the screen; the watcher moves it
/// over the session.
pub fn viewport(title: String, has_icons: bool) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_active(false)
        .with_position(egui::pos2(-30000.0, -30000.0))
        .with_inner_size(if has_icons { OPEN_ICONS } else { OPEN_WORDS })
}

/// `h:mm:ss`.
pub fn duration(seconds: u64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

impl Toolbar {
    /// Draws the toolbar (the viewport's callback).
    pub fn show(&self, ctx: &egui::Context) {
        theme::follow(ctx);
        let p = palette();
        let now = ctx.input(|i| i.time);
        self.register_window();
        // Every toolbar has its own memory (the viewports share one egui context).
        let id = egui::Id::new(("fenestra-toolbar", ctx.viewport_id()));
        let mut memory: Memory = ctx.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        if !memory.started {
            memory.started = true;
            memory.open_until = now + FIRST_OPEN;
        }
        if ctx.input(|i| i.pointer.has_pointer()) {
            memory.open_until = now + STAY_OPEN;
        }
        let (pinned, since) = {
            let s = self.control.state();
            let since = match s.phase {
                Phase::Connected { since } => Some(since),
                _ => None,
            };
            (s.pinned, since)
        };
        let open = pinned || now < memory.open_until;
        let size = match (open, self.has_icons) {
            (false, _) => HANDLE,
            (true, true) => OPEN_ICONS,
            (true, false) => OPEN_WORDS,
        };
        if memory.size != Some(size) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            memory.size = Some(size);
        }
        let frame = egui::Frame::new().fill(p.surface).stroke(Stroke::new(1.0_f32, p.border_strong));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            if open {
                self.bar(ui, pinned, since);
            } else {
                let rect = ui.max_rect();
                let pill = egui::Rect::from_center_size(rect.center(), Vec2::new(36.0, 3.0));
                ui.painter().rect_filled(pill, CornerRadius::same(2), p.weak);
            }
        });
        ctx.data_mut(|d| d.insert_temp(id, memory));
        if open {
            // The clock, and closing after the pointer left.
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    /// Finds this toolbar's window, prepares it and hands it to the watcher, until it is known.
    fn register_window(&self) {
        let known = self.control.state().toolbar;
        if known.is_some_and(platform::is_window) {
            return;
        }
        if let Some(hwnd) = platform::own_window(&self.title) {
            platform::prepare_toolbar(hwnd);
            self.control.set_toolbar_window(hwnd);
        }
    }

    fn bar(&self, ui: &mut egui::Ui, pinned: bool, since: Option<Instant>) {
        let p = palette();
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, p.ok);
            let clock = since.map(|s| duration(s.elapsed().as_secs())).unwrap_or_default();
            // The hint of the button under the pointer replaces name and time.
            let hint_id = egui::Id::new(("fenestra-toolbar-hint", ui.ctx().viewport_id()));
            let hint: Option<String> = ui.ctx().data(|d| d.get_temp(hint_id));
            let status = hint.unwrap_or_else(|| format!("{}  {clock}", self.profile));
            let width = if self.has_icons { 180.0 } else { 200.0 };
            ui.allocate_ui_with_layout(
                Vec2::new(width, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(width);
                    ui.add(egui::Label::new(RichText::new(status).size(theme::SMALL_SIZE).color(p.text)).truncate());
                },
            );
            let mut hovered: Option<&str> = None;
            let mut tool = |ui: &mut egui::Ui, glyph: char, word: &str, tip: &'static str, color: Color32| {
                let clicked = self.tool_button(ui, glyph, word, color);
                if clicked.hovered() {
                    hovered = Some(tip);
                }
                // The second click of a double click would toggle full screen or the grab back.
                kit::single_click(&clicked)
            };
            if tool(ui, icon::FULLSCREEN, "Vollbild", "Vollbild ein oder aus", p.text) {
                self.control.toggle_fullscreen();
            }
            if tool(ui, icon::MINIMIZE, "Minimieren", "Sitzung minimieren", p.text) {
                self.control.minimize();
            }
            if tool(ui, icon::KEYBOARD, "Eingabe", "Tastatur und Maus fangen oder freigeben", p.text) {
                self.control.toggle_grab();
            }
            if tool(ui, icon::REFRESH, "Neu", "Neu verbinden", p.text) {
                self.control.reconnect();
            }
            if tool(ui, icon::SETTINGS, "Einstellungen", "Einstellungen dieser Verbindung", p.text) {
                self.inbox
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(Request::OpenSettings(self.profile.clone()));
                if let Some(main) = self.main_window {
                    platform::restore(main);
                }
                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
            }
            let (pin_glyph, pin_word, pin_tip) = if pinned {
                (icon::UNPIN, "Lösen", "Toolbar automatisch ausblenden")
            } else {
                (icon::PIN, "Anheften", "Toolbar anheften")
            };
            if tool(ui, pin_glyph, pin_word, pin_tip, p.text) {
                self.control.set_pinned(!pinned);
            }
            if tool(ui, icon::DISCONNECT, "Trennen", "Verbindung trennen", p.error) {
                self.control.disconnect();
            }
            ui.ctx().data_mut(|d| match hovered {
                Some(tip) => d.insert_temp(hint_id, tip.to_owned()),
                None => d.remove::<String>(hint_id),
            });
        });
    }

    /// A flat button: the icon (or word), a fill under the pointer.
    fn tool_button(&self, ui: &mut egui::Ui, glyph: char, word: &str, color: Color32) -> egui::Response {
        let p = palette();
        let text = if self.has_icons {
            RichText::new(glyph.to_string()).family(theme::icons()).size(14.0).color(color)
        } else {
            RichText::new(word).size(theme::SMALL_SIZE).color(color)
        };
        let galley = egui::WidgetText::from(text).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
        let width = if self.has_icons { 30.0 } else { galley.size().x + 16.0 };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(6), p.surface_hover);
        }
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, color);
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_reads_like_a_clock() {
        assert_eq!(duration(0), "0:00:00");
        assert_eq!(duration(59), "0:00:59");
        assert_eq!(duration(3 * 3600 + 7 * 60 + 5), "3:07:05");
    }
}
