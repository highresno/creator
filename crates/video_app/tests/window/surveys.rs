//! A camera track in the window: from a film to a text that stands in its room.

use crate::bench::Bench;
use crate::room_film;
use app_commands::{App, SurveyState};
use app_project::LayerId;
use app_time::Frame;

/// Of the comp, when all of it is seen.
const MIDDLE: [f32; 2] = [608.0, 345.0];

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

/// Where the dots are in the window.
fn dots(bench: &mut Bench) -> Vec<(u32, [f32; 2])> {
    let zoom = bench.window().shell.viewer_zoom();
    let app = app(bench);
    let size = app.comp().unwrap().size;
    let on_screen = |i: usize, at: f64| MIDDLE[i] + (at as f32 - size[i] as f32 / 2.0) * zoom;
    app.room_dots().iter().map(|dot| (dot.point, [on_screen(0, dot.at[0]), on_screen(1, dot.at[1])])).collect()
}

fn solved(bench: &mut Bench, survey: LayerId) -> bool {
    matches!(app(bench).survey_state(survey), Some(SurveyState::Solved { .. }))
}

#[test]
fn he_tracks_a_film_picks_points_and_puts_something_on_them() {
    let folder = tempfile::tempdir().unwrap();
    let film = room_film::write(folder.path());
    let mut bench = Bench::open();
    bench.window().link_surveys(folder.path().join("camera_tracks"));
    bench.window().dropped(vec![film]);
    bench.until("the film is in", |bench| app(bench).store.project().media().count() == 1);
    let media = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).session.media.pick([app_project::Thing::Media(media)]);
    ["media.new_comp", "layer.select_all", "survey.new"].iter().for_each(|c| bench.window().desk.run(c));
    let survey = app(&mut bench).session.active.unwrap();
    bench.until("it is on its way", |bench| app(bench).surveys.part(survey).is_some_and(|part| part > 0.1));
    bench.picture_now("survey_working");
    bench.until("the camera is found", |bench| solved(bench, survey));
    app(&mut bench).go_to(Frame(5));
    bench.settle();
    bench.picture("survey_points");

    // A frame around some of them, then one more, and the menu.
    let all = dots(&mut bench);
    assert!(all.len() > 30, "{}", all.len());
    let in_frame = |at: &[f32; 2]| (300.0..500.0).contains(&at[0]) && (480.0..570.0).contains(&at[1]);
    let framed: Vec<_> = all.iter().filter(|(_, at)| in_frame(at)).map(|(point, _)| *point).collect();
    bench.drag([300.0, 480.0], [500.0, 570.0]);
    let picked: Vec<_> = app(&mut bench).room_dots().iter().filter(|dot| dot.is_picked).map(|dot| dot.point).collect();
    assert!(picked.len() > 3 && picked == framed, "{picked:?} {framed:?}");
    bench.press_right(400.0, 520.0);
    bench.picture("survey_menu");
    bench.choose("command.survey.floor");
    bench.settle();
    assert_eq!(app(&mut bench).room_dots().iter().filter(|dot| dot.is_floor).count(), picked.len());

    // One alone gets a text, which stands on the floor there.
    let (_, at) = all.iter().find(|(point, _)| *point == picked[0]).copied().unwrap();
    bench.press(at[0], at[1]);
    bench.press_right(at[0], at[1]);
    bench.picture("survey_one");
    bench.choose("command.survey.put_text");
    bench.settle();
    let text = app(&mut bench).session.active.unwrap();
    bench.picture("survey_text");
    assert!(app(&mut bench).store.project().layer(text).unwrap().is_in_space());
    bench.press(65.0, 640.0);
    bench.settle();
    bench.picture("survey_text");
    app(&mut bench).pick([survey]);
    bench.settle();
    bench.picture("survey_clip");
}
