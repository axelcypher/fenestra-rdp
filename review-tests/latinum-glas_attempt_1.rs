//! Tests of the review "Aussehen Latinum Glas", attempt 1
//! (docs/reviews/latinum-glas-attempt-1.md).
//!
//! Not part of the build. To run them: copy this file to `tests/latinum_glas_attempt_1.rs`,
//! then `cargo test --test latinum_glas_attempt_1`, and remove the copy again.
//!
//! * `the_drawn_icons_have_the_boxes_of_the_design_system` passes on 5f671f7: the circles and
//!   rectangles of the design system's `I` table, written as arcs in `ui::icons`, cover the same
//!   boxes as in the mock-up kit.
//! * `the_app_icon_shows_the_symbol_at_every_size` passes on 5f671f7.
//! * `the_title_bar_shows_the_bare_symbol_as_in_the_mockup` fails on 5f671f7 (LG1-N1): the
//!   mock-ups draw the symbol alone in the title bar (`appic('fenestra', 18)`, lines in the text
//!   colour, view box 26–82), `icons::paint_app` draws the whole tile (`#0C0C0C`, edge, symbol at
//!   44/72 of 18 px).
//! * `a_drag_zone_takes_the_tab_focus_unless_it_drops_focusable` passes: it shows egui's rule
//!   behind LG1-M3 (`Sense::drag()` and `Sense::click_and_drag()` include `FOCUSABLE`, so the
//!   resize zones and the title bar of `ui::chrome` are Tab stops) and the way out
//!   (`Sense::DRAG` alone is not focusable).
//! * `a_modal_blocks_a_top_panel` passes: it shows egui's rule behind LG1-M2 (an `egui::Modal`
//!   blocks every widget below it, the title bar panel included).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use eframe::egui::{self, Color32, Event, Key, Modifiers, Pos2, RawInput, Rect, Sense, Vec2, pos2};
use fenestra::ui::icons::{self, Icon, Outline};

fn bounds(outline: &Outline) -> Rect {
    Rect::from_points(&outline.points)
}

fn near(a: Rect, b: Rect) -> bool {
    (a.min - b.min).length() < 0.05 && (a.max - b.max).length() < 0.05
}

#[test]
fn the_drawn_icons_have_the_boxes_of_the_design_system() {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    // <rect x="8" y="8" width="13" height="13" rx="2"/>
    assert!(near(bounds(&icons::outlines(Icon::Copy)[0]), r(8.0, 8.0, 21.0, 21.0)));
    // <rect x="3" y="4" width="18" height="12" rx="2"/>
    assert!(near(bounds(&icons::outlines(Icon::Monitor)[0]), r(3.0, 4.0, 21.0, 16.0)));
    // <rect x="2" y="6" width="20" height="12" rx="2"/>
    assert!(near(bounds(&icons::outlines(Icon::Keyboard)[0]), r(2.0, 6.0, 22.0, 18.0)));
    // <rect x="6" y="6" width="12" height="12" rx="1.5"/>
    assert!(near(bounds(&icons::outlines(Icon::Maximize)[0]), r(6.0, 6.0, 18.0, 18.0)));
    // <circle cx="12" cy="12" r="3"/>
    assert!(near(bounds(&icons::outlines(Icon::Gear)[0]), r(9.0, 9.0, 15.0, 15.0)));
    // <circle cx="8" cy="15" r="4"/>
    assert!(near(bounds(&icons::outlines(Icon::Key)[0]), r(4.0, 11.0, 12.0, 19.0)));
    // <circle cx="5|12|19" cy="12" r="1"/>
    let more = icons::outlines(Icon::More);
    assert_eq!(more.len(), 3);
    for (o, x) in more.iter().zip([5.0, 12.0, 19.0]) {
        assert!(near(bounds(o), r(x - 1.0, 11.0, x + 1.0, 13.0)), "{:?}", bounds(o));
    }
}

