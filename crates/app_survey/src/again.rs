//! What he has done with a room must still be there when the camera is worked out once more.

use crate::FIRST_MARK;
use crate::kept::Followed;
use app_geom::Point;
use app_geom::space::{Space, Spot};
use app_project::content::{RoomLay, Stand, Survey};
use std::collections::BTreeMap;

/// Two points this near each other on the film, in its pixels, are the same place.
const SAME: f64 = 2.0;
/// Fewer frames in common say too little of how the two rooms lie.
const ENOUGH: usize = 3;

/// The solver gives each answer a room of its own. This one lies as the last one did, by where the camera was, so what
/// he has put into it stays on its place in the film. The floor is not laid once more either: with one point less it would
/// have another middle, and all of it would jump. `None` = there was no answer before.
pub(crate) fn settled(old: &Survey, new: &Survey) -> Option<RoomLay> {
    let was = old.lay?;
    let both: Vec<_> = new.stands.iter().filter_map(|(frame, to)| Some((old.stands.get(frame)?, to))).collect();
    if both.len() < ENOUGH {
        return None;
    }
    let before: Vec<Spot> = both.iter().map(|(from, _)| was.point(from.at)).collect();
    let after: Vec<Spot> = both.iter().map(|(_, to)| to.at).collect();
    let (middle, from) = (mean(&before), mean(&after));
    let (wide, narrow) = (spread(&before, middle), spread(&after, from));
    // A camera that stood still says nothing about how large the room is.
    let has_moved = !new.only_turns && !old.only_turns && narrow > 1e-9 && wide > 0.0;
    let scale = if has_moved { wide / narrow } else { was.scale };
    let axes = turn(&was, &both)?;
    // A length he has said makes the room larger about this place, so it must be the same one as before.
    let away = Space { x: axes[0], y: axes[1], z: axes[2], at: middle }.inverse()?.point(was.at);
    let from = [0, 1, 2].map(|i| from[i] + away[i] / scale);
    (scale > 0.0).then_some(RoomLay { axes, scale, from, at: was.at })
}

fn mean(spots: &[Spot]) -> Spot {
    [0, 1, 2].map(|i| spots.iter().map(|s| s[i]).sum::<f64>() / spots.len().max(1) as f64)
}

fn spread(spots: &[Spot], middle: Spot) -> f64 {
    let far = |s: &Spot| (0..3).map(|i| (s[i] - middle[i]).powi(2)).sum::<f64>();
    (spots.iter().map(far).sum::<f64>() / spots.len().max(1) as f64).sqrt()
}

/// The turn that lays the new cameras on the old, on average.
fn turn(was: &RoomLay, both: &[(&Stand, &Stand)]) -> Option<[Spot; 3]> {
    let room = Space { x: was.axes[0], y: was.axes[1], z: was.axes[2], at: [0.0; 3] };
    let mut sum = [[0.0; 3]; 3];
    for (old, new) in both {
        for (from, to) in old.axes.iter().zip(&new.axes) {
            let from = room.direction(*from);
            sum.iter_mut().zip(to).for_each(|(axis, part)| axis.iter_mut().zip(from).for_each(|(n, f)| *n += f * part));
        }
    }
    let count = both.len() as f64;
    let [x, y, z] = sum.map(|axis| axis.map(|n| n / count));
    let square = Space { x, y, z, at: [0.0; 3] }.squared();
    let axes = [square.x, square.y, square.z];
    axes.as_flattened().iter().all(|n| n.is_finite()).then_some(axes)
}

/// When the film is followed once more its points get other numbers. What he has said about the old ones then goes for
/// the new ones that are on the same places of the film.
pub fn carried(old: &Followed, new: &Followed, survey: &Survey) -> Survey {
    let said = survey.dropped.iter().chain(&survey.floor).chain(survey.length.iter().flatten());
    let said: std::collections::BTreeSet<u32> = said.copied().filter(|id| *id < FIRST_MARK).collect();
    let mut nearest: BTreeMap<u32, (f64, u32)> = BTreeMap::new();
    for (frame, seen) in (old.first..).zip(&old.frames) {
        let there = usize::try_from(frame - new.first).ok().and_then(|n| new.frames.get(n));
        for point in seen.iter().filter(|s| said.contains(&s.point)) {
            let far = |at: Point| (at[0] - point.at[0]).hypot(at[1] - point.at[1]);
            let near = there.into_iter().flatten().filter(|s| s.point < FIRST_MARK);
            let near = near.map(|s| (far(s.at), s.point)).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some(near) = near.filter(|(far, _)| *far < SAME) else { continue };
            let best = nearest.entry(point.point).or_insert(near);
            if near.0 < best.0 {
                *best = near;
            }
        }
    }
    let now = |id: u32| if id < FIRST_MARK { nearest.get(&id).map(|(_, new)| *new) } else { Some(id) };
    let length = survey.length.and_then(|[a, b]| Some([now(a)?, now(b)?])).filter(|[a, b]| a != b);
    Survey {
        dropped: survey.dropped.iter().filter_map(|id| now(*id)).collect(),
        floor: survey.floor.iter().filter_map(|id| now(*id)).collect(),
        length,
        ..survey.clone()
    }
}

