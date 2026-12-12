//! The building blocks of the pages in Latinum Glas: page header, cards, rows with a label
//! column, buttons with icons, fields, switches, check boxes, radio buttons, banners, menus and
//! the progress of a download.

use eframe::egui::{
    self, Color32, CornerRadius, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    WidgetText, WidgetType,
};

use super::icons::{self, Icon};
use super::theme::{self, GROUP_GAP, ICON_SIZE, LABEL_WIDTH, RADIUS, RADIUS_LARGE, RADIUS_SMALL, palette};
use crate::secret::Secret;

/// The title of a page, a line below it in the secondary colour.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new(title).size(theme::HEADING_SIZE).family(theme::semibold()).color(palette().text));
        if !subtitle.is_empty() {
            ui.label(RichText::new(subtitle).size(theme::SMALL_SIZE).color(palette().weak));
        }
    });
}

/// The head of a group of rows: 12/600 in the secondary colour.
pub fn section_title(ui: &mut Ui, title: &str) {
    ui.add_space(GROUP_GAP + 4.0);
    ui.label(RichText::new(title).size(theme::SMALL_SIZE).family(theme::semibold()).color(palette().weak));
    ui.add_space(2.0);
}

/// The frame of a card: white at 4 % with a fine edge, corners 8.
fn card_frame(margin: Margin) -> egui::Frame {
    let p = palette();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.line_fine))
        .corner_radius(CornerRadius::same(RADIUS_LARGE))
        .inner_margin(margin)
}

/// A card of settings.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    card_frame(Margin::symmetric(14, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    })
}

/// A card of the list that also senses clicks on its background (a double click connects) and
/// lights up under the pointer. The background is registered before the content
/// (`UiBuilder::sense`), so the buttons on the card keep their clicks; sensing with
/// `Response::interact` after the content would put the card on top of its buttons and take
/// every click.
///
/// Its labels cannot be selected: a selectable label takes clicks itself, so a double click on
/// the name of a connection would mark a word instead of reaching the card.
pub fn clickable_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let background = ui.painter().add(egui::Shape::Noop);
    let inner = ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        ui.style_mut().interaction.selectable_labels = false;
        egui::Frame::new()
            .inner_margin(Margin { left: 16, right: 12, top: 10, bottom: 10 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
    });
    let p = palette();
    let (fill, edge) =
        if inner.response.contains_pointer() { (p.raised, p.line_field) } else { (p.surface, p.line_fine) };
    let shape = egui::epaint::RectShape::new(
        inner.response.rect,
        CornerRadius::same(RADIUS_LARGE),
        fill,
        Stroke::new(1.0_f32, edge),
        StrokeKind::Inside,
    );
    ui.painter().set(background, shape);
    inner
}

/// Whether `response` was clicked once: the further clicks of a double or triple click do not
/// count. A button that is replaced by another one at the same place after a click (*Verbinden*
/// by *Trennen*) does not take them as its own. How long a double click may take comes from
/// Windows (`platform::double_click_time`, set in `App::new`).
pub fn single_click(response: &Response) -> bool {
    response.clicked() && !response.double_clicked() && !response.triple_clicked()
}

