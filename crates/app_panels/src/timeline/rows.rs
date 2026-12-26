//! Which rows there are, from the lowest up, and how high each is. What a row holds is only decided here: what draws and
//! what hits ask the row, and never take for granted that it is a track.

use super::view::View;
use app_commands::App;
use app_commands::value_rows::{ValueRow, has_speaker};
use app_project::{Comp, Layer, LayerId, TrackId};
use app_ui_kit::{Rect, pos2, tokens};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum Holds {
    /// All clips of a track. Upwards there is no end of tracks: those that are not made yet have no id.
    Clips { number: usize, track: Option<TrackId>, used: bool },
    /// The name of a track that is open, with its layers in the rows under it.
    Head { number: usize, track: TrackId },
    /// One layer of an open track.
    Layer { number: usize, layer: LayerId },
    /// A value of a layer, or the head of a group of them.
    Values { number: usize, layer: LayerId, row: ValueRow, height: f32 },
}

impl Holds {
    /// The track it belongs to, counted from the lowest.
    pub fn number(&self) -> usize {
        match self {
            Self::Clips { number, .. }
            | Self::Head { number, .. }
            | Self::Layer { number, .. }
            | Self::Values { number, .. } => *number,
        }
    }

    /// How high a layer of an open track is.
    pub fn layer_height(track: f32) -> f32 {
        (track * tokens::LAYER_ROW).round().max(tokens::SUB_ROW)
    }

    /// The layer it is about, when it is about one alone.
    pub fn layer(&self) -> Option<LayerId> {
        match self {
            Self::Layer { layer, .. } | Self::Values { layer, .. } => Some(*layer),
            Self::Clips { .. } | Self::Head { .. } => None,
        }
    }

    pub fn height(&self, track: f32) -> f32 {
        match self {
            Self::Clips { .. } => track,
            Self::Head { .. } => tokens::HEAD_ROW.min(track),
            Self::Layer { .. } => Self::layer_height(track),
            Self::Values { height, .. } => *height,
        }
    }
}

/// What is taken along when a row is dragged to another place: a track with all under it, or one layer of an open track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Track(usize),
    Head(usize),
    Layer(usize, LayerId),
    /// The place between an open track and the one under it. It has no height.
    Under(usize),
}

