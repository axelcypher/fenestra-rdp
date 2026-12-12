//! Latinum's line icons and Fenestra's app symbol, drawn as vectors (no icon font).
//!
//! The shapes are those of the design system *Latinum Glas* (Lucide-like lines on a 24 × 24 grid,
//! stroke 1.75, round ends; the `I` table of the design system's mock-up kit). They are kept as
//! SVG path data, turned into lines once ([`outlines`]) and drawn at any size by [`paint`].
//! Fenestra's symbol (F1, a window in a window) is drawn by [`paint_app_symbol`] and rendered into the
//! window icon by [`app_icon_rgba`].

use std::sync::OnceLock;

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2};

/// The icons Fenestra uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Download,
    Refresh,
    Gear,
    Close,
    Edit,
    More,
    Copy,
    Trash,
    Key,
    ChevronUp,
    ChevronDown,
    Back,
    Info,
    Warning,
    Error,
    Ok,
    Check,
    Minimize,
    Maximize,
    Restore,
    Fullscreen,
    Keyboard,
    Pin,
    Monitor,
    External,
}

impl Icon {
    pub const ALL: [Self; 26] = [
        Self::Plus,
        Self::Download,
        Self::Refresh,
        Self::Gear,
        Self::Close,
        Self::Edit,
        Self::More,
        Self::Copy,
        Self::Trash,
        Self::Key,
        Self::ChevronUp,
        Self::ChevronDown,
        Self::Back,
        Self::Info,
        Self::Warning,
        Self::Error,
        Self::Ok,
        Self::Check,
        Self::Minimize,
        Self::Maximize,
        Self::Restore,
        Self::Fullscreen,
        Self::Keyboard,
        Self::Pin,
        Self::Monitor,
        Self::External,
    ];

    /// The shape as SVG path data on the 24 × 24 grid (circles and rectangles of the design
    /// system written as arcs).
    const fn path(self) -> &'static str {
        match self {
            Self::Plus => "M12 5v14M5 12h14",
            Self::Download => "M12 4v11M7 10l5 5 5-5M5 20h14",
            Self::Refresh => "M20 11a8 8 0 0 0-14.9-3M4 4v4h4M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4",
            Self::Gear => {
                "M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12ZM12 2.5v3M12 18.5v3M4.6 4.6l2.1 2.1M17.3 17.3l2.1 2.1\
                 M2.5 12h3M18.5 12h3M4.6 19.4l2.1-2.1M17.3 6.7l2.1-2.1"
            }
            Self::Close => "M7 7l10 10M17 7 7 17",
            Self::Edit => "M4 20h4L19 9l-4-4L4 16z",
            Self::More => {
                "M4 12A1 1 0 1 0 6 12A1 1 0 1 0 4 12ZM11 12A1 1 0 1 0 13 12A1 1 0 1 0 11 12Z\
                 M18 12A1 1 0 1 0 20 12A1 1 0 1 0 18 12Z"
            }
            Self::Copy => {
                "M10 8H19A2 2 0 0 1 21 10V19A2 2 0 0 1 19 21H10A2 2 0 0 1 8 19V10A2 2 0 0 1 10 8Z\
                 M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3"
            }
            Self::Trash => "M4 7h16M10 11v6M14 11v6M6 7l1 13a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1l1-13M9 7V4h6v3",
            Self::Key => "M4 15A4 4 0 1 0 12 15A4 4 0 1 0 4 15ZM11 12l9-9M17 6l3 3M15 8l2 2",
            Self::ChevronUp => "M6 15l6-6 6 6",
            Self::ChevronDown => "M6 9l6 6 6-6",
            Self::Back => "M15 5l-7 7 7 7",
            Self::Info => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12ZM12 11v5M12 8h.01",
            Self::Warning => "M12 3 2 20h20zM12 10v4M12 17h.01",
            Self::Error => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12ZM9 9l6 6M15 9l-6 6",
            Self::Ok => "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12ZM8 12l3 3 5-6",
            Self::Check => "M5 12l5 5 9-10",
            Self::Minimize => "M6 12h12",
            Self::Maximize => {
                "M7.5 6H16.5A1.5 1.5 0 0 1 18 7.5V16.5A1.5 1.5 0 0 1 16.5 18H7.5A1.5 1.5 0 0 1 6 16.5V7.5\
                 A1.5 1.5 0 0 1 7.5 6Z"
            }
            Self::Restore => {
                "M9.5 8H17.5A1.5 1.5 0 0 1 19 9.5V17.5A1.5 1.5 0 0 1 17.5 19H9.5A1.5 1.5 0 0 1 8 17.5V9.5\
                 A1.5 1.5 0 0 1 9.5 8ZM5 15.5V6.5A1.5 1.5 0 0 1 6.5 5H15.5"
            }
            Self::Fullscreen => "M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5",
            Self::Keyboard => {
                "M4 6H20A2 2 0 0 1 22 8V16A2 2 0 0 1 20 18H4A2 2 0 0 1 2 16V8A2 2 0 0 1 4 6Z\
                 M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"
            }
            Self::Pin => "M9 4h6l-1 6 4 4H6l4-4zM12 14v6",
            Self::Monitor => {
                "M5 4H19A2 2 0 0 1 21 6V14A2 2 0 0 1 19 16H5A2 2 0 0 1 3 14V6A2 2 0 0 1 5 4ZM8 20h8M12 16v4"
            }
            Self::External => "M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5",
        }
    }
}

