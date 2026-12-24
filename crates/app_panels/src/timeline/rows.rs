//! Which rows there are, from the lowest up, and how high each is. What a row holds is only decided here: what draws and
//! what hits ask the row, and never take for granted that it is a track.

use super::view::View;
use app_commands::{App, value_rows::ValueRow};
use app_project::{Comp, Layer, LayerId, TrackId};
use app_ui_kit::{Rect, pos2, tokens};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum Holds {
    /// The clips of a track. Upwards there is no end of tracks: those that are not made yet have no id.
    Clips { number: usize, track: Option<TrackId>, used: bool },
    /// A value of a layer, or the head of a group of them.
    Values { number: usize, layer: LayerId, row: ValueRow },
}

impl Holds {
    /// The track it belongs to, counted from the lowest.
    pub fn number(&self) -> usize {
        match self {
            Self::Clips { number, .. } | Self::Values { number, .. } => *number,
        }
    }

    pub fn height(&self, track: f32) -> f32 {
        if matches!(self, Self::Clips { .. }) { track } else { tokens::SUB_ROW }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub holds: Holds,
    /// From the top of the room.
    pub top: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rows {
    pub all: Vec<Row>,
}

/// Every row that is there, the lowest first: each track with the values of its layers under it.
pub fn list(app: &App, comp: &Comp) -> Vec<Holds> {
    let mut out = Vec::new();
    for (number, track) in comp.tracks.iter().enumerate() {
        let layers = on_track(app, comp, track.id);
        let values = layers.iter().flat_map(|l| {
            let layer = l.id;
            app.rows_of(l).into_iter().map(move |row| Holds::Values { number, layer, row })
        });
        let values: Vec<_> = values.collect();
        out.extend(values.into_iter().rev());
        out.push(Holds::Clips { number, track: Some(track.id), used: !layers.is_empty() });
    }
    out
}

/// The layers of a track that he sees, in time.
pub fn on_track(app: &App, comp: &Comp, track: TrackId) -> Vec<Arc<Layer>> {
    let mut on = all_on_track(comp, track);
    on.retain(|l| app.is_listed(l.id));
    on
}

/// The same with those that solo has hidden.
pub fn all_on_track(comp: &Comp, track: TrackId) -> Vec<Arc<Layer>> {
    let mut on: Vec<_> = comp.layers().filter(|l| l.track == track).cloned().collect();
    on.sort_by_key(|l| (l.span.start, l.id));
    on
}

/// The same place in the rows, so far up from the lowest, when the tracks get another height. Rows of values keep theirs.
pub fn scaled(list: &[Holds], up: f32, [before, now]: [f32; 2]) -> f32 {
    let (mut left, mut out) = (up, 0.0);
    for holds in list.iter().filter(|_| up > 0.0) {
        let (old, new) = (holds.height(before), holds.height(now));
        if left <= old {
            return out + new * left / old;
        }
        (left, out) = (left - old, out + new);
    }
    out + left * now / before
}

/// From where to where the rows of some tracks reach, counted up from the lowest row.
pub fn reach(list: &[Holds], row: f32, wanted: impl Fn(usize) -> bool) -> [f32; 2] {
    let (mut at, mut reach) = (0.0f32, None::<[f32; 2]>);
    for holds in list {
        let next = at + holds.height(row);
        if wanted(holds.number()) {
            reach = Some([reach.map_or(at, |[low, _]| low), next]);
        }
        at = next;
    }
    reach.unwrap_or([0.0, row])
}

impl Rows {
    /// Puts them where the view has them, and fills the room above with empty tracks.
    pub fn lay(list: Vec<Holds>, view: &View) -> Self {
        let (mut at, mut next) = (view.base, 0);
        let mut all = Vec::with_capacity(list.len());
        for holds in list {
            let height = holds.height(view.row);
            at -= height;
            next = holds.number() + 1;
            all.push(Row { holds, top: at, height });
        }
        while at > 0.0 {
            at -= view.row;
            all.push(Row { holds: Holds::Clips { number: next, track: None, used: false }, top: at, height: view.row });
            next += 1;
        }
        Self { all }
    }

    /// The row at a height, counted from the top of the room. `None` = under the lowest, or above what is drawn.
    pub fn at(&self, y: f32) -> Option<&Row> {
        self.all.iter().find(|r| y >= r.top && y < r.top + r.height)
    }

    /// Everything that some rows cover, across `room`.
    pub fn block(&self, room: Rect, wanted: impl Fn(&Row) -> bool) -> Rect {
        let own = self.all.iter().filter(|r| wanted(r));
        let (top, bottom) = own.fold((f32::MAX, f32::MIN), |(a, b), r| (a.min(r.top), b.max(r.top + r.height)));
        Rect::from_min_max(pos2(room.left(), room.top() + top), pos2(room.right(), room.top() + bottom))
    }

    pub fn clips(&self, number: usize) -> Option<&Row> {
        self.all.iter().find(|r| matches!(r.holds, Holds::Clips { number: n, .. } if n == number))
    }

    /// While tracks are sorted: moves everything that belongs to one.
    pub fn slide(&mut self, number: usize, by: f32) {
        self.all.iter_mut().filter(|r| r.holds.number() == number).for_each(|r| r.top += by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_commands::Registry;

    #[test]
    fn the_values_of_a_layer_stand_under_its_track_and_empty_tracks_go_on_upwards() {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "key.position", "key.scale", "km.show_keyed"] {
            commands.run(id, &mut app).unwrap();
        }
        let comp = app.comp().unwrap().clone();
        let list = list(&app, &comp);
        let kinds: Vec<_> = list.iter().map(|h| (h.number(), matches!(h, Holds::Clips { .. }))).collect();
        assert_eq!(kinds, [(0, true), (1, false), (1, false), (1, true)]);
        assert_eq!(reach(&list, 48.0, |n| n == 1), [48.0, 140.0]);
        assert_eq!(scaled(&list, 48.0 + 44.0 + 24.0, [48.0, 24.0]), 24.0 + 44.0 + 12.0);
        let view = View { base: 200.0, row: 48.0, ..View::default() };
        let rows = Rows::lay(list, &view);
        assert_eq!(rows.at(199.0).map(|r| r.holds.number()), Some(0));
        assert_eq!(rows.at(140.0).map(|r| r.top), Some(130.0));
        assert!(matches!(rows.at(10.0).unwrap().holds, Holds::Clips { number: 3, track: None, .. }));
        assert!(rows.at(201.0).is_none());
    }
}
