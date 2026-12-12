//! Latinum's look, the design system *Latinum Glas* (shared by all Latinum apps; the tokens for
//! Windows are the same as Cavea's): the window is a veil over the blurred desktop (`#161616` at
//! 72 %), everything on it is a step of white; white is the only accent. Segoe UI Variable 13,
//! controls 26 px high, corners 6 and 8 (`groessen.md`), line icons ([`super::icons`]).
//!
//! Latinum Glas has one, dark theme: the windows stay dark when Windows is set to light.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, Style,
    TextStyle, Theme, Vec2,
};

/// White at `percent` % (premultiplied, as egui expects).
const fn white(percent: u32) -> Color32 {
    let a = (percent * 255 + 50) / 100;
    Color32::from_rgba_premultiplied(a as u8, a as u8, a as u8, a as u8)
}

/// `rgb` at `alpha` (0–255), premultiplied.
const fn tinted(r: u8, g: u8, b: u8, alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(mul(r, alpha), mul(g, alpha), mul(b, alpha), alpha)
}

/// `c * alpha / 255`, rounded.
const fn mul(c: u8, alpha: u8) -> u8 {
    ((c as u32 * alpha as u32 + 127) / 255) as u8
}

/// The colours of Latinum Glas (names of the shared Windows tokens in brackets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The window without glass (Hintergrund.Fenster, `#161616`).
    pub window: Color32,
    /// The window over the blurred desktop (Hintergrund.Schleier, `#161616` at 72 %).
    pub veil: Color32,
    /// Cards and lists (Hintergrund.Flaeche, white 4 %).
    pub surface: Color32,
    /// Buttons and fields (Hintergrund.Erhoeht, white 8 %).
    pub raised: Color32,
    /// Under the pointer (Hintergrund.Schwebe, white 12 %).
    pub hover: Color32,
    /// Pressed and selected (Hintergrund.Gedrueckt and .Auswahl, white 16 %).
    pub pressed: Color32,
    /// Menus, drop-down lists, tooltips, dialogs and the toolbar (Hintergrund.Menue, `#0C0C0C` at 95 %).
    pub menu: Color32,
    /// Lines and the window edge (Rand, white 10 %).
    pub line: Color32,
    /// Separators in cards (Rand.Fein, white 8 %).
    pub line_fine: Color32,
    /// The edge of buttons and fields (Rand.Feld, white 14 %).
    pub line_field: Color32,
    /// The outline of a switch that is off, check boxes and radio buttons (Rand.Stark, white 35 %).
    pub line_strong: Color32,
    /// Text (Text, `#F2F2F2`).
    pub text: Color32,
    /// Secondary text (Text.Gedimmt, `#A6A6A6`).
    pub weak: Color32,
    /// Placeholders and times (Text.Schwach, `#8B8B8B`).
    pub faint: Color32,
    /// Disabled (Text.Deaktiviert, `#6F6F6F`).
    pub disabled: Color32,
    /// The only accent: the primary button, a switch that is on, focus (Akzent, `#F2F2F2`).
    pub accent: Color32,
    /// Links (Akzent.Hell, white).
    pub accent_bright: Color32,
    /// The primary button under the pointer (Akzent.Dunkel, `#D9D9D9`).
    pub accent_dark: Color32,
    /// Text on the accent (Text.AufAkzent, `#161616`).
    pub on_accent: Color32,
    pub ok: Color32,
    pub info: Color32,
    pub warning: Color32,
    pub error: Color32,
    /// The close button of the title bar under the pointer (Fenster.Schliessen, Windows red).
    pub close: Color32,
    /// Shadow of dialogs and menus.
    pub shadow: Color32,
}

