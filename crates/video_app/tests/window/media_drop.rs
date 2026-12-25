//! Media carried from the Media panel over the clips and the picture.

use crate::bench::Bench;
use app_commands::App;
use app_project::{Layer, Thing};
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
    bench.show_media(head);
    bench.window().dropped(["film_rate.mp4", "h264_groups.mov", "voice.ogg"].iter().map(|n| films.join(n)).collect());
    bench.until("the files are in", |bench| app(bench).store.project().media().count() == 3);
    bench.settle();
    bench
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

#[test]
fn pictures_let_go_over_a_graph_become_image_nodes() {
    let mut bench = with_media(&["layer.new_solid", "effect.effect_nodes", "nodes.open_panel"], VIEWER);
    let film = [ITEMS[1], VIEWER + 76.0];
    bench.carry(film, [500.0, 760.0]);
    bench.picture("media_over_nodes");
    bench.let_go([500.0, 760.0]);
    bench.settle();
    let shows = |bench: &mut Bench| -> Vec<String> {
        let app = app(bench);
        let graph = Arc::clone(app.open_graph().unwrap());
        let images = graph.nodes().iter().filter(|n| n.kind.as_str() == "image");
        images.map(|n| format!("{:?}", n.params.get("media").unwrap().base)).collect()
    };
    let made = shows(&mut bench);
    assert_eq!(made.len(), 2, "all that are picked, and the sound is no picture: {made:?}");
    assert!(made[0] != made[1] && made.iter().all(|m| m.contains("Media")), "{made:?}");
    bench.picture("media_nodes");
    bench.window().desk.run("edit.undo");
    assert!(shows(&mut bench).is_empty(), "one step");
}

#[test]
fn a_comp_let_go_over_render_becomes_a_node_there() {
    let mut bench = with_media(&["layer.new_solid", "render.new_setup", "render.open_panel"], VIEWER);
    let comps = |bench: &mut Bench| {
        let app = app(bench);
        let graph = app.shown_in(app_commands::keys::Panel::Render).unwrap().graph;
        let comp = app_project::Value::Ref(app.session.comp.map(app_project::Thing::Comp));
        let nodes = app.store.project().graph(graph).unwrap().nodes();
        nodes.iter().filter(|n| n.params.get("comp").is_some_and(|c| c.base == comp)).count()
    };
    // A name of his own, so it is first whatever the app calls a comp.
    let comp = app_project::Thing::Comp(app(&mut bench).session.comp.unwrap());
    app(&mut bench).store.edit("test", app_project::Place::default(), |e| e.rename(comp, "A")).unwrap();
    bench.settle();
    let before = comps(&mut bench);
    bench.press(ITEMS[0], VIEWER + 76.0);
    bench.carry([ITEMS[0], VIEWER + 76.0], [500.0, 760.0]);
    bench.let_go([500.0, 760.0]);
    bench.settle();
    assert_eq!(comps(&mut bench), before + 1);
}

#[test]
fn a_film_let_go_on_the_field_of_an_image_node_is_shown_by_it() {
    let mut bench = with_media(&["layer.new_solid", "effect.effect_nodes", "nodes.open_panel"], VIEWER);
    app(&mut bench).session.nodes.pointer = None;
    bench.window().desk.run("nodes.add_image");
    bench.window().desk.run("nodes.frame_all");
    bench.settle();
    bench.press(ITEMS[1], VIEWER + 76.0);
    let field = field_of_image(&mut bench);
    bench.carry([ITEMS[1], VIEWER + 76.0], field);
    bench.picture("media_over_field");
    bench.let_go(field);
    bench.settle();
    let graph = Arc::clone(app(&mut bench).open_graph().unwrap());
    let images: Vec<_> = graph.nodes().iter().filter(|n| n.kind.as_str() == "image").collect();
    assert_eq!(images.len(), 1, "it went into the field, not on the canvas");
    assert!(format!("{:?}", images[0].params.get("media").unwrap().base).contains("Media"));
}

/// The box with what the Image node shows, on the screen.
fn field_of_image(bench: &mut Bench) -> [f32; 2] {
    let panels = bench.window().shell.panels();
    let room = panels.into_iter().find(|(p, _)| *p == app_commands::keys::Panel::Nodes).map(|(_, r)| r).unwrap();
    let mut probe = |x: f32| {
        bench.point(x, room.bottom() - 6.0);
        bench.settle();
        app(bench).session.nodes.pointer.unwrap()
    };
    let (a, b) = (probe(room.left() + 10.0), probe(room.left() + 110.0));
    let zoom = 100.0 / (b[0] - a[0]);
    let board = app(bench).board().unwrap();
    let image = board.graph.nodes().iter().find(|n| n.kind.as_str() == "image").unwrap().id;
    let ([x, y], width) = (board.graph.place(image), board.width(image));
    // The first row under the head, near its right edge.
    let at = [x + width - 30.0, y + 28.0 + 16.0];
    [room.left() + 10.0 + ((at[0] - a[0]) * zoom) as f32, room.bottom() - 6.0 + ((at[1] - a[1]) * zoom) as f32]
}

#[test]
fn a_film_with_sound_has_its_waveform_on_the_clip() {
    let films = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../app_media/tests/files"));
    let mut bench = Bench::open();
    bench.window().dropped(vec![films.join("h264_groups.mov")]);
    let media = |b: &mut Bench| b.window().desk.app.store.project().media().next().map(|m| Thing::Media(m.id));
    bench.until("the film is in", |b| media(b).is_some());
    let film = media(&mut bench);
    bench.window().desk.app.session.media.pick(film);
    bench.window().desk.run("media.new_comp");
    bench.settle();
    // From Media back to the clips.
    bench.press(65.0, TIMELINE);
    // Its sound is a short beep each second. High up on the clip only those are seen, and only two of them here.
    let bars = |bench: &mut Bench, name: &str| {
        let seen = bench.picture(name);
        let light = |x, y| seen.at(x, y).iter().map(|c| u32::from(*c)).sum::<u32>();
        (600..1200).filter(|x| light(*x, 795) > light(620, 795) + 60).count()
    };
    bench.until("the bars", |bench| bars(bench, "clip_wave") >= 2);
    bench.window().desk.run("layer.select_all");
    bench.settle();
    assert!(bars(&mut bench, "clip_wave_picked") >= 2);
    bench.window().desk.run("layer.sound");
    bench.settle();
    assert_eq!(bars(&mut bench, "clip_wave_off"), 0, "it is dimmed");
}
