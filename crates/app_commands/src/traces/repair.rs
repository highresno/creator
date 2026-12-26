//! Putting a track right by hand, and laying its surface: with the pointer, or one pixel at a time with the keys.

use super::reach::beside;
use super::view::{Grip, TraceView, frame_of};
use super::{PATIENCE, traced};
use crate::drawing::{POINT_REACH, Pointer};
use crate::{App, ViewTool};
use app_geom::{Mat3, Point};
use app_path::add_part;
use app_project::content::Trace;
use app_project::schema::SPOT;
use app_project::{Address, Edit, EditError, LayerId, Thing, Value};
use app_time::Frame;
use app_trace::{Match, Motion, between, mixed, nearest};
use std::time::Instant;

/// So many times the corners are moved a little until a place between them lies where he wants it.
const TRIES: usize = 8;

/// What is moved, as it was when he took hold of it.
#[derive(Clone)]
struct Moving {
    id: LayerId,
    grip: Grip,
    /// Of the film.
    frame: i64,
    trace: Trace,
    pose: Mat3,
    /// As they lie in the frame it was drawn in.
    corners: [Point; 4],
    /// Where the grip is, in the same way.
    at: Point,
    motion: Motion,
    does: Does,
}

#[derive(Clone, Copy, PartialEq)]
enum Does {
    /// The surface is laid, and the track is as it was.
    LaySurface,
    /// The track is put right in this frame.
    Repair,
    /// Nothing is followed from here yet, so a place of his is only moved.
    MoveSpot,
}

impl Moving {
    fn step(&self) -> &'static str {
        match self.does {
            Does::LaySurface => "trace.surface",
            Does::Repair => "trace.repair",
            Does::MoveSpot => "trace.move_spot",
        }
    }

    /// `by` = so many pixels of the film.
    fn put(&self, e: &mut Edit<'_>, [dx, dy]: Point) -> Result<(), EditError> {
        let Some(back) = self.pose.inverse() else { return Ok(()) };
        let moved = |p: Point| {
            let [x, y] = self.pose.point(p);
            back.point([x + dx, y + dy])
        };
        let trace = match self.does {
            Does::MoveSpot => {
                let Grip::Spot(id) = self.grip else { return Ok(()) };
                let at = Address::new(Thing::Item(id), "position");
                return e.change_value(&at, Frame(0), &Value::Pair(moved(self.at)), false);
            }
            Does::LaySurface => {
                let mut surface = self.corners;
                for (i, corner) in surface.iter_mut().enumerate() {
                    if self.grip == Grip::Surface || self.grip == Grip::Corner(i) {
                        *corner = moved(*corner);
                    }
                }
                // A surface folded over itself is none.
                if !is_open(&surface) {
                    return Ok(());
                }
                Trace { surface: Some(surface), ..self.trace.clone() }
            }
            Does::Repair => {
                let Some(new) = self.pulled([dx, dy]) else { return Ok(()) };
                match repaired(&self.trace, &self.corners, self.frame, new) {
                    Some(trace) => trace,
                    None => return Ok(()),
                }
            }
        };
        if !trace.is_fine() {
            return Ok(());
        }
        e.change_value(&traced(self.id), Frame(0), &Value::Trace(trace.into()), false)
    }

    /// How it lies when this part of it has gone so far. The rest of it stays as far as the movement allows.
    fn pulled(&self, [dx, dy]: Point) -> Option<Mat3> {
        let was = self.corners.map(|c| self.pose.point(c));
        let mut to = was;
        let motion = match self.grip {
            Grip::Corner(held) => {
                let corner = to.get_mut(held)?;
                *corner = [corner[0] + dx, corner[1] + dy];
                let stay: &[usize] = match self.motion {
                    Motion::Place => &[0],
                    Motion::Turn => &[0, 2],
                    Motion::Skew => &[0, 1, 3],
                    Motion::Perspective => return whole(between(self.corners, to)?, &self.corners),
                };
                let matches: Vec<_> = stay
                    .iter()
                    .filter_map(|n| {
                        let i = (held + n) % 4;
                        Some(Match { from: *self.corners.get(i)?, to: *to.get(i)?, weight: 1.0 })
                    })
                    .collect();
                return whole(nearest(self.motion, &matches)?, &self.corners);
            }
            Grip::Surface => Motion::Place,
            Grip::Spot(_) => self.motion,
        };
        if motion == Motion::Place {
            return Some(Mat3::moved([dx, dy]).after(&self.pose));
        }
        // How much each corner has to say about this place.
        let [u, v] = between(self.corners, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])?.point(self.at);
        let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        let shares = [(1.0 - u) * (1.0 - v), u * (1.0 - v), u * v, (1.0 - u) * v];
        let all: f64 = shares.iter().map(|s| s * s).sum();
        let [x, y] = self.pose.point(self.at);
        let wanted = [x + dx, y + dy];
        let mut new = self.pose;
        for _ in 0..TRIES {
            let [x, y] = new.point(self.at);
            for (corner, share) in to.iter_mut().zip(shares) {
                let part = share / all.max(1e-9);
                *corner = [corner[0] + (wanted[0] - x) * part, corner[1] + (wanted[1] - y) * part];
            }
            new = if motion == Motion::Perspective {
                between(self.corners, to)?
            } else {
                let matches = self.corners.iter().zip(to).map(|(from, to)| Match { from: *from, to, weight: 1.0 });
                nearest(motion, &matches.collect::<Vec<_>>())?
            };
        }
        whole(new, &self.corners)
    }
}

