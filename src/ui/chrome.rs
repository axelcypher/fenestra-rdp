//! The frame of the main window in Latinum Glas: Fenestra draws its own title bar (40 px, its
//! symbol, the title, the window buttons 46 × 40) and edges to resize, so that the glass reaches
//! from the top edge to the bottom (`with_decorations(false)`; Windows keeps the frame styles, so
//! snapping, Alt+F4, the window menu and the shadow stay).
//!
//! Glass: Windows 11 (22H2 and later) blurs the desktop behind the window (DWM's acrylic
//! backdrop), the window lays its veil (`#161616` at 72 %) over it. Without it (older Windows,
//! the setting *Durchscheinender Fensterhintergrund* off, an error) the window is `#161616`.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, Order, PointerButton, Rect, Sense, Vec2, ViewportCommand,
    viewport::ResizeDirection,
};

use super::icons::{self, Icon};
use super::theme::{self, TITLE_BUTTON_WIDTH, TITLE_HEIGHT, palette};
use crate::platform::{self, Hwnd};

/// How the window's background is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The veil over the blurred desktop.
    Glass,
    /// `#161616`.
    Solid,
}

impl Look {
    /// The look: glass only when it is wanted and Windows took the backdrop.
    pub const fn choose(wanted: bool, backdrop_taken: bool) -> Self {
        if wanted && backdrop_taken { Self::Glass } else { Self::Solid }
    }

    /// The fill of the window's panels.
    pub fn fill(self) -> Color32 {
        match self {
            Self::Glass => palette().veil,
            Self::Solid => palette().window,
        }
    }
}

/// Asks Windows for the backdrop when `wanted` (or switches it off) and returns the look.
pub fn apply_look(window: Option<Hwnd>, wanted: bool) -> Look {
    let taken = window.is_some_and(|h| platform::set_backdrop(h, wanted)) && wanted;
    Look::choose(wanted, taken)
}

/// What a click in the title bar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    Minimize,
    Maximize,
    Close,
}

