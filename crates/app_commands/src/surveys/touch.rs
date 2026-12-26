//! The pointer on the points of a camera track: he picks some, frames some, and sets his own.

use super::surveyed;
use crate::drawing::Pointer;
use crate::{App, RoomDot, ViewTool};
use app_geom::Point;
use app_project::content::Survey;
use app_project::{EditError, LayerId, Value};
use app_survey::FIRST_MARK;
use app_time::Frame;
use std::collections::BTreeSet;

/// How near a point the pointer must be, in pixels on the screen.
const REACH: f64 = 9.0;

pub(crate) enum RoomDrag {
    /// He frames points.
    Area {
        from: Point,
        to: Point,
        /// Those that stay picked.
        kept: BTreeSet<(LayerId, u32)>,
        /// A click beside all points when none was picked: he means the layer there.
        click: Option<LayerId>,
    },
    /// He moves a point of his own in the frame that is seen.
    Own { survey: LayerId, mark: u32, frame: i64 },
    /// He has picked one, and nothing more comes of it.
    Picked,
}

impl RoomDrag {
    pub fn area(&self) -> Option<[Point; 2]> {
        if let Self::Area { from, to, .. } = self { (from != to).then_some([*from, *to]) } else { None }
    }

    pub fn moved(&mut self, app: &mut App, pointer: &Pointer) -> Result<(), EditError> {
        match self {
            Self::Picked => Ok(()),
            Self::Area { from, to, kept, .. } => {
                *to = pointer.at;
                let is_in = |at: Point| (0..2).all(|i| at[i] >= from[i].min(to[i]) && at[i] <= from[i].max(to[i]));
                let framed = app.room_dots().into_iter().filter(|dot| is_in(dot.at)).map(|dot| (dot.survey, dot.point));
                app.session.room_points = framed.chain(kept.iter().copied()).collect();
                Ok(())
            }
            Self::Own { survey, mark, frame } => {
                let place = app.filmed(*survey).and_then(|on| app.film_place(&on, pointer.at));
                let Some(at) = place else { return Ok(()) };
                if !app.store.is_dragging() {
                    app.store.begin_drag("survey.mark", app.place())?;
                }
                app.store.drag(|e| put(e, *survey, (*mark, *frame), at))
            }
        }
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        match self {
            Self::Own { .. } if app.store.is_dragging() => app.store.end_drag(),
            Self::Area { from, to, click, .. } if from == to => {
                if click.is_some() {
                    app.pick_one(click, false);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn put(e: &mut app_project::Edit<'_>, survey: LayerId, (mark, frame): (u32, i64), at: Point) -> Result<(), EditError> {
    let Some(old) = e.project().layer(survey).and_then(|l| l.survey()) else { return Ok(()) };
    let mut new = Survey::clone(old);
    new.marks.entry(mark).or_default().insert(frame, at);
    e.change_value(&surveyed(survey), Frame(0), &Value::Survey(new.into()), false)
}

impl App {
    fn dot_under(&self, pointer: &Pointer) -> Option<RoomDot> {
        let far = |dot: &RoomDot| pointer.distance(dot.at);
        // Over the others lies what he has picked, and then what is nearest to the camera.
        let near = self.room_dots().into_iter().filter(|dot| far(dot) <= REACH);
        near.min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The right button: is it for points? One that was not picked is so now, and what he does is done to it.
    pub fn points_at_room(&mut self, pointer: &Pointer) -> bool {
        if self.surveys_picked().is_empty() {
            return false;
        }
        if let Some(dot) = self.dot_under(pointer).filter(|dot| !dot.is_picked) {
            self.pick_room_points(&[(dot.survey, dot.point)], false);
        }
        self.dot_under(pointer).is_some() || !self.room_points_with_own().is_empty()
    }

    /// `None` = no camera track is picked, or the tool is for something else.
    pub(crate) fn room_press(
        &mut self,
        pointer: &Pointer,
        under: Option<LayerId>,
    ) -> Result<Option<RoomDrag>, EditError> {
        let tool = self.session.view_tool;
        let Some(survey) = self.surveys_picked().first().copied() else { return Ok(None) };
        if self.free_view().is_some() || !(tool.is_picking() || tool == ViewTool::Spot) {
            return Ok(None);
        }
        let more = pointer.held.shift;
        match self.dot_under(pointer) {
            Some(dot) if tool != ViewTool::Spot || dot.is_own => {
                self.pick_room_points(&[(dot.survey, dot.point)], more);
                let frame = self.now().and_then(|now| self.eval().trace_frame(dot.survey, now));
                Ok(Some(match frame.filter(|_| dot.is_own && !more) {
                    Some(frame) => RoomDrag::Own { survey: dot.survey, mark: dot.point, frame },
                    None => RoomDrag::Picked,
                }))
            }
            _ if tool == ViewTool::Spot => {
                self.set_own(survey, pointer.at)?;
                Ok(Some(RoomDrag::Picked))
            }
            _ => {
                let had_none = self.session.room_points.is_empty();
                let kept = if more { self.session.room_points.clone() } else { BTreeSet::new() };
                self.session.room_points.clone_from(&kept);
                let click = under.filter(|_| had_none && !more);
                Ok(Some(RoomDrag::Area { from: pointer.at, to: pointer.at, kept, click }))
            }
        }
    }

    /// A point of his own, in the frame that is seen now. When one of his is picked and he has not said where it is in
    /// this frame, he says it now. It counts from the next time the camera is worked out.
    fn set_own(&mut self, survey: LayerId, at: Point) -> Result<(), EditError> {
        let Some(frame) = self.now().and_then(|now| self.eval().trace_frame(survey, now)) else { return Ok(()) };
        let Some(on) = self.filmed(survey) else { return Ok(()) };
        let Some(place) = self.film_place(&on, at) else { return Ok(()) };
        let marks = &on.survey.marks;
        let is_missing = |mark: &u32| marks.get(mark).is_some_and(|places| !places.contains_key(&frame));
        let mut picked = self.session.room_points.iter().filter(|(id, _)| *id == survey).map(|(_, point)| *point);
        let next = marks.keys().next_back().map_or(FIRST_MARK, |last| last.saturating_add(1));
        let mark = picked.rfind(is_missing).unwrap_or(next);
        self.store.edit("survey.mark", self.place(), |e| put(e, survey, (mark, frame), place))?;
        self.pick_room_points(&[(survey, mark)], false);
        Ok(())
    }
}
