//! A comp that is another one each time it is shown.

use crate::films::Files;
use crate::scene::{RED, Scene};
use app_media::{Coding, Layout, Picture};
use app_project::{Address, LayerId, LayerKind, MediaFacts, MediaKind, Name, SOURCE_FILE, Span, Thing, Value};
use app_time::{Fps, Frame};

const GREEN: [f64; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];

fn near(is: [f32; 4], wanted: [f64; 4]) {
    crate::scene::near(is, wanted.map(|n| n as f32));
}

/// A comp of 32 by 32 with a red solid, and two layers that show it beside each other.
fn two_signs(scene: &mut Scene) -> (LayerId, [LayerId; 2]) {
    let outer = scene.comp;
    let inner = scene.edit(|e| Ok(e.add_comp(Name::own("Sign"), [32, 32], Fps::FPS_25, Frame(50))));
    scene.comp = inner;
    let solid = scene.solid(RED);
    scene.comp = outer;
    let shows = [0.0, 32.0].map(|x| {
        let layer = scene.add(LayerKind::Comp { comp: inner });
        scene.set(Thing::Layer(layer), "anchor", Value::Pair([0.0; 2]));
        scene.set(Thing::Layer(layer), "position", Value::Pair([x, 0.0]));
        layer
    });
    (solid, shows)
}

#[test]
fn each_layer_that_shows_a_comp_has_its_own_colour_in_the_same_picture() {
    let mut scene = Scene::new();
    let (solid, [left, right]) = two_signs(&mut scene);
    let key = scene.edit(|e| e.expose(&Address::layer(solid, "solid_color")));
    scene.set(Thing::Layer(left), key.as_str(), Value::Color(GREEN));
    let picture = scene.shown(1);
    near(picture.at(8, 16), GREEN);
    near(picture.at(48, 16), RED);
    scene.set(Thing::Layer(right), key.as_str(), Value::Color(BLUE));
    near(scene.shown(1).at(48, 16), BLUE);
}

#[test]
fn another_file_stands_whole_in_the_middle_of_the_place_of_the_first() {
    let mut scene = Scene::new();
    let (_, [left, _]) = two_signs(&mut scene);
    let Some(LayerKind::Comp { comp: inner }) = scene.store.project().layer(left).map(|l| l.kind.clone()) else {
        panic!("a comp")
    };
    let bytes = [0, 0, 255, 255].repeat(16 * 32);
    let blue = Picture::from_planes([16, 32], Layout::Rgba8, Coding::default(), vec![bytes]).unwrap();
    scene.sources.media = Files::of(blue);
    let facts = |size| MediaFacts { kind: MediaKind::Image, size, fps: None, seconds: 0.0, has_sound: false };
    let (key, tall) = scene.edit(|e| {
        let square = e.add_media("a", "a.png", facts([32, 32]));
        let tall = e.add_media("b", "b.png", facts([16, 32]));
        let track = e.add_track(inner, None)?;
        let span = Span { start: Frame(0), end: Frame(50) };
        let layer = e.add_layer(inner, track, span, LayerKind::Image { media: square }, Name::Source)?;
        Ok((e.expose(&Address::layer(layer, SOURCE_FILE))?, tall))
    });
    scene.set(Thing::Layer(left), key.as_str(), Value::Ref(Some(Thing::Media(tall))));
    let picture = scene.shown(1);
    near(picture.at(3, 16), RED);
    near(picture.at(16, 16), BLUE);
    near(picture.at(29, 16), RED);
}
