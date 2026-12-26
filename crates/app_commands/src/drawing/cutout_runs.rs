//! What is done with a cutout that is there: worked out again from the playhead one way, locked, and gone through from
//! mark to mark. The same on every picked layer that has one.

use super::cutout::{FROZEN, HINTS, hints_of, is_frozen};
use super::kinds::place_of_strokes;
use crate::needs::when;
use crate::{App, Need, Reason};
use app_paint::drawing_at;
use app_project::content::{BrushStroke, HintStroke, HintWay, Hints};
use app_project::{Address, EditError, Family, Item, ItemId, Layer, LayerId, LayerKind, MediaItem, Thing, Value};
use app_time::Frame;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Fainter than this, what he painted by hand does not count where it is followed from.
const COUNTS: f64 = 0.5;
/// A clip that nearly stands still shows one frame of its film for very long.
const MOST_LOOKED: usize = 1000;

/// A frame of the comp where something begins in a cutout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutoutMark {
    /// Between two frames where the film has another rate.
    pub at: f64,
    /// He has painted there. Else it was only worked out again from there.
    pub is_painted: bool,
}

impl App {
    /// The effect on the layer he works on that has this part in its mask.
    pub(super) fn effect_with(&self, part: ItemId) -> Option<ItemId> {
        let (project, layer) = (self.store.project(), self.open_layer()?);
        let Some(Thing::Mask(mask)) = project.holder(part) else { return None };
        let effects = project.items(Thing::Layer(layer))?.of(Family::Effect);
        let has_it = |e: &&Item| self.mask_of(e.id) == Some(mask);
        let picked = effects.iter().filter(|e| self.session.parts.contains(&e.id)).find(has_it);
        picked.or(effects.iter().find(has_it)).map(|e| e.id)
    }

    /// The one on each layer an action is for, each once.
    fn cutouts_at_hand(&self) -> Vec<ItemId> {
        let on = |layer: LayerId| {
            if Some(layer) == self.open_layer() {
                return self.cutout_at_hand();
            }
            let effects = self.store.project().items(Thing::Layer(layer))?.of(Family::Effect);
            let picked = effects.iter().find(|e| self.session.parts.contains(&e.id));
            self.cutout_on(layer, picked.and_then(|e| self.mask_of(e.id)))
        };
        let mut seen = BTreeSet::new();
        let all = self.targets().into_iter().filter_map(on).map(|i| i.id);
        all.filter(|id| seen.insert(*id)).collect()
    }

    fn some_cutout(&self) -> Result<Vec<ItemId>, Reason> {
        Need::Targets.check(self)?;
        let all = self.cutouts_at_hand();
        when(!all.is_empty(), "no_cutout")?;
        Ok(all)
    }

    pub fn is_cutout_locked(&self, cutout: ItemId) -> bool {
        self.store.project().item(cutout).is_some_and(is_frozen)
    }

    fn to_lock(&self, locked: bool) -> Result<Vec<ItemId>, Reason> {
        let all = self.some_cutout()?.into_iter().filter(|id| self.is_cutout_locked(*id) != locked);
        let all: Vec<_> = all.collect();
        when(!all.is_empty(), if locked { "cutout_frozen" } else { "cutout_open" })?;
        Ok(all)
    }

    pub(crate) fn can_lock_cutouts(&self, locked: bool) -> Result<(), Reason> {
        self.to_lock(locked).map(|_| ())
    }

    pub(crate) fn lock_cutouts(&mut self, locked: bool) -> Result<(), EditError> {
        let all = self.to_lock(locked).unwrap_or_default();
        self.set_locked(&all, locked)
    }

    /// The padlock on the row of an effect: that one, and the same one on the other picked layers.
    pub fn switch_cutout_lock(&mut self, effect: ItemId) -> Result<(), EditError> {
        let project = self.store.project();
        let Some(own) = project.item(effect).and_then(|e| project.cutout_of(e)).map(|i| i.id) else { return Ok(()) };
        if self.is_locked(Thing::Item(effect)) {
            return Err(EditError::Locked);
        }
        let locked = !self.is_cutout_locked(own);
        let all: Vec<_> = self.same_cutouts(effect).into_iter().chain([own]).collect();
        self.set_locked(&all, locked)
    }

