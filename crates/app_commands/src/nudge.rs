//! The arrow keys over the viewer: what is picked goes one pixel, ten, or a tenth of one. The same for everything that
//! can be moved there: points, shapes, layers, and the corners and places of a track.

use crate::holding::{Change, Given};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Operation, Reason, ViewTool};
use app_geom::Point;
use app_path::move_points;
use app_project::{EditError, Expressions};
use kurbo::Affine;

const WAYS: [(&str, Point); 4] =
    [("left", [-1.0, 0.0]), ("right", [1.0, 0.0]), ("up", [0.0, -1.0]), ("down", [0.0, 1.0])];
const STEPS: [(&str, f64); 3] = [("", 1.0), ("_10", 10.0), ("_fine", 0.1)];

pub fn commands() -> Vec<Command> {
    let all = WAYS.into_iter().flat_map(|(way, [x, y])| {
        STEPS.into_iter().map(move |(size, step)| {
            let id = format!("nudge.{way}{size}");
            Command::new(id, Need::Check(some_held), ActsOn::AllSelected, move |app| app.nudge([x * step, y * step]))
        })
    });
    all.collect()
}

fn some_held(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let can = app.picked_grip().is_some() || app.nudges_points() || app.held().is_some();
    when(can, "nothing_to_move")
}

impl App {
    /// Points are picked, and the tool in his hand is one that works on them.
    fn nudges_points(&self) -> bool {
        matches!(self.session.view_tool, ViewTool::Direct | ViewTool::Pen) && !self.with_points().is_empty()
    }

    fn nudge(&mut self, by: Point) -> Result<(), EditError> {
        if self.nudge_grip(by)? {
            return Ok(());
        }
        // On a track a pixel is one of the film, however large the film is seen.
        let by = self.trace_view().map_or(by, |v| v.film.moves(v.pose.point([0.0; 2]), by));
        let (place, join) = (self.place(), self.held_key);
        if self.nudges_points() {
            let (with, when, code) = (self.with_points(), (self.session.frame, self.session.auto_key), self.code());
            return self.store.edit_joined("shape.move_points", place, join, |e| {
                with.iter().try_for_each(|(shape, points)| {
                    let Some(back) = shape.to_comp.inverse() else { return Ok(()) };
                    let at = shape.points().find(|(at, _)| points.contains(at)).map_or([0.0; 2], |(_, at)| at);
                    let by = Affine::translate(<(f64, f64)>::from(back.moves(at, by)));
                    let path = move_points(&shape.values.path, points, &by);
                    crate::drawing::put_path(e, shape.id(), path, when, code.as_deref().map(|c| c as &dyn Expressions))
                })
            });
        }
        let Some(held) = self.held() else { return Ok(()) };
        self.store.edit_joined(Operation::Move.step(), place, join, |e| (held.put)(e, Change::Move(by, Given::Number)))
    }
}
