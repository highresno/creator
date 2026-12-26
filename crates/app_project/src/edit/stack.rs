//! Which layer lies in front on a track. Each keeps its place there whatever is done to it in time; only what he drops
//! on a track that shows no rows finds its place by time. Also what goes away under a clip that is laid over others, and
//! a track that becomes two.

use super::Edit;
use crate::{Comp, CompId, EditError, Fade, Layer, LayerId, Span, Thing, Track, TrackId};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a clip does with the others where it comes to lie on a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lands {
    /// They go away under it.
    Cuts,
    /// It lies in front of them.
    Over,
    /// Room was found for it, so nothing new lies under it.
    Beside,
}

/// Where a layer is put among the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Between {
    /// Two tracks: so many are under it, from the lowest.
    Tracks(usize),
    /// Two layers on a track: so many of them are under it.
    Layers(TrackId, usize),
}

/// A layer that has come to lie somewhere, and for a copy what it is a copy of.
pub type Laid = (LayerId, Option<LayerId>);

impl Comp {
    /// The layers on a track, the one at the back first.
    pub fn stack(&self, track: TrackId) -> Vec<&Arc<Layer>> {
        let mut on: Vec<_> = self.layers().filter(|l| l.track == track).collect();
        on.sort_by_key(|l| (l.place, l.span.start, l.id));
        on
    }
}

/// Do some of these lie over each other?
fn lie_over(layers: &[&Arc<Layer>]) -> bool {
    let mut spans: Vec<Span> = layers.iter().map(|l| l.span).collect();
    spans.sort_by_key(|s| s.start);
    let mut last = None;
    spans.into_iter().any(|s| {
        let over = last.is_some_and(|end| s.start < end);
        last = last.max(Some(s.end));
        over
    })
}

fn ids(layers: &[&Arc<Layer>]) -> Vec<LayerId> {
    layers.iter().map(|l| l.id).collect()
}

