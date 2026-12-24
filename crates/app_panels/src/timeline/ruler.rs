use super::view::{View, nearest, ruler_steps};
use app_project::Comp;
use app_time::format_timecode;
use app_ui_kit::paint::{bottom_line, standing_line, text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, keys, pos2, vec2};

/// The time as timecode and as a frame.
pub fn clock(ui: &Ui, desk: &Desk, comp: &Comp, rect: Rect) {
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::SQUARE, tokens::surface());
    bottom_line(painter, rect, tokens::border());
    let frame = desk.app.session.frame;
    let (left, right) = (rect.left_center() + vec2(12.0, 0.0), rect.right_center() - vec2(16.0, 0.0));
    text(painter, left, Align2::LEFT_CENTER, format_timecode(frame, comp.fps), Type::Number, tokens::TEXT);
    text(painter, right, Align2::RIGHT_CENTER, frame.0, Type::Number, tokens::TEXT_MUTED);
}

/// Seconds, and frames up close. Press anywhere to move the playhead; Ctrl goes to every fifth frame.
pub fn show(ui: &Ui, desk: &mut Desk, comp: &Comp, view: &View, rect: Rect) {
    let response = ui.interact(rect, ui.scope_id().with("time"), Sense::click_and_drag());
    let pressed = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
    if let Some(at) = response.interact_pointer_pos().filter(|_| pressed) {
        let frame = nearest(view.frame(at.x - rect.left()));
        desk.app.session.playing = false;
        desk.app.go_to(if keys::in_steps(ui.ctx()) { app_time::Frame((frame.0 + 2).div_euclid(5) * 5) } else { frame });
    }
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::SQUARE, tokens::surface());
    let x = |frame: i64| rect.left() + view.x(frame as f64).round();
    super::tracks::outside_time(painter, comp, view, rect);
    let base = comp.fps.timecode_base();
    let [large, small] = ruler_steps(view.scale, base);
    let first = (view.first / small as f64).floor() as i64 * small;
    let last = view.frame(rect.width()).ceil() as i64;
    let bottom = rect.bottom() - tokens::HAIRLINE;
    let mut frame = first;
    while frame <= last {
        let numbered = frame % large == 0;
        standing_line(painter, x(frame), bottom - if numbered { 8.0 } else { 4.0 }, bottom, tokens::TEXT_MUTED);
        if numbered {
            let words = if large >= base { format!("{}s", frame / base) } else { frame.to_string() };
            text(
                painter,
                pos2(x(frame) + 3.0, rect.top() + 8.0),
                Align2::LEFT_CENTER,
                words,
                Type::Ruler,
                tokens::TEXT_MUTED,
            );
        }
        frame += small;
    }
    bottom_line(painter, rect, tokens::border());
    for (frame, side) in [(comp.range.start, 1.0), (comp.range.end, -1.0)] {
        let at = x(frame.0);
        let post = Rect::from_min_max(pos2(at - 1.0, rect.top()), pos2(at + 1.0, bottom));
        let flag = Rect::from_two_pos(pos2(at, rect.top()), pos2(at + 6.0 * side, rect.top() + 6.0));
        painter.rect_filled(post, tokens::SQUARE, tokens::TEXT_MUTED);
        painter.rect_filled(flag, tokens::SQUARE, tokens::TEXT_MUTED);
    }
}
