//! A made camera films made points, so the right answer is known.

use app_solve::{Lens, Motion, Pose, Seen, Sight, SolveFault, Solved, solve};
use nalgebra::{Rotation3, Vector3};
use std::collections::BTreeSet;

const SIZE: [f64; 2] = [1280.0, 720.0];

/// The same row of numbers each time, from 0 to 1.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }

    /// Mostly within `size` of 0.
    fn miss(&mut self, size: f64) -> f64 {
        (self.roll() + self.roll() + self.roll() + self.roll() - 2.0) * size * 1.7
    }
}

fn pose(turn: [f64; 3], at: [f64; 3]) -> Pose {
    let turn = Rotation3::from_euler_angles(turn[0], turn[1], turn[2]);
    let row = |i: usize| [turn[(i, 0)], turn[(i, 1)], turn[(i, 2)]];
    Pose { at, axes: [row(0), row(1), row(2)] }
}

/// 600 points in a room, seen 0.2 px wrong. Those from 1000 up walk about by themselves.
fn film(lens: &Lens, way: &[Pose], walkers: u32) -> Sight {
    let mut dice = Dice(7);
    let mut room: Vec<(u32, Vector3<f64>)> = Vec::new();
    for point in (0..600).chain(1000..1000 + walkers) {
        let at = Vector3::new(dice.roll() * 16.0 - 8.0, dice.roll() * 8.0 - 4.0, dice.roll() * 10.0 + 4.0);
        room.push((point, at));
    }
    let mut frames = Vec::new();
    for (frame, pose) in way.iter().enumerate() {
        let mut seen = Vec::new();
        for (point, at) in &room {
            let walked = if *point >= 1000 { frame as f64 * 0.03 } else { 0.0 };
            let place = pose.from_here((at + Vector3::new(walked, 0.0, 0.0)).into());
            let Some(at) = lens.seen(place) else { continue };
            let at = at.map(|v| v + dice.miss(0.2));
            if (0.0..SIZE[0]).contains(&at[0]) && (0.0..SIZE[1]).contains(&at[1]) {
                seen.push(Seen { point: *point, at });
            }
        }
        frames.push(seen);
    }
    Sight { size: SIZE, frames, by_hand: BTreeSet::new() }
}

fn walk() -> Vec<Pose> {
    (0..80)
        .map(|frame| {
            let t = f64::from(frame) / 80.0;
            pose([0.05 * (t * 5.0).sin(), 0.25 * t, 0.02 * t], [2.0 * t, 0.2 * (t * 6.0).sin(), 0.8 * t])
        })
        .collect()
}

fn answer(sight: &Sight) -> Result<Solved, SolveFault> {
    solve(sight, &|| false)
}

/// How long the made way is against the real one, and how far off it is at the worst, as a part of the way.
fn compare(solved: &Solved, way: &[Pose]) -> f64 {
    let first = way[0];
    let real: Vec<Vector3<f64>> = way.iter().map(|p| first.from_here(p.at).into()).collect();
    let made: Vec<Vector3<f64>> = solved.poses.iter().flatten().map(|p| p.at.into()).collect();
    assert_eq!(made.len(), real.len(), "every frame has a camera");
    let scale = real.iter().zip(&made).map(|(r, m)| r.dot(m)).sum::<f64>() / made.iter().map(|m| m.dot(m)).sum::<f64>();
    let worst = real.iter().zip(&made).map(|(r, m)| (r - m * scale).norm()).fold(0.0, f64::max);
    worst / real.last().map_or(1.0, |r| r.norm())
}

#[test]
fn a_walk_through_a_room_is_found_again() -> Result<(), SolveFault> {
    let lens = Lens { size: SIZE, reach: 1000.0, bend: [-0.12, 0.03] };
    let way = walk();
    let solved = answer(&film(&lens, &way, 0))?;
    assert_eq!(solved.motion, Motion::Moved);
    assert!((solved.lens.reach / 1000.0 - 1.0).abs() < 0.01, "{:?}", solved.lens);
    assert!((solved.lens.bend[0] + 0.12).abs() < 0.02, "{:?}", solved.lens);
    assert!(compare(&solved, &way) < 0.01, "{}", compare(&solved, &way));
    assert!(solved.errors.iter().all(|e| e.is_some_and(|e| e < 0.4)), "{:?}", solved.errors);
    assert!(solved.angle > 3.0, "{}", solved.angle);
    Ok(())
}