/// A row of a card: the label in a column of [`LABEL_WIDTH`], the field to its right, a help line
/// or a problem below the field.
pub fn row(ui: &mut Ui, label: &str, help: Option<&str>, problem: Option<&str>, add: impl FnOnce(&mut Ui)) {
    // At least ROW_HEIGHT: the controls with room above and below.
    // (egui adds the item spacing once after the controls, not after a space.)
    let room = (theme::ROW_HEIGHT - theme::INPUT_HEIGHT) / 2.0;
    ui.add_space(room);
    ui.horizontal_top(|ui| {
        // A long label wraps inside its column; its first line sits level with the controls.
        ui.allocate_ui_with_layout(
            Vec2::new(LABEL_WIDTH, theme::INPUT_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(LABEL_WIDTH);
                let line = ui.text_style_height(&egui::TextStyle::Body);
                ui.add_space(((theme::INPUT_HEIGHT - line) / 2.0).max(0.0));
                ui.add(egui::Label::new(RichText::new(label).color(palette().text)).wrap());
            },
        );
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal_wrapped(|ui| {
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
    ui.add_space(room - ui.spacing().item_spacing.y);
}

/// A single-line text field as high as the other input widgets ([`theme::INPUT_HEIGHT`]), with
/// the text centred vertically. Every single-line text field is made here.
pub fn field(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .min_size(Vec2::new(0.0, theme::INPUT_HEIGHT))
        .vertical_align(egui::Align::Center)
        .margin(Margin::symmetric(theme::FIELD_PADDING, 2))
}

/// A password field ([`field`] in password mode). egui keeps an undo history with copies of
/// the text of every field; a password field keeps none (Fenestra drops it after each frame).
pub fn password_field(ui: &mut Ui, secret: &mut Secret, width: f32) -> Response {
    let output = field(secret.text_mut()).password(true).desired_width(width).show(ui);
    let mut state = output.state;
    state.set_undoer(Default::default());
    state.store(ui.ctx(), output.response.id);
    output.response
}

/// A text field of several lines in the monospace font (arguments, a log).
pub fn text_area(text: &mut dyn egui::TextBuffer, rows: usize) -> egui::TextEdit<'_> {
    egui::TextEdit::multiline(text)
        .desired_rows(rows)
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace)
        .margin(Margin::symmetric(theme::FIELD_PADDING, 5))
}

/// The frame of a dialog: `#0C0C0C` at 95 %, corners 8, room around the content.
pub fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    let p = palette();
    egui::Frame::popup(&ctx.style())
        .fill(p.menu)
        .stroke(Stroke::new(1.0_f32, p.line_field))
        .inner_margin(Margin::same(16))
        .corner_radius(CornerRadius::same(RADIUS_LARGE))
}

/// The dimming behind a dialog.
pub const DIM: Color32 = Color32::from_black_alpha(115);

/// A dialog in [`dialog_frame`] over the dimmed page. The title bar stays as it is and usable
/// ([`super::chrome::title_bar`]): the dimming starts below it.
pub fn modal(ctx: &egui::Context, id: &str) -> egui::Modal {
    // Once per frame, however many dialogs are open.
    let dim = egui::Id::new("fenestra-dim");
    let pass = ctx.cumulative_pass_nr();
    if ctx.data(|d| d.get_temp::<u64>(dim)) != Some(pass) {
        ctx.data_mut(|d| d.insert_temp(dim, pass));
        let mut page = ctx.content_rect();
        page.min.y += theme::TITLE_HEIGHT;
        ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, dim)).rect_filled(page, CornerRadius::ZERO, DIM);
    }
    egui::Modal::new(egui::Id::new(id)).frame(dialog_frame(ctx)).backdrop_color(Color32::TRANSPARENT)
}

/// The row of buttons at the end of a dialog.
pub fn dialog_buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(GROUP_GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui)
    })
    .inner
}

/// The title of a dialog.
pub fn dialog_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).family(theme::semibold()).size(theme::SECTION_SIZE).color(palette().text));
}

/// A box inside a dialog (release notes): white 4 %, a fine edge, corners 8.
pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette();
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.line_fine))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The thin line between rows of a card.
pub fn separator(ui: &mut Ui) {
    let p = palette();
    ui.add_space(4.0);
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(rect.left()..=rect.right(), rect.top(), Stroke::new(1.0_f32, p.line_fine));
    ui.add_space(5.0);
}

/// The kinds of buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// White with dark text: the one main action.
    Primary,
    /// White at 8 % with an edge.
    Normal,
    /// Like [`Kind::Normal`], with red text: the action drops something.
    Danger,
    /// Without fill until the pointer is over it.
    Ghost,
}

