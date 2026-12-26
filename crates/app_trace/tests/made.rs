//! On films that are made here, so where the surface really is is known.

use app_geom::{Mat3, Point};
use app_trace::{Anchor, Film, Found, Gray, LOST, Leg, Motion, Pictures, Sight, Subject, Told, Work, between, run};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::Arc;

const SIZE: [f64; 2] = [640.0, 360.0];
const LAST: i64 = 40;

/// A number that looks thrown, the same each time.
fn thrown(x: i64, y: i64, z: i64) -> f64 {
    let mut n = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ z.wrapping_mul(2_147_483_647)) as u64;
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177_441);
    ((n ^ (n >> 16)) % 20_001) as f64 / 10_000.0 - 1.0
}

/// Soft spots of this size.
fn cloud([x, y]: Point, size: f64, z: i64) -> f64 {
    let (u, v) = (x / size, y / size);
    let (a, b) = (u.floor(), v.floor());
    let soft = |t: f64| t * t * (3.0 - 2.0 * t);
    let (fu, fv) = (soft(u - a), soft(v - b));
    let at = |i: f64, j: f64| thrown((a + i) as i64, (b + j) as i64, z);
    let (upper, lower) = (at(0.0, 0.0) * (1.0 - fu) + at(1.0, 0.0) * fu, at(0.0, 1.0) * (1.0 - fu) + at(1.0, 1.0) * fu);
    upper * (1.0 - fv) + lower * fv
}

type Moves = fn(f64) -> Mat3;

struct Made {
    moves: Moves,
    /// Something dark goes past in these frames.
    passes: Option<[i64; 2]>,
    /// He has said where that is.
    is_masked: bool,
}

impl Made {
    fn new(moves: Moves) -> Self {
        Self { moves, passes: None, is_masked: false }
    }

    fn passing(&self, frame: i64) -> Option<[f64; 2]> {
        let [from, to] = self.passes?;
        let left = 60.0 + (frame - from) as f64 * 22.0;
        (from..to).contains(&frame).then_some([left, left + 110.0])
    }
}

impl Pictures for Made {
    type Fault = Infallible;

    fn sight(&mut self, frame: i64) -> Result<Arc<Sight>, Infallible> {
        let to_surface = (self.moves)(frame as f64).inverse().unwrap_or(Mat3::IDENTITY);
        let passing = self.passing(frame);
        let light = Gray::from_fn(SIZE.map(|n| n as usize), |x, y| {
            let at = [x as f64 + 0.5, y as f64 + 0.5];
            let on = to_surface.point(at);
            let is_on = (140.0..460.0).contains(&on[0]) && (80.0..280.0).contains(&on[1]);
            let what = if is_on {
                [4.0, 11.0, 34.0].map(|s| cloud(on, s, 1))
            } else {
                [9.0, 30.0, 70.0].map(|s| cloud(at, s, 2))
            };
            // A soft light that slides over it, and does not belong to it.
            let shine = 60.0 * (-((at[0] - 500.0 + 4.0 * frame as f64) / 60.0).powi(2)).exp();
            let mut v = 115.0 + 22.0 * what.iter().sum::<f64>() + shine;
            if passing.is_some_and(|[l, r]| at[0] > l && at[0] < r) {
                v = 60.0 + 25.0 * (at[1] / 7.0).sin();
            }
            (v + 4.0 * thrown(x as i64, y as i64, frame + 100)) as f32
        });
        let hidden = passing.filter(|_| self.is_masked).map(|[l, r]| {
            let gray = Gray::from_fn(SIZE.map(|n| n as usize), |x, _| {
                f32::from(u8::from((l - 3.0..r + 3.0).contains(&(x as f64))))
            });
            Film::new(gray, SIZE)
        });
        Ok(Arc::new(Sight { film: Film::new(light, SIZE), hidden }))
    }
}

