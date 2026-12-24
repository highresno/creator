//! What is drawn over the clips while he does something: where things were, where they land, what is cut.

use super::hand::{Doing, Hand};
use super::sight::Sight;
use app_commands::Shift;
use app_commands::cuts::traces;
use app_project::{Span, TrackId};
use app_ui_kit::paint::{dashes, frame, ghost, hairline, standing_line};
use app_ui_kit::{Rect, Stroke, Ui, pos2, tokens};

pub fn draw(ui: &Ui, sight: &Sight, hand: &Hand) {
    match hand.doing() {
        Some(Doing::Move { was, last, .. }) => {
            was.iter().filter_map(|(span, track)| sight.place(*span, *track)).for_each(|r| ghost(ui.painter(), r));
            landing(ui, sight, was, *last);
        }
        Some(Doing::Copy { was, last, .. }) => {
            for (span, track) in was {
                let to = track.saturating_add_signed(last.up as isize);
                sight.place(span.moved(last.by), to).into_iter().for_each(|r| ghost(ui.painter(), r));
            }
            landing(ui, sight, was, *last);
        }
        Some(Doing::Cut { plan, cut, .. }) => cuts(ui, sight, &traces(plan, *cut)),
        _ => {}
    }
    if let Some(drawn) = hand.drawn_box(sight) {
        let corners = [(drawn.left_top(), drawn.right_top()), (drawn.left_bottom(), drawn.right_bottom())];
        let sides = [(drawn.left_top(), drawn.left_bottom()), (drawn.right_top(), drawn.right_bottom())];
        for (from, to) in corners.into_iter().chain(sides) {
            dashes(ui.painter(), from, to, hairline(tokens::TEXT_MUTED));
        }
    }
    if let Some(at) = hand.snapped() {
        standing_line(ui.painter(), sight.at(at), sight.room.top(), sight.room.bottom(), tokens::ACCENT);
    }
}

fn landing(ui: &Ui, sight: &Sight, was: &[(Span, usize)], last: Shift) {
    let Some(first) = was.iter().map(|(s, _)| s.start).min().filter(|_| last != Shift::default()) else { return };
    sight.landing_line(ui.painter(), first + last.by);
}

fn cuts(ui: &Ui, sight: &Sight, traces: &app_commands::cuts::Traces) {
    let place = |track: TrackId, span: Span| -> Option<Rect> {
        sight.place(span, sight.comp.tracks.iter().position(|t| t.id == track)?)
    };
    for (track, span) in &traces.lost {
        let Some(rect) = place(*track, *span) else { continue };
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::bg(), tokens::LOST));
        frame(ui.painter(), rect, tokens::SQUARE, tokens::faded(tokens::ACCENT, tokens::LOST_EDGE));
    }
    for (track, at) in &traces.was {
        let Some(rect) = place(*track, Span { start: *at, end: *at }) else { continue };
        let (x, out) = (rect.left(), 2.0 * tokens::WAS);
        let line = Stroke::new(tokens::WAS, tokens::TEXT);
        dashes(ui.painter(), pos2(x, rect.top() - out), pos2(x, rect.bottom() + out), line);
    }
}