/// The stroke on the 24 × 24 grid.
const STROKE: f32 = 1.75;

/// One line of a shape: its points and whether it returns to the first.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub points: Vec<Pos2>,
    pub closed: bool,
}

/// Why path data could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathError(pub String);

/// Reads numbers and flags of SVG path data.
struct Reader<'a> {
    s: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn skip_separators(&mut self) {
        while self.s.get(self.at).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.at += 1;
        }
    }

    /// The next command letter, if the next token is one.
    fn command(&mut self) -> Option<u8> {
        self.skip_separators();
        let c = *self.s.get(self.at)?;
        c.is_ascii_alphabetic().then(|| {
            self.at += 1;
            c
        })
    }

    /// Whether a number follows (another set of arguments for the same command).
    fn number_follows(&mut self) -> bool {
        self.skip_separators();
        self.s.get(self.at).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }

    fn number(&mut self) -> Result<f32, PathError> {
        self.skip_separators();
        let start = self.at;
        if matches!(self.s.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        let mut dot = false;
        while let Some(&c) = self.s.get(self.at) {
            if c.is_ascii_digit() {
                self.at += 1;
            } else if c == b'.' && !dot {
                dot = true;
                self.at += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.s[start..self.at])
            .ok()
            .and_then(|t| t.parse::<f32>().ok())
            .ok_or_else(|| PathError(format!("Zahl erwartet bei Stelle {start}")))
    }

    fn flag(&mut self) -> Result<bool, PathError> {
        self.skip_separators();
        let c = self.s.get(self.at).copied();
        self.at += 1;
        match c {
            Some(b'0') => Ok(false),
            Some(b'1') => Ok(true),
            _ => Err(PathError(format!("Schalter 0 oder 1 erwartet bei Stelle {}", self.at - 1))),
        }
    }
}

/// The points of an elliptic arc from `from` to `to` (SVG's endpoint form, implementation
/// notes F.6.5), without `from`.
fn arc(from: Pos2, rx: f32, ry: f32, rotation: f32, large: bool, sweep: bool, to: Pos2) -> Vec<Pos2> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return vec![to];
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let dx = (from.x - to.x) / 2.0;
    let dy = (from.y - to.y) / 2.0;
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut k = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large == sweep {
        k = -k;
    }
    let cx1 = k * rx * y1 / ry;
    let cy1 = -k * ry * x1 / rx;
    let cx = cos * cx1 - sin * cy1 + (from.x + to.x) / 2.0;
    let cy = sin * cx1 + cos * cy1 + (from.y + to.y) / 2.0;
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let start = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let end = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry);
    let mut delta = end - start;
    let tau = std::f32::consts::TAU;
    if sweep && delta < 0.0 {
        delta += tau;
    } else if !sweep && delta > 0.0 {
        delta -= tau;
    }
    // About 10° per step: smooth at every size Fenestra draws.
    let steps = ((delta.abs() / 10.0_f32.to_radians()).ceil() as usize).max(2);
    (1..=steps)
        .map(|i| {
            if i == steps {
                return to;
            }
            let t = start + delta * i as f32 / steps as f32;
            let (st, ct) = t.sin_cos();
            pos2(cx + rx * ct * cos - ry * st * sin, cy + rx * ct * sin + ry * st * cos)
        })
        .collect()
}