fn room(t: f64) -> Mat3 {
    let a = t / LAST as f64;
    let from = [[140.0, 80.0], [460.0, 80.0], [460.0, 280.0], [140.0, 280.0]];
    let shake = |p: f64| 1.2 * (t * p).sin();
    let to = [
        [140.0 + 90.0 * a + shake(1.0), 80.0 + 30.0 * (4.0 * a).sin() + shake(1.3)],
        [460.0 + 60.0 * a + shake(1.1), 80.0 + 30.0 * (4.0 * a).sin() + 40.0 * a],
        [460.0 + 55.0 * a, 280.0 - 25.0 * a + shake(0.7)],
        [140.0 + 95.0 * a + shake(1.4), 280.0 + 12.0 * a],
    ];
    if t == 0.0 { Mat3::IDENTITY } else { between(from, to).unwrap_or(Mat3::IDENTITY) }
}

fn drift(t: f64) -> Mat3 {
    Mat3::moved([1.6 * t + 6.0 * (t * 0.3).sin(), 0.4 * t])
}

fn area() -> Vec<Vec<Point>> {
    // Not four corners: any shape he likes.
    let round = (0..24).map(|i| {
        let (sin, cos) = (f64::from(i) * 15.0).to_radians().sin_cos();
        [300.0 + 140.0 * cos, 180.0 + 85.0 * sin]
    });
    vec![round.collect()]
}

fn subject() -> Subject {
    Subject { area: area(), points: Vec::new(), motion: None }
}

fn start() -> Anchor {
    Anchor { frame: 0, pose: Mat3::IDENTITY }
}

fn all_the_way() -> Work {
    Work { anchors: vec![start()], about: BTreeMap::new(), legs: vec![Leg { from: 0, to: LAST }], lay: None }
}

/// How far off the worst place on it is.
fn off(film: &Made, at: &Mat3, frame: i64) -> f64 {
    off_at([[170.0, 110.0], [430.0, 110.0], [430.0, 250.0], [170.0, 250.0]], film, at, frame)
}

fn off_at(places: [Point; 4], film: &Made, at: &Mat3, frame: i64) -> f64 {
    let truth = (film.moves)(frame as f64);
    let far = |p: Point| {
        let ([x, y], [u, v]) = (at.point(p), truth.point(p));
        (x - u).hypot(y - v)
    };
    places.into_iter().map(far).fold(0.0, f64::max)
}

fn follow(film: &mut Made, subject: &Subject, work: Work) -> (BTreeMap<i64, Found>, Vec<Anchor>) {
    let (mut found, mut laid) = (BTreeMap::new(), Vec::new());
    let _ = run(subject, SIZE, work, film, &mut |told| {
        match told {
            Told::Found(news) => found.extend(news.into_iter().map(|f| (f.frame, f))),
            Told::Laid(anchor) => laid.push(anchor),
        }
        true
    });
    (found, laid)
}

fn show(name: &str, film: &Made, found: &BTreeMap<i64, Found>) -> [f64; 2] {
    let mut all: Vec<_> = found.values().map(|f| off(film, &f.pose, f.frame)).collect();
    all.sort_by(f64::total_cmp);
    let [middle, worst] = [all[all.len() / 2], all[all.len() - 1]];
    println!("{name}: middle {middle:.3}, worst {worst:.3}, {} frames", all.len());
    [middle, worst]
}

#[test]
fn a_surface_is_followed_closer_than_a_pixel_under_a_light_that_slides() {
    let mut film = Made::new(room);
    let (found, _) = follow(&mut film, &subject(), all_the_way());
    let [middle, worst] = show("room", &film, &found);
    assert_eq!(found.len() as i64, LAST);
    assert!(middle < 0.2 && worst < 0.6 && found.values().all(|f| f.sure > 0.5));
}

#[test]
fn back_is_as_good_as_forward() {
    let mut film = Made::new(room);
    let there = Anchor { frame: LAST, pose: room(LAST as f64) };
    let work = Work { anchors: vec![there], legs: vec![Leg { from: LAST, to: 0 }], ..all_the_way() };
    let (found, _) = follow(&mut film, &subject(), work);
    assert!(show("back", &film, &found)[1] < 0.6);
}

