//! A camera on a tripod: it turned, and stood still. Then only directions can be known.

use crate::lens::slopes;
use crate::picks::{places, shared};
use crate::{Lens, Motion, Place, Seen, Sight, SolveFault, Solved, middle, pose_of};
use nalgebra::{DMatrix, DVector, Matrix2, Matrix3, Matrix3x2, Rotation3, Vector2, Vector3};
use std::collections::BTreeMap;

/// Past this many pixels a point counts for less and less.
const DOUBT: f64 = 1.0;

type Turn = Matrix3<f64>;

/// What is being worked out.
#[derive(Clone)]
struct State {
    lens: Lens,
    turns: Vec<Turn>,
    ways: Vec<Vector3<f64>>,
}

/// Pick, way, where it was seen.
type Sighting = (usize, usize, Vector2<f64>);

pub fn solve(sight: &Sight, picks: &[usize]) -> Result<Solved, SolveFault> {
    let frames: Vec<&Vec<Seen>> = picks.iter().filter_map(|p| sight.frames.get(*p)).collect();
    let mut count: BTreeMap<u32, usize> = BTreeMap::new();
    frames.iter().flat_map(|f| f.iter()).for_each(|s| *count.entry(s.point).or_default() += 1);
    let points: BTreeMap<u32, usize> =
        count.into_iter().filter(|(_, n)| *n >= 2).enumerate().map(|(i, (point, _))| (point, i)).collect();
    if frames.len() < 2 || points.len() < 12 {
        return Err(SolveFault::TooFewPoints);
    }
    let sightings: Vec<Sighting> = frames
        .iter()
        .enumerate()
        .flat_map(|(pick, seen)| {
            let points = &points;
            seen.iter().filter_map(move |s| Some((pick, *points.get(&s.point)?, Vector2::from(s.at))))
        })
        .collect();
    let guess = |wide: f64| {
        let lens = Lens { size: sight.size, reach: sight.size[0] * wide, bend: [0.0; 2] };
        let mut state = first_guess(lens, &frames, &sightings, points.len());
        let cost = better(&mut state, &sightings, 6);
        (cost, state)
    };
    let guesses = [0.5, 0.8, 1.3, 2.2, 4.0].map(guess);
    let best = guesses.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    let (_, mut state) = best.ok_or(SolveFault::NoAgreement)?;
    better(&mut state, &sightings, 60);
    let wide = state.lens.reach / sight.size[0];
    if !(0.2..30.0).contains(&wide) {
        return Err(SolveFault::NoAgreement);
    }
    Ok(every_frame(sight, picks, &points, &state))
}

/// Each frame turned from the one before it, and each way the middle of how it was seen.
fn first_guess(lens: Lens, frames: &[&Vec<Seen>], sightings: &[Sighting], ways: usize) -> State {
    let mut turns = vec![Turn::identity()];
    for pair in frames.windows(2) {
        let [before, after] = pair else { continue };
        let before = places(before);
        let pairs: Vec<_> = shared(&before, after).map(|(a, b)| (unit(&lens, a), unit(&lens, b))).collect();
        let step = turn_between(&pairs, lens.reach);
        let last = turns.last().copied().unwrap_or_else(Turn::identity);
        turns.push(step * last);
    }
    let mut sums = vec![Vector3::zeros(); ways];
    for (pick, way, at) in sightings {
        if let (Some(turn), Some(sum)) = (turns.get(*pick), sums.get_mut(*way)) {
            *sum += turn.transpose() * unit(&lens, (*at).into());
        }
    }
    let ways = sums.into_iter().map(|s| s.try_normalize(1e-9).unwrap_or_else(Vector3::z)).collect();
    State { lens, turns, ways }
}

fn unit(lens: &Lens, at: [f64; 2]) -> Vector3<f64> {
    Vector3::from(lens.direction(at)).normalize()
}

/// The turn that takes the first of each pair to the second. What does not fit counts for less in each round.
fn turn_between(pairs: &[(Vector3<f64>, Vector3<f64>)], reach: f64) -> Turn {
    let mut turn = Turn::identity();
    let mut weights = vec![1.0; pairs.len()];
    for _ in 0..12 {
        let sum = pairs.iter().zip(&weights).fold(Matrix3::zeros(), |sum, ((a, b), w)| sum + b * a.transpose() * *w);
        let parts = sum.svd(true, true);
        let (Some(u), Some(v)) = (parts.u, parts.v_t) else { break };
        let side = if (u * v).determinant() < 0.0 { -1.0 } else { 1.0 };
        turn = u * Matrix3::from_diagonal(&Vector3::new(1.0, 1.0, side)) * v;
        let missed: Vec<f64> = pairs.iter().map(|(a, b)| (turn * a - b).norm() * reach).collect();
        let usual = middle(missed.iter().copied()).max(0.2);
        weights = missed.iter().map(|m| 1.0 / (1.0 + (m / usual).powi(4))).collect();
    }
    turn
}