/// Draws a button of `kind` with an optional icon before the text (only the icon when `text` is
/// empty; then `tip` names it).
pub fn action(ui: &mut Ui, kind: Kind, icon: Option<Icon>, text: &str, tip: &str) -> Response {
    let p = palette();
    let font = if kind == Kind::Primary { theme::semibold() } else { egui::FontFamily::Proportional };
    let text_color = match kind {
        Kind::Primary => p.on_accent,
        Kind::Danger => p.error,
        Kind::Normal | Kind::Ghost => p.text,
    };
    let galley = (!text.is_empty()).then(|| {
        WidgetText::from(RichText::new(text).family(font).size(theme::BODY_SIZE)).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        )
    });
    let icon_width = if icon.is_some() { ICON_SIZE } else { 0.0 };
    let width = match &galley {
        Some(g) => {
            theme::BUTTON_PADDING
                + icon_width
                + if icon.is_some() { 6.0 } else { 0.0 }
                + g.size().x
                + theme::BUTTON_PADDING
        }
        None => theme::INPUT_HEIGHT,
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::INPUT_HEIGHT), Sense::click());
    let label = if text.is_empty() { tip } else { text };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        // A disabled button does not light up (egui still reports the pointer over it).
        let enabled = ui.is_enabled();
        let down = enabled && response.is_pointer_button_down_on();
        let over = enabled && response.hovered();
        let (fill, edge) = match kind {
            Kind::Primary => (if over || down { p.accent_dark } else { p.accent }, Color32::TRANSPARENT),
            Kind::Normal | Kind::Danger => (
                if down {
                    p.pressed
                } else if over {
                    p.hover
                } else {
                    p.raised
                },
                p.line_field,
            ),
            Kind::Ghost => (
                if down {
                    p.pressed
                } else if over {
                    p.hover
                } else {
                    Color32::TRANSPARENT
                },
                Color32::TRANSPARENT,
            ),
        };
        let radius = CornerRadius::same(RADIUS);
        ui.painter().rect(rect, radius, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        let mut x =
            rect.left() + if galley.is_some() { theme::BUTTON_PADDING } else { (rect.width() - ICON_SIZE) / 2.0 };
        if let Some(icon) = icon {
            let r = Rect::from_min_size(egui::pos2(x, rect.center().y - ICON_SIZE / 2.0), Vec2::splat(ICON_SIZE));
            icons::paint(ui.painter(), r, icon, text_color);
            x += ICON_SIZE + 6.0;
        }
        if let Some(g) = galley {
            let pos = egui::pos2(x, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(pos, g, text_color);
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(RADIUS + 2),
                Stroke::new(2.0_f32, p.accent),
                StrokeKind::Outside,
            );
        }
    }
    if text.is_empty() && !tip.is_empty() { response.on_hover_text(tip) } else { response }
}

/// The primary button: white with dark text.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    action(ui, Kind::Primary, None, text, "")
}

/// A normal button.
pub fn button(ui: &mut Ui, text: &str) -> Response {
    action(ui, Kind::Normal, None, text, "")
}

/// A normal button with an icon before the text.
pub fn icon_text_button(ui: &mut Ui, icon: Icon, text: &str) -> Response {
    action(ui, Kind::Normal, Some(icon), text, "")
}

/// A button whose action drops something (red text).
pub fn danger(ui: &mut Ui, text: &str) -> Response {
    action(ui, Kind::Danger, None, text, "")
}

/// A square button with an icon and an edge; `tip` is shown under the pointer.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    action(ui, Kind::Normal, Some(icon), "", tip)
}

/// A square button with an icon and no fill until the pointer is over it.
pub fn ghost_icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    action(ui, Kind::Ghost, Some(icon), "", tip)
}

/// A switch for true/false: an outline with a grey knob when off, white with a dark knob when on.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let p = palette();
    let (rect, mut response) = ui.allocate_exact_size(theme::SWITCH_SIZE, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *on, ""));
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let corner = CornerRadius::same(radius as u8);
    if *on {
        ui.painter().rect_filled(rect, corner, p.accent);
    } else {
        let fill = if response.hovered() { p.surface } else { Color32::TRANSPARENT };
        ui.painter().rect(rect, corner, fill, Stroke::new(1.0_f32, p.line_strong), StrokeKind::Inside);
    }
    let knob_radius = egui::lerp(4.5..=5.5, t);
    let knob_x = egui::lerp((rect.left() + 4.0 + 4.5)..=(rect.right() - 3.0 - 5.5), t);
    let knob = if *on { p.on_accent } else { p.weak };
    ui.painter().circle_filled(egui::pos2(knob_x, rect.center().y), knob_radius, knob);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(radius as u8 + 2),
            Stroke::new(2.0_f32, p.accent),
            StrokeKind::Outside,
        );
    }
    response
}

/// A switch with a label to its left and a help line.
pub fn switch_row(ui: &mut Ui, label: &str, help: Option<&str>, on: &mut bool) -> bool {
    let mut changed = false;
    row(ui, label, help, None, |ui| {
        changed = switch(ui, on).changed();
    });
    changed
}

/// A mark (box or circle) with a text after it; the whole is one click target.
fn marked(ui: &mut Ui, text: &str, kind: WidgetType, selected: bool, paint: impl FnOnce(&Ui, Rect, bool)) -> Response {
    let galley = WidgetText::from(RichText::new(text).color(palette().text)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let size = Vec2::new(theme::MARK_SIZE + 7.0 + galley.size().x, theme::INPUT_HEIGHT.min(22.0).max(galley.size().y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(kind, ui.is_enabled(), selected, text));
    if ui.is_rect_visible(rect) {
        let side = theme::MARK_SIZE;
        let mark = Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - side / 2.0), Vec2::splat(side));
        paint(ui, mark, response.hovered());
        let pos = egui::pos2(mark.right() + 7.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, palette().text);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(4),
                Stroke::new(2.0_f32, palette().accent),
                StrokeKind::Outside,
            );
        }
    }
    response
}

