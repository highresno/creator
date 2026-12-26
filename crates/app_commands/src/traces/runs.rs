//! Following a track from the playhead, and what is seen of it on its row: marks, and how sure it is.

use super::view::corners_of;
use super::{Busy, reach, traced};
use crate::drawing::CutoutMark;
use crate::needs::when;
use crate::{App, Reason};
use app_cutout::WithCutouts;
use app_geom::Mat3;
use app_path::all_shapes;
use app_project::content::{FoundPose, HintWay, Trace};
use app_project::schema::{LEAVE_OUT, MOTION, SPOT};
use app_project::{Address, Comp, EditError, Layer, LayerId, MaskId, MediaItem, Moment, Thing, Value};
use app_render::MediaPictures;
use app_time::Frame;
use app_trace::{Anchor, Job, LeftOut, Leg, Motion, Subject, Work};
use kurbo::{BezPath, PathEl};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Less sure than this: he should have a look.
const UNSURE: f32 = 0.4;
/// How far a flat side may be from the curve, in pixels of the film.
const FLAT: f64 = 0.25;

/// How it went in some frames of the film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceLook {
    Sure,
    Unsure,
    /// It was not seen there, and goes straight across.
    Hidden,
}

impl TraceLook {
    /// `None` = he has vouched for it himself.
    pub(super) fn of(found: Option<&FoundPose>) -> Self {
        match found.map(|f| f.sure) {
            Some(sure) if sure <= 0.0 => Self::Hidden,
            Some(sure) if sure < UNSURE => Self::Unsure,
            _ => Self::Sure,
        }
    }
}

/// Frames of the comp where it went the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TracePart {
    pub look: TraceLook,
    pub ends: [f64; 2],
}

/// A track with the film it lies on.
pub(super) struct OnFilm<'a> {
    pub comp: &'a Arc<Comp>,
    pub layer: &'a Layer,
    pub trace: Trace,
    pub film: &'a Layer,
    pub media: &'a MediaItem,
}

/// When he draws the first part of a track, this is the frame it is drawn in. `None` = something is known already, or
/// it is no track.
pub(crate) fn first_frame_of(app: &App, holder: Thing) -> Option<(LayerId, i64)> {
    let Thing::Layer(id) = holder else { return None };
    let trace = app.store.project().layer(id)?.trace()?;
    let is_new = trace.base.is_none()
        || (app.shape_items(holder).is_empty() && trace.anchors.is_empty() && trace.found.is_empty());
    is_new.then_some(())?;
    Some((id, app.eval().trace_frame(id, app.now()?)?))
}

/// Only what is cut out of films is asked for. The one who asks waits until it is there.
struct Strict;

impl MediaPictures for Strict {
    fn is_strict(&self) -> bool {
        true
    }
}