/// The lines of SVG path data (commands M, L, H, V, A and Z, absolute and relative).
pub fn parse(data: &str) -> Result<Vec<Outline>, PathError> {
    let mut r = Reader { s: data.as_bytes(), at: 0 };
    let mut out: Vec<Outline> = Vec::new();
    let mut current: Option<Outline> = None;
    let mut pos = Pos2::ZERO;
    let mut start = Pos2::ZERO;
    let finish = |current: &mut Option<Outline>, out: &mut Vec<Outline>| {
        if let Some(o) = current.take() {
            out.push(o);
        }
    };
    let mut command = match r.command() {
        Some(c) => c,
        None if data.trim().is_empty() => return Ok(out),
        None => return Err(PathError("Befehl erwartet am Anfang".into())),
    };
    loop {
        let relative = command.is_ascii_lowercase();
        let base = if relative { pos.to_vec2() } else { Vec2::ZERO };
        match command.to_ascii_uppercase() {
            b'M' => {
                let p = pos2(r.number()?, r.number()?);
                // A path's first `m` is absolute.
                pos = if relative && (current.is_some() || !out.is_empty()) { p + base } else { p };
                start = pos;
                finish(&mut current, &mut out);
                current = Some(Outline { points: vec![pos], closed: false });
                // Further pairs are lines.
                command = if relative { b'l' } else { b'L' };
                if r.number_follows() {
                    continue;
                }
            }
            b'L' | b'H' | b'V' | b'A' => {
                let points = match command.to_ascii_uppercase() {
                    b'L' => {
                        let p = pos2(r.number()?, r.number()?) + base;
                        vec![p]
                    }
                    b'H' => vec![pos2(r.number()? + base.x, pos.y)],
                    b'V' => vec![pos2(pos.x, r.number()? + base.y)],
                    _ => {
                        let (rx, ry, rotation) = (r.number()?, r.number()?, r.number()?);
                        let (large, sweep) = (r.flag()?, r.flag()?);
                        let to = pos2(r.number()?, r.number()?) + base;
                        arc(pos, rx, ry, rotation, large, sweep, to)
                    }
                };
                let outline = current.get_or_insert_with(|| Outline { points: vec![pos], closed: false });
                outline.points.extend_from_slice(&points);
                if let Some(&last) = points.last() {
                    pos = last;
                }
                if r.number_follows() {
                    continue;
                }
            }
            b'Z' => {
                if let Some(o) = current.as_mut() {
                    o.closed = true;
                    if o.points.len() > 1 && o.points.last() == o.points.first() {
                        o.points.pop();
                    }
                }
                finish(&mut current, &mut out);
                pos = start;
            }
            other => return Err(PathError(format!("Befehl {} wird nicht unterstützt", other as char))),
        }
        match r.command() {
            Some(c) => command = c,
            None if r.at >= r.s.len() || r.s[r.at..].iter().all(|c| c.is_ascii_whitespace()) => break,
            None => return Err(PathError(format!("Unerwartetes Zeichen bei Stelle {}", r.at))),
        }
    }
    finish(&mut current, &mut out);
    Ok(out)
}

/// The lines of every icon, read once. An icon whose data cannot be read stays empty (the tests
/// make sure every one can).
pub fn outlines(icon: Icon) -> &'static [Outline] {
    static ALL: OnceLock<Vec<Vec<Outline>>> = OnceLock::new();
    let all = ALL.get_or_init(|| Icon::ALL.iter().map(|i| parse(i.path()).unwrap_or_default()).collect());
    // An icon missing from `ALL` draws nothing rather than another icon (a test keeps `ALL` whole).
    Icon::ALL.iter().position(|i| *i == icon).and_then(|index| all.get(index)).map_or(&[], Vec::as_slice)
}