impl Block {
    pub fn number(self) -> usize {
        match self {
            Self::Track(n) | Self::Head(n) | Self::Layer(n, _) | Self::Under(n) => n,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub holds: Holds,
    /// From the top of the room.
    pub top: f32,
    pub height: f32,
    /// On its way to another place, so it lies over the others.
    pub carried: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rows {
    pub all: Vec<Row>,
}

/// Every row that is there, the lowest first: each track with the values of its layers under it, or, when it is open, its
/// name, and under that a row for each layer with the values of that one.
pub fn list<'a>(app: &App, comp: &'a Comp) -> Vec<Holds> {
    let (mut out, mut tracks) = (Vec::new(), comp.by_track());
    for (number, track) in comp.tracks.iter().enumerate() {
        let mut layers = tracks.remove(&track.id).unwrap_or_default();
        layers.retain(|l| app.is_listed(l.id));
        let values = |l: &'a Arc<Layer>| {
            let layer = l.id;
            app.rows_of(l).into_iter().rev().map(move |row| {
                let height = height_of(app, l, &row);
                Holds::Values { number, layer, row, height }
            })
        };
        if is_unfolded(app, track.id, layers.len()) {
            for layer in &layers {
                out.extend(values(layer));
                out.push(Holds::Layer { number, layer: layer.id });
            }
            out.push(Holds::Head { number, track: track.id });
        } else {
            out.extend(layers.iter().rev().flat_map(|l| values(l)));
            out.push(Holds::Clips { number, track: Some(track.id), used: !layers.is_empty() });
        }
    }
    out
}

/// The rows with a sound and with a time are as high as he has made each of them. All other values are alike, and what
/// stands over a group of them is low.
fn height_of(app: &App, layer: &Layer, row: &ValueRow) -> f32 {
    match row {
        ValueRow::Value { at, .. } if has_speaker(app.store.project(), layer, at) => {
            app.session.timeline.heights.get(&layer.id).copied().unwrap_or(tokens::SOUND_ROW)
        }
        ValueRow::Time => app.session.timeline.time_heights.get(&layer.id).copied().unwrap_or(tokens::TIME_ROW),
        ValueRow::Value { .. } => app.session.timeline.values_height.unwrap_or(tokens::SUB_ROW),
        ValueRow::Group { .. } => tokens::SUB_ROW,
    }
}

/// A track with one layer looks the same open and closed.
pub fn is_unfolded(app: &App, track: TrackId, layers: usize) -> bool {
    layers > 1 && app.is_open(track)
}

/// The layers of a track that he sees, from the back to the front.
pub fn on_track(app: &App, comp: &Comp, track: TrackId) -> Vec<Arc<Layer>> {
    comp.stack(track).into_iter().filter(|l| app.is_listed(l.id)).cloned().collect()
}

/// The same place in the rows, so far up from the lowest, when the tracks get another height. Rows of values keep theirs.
pub fn scaled(list: &[Holds], up: f32, [before, now]: [f32; 2]) -> f32 {
    same_place(list, up, [&|h| h.height(before), &|h| h.height(now)], now / before)
}

/// The same place in the rows, so far up from the lowest, when each has another height. `beyond` = how much larger
/// everything is where there are no rows.
pub fn same_place(list: &[Holds], up: f32, [before, now]: [&dyn Fn(&Holds) -> f32; 2], beyond: f32) -> f32 {
    let (mut left, mut out) = (up, 0.0);
    for holds in list.iter().filter(|_| up > 0.0) {
        let (old, new) = (before(holds), now(holds));
        if left <= old {
            return out + new * left / old;
        }
        (left, out) = (left - old, out + new);
    }
    out + left * beyond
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
            all.push(Row { holds, top: at, height, carried: false });
        }
        while at > 0.0 {
            at -= view.row;
            let holds = Holds::Clips { number: next, track: None, used: false };
            all.push(Row { holds, top: at, height: view.row, carried: false });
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

    /// The row of a track itself: with its clips, or only its name when it is open.
    pub fn of_track(&self, number: usize) -> Option<&Row> {
        self.all.iter().find(|r| match r.holds {
            Holds::Clips { number: n, .. } | Holds::Head { number: n, .. } => n == number,
            _ => false,
        })
    }

    /// The row the clip of a layer is in.
    pub fn of_layer(&self, number: usize, layer: LayerId) -> Option<&Row> {
        let own = self.all.iter().find(|r| r.holds == Holds::Layer { number, layer });
        own.or_else(|| self.of_track(number))
    }

    /// Everything that can change places, from the top down.
    pub fn blocks(&self) -> Vec<Block> {
        let mut out = Vec::new();
        let mut opened = None;
        for row in self.all.iter().rev() {
            let block = match &row.holds {
                Holds::Clips { number, track: Some(_), .. } => Block::Track(*number),
                Holds::Head { number, .. } => Block::Head(*number),
                Holds::Layer { number, layer } => Block::Layer(*number, *layer),
                Holds::Clips { track: None, .. } | Holds::Values { .. } => continue,
            };
            // The lowest row of an open track was passed.
            out.extend(opened.filter(|n| *n != block.number()).map(Block::Under));
            opened = if matches!(block, Block::Track(_)) { None } else { Some(block.number()) };
            out.push(block);
        }
        out.extend(opened.map(Block::Under));
        out
    }

    /// The rows that go with a block. The values of a layer do so.
    pub fn is_in(&self, row: &Row, block: Block) -> bool {
        match block {
            Block::Track(n) => row.holds.number() == n,
            Block::Head(n) => matches!(row.holds, Holds::Head { number, .. } if number == n),
            Block::Layer(n, layer) => row.holds.number() == n && row.holds.layer() == Some(layer),
            Block::Under(_) => false,
        }
    }

    /// Where a block stands, across `room`.
    pub fn place_of(&self, room: Rect, block: Block) -> Rect {
        match block {
            Block::Under(n) => {
                let track = self.block(room, |r| r.holds.number() == n);
                track.with_min_y(track.bottom())
            }
            _ => self.block(room, |r| self.is_in(r, block)),
        }
    }

    /// While rows are sorted: moves everything that belongs to a block.
    pub fn slide(&mut self, block: Block, by: f32, carried: bool) {
        let own: Vec<bool> = self.all.iter().map(|r| self.is_in(r, block)).collect();
        for (row, _) in self.all.iter_mut().zip(own).filter(|(_, own)| *own) {
            row.top += by;
            row.carried = carried;
        }
    }
}

/// How high the rows of values under a track are together, and how many layers it has when it is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Under {
    pub values: f32,
    pub layers: usize,
}