/// A check box with its text.
pub fn checkbox(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let p = palette();
    let value = *on;
    let mut response = marked(ui, text, WidgetType::Checkbox, value, |ui, mark, hovered| {
        let corner = CornerRadius::same(4);
        if value {
            ui.painter().rect_filled(mark, corner, p.accent);
            let tick = Rect::from_center_size(mark.center(), Vec2::splat(12.0));
            icons::paint_with_width(ui.painter(), tick, Icon::Check, p.on_accent, 2.5);
        } else {
            let fill = if hovered { p.surface } else { Color32::TRANSPARENT };
            ui.painter().rect(mark, corner, fill, Stroke::new(1.0_f32, p.line_strong), StrokeKind::Inside);
        }
    });
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response
}

/// A radio button with its text; returns its response (clicked = chosen).
pub fn radio(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let p = palette();
    marked(ui, text, WidgetType::RadioButton, selected, |ui, mark, hovered| {
        let centre = mark.center();
        let edge = if selected { p.accent } else { p.line_strong };
        let fill = if hovered && !selected { p.surface } else { Color32::TRANSPARENT };
        ui.painter().circle(centre, 7.5, fill, Stroke::new(1.0_f32, edge));
        if selected {
            ui.painter().circle_filled(centre, 4.0, p.accent);
        }
    })
}

/// A radio button that sets `current` to `value`.
pub fn radio_value<T: PartialEq>(ui: &mut Ui, current: &mut T, value: T, text: &str) -> Response {
    let mut response = radio(ui, *current == value, text);
    if response.clicked() && *current != value {
        *current = value;
        response.mark_changed();
    }
    ui.add_space(4.0);
    response
}

/// A drop-down list `width` wide showing `selected`, with a chevron.
pub fn combo<R>(
    ui: &mut Ui,
    id: &str,
    selected: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(width)
        .height(240.0)
        .icon(|ui, rect, _visuals, _open| {
            let r = Rect::from_center_size(rect.center(), Vec2::splat(14.0));
            icons::paint(ui.painter(), r, Icon::ChevronDown, palette().weak);
        })
        .show_ui(ui, |ui| {
            // Entries of 28 follow each other without a gap.
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
}

/// An entry of a menu: an icon, the text, red for an action that drops something.
pub fn menu_item(ui: &mut Ui, icon: Option<Icon>, text: &str, danger: bool) -> Response {
    let p = palette();
    let color = if danger { p.error } else { p.text };
    let galley = WidgetText::from(RichText::new(text).color(color)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let width = (10.0 + ICON_SIZE + 10.0 + galley.size().x + 16.0).max(ui.available_width()).max(180.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::MENU_ITEM_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), text));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_SMALL), p.hover);
    }
    let mut x = rect.left() + 10.0;
    if let Some(icon) = icon {
        let r = Rect::from_min_size(egui::pos2(x, rect.center().y - ICON_SIZE / 2.0), Vec2::splat(ICON_SIZE));
        icons::paint(ui.painter(), r, icon, if danger { p.error } else { p.weak });
        x += ICON_SIZE + 10.0;
    }
    ui.painter().galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    response
}

/// An entry of a drop-down list that sets `current` to `value`; the chosen one is white at 16 %
/// with a tick at its end.
pub fn choice<T: PartialEq>(ui: &mut Ui, current: &mut T, value: T, text: &str) -> Response {
    let p = palette();
    let selected = *current == value;
    let galley = WidgetText::from(RichText::new(text).color(p.text)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let width = (10.0 + galley.size().x + 10.0 + ICON_SIZE + 10.0).max(ui.available_width());
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, theme::MENU_ITEM_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), selected, text));
    let fill = if response.hovered() || response.has_focus() {
        p.hover
    } else if selected {
        p.pressed
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS_SMALL), fill);
    ui.painter().galley(egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, p.text);
    if selected {
        let tick = Rect::from_center_size(egui::pos2(rect.right() - 10.0 - 7.0, rect.center().y), Vec2::splat(14.0));
        icons::paint(ui.painter(), tick, Icon::Check, p.text);
    }
    if response.clicked() && !selected {
        *current = value;
        response.mark_changed();
    }
    response
}

