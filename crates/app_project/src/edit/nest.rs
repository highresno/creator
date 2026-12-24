use super::Edit;
use crate::refs::Refs;
use crate::{CompId, EditError, Home, Layer, LayerId, LayerKind, Mask, MaskId, Name, ParamSet, Span, Thing};
use crate::{Project, Track, TrackId, Value};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

impl Edit<'_> {
    /// Pre-compose: the layers become a comp of their own, and one layer that shows it takes their place. Everything on
    /// them goes along, and the picture stays the same. The new comp is as long as the layers.
    pub fn nest_layers(
        &mut self,
        layers: &[LayerId],
        name: Name,
        frame: Frame,
    ) -> Result<(CompId, LayerId), EditError> {
        let gone = EditError::Missing("the layer");
        let first = layers.first().ok_or(gone.clone())?;
        let from = self.home_comp(Thing::Layer(*first))?;
        let picked: BTreeSet<LayerId> = layers.iter().copied().collect();
        let (cameras, only_for_them) = self.cameras_for(from, &picked, frame)?;
        let moving: BTreeSet<LayerId> = picked.iter().copied().chain(cameras).collect();
        self.cut_parents(from, &moving, frame)?;
        let home = Arc::clone(self.project.comp(from).ok_or(EditError::Missing("the comp"))?);
        let order: Vec<_> = home.draw_order().into_iter().filter(|l| moving.contains(&l.id)).cloned().collect();
        if order.len() != moving.len() {
            return Err(gone);
        }
        let shown: Vec<_> = order.iter().filter(|l| picked.contains(&l.id)).cloned().collect();
        let start = shown.iter().map(|l| l.span.start).min().ok_or(gone.clone())?;
        let end = shown.iter().map(|l| l.span.end).max().ok_or(gone.clone())?;
        // Code, nodes and values that follow something outside count in frames of the comp: then the numbers stay.
        let masks = self.masks_going(from, &moving)?;
        let of_masks = home.masks().filter(|m| masks.contains_key(&m.id));
        let sets = of_masks.flat_map(|m| std::iter::once(&m.params).chain(m.items.all().map(|(_, i)| &i.params)));
        let mut sets = order.iter().flat_map(|l| l.param_sets()).chain(sets);
        let counts = sets.any(|p| counts_frames(self.project, p, &moving)) || followed(self.project, &moving);
        let by = if counts { Frame(0) } else { Frame(0) - start };
        let comp = self.add_comp(name, home.size, home.fps, Frame(1));
        let tracks = self.tracks_like(comp, &home.tracks, &order)?;
        {
            let new = self.comp(comp)?;
            (new.range, new.color_view) = (Span { start, end }.moved(by), home.color_view);
        }
        let new_mask = |id| masks.get(&id).copied();
        for old in &order {
            let mut layer = Layer::clone(old);
            let old_home = self.comp(from)?;
            old_home.layers.remove(&old.id);
            old_home.groups.iter_mut().for_each(|g| g.layers.retain(|l| *l != old.id));
            layer.track = tracks.get(&old.track).copied().ok_or(gone.clone())?;
            layer.param_sets_mut().for_each(|p| only_inside(p, &moving, &new_mask));
            self.comp(comp)?.layers.insert(layer.id, Arc::new(layer));
            self.file(old.id, Home::Comp(comp));
            self.move_layer(old.id, by)?;
        }
        for (old, new) in &masks {
            self.move_mask(from, comp, (*old, *new), by, &moving)?;
        }
        self.free_the_rest(from, &moving)?;
        self.comp(from)?.tracks.retain(|t| !only_for_them.contains(&t.id));
        let track = self.place_for(from, &home, &shown, Span { start, end })?;
        let layer = self.add_layer(from, track, Span { start, end }, LayerKind::Comp { comp }, Name::Source)?;
        if let [alone] = &*shown {
            // It mixes with what is below the comp now.
            let normal = self.project.layer(layer).and_then(|l| l.params.get("blend")).cloned();
            let blend = alone.params.get("blend").filter(|p| p.keys.is_empty() && p.drivers.is_empty()).cloned();
            if let (Some(normal), Some(blend)) = (normal, blend.filter(|b| b.expression.is_none())) {
                self.layer(layer)?.params.insert("blend", blend);
                self.layer(alone.id)?.params.insert("blend", normal);
            }
        }
        Ok((comp, layer))
    }

    /// No parent across the border. Everything stays where it is.
    fn cut_parents(&mut self, comp: CompId, moving: &BTreeSet<LayerId>, frame: Frame) -> Result<(), EditError> {
        let all: Vec<_> = self.project.comp(comp).into_iter().flat_map(|c| c.layers()).cloned().collect();
        for layer in all {
            if layer.parent.is_some_and(|p| moving.contains(&p) != moving.contains(&layer.id)) {
                self.set_parent(layer.id, None, frame)?;
                self.freed.insert(layer.id);
            }
        }
        Ok(())
    }

    /// The tracks of the layers, in their order, with their names and colours.
    fn tracks_like(
        &mut self,
        comp: CompId,
        tracks: &[Track],
        layers: &[Arc<Layer>],
    ) -> Result<BTreeMap<TrackId, TrackId>, EditError> {
        let used = tracks.iter().filter(|t| layers.iter().any(|l| l.track == t.id));
        let mut out = BTreeMap::new();
        let mut below = self.project.comp(comp).and_then(|c| c.tracks.first()).map(|t| t.id);
        for (i, old) in used.enumerate() {
            let id = if i == 0 { below } else { Some(self.add_track(comp, below)?) };
            let id = id.ok_or(EditError::Missing("the track"))?;
            *self.track(id)? = Track { id, ..old.clone() };
            out.insert(old.id, id);
            below = Some(id);
        }
        Ok(out)
    }

    /// The masks that go along, and the id each gets: those the layers use, and those that follow them. One that is also
    /// used by a layer that stays is there twice after this.
    fn masks_going(&mut self, comp: CompId, moving: &BTreeSet<LayerId>) -> Result<BTreeMap<MaskId, MaskId>, EditError> {
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let used = |id: MaskId, by_moving: bool| {
            let layers = home.layers().filter(|l| moving.contains(&l.id) == by_moving);
            layers.into_iter().any(|l| l.points_at(|t| t == Thing::Mask(id)))
        };
        let mut out = BTreeMap::new();
        for mask in home.masks() {
            let stays = used(mask.id, false);
            if used(mask.id, true) || (!stays && mask.follows.is_some_and(|l| moving.contains(&l))) {
                out.insert(mask.id, if stays { self.new_id() } else { mask.id });
            }
        }
        Ok(out)
    }

    fn move_mask(
        &mut self,
        from: CompId,
        to: CompId,
        (old, new): (MaskId, MaskId),
        by: Frame,
        moving: &BTreeSet<LayerId>,
    ) -> Result<(), EditError> {
        let missing = EditError::Missing("the mask");
        let home = self.comp(from)?;
        let there = if old == new { home.masks.remove(&old) } else { home.masks.get(&old).cloned() };
        let mut mask = Mask::clone(&*there.ok_or(missing)?);
        if old != new {
            mask.id = new;
            let mut ids = BTreeMap::new();
            self.renew(&mut mask.params, &mut mask.items, &mut ids);
            mask.change_refs(&|t| Some(ids.get(&t).copied().unwrap_or(t)));
            self.file_items(&mask.items, Thing::Mask(new));
        }
        mask.follows = mask.follows.filter(|l| moving.contains(l));
        let sets = std::iter::once(&mut mask.params).chain(mask.items.all_mut().map(|(_, i)| &mut i.params));
        for params in sets {
            only_inside(params, moving, &|_| None);
            params.iter_mut().for_each(|(_, p)| p.keys.iter_mut().for_each(|k| k.frame = k.frame + by));
        }
        self.comp(to)?.masks.insert(new, Arc::new(mask));
        self.file(new, Home::Comp(to));
        Ok(())
    }

    /// What stays no longer uses a layer that went.
    fn free_the_rest(&mut self, comp: CompId, moving: &BTreeSet<LayerId>) -> Result<(), EditError> {
        let home = Arc::clone(self.project.comp(comp).ok_or(EditError::Missing("the comp"))?);
        let went = |t| matches!(t, Thing::Layer(l) if moving.contains(&l));
        for layer in home.layers().filter(|l| l.points_at(went)) {
            self.layer(layer.id)?.param_sets_mut().for_each(|p| only_outside(p, moving));
            self.freed.insert(layer.id);
        }
        for mask in home.masks().filter(|m| m.points_at(went)) {
            let mask = self.mask(mask.id)?;
            mask.follows = mask.follows.filter(|l| !moving.contains(l));
            only_outside(&mut mask.params, moving);
            mask.items.all_mut().for_each(|(_, i)| only_outside(&mut i.params, moving));
        }
        Ok(())
    }

    /// The track of the topmost that was seen, or a new one right above it.
    fn place_for(
        &mut self,
        comp: CompId,
        before: &crate::Comp,
        layers: &[Arc<Layer>],
        span: Span,
    ) -> Result<TrackId, EditError> {
        let seen = layers.iter().rev().find(|l| !before.is_muted(l));
        let top = seen.or(layers.last()).ok_or(EditError::Missing("the layer"))?.track;
        let free = self.project.comp(comp).is_some_and(|c| c.is_free(top, span, None));
        if free { Ok(top) } else { self.add_track(comp, Some(top)) }
    }
}