impl App {
    pub(super) fn trace_on_film(&self, trace: LayerId) -> Result<OnFilm<'_>, Reason> {
        let project = self.store.project();
        let comp = project.comp_of(Thing::Layer(trace)).ok_or(Reason("no_trace"))?;
        let layer = comp.layer(trace).ok_or(Reason("no_trace"))?;
        let film = layer.parent.and_then(|p| comp.layer(p)).filter(|l| app_cutout::is_film(project, l));
        let film = film.ok_or(Reason("no_film_picked"))?;
        let media = self.film_media(film).ok_or(Reason("no_film_picked"))?;
        let trace = layer.trace().ok_or(Reason("no_trace"))?;
        Ok(OnFilm { comp, layer, trace: Trace::clone(trace), film, media })
    }

    /// The first and the last frame of the film that are used.
    pub(super) fn used_frames(&self, on: &OnFilm<'_>) -> Option<[i64; 2]> {
        let here = self.session.comp.map(|comp| (comp, self.session.frame));
        Some(self.store.project().film_use(on.comp, on.film, here)?.frames)
    }

    /// All that is drawn on it, seen or not, as it lies in the frame it was drawn in.
    pub(super) fn subject(&self, on: &OnFilm<'_>) -> Subject {
        let (holder, eval) = (Thing::Layer(on.layer.id), self.eval());
        let shown = on.trace.base.and_then(|base| self.film_shown_at(on.comp, on.film, base));
        let moment = Moment { comp: on.comp.id, frame: shown.unwrap_or(self.session.frame.0 as f64) };
        let mut area = Vec::new();
        for shape in all_shapes(&eval, holder, moment) {
            for contour in shape.path.contours.iter().filter(|c| c.closed && c.points.len() > 1) {
                let mut line = BezPath::new();
                app_path::rounded(contour, shape.corner_radius, &mut line);
                let mut points = Vec::new();
                kurbo::flatten(&(shape.place * line), FLAT, |part| {
                    if let PathEl::MoveTo(p) | PathEl::LineTo(p) = part {
                        points.push([p.x, p.y]);
                    }
                });
                area.push(points);
            }
        }
        let spots = self.shape_items(holder).iter().filter(|i| i.kind.as_str() == SPOT);
        let points = spots.map(|i| eval.values(Thing::Item(i.id), moment).pair("position")).collect();
        let motion = match self.choice(on.layer.id, MOTION).as_deref() {
            Some("place") => Some(Motion::Place),
            Some("turn") => Some(Motion::Turn),
            Some("skew") => Some(Motion::Skew),
            Some("perspective") => Some(Motion::Perspective),
            _ => None,
        };
        Subject { area, points, motion }
    }

    fn choice(&self, layer: LayerId, param: &str) -> Option<String> {
        match &self.store.project().prop(&Address::layer(layer, param))?.base {
            Value::Choice(code) => Some(code.to_string()),
            _ => None,
        }
    }

    /// What the mask this layer has for it covers of the film.
    pub(crate) fn left_out(&self, layer: LayerId, film: LayerId) -> Option<LeftOut> {
        let at = Address::layer(layer, LEAVE_OUT);
        let mask: MaskId = match self.store.project().prop(&at)?.base {
            Value::Ref(Some(Thing::Mask(mask))) => mask,
            _ => return None,
        };
        let covers: Arc<dyn MediaPictures> = match self.cutouts.link() {
            Some(link) => Arc::new(WithCutouts::new(Arc::new(Strict), link.clone())),
            None => Arc::new(Strict),
        };
        Some(LeftOut { project: self.store.project().clone(), code: self.code(), mask, film, covers })
    }

    /// The way to go from the playhead, or why there is none.
    fn onwards(&self, trace: LayerId, way: HintWay) -> Result<(Trace, Leg), Reason> {
        let on = self.trace_on_film(trace)?;
        let has_parts = !self.shape_items(Thing::Layer(trace)).is_empty();
        when(has_parts, "nothing_to_follow")?;
        let subject = self.subject(&on);
        when(!subject.area.is_empty() || !subject.points.is_empty(), "nothing_to_follow")?;
        let now =
            self.eval().trace_frame(trace, self.now().ok_or(Reason("no_comp"))?).ok_or(Reason("no_film_picked"))?;
        let mut new = on.trace.clone();
        new.base = new.base.or(Some(now));
        // From now on the surface is there for others to lie on, also when he never lays it himself.
        new.surface = corners_of(&on, &subject);
        let ends = self.used_frames(&on).ok_or(Reason("no_room"))?;
        let leg = reach::onwards(&new, now, self.in_film(on.film, way), ends).ok_or(Reason("no_room"))?;
        Ok((new, leg))
    }

    pub(super) fn can_run_traces(&self, way: HintWay) -> Result<(), Reason> {
        let all: Vec<_> = self.some_trace()?.into_iter().map(|trace| self.onwards(trace, way)).collect();
        match all.iter().find_map(|one| one.as_ref().err()) {
            Some(why) if all.iter().all(Result::is_err) => Err(*why),
            _ => Ok(()),
        }
    }

    pub(super) fn run_traces(&mut self, way: HintWay) -> Result<(), EditError> {
        let all = self.some_trace().unwrap_or_default().into_iter();
        let all: Vec<_> = all.filter_map(|t| self.onwards(t, way).ok().map(|(trace, leg)| (t, trace, leg))).collect();
        let step = if way == HintWay::Back { "trace.render_back" } else { "trace.render_forward" };
        self.store.edit(step, self.place(), |e| {
            all.iter().try_for_each(|(id, trace, leg)| {
                let mut new = trace.clone();
                let (first, last) = (leg.from.min(leg.to), leg.from.max(leg.to));
                // A frame that was only found stays where it begins, or there would be nothing to begin from.
                new.found.retain(|f, _| !(first..=last).contains(f) || *f == leg.from);
                // Nothing was known there yet. What is found belongs to a step of its own all the same.
                if new == *trace {
                    let next = leg.from + (leg.to - leg.from).signum();
                    new.found.insert(next, FoundPose { at: new.pose(leg.from).into(), sure: 0.0 });
                }
                e.change_value(&traced(*id), Frame(0), &Value::Trace(new.into()), false)
            })
        })?;
        for (id, trace, leg) in all {
            self.follow_trace(id, &trace, vec![leg], None, self.store.last_step());
        }
        Ok(())
    }

    /// Again around a frame he has put right. `laid` = with the pointer: then it is first laid exactly.
    pub(super) fn follow_again(&mut self, id: LayerId, at: i64, laid: bool, step: Option<u64>) {
        let legs = self.trace_on_film(id).ok().and_then(|on| {
            on.trace.anchors.contains_key(&at).then_some(())?;
            Some((reach::around(&on.trace, at, self.used_frames(&on)?), on.trace))
        });
        if let Some((legs, trace)) = legs {
            self.follow_trace(id, &trace, legs, laid.then_some(at), step);
        }
    }

    /// `trace` = as it was known when this began. What an older job had left is done too.
    fn follow_trace(&mut self, id: LayerId, trace: &Trace, mut legs: Vec<Leg>, lay: Option<i64>, step: Option<u64>) {
        let left = self.traces.busy.get(&id).map_or_else(Vec::new, |busy| reach::left_over(&busy.legs, &legs));
        legs.extend(left);
        self.traces.stop(id);
        self.traces.waits.remove(&id);
        let (Some(link), Some(step)) = (self.traces.link.clone(), step) else { return };
        let Ok(on) = self.trace_on_film(id) else { return };
        let Some(fps) = on.media.facts.fps else { return };
        let own = trace.base.map(|frame| Anchor { frame, pose: Mat3::IDENTITY });
        let mut anchors: Vec<_> = own.into_iter().collect();
        anchors.extend(trace.anchors.iter().map(|(frame, pose)| Anchor { frame: *frame, pose: (*pose).into() }));
        anchors.sort_by_key(|a| a.frame);
        let about: BTreeMap<i64, Mat3> = trace.found.iter().map(|(f, found)| (*f, found.at.into())).collect();
        let job = Job {
            trace: id,
            film: PathBuf::from(&on.media.path),
            fps,
            size: on.media.facts.size,
            subject: self.subject(&on),
            work: Work { anchors, about, legs: legs.clone(), lay },
            left_out: self.left_out(on.layer.id, on.film.id),
        };
        let job = link.begin(job);
        self.traces.busy.insert(id, Busy { job, step, legs });
    }

    /// The frame it was drawn in and those he has put right, on the frames of the comp.
    pub fn trace_marks(&self, trace: LayerId) -> Vec<CutoutMark> {
        let Ok(on) = self.trace_on_film(trace) else { return Vec::new() };
        let mark = |frame: i64| {
            let at = self.film_shown_at(on.comp, on.film, frame)?;
            Some(CutoutMark { at, is_painted: on.trace.base == Some(frame) })
        };
        on.trace.vouched().into_iter().filter_map(mark).collect()
    }

    /// Where it is known by now, and how sure that is.
    pub fn trace_parts(&self, trace: LayerId) -> Vec<TracePart> {
        let Ok(on) = self.trace_on_film(trace) else { return Vec::new() };
        let found = on.trace.found.iter().map(|(f, found)| (*f, TraceLook::of(Some(found))));
        let mut all: BTreeMap<i64, TraceLook> = found.collect();
        all.extend(on.trace.vouched().into_iter().map(|f| (f, TraceLook::Sure)));
        let mut parts: Vec<(TraceLook, [i64; 2])> = Vec::new();
        for (frame, look) in all {
            match parts.last_mut().filter(|(l, [_, last])| *l == look && *last == frame - 1) {
                Some((_, [_, last])) => *last = frame,
                None => parts.push((look, [frame, frame])),
            }
        }
        let on_comp = |(look, [first, last]): (TraceLook, [i64; 2])| {
            let ends = self.film_stretch(on.comp, on.film, [Some(first), Some(last)])?;
            Some(TracePart { look, ends })
        };
        parts.into_iter().filter_map(on_comp).collect()
    }

    /// What would be followed from the playhead, that way.
    pub fn trace_reach(&self, trace: LayerId, way: HintWay) -> Option<[f64; 2]> {
        let (_, leg) = self.onwards(trace, way).ok()?;
        let on = self.trace_on_film(trace).ok()?;
        self.film_stretch(on.comp, on.film, [Some(leg.from.min(leg.to)), Some(leg.from.max(leg.to))])
    }

    pub fn why_not_trace(&self, trace: LayerId, way: HintWay) -> Option<Reason> {
        self.onwards(trace, way).err()
    }

    /// The marks before and after the playhead.
    pub fn repairs_around(&self, trace: LayerId) -> [Option<Frame>; 2] {
        let now = self.session.frame;
        let marks: Vec<_> = self.trace_marks(trace).into_iter().map(|m| Frame(m.at as i64)).collect();
        [marks.iter().copied().filter(|m| *m < now).max(), marks.into_iter().filter(|m| *m > now).min()]
    }

    fn next_repair(&self, way: HintWay) -> Option<Frame> {
        let around = self.traces_at_hand().into_iter().map(|trace| self.repairs_around(trace));
        let all = around.filter_map(|[before, after]| if way == HintWay::Back { before } else { after });
        if way == HintWay::Back { all.max() } else { all.min() }
    }

    pub(super) fn can_go_to_repair(&self, way: HintWay) -> Result<(), Reason> {
        self.some_trace()?;
        when(self.next_repair(way).is_some(), "no_mark_there")
    }

    pub(super) fn go_to_repair(&mut self, way: HintWay) {
        if let Some(frame) = self.next_repair(way) {
            self.session.playing = false;
            self.go_to(frame);
        }
    }
}
