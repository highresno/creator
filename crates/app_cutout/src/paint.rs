//! What he painted on one picture, as the model is asked about it.

use crate::model::follow::{POINTS, Point};
use crate::pixels::Plane;
use app_project::content::HintStroke;

/// How sure it is where he has painted himself.
const SURE: f32 = 8.0;
/// So much of the width of a stroke is taken by its word. He paints roughly, and its side may be past the edge.
pub(crate) const CORE: f64 = 0.5;

/// Points along the strokes of one frame, no more than the model is asked about, with room for a few more.
pub(crate) fn points(strokes: &[&HintStroke], size: [u32; 2]) -> Vec<Point> {
    let most = (POINTS - 3) / strokes.len().clamp(1, POINTS - 3);
    let longest = f64::from(size[0].max(size[1])).max(1.0);
    // What he did last counts when there is not room for all.
    let strokes = strokes.iter().rev().take(POINTS - 3).rev();
    strokes.flat_map(|stroke| along(stroke, (longest * 0.06, most), size)).collect()
}

fn along(stroke: &HintStroke, (every, most): (f64, usize), size: [u32; 2]) -> Vec<Point> {
    let gap = |pair: &[[f64; 2]]| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]);
    let length: f64 = stroke.points.windows(2).map(gap).sum();
    let count = ((length / every).ceil() as usize).clamp(1, most.clamp(1, 6));
    let place = |[x, y]: [f64; 2]| [x / f64::from(size[0]), y / f64::from(size[1])].map(|v| v.clamp(0.0, 1.0) as f32);
    let at = |mut far: f64| {
        for pair in stroke.points.windows(2) {
            let gap = gap(pair);
            if far <= gap && gap > 0.0 {
                let part = far / gap;
                return std::array::from_fn(|n| pair[0][n] + (pair[1][n] - pair[0][n]) * part);
            }
            far -= gap;
        }
        stroke.points.last().copied().unwrap_or_default()
    };
    // In the middle of equal parts, so not on the ends, where he is most careless.
    (0..count).map(|n| (place(at(length * (n as f64 + 0.5) / count as f64)), !stroke.out)).collect()
}

/// Where he has painted it is as he says, and the last stroke wins. `plane` covers the whole picture, and `core` is how
/// much of the width of a stroke counts.
pub(crate) fn force(strokes: &[&HintStroke], size: [u32; 2], core: f64, plane: &mut Plane) {
    let [width, height] = plane.size;
    let scale = [width as f64 / f64::from(size[0]), height as f64 / f64::from(size[1])];
    for stroke in strokes {
        // The middle of a pixel is never further away than this, so the smallest click still hits one.
        let least = std::f64::consts::FRAC_1_SQRT_2 / scale[0].min(scale[1]);
        let reach = (stroke.size / 2.0 * core).max(least);
        let first = stroke.points.first().copied().unwrap_or_default();
        let ends = stroke.points.windows(2).map(|pair| (pair[0], pair[1])).chain([(first, first)]);
        for (a, b) in ends {
            let range = |n: usize, most: usize| {
                let low = ((a[n].min(b[n]) - reach) * scale[n]).floor().clamp(0.0, most as f64) as usize;
                low..((a[n].max(b[n]) + reach) * scale[n]).ceil().clamp(0.0, most as f64) as usize
            };
            for y in range(1, height) {
                for x in range(0, width) {
                    let at = [(x as f64 + 0.5) / scale[0], (y as f64 + 0.5) / scale[1]];
                    if from_line(at, a, b) <= reach {
                        let slot = &mut plane.data[y * width + x];
                        *slot = if stroke.out { slot.min(-SURE) } else { slot.max(SURE) };
                    }
                }
            }
        }
    }
}

fn from_line(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (line, own) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
    let length = line[0] * line[0] + line[1] * line[1];
    let part = if length > 0.0 { ((own[0] * line[0] + own[1] * line[1]) / length).clamp(0.0, 1.0) } else { 0.0 };
    (own[0] - line[0] * part).hypot(own[1] - line[1] * part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::tests::stroke;

    #[test]
    fn a_long_stroke_gives_points_along_it_and_a_click_gives_one() {
        let (long, click) = (stroke(0, false, &[[0.0, 270.0], [960.0, 270.0]]), stroke(0, true, &[[480.0, 0.0]]));
        let points = points(&[&long, &click], [960, 540]);
        assert_eq!(points.len(), 7);
        assert!(points[..6].iter().all(|(at, is_in)| *is_in && (at[1] - 0.5).abs() < 1e-6));
        assert!((points[0].0[0] - 1.0 / 12.0).abs() < 1e-6);
        assert_eq!(points[6], ([0.5, 0.0], false));
        let many: Vec<_> = (0..90).map(|_| stroke(0, false, &[[0.0, 0.0], [960.0, 540.0]])).collect();
        assert!(super::points(&many.iter().map(|s| &**s).collect::<Vec<_>>(), [960, 540]).len() <= POINTS - 3);
    }

    #[test]
    fn where_he_painted_it_is_as_he_says() {
        let mut plane = Plane::even([96, 54], -20.0);
        let (yes, no) = (stroke(0, false, &[[100.0, 270.0], [800.0, 270.0]]), stroke(0, true, &[[480.0, 270.0]]));
        force(&[&yes, &no], [960, 540], CORE, &mut plane);
        let at = |x: usize, y: usize| plane.data[y * 96 + x];
        assert_eq!((at(20, 27), at(48, 27), at(20, 40)), (SURE, -SURE, -20.0));
    }
}