fn cost(state: &State, sightings: &[Sighting]) -> f64 {
    let one = |(pick, way, at): &Sighting| {
        let place = state.turns.get(*pick)? * state.ways.get(*way)?;
        let missed = (Vector2::from(state.lens.seen(place.into())?) - at).norm_squared();
        Some((missed / DOUBT / DOUBT).ln_1p())
    };
    // One behind the camera is as wrong as can be.
    let usual = far_from_usual(&state.lens);
    let odd = usual[0].powi(2) * USUAL[0] + usual[1].powi(2) * USUAL[1];
    odd + sightings.iter().map(|s| one(s).unwrap_or(20.0)).sum::<f64>()
}

/// How much a usual lens is preferred: a few points outweigh it, but a camera that stood quite still says nothing else.
const USUAL: [f64; 2] = [1.0, 100.0];

fn far_from_usual(lens: &Lens) -> [f64; 2] {
    [(lens.reach / (lens.size[0] * 1.2)).ln(), lens.bend[0]]
}

/// Two directions across a third.
fn across(way: &Vector3<f64>) -> Matrix3x2<f64> {
    let other = if way.x.abs() < 0.7 { Vector3::x() } else { Vector3::y() };
    let a = way.cross(&other).normalize();
    Matrix3x2::from_columns(&[a, way.cross(&a)])
}

/// Levenberg and Marquardt, with the ways taken out of the sum, since each of them stands alone. Gives how wrong it still is.
fn better(state: &mut State, sightings: &[Sighting], rounds: usize) -> f64 {
    let mut by_way: Vec<Vec<&Sighting>> = vec![Vec::new(); state.ways.len()];
    for sighting in sightings {
        if let Some(own) = by_way.get_mut(sighting.1) {
            own.push(sighting);
        }
    }
    let mut now = cost(state, sightings);
    let mut damp = 1e-3;
    for _ in 0..rounds {
        let mut done = false;
        for _ in 0..8 {
            let Some(next) = step(state, &by_way, damp) else {
                damp *= 10.0;
                continue;
            };
            let then = cost(&next, sightings);
            if then < now {
                done = (now - then) < now * 1e-7;
                *state = next;
                now = then;
                damp = (damp / 5.0).max(1e-9);
                break;
            }
            damp *= 6.0;
            done = damp > 1e8;
        }
        if done {
            break;
        }
    }
    now
}

