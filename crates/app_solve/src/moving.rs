//! A camera that went somewhere: openMVG finds its way through the picks, then every frame is placed among the points.

use crate::stand::{Pair, Stand, meet, widest};
use crate::{Lens, Motion, Place, Seen, Sight, SolveFault, Solved, middle, pose_of};
use nalgebra::{Matrix3, Point2, Point3, Rotation3, Vector3};
use openmvg_ba::{
    BundleAdjuster, BundleIntrinsic, BundleObservation, BundlePoint, BundlePose, BundleProblem, BundleView,
    IntrinsicVariables, NativeBundleAdjuster, PoseVariables, ResidualScale, RobustLoss, SolveConfig,
};
use openmvg_core::PixelThreshold;
use openmvg_core::camera::{Camera, RadialDistortion, TangentialDistortion};
use openmvg_core::model::{CameraIntrinsics, WorldToCameraPose};
use openmvg_sfm::model::{ImageMeta, IntrinsicPrior};
use openmvg_sfm::progress::SfmProgressSink;
use openmvg_sfm::{Dataset, FeatureId, FeatureMatch, Frontend, Incremental, IntrinsicId, Keypoint, ViewId, ViewPair};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// How many picks apart two pictures are compared.
const APART: [usize; 9] = [1, 2, 3, 4, 6, 8, 11, 15, 20];
/// Further off than this many pixels and a point is not where it was thought to be.
const LOST: f64 = 3.0;

/// What is known of the way: which frames, how the camera stood there, and the points.
struct Way {
    lens: Lens,
    stands: BTreeMap<usize, Stand>,
    places: BTreeMap<u32, Vector3<f64>>,
}

struct Stopper<'a>(&'a (dyn Fn() -> bool + Sync));

impl SfmProgressSink for Stopper<'_> {
    fn is_canceled(&self) -> bool {
        (self.0)()
    }
}

pub fn solve(sight: &Sight, picks: &[usize], is_stopped: &(dyn Fn() -> bool + Sync)) -> Result<Solved, SolveFault> {
    if picks.len() < 3 {
        return Err(SolveFault::TooFewPoints);
    }
    let mut best: Option<Solved> = None;
    // Most films are made with something between a wide and a long lens. The others only when that led nowhere.
    for wide in [1.2, 0.7, 2.2] {
        let found = first_way(sight, picks, wide, is_stopped);
        if is_stopped() {
            return Err(SolveFault::Stopped);
        }
        let Ok(way) = found else { continue };
        let solved = every_frame(sight, &finer(sight, way));
        if best.as_ref().is_none_or(|b| worth(&solved) > worth(b)) {
            best = Some(solved);
        }
        if best.as_ref().is_some_and(|b| worth(b) > 0.8) {
            break;
        }
    }
    best.filter(|b| worth(b) > 0.1).ok_or(SolveFault::NoAgreement)
}

/// The part of the film that was solved, less when it is far off.
fn worth(solved: &Solved) -> f64 {
    let error = middle(solved.errors.iter().flatten().copied());
    let part = solved.poses.iter().flatten().count() as f64 / solved.poses.len().max(1) as f64;
    part / (1.0 + (error / 2.0).powi(4))
}

fn camera(lens: &Lens) -> Option<Camera> {
    let [w, h] = lens.size;
    let radial = RadialDistortion::K1K2(lens.bend[0], lens.bend[1]);
    Camera::try_brown_conrady(lens.reach, lens.reach, w / 2.0, h / 2.0, radial, TangentialDistortion::None).ok()
}

fn lens_of(camera: &Camera, size: [f64; 2]) -> Option<Lens> {
    let (across, down) = camera.focal_lengths()?;
    let bend = match camera {
        Camera::BrownConrady(c) => match *c.radial_distortion() {
            RadialDistortion::None => [0.0; 2],
            RadialDistortion::K1(a) => [a, 0.0],
            RadialDistortion::K1K2(a, b) | RadialDistortion::K1K2K3(a, b, _) => [a, b],
        },
        _ => [0.0; 2],
    };
    Some(Lens { size, reach: (across + down) / 2.0, bend })
}

