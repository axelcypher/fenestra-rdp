//! Tests of the review "Aussehen Latinum Glas", attempt 3
//! (docs/reviews/latinum-glas-attempt-3.md).
//!
//! Not part of the build. The modules `chrome` and `kit` are private, so the test cannot run from
//! `tests/`: paste the body of `paste_into_src` into `mod tests` of `src/ui/chrome.rs` (it uses
//! its `context`, `input`, `window` and `commands`), run
//! `cargo test --lib a_press_next_to_the_edge_is_not_lost` and remove it again. Copied to
//! `tests/latinum_glas_attempt_3.rs` the file builds and runs no test.
//!
//! * `a_press_next_to_the_edge_is_not_lost` fails on 305895e (LG3-N1): egui hands a press within
//!   its interact radius (5 px) of a resize strip to the strip, but `chrome::resize_direction`
//!   answers `None` from 5 px inwards, so the press does nothing. Lost: `(794, 18)` on the close
//!   button (neither `Close` nor `BeginResize`), `(400, 5)` on the title bar (neither
//!   `BeginResize(North)` nor `StartDrag`). On 02981f7 both presses resized (`East`, `North`).
//!   Sweep at y = 18 on 305895e: `Close` up to x = 793.0, nothing from 793.5 to 795.0,
//!   `BeginResize(East)` from 795.5.
//! * Probes run on a copy of 305895e (results in the report): the outermost pixels of all four
//!   corners give the diagonal, with and without a dialog; `(8, 8)` resizes nothing; the cursor
//!   follows the direction.

/// The probe behind LG3-N1, to paste into `mod tests` of `src/ui/chrome.rs` (not compiled here).
#[cfg(any())]
mod paste_into_src {
    /// Every point of the window does something when pressed: between the strips' 5 px (where
    /// `resize_direction` gives a direction) and the controls below, egui's interact radius hands
    /// the press to a strip, which then does nothing.
    #[test]
    fn a_press_next_to_the_edge_is_not_lost() {
        let cases = [(egui::pos2(794.0, 18.0), "close button"), (egui::pos2(400.0, 5.0), "title bar")];
        let mut lost = Vec::new();
        for (at, what) in cases {
            let ctx = context();
            let ev = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            let to = at + Vec2::new(-20.0, 20.0);
            let _ = ctx.run(input(vec![]), |c| window(c, false));
            let _ = ctx.run(input(vec![egui::Event::PointerMoved(at)]), |c| window(c, false));
            let mut all = commands(&ctx.run(input(vec![ev(at, true)]), |c| window(c, false)));
            if what == "title bar" {
                all.extend(commands(&ctx.run(input(vec![egui::Event::PointerMoved(to)]), |c| window(c, false))));
                all.extend(commands(&ctx.run(input(vec![ev(to, false)]), |c| window(c, false))));
            } else {
                all.extend(commands(&ctx.run(input(vec![ev(at, false)]), |c| window(c, false))));
            }
            if all.is_empty() {
                lost.push((what, at));
            }
        }
        assert!(lost.is_empty(), "presses that do nothing: {lost:?}");
    }
}