/// Only when all of it can be seen from the front.
fn whole(pose: Mat3, corners: &[Point; 4]) -> Option<Mat3> {
    let is_there = |p: &Point| pose.depth(*p) > 0.0 && pose.point(*p).iter().all(|n| n.is_finite());
    (corners.iter().all(is_there) && is_open(&corners.map(|p| pose.point(p)))).then_some(pose)
}

/// It goes round one way all along, so it is no bow tie, and not flat.
fn is_open(corners: &[Point; 4]) -> bool {
    let turn = |i: usize| {
        let at = |n: usize| corners.get((i + n) % 4).copied().unwrap_or_default();
        let ([ax, ay], [bx, by], [cx, cy]) = (at(0), at(1), at(2));
        (bx - ax) * (cy - by) - (by - ay) * (cx - bx)
    };
    let turns = [0, 1, 2, 3].map(turn);
    turns.iter().all(|t| *t > 1e-3) || turns.iter().all(|t| *t < -1e-3)
}

/// With a new place in this frame. What was found around it goes along at once, less and less towards the nearest frame
/// he has vouched for; then it is followed again.
fn repaired(trace: &Trace, corners: &[Point; 4], frame: i64, new: Mat3) -> Option<Trace> {
    let change = trace.pose(frame).inverse()?.after(&new);
    let mut out = trace.clone();
    out.found.remove(&frame);
    out.anchors.insert(frame, new.into());
    let [before, after] = beside(trace, frame);
    for (at, found) in &mut out.found {
        let end = if *at < frame { before } else { after };
        let part = match end {
            Some(end) if (*at < end) == (end > frame) => {
                1.0 - (*at - frame).abs() as f64 / (end - frame).abs().max(1) as f64
            }
            Some(_) => continue,
            None => 1.0,
        };
        found.at = Mat3::from(found.at).after(&mixed(corners, &Mat3::IDENTITY, &change, part)).into();
    }
    Some(out)
}

pub(crate) struct TraceDrag {
    moving: Moving,
    /// In pixels of the film.
    from: Point,
    to_film: Mat3,
}

impl App {
    /// The corner or the place of his own under the pointer. The surface itself only while he lays it.
    pub fn grip_under(&self, view: &TraceView, pointer: &Pointer) -> Option<Grip> {
        let to_seen = view.to_seen();
        let has_corners = self.has_corners(view);
        let corners = view.corners.into_iter().flatten().enumerate().filter(|_| has_corners);
        let corners = corners.map(|(i, at)| (Grip::Corner(i), at));
        let laying = self.session.view.trace.surface;
        let spots =
            view.spots.iter().filter(|_| !laying && self.is_on_trace(view)).map(|(id, at)| (Grip::Spot(*id), *at));
        let far = |at: Point| pointer.distance(to_seen.point(at));
        let near = spots.chain(corners).map(|(grip, at)| (grip, far(at))).filter(|(_, far)| *far <= POINT_REACH);
        let near = near.min_by(|(_, a), (_, b)| a.total_cmp(b)).map(|(grip, _)| grip);
        near.or_else(|| {
            (laying && has_corners).then_some(())?;
            let [u, v] =
                between(view.corners?.map(|c| to_seen.point(c)), [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])?
                    .point(pointer.at);
            ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some(Grip::Surface)
        })
    }

    fn moving(&self, view: &TraceView, grip: Grip) -> Option<Moving> {
        let on = self.trace_on_film(view.trace).ok()?;
        let subject = self.subject(&on);
        let corners = frame_of(&on, &subject)?;
        let does = match grip {
            // In the frame it was drawn in there is nothing to put right.
            Grip::Corner(_) | Grip::Surface if self.session.view.trace.surface || view.is_base => Does::LaySurface,
            Grip::Spot(_) if view.is_base || !view.is_followed => Does::MoveSpot,
            _ => Does::Repair,
        };
        // As free as it can be, unless he has said.
        let motion = subject.motion.unwrap_or(if subject.area.is_empty() {
            Motion::most_for(subject.points.len())
        } else {
            Motion::Perspective
        });
        Some(Moving {
            id: view.trace,
            grip,
            frame: view.frame,
            at: view.base_of(grip).unwrap_or_default(),
            trace: on.trace,
            pose: view.pose,
            corners,
            motion,
            does,
        })
    }