    /// Of an effect that is a cutout to him: the cutout there, and that of the same one on each layer an action is for.
    /// The second here is the second there, whatever other masks there are.
    pub(crate) fn same_cutouts(&self, effect: ItemId) -> Vec<ItemId> {
        let project = self.store.project();
        let on = |layer: LayerId| {
            let effects = project.items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
            effects.iter().filter_map(|e| Some((e.id, project.cutout_of(e)?.id)))
        };
        let targets = self.targets();
        let place = targets.iter().find_map(|l| on(*l).position(|(e, _)| e == effect));
        place
            .map_or_else(Vec::new, |n| targets.iter().filter_map(|l| on(*l).nth(n)).map(|(_, cutout)| cutout).collect())
    }

    fn set_locked(&mut self, all: &[ItemId], locked: bool) -> Result<(), EditError> {
        let step = if locked { "step.lock_cutout" } else { "step.unlock_cutout" };
        self.store.edit(step, self.place(), |e| {
            all.iter().try_for_each(|cutout| {
                let at = Address::new(Thing::Item(*cutout), FROZEN);
                e.change_value(&at, Frame(0), &Value::Bool(locked), false)
            })
        })
    }

    /// What he has put right by hand in the frame that is seen now, in pixels of the film.
    pub(super) fn fixed_on(&self, cutout: ItemId) -> Vec<Arc<HintStroke>> {
        self.fixes_now(cutout).unwrap_or_default()
    }

    fn fixes_now(&self, cutout: ItemId) -> Option<Vec<Arc<HintStroke>>> {
        let project = self.store.project();
        let Some(Thing::Mask(mask)) = project.holder(cutout) else { return None };
        let fixes = project.mask(mask)?.fixes().filter(|i| i.enabled)?;
        let drawing = drawing_at(fixes.params.get("drawing")?, self.session.frame)?;
        let film = self.film_now(self.cutout_film(project.item(cutout)?)?)?;
        let to_film = film.to_comp.inverse()?.after(&place_of_strokes(&self.eval(), fixes.id, self.now()?));
        let stroke = |s: &BrushStroke| {
            let points: Vec<_> = s.points.iter().map(|[x, y, _]| to_film.point([*x, *y])).collect();
            let [x, y, _] = s.points.first().copied()?;
            let stroke =
                HintStroke { frame: film.frame, out: s.erase, size: s.size * to_film.grows_at([x, y]), points };
            let is_real = stroke.size.is_finite() && stroke.points.iter().flatten().all(|n| n.is_finite());
            (s.opacity * s.flow >= COUNTS && stroke.size > 0.0 && is_real).then(|| Arc::new(stroke))
        };
        Some(drawing.strokes.iter().filter_map(|s| stroke(s)).collect())
    }

    /// The strokes of a cutout after it was worked out again from the playhead, or why it can not be.
    fn run_again(&self, cutout: ItemId, way: HintWay) -> Result<Hints, Reason> {
        let gone = Reason("no_cutout");
        let item = self.store.project().item(cutout).ok_or(gone)?;
        when(!is_frozen(item), "cutout_frozen")?;
        let film = self.cutout_film(item).ok_or(Reason("no_film_picked"))?;
        let now = self.film_now(film).ok_or(Reason("playhead_outside"))?;
        let way = self.in_film(film, way);
        let mut hints = hints_of(item).map(|h| Hints::clone(h)).filter(|h| h.start().is_some()).ok_or(gone)?;
        let comp = self.comp().ok_or(gone)?;
        let used = self.store.project().film_use(comp, film, Some((comp.id, self.session.frame)));
        let [first, last] = used.ok_or(gone)?.frames;
        let has_room = match (way, hints.reach(now.frame, way)) {
            (HintWay::Back, [from, _]) => from.unwrap_or(first).max(first) < now.frame,
            (HintWay::Forward, [_, to]) => to.unwrap_or(last).min(last) > now.frame,
        };
        when(has_room, "no_room")?;
        when(hints.run(now.frame, way, self.fixed_on(cutout)), "cutout_rendered")?;
        Ok(hints)
    }