/// Draws `outlines` (on a grid of `grid` units, placed into `rect`) with round ends and joins.
fn stroke_outlines(painter: &Painter, rect: Rect, grid: f32, outlines: &[Outline], width: f32, color: Color32) {
    let scale = rect.width().min(rect.height()) / grid;
    let origin = rect.center() - Vec2::splat(grid * scale / 2.0);
    let width = (width * scale).max(1.0);
    let stroke = Stroke::new(width, color);
    let dot = |p: Pos2| Shape::circle_filled(p, width / 2.0, color);
    for o in outlines {
        let points: Vec<Pos2> = o.points.iter().map(|p| origin + p.to_vec2() * scale).collect();
        let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
        match points.as_slice() {
            [] => continue,
            [only, ..] if length < 0.5 => {
                painter.add(dot(*only));
                continue;
            }
            _ if o.closed => {
                painter.add(Shape::closed_line(points.clone(), stroke));
            }
            [first, .., last] => {
                painter.add(Shape::line(points.clone(), stroke));
                painter.add(dot(*first));
                painter.add(dot(*last));
            }
            [_] => continue,
        }
        // Round joins where the line turns sharply.
        let n = points.len();
        for i in 0..n {
            let (prev, next) = match (i, o.closed) {
                (0, false) => continue,
                (i, false) if i + 1 == n => continue,
                (0, true) => (points[n - 1], points[1 % n]),
                (i, _) => (points[i - 1], points[(i + 1) % n]),
            };
            let (a, b) = ((points[i] - prev).normalized(), (next - points[i]).normalized());
            if a.dot(b) < 0.9 {
                painter.add(dot(points[i]));
            }
        }
    }
}

/// Draws `icon` into `rect` (square; the grid is scaled to its shorter side).
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    stroke_outlines(painter, rect, 24.0, outlines(icon), STROKE, color);
}

/// [`paint`] with another stroke (on the 24 grid), e.g. the bolder tick of a check box.
pub fn paint_with_width(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke: f32) {
    stroke_outlines(painter, rect, 24.0, outlines(icon), stroke, color);
}

// ---------------------------------------------------------------------------------------------
// Fenestra's app symbol (F1 of the Latinum icons): a window with a title bar, a window in it.
// ---------------------------------------------------------------------------------------------

/// The symbol's grid: the 72 × 72 tile of the design system (its dark fill is not drawn; the
/// app icon is the white lines on a transparent background, like Tessera's).
const GRID: f32 = 72.0;
/// The symbol's lines on the grid (the 108 grid of Android's adaptive icons, moved by 18).
const SYMBOL: &str = "M18 16.56H54A4.32 4.32 0 0 1 58.32 20.88V49.68A4.32 4.32 0 0 1 54 54H18\
    A4.32 4.32 0 0 1 13.68 49.68V20.88A4.32 4.32 0 0 1 18 16.56Z\
    M13.68 24.48L58.32 24.48\
    M29.52 32.4H46.8A2.16 2.16 0 0 1 48.96 34.56V44.64A2.16 2.16 0 0 1 46.8 46.8H29.52\
    A2.16 2.16 0 0 1 27.36 44.64V34.56A2.16 2.16 0 0 1 29.52 32.4Z";
const SYMBOL_STROKE: f32 = 3.2;
/// The dot in the title bar of the symbol.
const SYMBOL_DOT: (Pos2, f32) = (pos2(19.44, 20.52), 1.8);

fn symbol() -> &'static [Outline] {
    static SYMBOL_LINES: OnceLock<Vec<Outline>> = OnceLock::new();
    SYMBOL_LINES.get_or_init(|| parse(SYMBOL).unwrap_or_default())
}

/// Draws Fenestra's symbol, `color` lines fitted into `rect` (the title bar
/// shows it like the line icons of the buttons).
pub fn paint_app_symbol(painter: &Painter, rect: Rect, color: Color32) {
    // As the Latinum icons draw it alone: `rect` is the view box 26–82 of the 108 grid (8–64 of
    // the grid), the lines keep their room around them.
    let scale = rect.width().min(rect.height()) / 56.0;
    let grid = Rect::from_min_size(rect.center() - Vec2::splat(GRID / 2.0) * scale, Vec2::splat(GRID * scale));
    stroke_outlines(painter, grid, GRID, symbol(), SYMBOL_STROKE, color);
    let (centre, r) = SYMBOL_DOT;
    painter.circle_filled(grid.min + centre.to_vec2() * scale, (r * scale).max(0.8), color);
}