#[test]
fn what_walks_by_itself_does_not_pull_the_camera_along() -> Result<(), SolveFault> {
    let lens = Lens { size: SIZE, reach: 900.0, bend: [0.0; 2] };
    let way = walk();
    let solved = answer(&film(&lens, &way, 200))?;
    assert!(compare(&solved, &way) < 0.02, "{}", compare(&solved, &way));
    let walkers = solved.places.iter().filter(|p| p.point >= 1000).count();
    assert!(walkers < 40, "{walkers} walkers were taken for the room");
    Ok(())
}

#[test]
fn a_camera_on_a_tripod_only_turns() -> Result<(), SolveFault> {
    let lens = Lens { size: SIZE, reach: 1100.0, bend: [-0.08, 0.0] };
    let way: Vec<Pose> = (0..80)
        .map(|frame| f64::from(frame) / 80.0)
        .map(|t| pose([0.12 * (t * 4.0).sin(), 0.6 * t, 0.0], [0.0; 3]))
        .collect();
    let solved = answer(&film(&lens, &way, 0))?;
    assert_eq!(solved.motion, Motion::Turned);
    assert!((solved.lens.reach / 1100.0 - 1.0).abs() < 0.02, "{:?}", solved.lens);
    assert!((solved.lens.bend[0] + 0.08).abs() < 0.03, "{:?}", solved.lens);
    for (pose, real) in solved.poses.iter().zip(&way) {
        let pose = pose.ok_or(SolveFault::NoAgreement)?;
        assert_eq!(pose.at, [0.0; 3]);
        let forward = way[0].from_here([0, 1, 2].map(|i| way[0].at[i] + real.axes[2][i]));
        let off = (Vector3::from(forward) - Vector3::from(pose.axes[2])).norm();
        assert!(off < 0.02, "{off}");
    }
    Ok(())
}

#[test]
fn a_camera_that_stands_still_has_a_usual_lens() -> Result<(), SolveFault> {
    let lens = Lens { size: SIZE, reach: 1500.0, bend: [0.0; 2] };
    let solved = answer(&film(&lens, &[pose([0.0; 3], [0.0; 3]); 50], 0))?;
    assert_eq!(solved.motion, Motion::Turned);
    assert!((0.8..2.0).contains(&(solved.lens.reach / SIZE[0])), "{:?}", solved.lens);
    Ok(())
}

#[test]
fn a_point_he_placed_is_kept_and_placed() -> Result<(), SolveFault> {
    let lens = Lens { size: SIZE, reach: 1000.0, bend: [0.0; 2] };
    let way = walk();
    let mut sight = film(&lens, &way, 0);
    // Seen in three frames only, far between.
    let place = [0.5, 0.3, 7.0];
    for frame in [5, 40, 75] {
        let at = lens.seen(way[frame].from_here(place)).ok_or(SolveFault::NoAgreement)?;
        sight.frames[frame].push(Seen { point: 5000, at });
    }
    sight.by_hand.insert(5000);
    let solved = answer(&sight)?;
    assert!(solved.places.iter().any(|p| p.point == 5000 && p.error < 1.0), "his point is gone");
    Ok(())
}

#[test]
fn too_little_to_go_on_is_said_so() {
    let sight = Sight { size: SIZE, frames: vec![Vec::new(); 30], by_hand: BTreeSet::new() };
    assert_eq!(solve(&sight, &|| false), Err(SolveFault::TooFewPoints));
    assert_eq!(solve(&Sight::default(), &|| false), Err(SolveFault::TooShort));
    let lens = Lens { size: SIZE, reach: 1000.0, bend: [0.0; 2] };
    assert_eq!(solve(&film(&lens, &walk(), 0), &|| true), Err(SolveFault::Stopped));
}