fn is_inside(project: &Project, thing: Thing, moving: &BTreeSet<LayerId>) -> bool {
    match thing {
        Thing::Item(id) => project.holder(id).is_some_and(|h| h != thing && is_inside(project, h, moving)),
        Thing::Layer(l) => moving.contains(&l),
        _ => false,
    }
}

/// Does anything here count in the comp's own frames, or follow something that stays?
fn counts_frames(project: &Project, params: &ParamSet, moving: &BTreeSet<LayerId>) -> bool {
    params.iter().any(|(_, p)| {
        p.expression.is_some()
            || p.drivers.iter().any(|d| !is_inside(project, d.source.owner, moving))
            || matches!(p.base, Value::Ref(Some(Thing::Graph(_))))
    })
}

/// Does something that stays follow one of them?
fn followed(project: &Project, moving: &BTreeSet<LayerId>) -> bool {
    let stays = |h: &Thing| !matches!(h, Thing::Layer(l) if moving.contains(l));
    project.holders().into_iter().filter(stays).any(|h| project.points_at(h, |t| is_inside(project, t, moving)))
}

/// A layer or mask is chosen among those in the same comp. A value that follows one, or code that names one, may reach
/// further and is left alone.
fn only_inside(params: &mut ParamSet, moving: &BTreeSet<LayerId>, mask: &dyn Fn(MaskId) -> Option<MaskId>) {
    change_values(params, &|thing| match thing {
        Thing::Layer(l) => moving.contains(&l).then_some(thing),
        Thing::Mask(m) => mask(m).map(Thing::Mask),
        _ => Some(thing),
    });
}

fn only_outside(params: &mut ParamSet, moving: &BTreeSet<LayerId>) {
    change_values(params, &|thing| match thing {
        Thing::Layer(l) if moving.contains(&l) => None,
        _ => Some(thing),
    });
}

fn change_values(params: &mut ParamSet, to: crate::refs::Change<'_>) {
    for (_, prop) in params.iter_mut() {
        prop.base.change_refs(to);
        prop.keys.iter_mut().for_each(|k| k.value.change_refs(to));
    }
}