/// How much of the app icon the symbol fills: its width, strokes included, leaves a margin of a
/// sixteenth of the size on either side, like every Latinum app icon.
const ICON_FILL: f32 = 0.875;
/// Samples per pixel along each axis (anti-aliasing of the app icon).
const ICON_SAMPLES: u32 = 5;

/// The signed distance from `p` to the rounded rectangle `r` with corners of `radius` (negative
/// inside).
fn rounded_rect_distance(p: Pos2, r: Rect, radius: f32) -> f32 {
    let q = (p - r.center()).abs() - r.size() / 2.0 + Vec2::splat(radius);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - radius
}

/// The app symbol laid out on a canvas of whole pixels.
#[derive(Debug, Clone, PartialEq)]
struct IconLayout {
    /// The centre lines of the outer window and of the inner one.
    outer: Rect,
    inner: Rect,
    /// The centre line of the title bar (from `outer`'s left to its right line).
    bar: f32,
    /// The line width in whole pixels and the corner radii of the centre lines.
    stroke: f32,
    outer_radius: f32,
    inner_radius: f32,
    /// The dot in the title bar: its box and corner radius (a circle from 3 px, a slightly rounded
    /// square below, so that it is white rather than grey).
    dot: (Rect, f32),
}

/// Lays the symbol out for an icon of `size` pixels. The lines are whole pixels wide and their
/// edges lie on pixel edges, so that small icons stay sharp; the dot keeps a free pixel to the
/// lines around it. `None` when the symbol's path data could not be read.
fn icon_layout(size: u32) -> Option<IconLayout> {
    let lines = symbol();
    let [outer, bar, inner] = [lines.first()?, lines.get(1)?, lines.get(2)?].map(|o| Rect::from_points(&o.points));
    let n = size as f32;
    let s = n * ICON_FILL / (outer.width() + SYMBOL_STROKE);
    let w = (SYMBOL_STROKE * s).round().max(1.0);
    // The first pixel of the line centred at `u`.
    let edge = |u: f32| (u * s - w / 2.0).round();
    let (left, right, top, bottom) = (edge(outer.min.x), edge(outer.max.x), edge(outer.min.y), edge(outer.max.y));
    // Equal margins: the symbol's width gets the parity of the canvas.
    let right = if (right + w - left - n) % 2.0 == 0.0 { right } else { right - 1.0 };
    // The dot between the top line and the title bar, centred on whole pixels with a free pixel
    // above and below it: where the bar would have to move too far for that, the dot shrinks.
    let (dot_centre, dot_r) = SYMBOL_DOT;
    let mut dot = (2.0 * dot_r * s).round().max(1.0);
    let mut gap = edge(bar.min.y) - top - w;
    while dot > 1.0 && gap < dot + 2.0 {
        dot -= 1.0;
    }
    gap = gap.max(dot + 2.0);
    if (gap - dot) % 2.0 != 0.0 {
        gap += 1.0;
    }
    let bar = top + w + gap;
    // The inner window below the bar and inside the outer one, each with a free pixel at least.
    let inner_top = edge(inner.min.y).max(bar + w + 1.0);
    let inner_bottom = edge(inner.max.y).max(inner_top + w + 1.0);
    let bottom = bottom.max(inner_bottom + w + 1.0);
    // Equal margins: the symbol's height gets the parity of the canvas.
    let bottom = if (bottom + w - top - n) % 2.0 == 0.0 { bottom } else { bottom + 1.0 };
    let (inner_left, inner_right) = (edge(inner.min.x).max(left + w + 1.0), edge(inner.max.x).min(right - w - 1.0));
    let dot_left = (dot_centre.x * s - dot / 2.0).round().max(left + w + 1.0);
    // Centre the whole symbol on the canvas by whole pixels.
    let offset =
        Vec2::new(((n - (right + w - left)) / 2.0).floor() - left, ((n - (bottom + w - top)) / 2.0).floor() - top);
    let half = w / 2.0;
    let centre_line = |x0: f32, y0: f32, x1: f32, y1: f32| {
        Rect::from_min_max(pos2(x0 + half, y0 + half), pos2(x1 + half, y1 + half)).translate(offset)
    };
    let outer = centre_line(left, top, right, bottom);
    let inner = centre_line(inner_left, inner_top, inner_right, inner_bottom);
    let dot_box = Rect::from_min_size(pos2(dot_left, top + w + (gap - dot) / 2.0), Vec2::splat(dot)).translate(offset);
    let radius = |r: f32, rect: Rect| (r * s).min(rect.width().min(rect.height()) / 2.0);
    Some(IconLayout {
        outer_radius: radius(4.32, outer),
        inner_radius: radius(2.16, inner),
        outer,
        inner,
        bar: bar + half + offset.y,
        stroke: w,
        dot: (dot_box, if dot >= 3.0 { dot / 2.0 } else { dot / 4.0 }),
    })
}