/// The thin line between groups of a menu.
pub fn menu_separator(ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top() + 4.0;
    ui.painter().hline((rect.left() + 6.0)..=(rect.right() - 6.0), y, Stroke::new(1.0_f32, palette().line_fine));
    ui.add_space(9.0);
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

    pub fn icon(self) -> Icon {
        match self {
            Self::Info => Icon::Info,
            Self::Ok => Icon::Ok,
            Self::Warning => Icon::Warning,
            Self::Error => Icon::Error,
        }
    }
}

/// A banner: the colour of `tone` at 12 % with an edge at 30 %, its icon before the content.
pub fn notice<R>(ui: &mut Ui, tone: Tone, add: impl FnOnce(&mut Ui) -> R) -> R {
    let color = tone.color();
    egui::Frame::new()
        .fill(theme::tone_fill(color))
        .stroke(Stroke::new(1.0_f32, theme::tone_edge(color)))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (mark, _) = ui.allocate_exact_size(Vec2::new(ICON_SIZE, 18.0), Sense::hover());
                let r = Rect::from_center_size(mark.center(), Vec2::splat(ICON_SIZE));
                icons::paint(ui.painter(), r, tone.icon(), color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    add(ui)
                })
                .inner
            })
            .inner
        })
        .inner
}

/// Text in the secondary colour and small size.
pub fn weak(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(theme::SMALL_SIZE).color(palette().weak));
}

/// A status line: a dot in `color` and the text in the same colour.
pub fn status_dot(ui: &mut Ui, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 4.0, color);
        ui.label(RichText::new(text).size(theme::SMALL_SIZE).color(color));
    });
}

/// A turning ring: something runs in the background.
pub fn spinner(ui: &mut Ui) {
    let p = palette();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON_SIZE), Sense::hover());
    let centre = rect.center();
    let radius = 6.0;
    let width = 1.6_f32;
    ui.painter().circle_stroke(centre, radius, Stroke::new(width, Color32::from_white_alpha(46)));
    let start = ui.input(|i| i.time) as f32 * std::f32::consts::TAU * 0.9;
    let points: Vec<egui::Pos2> = (0..=12)
        .map(|i| {
            let a = start + i as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            centre + Vec2::angled(a) * radius
        })
        .collect();
    ui.painter().add(egui::Shape::line(points, Stroke::new(width, p.accent)));
    ui.ctx().request_repaint();
}

/// The progress of a download: the line and the percentage above a thin bar.
pub fn progress(ui: &mut Ui, text: &str, fraction: f32, width: f32) {
    let p = palette();
    let fraction = fraction.clamp(0.0, 1.0);
    ui.allocate_ui(Vec2::new(width, 30.0), |ui| {
        ui.set_width(width);
        ui.horizontal(|ui| {
            ui.label(RichText::new(text).size(theme::SMALL_SIZE).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} %", (fraction * 100.0).round())).size(theme::SMALL_SIZE).color(p.weak),
                );
            });
        });
        let (bar, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
        let corner = CornerRadius::same(3);
        ui.painter().rect_filled(bar, corner, p.hover);
        if fraction > 0.0 {
            let done = Rect::from_min_size(bar.min, Vec2::new((bar.width() * fraction).max(6.0), bar.height()));
            ui.painter().rect_filled(done, corner, p.accent);
        }
    });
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

    /// Rows of settings are at least 40 apart (`groessen.md`), the first one included, and the
    /// entries of a menu 28.
    #[test]
    fn rows_and_menu_entries_have_the_shared_heights() {
        let ctx = egui::Context::default();
        crate::ui::theme::install(&ctx);
        let mut tops = Vec::new();
        let mut entries = Vec::new();
        for _ in 0..2 {
            tops.clear();
            entries.clear();
            frame(&ctx, 0.0, vec![], &mut |ui| {
                super::card(ui, |ui| {
                    for label in ["Eins", "Zwei", "Drei"] {
                        tops.push(ui.cursor().top());
                        super::row(ui, label, None, None, |ui| {
                            let _ = super::button(ui, "Knopf");
                        });
                    }
                    tops.push(ui.cursor().top());
                });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for text in ["A", "B"] {
                        entries.push(super::menu_item(ui, None, text, false).rect);
                    }
                });
            });
        }
        for pair in tops.windows(2) {
            assert!(pair[1] - pair[0] >= 40.0 - 0.5, "{tops:?}");
            assert!(pair[1] - pair[0] <= 40.0 + 0.5, "{tops:?}");
        }
        assert_eq!(entries[1].top() - entries[0].top(), 28.0);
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
                    let b = super::button(ui, "Verbinden");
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
