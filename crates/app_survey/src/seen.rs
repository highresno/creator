use app_geom::Point;
use app_geom::space::{Space, Spot};
use app_project::content::{RoomLay, Survey};
use app_solve::Lens;

/// The room as the camera saw it in one frame of the film.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    camera: Space,
    lens: Lens,
}

impl Look {
    /// `size` = the film. `straight` = the bend of the lens is taken out of it. `None` = that frame is not worked out.
    pub fn of(survey: &Survey, size: [f64; 2], frame: i64, straight: bool) -> Option<Self> {
        let lens = survey.lens?;
        let own = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let camera = survey.camera(&RoomLay { axes: own, scale: 1.0, from: [0.0; 3], at: [0.0; 3] }, frame as f64)?;
        let bend = if straight { [0.0; 2] } else { lens.bend };
        Some(Self { camera, lens: Lens::with_corner(size, lens.reach * size[0], bend) })
    }

    /// Where a place in the room is on the film, in its pixels. `None` = it is not in the picture.
    pub fn point(&self, at: Spot) -> Option<Point> {
        let away = [0, 1, 2].map(|i| at[i] - self.camera.at[i]);
        let along = |axis: Spot| axis.iter().zip(away).map(|(a, b)| a * b).sum::<f64>();
        let [x, y] = self.lens.seen([along(self.camera.x), along(self.camera.y), along(self.camera.z)])?;
        let [w, h] = self.lens.size;
        (x >= 0.0 && y >= 0.0 && x < w && y < h).then_some([x, y])
    }

    /// How far from the camera it is, straight ahead, in the room's own size.
    pub fn depth(&self, at: Spot) -> f64 {
        self.camera.z.iter().zip([0, 1, 2]).map(|(z, i)| z * (at[i] - self.camera.at[i])).sum()
    }
}

fn lens_of(survey: &Survey, size: [f64; 2]) -> Option<[Lens; 2]> {
    let lens = survey.lens?;
    let with = |bend| Lens::with_corner(size, lens.reach * size[0], bend);
    Some([with(lens.bend), with([0.0; 2])])
}

/// Where a place on the film lies when the bend of the lens is taken out.
pub fn straightened(survey: &Survey, size: [f64; 2], at: Point) -> Point {
    lens_of(survey, size).and_then(|[bent, straight]| straight.seen(bent.direction(at))).unwrap_or(at)
}

/// The other way: from the straight picture to the film as it was.
pub fn bent(survey: &Survey, size: [f64; 2], at: Point) -> Point {
    lens_of(survey, size).and_then(|[bent, straight]| bent.seen(straight.direction(at))).unwrap_or(at)
}