/// A length is said between two points. When one of them is gone the room keeps the size it had: it was shown `larger`
/// times as large as it is without the length.
pub fn kept_size(survey: &mut Survey, larger: f64) {
    let is_there = |id: &u32| survey.points.iter().any(|p| p.id == *id);
    if survey.length.is_some_and(|both| !both.iter().all(is_there)) {
        survey.length = None;
        if let Some(lay) = &mut survey.lay {
            lay.scale *= larger;
        }
    }
}

/// The answer in the project as it is now. What he has said since he asked stands. `film` and `comp` are their sizes.
pub fn joined(now: &Survey, asked: &Survey, answer: &Survey, film: [f64; 2], comp: [f64; 2]) -> Survey {
    let mut new = Survey { asked: now.asked, ..answer.clone() };
    if now.dropped != asked.dropped {
        new.dropped.clone_from(&now.dropped);
    }
    if now.marks != asked.marks {
        new.marks.clone_from(&now.marks);
    }
    if now.length != asked.length {
        new.length = now.length;
    }
    if now.floor != asked.floor {
        new.floor.clone_from(&now.floor);
        new.lay = crate::lay(&new, film, comp);
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_solve::Seen;

    fn stand(at: Spot) -> Stand {
        Stand { at, axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], error: 0.1 }
    }

    #[test]
    fn a_new_answer_lies_where_the_last_one_did() {
        let axes = stand([0.0; 3]).axes;
        let lay = RoomLay { axes, scale: 100.0, from: [0.0; 3], at: [500.0, 0.0, 0.0] };
        let way = |f: i64| [f as f64, (f * f) as f64 * 0.1, 0.0];
        let stands = (0..9).map(|f| (f, stand(way(f)))).collect();
        let old = Survey { lay: Some(lay), stands, ..Survey::default() };
        // The same way, but the room is half as large and turned a quarter.
        let turned = |[x, y, z]: Spot| [-y / 2.0, x / 2.0, z / 2.0];
        let axes = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let stands = (0..9).map(|f| (f, Stand { at: turned(way(f)), axes, error: 0.1 })).collect();
        let new = Survey { lay: Some(lay), stands, ..Survey::default() };
        let now = settled(&old, &new).map(|lay| lay.point(turned([3.0, 7.0, 2.0])));
        let off = now.map(|now| (0..3).map(|i| (now[i] - lay.point([3.0, 7.0, 2.0])[i]).abs()).sum::<f64>());
        assert!(off.is_some_and(|off| off < 1e-6), "{now:?}");
        assert!(settled(&Survey::default(), &new).is_none());
        // Also when a length he has said makes it three times as large.
        let larger = |lay: RoomLay| RoomLay { scale: lay.scale * 3.0, ..lay };
        let now = settled(&old, &new).map(|now| larger(now).point(turned([3.0, 7.0, 2.0])));
        let was = larger(lay).point([3.0, 7.0, 2.0]);
        assert!(now.is_some_and(|now| (0..3).all(|i| (now[i] - was[i]).abs() < 1e-6)), "{now:?} {was:?}");
    }

    #[test]
    fn what_he_said_of_a_point_goes_for_the_one_on_its_place() {
        let film = |points: &[(u32, Point)]| Followed {
            first: 4,
            size: [100, 100],
            frames: vec![points.iter().map(|(point, at)| Seen { point: *point, at: *at }).collect()],
        };
        let old = film(&[(1, [10.0, 10.0]), (2, [50.0, 50.0]), (3, [80.0, 10.0])]);
        let new = film(&[(7, [10.5, 10.0]), (8, [80.0, 11.0]), (9, [56.0, 50.0])]);
        let said =
            Survey { dropped: [1, 2].into(), floor: vec![3, 2, FIRST_MARK], length: Some([1, 3]), ..Survey::default() };
        let now = carried(&old, &new, &said);
        assert_eq!((now.dropped, now.floor, now.length), ([7].into(), vec![8, FIRST_MARK], Some([7, 8])));
    }
}
