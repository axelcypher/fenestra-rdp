//! Latinum's look, taken over from Tessera's settings (`crates/settings/src/ui/theme.rs` in
//! `axelcypher/windowmanager`): the monochrome scheme in a dark and a light theme, Segoe UI,
//! the sizes of controls and spaces. When Tessera's look changes, this file follows.
//!
//! The colours are read through [`palette`], which follows the theme of the frame being drawn
//! ([`follow`], called at the start of every frame of every window).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, Style,
    TextStyle, Theme, Vec2,
};

/// The colours of one theme (Tessera's `Palette`, the members Fenestra uses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The page and the title bar.
    pub bg: Color32,
    /// Cards and tiles.
    pub surface: Color32,
    /// A card or button under the pointer.
    pub surface_hover: Color32,
    /// Edges of cards, separators.
    pub border: Color32,
    /// Stronger lines.
    pub border_strong: Color32,
    /// The accent: switch on, focus outline, the primary button.
    pub accent: Color32,
    /// The primary button under the pointer.
    pub primary_hover: Color32,
    /// Text on the accent.
    pub on_accent: Color32,
    /// Normal text.
    pub text: Color32,
    /// Help lines and summaries.
    pub weak: Color32,
    /// Placeholders and values that are not set (italics).
    pub unset: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub ok: Color32,
    pub info: Color32,
    /// Links.
    pub link: Color32,
    /// Shadow of dialogs.
    pub shadow: Color32,
    /// Fields: fill, fill under the pointer, edge, edge under the pointer.
    pub field: Color32,
    pub field_hover: Color32,
    pub field_border: Color32,
    pub field_border_hover: Color32,
}

/// The dark theme (Tessera's `DARK` and `DARK_FORM`).
pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x16, 0x16, 0x16),
    surface: Color32::from_rgb(0x1d, 0x1d, 0x1d),
    surface_hover: Color32::from_rgb(0x24, 0x24, 0x24),
    border: Color32::from_rgb(0x2a, 0x2a, 0x2a),
    border_strong: Color32::from_rgb(0x33, 0x33, 0x33),
    accent: Color32::from_rgb(0xe6, 0xe6, 0xe6),
    primary_hover: Color32::from_rgb(0xf5, 0xf5, 0xf5),
    on_accent: Color32::from_rgb(0x16, 0x16, 0x16),
    text: Color32::from_rgb(0xed, 0xed, 0xed),
    weak: Color32::from_rgb(0x9a, 0x9a, 0x9a),
    unset: Color32::from_rgb(0x8b, 0x8b, 0x8b),
    error: Color32::from_rgb(0xe0, 0x7a, 0x7a),
    warning: Color32::from_rgb(0xd6, 0xb2, 0x5e),
    ok: Color32::from_rgb(0x7f, 0xbf, 0x8f),
    info: Color32::from_rgb(0x8f, 0xa8, 0xc8),
    link: Color32::from_rgb(0xd4, 0xd4, 0xd4),
    shadow: Color32::from_black_alpha(140),
    field: Color32::from_rgb(0x1a, 0x1a, 0x1a),
    field_hover: Color32::from_rgb(0x24, 0x24, 0x24),
    field_border: Color32::from_rgb(0x38, 0x38, 0x38),
    field_border_hover: Color32::from_rgb(0x55, 0x55, 0x55),
};

/// The light theme (Tessera's `LIGHT` and `LIGHT_FORM`).
pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xf5, 0xf5, 0xf5),
    surface: Color32::WHITE,
    surface_hover: Color32::from_rgb(0xee, 0xee, 0xee),
    border: Color32::from_rgb(0xe3, 0xe3, 0xe3),
    border_strong: Color32::from_rgb(0xcc, 0xcc, 0xcc),
    accent: Color32::from_rgb(0x1f, 0x1f, 0x1f),
    primary_hover: Color32::from_rgb(0x3a, 0x3a, 0x3a),
    on_accent: Color32::WHITE,
    text: Color32::from_rgb(0x16, 0x16, 0x16),
    weak: Color32::from_rgb(0x5c, 0x5c, 0x5c),
    unset: Color32::from_rgb(0x6a, 0x6a, 0x6a),
    error: Color32::from_rgb(0xb3, 0x3a, 0x3a),
    warning: Color32::from_rgb(0x85, 0x60, 0x0e),
    ok: Color32::from_rgb(0x2e, 0x74, 0x42),
    info: Color32::from_rgb(0x3b, 0x5d, 0x8a),
    link: Color32::from_rgb(0x2b, 0x2b, 0x2b),
    shadow: Color32::from_black_alpha(40),
    field: Color32::WHITE,
    field_hover: Color32::from_rgb(0xf0, 0xf0, 0xf0),
    field_border: Color32::from_rgb(0xcf, 0xcf, 0xcf),
    field_border_hover: Color32::from_rgb(0xa6, 0xa6, 0xa6),
};

