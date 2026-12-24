//! What things catch on when Ctrl is held in the viewer.

use app_commands::App;
use app_commands::places::around;
use app_project::{Axis, LayerId, RulerGuideId};

/// How near is near enough, in points on the screen.
pub const REACH: f64 = 8.0;

/// Places on one axis, not of what is moving or hangs on it: the edges and the middle of the comp and of the layers, and the ruler guides.
pub fn places(app: &App, axis: Axis, moving: &[LayerId], guide: Option<RulerGuideId>) -> Vec<f64> {
    // Seen from outside nothing lies along the edges of the picture.
    let Some(comp) = app.comp().filter(|_| app.free_view().is_none()) else { return Vec::new() };
    let whole = f64::from(axis.of(comp.size));
    let mut out = vec![0.0, whole / 2.0, whole];
    for layer in comp.layers().filter(|l| !comp.hangs_on(l.id, moving) && app.is_shown(l)) {
        let Some([x0, y0, x1, y1]) = app.layer_outline(layer.id).and_then(around) else { continue };
        let (from, to) = (axis.of([x0, y0]), axis.of([x1, y1]));
        out.extend([from, f64::midpoint(from, to), to]);
    }
    if app.session.view.ruler_guides {
        let others = comp.ruler_guides.iter().filter(|g| g.axis == axis && Some(g.id) != guide);
        out.extend(others.map(|g| f64::from(g.at)));
    }
    out
}

/// The shortest way that puts one of `points` on a place: how far, and where that place is.
pub fn nearest(places: &[f64], points: &[f64], reach: f64) -> Option<(f64, f64)> {
    let all = points.iter().flat_map(|p| places.iter().map(move |place| (place - p, *place)));
    all.filter(|(by, _)| by.abs() <= reach).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}