    pub(crate) fn can_run_cutouts(&self, way: HintWay) -> Result<(), Reason> {
        let all: Vec<_> = self.some_cutout()?.into_iter().map(|cutout| self.run_again(cutout, way)).collect();
        match all.iter().find_map(|one| one.as_ref().err()) {
            Some(why) if all.iter().all(Result::is_err) => Err(*why),
            _ => Ok(()),
        }
    }

    /// Works it out again from the playhead to the nearest frame where something else begins.
    pub(crate) fn run_cutouts(&mut self, way: HintWay) -> Result<(), EditError> {
        let all = self.some_cutout().unwrap_or_default().into_iter();
        let all: Vec<_> = all.filter_map(|cutout| Some((cutout, self.run_again(cutout, way).ok()?))).collect();
        let step = if way == HintWay::Back { "cutout.render_back" } else { "cutout.render_forward" };
        self.store.edit(step, self.place(), |e| {
            all.into_iter().try_for_each(|(cutout, hints)| {
                let at = Address::new(Thing::Item(cutout), HINTS);
                e.change_value(&at, Frame(0), &Value::Hints(hints.into()), false)
            })
        })
    }

    /// Where something begins in a cutout, on the frames of the comp its film is seen on.
    pub fn cutout_marks(&self, cutout: ItemId) -> Vec<CutoutMark> {
        let marks = self.store.project().item(cutout).and_then(hints_of).map_or_else(BTreeMap::new, |h| h.marks());
        let mark = |(frame, is_painted)| Some(CutoutMark { at: self.shown_at(cutout, frame)?, is_painted });
        marks.into_iter().filter_map(mark).collect()
    }

    /// The first frame of the comp that shows this frame of the film a cutout is found in. `None` = the clip never does.
    pub fn shown_at(&self, cutout: ItemId, frame: i64) -> Option<f64> {
        let (project, item) = (self.store.project(), self.store.project().item(cutout)?);
        let comp = project.comp_of(Thing::Item(cutout))?;
        let film = app_cutout::film_of(project, comp, item)?;
        let media = self.film_media(film)?;
        let fps = media.facts.fps?.per_second();
        let [a, b] = [frame, frame + 1].map(|f| film.frame_showing(f as f64 / fps, comp.fps));
        // Around that moment the same is asked as when he paints, so he comes to the frame he painted on.
        let shows = |at: &i64| media.frame_at(film.picture_time(*at as f64, comp.fps)).is_some_and(|f| f.0 == frame);
        let near = (a.min(b).floor() as i64 - 1).max(film.span.start.0)..film.span.end.0;
        let own = near.take_while(|at| (*at as f64) <= a.max(b) + 1.0).take(MOST_LOOKED).find(shows);
        // One that the comp skips stands where it would have been.
        let at = own.map_or_else(|| a.ceil(), |at| at as f64);
        film.span.contains(Frame(at as i64)).then_some(at)
    }

    /// He means the way of the comp. Where the film goes backwards that is the other way in the film.
    fn in_film(&self, film: &Layer, way: HintWay) -> HintWay {
        let Some(comp) = self.comp() else { return way };
        let now = self.session.frame.0 as f64;
        let [a, b] = [now, now + 1.0].map(|at| film.picture_time(at, comp.fps));
        // On its last frame it is how it came there.
        let is_last = self.session.frame + Frame(1) >= film.span.end;
        let is_back = if is_last { a < film.picture_time(now - 1.0, comp.fps) } else { b < a };
        match way {
            HintWay::Forward if is_back => HintWay::Back,
            HintWay::Back if is_back => HintWay::Forward,
            way => way,
        }
    }