/// The height of every input widget (Tessera's `INPUT_HEIGHT`).
pub const INPUT_HEIGHT: f32 = 26.0;
/// Text sizes (Tessera's `BODY_SIZE`, `SMALL_SIZE`, `MONOSPACE_SIZE`, `HEADING_SIZE`, `SECTION_SIZE`).
pub const BODY_SIZE: f32 = 14.0;
pub const SMALL_SIZE: f32 = 12.0;
pub const MONOSPACE_SIZE: f32 = 13.0;
pub const HEADING_SIZE: f32 = 20.0;
pub const SECTION_SIZE: f32 = 15.0;
/// Corner radii (Tessera's `RADIUS`, `RADIUS_LARGE`).
pub const RADIUS: u8 = 8;
pub const RADIUS_LARGE: u8 = 12;
/// Spaces (Tessera's `ITEM_SPACING`, `GROUP_GAP`, `EDGE`, `LABEL_WIDTH`).
pub const ITEM_SPACING: Vec2 = Vec2::new(6.0, 4.0);
pub const GROUP_GAP: f32 = 12.0;
pub const EDGE: f32 = 20.0;
pub const LABEL_WIDTH: f32 = 200.0;
/// The widest content column (Tessera's `CONTENT_MAX_WIDTH`).
pub const CONTENT_MAX_WIDTH: f32 = 880.0;
/// The size of a switch (Tessera's `SWITCH_SIZE`).
pub const SWITCH_SIZE: Vec2 = Vec2::new(36.0, 20.0);

thread_local! {
    /// The theme of the frame being drawn (egui's default theme is dark).
    static DARK_MODE: Cell<bool> = const { Cell::new(true) };
}

/// The colours of the theme of the frame being drawn.
pub fn palette() -> &'static Palette {
    if DARK_MODE.with(Cell::get) { &DARK } else { &LIGHT }
}

/// The palette of `theme`.
pub const fn of(theme: Theme) -> &'static Palette {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

/// Records the theme of the frame that is drawn now (for [`palette`]); returns whether it is dark.
pub fn follow(ctx: &egui::Context) -> bool {
    let dark = ctx.style().visuals.dark_mode;
    DARK_MODE.with(|d| d.set(dark));
    dark
}

/// The look of an input widget in one state.
fn widget(fill: Color32, border: Color32, text: Color32, width: f32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: Stroke::new(1.0_f32, border),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(width, text),
        expansion: 0.0,
    }
}

/// `style` with the colours of `theme`, the font sizes and the compact spacing (Tessera's
/// `styled`).
pub fn styled(mut style: Style, theme: Theme) -> Style {
    let p = of(theme);
    let v = &mut style.visuals;
    v.override_text_color = None;
    v.weak_text_color = Some(p.weak);
    v.error_fg_color = p.error;
    v.warn_fg_color = p.warning;
    v.hyperlink_color = p.link;
    v.disabled_alpha = 0.5;
    v.panel_fill = p.bg;
    v.window_fill = p.field;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = None;
    v.faint_bg_color = p.surface;
    v.code_bg_color = p.surface_hover;
    v.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: p.shadow };
    v.popup_shadow = Shadow { offset: [0, 6], blur: 16, spread: 0, color: p.shadow };
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    v.selection.bg_fill = p.border_strong;
    v.selection.stroke = Stroke::new(2.0_f32, p.accent);
    v.text_cursor.stroke = Stroke::new(2.0_f32, p.accent);
    let w = &mut v.widgets;
    w.noninteractive = egui::style::WidgetVisuals {
        bg_fill: p.bg,
        weak_bg_fill: p.surface,
        bg_stroke: Stroke::new(1.0_f32, p.border),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0_f32, p.text),
        expansion: 0.0,
    };
    w.inactive = widget(p.field, p.field_border, p.text, 1.0);
    w.hovered = widget(p.field_hover, p.field_border_hover, p.text, 1.5);
    w.active = widget(p.field_hover, p.accent, p.text, 2.0);
    w.open = widget(p.field, p.accent, p.text, 1.0);
    w.active.bg_stroke.width = 2.0;
    w.open.bg_stroke.width = 2.0;
    // The rail of sliders and egui's check boxes use `bg_fill`: the edge colour keeps them visible.
    w.inactive.bg_fill = p.field_border;
    w.hovered.bg_fill = p.field_border_hover;
    let s = &mut style.spacing;
    s.item_spacing = ITEM_SPACING;
    s.button_padding = Vec2::new(10.0, 3.0);
    s.interact_size.y = INPUT_HEIGHT;
    s.indent = 14.0;
    s.icon_width = BODY_SIZE;
    s.icon_width_inner = BODY_SIZE / 2.0;
    s.icon_spacing = 6.0;
    s.menu_margin = Margin::same(4);
    s.window_margin = Margin::same(10);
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

