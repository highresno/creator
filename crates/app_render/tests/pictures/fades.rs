//! Clips that fade, and one that goes over into the next.

use crate::scene::{Scene, near};
use app_project::{End, LayerId, LayerKind, Name, Span, Thing, Value};
use app_time::Frame;

/// So much light on the screen.
fn shown(light: f64) -> f32 {
    (if light <= 0.003_130_8 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 }) as f32
}

/// Two on one track that lie right beside each other at 20.
fn two(scene: &mut Scene, colors: [[f64; 4]; 2]) -> [LayerId; 2] {
    let comp = scene.comp;
    let spans = [(0, 20), (20, 50)].map(|(a, b)| Span { start: Frame(a), end: Frame(b) });
    let made = scene.edit(|e| {
        let track = e.add_track(comp, None)?;
        let mut add = |span| e.add_layer(comp, track, span, LayerKind::Solid, Name::Word("test".into()));
        Ok([add(spans[0])?, add(spans[1])?])
    });
    for (layer, color) in made.iter().zip(colors) {
        scene.set(Thing::Layer(*layer), "solid_color", Value::Color(color));
    }
    made
}

#[test]
fn a_clip_comes_up_from_what_is_under_it_and_goes_down_again() {
    let mut scene = Scene::new();
    scene.solid([0.0, 0.0, 0.0, 1.0]);
    let white = scene.solid([1.0; 4]);
    scene.set(Thing::Layer(white), "opacity", Value::Number(50.0));
    scene.edit(|e| {
        e.set_fade(white, End::Start, Frame(10))?;
        e.set_fade(white, End::Finish, Frame(4))
    });
    for (frame, light) in [(0.0, 0.025), (4.0, 0.225), (9.0, 0.475), (10.0, 0.5), (45.0, 0.5), (49.0, 0.0625)] {
        scene.frame = frame;
        let grey = shown(light);
        near(scene.shown(1).at(5, 5), [grey, grey, grey, 1.0]);
    }
}

#[test]
fn between_two_clips_nothing_of_what_is_under_them_shines_through() {
    let mut scene = Scene::new();
    scene.solid([0.0, 1.0, 0.0, 1.0]);
    let [first, second] = two(&mut scene, [[1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]]);
    // The second is smaller: where it is not, the first goes over into what is under it.
    scene.set(Thing::Layer(second), "solid_size", Value::Pair([32.0, 32.0]));
    scene.set(Thing::Layer(second), "anchor", Value::Pair([0.0, 0.0]));
    scene.set(Thing::Layer(second), "position", Value::Pair([0.0, 0.0]));
    scene.edit(|e| e.set_cross(first, second, Frame(10)));
    for (frame, on) in [(14.0, 0.0), (15.0, 0.05), (19.0, 0.45), (24.0, 0.95), (25.0, 1.0)] {
        scene.frame = frame;
        let picture = scene.shown(1);
        near(picture.at(5, 5), [shown(1.0 - on), 0.0, shown(on), 1.0]);
        near(picture.at(60, 5), [shown(1.0 - on), shown(on), 0.0, 1.0]);
    }
}