#[test]
fn the_app_icon_shows_the_symbol_at_every_size() {
    for n in [16_u32, 24, 32, 48, 64, 256] {
        let rgba = icons::app_icon_rgba(n);
        assert_eq!(rgba.len(), (n * n * 4) as usize);
        let px = |x: u32, y: u32| {
            let i = ((y * n + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        assert_eq!(px(0, 0)[3], 0, "{n}: corner");
        assert_eq!(px(n / 2, n - 2)[3], 255, "{n}: tile");
        let brightest = (0..n).flat_map(|y| (0..n).map(move |x| (x, y))).map(|(x, y)| px(x, y)[0]).max();
        assert!(brightest.unwrap() > 200, "{n}: the white symbol is visible");
    }
}

#[test]
fn the_title_bar_shows_the_bare_symbol_as_in_the_mockup() {
    let ctx = egui::Context::default();
    let output = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = Rect::from_min_size(pos2(12.0, 11.0), Vec2::splat(18.0));
            icons::paint_app(ui.painter(), rect);
        });
    });
    let tile = Color32::from_rgb(0x0c, 0x0c, 0x0c);
    let has_tile = output.shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == tile));
    assert!(!has_tile, "the title bar of the mock-ups shows the symbol without its tile");
}

fn tab() -> Event {
    Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::default() }
}

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        events,
        ..RawInput::default()
    }
}

/// Tabs four times through a window with one zone sensing `sense` (built like
/// `chrome::resize_edges`) and returns whether the zone got the focus on the way. (The `Area`
/// itself is a Tab stop as well.)
fn zone_takes_focus(sense: Sense) -> bool {
    let ctx = egui::Context::default();
    let id = egui::Id::new("zone");
    let mut run = |ctx: &egui::Context| {
        egui::Area::new(egui::Id::new("edges")).order(egui::Order::Foreground).fixed_pos(Pos2::ZERO).show(ctx, |ui| {
            let _ = ui.interact(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 5.0)), id, sense);
        });
    };
    let _ = ctx.run(input(vec![]), &mut run);
    let mut got = false;
    for _ in 0..4 {
        let _ = ctx.run(input(vec![tab()]), &mut run);
        let _ = ctx.run(input(vec![]), &mut run);
        got |= ctx.memory(|m| m.focused()) == Some(id);
    }
    got
}

#[test]
fn a_drag_zone_takes_the_tab_focus_unless_it_drops_focusable() {
    assert!(zone_takes_focus(Sense::drag()), "Sense::drag() is focusable");
    assert!(zone_takes_focus(Sense::click_and_drag()), "Sense::click_and_drag() is focusable");
    assert!(!zone_takes_focus(Sense::DRAG), "Sense::DRAG alone is not");
}

#[test]
fn a_modal_blocks_a_top_panel() {
    let ctx = egui::Context::default();
    let hovered = std::cell::Cell::new(false);
    let run = |ctx: &egui::Context, modal: bool| {
        egui::TopBottomPanel::top("title").exact_height(40.0).show(ctx, |ui| {
            let close = Rect::from_min_size(pos2(700.0, 0.0), Vec2::new(46.0, 40.0));
            hovered.set(ui.interact(close, "close".into(), Sense::click()).hovered());
        });
        egui::CentralPanel::default().show(ctx, |_| {});
        if modal {
            egui::Modal::new("dialog".into()).show(ctx, |ui| ui.label("Dialog"));
        }
    };
    let pointer = Event::PointerMoved(pos2(720.0, 20.0));
    let _ = ctx.run(input(vec![pointer.clone()]), |c| run(c, false));
    let _ = ctx.run(input(vec![pointer.clone()]), |c| run(c, false));
    assert!(hovered.get(), "without a dialog the button of the title bar reacts");
    let _ = ctx.run(input(vec![pointer.clone()]), |c| run(c, true));
    let _ = ctx.run(input(vec![pointer]), |c| run(c, true));
    assert!(!hovered.get(), "with a dialog open the title bar does not react");
}