#[test]
fn what_only_drifts_is_kept_from_leaning() {
    let mut film = Made::new(drift);
    let small = [[250.0, 150.0], [310.0, 150.0], [310.0, 200.0], [250.0, 200.0]];
    let mut worst = |motion| {
        let subject = Subject { area: vec![small.to_vec()], motion, ..subject() };
        let found = follow(&mut film, &subject, all_the_way()).0;
        found.values().map(|f| off_at(small, &film, &f.pose, f.frame)).fold(0.0, f64::max)
    };
    let (auto, free) = (worst(None), worst(Some(Motion::Perspective)));
    println!("small: auto {auto:.3}, perspective {free:.3}");
    assert!(auto < 0.3 && auto < free, "{auto} {free}");
}

#[test]
fn what_goes_past_is_left_out_when_he_says_so() {
    let mut film = Made { passes: Some([10, 35]), is_masked: true, ..Made::new(room) };
    let (found, _) = follow(&mut film, &subject(), all_the_way());
    let [_, worst] = show("masked", &film, &found);
    assert!(worst < 1.5, "{worst}");
}

#[test]
fn when_it_is_covered_whole_it_goes_straight_across_and_is_found_again() {
    let mut gone = Made { passes: Some([14, 26]), ..Made::new(drift) };
    let small = vec![vec![[180.0, 150.0], [240.0, 150.0], [240.0, 200.0], [180.0, 200.0]]];
    let covered = Subject { area: small, ..subject() };
    let (found, _) = follow(&mut gone, &covered, all_the_way());
    show("covered", &gone, &found);
    let lost: Vec<_> = found.values().filter(|f| f.sure < LOST).map(|f| f.frame).collect();
    assert!(!lost.is_empty() && lost.iter().all(|f| (18..=26).contains(f)), "{lost:?}");
    let last = found.last_key_value().unwrap().1;
    assert!(off(&gone, &last.pose, last.frame) < 1.0);
}

#[test]
fn a_repair_is_laid_exactly_and_draws_both_sides_with_it() {
    let mut film = Made::new(room);
    // It had slid away, and he has pulled it back at frame 20, two pixels wrong.
    let slid = |t: i64| Mat3::moved([0.25 * t as f64, 0.0]).after(&room(t as f64));
    let about = (0..=LAST).map(|t| (t, slid(t))).collect();
    let pulled = Anchor { frame: 20, pose: Mat3::moved([1.5, -1.3]).after(&room(20.0)) };
    let legs = vec![Leg { from: 20, to: 0 }, Leg { from: 20, to: LAST }];
    let work = Work { anchors: vec![start(), pulled], about, legs, lay: Some(20) };
    let (found, laid) = follow(&mut film, &subject(), work);
    assert!(off(&film, &laid[0].pose, 20) < 0.3, "{}", off(&film, &laid[0].pose, 20));
    assert!(show("repaired", &film, &found)[1] < 0.7);
    assert_eq!(found.len() as i64, LAST - 1);
}

#[test]
fn single_places_can_be_followed_too() {
    let mut film = Made::new(room);
    for (many, enough) in [(1, 1.0), (4, 1.5)] {
        let points: Vec<_> = [[230.0, 140.0], [390.0, 150.0], [380.0, 230.0], [220.0, 220.0]][..many].to_vec();
        let subject = Subject { area: Vec::new(), points: points.clone(), motion: None };
        let (found, _) = follow(&mut film, &subject, all_the_way());
        let far = |f: &Found| {
            let ([x, y], [u, v]) = (f.pose.point(points[0]), room(f.frame as f64).point(points[0]));
            (x - u).hypot(y - v)
        };
        let worst = found.values().map(far).fold(0.0, f64::max);
        println!("{many} places: worst {worst:.3}");
        assert!(worst < enough, "{many}: {worst}");
    }
}