fn first_way(
    sight: &Sight,
    picks: &[usize],
    wide: f64,
    is_stopped: &(dyn Fn() -> bool + Sync),
) -> Result<Way, SolveFault> {
    let fault = |_| SolveFault::NoAgreement;
    let [w, h] = sight.size.map(|v| v.round() as u32);
    let start = Lens { size: sight.size, reach: sight.size[0] * wide, bend: [0.0; 2] };
    let images = picks.iter().map(|p| ImageMeta::external_id(p.to_string(), w, h));
    let dataset = Dataset::builder()
        .image_meta(images)
        .camera_models([camera(&start).ok_or(SolveFault::NoAgreement)?])
        .intrinsic_priors([IntrinsicPrior::Guess])
        .shared_intrinsic(IntrinsicId::new(0))
        .one_pose_per_view()
        .build()
        .map_err(fault)?;
    let frames: Vec<_> = picks.iter().filter_map(|p| sight.frames.get(*p)).collect();
    let mut keypoints = Vec::with_capacity(frames.len());
    for frame in &frames {
        let own: Result<Vec<_>, _> =
            frame.iter().map(|s| Keypoint::try_new(s.at[0] as f32, s.at[1] as f32, 1.0, 0.0)).collect();
        keypoints.push(own.map_err(|_| SolveFault::NoAgreement)?);
    }
    let stopper = Stopper(is_stopped);
    let (graph, _) = Frontend::default().verify(&dataset, keypoints, matches(sight, picks), &stopper).map_err(fault)?;
    let solved = Incremental::default().runner().progress(&stopper).run_prepared(&graph).map_err(fault)?;
    let found = solved.reconstruction();
    let lens = found.camera_models().first().and_then(|c| lens_of(c, sight.size)).ok_or(SolveFault::NoAgreement)?;
    let stands = found.registered_views().filter_map(|(view, record)| {
        let pose = &record.pose;
        let stand = Stand { turn: *pose.rotation().matrix(), at: pose.center().coords };
        Some((*picks.get(view.index())?, stand))
    });
    let mut places: BTreeMap<u32, Vector3<f64>> = BTreeMap::new();
    let by_id: BTreeMap<_, _> = found.landmarks().as_slice().iter().map(|l| (l.id, l.point.coords)).collect();
    for seen in found.observations() {
        let point = frames.get(seen.view.index()).and_then(|f| f.get(seen.feature.index()));
        if let (Some(point), Some(place)) = (point, by_id.get(&seen.landmark)) {
            places.insert(point.point, *place);
        }
    }
    Ok(Way { lens, stands: stands.collect(), places })
}

fn matches(sight: &Sight, picks: &[usize]) -> Vec<(ViewPair, Vec<FeatureMatch>)> {
    let mut out = Vec::new();
    let frames: Vec<_> = picks.iter().filter_map(|p| sight.frames.get(*p)).collect();
    for (first, frame) in frames.iter().enumerate() {
        let index: BTreeMap<u32, usize> = frame.iter().enumerate().map(|(i, s)| (s.point, i)).collect();
        for second in APART.map(|a| first + a) {
            let Some(other) = frames.get(second) else { continue };
            let both = other.iter().enumerate().filter_map(|(i, s)| Some((*index.get(&s.point)?, i)));
            let mut both: Vec<_> = both.collect();
            both.sort_unstable();
            let both: Vec<_> = both
                .into_iter()
                .filter_map(|(a, b)| FeatureMatch::try_new(FeatureId::new(a), FeatureId::new(b), None).ok())
                .collect();
            if both.len() >= 25 {
                out.push((ViewPair::new(ViewId::new(first), ViewId::new(second)), both));
            }
        }
    }
    out
}

/// Every point that can be placed, also his own, and then all of it moved until it fits best.
fn finer(sight: &Sight, mut way: Way) -> Way {
    for _ in 0..2 {
        place_all(sight, &mut way);
        let Some(next) = adjust(sight, &way) else { break };
        way = next;
    }
    place_all(sight, &mut way);
    way
}

/// Where each point was seen from, among the frames that have a stand.
fn seen_from(sight: &Sight, stands: &BTreeMap<usize, Stand>) -> BTreeMap<u32, Vec<(Stand, [f64; 2])>> {
    let mut out: BTreeMap<u32, Vec<(Stand, [f64; 2])>> = BTreeMap::new();
    for (frame, stand) in stands {
        for seen in sight.frames.get(*frame).into_iter().flatten() {
            out.entry(seen.point).or_default().push((*stand, seen.at));
        }
    }
    out
}

fn place_all(sight: &Sight, way: &mut Way) {
    let lens = way.lens;
    way.places = seen_from(sight, &way.stands)
        .into_par_iter()
        .filter_map(|(point, from)| {
            let old = way.places.get(&point).copied();
            let place = old.or_else(|| meet(&lens, &from))?;
            let missed = from.iter().map(|(stand, at)| stand.off(&lens, &place, *at));
            (from.len() >= 2 && middle(missed) < LOST || sight.by_hand.contains(&point)).then_some((point, place))
        })
        .collect();
}