/// Sets the styles of both themes (the windows follow the Windows setting).
pub fn install(ctx: &egui::Context) {
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |style| *style = styled(style.clone(), theme));
    }
    follow(ctx);
}

// ---------------------------------------------------------------------------------------------
// Fonts.
// ---------------------------------------------------------------------------------------------

/// The font files of text, title, monospace and icons in the Windows font folder, in the order
/// they are tried. They are read at run time and never shipped (licence).
const TEXT_FONTS: [&str; 2] = ["SegUIVar.ttf", "segoeui.ttf"];
const SEMIBOLD_FONTS: [&str; 1] = ["seguisb.ttf"];
const MONOSPACE_FONTS: [&str; 1] = ["CascadiaMono.ttf"];
/// Segoe Fluent Icons (Windows 11), else Segoe MDL2 Assets (Windows 10).
const ICON_FONTS: [&str; 2] = ["SegoeIcons.ttf", "segmdl2.ttf"];

/// The family of titles.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// The family of the Windows icon font.
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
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
    pub icons: Option<(&'static str, Vec<u8>)>,
}

impl UiFonts {
    pub fn read(dir: &Path) -> Self {
        Self {
            text: read_font(dir, &TEXT_FONTS),
            semibold: read_font(dir, &SEMIBOLD_FONTS),
            monospace: read_font(dir, &MONOSPACE_FONTS),
            icons: read_font(dir, &ICON_FONTS),
        }
    }
}

/// egui's fonts with the fonts found in front; the families [`semibold`] and [`icons`] always
/// exist (falling back to the text fonts).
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
    fonts.families.insert(semibold(), text.clone());
    fonts.families.insert(icons(), text);
    add(&mut fonts, semibold(), found.semibold);
    add(&mut fonts, icons(), found.icons);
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
                    ui.label(egui::RichText::new("Fenestra 0123 \u{e703}").family(family.clone()));
                }
            });
        });
    }))
    .is_ok()
}

/// Reads the Windows fonts once and gives them to egui. Returns whether the icon font is there
/// (else the toolbar shows short words instead of icons).
pub fn install_fonts(ctx: &egui::Context, dir: &Path) -> bool {
    let found = UiFonts::read(dir);
    let has_icons = found.icons.is_some();
    let definitions = font_definitions(found);
    if draws(&definitions) {
        ctx.set_fonts(definitions);
        has_icons
    } else {
        ctx.set_fonts(font_definitions(UiFonts::default()));
        false
    }
}

/// Icons of Segoe Fluent Icons / Segoe MDL2 Assets (same code points in both).
pub mod icon {
    pub const CONNECT: char = '\u{e703}';
    pub const EDIT: char = '\u{e70f}';
    pub const DELETE: char = '\u{e74d}';
    pub const ADD: char = '\u{e710}';
    pub const SETTINGS: char = '\u{e713}';
    pub const MORE: char = '\u{e712}';
    pub const FULLSCREEN: char = '\u{e740}';
    pub const MINIMIZE: char = '\u{e921}';
    pub const KEYBOARD: char = '\u{e765}';
    pub const REFRESH: char = '\u{e72c}';
    pub const PIN: char = '\u{e718}';
    pub const UNPIN: char = '\u{e77a}';
    pub const DISCONNECT: char = '\u{e711}';
    pub const IMPORT: char = '\u{e8b5}';
    pub const BACK: char = '\u{e72b}';
    pub const COPY: char = '\u{e8c8}';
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

    /// Every text colour has 4.5:1 against every background it is drawn on, as in Tessera.
    #[test]
    fn text_has_enough_contrast_in_both_themes() {
        for p in [DARK, LIGHT] {
            for bg in [p.bg, p.surface, p.surface_hover, p.field] {
                for fg in [p.text, p.weak, p.unset, p.error, p.warning, p.ok, p.info, p.link] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:?} on {bg:?}: {:.2}", contrast(fg, bg));
                }
            }
            assert!(contrast(p.on_accent, p.accent) >= 4.5);
        }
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
        assert!(defs.families.contains_key(&icons()));
        assert!(draws(&defs));
    }
}
