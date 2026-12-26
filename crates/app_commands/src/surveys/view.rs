//! What is seen of a camera track: its points on the film, and how it went in each frame.

use super::Filmed;
use super::filmed::straightener;
use crate::App;
use app_geom::Point;
use app_project::LayerId;
use app_project::content::Survey;
use app_survey::{FIRST_MARK, Look, bent, straightened};

/// A point that is off by more pixels of the film than this is a poor one, and so is a frame.
pub const POOR: f32 = 1.5;

/// Seen from less of an angle than this, how far away things are is a guess. In degrees.
const NARROW: f64 = 2.0;

/// A point of a camera track as it is seen in the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomDot {
    pub survey: LayerId,
    pub point: u32,
    /// In the comp.
    pub at: Point,
    /// How many pixels of the film it is off.
    pub error: f32,
    /// How near it is, from 0 for the farthest in the picture to 1.
    pub near: f32,
    pub is_picked: bool,
    pub is_floor: bool,
    /// One of the two there is a distance between.
    pub is_measured: bool,
    /// He has set it himself.
    pub is_own: bool,
}

/// How far off the camera is in a frame of the comp, in pixels of the film.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurveyFrame {
    pub ends: [f64; 2],
    pub error: f32,
}

/// How it is with a camera track as a whole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SurveyState {
    /// From 0 to 1.
    Working(f64),
    /// How many pixels of the film the points are off, in the middle one of the frames.
    Solved { error: f32, doubt: Option<Doubt> },
}

/// Why the distances in the room can not be trusted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doubt {
    /// The camera stood on a tripod, so there are none.
    OnlyTurns,
    /// It hardly went anywhere.
    Narrow,
}

impl Doubt {
    pub(super) fn of(survey: &Survey) -> Option<Self> {
        if survey.only_turns {
            return Some(Self::OnlyTurns);
        }
        (survey.angle < NARROW).then_some(Self::Narrow)
    }
}

impl App {
    /// `None` = nothing is worked out yet, and nobody is at it.
    pub fn survey_state(&self, survey: LayerId) -> Option<SurveyState> {
        if let Some(part) = self.surveys.part(survey) {
            return Some(SurveyState::Working(part));
        }
        let on = self.filmed(survey)?;
        let mut errors: Vec<_> = on.survey.stands.values().map(|stand| stand.error).collect();
        errors.sort_by(f32::total_cmp);
        Some(SurveyState::Solved { error: *errors.get(errors.len() / 2)?, doubt: Doubt::of(on.survey) })
    }

    /// The points of the camera tracks he has picked. Of others only those points that are picked.
    pub fn room_dots(&self) -> Vec<RoomDot> {
        let (Some(comp), Some(_)) = (self.comp(), self.now()) else { return Vec::new() };
        if self.free_view().is_some() {
            return Vec::new();
        }
        let shown = self.surveys_picked();
        let mut all = shown.clone();
        all.extend(self.room_points_with_own().into_keys().filter(|id| !shown.contains(id)));
        let mut dots = Vec::new();
        for on in all.iter().filter_map(|id| self.filmed(*id)).filter(|on| on.comp.id == comp.id) {
            dots.extend(self.dots_of(&on, shown.contains(&on.layer.id)));
        }
        dots
    }

    fn dots_of(&self, on: &Filmed<'_>, all: bool) -> Vec<RoomDot> {
        let (survey, layer) = (on.survey, on.layer.id);
        let there = || {
            let now = self.now()?;
            let frame = self.eval().trace_frame(layer, now)?;
            on.film.span.contains(self.session.frame).then_some(())?;
            Some((frame, self.seen_matrix(on.film.id)?))
        };
        let Some((frame, to_comp)) = there() else { return Vec::new() };
        let (size, is_straight) = (on.sizes()[0], straightener(on.film).is_some());
        let dot = |point: u32, at: Point, error: f32| RoomDot {
            survey: layer,
            point,
            at: to_comp.point(at),
            error,
            near: 1.0,
            is_picked: self.session.room_points.contains(&(layer, point)),
            is_floor: survey.floor.contains(&point),
            is_measured: survey.length.is_some_and(|ends| ends.contains(&point)),
            is_own: point >= FIRST_MARK,
        };
        // Where he has said they are goes before where they were worked out to be.
        let said = survey.marks.iter().filter_map(|(id, places)| Some((*id, *places.get(&frame)?)));
        let said: Vec<_> = said.map(|(id, at)| dot(id, shown_at(survey, size, at, is_straight), 0.0)).collect();
        let Some(look) = Look::of(survey, size, frame, is_straight) else { return said };
        let mut found = Vec::new();
        for point in &survey.points {
            if said.iter().any(|dot| dot.point == point.id) {
                continue;
            }
            let is_picked = self.session.room_points.contains(&(layer, point.id));
            let [first, last] = point.seen;
            let is_meant = if all { is_picked || (first..=last).contains(&frame) } else { is_picked };
            if let Some(at) = look.point(point.at).filter(|_| is_meant) {
                found.push((look.depth(point.at).max(1e-9), dot(point.id, at, point.error)));
            }
        }
        // By how much larger the near ones are, not by how far it is: one far away would take all the room.
        let nearest = found.iter().map(|(far, _)| 1.0 / far).fold(1e-12, f64::max);
        let found = found.into_iter().map(|(far, dot)| RoomDot { near: (1.0 / far / nearest) as f32, ..dot });
        found.chain(said).collect()
    }

    /// From the comp to the film as the file has it. `None` = the film is not seen.
    pub(super) fn film_place(&self, on: &Filmed<'_>, at: Point) -> Option<Point> {
        let at = self.seen_matrix(on.film.id)?.inverse()?.point(at);
        let size = on.sizes()[0];
        let is_there = at.iter().zip(size).all(|(n, long)| *n >= 0.0 && *n < long);
        let straight = straightener(on.film).is_some();
        is_there.then(|| if straight { bent(on.survey, size, at) } else { at })
    }

    /// How it went in every frame that is worked out, those with the same colour together.
    pub fn survey_frames(&self, survey: LayerId) -> Vec<SurveyFrame> {
        let Some(on) = self.filmed(survey) else { return Vec::new() };
        let mut runs: Vec<([i64; 2], f32)> = Vec::new();
        for (frame, stand) in &on.survey.stands {
            let same = |last: &&mut ([i64; 2], f32)| last.0[1] == frame - 1 && step_of(last.1) == step_of(stand.error);
            match runs.last_mut().filter(same) {
                Some(run) => {
                    run.0[1] = *frame;
                    run.1 = run.1.max(stand.error);
                }
                None => runs.push(([*frame; 2], stand.error)),
            }
        }
        let on_comp = |([first, last], error): ([i64; 2], f32)| {
            Some(SurveyFrame { ends: self.film_stretch(on.comp, on.film, [Some(first), Some(last)])?, error })
        };
        runs.into_iter().filter_map(on_comp).collect()
    }
}

fn shown_at(survey: &Survey, size: Point, at: Point, is_straight: bool) -> Point {
    if is_straight { straightened(survey, size, at) } else { at }
}

/// So many different heights a frame can have on the row.
fn step_of(error: f32) -> i32 {
    (error / POOR * 4.0).clamp(0.0, 8.0) as i32
}
