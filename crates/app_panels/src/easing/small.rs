//! The shape of an easing as a small curve: on the tiles, and on the rows of the timeline.

use app_project::Ease;
use app_ui_kit::{Color32, Painter, Pos2, Shape, Stroke};

/// Points from 0,0 to 1,1, closer than he can see.
pub fn points(ease: Ease, steps: u16) -> Vec<[f64; 2]> {
    match ease {
        Ease::Hold => vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        _ if ease.is_linear() => vec![[0.0, 0.0], [1.0, 1.0]],
        _ => (0..=steps).map(|i| f64::from(i) / f64::from(steps.max(1))).map(|t| [t, ease.at(t)]).collect(),
    }
}

pub fn draw(painter: &Painter, points: impl IntoIterator<Item = Pos2>, stroke: Stroke) {
    painter.add(Shape::line(points.into_iter().collect(), stroke));
}

/// How far down and up they go, at least from 0 to 1.
pub fn reach<'a>(points: impl IntoIterator<Item = &'a [f64; 2]>) -> [f64; 2] {
    points.into_iter().fold([0.0, 1.0], |[lo, hi]: [f64; 2], [_, y]| [lo.min(*y), hi.max(*y)])
}

pub fn line(wide: f32, color: Color32) -> Stroke {
    Stroke::new(wide, color)
}
