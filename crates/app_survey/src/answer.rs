use crate::FIRST_MARK;
use crate::kept::Followed;
use app_geom::space::{Spot, View};
use app_project::content::{FilmLens, RoomLay, RoomPoint, Stand, Survey};
use app_solve::{Lay, Lens, Motion, Place, Pose, Room, Sight, SolveFault, Solved};
use std::collections::BTreeMap;

/// More are not kept in the project: nobody can pick among so many.
const MOST: usize = 1500;

/// So far from a line, as a part of how long it is, some point must be for the lean of a floor to be known.
const ASIDE: f64 = 0.03;

/// Works out the camera from what was followed, without the points he has taken away. What he said of the floor and the
/// size goes on for the points that are still there. `size` = the comp.
pub fn solve(
    followed: &Followed,
    old: &Survey,
    size: [f64; 2],
    is_stopped: &(dyn Fn() -> bool + Sync),
) -> Result<Survey, SolveFault> {
    let mut frames = followed.frames.clone();
    frames.iter_mut().for_each(|seen| seen.retain(|s| !old.dropped.contains(&s.point)));
    let by_hand = frames.iter().flatten().map(|s| s.point).filter(|p| *p >= FIRST_MARK).collect();
    let sight = Sight { size: followed.size.map(f64::from), frames, by_hand };
    let solved = app_solve::solve(&sight, is_stopped)?;
    let mut new = Survey {
        lens: Some(FilmLens { reach: solved.lens.reach / solved.lens.size[0], bend: solved.lens.bend_at_corner() }),
        only_turns: solved.motion == Motion::Turned,
        angle: solved.angle,
        stands: stands(&solved, followed.first),
        points: points(&solved, &sight, followed.first),
        lay: None,
        ..old.clone()
    };
    new.lay = lay(&new, followed.size.map(f64::from), size);
    new.lay = crate::again::settled(old, &new).or(new.lay);
    Ok(new)
}

fn stands(solved: &Solved, first: i64) -> BTreeMap<i64, Stand> {
    let all = (first..).zip(solved.poses.iter().zip(&solved.errors));
    let one = |(frame, (pose, error)): (i64, (&Option<Pose>, &Option<f64>))| {
        let Pose { at, axes } = (*pose)?;
        Some((frame, Stand { at, axes, error: error.unwrap_or(0.0) as f32 }))
    };
    all.filter_map(one).collect()
}

/// His own, and of the others those that were seen the longest.
fn points(solved: &Solved, sight: &Sight, first: i64) -> Vec<RoomPoint> {
    let mut seen: BTreeMap<u32, [i64; 2]> = BTreeMap::new();
    for (frame, points) in (first..).zip(&sight.frames) {
        for point in points {
            seen.entry(point.point).or_insert([frame; 2])[1] = frame;
        }
    }
    let one = |place: &Place| {
        let seen = *seen.get(&place.point)?;
        Some(RoomPoint { id: place.point, at: place.at, error: place.error as f32, seen })
    };
    let mut all: Vec<_> = solved.places.iter().filter_map(one).collect();
    all.sort_by_key(|p| (p.id < FIRST_MARK, p.seen[0] - p.seen[1]));
    all.truncate(MOST);
    all.sort_by_key(|p| p.id);
    all
}

/// How the room lies in a comp of this size, by the floor and the length he has said. `None` = nothing is worked out.
pub fn lay(survey: &Survey, film: [f64; 2], size: [f64; 2]) -> Option<RoomLay> {
    let lens = survey.lens?;
    let place = |p: &RoomPoint| Place { point: p.id, at: p.at, error: f64::from(p.error) };
    // A film fills the width of the comp, until he makes it another size.
    let solved = Solved {
        motion: if survey.only_turns { Motion::Turned } else { Motion::Moved },
        lens: Lens { size: film, reach: lens.reach * film[0], bend: [0.0; 2] },
        poses: survey.stands.values().map(|s| Some(Pose { at: s.at, axes: s.axes })).collect(),
        errors: Vec::new(),
        places: survey.points.iter().map(place).collect(),
        angle: survey.angle,
    };
    let away = View::distance_for(lens.reach * app_geom::space::FILM_WIDTH, size[0]);
    let lay = Lay::of(&solved, &Room { floor: survey.floor.clone(), length: None }, size, away);
    let (axes, scale, [from, at]) = lay.parts();
    // How large it is does not change with the floor.
    let scale = survey.lay.map_or(scale, |now| now.scale);
    Some(RoomLay { axes, scale, from, at })
}

/// These points can be a floor: there are enough of them, and they do not lie on one line.
pub fn is_floor(survey: &Survey, points: &[u32]) -> bool {
    let spots: Vec<Spot> =
        points.iter().filter_map(|id| Some(survey.points.iter().find(|p| p.id == *id)?.at)).collect();
    let less = |a: Spot, b: Spot| [0, 1, 2].map(|i| a[i] - b[i]);
    let long = |v: Spot| v.iter().map(|n| n * n).sum::<f64>().sqrt();
    let Some(first) = spots.first() else { return false };
    let away = |s: &&Spot| long(less(**s, *first));
    let Some(far) = spots.iter().max_by(|a, b| away(a).total_cmp(&away(b))) else { return false };
    let along = less(*far, *first);
    let aside = |s: &Spot| {
        let v = less(*s, *first);
        long([along[1] * v[2] - along[2] * v[1], along[2] * v[0] - along[0] * v[2], along[0] * v[1] - along[1] * v[0]])
    };
    let widest = spots.iter().map(aside).fold(0.0, f64::max);
    spots.len() >= 3 && widest > ASIDE * long(along).powi(2)
}
