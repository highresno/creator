use super::Edit;
use crate::refs::Refs;
use crate::{Address, Comp, EditError, Key, Project, Prop, Thing, Track};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Edit<'_> {
    /// Takes things away, with all that is in them. What pointed at them is set free first: a value that followed one
    /// keeps looking the way it did, a child stays where it is at `frame`, a mask goes on moving, a mask field becomes empty.
    /// Media and comps that a layer shows can not go before the layer does.
    pub fn remove(&mut self, things: &[Thing], frame: Frame) -> Result<(), EditError> {
        let mut going: BTreeSet<Thing> = things.iter().copied().collect();
        for thing in things {
            going.extend(self.project.inside(*thing));
        }
        self.set_free(&going, frame)?;
        self.empty_bins(&going)?;
        let things = without_those_inside(self.project, things, &going);
        for thing in &things {
            self.take_out(*thing)?;
        }
        let homes = Arc::make_mut(&mut self.project.homes);
        for thing in &going {
            homes.remove(&thing.number());
        }
        Ok(())
    }

    /// The topmost clip of a comp was moved down or went away: the empty tracks that are left above it go too, up to one
    /// that he has given a name, a colour or a switch. The lowest track always stays.
    pub(crate) fn drop_empty_tracks(&mut self, before: &Project) -> Result<bool, EditError> {
        let top = |comp: &Comp| {
            let used: BTreeSet<_> = comp.layers().map(|l| l.track).collect();
            comp.tracks.iter().rposition(|t| used.contains(&t.id))
        };
        let mut empty = Vec::new();
        for (now, was) in self.project.comps().filter_map(|c| Some((c, before.comp(c.id)?))) {
            if Arc::ptr_eq(now, was) || top(now) >= top(was) {
                continue;
            }
            let above = now.tracks.iter().skip(top(now).map_or(1, |at| at + 1)).rev();
            let is_plain = |t: &&Track| t.name.is_none() && t.color.is_none() && !t.locked && !t.muted;
            empty.extend(above.take_while(is_plain).map(|t| Thing::Track(t.id)));
        }
        self.remove(&empty, Frame(0))?;
        Ok(!empty.is_empty())
    }

    fn take_out(&mut self, thing: Thing) -> Result<(), EditError> {
        let gone = match thing {
            Thing::Comp(id) => self.project.comps.remove(&id).is_some(),
            Thing::Media(id) => self.project.media.remove(&id).is_some(),
            Thing::Graph(id) => self.project.graphs.remove(&id).is_some(),
            Thing::Bin(id) => self.project.bins.remove(&id).is_some(),
            Thing::SmartBin(id) => self.project.smart_bins.remove(&id).is_some(),
            Thing::Layer(id) => {
                let comp = self.home_comp(thing)?;
                let comp = self.comp(comp)?;
                comp.groups.iter_mut().for_each(|g| g.layers.retain(|l| *l != id));
                comp.layers.remove(&id).is_some()
            }
            Thing::Mask(id) => {
                let comp = self.home_comp(thing)?;
                self.comp(comp)?.masks.remove(&id).is_some()
            }
            Thing::Track(id) => {
                let comp = self.home_comp(thing)?;
                let tracks = &mut self.comp(comp)?.tracks;
                let before = tracks.len();
                tracks.retain(|t| t.id != id);
                tracks.len() < before
            }
            Thing::Marker(id) => {
                let markers = self.markers(self.marker_owner(id)?)?;
                let before = markers.len();
                markers.retain(|m| m.id != id);
                markers.len() < before
            }
            Thing::Group(id) => {
                let comp = self.home_comp(thing)?;
                let groups = &mut self.comp(comp)?.groups;
                let before = groups.len();
                groups.retain(|g| g.id != id);
                groups.len() < before
            }
            Thing::Item(id) => {
                let holder = self.project.holder(id).ok_or(EditError::Missing("the part"))?;
                self.items(holder)?.remove(id).is_some()
            }
        };
        if gone { Ok(()) } else { Err(EditError::Missing("the thing to remove")) }
    }

    fn set_free(&mut self, going: &BTreeSet<Thing>, frame: Frame) -> Result<(), EditError> {
        let points = |thing| going.contains(&thing);
        let stays = |thing: Thing| (!going.contains(&thing)).then_some(thing);
        let before = self.project.clone();
        for holder in before.holders().into_iter().filter(|h| !going.contains(h)) {
            if !before.points_at(holder, points) {
                continue;
            }
            if let Thing::Layer(id) = holder {
                let parent = before.layer(id).and_then(|l| l.parent);
                if parent.is_some_and(|p| points(Thing::Layer(p))) {
                    self.set_parent(id, None, frame)?;
                }
                self.freed.insert(id);
            }
            if let Thing::Mask(id) = holder
                && before.mask(id).and_then(|m| m.follows).is_some_and(|l| points(Thing::Layer(l)))
            {
                let loose = self.loose_mask(id, frame)?;
                *self.mask(id)? = loose;
            }
            for owner in before.owners_in(holder).into_iter().filter(|o| !going.contains(o)) {
                for (key, prop) in before.params(owner).into_iter().flat_map(|p| p.iter()) {
                    if prop.drivers.iter().any(|d| points(d.source.owner)) {
                        let at = Address { owner, param: key.clone() };
                        let kept = self.without_drivers(&before, &at, prop, frame);
                        *self.prop(&at)? = kept;
                    }
                }
            }
            match holder {
                Thing::Layer(id) => self.layer(id)?.change_refs(&stays),
                Thing::Mask(id) => self.mask(id)?.change_refs(&stays),
                Thing::Graph(id) => self.graph(id)?.change_refs(&stays),
                _ => {}
            }
        }
        Ok(())
    }

    /// The same movement without what it follows: a key wherever it or a source has one.
    pub(super) fn without_drivers(&mut self, before: &crate::Project, at: &Address, prop: &Prop, frame: Frame) -> Prop {
        // Its own code stays on it and runs after this.
        let mut plain = before.clone();
        if prop.expression.is_some()
            && let Ok(own) = Edit::new(&mut plain).prop(at)
        {
            own.expression = None;
        }
        let runner = self.runner.clone();
        let eval = runner.eval(&plain);
        let mut frames = BTreeSet::new();
        key_frames(before, at, before.fps_of(at.owner), &mut frames);
        let value = |f| eval.on_frame(at, f).unwrap_or_else(|| prop.keyed_value(frame.0 as f64));
        let shape = |f: Frame| prop.drivers.first().and_then(|d| before.prop(&d.source)?.key_at(f).cloned());
        let keys = frames.into_iter().map(|f| {
            let key = Key::new(self.new_id(), f, value(f));
            match shape(f).or_else(|| prop.key_at(f).cloned()) {
                Some(from) if from.value.numbers().len() == key.value.numbers().len() => {
                    Key { id: key.id, frame: f, value: key.value, ..from }
                }
                _ => key,
            }
        });
        Prop { base: value(frame), keys: keys.collect(), held: None, ..prop.clone() }
    }
}