/// Latinum Glas.
pub const GLASS: Palette = Palette {
    window: Color32::from_rgb(0x16, 0x16, 0x16),
    veil: tinted(0x16, 0x16, 0x16, 0xb8),
    surface: white(4),
    raised: white(8),
    hover: white(12),
    pressed: white(16),
    menu: tinted(0x0c, 0x0c, 0x0c, 0xf2),
    line: white(10),
    line_fine: white(8),
    line_field: white(14),
    line_strong: white(35),
    text: Color32::from_rgb(0xf2, 0xf2, 0xf2),
    weak: Color32::from_rgb(0xa6, 0xa6, 0xa6),
    faint: Color32::from_rgb(0x8b, 0x8b, 0x8b),
    disabled: Color32::from_rgb(0x6f, 0x6f, 0x6f),
    accent: Color32::from_rgb(0xf2, 0xf2, 0xf2),
    accent_bright: Color32::WHITE,
    accent_dark: Color32::from_rgb(0xd9, 0xd9, 0xd9),
    on_accent: Color32::from_rgb(0x16, 0x16, 0x16),
    ok: Color32::from_rgb(0x7f, 0xbf, 0x8f),
    info: Color32::from_rgb(0x8f, 0xa8, 0xc8),
    warning: Color32::from_rgb(0xd6, 0xb2, 0x5e),
    error: Color32::from_rgb(0xe0, 0x7a, 0x7a),
    close: Color32::from_rgb(0xc4, 0x2b, 0x1c),
    shadow: Color32::from_black_alpha(115),
};

/// The fill of a status (Erfolg.Flaeche and the others: the colour at 12 %).
pub fn tone_fill(color: Color32) -> Color32 {
    tinted(color.r(), color.g(), color.b(), 0x1f)
}

/// The edge of a status (Erfolg.Rand and the others: the colour at 30 %).
pub fn tone_edge(color: Color32) -> Color32 {
    tinted(color.r(), color.g(), color.b(), 0x4d)
}

// Sizes: the shared sizes of Latinum Glas for Windows (`groessen.md` of the design system, the
// same in every Latinum app).

/// The height of buttons, fields, drop-down lists and icon buttons (26 × 26).
pub const INPUT_HEIGHT: f32 = 26.0;
/// The padding of a button's text (a field's is 8).
pub const BUTTON_PADDING: f32 = 12.0;
pub const FIELD_PADDING: i8 = 8;
/// The minimum height of a row of settings (label and control).
pub const ROW_HEIGHT: f32 = 40.0;
/// The height of a menu entry.
pub const MENU_ITEM_HEIGHT: f32 = 28.0;
/// The height of the title bar and its buttons' width; the app symbol in it.
pub const TITLE_HEIGHT: f32 = 36.0;
pub const TITLE_BUTTON_WIDTH: f32 = 44.0;
pub const TITLE_SYMBOL: f32 = 16.0;
/// Text sizes: Segoe UI Variable Text 13, small 12; page titles 18/600, card titles and dialog
/// titles 14/600, section heads 12/600 in the secondary colour.
pub const BODY_SIZE: f32 = 13.0;
pub const SMALL_SIZE: f32 = 12.0;
pub const MONOSPACE_SIZE: f32 = 12.0;
pub const HEADING_SIZE: f32 = 18.0;
pub const SECTION_SIZE: f32 = 14.0;
/// Icons in buttons and lists.
pub const ICON_SIZE: f32 = 16.0;
/// Corners: controls 6, cards, menus and windows 8, menu entries and small marks 4.
pub const RADIUS: u8 = 6;
pub const RADIUS_LARGE: u8 = 8;
pub const RADIUS_SMALL: u8 = 4;
/// Spaces (a grid of 4): between controls 8, between cards 12, the page's edge 16.
pub const ITEM_SPACING: Vec2 = Vec2::new(8.0, 4.0);
pub const GROUP_GAP: f32 = 12.0;
pub const EDGE: f32 = 16.0;
pub const LABEL_WIDTH: f32 = 180.0;
/// The widest content column.
pub const CONTENT_MAX_WIDTH: f32 = 880.0;
/// The size of a switch.
pub const SWITCH_SIZE: Vec2 = Vec2::new(32.0, 18.0);
/// The box of a check box and the circle of a radio button.
pub const MARK_SIZE: f32 = 16.0;

