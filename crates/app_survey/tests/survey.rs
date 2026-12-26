//! From a made film to a camera track.

#![cfg(test)]

use app_geom::space::View;
use app_project::content::Survey;
use app_solve::{Gray, LeaveOut, Lens, Seen, SolveFault};
use app_survey::{FIRST_MARK, Film, Followed, follow, follow_own, lay, solve};
use std::collections::BTreeMap;

const COMP: [f64; 2] = [1920.0, 1080.0];

/// A pattern that slides 1.5 to the left in each frame, in a picture half as large as the film.
struct Sliding {
    is_half_out: bool,
}

impl Film for Sliding {
    fn size(&self) -> [u32; 2] {
        [640, 400]
    }

    fn gray(&self, frame: i64) -> Option<Gray> {
        let one = |n: usize| {
            let (x, y) = ((n % 320) as f32 + 0.75 * frame as f32, (n / 320) as f32);
            let wave = (x * 0.31).sin() * (y * 0.27).cos() + (x * 0.13 + y * 0.19).sin() * 0.7;
            0.5 + (wave + (y * 0.41 - x * 0.07).cos() * 0.5) * 0.15
        };
        Gray::new(320, 200, (0..320 * 200).map(one).collect()).ok()
    }

    fn left_out(&self, _: i64) -> Option<Box<dyn LeaveOut + Sync + '_>> {
        let out = |at: [f64; 2]| at[0] < 320.0;
        self.is_half_out.then(|| Box::new(out) as Box<dyn LeaveOut + Sync>)
    }
}

#[test]
fn points_are_in_the_films_own_pixels_and_his_own_go_both_ways() -> Result<(), SolveFault> {
    let mark = BTreeMap::from([(105, [300.0, 200.0])]);
    let survey = Survey { marks: BTreeMap::from([(FIRST_MARK, mark)]), ..Survey::default() };
    let film = Sliding { is_half_out: true };
    let mut followed = follow(&film, [100, 110], &|_| true)?;
    follow_own(&film, &survey, &mut followed, &|_| true)?;
    assert_eq!((followed.first, followed.frames.len()), (100, 11));
    for (frame, seen) in (100..).zip(&followed.frames) {
        let own = seen.iter().find(|s| s.point == FIRST_MARK).ok_or(SolveFault::NoAgreement)?;
        let wanted = 300.0 - 1.5 * f64::from(frame - 105);
        assert!((own.at[0] - wanted).abs() < 0.3 && (own.at[1] - 200.0).abs() < 0.3, "{frame}: {own:?}");
        assert!(seen.iter().all(|s| s.point >= FIRST_MARK || s.at[0] >= 320.0));
        assert!(seen.len() > 50, "{}", seen.len());
    }
    let stopped = follow(&Sliding { is_half_out: false }, [0, 50], &|part| part < 0.2);
    assert_eq!(stopped, Err(SolveFault::Stopped));
    Ok(())
}

/// A camera that walks to the right and turns a little, past 300 points, over a floor 1.5 below it.
fn walked() -> Followed {
    let lens = Lens { size: [1280.0, 720.0], reach: 1000.0, bend: [-0.1, 0.0] };
    let spot = |n: u32| {
        let part = |by: u32| f64::from(n * by % 997) / 997.0;
        let y = if n < 60 { 1.5 } else { part(71) * 4.0 - 2.5 };
        [part(37) * 12.0 - 5.0, y, part(53) * 7.0 + 4.0]
    };
    let frame = |f: i32| {
        let x = f64::from(f) * 0.03;
        let all = (0..300).filter_map(|n| {
            let ([a, b, c], (sin, cos)) = (
                {
                    let [a, b, c] = spot(n);
                    [a - x, b, c]
                },
                (x * 0.15).sin_cos(),
            );
            let at = lens.seen([a * cos - c * sin, b, a * sin + c * cos])?;
            let is_in = (0.0..1280.0).contains(&at[0]) && (0.0..720.0).contains(&at[1]);
            is_in.then_some(Seen { point: n, at })
        });
        all.collect()
    };
    Followed { first: 20, size: [1280, 720], frames: (0..60).map(frame).collect() }
}

#[test]
fn it_is_worked_out_and_laid_on_the_floor_he_says() -> Result<(), SolveFault> {
    let followed = walked();
    let mut survey = solve(&followed, &Survey::default(), COMP, &|| false)?;
    assert!(!survey.only_turns && survey.stands.len() == 60 && survey.is_fine());
    let reach = survey.lens.map_or(0.0, |l| l.reach);
    assert!((reach - 1000.0 / 1280.0).abs() < 0.01, "{reach}");
    // What is worked out is seen through the camera of the comp where it is on the film, once that is straightened.
    let is_right = |survey: &Survey| {
        let lay = survey.lay_with(300.0)?;
        for point in survey.points.iter().step_by(17) {
            let camera = survey.camera(&lay, point.seen[0] as f64)?;
            let view = View::from_place(&camera, View::distance_for(reach * 36.0, COMP[0]), COMP);
            let own = followed.frames.get(usize::try_from(point.seen[0] - 20).ok()?)?;
            let at = own.iter().find(|s| s.point == point.id)?.at;
            let lens = Lens { size: [1280.0, 720.0], reach: 1000.0, bend: [-0.1, 0.0] };
            let [x, y, _] = lens.direction(at);
            let wanted = [960.0 + x * 1500.0, 540.0 + y * 1500.0];
            let is = view.project(survey.spot(&lay, point.id)?)?;
            assert!((is[0] - wanted[0]).hypot(is[1] - wanted[1]) < 5.0, "{is:?} {wanted:?}");
        }
        Some(())
    };
    assert_eq!(is_right(&survey), Some(()));
    let floor: Vec<_> = survey.points.iter().map(|p| p.id).filter(|id| *id < 60).step_by(11).take(5).collect();
    survey.length = Some([floor[0], floor[1]]);
    survey.floor = floor;
    survey.lay = lay(&survey, [1280.0, 720.0], COMP);
    assert_eq!(is_right(&survey), Some(()));
    let room = survey.lay_with(300.0);
    let spots: Vec<_> = survey.floor.iter().filter_map(|id| survey.spot(&room?, *id)).collect();
    assert!(spots.iter().all(|s| (s[1] - 540.0).abs() < 3.0), "{spots:?}");
    let far = (0..3).map(|i| (spots[0][i] - spots[1][i]).powi(2)).sum::<f64>().sqrt();
    assert!((far - 300.0).abs() < 1e-6);
    // Without the points he took away, and what he said about the floor stays.
    survey.dropped = [70, 80].into();
    let again = solve(&followed, &survey, COMP, &|| false)?;
    assert!(again.points.iter().all(|p| p.id != 70 && p.id != 80));
    assert_eq!((again.floor.len(), again.length), (5, survey.length));
    Ok(())
}
