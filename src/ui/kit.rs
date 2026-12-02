//! The building blocks of the pages, in the look of Tessera's settings (`ui/kit.rs` there): page
//! header, cards, rows with a label column, switches and buttons.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Sense, Stroke, Ui, Vec2};

use super::theme::{self, LABEL_WIDTH, RADIUS, palette};
use crate::secret::Secret;

/// The title of a page with a line below it in the secondary colour.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(theme::HEADING_SIZE).family(theme::semibold()).color(palette().text));
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(theme::SMALL_SIZE).color(palette().weak));
    }
}

/// The title of a group of rows.
pub fn section_title(ui: &mut Ui, title: &str) {
    ui.add_space(theme::GROUP_GAP);
    ui.label(RichText::new(title).size(theme::SECTION_SIZE).family(theme::semibold()).color(palette().text));
    ui.add_space(2.0);
}

/// A card: one step lighter than the page, with a faint edge.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let p = palette();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
}

/// A [`card`] that also senses clicks on its background (a double click connects). The
/// background is registered before the content (`UiBuilder::sense`), so the buttons on the card
/// keep their clicks; sensing with `Response::interact` after the content would put the card on
/// top of its buttons and take every click.
///
/// Its labels cannot be selected: a selectable label takes clicks itself, so a double click on
/// the name of a connection would mark a word instead of reaching the card.
pub fn clickable_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        ui.style_mut().interaction.selectable_labels = false;
        card(ui, add).inner
    })
}

/// Whether `response` was clicked once: the further clicks of a double or triple click do not
/// count. A button that is replaced by another one at the same place after a click (*Verbinden*
/// by *Trennen*) does not take them as its own. How long a double click may take comes from
/// Windows (`platform::double_click_time`, set in `App::new`).
pub fn single_click(response: &egui::Response) -> bool {
    response.clicked() && !response.double_clicked() && !response.triple_clicked()
}

/// A row of a card: the label in a column of [`LABEL_WIDTH`], the field to its right, a help line
/// or a problem below the field.
pub fn row(ui: &mut Ui, label: &str, help: Option<&str>, problem: Option<&str>, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(LABEL_WIDTH, theme::INPUT_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(LABEL_WIDTH);
                ui.label(RichText::new(label).color(palette().text));
            },
        );
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(theme::INPUT_HEIGHT);
                add(ui);
            });
            if let Some(problem) = problem {
                ui.label(RichText::new(problem).size(theme::SMALL_SIZE).color(palette().error));
            } else if let Some(help) = help {
                ui.label(RichText::new(help).size(theme::SMALL_SIZE).color(palette().weak));
            }
        });
    });
    ui.add_space(4.0);
}

/// A single-line text field as high as the other input widgets ([`theme::INPUT_HEIGHT`]; egui's
/// own is only as high as its text plus 4 px), with the text centred vertically (Tessera's
/// `field`). Every single-line text field is made here.
pub fn field(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .min_size(Vec2::new(0.0, theme::INPUT_HEIGHT))
        .vertical_align(egui::Align::Center)
        .margin(Margin::symmetric(10, 2))
}

/// A password field ([`field`] in password mode). egui keeps an undo history with copies of
/// the text of every field; a password field keeps none (Fenestra drops it after each frame).
pub fn password_field(ui: &mut Ui, secret: &mut Secret, width: f32) -> egui::Response {
    let output = field(secret.text_mut()).password(true).desired_width(width).show(ui);
    let mut state = output.state;
    state.set_undoer(Default::default());
    state.store(ui.ctx(), output.response.id);
    output.response
}

/// The frame of a dialog: the popup look with room around the content.
pub fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.style())
        .inner_margin(Margin::same(16))
        .corner_radius(CornerRadius::same(theme::RADIUS_LARGE))
}