/// The colours of Latinum Glas.
pub fn palette() -> &'static Palette {
    &GLASS
}

/// The look of an input widget in one state.
fn widget(fill: Color32, border: Color32, text: Color32, width: f32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(width, border),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0_f32, text),
        expansion: 0.0,
    }
}

/// `style` in Latinum Glas: colours, font sizes and the compact spacing.
pub fn styled(mut style: Style) -> Style {
    let p = palette();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.override_text_color = None;
    v.weak_text_color = Some(p.weak);
    v.error_fg_color = p.error;
    v.warn_fg_color = p.warning;
    v.hyperlink_color = p.accent_bright;
    v.disabled_alpha = 0.45;
    v.panel_fill = p.veil;
    v.window_fill = p.menu;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.extreme_bg_color = p.raised;
    v.text_edit_bg_color = Some(p.raised);
    v.faint_bg_color = p.surface;
    v.code_bg_color = p.raised;
    v.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.menu_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.window_shadow = Shadow { offset: [0, 18], blur: 48, spread: 0, color: p.shadow };
    v.popup_shadow = Shadow { offset: [0, 12], blur: 32, spread: 0, color: p.shadow };
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    v.selection.bg_fill = p.pressed;
    // Also the focus frame of text fields: 2 px white, as every focus ring.
    v.selection.stroke = Stroke::new(2.0_f32, p.accent);
    v.text_cursor.stroke = Stroke::new(1.0_f32, p.accent);
    v.striped = false;
    v.button_frame = true;
    let w = &mut v.widgets;
    w.noninteractive = egui::style::WidgetVisuals {
        bg_fill: p.surface,
        weak_bg_fill: p.surface,
        bg_stroke: Stroke::new(1.0_f32, p.line_fine),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        expansion: 0.0,
    };
    // Fields and buttons: white 8 % with an edge of 14 %; under the pointer 12 %, pressed 16 %;
    // an open field (typing, an open list) has the 2 px focus edge in the accent.
    w.inactive = widget(p.raised, p.line_field, p.text, 1.0);
    w.hovered = widget(p.hover, p.line_field, p.text, 1.0);
    w.active = widget(p.pressed, p.line_field, p.text, 1.0);
    w.open = widget(p.raised, p.accent, p.text, 1.0);
    let s = &mut style.spacing;
    s.item_spacing = ITEM_SPACING;
    s.button_padding = Vec2::new(BUTTON_PADDING, 3.0);
    s.interact_size.y = INPUT_HEIGHT;
    s.indent = 14.0;
    s.icon_width = 16.0;
    s.icon_width_inner = 8.0;
    s.icon_spacing = 8.0;
    s.menu_margin = Margin::same(4);
    s.window_margin = Margin::same(12);
    s.combo_height = 300.0;
    // Thin scroll bars: the thumb white at 20 %, 35 % under the pointer.
    s.scroll = egui::style::ScrollStyle {
        foreground_color: true,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.2,
        interact_handle_opacity: 0.35,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        ..egui::style::ScrollStyle::thin()
    };
    let sizes = [
        (TextStyle::Small, SMALL_SIZE, FontFamily::Proportional),
        (TextStyle::Body, BODY_SIZE, FontFamily::Proportional),
        (TextStyle::Button, BODY_SIZE, FontFamily::Proportional),
        (TextStyle::Monospace, MONOSPACE_SIZE, FontFamily::Monospace),
        (TextStyle::Heading, HEADING_SIZE, FontFamily::Proportional),
    ];
    for (text_style, size, family) in sizes {
        style.text_styles.insert(text_style, FontId::new(size, family));
    }
    style
}

/// Sets Latinum Glas for both of egui's themes and keeps the dark one.
pub fn install(ctx: &egui::Context) {
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |style| *style = styled(style.clone()));
    }
    ctx.set_theme(egui::ThemePreference::Dark);
}

// ---------------------------------------------------------------------------------------------
// Fonts.
// ---------------------------------------------------------------------------------------------