/// Only the outermost of what is asked for is taken out: a bin in a bin, and a layer in a comp, go with it. (Bins are
/// filed beside each other, so those inside are named too.)
fn without_those_inside(project: &crate::Project, things: &[Thing], going: &BTreeSet<Thing>) -> Vec<Thing> {
    let inner: BTreeSet<Thing> =
        things.iter().flat_map(|t| project.inside(*t).into_iter().filter(move |i| i != t)).collect();
    let bins = going.iter().filter(|t| matches!(t, Thing::Bin(_)));
    let others = things.iter().filter(|t| !matches!(t, Thing::Bin(_)) && !inner.contains(t));
    others.chain(bins).copied().collect()
}

fn key_frames(project: &crate::Project, at: &Address, to: Option<app_time::Fps>, out: &mut BTreeSet<Frame>) {
    let (Some(prop), Some(own), Some(to)) = (project.prop(at), project.fps_of(at.owner), to) else { return };
    out.extend(prop.keys.iter().map(|k| own.convert(k.frame, to)));
    prop.drivers.iter().for_each(|d| key_frames(project, &d.source, Some(to), out));
}

impl crate::Project {
    /// Is it in the project?
    pub fn has(&self, thing: Thing) -> bool {
        match thing {
            Thing::Comp(id) => self.comp(id).is_some(),
            Thing::Media(id) => self.media_item(id).is_some(),
            Thing::Graph(id) => self.graph(id).is_some(),
            _ => self.homes.contains_key(&thing.number()),
        }
    }

    /// Everything that has a list of parts: layers, masks and graphs.
    pub(crate) fn holders(&self) -> Vec<Thing> {
        let in_comps = self
            .comps
            .values()
            .flat_map(|c| c.layers.keys().map(|l| Thing::Layer(*l)).chain(c.masks.keys().map(|m| Thing::Mask(*m))));
        in_comps.chain(self.graphs.keys().map(|g| Thing::Graph(*g))).collect()
    }

    /// The holder itself and its parts: everything on it that can own a value.
    pub(crate) fn owners_in(&self, holder: Thing) -> Vec<Thing> {
        let parts = self.items(holder).into_iter().flat_map(|i| i.all()).map(|(_, i)| Thing::Item(i.id));
        std::iter::once(holder).chain(parts).collect()
    }

    /// Whatever goes with a thing when it goes.
    pub(crate) fn inside(&self, thing: Thing) -> Vec<Thing> {
        match thing {
            Thing::Layer(id) => {
                let markers = self.layer(id).into_iter().flat_map(|l| &l.markers).map(|m| Thing::Marker(m.id));
                self.owners_in(thing).into_iter().chain(markers).collect()
            }
            Thing::Mask(_) | Thing::Graph(_) => self.owners_in(thing),
            Thing::Comp(id) => {
                let Some(comp) = self.comp(id) else { return Vec::new() };
                let tracks = comp.tracks.iter().map(|t| Thing::Track(t.id));
                let markers = comp.markers.iter().map(|m| Thing::Marker(m.id));
                let groups = comp.groups.iter().map(|g| Thing::Group(g.id));
                let layers = comp.layers.keys().flat_map(|l| self.inside(Thing::Layer(*l)));
                let masks = comp.masks.keys().flat_map(|m| self.owners_in(Thing::Mask(*m)));
                tracks.chain(markers).chain(groups).chain(layers).chain(masks).collect()
            }
            Thing::Bin(id) => {
                let inside = self.bins().filter(|b| b.id != id && self.is_in_bin(b.id, id));
                inside.map(|b| Thing::Bin(b.id)).collect()
            }
            Thing::Track(_)
            | Thing::Item(_)
            | Thing::Media(_)
            | Thing::SmartBin(_)
            | Thing::Marker(_)
            | Thing::Group(_) => Vec::new(),
        }
    }

    pub(crate) fn points_at(&self, holder: Thing, wanted: impl Fn(Thing) -> bool) -> bool {
        match holder {
            Thing::Layer(id) => self.layer(id).is_some_and(|l| l.points_at(wanted)),
            Thing::Mask(id) => self.mask(id).is_some_and(|m| m.points_at(wanted)),
            Thing::Graph(id) => self.graph(id).is_some_and(|g| g.points_at(wanted)),
            _ => false,
        }
    }
}