/// The thin line between rows.
pub fn separator(ui: &mut Ui) {
    let p = palette();
    let rect = ui.available_rect_before_wrap();
    let y = rect.top() + 2.0;
    ui.painter().hline(rect.left()..=rect.right(), y, Stroke::new(1.0_f32, p.border));
    ui.add_space(6.0);
}

/// The primary button: filled with the accent.
pub fn primary(ui: &mut Ui, text: &str) -> egui::Response {
    let p = palette();
    let button = egui::Button::new(RichText::new(text).color(p.on_accent))
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(RADIUS))
        .min_size(Vec2::new(0.0, theme::INPUT_HEIGHT));
    let response = ui.add(button);
    if response.hovered() {
        ui.painter().rect_filled(response.rect, CornerRadius::same(RADIUS), Color32::from_white_alpha(12));
    }
    response
}

/// A normal button.
pub fn button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(text).min_size(Vec2::new(0.0, theme::INPUT_HEIGHT)))
}

/// A button whose action drops something (red text).
pub fn danger(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(text).color(palette().error)).min_size(Vec2::new(0.0, theme::INPUT_HEIGHT)))
}

/// A square button with an icon of the Windows icon font, or `fallback` (a short word) when the
/// font is missing; `tip` is shown under the pointer.
pub fn icon_button(ui: &mut Ui, icon: char, fallback: &str, tip: &str, has_icons: bool) -> egui::Response {
    let text = if has_icons {
        RichText::new(icon.to_string()).family(theme::icons()).size(14.0)
    } else {
        RichText::new(fallback)
    };
    let size = if has_icons { Vec2::splat(theme::INPUT_HEIGHT) } else { Vec2::new(0.0, theme::INPUT_HEIGHT) };
    ui.add(egui::Button::new(text).min_size(size)).on_hover_text(tip)
}

/// A switch for true/false (Tessera's switch: the accent when on).
pub fn switch(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let p = palette();
    let size = theme::SWITCH_SIZE;
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let fill = if *on { p.accent } else { p.field };
    let edge = if *on {
        p.accent
    } else if response.hovered() {
        p.field_border_hover
    } else {
        p.field_border
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(radius as u8),
        fill,
        Stroke::new(1.0_f32, edge),
        egui::StrokeKind::Inside,
    );
    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob = if *on { p.on_accent } else { p.weak };
    ui.painter().circle_filled(egui::pos2(knob_x, rect.center().y), radius - 4.0, knob);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(radius as u8 + 2),
            Stroke::new(2.0_f32, p.accent),
            egui::StrokeKind::Outside,
        );
    }
    response
}

/// A switch with a label after it.
pub fn switch_row(ui: &mut Ui, label: &str, help: Option<&str>, on: &mut bool) -> bool {
    let mut changed = false;
    row(ui, label, help, None, |ui| {
        changed = switch(ui, on).changed();
    });
    changed
}

/// How serious a notice is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Ok,
    Warning,
    Error,
}

impl Tone {
    pub fn color(self) -> Color32 {
        let p = palette();
        match self {
            Self::Info => p.info,
            Self::Ok => p.ok,
            Self::Warning => p.warning,
            Self::Error => p.error,
        }
    }
}

/// A card with a coloured bar at its left edge.
pub fn notice<R>(ui: &mut Ui, tone: Tone, add: impl FnOnce(&mut Ui) -> R) -> R {
    let inner = card(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 18.0), Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(1), tone.color());
            ui.vertical(add).inner
        })
        .inner
    });
    inner.inner
}