/// The font files of text, title and monospace in the Windows font folder, in the order they are
/// tried. They are read at run time and never shipped (licence).
const TEXT_FONTS: [&str; 2] = ["SegUIVar.ttf", "segoeui.ttf"];
const SEMIBOLD_FONTS: [&str; 1] = ["seguisb.ttf"];
const MONOSPACE_FONTS: [&str; 2] = ["CascadiaMono.ttf", "consola.ttf"];

/// The family of titles.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// The font folder of Windows (`%WINDIR%\Fonts`).
pub fn windows_font_dir() -> PathBuf {
    std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("Fonts")
}

/// The first of `files` in `dir` that looks like a TrueType font.
fn read_font(dir: &Path, files: &[&'static str]) -> Option<(&'static str, Vec<u8>)> {
    files.iter().find_map(|name| {
        let bytes = std::fs::read(dir.join(name)).ok()?;
        tables_inside(&bytes).then_some((*name, bytes))
    })
}

/// Whether `bytes` start like a TrueType or OpenType font whose table directory has the tables
/// text needs and points inside the file (Tessera's check).
fn tables_inside(bytes: &[u8]) -> bool {
    let u16_at = |at: usize| bytes.get(at..at + 2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])));
    let u32_at = |at: usize| {
        bytes.get(at..at + 4).and_then(|b| usize::try_from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok())
    };
    if !matches!(bytes.get(..4), Some([0, 1, 0, 0] | b"true" | b"OTTO")) {
        return false;
    }
    let Some(tables) = u16_at(4) else { return false };
    let mut found = 0;
    for i in 0..tables {
        let record = 12 + 16 * i;
        let (Some(tag), Some(offset), Some(len)) =
            (bytes.get(record..record + 4), u32_at(record + 8), u32_at(record + 12))
        else {
            return false;
        };
        if offset.checked_add(len).is_none_or(|end| end > bytes.len()) {
            return false;
        }
        if matches!(tag, b"cmap" | b"head" | b"hhea" | b"maxp") {
            found += 1;
        }
    }
    found == 4
}

/// The fonts Fenestra found.
#[derive(Debug, Default)]
pub struct UiFonts {
    pub text: Option<(&'static str, Vec<u8>)>,
    pub semibold: Option<(&'static str, Vec<u8>)>,
    pub monospace: Option<(&'static str, Vec<u8>)>,
}

impl UiFonts {
    pub fn read(dir: &Path) -> Self {
        Self {
            text: read_font(dir, &TEXT_FONTS),
            semibold: read_font(dir, &SEMIBOLD_FONTS),
            monospace: read_font(dir, &MONOSPACE_FONTS),
        }
    }
}

/// egui's fonts with the fonts found in front; the family [`semibold`] always exists (falling
/// back to the text fonts).
pub fn font_definitions(found: UiFonts) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, family: FontFamily, font: Option<(&str, Vec<u8>)>| {
        if let Some((name, bytes)) = font {
            fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts.families.entry(family).or_default().insert(0, name.to_owned());
        }
    };
    add(&mut fonts, FontFamily::Proportional, found.text);
    add(&mut fonts, FontFamily::Monospace, found.monospace);
    let text = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    fonts.families.insert(semibold(), text);
    add(&mut fonts, semibold(), found.semibold);
    fonts
}

/// Whether egui draws every family of `fonts` without stopping, tried on a context of its own.
fn draws(fonts: &FontDefinitions) -> bool {
    let trial = egui::Context::default();
    trial.set_fonts(fonts.clone());
    let families: Vec<FontFamily> = fonts.families.keys().cloned().collect();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = trial.run(egui::RawInput::default(), |c| {
            egui::CentralPanel::default().show(c, |ui| {
                for family in &families {
                    ui.label(egui::RichText::new("Fenestra 0123 äöü").family(family.clone()));
                }
            });
        });
    }))
    .is_ok()
}

