//! Tests of the review "Aussehen Latinum Glas", attempt 2
//! (docs/reviews/latinum-glas-attempt-2.md).
//!
//! Not part of the build. To run them: copy this file to `tests/latinum_glas_attempt_2.rs`,
//! then `cargo test --test latinum_glas_attempt_2`, and remove the copy again.
//!
//! * `glass_starts_with_build_22621` passes on 02981f7: `platform::acrylic_supported` draws the
//!   line at Windows 11 22H2 (LG1-M1); the product has no test of it (LG2-N3).
//! * `the_zone_registered_last_wins_where_two_overlap` passes: it shows egui's rule behind
//!   LG2-M1. Where two drag zones of one layer overlap, the one registered *last* takes the
//!   press. `chrome::resize_edges` registers the corners first, believing they win, so the four
//!   edges take the outer 5 px of every corner and the window resizes along one axis only.
//! * The module `paste_into_src` holds the probes run on a copy of 02981f7 (the modules `chrome`
//!   and `kit` are private, so they cannot run from here). Pasted into the test modules of
//!   `src/ui/chrome.rs` and `src/ui/kit.rs` they print the findings LG2-M1 and LG2-N1:
//!   * corners at 800 × 600: `(1, 1)` → `West`, `(10, 3)` → `North`, `(798, 2)` → `East`,
//!     `(797, 598)` → `East`, `(2, 598)` → `West`; only the inner squares (`(8, 8)`,
//!     `(790, 8)`, …) give the diagonal;
//!   * the top edge still resizes after the title bar was pressed and with a dialog open
//!     (`BeginResize(North)`), the bar starts a drag (`StartDrag`): no regression from the
//!     title bar's own layer;
//!   * three `kit::row`s with a 26 px field are 36 px apart, not the 40 of `groessen.md`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use eframe::egui::{self, Event, Id, Modifiers, Order, PointerButton, Pos2, RawInput, Rect, Sense, Vec2, pos2};
use fenestra::platform;

#[test]
fn glass_starts_with_build_22621() {
    assert!(!platform::acrylic_supported(0), "RtlGetVersion failed");
    assert!(!platform::acrylic_supported(19045), "Windows 10 22H2");
    assert!(!platform::acrylic_supported(22000), "Windows 11 21H2");
    assert!(!platform::acrylic_supported(22620));
    assert!(platform::acrylic_supported(22621), "Windows 11 22H2");
    assert!(platform::acrylic_supported(26100), "Windows 11 24H2");
}

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        events,
        ..RawInput::default()
    }
}

/// Like `chrome::resize_edges`: one area above everything, the corner first, then the edge.
fn zones(ctx: &egui::Context, started: &mut Vec<&'static str>) {
    egui::CentralPanel::default().show(ctx, |_| {});
    egui::Area::new(Id::new("zones")).order(Order::Tooltip).fixed_pos(Pos2::ZERO).sense(Sense::hover()).show(
        ctx,
        |ui| {
            let corner = Rect::from_min_max(pos2(0.0, 0.0), pos2(12.0, 12.0));
            let edge = Rect::from_min_max(pos2(0.0, 0.0), pos2(5.0, 600.0));
            for (name, rect) in [("corner", corner), ("edge", edge)] {
                if ui.interact(rect, Id::new(name), Sense::DRAG).drag_started() {
                    started.push(name);
                }
            }
        },
    );
}

#[test]
fn the_zone_registered_last_wins_where_two_overlap() {
    let ctx = egui::Context::default();
    let press = |at: Pos2, pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let mut started = Vec::new();
    for _ in 0..2 {
        let _ = ctx.run(input(vec![]), |c| zones(c, &mut started));
    }
    for at in [pos2(2.0, 2.0), pos2(8.0, 8.0)] {
        let _ = ctx.run(input(vec![Event::PointerMoved(at)]), |c| zones(c, &mut started));
        let _ = ctx.run(input(vec![press(at, true)]), |c| zones(c, &mut started));
        for dy in [3.0, 9.0] {
            let _ = ctx.run(input(vec![Event::PointerMoved(at + Vec2::new(dy, dy))]), |c| zones(c, &mut started));
        }
        let _ = ctx.run(input(vec![press(at + Vec2::splat(9.0), false)]), |c| zones(c, &mut started));
    }
    // At (2, 2) both zones lie under the pointer and the edge wins; only at (8, 8), outside the
    // edge, the corner gets the press.
    assert_eq!(started, ["edge", "corner"]);
}

/// The probes behind LG2-M1 and LG2-N1, to paste into the private test modules (not compiled
/// here).
#[cfg(any())]
mod paste_into_src {
    // Into `mod tests` of src/ui/chrome.rs (uses its `context`, `input`, `window`, `commands`):
    fn press_at(ctx: &egui::Context, at: egui::Pos2, dialog: bool) -> Vec<ViewportCommand> {
        let ev = |pressed| egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        let _ = ctx.run(input(vec![egui::Event::PointerMoved(at)]), |c| window(c, dialog));
        let mut cmds = commands(&ctx.run(input(vec![ev(true)]), |c| window(c, dialog)));
        for dy in [3.0, 9.0] {
            let moved = egui::Event::PointerMoved(at + Vec2::new(0.0, dy));
            cmds.extend(commands(&ctx.run(input(vec![moved]), |c| window(c, dialog))));
        }
        cmds.extend(commands(&ctx.run(input(vec![ev(false)]), |c| window(c, dialog))));
        cmds
    }

    #[test]
    fn probe_corners_and_top_edge() {
        for dialog in [false, true] {
            let ctx = context();
            let _ = ctx.run(input(vec![]), |c| window(c, dialog));
            let _ = ctx.run(input(vec![]), |c| window(c, dialog));
            eprintln!("top before: {:?}", press_at(&ctx, egui::pos2(400.0, 2.0), dialog));
            eprintln!("bar: {:?}", press_at(&ctx, egui::pos2(300.0, 20.0), dialog));
            eprintln!("top after: {:?}", press_at(&ctx, egui::pos2(400.0, 2.0), dialog));
        }
        let ctx = context();
        let _ = ctx.run(input(vec![]), |c| window(c, false));
        for at in [(1.0, 1.0), (8.0, 8.0), (10.0, 3.0), (798.0, 2.0), (790.0, 8.0), (797.0, 598.0), (2.0, 598.0)] {
            eprintln!("{at:?}: {:?}", press_at(&ctx, egui::pos2(at.0, at.1), false));
        }
    }

    // Into `mod tests` of src/ui/kit.rs (uses its `frame`):
    #[test]
    fn probe_row_heights() {
        let ctx = egui::Context::default();
        ctx.set_style(super::theme::styled((*ctx.style()).clone()));
        let tops = std::cell::RefCell::new(Vec::new());
        let mut run = |ui: &mut egui::Ui| {
            super::card(ui, |ui| {
                for _ in 0..3 {
                    super::row(ui, "Name", None, None, |ui| {
                        let r = ui.add(super::field(&mut String::new()).desired_width(200.0)).rect;
                        tops.borrow_mut().push(r.top());
                    });
                }
            });
        };
        frame(&ctx, 0.0, vec![], &mut run);
        tops.borrow_mut().clear();
        frame(&ctx, 0.1, vec![], &mut run);
        eprintln!("{:?}", tops.borrow()); // [18.0, 54.0, 90.0]: 36 apart
    }
}