/// Whether `p` lies on the symbol's lines or its dot.
fn on_icon_ink(l: &IconLayout, p: Pos2) -> bool {
    let half = l.stroke / 2.0;
    let (dot, dot_radius) = l.dot;
    rounded_rect_distance(p, l.outer, l.outer_radius).abs() <= half
        || rounded_rect_distance(p, l.inner, l.inner_radius).abs() <= half
        || ((p.y - l.bar).abs() <= half && (l.outer.min.x..=l.outer.max.x).contains(&p.x))
        || rounded_rect_distance(p, dot, dot_radius) <= 0.0
}

/// Fenestra's app icon as RGBA pixels (straight alpha), `size` × `size`: the white symbol on a
/// transparent background, centred and filling the square (window, taskbar and the windows of
/// FreeRDP).
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    let n = size.max(1);
    let mut rgba = vec![0_u8; (n * n * 4) as usize];
    let Some(layout) = icon_layout(n) else {
        return rgba;
    };
    let step = 1.0 / ICON_SAMPLES as f32;
    for y in 0..n {
        for x in 0..n {
            let covered = (0..ICON_SAMPLES * ICON_SAMPLES)
                .filter(|i| {
                    let (sx, sy) = ((i % ICON_SAMPLES) as f32, (i / ICON_SAMPLES) as f32);
                    on_icon_ink(&layout, pos2(x as f32 + (sx + 0.5) * step, y as f32 + (sy + 0.5) * step))
                })
                .count();
            if covered > 0 {
                let alpha = (covered as f32 / (ICON_SAMPLES * ICON_SAMPLES) as f32 * 255.0).round() as u8;
                let i = ((y * n + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[255, 255, 255, alpha]);
            }
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ALL` lists every icon once, in the order of the enum (`External` is the last variant).
    #[test]
    fn all_lists_every_icon() {
        for (i, icon) in Icon::ALL.iter().enumerate() {
            assert_eq!(*icon as usize, i, "{icon:?}");
            assert!(!outlines(*icon).is_empty(), "{icon:?}");
        }
        assert_eq!(Icon::External as usize + 1, Icon::ALL.len());
    }

    fn bounds(outline: &Outline) -> Rect {
        Rect::from_points(&outline.points)
    }

    /// The circles and rectangles of the design system's icons, written here as arcs, cover the
    /// same boxes as in the mock-up kit (taken over from the review, `review-tests/`).
    #[test]
    fn the_drawn_icons_have_the_boxes_of_the_design_system() {
        let near = |a: Rect, b: Rect| (a.min - b.min).length() < 0.05 && (a.max - b.max).length() < 0.05;
        let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        assert!(near(bounds(&outlines(Icon::Copy)[0]), r(8.0, 8.0, 21.0, 21.0)));
        assert!(near(bounds(&outlines(Icon::Monitor)[0]), r(3.0, 4.0, 21.0, 16.0)));
        assert!(near(bounds(&outlines(Icon::Keyboard)[0]), r(2.0, 6.0, 22.0, 18.0)));
        assert!(near(bounds(&outlines(Icon::Maximize)[0]), r(6.0, 6.0, 18.0, 18.0)));
        assert!(near(bounds(&outlines(Icon::Gear)[0]), r(9.0, 9.0, 15.0, 15.0)));
        assert!(near(bounds(&outlines(Icon::Key)[0]), r(4.0, 11.0, 12.0, 19.0)));
        let more = outlines(Icon::More);
        assert_eq!(more.len(), 3);
        for (o, x) in more.iter().zip([5.0, 12.0, 19.0]) {
            assert!(near(bounds(o), r(x - 1.0, 11.0, x + 1.0, 13.0)), "{:?}", bounds(o));
        }
    }

    /// The window icon shows the white symbol at every size Windows asks for, on a transparent
    /// background (no tile): every pixel is clear or white, the edges are clear and the lines
    /// fill the icon.
    #[test]
    fn the_app_icon_is_the_white_symbol_on_transparent_at_every_size() {
        for n in [16_u32, 20, 24, 32, 40, 48, 64, 256] {
            let rgba = app_icon_rgba(n);
            assert_eq!(rgba.len(), (n * n * 4) as usize);
            let px = |x: u32, y: u32| {
                let i = ((y * n + x) * 4) as usize;
                [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
            };
            assert!(rgba.chunks_exact(4).all(|p| p == [0, 0, 0, 0] || p[..3] == [255, 255, 255]), "{n}: white only");
            for (x, y) in [(0, 0), (n - 1, 0), (0, n - 1), (n - 1, n - 1), (n / 2, 0), (n / 2, n - 1)] {
                assert_eq!(px(x, y)[3], 0, "{n}: ({x}, {y}) is clear");
            }
            // Where the tile was dark: between the frame and the inner window, lower left.
            let l = icon_layout(n).unwrap();
            let (x, y) = ((l.outer.min.x + l.inner.min.x) / 2.0, (l.inner.max.y + l.outer.max.y) / 2.0);
            assert_eq!(px(x as u32, y as u32)[3], 0, "{n}: no tile inside the frame");
            let inside = l.inner.center();
            assert_eq!(px(inside.x as u32, inside.y as u32)[3], 0, "{n}: the inner window is open");
            // The lines keep a margin of a sixteenth of the size (at least 1 px, give or take a
            // pixel of hinting) to the left and right edges, like every Latinum app icon, and
            // are solid somewhere.
            let margin = (n as f32 / 16.0).round().max(1.0) as u32;
            let opaque_columns: Vec<u32> = (0..n).filter(|&x| (0..n).any(|y| px(x, y)[3] > 200)).collect();
            let (first, last) = (opaque_columns.first().copied(), opaque_columns.last().copied());
            assert!(first.is_some_and(|x| x >= 1 && x.abs_diff(margin) <= 1), "{n}: {opaque_columns:?}");
            assert!(last.is_some_and(|x| x < n - 1 && (n - 1 - x).abs_diff(margin) <= 1), "{n}: {opaque_columns:?}");
        }
    }

    /// Small icons stay sharp: whole-pixel lines on pixel edges, the dot with a free pixel to the
    /// lines above and below it, everything on the canvas with equal margins.
    #[test]
    fn the_app_icon_is_hinted_to_whole_pixels() {
        for n in [16_u32, 20, 24, 32, 40, 48, 64, 256] {
            let l = icon_layout(n).unwrap();
            let half = l.stroke / 2.0;
            assert!(l.stroke >= 1.0 && l.stroke.fract() == 0.0, "{n}: {l:?}");
            for v in [l.outer.min.x, l.outer.max.x, l.outer.min.y, l.outer.max.y, l.bar, l.inner.min.x, l.inner.max.y] {
                assert_eq!((v - half).fract(), 0.0, "{n}: {v} in {l:?}");
            }
            let (dot, _) = l.dot;
            assert!(dot.min.y - (l.outer.min.y + half) >= 1.0, "{n}: {l:?}");
            assert_eq!(dot.min.y - (l.outer.min.y + half), l.bar - half - dot.max.y, "{n}: the dot is centred");
            assert!(dot.min.x - (l.outer.min.x + half) >= 1.0, "{n}: {l:?}");
            assert!(l.inner.min.y - half - (l.bar + half) >= 1.0, "{n}: {l:?}");
            let (lo, hi) = (l.outer.min - Vec2::splat(half), l.outer.max + Vec2::splat(half));
            assert!(lo.x >= 1.0 && lo.y >= 1.0, "{n}: {l:?}");
            assert_eq!(lo.x, n as f32 - hi.x, "{n}: equal margins left and right");
            assert_eq!(lo.y, n as f32 - hi.y, "{n}: equal margins top and bottom");
        }
    }

    /// The title bar shows the bare symbol (as the mock-ups), no tile, inside its box.
    #[test]
    fn the_symbol_alone_has_no_tile_and_stays_in_its_box() {
        let ctx = eframe::egui::Context::default();
        let rect = Rect::from_min_size(pos2(12.0, 11.0), Vec2::splat(18.0));
        let output = ctx.run(eframe::egui::RawInput::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| paint_app_symbol(ui.painter(), rect, Color32::WHITE));
        });
        let shapes: Vec<_> = output.shapes.iter().map(|c| &c.shape).collect();
        let tile = Color32::from_rgb(0x0c, 0x0c, 0x0c);
        assert!(!shapes.iter().any(|s| matches!(s, Shape::Rect(r) if r.fill == tile)));
        // Leave out the panel's background.
        let drawn = shapes
            .iter()
            .map(|s| s.visual_bounding_rect())
            .filter(|r| r.is_positive() && r.width() < 100.0)
            .fold(Rect::NOTHING, |a, b| a.union(b));
        assert!(rect.expand(1.0).contains_rect(drawn), "{drawn:?}");
        assert!(drawn.width() > 12.0, "{drawn:?}");
    }

    #[test]
    fn every_icon_reads_and_stays_on_the_grid() {
        for icon in Icon::ALL {
            let lines = parse(icon.path()).unwrap_or_else(|e| panic!("{icon:?}: {e:?}"));
            assert!(!lines.is_empty(), "{icon:?}");
            for p in lines.iter().flat_map(|o| &o.points) {
                assert!((0.0..=24.0).contains(&p.x) && (0.0..=24.0).contains(&p.y), "{icon:?}: {p:?}");
            }
            assert_eq!(outlines(icon), lines.as_slice());
        }
    }

    #[test]
    fn relative_and_implicit_commands_are_read() {
        // `m` at the start is absolute, further pairs after `m` are relative lines.
        let lines = parse("m5 12 5 5 9-10").unwrap();
        assert_eq!(lines[0].points, vec![pos2(5.0, 12.0), pos2(10.0, 17.0), pos2(19.0, 7.0)]);
        // H, V, a closing Z and a second sub-path.
        let lines = parse("M9 4h6l-1 6zM12 14v6").unwrap();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].closed);
        assert_eq!(lines[0].points, vec![pos2(9.0, 4.0), pos2(15.0, 4.0), pos2(14.0, 10.0)]);
        assert_eq!(lines[1].points, vec![pos2(12.0, 14.0), pos2(12.0, 20.0)]);
        // Numbers without separators.
        assert_eq!(parse("M4.6 19.4l2.1-2.1").unwrap()[0].points[1], pos2(6.7, 17.3));
        assert_eq!(parse("M12 8h.01").unwrap()[0].points[1], pos2(12.01, 8.0));
    }

    #[test]
    fn arcs_end_where_they_should_and_stay_on_the_circle() {
        let lines = parse("M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12Z").unwrap();
        let points = &lines[0].points;
        assert!(points.len() > 20);
        for p in points {
            assert!((p.distance(pos2(12.0, 12.0)) - 9.0).abs() < 0.01, "{p:?}");
        }
        let corner = parse("M16 8V5a2 2 0 0 0-2-2").unwrap();
        assert_eq!(*corner[0].points.last().unwrap(), pos2(14.0, 3.0));
    }

    #[test]
    fn broken_data_is_an_error() {
        assert!(parse("Q1 2 3 4").is_err());
        assert!(parse("M1").is_err());
        assert!(parse("M1 2 A1 1 0 2 0 3 4").is_err());
        assert_eq!(parse("").unwrap(), Vec::new());
    }

    #[test]
    fn the_app_icon_draws_the_title_bar_and_the_frame_in_white() {
        let n = 64;
        let rgba = app_icon_rgba(n);
        let alpha = |x: u32, y: u32| rgba[((y * n + x) * 4 + 3) as usize];
        // Along the middle column, from the top: clear, the frame's top line, clear, the title
        // bar, clear, the inner window's top line, …, the frame's bottom line, clear.
        let runs = (0..n).map(|y| alpha(n / 2, y) > 128).collect::<Vec<_>>();
        let lines = runs.windows(2).filter(|w| !w[0] && w[1]).count();
        assert_eq!(lines, 5, "{runs:?}");
        assert!(!runs[0] && !runs[n as usize - 1]);
        assert!(!symbol().is_empty());
    }
}
