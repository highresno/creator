//! Laying the surface of a track at once: on a shape, or on the whole picture. The track itself is not changed.

use super::runs::OnFilm;
use super::traced;
use super::view::{boxed, followed};
use crate::{ActsOn, App, Command, Need, Reason};
use app_geom::{Mat3, NEAREST, Point};
use app_path::all_shapes;
use app_project::content::Trace;
use app_project::{EditError, LayerId, Thing, Value};
use app_time::Frame;
use kurbo::{BezPath, PathEl};

type Corners = [Point; 4];

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command::new("trace.fit_shape", Need::Check(|app| can_fit(app, App::on_shape)), ActsOn::AllSelected, |app| {
            app.fit_surfaces(App::on_shape)
        }),
        Command::new(
            "trace.fit_picture",
            Need::Check(|app| can_fit(app, App::on_picture)),
            ActsOn::AllSelected,
            |app| app.fit_surfaces(App::on_picture),
        ),
    ]
}

/// Gives the corners as they lie in the frame the track was drawn in.
type Fit = fn(&App, &OnFilm<'_>) -> Result<Corners, Reason>;

fn can_fit(app: &App, fit: Fit) -> Result<(), Reason> {
    app.some_trace()?;
    followed(app)?;
    app.fits(fit).first().map_or(Ok(()), |(_, corners)| corners.map(|_| ()))
}

/// From the top left, with the clock.
fn in_order(mut corners: Corners) -> Corners {
    let middle = [0, 1].map(|i| corners.iter().map(|c| c[i]).sum::<f64>() / 4.0);
    let turn = |[x, y]: &Point| (y - middle[1]).atan2(x - middle[0]);
    corners.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
    let first = corners.iter().enumerate().min_by(|(_, a), (_, b)| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    let first = first.map_or(0, |(i, _)| i);
    corners.rotate_left(first);
    corners
}

/// Every corner back to where it was drawn. `None` = it leans so much here that some are behind who looks.
fn back(pose: &Mat3, corners: Corners) -> Option<Corners> {
    let back = pose.inverse()?;
    let is_there = |p: &Point| back.depth(*p) >= NEAREST && back.point(*p).iter().all(|n| n.is_finite());
    corners.iter().all(is_there).then(|| corners.map(|p| back.point(p)))
}

impl App {
    fn pose_now(&self, on: &OnFilm<'_>) -> Option<Mat3> {
        Some(on.trace.pose(self.eval().trace_frame(on.layer.id, self.now()?)?))
    }

    /// Corner for corner when it has four straight ones, else the box around it in this frame.
    fn on_shape(&self, on: &OnFilm<'_>) -> Result<Corners, Reason> {
        let (holder, now) = (Thing::Layer(on.layer.id), self.now().ok_or(Reason("no_comp"))?);
        let shapes = all_shapes(&self.eval(), holder, now);
        let picked = shapes.iter().find(|s| self.session.parts.contains(&s.item));
        let shape = picked.or(shapes.first()).ok_or(Reason("nothing_to_follow"))?;
        let pose = self.pose_now(on).ok_or(Reason("no_film_picked"))?;
        let on_track = |[x, y]: Point| {
            let p = shape.place * kurbo::Point::new(x, y);
            [p.x, p.y]
        };
        if let [contour] = shape.path.contours.as_slice()
            && contour.closed
            && let [a, b, c, d] = contour.points.as_slice()
            && [a, b, c, d].iter().all(|p| p.before == [0.0; 2] && p.after == [0.0; 2])
        {
            let seen = in_order([a, b, c, d].map(|p| pose.point(on_track(p.at))));
            return back(&pose, seen).ok_or(Reason("leans_too_much"));
        }
        let mut points = Vec::new();
        let line: BezPath = shape.place * app_path::outline(&shape.path);
        kurbo::flatten(&line, 0.25, |part| {
            if let PathEl::MoveTo(p) | PathEl::LineTo(p) = part {
                points.push(pose.point([p.x, p.y]));
            }
        });
        let around = boxed(points.iter(), 0.0).ok_or(Reason("nothing_to_follow"))?;
        back(&pose, around).ok_or(Reason("leans_too_much"))
    }

    fn on_picture(&self, on: &OnFilm<'_>) -> Result<Corners, Reason> {
        let pose = self.pose_now(on).ok_or(Reason("no_film_picked"))?;
        back(&pose, Mat3::IDENTITY.corners(on.media.facts.size.map(f64::from))).ok_or(Reason("leans_too_much"))
    }

    fn fits(&self, fit: Fit) -> Vec<(LayerId, Result<Corners, Reason>)> {
        let all = self.traces_at_hand().into_iter();
        all.filter_map(|id| Some((id, fit(self, &self.trace_on_film(id).ok()?)))).collect()
    }

    fn fit_surfaces(&mut self, fit: Fit) -> Result<(), EditError> {
        let new = self.fits(fit).into_iter().filter_map(|(id, corners)| {
            let trace = self.store.project().layer(id)?.trace()?;
            Some((id, Trace { surface: Some(corners.ok()?), ..Trace::clone(trace) }))
        });
        let new: Vec<_> = new.collect();
        self.session.trace_corner = None;
        self.store.edit("trace.surface", self.place(), |e| {
            new.into_iter()
                .try_for_each(|(id, trace)| e.change_value(&traced(id), Frame(0), &Value::Trace(trace.into()), false))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_are_counted_from_the_top_left() {
        let right = [[0.0, 0.0], [9.0, 1.0], [8.0, 7.0], [1.0, 6.0]];
        for turned in 0..4 {
            let mut mixed = right;
            mixed.rotate_left(turned);
            assert_eq!(in_order(mixed), right);
            mixed.reverse();
            assert_eq!(in_order(mixed), right);
        }
    }
}
