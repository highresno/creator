//! What is drawn over the clips while he does something: where things were, where they land, what is cut.

use super::clips::source_ruler;
use super::hand::{Doing, Hand};
use super::rows::Holds;
use super::sight::{Clip, Sight};
use app_commands::cuts::{Becomes, Cut, End, traces};
use app_commands::{App, Shift};
use app_project::{Layer, LayerId, Span, Thing, TrackId};
use app_time::Frame;
use app_ui_kit::paint::{dashed, dashes, frame, ghost, standing_line};
use app_ui_kit::{Rect, Stroke, Ui, pos2, tokens};
use std::sync::Arc;

pub fn draw(ui: &Ui, sight: &Sight, hand: &Hand) {
    match hand.doing() {
        Some(Doing::Move { layers, was, last }) => {
            let stood = layers.iter().zip(was).filter_map(|(l, (span, track))| sight.place(*span, *track, Some(*l)));
            stood.for_each(|r| ghost(ui.painter(), r));
            landing(ui, sight, was, *last);
        }
        Some(Doing::Copy { layers, was, last }) => {
            for (layer, (span, track)) in layers.iter().zip(was) {
                let to = track.saturating_add_signed(last.up as isize);
                sight.place(span.moved(last.by), to, Some(*layer)).into_iter().for_each(|r| ghost(ui.painter(), r));
            }
            landing(ui, sight, was, *last);
        }
        Some(Doing::Cut { plan, cut, stopped, .. }) => {
            cuts(ui, sight, plan, *cut);
            stopped.iter().for_each(|(layer, end, at)| no_more(ui, sight, *layer, *end, *at));
        }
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
        standing_line(ui.painter(), sight.at(at), sight.room.top(), sight.room.bottom(), tokens::accent());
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
        let Some(place) = number.and_then(|n| sight.place(gap.span, n, None)) else { continue };
        ui.painter().rect_filled(place, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::CLIP_SELECTED_FILL));
        frame(ui.painter(), place, tokens::SQUARE, tokens::accent());
    }
    for clip in app.stops_closing(&gaps).into_iter().filter_map(|l| sight.clip(l)) {
        frame(ui.painter(), clip.rect, tokens::SQUARE, tokens::DANGER);
    }
}

fn track_place(sight: &Sight, thing: Thing) -> Option<Rect> {
    let number = sight.comp.tracks.iter().position(|t| Thing::Track(t.id) == thing)?;
    sight.rows.of_track(number).map(|row| sight.strip(row).shrink(tokens::HAIRLINE))
}

fn landing(ui: &Ui, sight: &Sight, was: &[(Span, usize)], last: Shift) {
    let Some(first) = was.iter().map(|(s, _)| s.start).min().filter(|_| last != Shift::default()) else { return };
    sight.landing_line(ui.painter(), first + last.by);
}

fn cuts(ui: &Ui, sight: &Sight, plan: &[Becomes], cut: Cut) {
    let number = |b: &Becomes| sight.comp.tracks.iter().position(|t| t.id == b.track);
    // On an open track each has a row of its own.
    let own = |b: &Becomes| {
        number(b).and_then(|n| sight.rows.of_layer(n, b.layer)).and_then(|r| match r.holds {
            Holds::Layer { layer, .. } => Some(layer),
            _ => None,
        })
    };
    let (alone, together): (Vec<_>, Vec<_>) = plan.iter().copied().partition(|b| own(b).is_some());
    traces_of(ui, sight, &together, cut, None);
    alone.chunks(1).for_each(|b| traces_of(ui, sight, b, cut, b.first().map(|b| b.layer)));
}

/// An end that stands still because its source has no more.
fn no_more(ui: &Ui, sight: &Sight, id: LayerId, end: End, at: Frame) {
    let Some(layer) = sight.comp.layer(id) else { return };
    let number = sight.comp.tracks.iter().position(|t| t.id == layer.track);
    let place = number.and_then(|n| sight.place(Span { start: at, end: at }, n, Some(id)));
    let Some(rect) = place else { return };
    let (x, bar) = (rect.left(), tokens::TRIM_BAR);
    let bar = Rect::from_x_y_ranges(if end == End::Start { x..=x + bar } else { x - bar..=x }, rect.y_range());
    for seen in left_of(bar, in_front(sight, &[layer], &[id], bar)) {
        ui.painter().rect_filled(seen, tokens::SQUARE, tokens::DANGER);
    }
}

/// The clips that hide some of a place in the row of these layers. `cut` = what moves itself.
fn in_front<'a>(
    sight: &'a Sight,
    own: &'a [&'a Arc<Layer>],
    cut: &'a [LayerId],
    place: Rect,
) -> impl Iterator<Item = Rect> + 'a {
    let others = sight.clips.iter().filter(move |c| !cut.contains(&c.layer.id) && c.rect.y_range() == place.y_range());
    let over = |c: &&Clip| own.iter().any(|l| c.layer.track == l.track && c.layer.place > l.place);
    others.filter(over).map(|c| c.rect)
}

/// What goes away or comes, and where the ends were. `row` = the layer in the row of which it is.
fn traces_of(ui: &Ui, sight: &Sight, plan: &[Becomes], cut: Cut, row: Option<LayerId>) {
    let traces = traces(plan, cut);
    let place = |track: TrackId, span: Span| -> Option<Rect> {
        sight.place(span, sight.comp.tracks.iter().position(|t| t.id == track)?, row)
    };
    let cut_ones: Vec<_> = plan.iter().map(|b| b.layer).collect();
    for (track, span) in &traces.lost {
        let Some(whole) = place(*track, *span) else { continue };
        // What is hidden under another clip is not shown there.
        let own: Vec<_> = plan.iter().filter(|b| b.track == *track).filter_map(|b| sight.comp.layer(b.layer)).collect();
        for rect in left_of(whole, in_front(sight, &own, &cut_ones, whole)) {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::bg(), tokens::LOST));
            let Cut::Trim(end) = cut else {
                frame(ui.painter(), rect, tokens::SQUARE, tokens::faded(tokens::accent(), tokens::LOST_EDGE));
                continue;
            };
            // The time of its source goes on here, so he sees where in it he lets go.
            let meets = |s: Span| if end == End::Start { s.start == span.end } else { s.end == span.start };
            let of = plan.iter().filter(|b| b.track == *track).filter_map(|b| sight.clip(b.layer));
            for clip in of.filter(|c| meets(c.layer.span)) {
                // Counted with the clip, so a number across its end is whole.
                let seen = ui.painter().with_clip_rect(rect.intersect(sight.room));
                source_ruler(&seen, sight, &clip.layer, whole.union(clip.rect));
            }
            dashed(ui.painter(), rect, tokens::accent());
        }
    }
    for (track, at) in &traces.was {
        let Some(rect) = place(*track, Span { start: *at, end: *at }) else { continue };
        let (x, out) = (rect.left(), 2.0 * tokens::WAS);
        let line = Stroke::new(tokens::WAS, tokens::TEXT);
        dashes(ui.painter(), pos2(x, rect.top() - out), pos2(x, rect.bottom() + out), line);
    }
}

/// What of a part no other lies over.
fn left_of(whole: Rect, others: impl Iterator<Item = Rect>) -> Vec<Rect> {
    let mut left = vec![whole];
    for other in others {
        let cut = |r: Rect| [r.with_max_x(r.right().min(other.left())), r.with_min_x(r.left().max(other.right()))];
        left = left.into_iter().flat_map(cut).filter(|r| r.width() > 0.0).collect();
    }
    left
}