    pub(crate) fn trace_press(&mut self, pointer: &Pointer) -> Option<TraceDrag> {
        let view = self.trace_view()?;
        let Some(grip) = self.grip_under(&view, pointer) else {
            self.session.trace_corner = None;
            return None;
        };
        self.pick_grip(grip);
        let to_film = view.film.inverse()?;
        Some(TraceDrag { moving: self.moving(&view, grip)?, from: to_film.point(pointer.at), to_film })
    }

    fn pick_grip(&mut self, grip: Grip) {
        self.session.trace_corner = if let Grip::Corner(i) = grip { Some(i) } else { None };
        self.session.points.clear();
        self.pick_shapes(if let Grip::Spot(id) = grip { Some(id) } else { None });
    }

    /// With the keys: exactly so many pixels of the film. `false` = nothing of a track is picked.
    pub(crate) fn nudge_grip(&mut self, by: Point) -> Result<bool, EditError> {
        let Some((view, grip)) = self.trace_view().zip(self.picked_grip()) else { return Ok(false) };
        let Some(moving) = self.moving(&view, grip) else { return Ok(false) };
        self.store.edit_joined(moving.step(), self.place(), self.held_key, |e| moving.put(e, by))?;
        if moving.does == Does::Repair
            && let Some(step) = self.store.last_step()
        {
            self.traces.waits.insert(moving.id, (moving.frame, Instant::now() + PATIENCE, step));
        }
        Ok(true)
    }

    /// One more place of his own on the track he works on.
    pub(crate) fn add_spot(&mut self, pointer: &Pointer) -> Result<(), EditError> {
        let Some(holder @ Thing::Layer(_)) = self.holder() else { return Ok(()) };
        let Some(back) = self.holder_matrix(holder).inverse() else { return Ok(()) };
        let (at, first) = (back.point(pointer.at), super::first_frame_of(self, holder));
        let made = self.store.edit("trace.new_spot", self.place(), |e| {
            let spot = add_part(e, holder, SPOT, SPOT)?;
            e.change_value(&Address::new(Thing::Item(spot), "position"), Frame(0), &Value::Pair(at), false)?;
            begin_trace(e, first)?;
            Ok(spot)
        })?;
        self.session.view_tool = ViewTool::Select;
        self.pick_grip(Grip::Spot(made));
        Ok(())
    }
}

/// The first part of a track is drawn: this is the frame all of it is counted from.
pub(crate) fn begin_trace(e: &mut Edit<'_>, first: Option<(LayerId, i64)>) -> Result<(), EditError> {
    let Some((trace, frame)) = first else { return Ok(()) };
    let new = Trace { base: Some(frame), ..Trace::default() };
    e.change_value(&traced(trace), Frame(0), &Value::Trace(new.into()), false)
}

impl TraceDrag {
    pub fn moved(&mut self, app: &mut App, to: &Pointer) -> Result<(), EditError> {
        if !app.store.is_dragging() {
            app.store.begin_drag(self.moving.step(), app.place())?;
        }
        let ([x, y], [fx, fy]) = (self.to_film.point(to.at), self.from);
        app.store.drag(|e| self.moving.put(e, [x - fx, y - fy]))
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        if !app.store.is_dragging() {
            return Ok(());
        }
        app.store.end_drag()?;
        if self.moving.does == Does::Repair {
            app.follow_again(self.moving.id, self.moving.frame, true, app.store.last_step());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_project::content::FoundPose;

    #[test]
    fn what_was_found_goes_along_less_and_less_to_the_next_he_vouched_for() {
        let still = Mat3::IDENTITY.into();
        let found = (1..40).map(|f| (f, FoundPose { at: still, sure: 1.0 })).collect();
        let trace = Trace { base: Some(0), anchors: [(20, still)].into(), found, surface: None };
        let corners = [[0.0, 0.0], [9.0, 0.0], [9.0, 9.0], [0.0, 9.0]];
        let new = repaired(&trace, &corners, 10, Mat3::moved([10.0, 0.0])).unwrap();
        let x = |f| (new.pose(f).point([0.0; 2])[0] * 1e6).round() / 1e6;
        assert_eq!([x(0), x(5), x(10), x(15), x(20), x(30)], [0.0, 5.0, 10.0, 5.0, 0.0, 0.0]);
        let new = repaired(&trace, &corners, 30, Mat3::moved([10.0, 0.0])).unwrap();
        let x = |f| (new.pose(f).point([0.0; 2])[0] * 1e6).round() / 1e6;
        assert_eq!([x(15), x(25), x(30), x(39)], [0.0, 5.0, 10.0, 10.0]);
    }
}