/// Reads the Windows fonts once and gives them to egui (egui's own fonts when they are missing or
/// cannot be drawn).
pub fn install_fonts(ctx: &egui::Context, dir: &Path) {
    let definitions = font_definitions(UiFonts::read(dir));
    if draws(&definitions) {
        ctx.set_fonts(definitions);
    } else {
        ctx.set_fonts(font_definitions(UiFonts::default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative luminance of an opaque colour (WCAG 2).
    fn luminance(c: Color32) -> f64 {
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// `top` (premultiplied) over the opaque `under`.
    fn over(top: Color32, under: Color32) -> Color32 {
        let a = f32::from(top.a()) / 255.0;
        let mix = |t: u8, u: u8| (f32::from(t) + f32::from(u) * (1.0 - a)).round() as u8;
        Color32::from_rgb(mix(top.r(), under.r()), mix(top.g(), under.g()), mix(top.b(), under.b()))
    }

    /// Every text colour has 4.5:1 against every surface it is drawn on, laid over the window
    /// without glass and over the veil on a black desktop. Over a bright desktop the veil alone
    /// keeps 4.5:1 only for the main text (tested below); DWM's acrylic lays its own dark tint and
    /// the blur under the veil, how dark that ends up is checked on Windows, not here.
    #[test]
    fn text_has_enough_contrast() {
        let p = GLASS;
        let window = p.window;
        let menu = over(p.menu, window);
        for bg in [window, over(p.veil, Color32::BLACK), over(p.surface, window), over(p.raised, window), menu] {
            for fg in [p.text, p.weak, p.error, p.warning, p.ok, p.info, p.accent_bright] {
                assert!(contrast(fg, bg) >= 4.5, "{fg:?} on {bg:?}: {:.2}", contrast(fg, bg));
            }
            // Placeholders and times are secondary: 3:1.
            assert!(contrast(p.faint, bg) >= 3.0, "{bg:?}: {:.2}", contrast(p.faint, bg));
        }
        for tone in [p.ok, p.info, p.warning, p.error] {
            let banner = over(tone_fill(tone), window);
            for fg in [p.text, p.weak, tone] {
                assert!(contrast(fg, banner) >= 4.5, "{fg:?} on {banner:?}");
            }
        }
        let bright = over(p.veil, Color32::WHITE);
        assert!(contrast(p.text, bright) >= 4.5, "{:.2}", contrast(p.text, bright));
        assert!(contrast(p.on_accent, p.accent) >= 4.5);
        assert!(contrast(p.on_accent, p.accent_dark) >= 4.5);
    }

    /// The translucent tokens are the shared values (`tokens-windows.md`): an opaque equivalent
    /// over `#161616` within one step per channel.
    #[test]
    fn the_tokens_mix_like_the_shared_values() {
        let p = GLASS;
        let near = |a: Color32, b: Color32| {
            a.r().abs_diff(b.r()) <= 1 && a.g().abs_diff(b.g()) <= 1 && a.b().abs_diff(b.b()) <= 1
        };
        assert!(near(over(p.surface, p.window), Color32::from_rgb(0x1f, 0x1f, 0x1f)));
        assert!(near(over(p.hover, p.window), Color32::from_rgb(0x32, 0x32, 0x32)));
        assert!(near(over(p.line, p.window), Color32::from_rgb(0x2d, 0x2d, 0x2d)));
        assert_eq!(p.veil.a(), 0xb8);
        assert_eq!(p.menu.a(), 0xf2);
        assert!(near(over(tone_fill(p.ok), p.window), Color32::from_rgb(0x23, 0x2a, 0x24)));
        assert!(near(over(tone_fill(p.error), p.window), Color32::from_rgb(0x2e, 0x22, 0x22)));
    }

    #[test]
    fn a_damaged_font_is_skipped() {
        assert!(!tables_inside(b"not a font"));
        assert!(!tables_inside(&[0, 1, 0, 0, 0, 1]));
    }

    #[test]
    fn the_built_in_fonts_draw_and_the_families_exist() {
        let defs = font_definitions(UiFonts::default());
        assert!(defs.families.contains_key(&semibold()));
        assert!(draws(&defs));
    }
}