    /// Frames of the film, from the first to the last of them, on the comp. `None` = as far as the clip goes.
    fn stretch(&self, cutout: ItemId, [first, last]: [Option<i64>; 2]) -> Option<[f64; 2]> {
        let project = self.store.project();
        let (item, comp) = (project.item(cutout)?, project.comp_of(Thing::Item(cutout))?);
        let film = app_cutout::film_of(project, comp, item)?;
        let fps = self.film_media(film)?.facts.fps?.per_second();
        let ends = [film.span.start, film.span.end].map(|f| f.0 as f64);
        let shown = |frame: i64| film.frame_showing(frame as f64 / fps, comp.fps);
        // Of a clip that goes backwards the film begins at its end.
        let [begins, finishes] = ends.map(|at| film.picture_time(at, comp.fps));
        let of_film = if finishes < begins { [ends[1], ends[0]] } else { ends };
        let (from, to) = (first.map_or(of_film[0], shown), last.map_or(of_film[1], |last| shown(last + 1)));
        // The clip may go backwards.
        let [from, to] = [from.min(to), from.max(to)].map(|f| f.clamp(ends[0], ends[1]));
        (from < to).then_some([from, to])
    }

    /// Where it is worked out by now, and which parts of that came last.
    pub fn cutout_made(&self, cutout: ItemId) -> [Vec<[f64; 2]>; 2] {
        let made = self.cutouts.link().map_or_else(Vec::new, |link| link.made(cutout));
        let on_comp = |[first, last]: [i64; 2]| self.stretch(cutout, [Some(first), Some(last)]);
        let hints = self.store.project().item(cutout).and_then(hints_of);
        let newest = hints.and_then(|h| h.runs.last()).map(|run| {
            let in_run = |[first, last]: &[i64; 2]| {
                let part = [run.first.map_or(*first, |f| f.max(*first)), run.last.map_or(*last, |l| l.min(*last))];
                (part[0] <= part[1]).then_some(part)
            };
            made.iter().filter_map(in_run).filter_map(on_comp).collect()
        });
        [made.iter().copied().filter_map(on_comp).collect(), newest.unwrap_or_default()]
    }

    /// What would be worked out again from the playhead, that way.
    pub fn cutout_reach(&self, cutout: ItemId, way: HintWay) -> Option<[f64; 2]> {
        let item = self.store.project().item(cutout)?;
        let film = self.cutout_film(item)?;
        let now = self.film_now(film)?;
        self.stretch(cutout, hints_of(item)?.reach(now.frame, self.in_film(film, way)))
    }

    /// Why this one can not be worked out again from the playhead.
    pub fn why_not_run(&self, cutout: ItemId, way: HintWay) -> Option<Reason> {
        self.run_again(cutout, way).err()
    }

    fn film_media(&self, layer: &Layer) -> Option<&MediaItem> {
        if let LayerKind::Video { media } = layer.kind {
            self.store.project().media_item(media).map(|m| &**m)
        } else {
            None
        }
    }

    /// The marks before and after the playhead.
    pub fn marks_around(&self, cutout: ItemId) -> [Option<Frame>; 2] {
        let now = self.session.frame;
        let marks: Vec<_> = self.cutout_marks(cutout).into_iter().map(|m| Frame(m.at as i64)).collect();
        [marks.iter().copied().filter(|m| *m < now).max(), marks.into_iter().filter(|m| *m > now).min()]
    }

    fn next_mark(&self, way: HintWay) -> Option<Frame> {
        let around = self.cutouts_at_hand().into_iter().map(|cutout| self.marks_around(cutout));
        let all = around.filter_map(|[before, after]| if way == HintWay::Back { before } else { after });
        if way == HintWay::Back { all.max() } else { all.min() }
    }

    pub(crate) fn can_go_to_mark(&self, way: HintWay) -> Result<(), Reason> {
        self.some_cutout()?;
        when(self.next_mark(way).is_some(), "no_mark_there")
    }

    pub(crate) fn go_to_mark(&mut self, way: HintWay) {
        if let Some(frame) = self.next_mark(way) {
            self.session.playing = false;
            self.go_to(frame);
        }
    }
}