impl Under {
    pub fn of(list: &[Holds], number: usize) -> Self {
        let own = || list.iter().filter(|h| h.number() == number);
        Self {
            values: own().filter(|h| matches!(h, Holds::Values { .. })).map(|h| h.height(0.0)).sum(),
            layers: own().filter(|h| matches!(h, Holds::Layer { .. })).count(),
        }
    }

    /// How much higher that makes the track.
    pub fn height(self, row: f32) -> f32 {
        let (head, layer) = (tokens::HEAD_ROW.min(row), Holds::layer_height(row));
        let opened = if self.layers > 0 { head + self.layers as f32 * layer - row } else { 0.0 };
        self.values + opened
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

    #[test]
    fn an_open_track_has_a_row_for_each_layer_and_one_that_has_only_one_looks_the_same() {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_solid", "layer.new_solid", "key.position", "km.show_keyed"] {
            commands.run(id, &mut app).unwrap();
        }
        let comp = app.comp().unwrap().clone();
        let tracks: Vec<_> = comp.tracks.iter().map(|t| t.id).collect();
        let layers: Vec<_> = comp.draw_order().iter().map(|l| l.id).collect();
        // The topmost comes down to the lowest.
        app.open_tracks(&tracks, true);
        app.put_layers(&layers[2..], app_project::Between::Layers(tracks[0], 1)).unwrap();
        let comp = app.comp().unwrap().clone();
        assert_eq!(comp.tracks.len(), 3, "they last as long, so it got a track of its own");
        app.store.edit("t", app.place(), |e| e.to_track(layers[2], tracks[0])).unwrap();
        let comp = app.comp().unwrap().clone();
        let list = list(&app, &comp);
        let found: Vec<_> = list.iter().map(|h| (h.number(), h.layer().is_some(), h.height(48.0))).collect();
        assert_eq!(
            found,
            [(0, true, 40.0), (0, true, 22.0), (0, true, 40.0), (0, false, 28.0), (1, false, 48.0), (2, false, 48.0)]
        );
        let rows = Rows::lay(list, &View { base: 200.0, row: 48.0, ..View::default() });
        let blocks = rows.blocks();
        let own = [Block::Head(0), Block::Layer(0, layers[2]), Block::Layer(0, layers[0]), Block::Under(0)];
        assert_eq!(blocks[..2], [Block::Track(2), Block::Track(1)]);
        let blocks = &blocks[2..];
        assert_eq!(blocks, own);
        let room = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 200.0));
        assert_eq!(rows.place_of(room, blocks[1]).height(), 62.0, "with its values");
        let end = rows.place_of(room, blocks[3]);
        assert_eq!([end.top(), end.bottom()], [200.0; 2]);
    }
}