/// One window button: 46 × 40, the icon in the secondary colour; under the pointer white at
/// 12 % (the close button Windows red with a white icon).
fn window_button(ui: &mut egui::Ui, rect: Rect, icon: Icon, button: Button, tip: &str) -> egui::Response {
    let p = palette();
    let response = ui.interact(rect, Id::new(("fenestra-window-button", tip)), Sense::click());
    let over = response.hovered();
    let down = response.is_pointer_button_down_on();
    let (fill, color) = match (button, over || down) {
        (Button::Close, true) => (if down { p.close.gamma_multiply(0.85) } else { p.close }, Color32::WHITE),
        (_, true) => (if down { p.pressed } else { p.hover }, p.text),
        (_, false) => (Color32::TRANSPARENT, p.weak),
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    let r = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    icons::paint(ui.painter(), r, icon, color);
    response.on_hover_text(tip)
}

/// Draws the title bar into `ui` (a panel of [`TITLE_HEIGHT`]) and handles moving, double clicks,
/// the window menu and the window buttons.
pub fn title_bar(ui: &mut egui::Ui, title: &str, window: Option<Hwnd>) {
    let p = palette();
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    // The background first: the buttons drawn later lie on top of it and take their own clicks.
    let bar = ui.interact(rect, Id::new("fenestra-title-bar"), Sense::click_and_drag());
    if bar.double_clicked_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    } else if bar.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if bar.secondary_clicked()
        && let (Some(h), Some(pos)) = (window, bar.interact_pointer_pos())
    {
        let (x, y) = screen_pixels(&ctx, pos);
        platform::show_window_menu(h, x, y);
    }
    let symbol = Rect::from_min_size(egui::pos2(rect.left() + 12.0, rect.center().y - 9.0), Vec2::splat(18.0));
    icons::paint_app(ui.painter(), symbol);
    ui.painter().text(
        egui::pos2(symbol.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::new(theme::BODY_SIZE, theme::semibold()),
        p.text,
    );
    let size = Vec2::new(TITLE_BUTTON_WIDTH, TITLE_HEIGHT);
    let close = Rect::from_min_size(egui::pos2(rect.right() - size.x, rect.top()), size);
    let maximize = close.translate(Vec2::new(-size.x, 0.0));
    let minimize = maximize.translate(Vec2::new(-size.x, 0.0));
    if window_button(ui, minimize, Icon::Minimize, Button::Minimize, "Minimieren").clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    let (icon, tip) = if maximized { (Icon::Restore, "Verkleinern") } else { (Icon::Maximize, "Maximieren") };
    if window_button(ui, maximize, icon, Button::Maximize, tip).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if window_button(ui, close, Icon::Close, Button::Close, "Schließen").clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

/// `pos` (points in the window) in screen pixels.
fn screen_pixels(ctx: &egui::Context, pos: egui::Pos2) -> (i32, i32) {
    let origin = ctx.input(|i| i.viewport().inner_rect.map_or(egui::Pos2::ZERO, |r| r.min));
    let ppp = ctx.pixels_per_point();
    let screen = (origin + pos.to_vec2()) * ppp;
    (screen.x.round() as i32, screen.y.round() as i32)
}

/// How far from the edge the pointer resizes the window, and the corners.
const EDGE: f32 = 5.0;
const CORNER: f32 = 12.0;

/// The zones along the edges of `rect` that resize the window, with their pointer.
pub fn resize_zones(rect: Rect) -> [(ResizeDirection, Rect, CursorIcon); 8] {
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    let zone = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    [
        (ResizeDirection::NorthWest, zone(l, t, l + CORNER, t + CORNER), CursorIcon::ResizeNwSe),
        (ResizeDirection::NorthEast, zone(r - CORNER, t, r, t + CORNER), CursorIcon::ResizeNeSw),
        (ResizeDirection::SouthWest, zone(l, b - CORNER, l + CORNER, b), CursorIcon::ResizeNeSw),
        (ResizeDirection::SouthEast, zone(r - CORNER, b - CORNER, r, b), CursorIcon::ResizeNwSe),
        (ResizeDirection::North, zone(l, t, r, t + EDGE), CursorIcon::ResizeVertical),
        (ResizeDirection::South, zone(l, b - EDGE, r, b), CursorIcon::ResizeVertical),
        (ResizeDirection::West, zone(l, t, l + EDGE, b), CursorIcon::ResizeHorizontal),
        (ResizeDirection::East, zone(r - EDGE, t, r, b), CursorIcon::ResizeHorizontal),
    ]
}

/// The edges that resize the window (not when it is maximized), on top of everything else.
pub fn resize_edges(ctx: &egui::Context) {
    let (maximized, fullscreen) =
        ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if maximized || fullscreen {
        return;
    }
    let rect = ctx.content_rect();
    egui::Area::new(Id::new("fenestra-resize")).order(Order::Foreground).fixed_pos(rect.min).movable(false).show(
        ctx,
        |ui| {
            // Corners first: they win over the edges they touch.
            for (i, (direction, zone, cursor)) in resize_zones(rect).into_iter().enumerate() {
                let response = ui.interact(zone, Id::new(("fenestra-resize", i)), Sense::drag());
                if response.hovered() || response.is_pointer_button_down_on() {
                    ctx.set_cursor_icon(cursor);
                }
                if response.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
                    ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_only_when_wanted_and_taken() {
        assert_eq!(Look::choose(true, true), Look::Glass);
        assert_eq!(Look::choose(true, false), Look::Solid, "older Windows or an error");
        assert_eq!(Look::choose(false, true), Look::Solid);
        assert_eq!(Look::choose(false, false), Look::Solid);
        assert_eq!(Look::Glass.fill().a(), 0xb8);
        assert_eq!(Look::Solid.fill(), Color32::from_rgb(0x16, 0x16, 0x16));
    }

    /// Without Windows (tests, development builds) there is no backdrop.
    #[cfg(not(windows))]
    #[test]
    fn elsewhere_the_window_is_solid() {
        assert_eq!(apply_look(Some(1), true), Look::Solid);
        assert_eq!(apply_look(None, true), Look::Solid);
    }

    #[test]
    fn the_zones_lie_on_the_edges_and_corners_come_first() {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(800.0, 620.0));
        let zones = resize_zones(rect);
        for (_, zone, _) in &zones {
            assert!(rect.contains_rect(*zone));
            let near_edge = zone.left() <= rect.left() + EDGE
                || zone.right() >= rect.right() - EDGE
                || zone.top() <= rect.top() + EDGE
                || zone.bottom() >= rect.bottom() - EDGE;
            assert!(near_edge, "{zone:?}");
        }
        assert_eq!(zones[0].0, ResizeDirection::NorthWest);
        // The middle of the window resizes nothing.
        assert!(zones.iter().all(|(_, z, _)| !z.contains(rect.center())));
    }
}