fn adjust(sight: &Sight, way: &Way) -> Option<Way> {
    let [w, h] = way.lens.size.map(|v| v.round() as u32);
    let own = CameraIntrinsics::try_new(camera(&way.lens)?, w, h).ok()?;
    let free = IntrinsicVariables::FIXED.with_focal(true).with_radial(true);
    let lens = BundleIntrinsic::try_new(own, free).ok()?;
    let mut poses = Vec::with_capacity(way.stands.len());
    let index: BTreeMap<u32, usize> = way.places.keys().enumerate().map(|(i, p)| (*p, i)).collect();
    let mut seen = Vec::new();
    for (view, (frame, stand)) in way.stands.iter().enumerate() {
        let turn = Rotation3::from_matrix(&stand.turn);
        let pose = WorldToCameraPose::from_rotation_center(turn, Point3::from(stand.at)).ok()?;
        poses.push(BundlePose::new(pose, PoseVariables::FREE));
        for s in sight.frames.get(*frame)? {
            if let Some(point) = index.get(&s.point) {
                seen.push(BundleObservation::try_new(view, *point, Point2::from(s.at)).ok()?);
            }
        }
    }
    let views = (0..poses.len()).map(|p| BundleView::new(p, 0)).collect();
    let points: Result<Vec<_>, _> = way.places.values().map(|p| BundlePoint::try_new(Point3::from(*p))).collect();
    let loss = RobustLoss::Cauchy(ResidualScale::Pixels(PixelThreshold::try_new(1.0).ok()?));
    let problem = BundleProblem::builder(poses, vec![lens], views, points.ok()?, seen);
    let problem = problem.with_robust_loss(loss).build().ok()?;
    let solved = NativeBundleAdjuster::new().solve(&problem, SolveConfig::default().with_max_iterations(40)).ok()?;
    let lens = lens_of(solved.intrinsics().first()?.camera(), way.lens.size)?;
    let stands = way.stands.keys().zip(solved.poses());
    let stands = stands.map(|(f, p)| (*f, Stand { turn: *p.rotation().matrix(), at: p.center().coords })).collect();
    let places = way.places.keys().zip(solved.points()).map(|(p, at)| (*p, at.coords)).collect();
    Some(Way { lens, stands, places })
}

/// One frame placed among the points.
struct Found {
    stand: Stand,
    error: f64,
    /// How far off each point is.
    missed: Vec<(u32, f64)>,
}

fn find(sight: &Sight, way: &Way) -> Vec<Option<Found>> {
    let nearest = |frame: usize| {
        let before = way.stands.range(..=frame).next_back();
        let after = way.stands.range(frame..).next();
        before.into_iter().chain(after).min_by_key(|(f, _)| f.abs_diff(frame)).map(|(_, s)| *s)
    };
    let one = |(frame, seen): (usize, &Vec<Seen>)| {
        let known = seen.iter().filter_map(|s| Some((s.point, (*way.places.get(&s.point)?, s.at))));
        let (points, pairs): (Vec<u32>, Vec<Pair>) = known.unzip();
        let stand = nearest(frame)?.better(&way.lens, &pairs)?;
        let missed = stand.missed(&way.lens, &pairs);
        let error = middle(missed.iter().copied());
        (error < LOST * 2.0).then(|| Found { stand, error, missed: points.into_iter().zip(missed).collect() })
    };
    sight.frames.par_iter().enumerate().map(one).collect()
}

/// His own points that were only seen in frames between the picks.
fn his_own(sight: &Sight, way: &Way, found: &[Option<Found>]) -> Vec<Place> {
    let stands = found.iter().enumerate().filter_map(|(frame, f)| Some((frame, f.as_ref()?.stand))).collect();
    let mut from = seen_from(sight, &stands);
    from.retain(|point, _| sight.by_hand.contains(point) && !way.places.contains_key(point));
    let place = |(point, from): (u32, Vec<_>)| {
        let at = meet(&way.lens, &from)?;
        let error = middle(from.iter().map(|(stand, seen)| stand.off(&way.lens, &at, *seen)));
        Some(Place { point, at: at.into(), error })
    };
    from.into_iter().filter_map(place).collect()
}

fn every_frame(sight: &Sight, way: &Way) -> Solved {
    let found = find(sight, way);
    let home = found.iter().flatten().next().map(|f| f.stand);
    let home = home.unwrap_or(Stand { turn: Matrix3::identity(), at: Vector3::zeros() });
    let mut missed: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for (point, far) in found.iter().flatten().flat_map(|f| &f.missed) {
        missed.entry(*point).or_default().push(*far);
    }
    let mut places = his_own(sight, way, &found);
    places.extend(way.places.iter().filter_map(|(point, at)| {
        let error = middle(missed.get(point)?.iter().copied());
        (error < LOST || sight.by_hand.contains(point)).then_some(Place { point: *point, at: (*at).into(), error })
    }));
    let away = middle(way.places.values().map(|p| (home.turn * (p - home.at)).z).filter(|z| *z > 0.0));
    let scale = if away.is_finite() && away > 1e-12 { 1.0 / away } else { 1.0 };
    let from_home = |at: Vector3<f64>| home.turn * (at - home.at) * scale;
    for place in &mut places {
        place.at = from_home(place.at.into()).into();
    }
    let angles = seen_from(sight, &way.stands).into_iter().filter(|(p, _)| way.places.contains_key(p));
    let mut angles: Vec<f64> = angles.map(|(_, from)| widest(&way.lens, &from).to_degrees()).collect();
    angles.sort_by(f64::total_cmp);
    let pose = |f: &Found| pose_of(&(f.stand.turn * home.turn.transpose()), from_home(f.stand.at));
    Solved {
        motion: Motion::Moved,
        lens: way.lens,
        places,
        angle: angles.get(angles.len() * 3 / 4).copied().unwrap_or(0.0),
        errors: found.iter().map(|f| f.as_ref().map(|f| f.error)).collect(),
        poses: found.iter().map(|f| f.as_ref().map(pose)).collect(),
    }
}