impl Edit<'_> {
    /// Changes clips in time while they lie over each other as before. `always` = also on these tracks where none does
    /// so now, because he sees their rows.
    pub fn keep_places<T>(
        &mut self,
        comp: CompId,
        always: &dyn Fn(TrackId) -> bool,
        change: impl FnOnce(&mut Self) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        let before = self.home(comp)?;
        let done = change(self)?;
        self.put_back_places(&before, always)?;
        Ok(done)
    }

    /// The same, after the change was made.
    pub fn put_back_places(&mut self, before: &Arc<Comp>, always: &dyn Fn(TrackId) -> bool) -> Result<(), EditError> {
        self.keep_crosses(before)?;
        let after = self.home(before.id)?;
        if Arc::ptr_eq(before, &after) {
            return Ok(());
        }
        for track in &after.tracks {
            let was = before.stack(track.id);
            if was.len() < 2 || !(always(track.id) || lie_over(&was)) {
                continue;
            }
            let now = ids(&after.stack(track.id));
            let mut order: Vec<_> = ids(&was).into_iter().filter(|l| now.contains(l)).collect();
            // What has come lies right in front of what it stands after.
            for (i, id) in now.iter().enumerate().filter(|(_, id)| !was.iter().any(|l| l.id == **id)) {
                let under = i.checked_sub(1).and_then(|i| now.get(i));
                let at = order.iter().position(|l| Some(l) == under).map_or(0, |i| i + 1);
                order.insert(at, *id);
            }
            if !(track.locked && order == now) {
                self.order_layers(&order)?;
            }
        }
        Ok(())
    }

    /// Gives all the layers of a track this order, the one at the back first. An order that follows from time alone is not
    /// stored: a project without layers over each other is the same as ever.
    pub(crate) fn order_layers(&mut self, order: &[LayerId]) -> Result<(), EditError> {
        let time = |id: &LayerId| self.project.layer(*id).map(|l| (l.span.start, l.id));
        let by_time = order.iter().map(time).is_sorted();
        for (id, place) in order.iter().zip(0..) {
            let place = if by_time { 0 } else { place };
            if self.project.layer(*id).is_some_and(|l| l.place != place) {
                self.layer(*id)?.place = place;
            }
        }
        Ok(())
    }

    /// These have just come to lie where they are; `before` = the comp before that. The first of them lies at the back.
    /// They never do anything to each other. What goes away is taken out as things look at `frame`.
    pub fn lay(
        &mut self,
        before: &Comp,
        laid: &[Laid],
        lands: &dyn Fn(TrackId) -> Lands,
        frame: Frame,
    ) -> Result<(), EditError> {
        let all: Vec<LayerId> = laid.iter().map(|(l, _)| *l).collect();
        let tracks: BTreeSet<TrackId> = all.iter().filter_map(|l| self.project.layer(*l)).map(|l| l.track).collect();
        for track in tracks {
            let how = lands(track);
            if how == Lands::Cuts {
                self.cut_away(before.id, track, &all, frame)?;
            }
            let home = self.home(before.id)?;
            let on = ids(&home.stack(track));
            let mut order: Vec<LayerId> = if how == Lands::Cuts {
                on.iter().copied().filter(|l| !all.contains(l)).collect()
            } else {
                ids(&before.stack(track)).into_iter().filter(|l| on.contains(l)).collect()
            };
            for (id, of) in laid.iter().filter(|(l, _)| on.contains(l)) {
                if order.contains(id) {
                    continue;
                }
                let own = of.and_then(|of| order.iter().position(|l| *l == of)).map(|i| i + 1);
                let at = match how {
                    Lands::Over => own.unwrap_or(order.len()),
                    Lands::Cuts | Lands::Beside => by_time(&home, &order, *id, &all),
                };
                order.insert(at, *id);
            }
            if how == Lands::Cuts && !lie_over(&home.stack(track)) {
                order.sort_by_key(|l| home.layer(*l).map(|l| (l.span.start, l.id)));
            }
            self.order_layers(&order)?;
        }
        self.keep_crosses(before)
    }

    /// Takes a layer to another track, where nothing is in its way.
    pub fn to_track(&mut self, layer: LayerId, track: TrackId) -> Result<(), EditError> {
        self.layer(layer)?.track = track;
        let comp = self.home_comp(Thing::Layer(layer))?;
        self.place_new(comp, layer)
    }

    /// A new layer lies in front of those that begin before it.
    pub(super) fn place_new(&mut self, comp: CompId, id: LayerId) -> Result<(), EditError> {
        let home = self.home(comp)?;
        let Some(track) = home.layer(id).map(|l| l.track) else { return Ok(()) };
        let mut order = ids(&home.stack(track));
        order.retain(|l| *l != id);
        order.insert(by_time(&home, &order, id, &[]), id);
        self.order_layers(&order)
    }

    /// Takes the time of these away from all others on the track: a clip in the way is cut off, cut in two or gone. Two that
    /// meet where the later one fades in go over into each other for as long as that fade is.
    fn cut_away(&mut self, comp: CompId, track: TrackId, these: &[LayerId], frame: Frame) -> Result<(), EditError> {
        let home = self.home(comp)?;
        let on = these.iter().filter_map(|l| home.layer(*l)).filter(|l| l.track == track);
        let over: Vec<_> = on.map(|l| (l.span, l.span.start + l.fades_now().start.long)).collect();
        self.keep_places(comp, &|_| false, |e| {
            for (span, whole) in over {
                let home = e.home(comp)?;
                let mut gone = Vec::new();
                for layer in home.stack(track).into_iter().filter(|l| !these.contains(&l.id) && l.span.overlaps(span)) {
                    match (layer.span.start < span.start, span.end < layer.span.end) {
                        (false, false) => gone.push(Thing::Layer(layer.id)),
                        (false, true) => {
                            let long = layer.fades_now().start.long;
                            e.trim_start(layer.id, layer.span.start.max(span.end - long))?;
                        }
                        (true, false) => {
                            e.trim_end(layer.id, layer.span.end.min(whole))?;
                            e.layer(layer.id)?.fades.finish = Fade::default();
                        }
                        (true, true) => {
                            e.split_layer(layer.id, span.end)?;
                            e.trim_end(layer.id, whole)?;
                        }
                    }
                }
                e.remove(&gone, frame)?;
            }
            Ok(())
        })
    }

    /// Puts layers between two rows. On a track where one of them would cover others it makes the track two, with these
    /// on a track of their own between, so that every cut stays in sight when no rows are shown.
    pub fn put_between(&mut self, comp: CompId, layers: &[LayerId], to: Between) -> Result<(), EditError> {
        let before = self.home(comp)?;
        let moved: Vec<_> = before.draw_order().into_iter().filter(|l| layers.contains(&l.id)).cloned().collect();
        let ids_moved: Vec<LayerId> = moved.iter().map(|l| l.id).collect();
        let Some(first) = moved.first() else { return Ok(()) };
        // All that is on a track takes the track itself along, with its name and its colour.
        let whole = before.stack(first.track).len() == moved.len() && moved.iter().all(|l| l.track == first.track);
        let index = |track: TrackId| before.tracks.iter().position(|t| t.id == track);
        let (at, upper) = match to {
            Between::Tracks(at) => (at.min(before.tracks.len()), Vec::new()),
            Between::Layers(track, under) => {
                let n = index(track).ok_or(EditError::Missing("the track"))?;
                let on = before.stack(track);
                // Counted without those that move.
                let under = on.iter().take(under).filter(|l| !ids_moved.contains(&l.id)).count();
                let rest: Vec<_> = on.into_iter().filter(|l| !ids_moved.contains(&l.id)).collect();
                let comes = |l: &&Arc<Layer>| l.track != track;
                let covers = moved.iter().filter(comes).any(|l| rest.iter().any(|r| r.span.overlaps(l.span)));
                let is_track = whole && moved.len() > 1 && first.track != track;
                if !covers && !is_track {
                    let mut order = ids(&rest);
                    order.splice(under..under, ids_moved.iter().copied());
                    for layer in &ids_moved {
                        self.layer(*layer)?.track = track;
                    }
                    self.order_layers(&order)?;
                    return self.drop_emptied(&before);
                }
                let upper: Vec<LayerId> = rest.iter().skip(under).map(|l| l.id).collect();
                let is_under_all = upper.len() == rest.len();
                (if is_under_all { n } else { n + 1 }, if is_under_all { Vec::new() } else { upper })
            }
        };
        let under = at.checked_sub(1).and_then(|i| before.tracks.get(i)).map(|t| t.id);
        let own = if whole {
            let tracks = &mut self.comp(comp)?.tracks;
            let from = tracks.iter().position(|t| t.id == first.track).ok_or(EditError::Missing("the track"))?;
            let track = tracks.remove(from);
            let at = if from < at { at - 1 } else { at };
            tracks.insert(at.min(tracks.len()), track);
            first.track
        } else {
            let own = self.track_over(comp, under)?;
            for layer in &ids_moved {
                self.layer(*layer)?.track = own;
            }
            self.order_layers(&ids_moved)?;
            own
        };
        if !upper.is_empty() {
            self.lift(comp, &upper, own)?;
        }
        self.drop_emptied(&before)
    }

    /// The upper part of a track goes to a track of its own right over `over`, with the look and the switches it had.
    pub(super) fn lift(&mut self, comp: CompId, upper: &[LayerId], over: TrackId) -> Result<(), EditError> {
        let from = upper.first().and_then(|l| self.project.layer(*l)).map(|l| l.track);
        let from = from.and_then(|t| self.project.comp(comp)?.track(t)).cloned();
        let Some(Track { muted, color, .. }) = from else { return Ok(()) };
        let new = self.add_track(comp, Some(over))?;
        let track = self.track(new)?;
        (track.muted, track.color) = (muted, color);
        for layer in upper {
            self.layer(*layer)?.track = new;
        }
        self.order_layers(upper)
    }

    /// A new track right over this one, or under them all.
    fn track_over(&mut self, comp: CompId, under: Option<TrackId>) -> Result<TrackId, EditError> {
        let new = self.add_track(comp, under)?;
        if under.is_none() {
            let tracks = &mut self.comp(comp)?.tracks;
            tracks.rotate_right(1);
        }
        Ok(new)
    }

    /// Tracks that something was taken from and that are empty now, unless he has given them something of their own.
    fn drop_emptied(&mut self, before: &Comp) -> Result<(), EditError> {
        let home = self.home(before.id)?;
        let is_plain = |t: &&Track| t.name.is_none() && t.color.is_none() && !t.locked && !t.muted;
        let emptied = |t: &&Track| !before.stack(t.id).is_empty() && home.stack(t.id).is_empty();
        let empty: Vec<_> = home.tracks.iter().filter(is_plain).filter(emptied).map(|t| Thing::Track(t.id)).collect();
        self.remove(&empty, Frame(0))
    }

    fn home(&self, comp: CompId) -> Result<Arc<Comp>, EditError> {
        self.project.comp(comp).cloned().ok_or(EditError::Missing("the comp"))
    }
}

/// In front of those that begin before it, and of those that came with it and lie under it.
fn by_time(home: &Comp, order: &[LayerId], id: LayerId, with: &[LayerId]) -> usize {
    let Some(own) = home.layer(id).map(|l| l.span) else { return order.len() };
    let under = |l: &LayerId| {
        let span = home.layer(*l).map(|l| l.span);
        span.is_some_and(|s| s.start <= own.start || with.contains(l) && s.overlaps(own))
    };
    order.iter().rposition(under).map_or(0, |i| i + 1)
}