/// Text in the secondary colour and small size.
pub fn weak(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(theme::SMALL_SIZE).color(palette().weak));
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

    /// Draws `run` in a frame at `time` with `events`, like a real window would.
    fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>, run: &mut impl FnMut(&mut egui::Ui)) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            time: Some(time),
            events,
            ..RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| run(ui));
        });
    }

    fn press(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() }
    }

    /// What a click sequence did.
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct Clicks {
        /// Clicks the button took.
        button: usize,
        /// Of those, single clicks ([`super::single_click`]).
        single: usize,
        /// Whether the card saw a double click.
        double: bool,
    }

    /// The rects of a card's label, its button and the card itself.
    #[derive(Debug, Clone, Copy)]
    struct Rects {
        label: Rect,
        button: Rect,
        card: Rect,
    }

    /// Clicks (`count` times) at the point `at` picks from the rects of a card like a row of the
    /// list (a name and a button).
    fn click(count: usize, at: impl Fn(Rects) -> Pos2) -> Clicks {
        click_slowly(count, 0.05, None, at)
    }

    /// [`click`] with `gap` seconds between presses and releases, and the double click time
    /// `delay` (egui's 0.3 s without).
    fn click_slowly(count: usize, gap: f64, delay: Option<f64>, at: impl Fn(Rects) -> Pos2) -> Clicks {
        let ctx = egui::Context::default();
        if let Some(delay) = delay {
            ctx.options_mut(|o| o.input_options.max_double_click_delay = delay);
        }
        let rects = Cell::new(Rects { label: Rect::NOTHING, button: Rect::NOTHING, card: Rect::NOTHING });
        let clicks = Cell::new(Clicks::default());
        let mut run = |ui: &mut egui::Ui| {
            let (mut r, mut c) = (rects.get(), clicks.get());
            let card = super::clickable_card(ui, |ui| {
                ui.horizontal(|ui| {
                    r.label = ui.label("Arbeitsplatz").rect;
                    let b = ui.button("Verbinden");
                    r.button = b.rect;
                    c.button += usize::from(b.clicked());
                    c.single += usize::from(super::single_click(&b));
                });
            });
            r.card = card.response.rect;
            c.double |= card.response.double_clicked();
            rects.set(r);
            clicks.set(c);
        };
        frame(&ctx, 0.0, vec![], &mut run);
        frame(&ctx, 0.1, vec![], &mut run);
        let pos = at(rects.get());
        let mut time = 0.2;
        frame(&ctx, time, vec![Event::PointerMoved(pos)], &mut run);
        for _ in 0..count {
            for pressed in [true, false] {
                time += gap;
                frame(&ctx, time, vec![press(pos, pressed)], &mut run);
            }
        }
        frame(&ctx, time + gap, vec![], &mut run);
        clicks.get()
    }

    /// The buttons on a card in the list took no clicks (the card's double click lay on top).
    #[test]
    fn a_button_on_a_clickable_card_gets_its_click() {
        assert_eq!(click(1, |r| r.button.center()), Clicks { button: 1, single: 1, double: false });
    }

    #[test]
    fn a_double_click_on_the_card_itself_is_seen() {
        assert!(click(2, |r| r.card.right_bottom() - Vec2::splat(4.0)).double);
    }

    /// Selectable labels took the double click on the name of a connection.
    #[test]
    fn a_double_click_on_the_name_reaches_the_card() {
        let clicks = click(2, |r| r.label.center());
        assert_eq!(clicks, Clicks { button: 0, single: 0, double: true });
    }

    /// A double click on *Verbinden* connected and then hit *Trennen*, which took its place.
    #[test]
    fn a_double_click_on_a_button_is_one_single_click() {
        let clicks = click(2, |r| r.button.center());
        assert_eq!((clicks.button, clicks.single, clicks.double), (2, 1, false));
        assert_eq!(click(3, |r| r.button.center()).single, 1, "a triple click is one click too");
        assert_eq!(click(4, |r| r.button.center()).single, 1);
        // Windows allows 0.5 s by default; with that time a slow double click is one click.
        assert_eq!(click_slowly(2, 0.2, None, |r| r.button.center()).single, 2, "egui alone: two clicks");
        assert_eq!(click_slowly(2, 0.2, Some(0.5), |r| r.button.center()).single, 1);
    }
}
