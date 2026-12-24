//! Pictures that come into a graph from outside: other layers, files, and what goes into the effect at another moment.

use super::kept::Exact;
use super::{Level, Made, Walk, is_adjustment, key_of};
use crate::compose::Board;
use crate::films::Ask;
use crate::passes::{Onto, shader};
use crate::stack::Around;
use app_geom::Mat3;
use app_project::graph::{IN, Spot};
use app_project::{Layer, Moment, ParamKey, Thing, Value};
use std::cell::RefCell;

/// How large something is shown in a room of this size.
pub(super) fn fitted(own: [f64; 2], [w, h]: [f64; 2], how: &str) -> [f64; 2] {
    let [across, down] = [w / own[0].max(1.0), h / own[1].max(1.0)];
    match how {
        "stretch" => [w, h],
        "fill" => own.map(|n| n * across.max(down)),
        "original" => own,
        _ => own.map(|n| n * across.min(down)),
    }
}

impl Walk<'_, '_> {
    /// What a picker of the effect or of a node points at. Pickers have no keyframes.
    pub(super) fn pointed(&self, owner: app_project::ItemId, key: &str) -> Option<Thing> {
        match self.project().params(Thing::Item(owner))?.get(key).map(|p| &p.base) {
            Some(Value::Ref(thing)) => *thing,
            _ => None,
        }
    }

    /// Another layer: as it lies in the comp, or its own picture as it comes. Always at the moment of the comp, whatever
    /// a Time Offset says.
    pub(super) fn layer_input(&self, key: &ParamKey) -> Option<Made> {
        let Some(Thing::Layer(id)) = self.pointed(self.site.user.id, key.as_str()) else { return None };
        let input = self.project().graph(self.flat.root())?.input(key.as_str())?;
        let layer = self.project().layer(id)?;
        let is_here = self.project().comp_of(Thing::Layer(id)).is_some_and(|c| c.id == self.site.now.comp);
        if !is_here || id == self.site.id || !layer.span.holds(self.site.now.frame) {
            return None;
        }
        if input.from_source { self.source_of(layer) } else { self.layer_in_comp(layer) }
    }

    fn layer_in_comp(&self, layer: &Layer) -> Option<Made> {
        let frame = self.layer_frame();
        let from_comp = self.site.around.to_comp.inverse()?;
        let onto = Mat3::scaled([frame.detail; 2]).after(&Mat3::moved(frame.origin.map(|n| -n))).after(&from_comp);
        let mut stage = self.stage.borrow_mut();
        let target = stage.passes.room(frame.size);
        stage.passes.clear(&target);
        stage.alone(layer, self.site.now, Board { target: &target, from_comp: onto });
        let key = key_of(&("layer", stage.graphs.new_id()));
        Some(Made { picture: frame.holding(target), key })
    }

    fn source_of(&self, layer: &Layer) -> Option<Made> {
        let mut stage = self.stage.borrow_mut();
        let (picture, _) = stage.plain(layer, self.site.now, self.incoming.picture.detail)?;
        let key = stage.graphs.id_of(&picture);
        Some(Made { picture, key })
    }

    /// Everything before the node as it is some frames earlier or later.
    pub(super) fn offset(&self, spot: &Spot) -> Option<Made> {
        let by = self.numbers.number(spot, "time_offset", self).round();
        if by == 0.0 {
            return self.into(spot, IN);
        }
        let source = self.flat.into(spot, &spot.socket(IN))?;
        let now = self.numbers.moment();
        let moment = Moment { frame: now.frame + by, ..now };
        let incoming = self.incoming_at(moment)?;
        // In a repeat it is still the same round, but nothing that was drawn for this moment counts.
        let same = |l: &Level| Level { start: l.start.clone(), lines: l.lines.clone(), ..Level::default() };
        let levels = RefCell::new(self.levels.borrow().iter().map(same).collect());
        let numbers = self.numbers.at(moment);
        let there = Walk { incoming, levels, numbers, site: self.site, busy: RefCell::default(), ..*self };
        there.picture(&source)
    }

    /// The layer itself at another moment, through the effects before this one. What lies below an adjustment layer
    /// stays as it is.
    fn incoming_at(&self, moment: Moment) -> Option<Made> {
        let Some(layer) = self.site.layer.filter(|l| !is_adjustment(Some(*l))) else {
            return Some(self.incoming.clone());
        };
        let mut stage = self.stage.borrow_mut();
        let (start, area) = stage.plain(layer, moment, self.incoming.picture.detail)?;
        let picture = stage.effects(
            layer,
            moment,
            start,
            Around { area, seen: None, ..self.site.around },
            Some(self.site.user.id),
        );
        let key = stage.graphs.id_of(&picture);
        Some(Made { picture, key })
    }

    /// A file from Media, laid in the middle of the layer. A film begins with the layer.
    pub(super) fn media(&self, spot: &Spot) -> Option<Made> {
        let Some(Thing::Media(id)) = self.pointed(spot.node, "media") else { return None };
        let item = self.project().media_item(id)?;
        let fps = self.project().comp(self.site.now.comp)?.fps.per_second();
        let number = |key| self.numbers.number(spot, key, self);
        let speed = number("media_speed") / 100.0;
        let played = (self.numbers.moment().frame - self.site.begins) / fps * speed;
        let (mut seconds, length) = (number("media_start") + played, item.facts.seconds);
        if self.numbers.is_on(spot, "media_loop", self) && length > 0.0 {
            seconds = seconds.rem_euclid(length);
        }
        let frame = self.layer_frame();
        let [left, top, right, bottom] = self.site.around.area;
        let ([w, h], own) = ([right - left, bottom - top], item.facts.size.map(f64::from));
        let shown = fitted(own, [w, h], &self.numbers.choice(spot, "media_fit", self));
        let detail = (shown[0] / own[0].max(1.0)).min(1.0) * frame.detail;
        let ask = Ask { layer: self.site.id, item, seconds, step: speed / fps, detail };
        let (film, film_id) = {
            let mut stage = self.stage.borrow_mut();
            let stage = &mut **stage;
            let film = stage.films.picture(stage.passes, stage.sources.media.as_ref(), &ask)?;
            let id = stage.graphs.id_of(&film);
            (film, id)
        };
        let corner = [left + (w - shown[0]) / 2.0, top + (h - shown[1]) / 2.0];
        let place = frame.place_of([corner[0], corner[1], corner[0] + shown[0], corner[1] + shown[1]]);
        let key = key_of(&("media", film_id, Exact(&place), &frame));
        self.keep(key, |stage| {
            let texture = stage.passes.room(frame.size);
            stage.passes.draw(shader!("node_media"), &[place], &[&film.texture], Onto::Nothing, &texture);
            Some(frame.holding(texture))
        })
    }
}
