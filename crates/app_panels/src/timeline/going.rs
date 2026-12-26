//! The timeline goes to a layer, a marker or a place, with the zoom it has.

use super::rows::{self, Rows};
use super::side::Ask;
use super::view;
use super::{Parts, Timeline};
use app_project::{Comp, Span, Thing};
use app_ui_kit::{Desk, tokens};

impl Timeline {
    /// Where he wants to be from the panel at the side. The zoom stays.
    pub(super) fn go(&mut self, desk: &Desk, comp: &Comp, parts: &Parts, ask: Ask) {
        let room = [parts.clips.width(), parts.clips.height()];
        let at = match ask {
            Ask::Back(view, moved) => {
                (self.view, self.moved) = (view, moved);
                return;
            }
            Ask::Marker(id) => return self.reveal(desk, comp, parts, Thing::Marker(id)),
            Ask::Look(at) => at,
            Ask::Layer(id, on) => {
                let Some(layer) = comp.layer(id) else { return };
                let number = comp.tracks.iter().position(|t| t.id == layer.track);
                let laid = Rows::lay(rows::list(&desk.app, comp), &self.view);
                let Some(row) = number.and_then(|n| laid.of_layer(n, id)) else { return };
                let (start, end) = (layer.span.start.0 as f64, layer.span.end.0 as f64);
                let page = f64::from(room[0]) / self.view.scale;
                let margin = f64::from(tokens::TIME_MARGIN) / self.view.scale;
                // Of one that is longer than what he sees, the part he pointed at, else its start.
                let long = end - start > page - 2.0 * margin;
                let frame = if long { on.unwrap_or(start - margin + page / 2.0) } else { f64::midpoint(start, end) };
                [frame, f64::from(self.view.base - row.top - row.height / 2.0)]
            }
        };
        let (list, used) = (rows::list(&desk.app, comp), view::used_tracks(comp));
        let high = rows::reach(&list, self.view.row, |n| n < used)[1];
        self.view.look_at(at, view::extent(comp, comp.layers().map(AsRef::as_ref)), high, room);
        self.moved = true;
    }

    /// A name he is to type is brought into view.
    pub(super) fn reveal(&mut self, desk: &Desk, comp: &Comp, parts: &Parts, thing: Thing) {
        let project = desk.app.store.project();
        let marker = match thing {
            Thing::Marker(id) => project.marker(id),
            _ => None,
        };
        let layer = match thing {
            Thing::Layer(id) => comp.layer(id),
            _ => marker.and_then(|(_, layer)| layer),
        };
        let track = match thing {
            Thing::Track(id) => Some(id),
            _ => layer.map(|l| l.track),
        };
        let number = track.and_then(|id| comp.tracks.iter().position(|t| t.id == id));
        let laid = Rows::lay(rows::list(&desk.app, comp), &self.view);
        let (margin, high) = (tokens::TIME_MARGIN, parts.clips.height());
        let row = number.and_then(|n| layer.and_then(|l| laid.of_layer(n, l.id)).or_else(|| laid.of_track(n)));
        if let Some(row) = row {
            if row.top < 0.0 {
                self.view.base += margin - row.top;
                self.moved = true;
            } else if row.top + row.height > high {
                self.view.base -= row.top + row.height - high + margin;
                self.moved = true;
            }
        }
        // The name of a marker stands at its first frame, that of a clip as long as something of it is seen.
        let span = marker.map(|(m, _)| Span { start: m.frame, end: m.frame }).or(layer.map(|l| l.span));
        if let Some(span) = span {
            let (start, end) = (self.view.x(span.start.0 as f64), self.view.x(span.end.0 as f64));
            let least = if marker.is_some() { 0.0 } else { tokens::RENAME_LEAST };
            if end < least || start > parts.clips.width() - tokens::RENAME_LEAST {
                self.view.first = span.start.0 as f64 - f64::from(margin) / self.view.scale;
                self.moved = true;
            }
        }
    }
}
