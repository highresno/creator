//! Media carried from the Media panel over the clips and the picture.

use crate::bench::Bench;
use app_commands::App;
use app_project::Layer;
use app_time::Frame;
use egui::Modifiers;
use std::path::PathBuf;
use std::sync::Arc;

/// The middle of the heads of the viewer and the timeline: Media is opened in the place of one of them.
const VIEWER: f32 = 55.0;
const TIMELINE: f32 = 640.0;
/// The first two in Media when there is no comp, or the comp and the first film.
const ITEMS: [f32; 2] = [304.0, 486.0];

/// Media at `head`, with two films and a sound of three seconds each. All three are picked, as they just came in.
fn with_media(commands: &[&str], head: f32) -> Bench {
    let mut bench = Bench::with(commands);
    let films = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files"));
    bench.window().dropped(["film_rate.mp4", "h264_groups.mov", "voice.ogg"].iter().map(|n| films.join(n)).collect());
    bench.press(21.0, head);
    // The list opens upwards where there is no room under it.
    bench.press(42.0, if head == VIEWER { 199.0 } else { 668.0 });
    for _ in 0..100 {
        bench.settle();
        if app(&mut bench).store.project().media().count() == 3 {
            bench.settle();
            return bench;
        }
    }
    panic!("not in ten seconds");
}

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn layers(bench: &mut Bench) -> Vec<Arc<Layer>> {
    app(bench).comp().unwrap().draw_order().into_iter().cloned().collect()
}

#[test]
fn carried_media_are_seen_where_they_land_and_become_clips_in_one_step() {
    let mut bench = with_media(&["layer.new_solid"], VIEWER);
    let (from, over_solid) = ([ITEMS[1], VIEWER + 76.0], [814.0, 790.0]);
    bench.carry(from, over_solid);
    bench.picture("media_over_timeline");
    bench.let_go(over_solid);
    let now = layers(&mut bench);
    let spans: Vec<_> = now[1..].iter().map(|l| l.span).collect();
    assert_eq!(spans.len(), 3);
    assert!((spans[0].start.0 - 100).abs() <= 1, "where he let go, {spans:?}");
    assert!(spans.windows(2).all(|w| w[0].end == w[1].start), "one after the other, {spans:?}");
    assert!(now[1..].iter().all(|l| l.track == now[1].track && l.track != now[0].track), "above what was in the way");
    assert_eq!(app(&mut bench).session.picked.len(), 3);
    bench.picture("media_landed");
    bench.window().desk.run("edit.undo");
    assert_eq!(layers(&mut bench).len(), 1);
}

#[test]
fn with_alt_the_clip_under_it_shows_it_instead() {
    let mut bench = with_media(&["comp.new"], VIEWER);
    bench.press(ITEMS[1], VIEWER + 76.0);
    let (film, place) = ([ITEMS[1], VIEWER + 76.0], [360.0, 790.0]);
    bench.drag(film, place);
    let before = layers(&mut bench)[0].clone();
    assert_eq!(before.kind.code(), "video");
    // The sound, over the clip that is there.
    let (sound, held) = ([834.0, VIEWER + 76.0], Modifiers::ALT);
    bench.press(sound[0], sound[1]);
    bench.carry(sound, [560.0, 790.0]);
    bench.held(held);
    bench.settle();
    bench.picture("media_replaces");
    bench.let_go([560.0, 790.0]);
    bench.held(Modifiers::NONE);
    let now = layers(&mut bench);
    assert_eq!((now.len(), now[0].id, now[0].span), (1, before.id, before.span));
    assert_eq!(now[0].kind.code(), "audio");
}

#[test]
fn in_the_picture_they_go_on_top_from_the_playhead_and_without_a_comp_they_make_one() {
    let mut bench = with_media(&["layer.new_solid"], TIMELINE);
    app(&mut bench).go_to(Frame(40));
    bench.press(ITEMS[1], TIMELINE + 76.0);
    bench.drag([ITEMS[1], TIMELINE + 76.0], [600.0, 300.0]);
    let now = layers(&mut bench);
    assert_eq!((now.len(), now[1].span.start), (2, Frame(40)));

    for head in [VIEWER, TIMELINE] {
        let mut bench = with_media(&[], head);
        let other = if head == VIEWER { 790.0 } else { 300.0 };
        bench.drag([ITEMS[0], head + 76.0], [700.0, other]);
        let now = layers(&mut bench);
        assert_eq!(now.len(), 3);
        assert!(now.iter().all(|l| l.span.start == Frame(0)));
    }
}
