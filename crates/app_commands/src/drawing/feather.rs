//! How softly a mask ends at the picked points. It belongs to the shape, so all who use the mask have it; their own
//! feather comes on top.

use crate::App;
use app_path::PointAt;
use app_project::content::Path;
use app_project::{EditError, ItemId, Thing};

impl App {
    /// Of the first picked point. `None` = no point of a shape in a mask is picked.
    pub fn point_feather(&self) -> Option<f64> {
        let Some(Thing::Mask(_)) = self.holder() else { return None };
        let (shape, points) = self.with_points().into_iter().next()?;
        points.first().and_then(|at| super::direct::path_point(&shape, *at)).map(|p| p.feather)
    }

    /// While he drags the number: from where they are now, not from the start.
    pub fn drag_point_feather(&mut self, to: f64) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag("step.point_feather", self.place())?;
        }
        self.set_point_feather(to)
    }

    pub fn set_point_feather(&mut self, to: f64) -> Result<(), EditError> {
        let soft = |path: &Path, points: &std::collections::BTreeSet<PointAt>| {
            let mut path = path.clone();
            for at in points {
                if let Some(p) = path.contours.get_mut(at.contour).and_then(|c| c.points.get_mut(at.point)) {
                    p.feather = to.max(0.0);
                }
            }
            path
        };
        let all: Vec<(ItemId, Path)> =
            self.with_points().iter().map(|(s, points)| (s.id(), soft(&s.values.path, points))).collect();
        self.edit_paths("step.point_feather", all)
    }
}