/// Focal length and bend first, then three for each turn. The first turn stands still.
fn step(state: &State, by_way: &[Vec<&Sighting>], damp: f64) -> Option<State> {
    let size = 2 + 3 * (state.turns.len() - 1);
    let mut left = DMatrix::<f64>::zeros(size, size);
    let mut right = DVector::<f64>::zeros(size);
    for (i, (off, weight)) in far_from_usual(&state.lens).into_iter().zip(USUAL).enumerate() {
        left[(i, i)] += weight;
        right[i] -= off * weight;
    }
    let mut kept = Vec::with_capacity(by_way.len());
    for (way, sightings) in state.ways.iter().zip(by_way) {
        let axes = across(way);
        let mut own = Matrix2::<f64>::zeros();
        let mut own_right = Vector2::<f64>::zeros();
        // Where in the sum, and how it hangs together with this way.
        let mut mixed: Vec<(usize, Vector2<f64>)> = Vec::new();
        let mut lens_mixed = Matrix2::<f64>::zeros();
        for (pick, _, at) in sightings {
            let turn = state.turns.get(*pick)?;
            let place = turn * way;
            let Some(slopes) = slopes(&state.lens, &place) else { continue };
            let missed = at - slopes.seen;
            let weight = 1.0 / (1.0 + missed.norm_squared() / DOUBT / DOUBT);
            let of_lens = slopes.lens;
            let of_way = slopes.place * turn * axes;
            own += of_way.transpose() * of_way * weight;
            own_right += of_way.transpose() * missed * weight;
            lens_mixed += of_lens.transpose() * of_way * weight;
            let mut corner = left.view_mut((0, 0), (2, 2));
            corner += of_lens.transpose() * of_lens * weight;
            let mut top = right.rows_mut(0, 2);
            top += of_lens.transpose() * missed * weight;
            if *pick > 0 {
                let of_turn = slopes.place * -place.cross_matrix();
                let i = 2 + 3 * (pick - 1);
                let mut block = left.view_mut((i, i), (3, 3));
                block += of_turn.transpose() * of_turn * weight;
                let with_lens = of_turn.transpose() * of_lens * weight;
                let mut block = left.view_mut((i, 0), (3, 2));
                block += with_lens;
                let mut block = left.view_mut((0, i), (2, 3));
                block += with_lens.transpose();
                let mut part = right.rows_mut(i, 3);
                part += of_turn.transpose() * missed * weight;
                let with_way = of_turn.transpose() * of_way * weight;
                mixed.extend((0..3).map(|k| (i + k, with_way.row(k).transpose())));
            }
        }
        mixed.extend((0..2).map(|k| (k, lens_mixed.row(k).transpose())));
        own += Matrix2::identity() * (own.trace() * damp + 1e-9);
        let turned = own.try_inverse()?;
        for (i, a) in &mixed {
            let half = turned * a;
            right[*i] -= half.dot(&own_right);
            for (j, b) in &mixed {
                left[(*i, *j)] -= half.dot(b);
            }
        }
        kept.push((axes, turned, own_right, mixed));
    }
    for i in 0..size {
        left[(i, i)] += left[(i, i)].abs() * damp + 1e-9;
    }
    let change = left.cholesky()?.solve(&right);
    let mut next = state.clone();
    next.lens.reach *= change[0].clamp(-0.4, 0.4).exp();
    next.lens.bend[0] += change[1];
    for (pick, turn) in next.turns.iter_mut().enumerate().skip(1) {
        let i = 2 + 3 * (pick - 1);
        *turn = Rotation3::new(Vector3::new(change[i], change[i + 1], change[i + 2])).matrix() * *turn;
    }
    for (way, (axes, turned, own_right, mixed)) in next.ways.iter_mut().zip(kept) {
        let rest = mixed.iter().fold(own_right, |sum, (i, a)| sum - a * change[*i]);
        *way = (*way + axes * (turned * rest)).try_normalize(1e-9)?;
    }
    Some(next)
}

/// Also the frames between the picks, each from the ways that are known.
fn every_frame(sight: &Sight, picks: &[usize], points: &BTreeMap<u32, usize>, state: &State) -> Solved {
    let lens = state.lens;
    let mut missed_by: Vec<Vec<f64>> = vec![Vec::new(); state.ways.len()];
    let mut poses = Vec::with_capacity(sight.frames.len());
    let mut errors = Vec::with_capacity(sight.frames.len());
    for (frame, seen) in sight.frames.iter().enumerate() {
        let known: Vec<_> = seen.iter().filter_map(|s| Some((*points.get(&s.point)?, s.at))).collect();
        let pairs: Vec<_> =
            known.iter().filter_map(|(way, at)| Some((*state.ways.get(*way)?, unit(&lens, *at)))).collect();
        if pairs.len() < 6 {
            poses.push(None);
            errors.push(None);
            continue;
        }
        let pick = picks.iter().position(|p| *p == frame).and_then(|p| state.turns.get(p));
        let turn = pick.copied().unwrap_or_else(|| turn_between(&pairs, lens.reach));
        let mut missed = Vec::with_capacity(known.len());
        for (way, at) in &known {
            let place = state.ways.get(*way).and_then(|w| lens.seen((turn * w).into()));
            let far = place.map_or(f64::INFINITY, |p| (p[0] - at[0]).hypot(p[1] - at[1]));
            missed.push(far);
            if let Some(own) = missed_by.get_mut(*way) {
                own.push(far);
            }
        }
        poses.push(Some(pose_of(&turn, Vector3::zeros())));
        errors.push(Some(middle(missed.into_iter())));
    }
    let places = points.iter().filter_map(|(point, way)| {
        let at = (*state.ways.get(*way)?).into();
        let error = middle(missed_by.get(*way)?.iter().copied());
        (error < 3.0 || sight.by_hand.contains(point)).then_some(Place { point: *point, at, error })
    });
    Solved { motion: Motion::Turned, lens, poses, errors, places: places.collect(), angle: 0.0 }
}
