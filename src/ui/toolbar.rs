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

use eframe::egui::{self, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Vec2, ViewportCommand};

use super::icons::{self, Icon};
use super::kit;
use super::theme::{self, palette};
use crate::platform::{self, Hwnd};
use crate::session::{Control, Phase};

/// The size of the open toolbar and of the handle it shrinks to.
const OPEN: Vec2 = Vec2::new(424.0, 36.0);
const HANDLE: Vec2 = Vec2::new(128.0, 8.0);
/// The lower corners of the toolbar and of the handle (the upper ones touch the session's edge).
const CORNER: u8 = 8;
const HANDLE_CORNER: u8 = 6;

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
/// over the session. It is transparent around its rounded lower corners.
pub fn viewport(title: String) -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(title)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_active(false)
        .with_position(egui::pos2(-30000.0, -30000.0))
        .with_inner_size(OPEN)
}

/// `h:mm:ss`.
pub fn duration(seconds: u64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

impl Toolbar {
    /// Draws the toolbar (the viewport's callback).
    pub fn show(&self, ctx: &egui::Context) {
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
        let size = if open { OPEN } else { HANDLE };
        if memory.size != Some(size) {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            memory.size = Some(size);
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            // `#0C0C0C` at 95 % with an edge of white at 12 %, rounded below; the panel reaches
            // above the window, so its upper edge is not drawn.
            let rect = ctx.content_rect();
            let corner = if open { CORNER } else { HANDLE_CORNER };
            let panel = Rect::from_min_max(rect.min - Vec2::new(0.0, 4.0), rect.max);
            ui.painter().rect(
                panel,
                CornerRadius { nw: 0, ne: 0, sw: corner, se: corner },
                p.menu,
                Stroke::new(1.0_f32, Color32::from_white_alpha(31)),
                StrokeKind::Inside,
            );
            if open {
                self.bar(ui, pinned, since);
            } else {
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
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(12.0);
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, p.ok);
            ui.add_space(8.0);
            let clock = since.map(|s| duration(s.elapsed().as_secs())).unwrap_or_default();
            // The hint of the button under the pointer replaces name and time.
            let hint_id = egui::Id::new(("fenestra-toolbar-hint", ui.ctx().viewport_id()));
            let hint: Option<String> = ui.ctx().data(|d| d.get_temp(hint_id));
            let mut status = egui::text::LayoutJob::default();
            let small = |family: egui::FontFamily| egui::FontId::new(theme::SMALL_SIZE, family);
            let format = |family, color| egui::TextFormat { font_id: small(family), color, ..Default::default() };
            match hint {
                Some(hint) => status.append(&hint, 0.0, format(egui::FontFamily::Proportional, p.text)),
                None => {
                    status.append(&self.profile, 0.0, format(theme::semibold(), p.text));
                    status.append(&clock, 8.0, format(egui::FontFamily::Proportional, p.weak));
                }
            }
            let width = 180.0;
            ui.allocate_ui_with_layout(
                Vec2::new(width, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(width);
                    ui.add(egui::Label::new(status).truncate());
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_space(4.0);
                let mut hovered: Option<&str> = None;
                let mut tool = |ui: &mut egui::Ui, glyph: Icon, tip: &'static str, color: Color32, on: bool| {
                    let clicked = tool_button(ui, glyph, tip, color, on);
                    if clicked.hovered() {
                        hovered = Some(tip);
                    }
                    // The second click of a double click would toggle full screen or the grab back.
                    kit::single_click(&clicked)
                };
                // Right to left: Trennen is the last button.
                if tool(ui, Icon::Close, "Verbindung trennen", p.error, false) {
                    self.control.disconnect();
                }
                let (pin_glyph, pin_tip) = if pinned {
                    (Icon::Unpin, "Toolbar automatisch ausblenden")
                } else {
                    (Icon::Pin, "Toolbar anheften")
                };
                if tool(ui, pin_glyph, pin_tip, p.text, pinned) {
                    self.control.set_pinned(!pinned);
                }
                if tool(ui, Icon::Gear, "Einstellungen dieser Verbindung", p.text, false) {
                    self.inbox
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(Request::OpenSettings(self.profile.clone()));
                    if let Some(main) = self.main_window {
                        platform::restore(main);
                    }
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                }
                if tool(ui, Icon::Refresh, "Neu verbinden", p.text, false) {
                    self.control.reconnect();
                }
                if tool(ui, Icon::Keyboard, "Tastatur und Maus fangen oder freigeben", p.text, false) {
                    self.control.toggle_grab();
                }
                if tool(ui, Icon::Minimize, "Sitzung minimieren", p.text, false) {
                    self.control.minimize();
                }
                if tool(ui, Icon::Fullscreen, "Vollbild ein oder aus", p.text, false) {
                    self.control.toggle_fullscreen();
                }
                ui.ctx().data_mut(|d| match hovered {
                    Some(tip) => d.insert_temp(hint_id, tip.to_owned()),
                    None => d.remove::<String>(hint_id),
                });
            });
        });
    }
}

/// A flat button of the toolbar (26 × 26): the icon, white at 12 % under the pointer or when `on`.
fn tool_button(ui: &mut egui::Ui, icon: Icon, tip: &str, color: Color32, on: bool) -> egui::Response {
    let p = palette();
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(theme::INPUT_HEIGHT), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    if response.hovered() || on {
        let fill = if response.is_pointer_button_down_on() { p.pressed } else { p.hover };
        ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS_SMALL), fill);
    }
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(16.0)), icon, color);
    response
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
