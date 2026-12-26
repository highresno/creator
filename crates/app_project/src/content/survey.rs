use app_geom::Point;
use app_geom::space::{Space, Spot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How the camera of a film moved, and where some points of it are in the room. Frames are counted in the film's own rate
/// and places on it in its pixels. The room has a size and a floor of its own, until `lay` puts it into the comp.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Survey {
    /// `None` = nothing is worked out yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<FilmLens>,
    /// It stood on a tripod. Then nobody knows how far away anything is.
    #[serde(default)]
    pub only_turns: bool,
    /// From how different angles the points were seen, in degrees.
    #[serde(default)]
    pub angle: f64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stands: BTreeMap<i64, Stand>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<RoomPoint>,
    /// The name under which what was followed is kept on the disk. The numbers of the points are from there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub followed: Option<Box<str>>,
    /// How many times he has asked for it, so that asking is something he can undo.
    #[serde(default, skip_serializing_if = "is_none_yet")]
    pub asked: u32,
    /// Points he has taken away. They count no more the next time it is worked out.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub dropped: BTreeSet<u32>,
    /// Points of his own: where they are on the film, in the frames he has said it for.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<u32, BTreeMap<i64, Point>>,
    /// Points that lie on the floor. The first of them is the middle of the comp.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floor: Vec<u32>,
    /// Two points he knows how far it is between. How far is a value beside this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lay: Option<RoomLay>,
}

fn is_none_yet(count: &u32) -> bool {
    *count == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilmLens {
    /// The focal length, in widths of the picture.
    pub reach: f64,
    /// How much farther out than on a straight picture the corners are, as `lens_straighten` counts it.
    pub bend: [f64; 2],
}

/// Where the camera stood in a frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub at: Spot,
    /// Its own right, down and forward.
    pub axes: [Spot; 3],
    /// How many pixels of the film the points are off there.
    pub error: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomPoint {
    pub id: u32,
    pub at: Spot,
    pub error: f32,
    /// The first and the last frame it was seen in.
    pub seen: [i64; 2],
}

/// How the room lies in a comp: what its own axes are there, how much larger it is, and which place of its own is where.
/// It grows and turns about that place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomLay {
    pub axes: [Spot; 3],
    pub scale: f64,
    pub from: Spot,
    pub at: Spot,
}

impl RoomLay {
    pub fn point(&self, at: Spot) -> Spot {
        self.space().point([0, 1, 2].map(|i| (at[i] - self.from[i]) * self.scale))
    }

    /// Without the size: a camera has none.
    fn space(&self) -> Space {
        let [x, y, z] = self.axes;
        Space { x, y, z, at: self.at }
    }
}

impl Survey {
    /// How it lies in the comp when it is this many pixels between the two points he has said a length for.
    pub fn lay_with(&self, length: f64) -> Option<RoomLay> {
        let lay = self.lay?;
        let place = |id: u32| self.points.iter().find(|p| p.id == id).map(|p| p.at);
        let scale = self.length.and_then(|[a, b]| {
            let (a, b) = (place(a)?, place(b)?);
            let far = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt();
            (far > 1e-9 && length > 0.0).then(|| length / far)
        });
        Some(RoomLay { scale: scale.unwrap_or(lay.scale), ..lay })
    }

    /// Where the camera is in the comp. Between two frames it is on its way, and past what is known it stands still.
    pub fn camera(&self, lay: &RoomLay, frame: f64) -> Option<Space> {
        let before = self.stands.range(..=(frame + 1e-6).floor() as i64).next_back();
        let after = self.stands.range((frame - 1e-6).ceil() as i64..).next();
        let stand = match (before, after) {
            (Some((a, from)), Some((b, to))) if a < b => from.towards(to, (frame - *a as f64) / (b - a) as f64),
            (Some((_, only)), _) | (None, Some((_, only))) => *only,
            (None, None) => return None,
        };
        let (space, [x, y, z]) = (lay.space(), stand.axes);
        let turned = [x, y, z].map(|axis| space.direction(axis));
        Some(Space { x: turned[0], y: turned[1], z: turned[2], at: lay.point(stand.at) })
    }

    /// Where a point is in the comp.
    pub fn spot(&self, lay: &RoomLay, id: u32) -> Option<Spot> {
        let point = self.points.iter().find(|p| p.id == id)?;
        Some(lay.point(point.at))
    }

    /// Well formed: real numbers.
    pub fn is_fine(&self) -> bool {
        let fine = |numbers: &[f64]| numbers.iter().all(|n| n.is_finite());
        let stands = self.stands.values().all(|s| fine(&s.at) && fine(s.axes.as_flattened()) && s.error.is_finite());
        let points = self.points.iter().all(|p| fine(&p.at) && p.error.is_finite());
        let marks = self.marks.values().flat_map(BTreeMap::values).all(|at| fine(at));
        let lens = self.lens.is_none_or(|l| fine(&l.bend) && l.reach.is_finite() && l.reach > 0.0);
        let lay =
            self.lay.is_none_or(|l| fine(l.axes.as_flattened()) && fine(&l.at) && fine(&l.from) && l.scale.is_finite());
        stands && points && marks && lens && lay && self.angle.is_finite()
    }
}

impl Stand {
    /// Two frames are so near each other that straight across is as good as a turn, once the axes are square again.
    fn towards(&self, to: &Self, part: f64) -> Self {
        let mix = |a: Spot, b: Spot| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part);
        let [x, y, z] = [0, 1, 2].map(|i| mix(self.axes[i], to.axes[i]));
        let square = Space { x, y, z, at: [0.0; 3] }.squared();
        Self { at: mix(self.at, to.at), axes: [square.x, square.y, square.z], error: self.error.max(to.error) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: [Spot; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn the_camera_goes_from_frame_to_frame_and_stands_still_past_them() {
        let stand = |x: f64, axes| Stand { at: [x, 0.0, 0.0], axes, error: 0.2 };
        let aside = [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        let lay = RoomLay { axes: AHEAD, scale: 100.0, from: [0.0; 3], at: [960.0, 540.0, 0.0] };
        let stands = BTreeMap::from([(10, stand(0.0, AHEAD)), (14, stand(1.0, aside))]);
        let survey = Survey { stands, lay: Some(lay), ..Survey::default() };
        let x = |frame| survey.camera(&lay, frame).map(|c| c.at[0]);
        assert_eq!([x(0.0), x(10.0), x(12.0), x(14.0), x(90.0)], [960.0, 960.0, 1010.0, 1060.0, 1060.0].map(Some));
        let half = survey.camera(&lay, 12.0).unwrap_or(Space::IDENTITY);
        let long = half.z.iter().map(|n| n * n).sum::<f64>();
        assert!((long - 1.0).abs() < 1e-9 && (half.z[0] - half.z[2]).abs() < 1e-9, "{half:?}");
        assert!(survey.is_fine() && Survey::default().camera(&lay, 0.0).is_none());
    }
}
