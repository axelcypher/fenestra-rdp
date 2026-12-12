//! Tests of the review "Aussehen Latinum Glas", attempt 4 (supplement after 305895e)
//! (docs/reviews/latinum-glas-attempt-4.md).
//!
//! Not part of the build. The modules `chrome` and `kit` are private, so the tests cannot run
//! from `tests/`: paste the body of `paste_into_src` into `mod tests` of `src/ui/chrome.rs` (it
//! uses its `context`, `input`, `window` and `commands`), run
//! `cargo test --lib -- a_press_that_arrives_with_the_move the_resize_cursor two_dialogs` and
//! remove it again.
//!
//! * `a_press_that_arrives_with_the_move_still_resizes` fails on 0cac411 (LG4-N1): a strip is
//!   only registered while `latest_pos` lies on it, and egui hit-tests a press against the widget
//!   rectangles of the previous pass. When the move onto the edge and the press come in the same
//!   frame (a touch tap, a quick click while a frame is slow), no strip was there in the previous
//!   pass and the press does nothing. On 305895e both points resized (`East`, `North`).
//! * `the_resize_cursor_follows_in_the_next_frame` passes on 0cac411: in the frame of the move
//!   the cursor is still `Default`, from the next frame on (egui asks for one after a move) it is
//!   the resize cursor.
//! * `two_dialogs_dim_once` passes on 0cac411: with two dialogs open there is one dimming
//!   rectangle, without a dialog none.

/// To paste into `mod tests` of `src/ui/chrome.rs` (not compiled here).
#[cfg(any())]
mod paste_into_src {
    fn press(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() }
    }

    /// The move onto the edge and the press arrive in one frame: the press still resizes.
    #[test]
    fn a_press_that_arrives_with_the_move_still_resizes() {
        let cases = [(egui::pos2(798.0, 300.0), ResizeDirection::East), (egui::pos2(400.0, 2.0), ResizeDirection::North)];
        let mut lost = Vec::new();
        for (at, direction) in cases {
            let ctx = context();
            let _ = ctx.run(input(vec![]), |c| window(c, false));
            let _ = ctx.run(input(vec![egui::Event::PointerMoved(egui::pos2(400.0, 300.0))]), |c| window(c, false));
            let _ = ctx.run(input(vec![]), |c| window(c, false));
            let output = ctx.run(input(vec![egui::Event::PointerMoved(at), press(at, true)]), |c| window(c, false));
            let all = commands(&output);
            if !all.contains(&ViewportCommand::BeginResize(direction)) {
                lost.push((at, all));
            }
        }
        assert!(lost.is_empty(), "presses that did not resize: {lost:?}");
    }

    /// One frame after the pointer reached the edge, it shows the resize cursor.
    #[test]
    fn the_resize_cursor_follows_in_the_next_frame() {
        for (at, cursor) in [(egui::pos2(3.0, 300.0), CursorIcon::ResizeHorizontal), (egui::pos2(1.0, 1.0), CursorIcon::ResizeNwSe)]
        {
            let ctx = context();
            let _ = ctx.run(input(vec![]), |c| window(c, false));
            let _ = ctx.run(input(vec![egui::Event::PointerMoved(at)]), |c| window(c, false));
            let output = ctx.run(input(vec![]), |c| window(c, false));
            assert_eq!(output.platform_output.cursor_icon, cursor, "{at:?}");
        }
    }

    /// Two dialogs at once dim the page once, not twice as dark.
    #[test]
    fn two_dialogs_dim_once() {
        let dim = super::super::kit::DIM;
        let count = |output: &egui::FullOutput| {
            output.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == dim)).count()
        };
        let two = |c: &egui::Context| {
            window(c, true);
            super::super::kit::modal(c, "second").show(c, |ui| {
                let _ = ui.button("Zwei");
            });
        };
        let ctx = context();
        let _ = ctx.run(input(vec![]), two);
        assert_eq!(count(&ctx.run(input(vec![]), two)), 1);
        let ctx = context();
        let _ = ctx.run(input(vec![]), |c| window(c, false));
        assert_eq!(count(&ctx.run(input(vec![]), |c| window(c, false))), 0);
    }
}
