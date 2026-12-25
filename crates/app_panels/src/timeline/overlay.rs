//! What is drawn over the clips while he does something: where things were, where they land, what is cut.

use super::clips::source_ruler;
use super::hand::{Doing, Hand};
use super::sight::Sight;
use app_commands::cuts::{Becomes, Cut, End, traces};
use app_commands::{App, Shift};
use app_project::{Span, Thing, TrackId};
use app_ui_kit::paint::{dashed, dashes, frame, ghost, standing_line};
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
        Some(Doing::Cut { plan, cut, .. }) => cuts(ui, sight, plan, *cut),
        _ => {}
    }
    for thing in hand.stops() {
        let place = match thing {
            Thing::Layer(id) => sight.clip(id).map(|c| c.rect),
            _ => track_place(sight, thing),
        };
        place.into_iter().for_each(|r| frame(ui.painter(), r, tokens::SQUARE, tokens::DANGER));
    }
    if let Some(drawn) = hand.drawn_box(sight) {
        dashed(ui.painter(), drawn, tokens::TEXT_MUTED);
    }
    if let Some(at) = hand.snapped() {
        standing_line(ui.painter(), sight.at(at), sight.room.top(), sight.room.bottom(), tokens::ACCENT);
    }
}

/// The marked gaps, and the clips that keep them from closing.
pub fn gaps(ui: &Ui, app: &App, sight: &Sight) {
    let gaps = app.picked_gaps();
    if gaps.is_empty() {
        return;
    }
    for gap in &gaps {
        let number = sight.comp.tracks.iter().position(|t| t.id == gap.track);
        let Some(place) = number.and_then(|n| sight.place(gap.span, n)) else { continue };
        ui.painter().rect_filled(place, tokens::SQUARE, tokens::faded(tokens::ACCENT, tokens::CLIP_SELECTED_FILL));
        frame(ui.painter(), place, tokens::SQUARE, tokens::ACCENT);
    }
    for clip in app.stops_closing(&gaps).into_iter().filter_map(|l| sight.clip(l)) {
        frame(ui.painter(), clip.rect, tokens::SQUARE, tokens::DANGER);
    }
}

fn track_place(sight: &Sight, thing: Thing) -> Option<Rect> {
    let number = sight.comp.tracks.iter().position(|t| Thing::Track(t.id) == thing)?;
    sight.rows.clips(number).map(|row| sight.strip(row).shrink(tokens::HAIRLINE))
}

fn landing(ui: &Ui, sight: &Sight, was: &[(Span, usize)], last: Shift) {
    let Some(first) = was.iter().map(|(s, _)| s.start).min().filter(|_| last != Shift::default()) else { return };
    sight.landing_line(ui.painter(), first + last.by);
}

fn cuts(ui: &Ui, sight: &Sight, plan: &[Becomes], cut: Cut) {
    let traces = traces(plan, cut);
    let place = |track: TrackId, span: Span| -> Option<Rect> {
        sight.place(span, sight.comp.tracks.iter().position(|t| t.id == track)?)
    };
    for (track, span) in &traces.lost {
        let Some(rect) = place(*track, *span) else { continue };
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::bg(), tokens::LOST));
        let Cut::Trim(end) = cut else {
            frame(ui.painter(), rect, tokens::SQUARE, tokens::faded(tokens::ACCENT, tokens::LOST_EDGE));
            continue;
        };
        // The time of its source goes on here, so he sees where in it he lets go.
        let meets = |s: Span| if end == End::Start { s.start == span.end } else { s.end == span.start };
        let of = plan.iter().filter(|b| b.track == *track).filter_map(|b| sight.clip(b.layer));
        for clip in of.filter(|c| meets(c.layer.span)) {
            // Counted with the clip, so a number across its end is whole.
            let seen = ui.painter().with_clip_rect(rect.intersect(sight.room));
            source_ruler(&seen, sight, &clip.layer, rect.union(clip.rect));
        }
        dashed(ui.painter(), rect, tokens::ACCENT);
    }
    for (track, at) in &traces.was {
        let Some(rect) = place(*track, Span { start: *at, end: *at }) else { continue };
        let (x, out) = (rect.left(), 2.0 * tokens::WAS);
        let line = Stroke::new(tokens::WAS, tokens::TEXT);
        dashes(ui.painter(), pos2(x, rect.top() - out), pos2(x, rect.bottom() + out), line);
    }
}
