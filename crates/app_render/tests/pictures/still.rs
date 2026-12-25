//! What stands still is not drawn again, and what is kept is never too old.

use super::graphs::Graph;
use super::scene::{RED, SIZE, Scene};
use app_project::content::StyledText;
use app_project::{Address, ItemId, LayerKind, Name, Thing, Value};
use app_render::{Gpu, Renderer, Shot};
use app_time::{Fps, Frame};
use std::sync::Arc;

/// Some of everything that is made from something else.
struct Much {
    scene: Scene,
    node: ItemId,
    blur: Thing,
    solid: Thing,
    inner: Thing,
    inner_blur: Thing,
    text: Thing,
    mask_user: Thing,
    mask_shape: Thing,
    adjust: Thing,
    moving: Thing,
}

fn text_of(words: &str) -> Value {
    Value::StyledText(Arc::new(StyledText::plain(words)))
}

fn keys(scene: &mut Scene, owner: Thing, param: &str, values: [(i64, Value); 2]) {
    for (frame, value) in values {
        scene.edit(|e| e.set_key(&Address::new(owner, param), Frame(frame), &value));
    }
}

impl Much {
    fn new() -> Self {
        let mut scene = Scene::new();
        // A comp that is shown twice.
        let inner_layer = scene.square(12.0, [0.1, 0.8, 0.3, 1.0]);
        let inner_blur = scene.effect_with(
            inner_layer,
            "gaussian_blur",
            &[("radius", Value::Number(3.0)), ("clip", Value::Bool(false))],
        );
        let inner_comp = scene.comp;
        scene.comp = scene.edit(|e| Ok(e.add_comp(Name::Word("test".into()), SIZE, Fps::FPS_25, Frame(50))));
        scene.solid([0.2, 0.2, 0.25, 1.0]);
        let twice = [scene.add(LayerKind::Comp { comp: inner_comp }), scene.add(LayerKind::Comp { comp: inner_comp })];
        scene.set(Thing::Layer(twice[1]), "position", Value::Pair([50.0, 20.0]));
        let square = scene.square(16.0, RED);
        let blur =
            scene.effect_with(square, "gaussian_blur", &[("radius", Value::Number(4.0)), ("clip", Value::Bool(false))]);
        let (mask, mask_user) = scene.mask_on(square, None);
        let size = [("size", Value::Pair([20.0, 20.0])), ("position", Value::Pair([32.0, 16.0]))];
        let mask_shape = Thing::Item(scene.shape(mask, "ellipse", &size));
        let mut graph = Graph::on_layer(scene, square);
        let node = graph.add("invert", &[]);
        graph.chain(&[node]);
        let mut scene = graph.scene;
        let text = scene.add(LayerKind::Text);
        scene.set(Thing::Layer(text), "text", text_of("Ab"));
        scene.set(Thing::Layer(text), "font_size", Value::Number(24.0));
        scene.set(Thing::Layer(text), "position", Value::Pair([2.0, 2.0]));
        scene.set(Thing::Layer(text), "anchor", Value::Pair([0.0, 0.0]));
        let adjust = scene.add(LayerKind::Adjustment);
        let adjust = scene.effect_with(adjust, "gaussian_blur", &[("radius", Value::Number(1.0))]);
        let moving = Thing::Layer(scene.square(4.0, [1.0, 1.0, 0.0, 1.0]));
        let (from, to) = (Value::Pair([4.0, 4.0]), Value::Pair([60.0, 28.0]));
        keys(&mut scene, moving, "position", [(20, from), (40, to)]);
        let solid = Thing::Layer(square);
        let (inner, text) = (Thing::Layer(inner_layer), Thing::Layer(text));
        Self { scene, node, blur, solid, inner, inner_blur, text, mask_user, mask_shape, adjust, moving }
    }

    /// How many steps this picture took.
    fn steps(&mut self, shot: &Shot) -> u64 {
        let before = self.scene.renderer.steps_done();
        self.scene.renderer.shown(self.scene.store.project(), shot, &self.scene.sources).unwrap();
        self.scene.renderer.steps_done() - before
    }

    /// Every time the same as from one that has never drawn anything.
    fn is_fresh(&mut self, gpu: &Gpu, shot: &Shot, what: &str) {
        let mut new = Renderer::new(gpu.clone());
        let wanted = new.shown(self.scene.store.project(), shot, &self.scene.sources).unwrap();
        let wanted = new.read(&wanted).unwrap();
        for round in 0..3 {
            assert!(self.scene.shown_as(shot) == wanted, "{what}, picture {round}");
        }
    }
}

#[test]
fn a_picture_that_stands_still_takes_nothing() {
    let mut much = Much::new();
    let shot = much.scene.shot();
    let first = much.steps(&shot);
    assert!(first > 20, "{first} steps is not much of a test");
    much.steps(&shot);
    much.steps(&shot);
    assert_eq!(much.steps(&shot), 0);
    // Another size is another picture, and the first one is still there after it.
    assert!(much.steps(&Shot { divide: 2, ..much.scene.shot() }) > 0);
    assert_eq!(much.steps(&shot), 0);
}

#[test]
fn only_what_moves_is_drawn_while_it_plays() {
    let mut much = Much::new();
    let at = |much: &Much, frame: f64| Shot { frame, ..much.scene.shot() };
    let first = much.steps(&at(&much, 20.0));
    much.steps(&at(&much, 21.0));
    let steps: Vec<_> = (22..30).map(|n| much.steps(&at(&much, f64::from(n)))).collect();
    // Everything below the adjustment layer stands still, but it is laid together anew; no blur, mask or graph is done.
    assert!(steps.iter().all(|n| *n * 2 < first), "{steps:?} of {first}");
}

#[test]
fn a_comp_that_is_shown_twice_is_drawn_once() {
    let mut scene = Scene::new();
    let layer = scene.square(12.0, RED);
    scene.effect_with(layer, "gaussian_blur", &[("radius", Value::Number(3.0)), ("clip", Value::Bool(false))]);
    let inner = scene.comp;
    let mut taken = [1, 2].map(|times| {
        scene.comp = scene.edit(|e| Ok(e.add_comp(Name::Word("test".into()), SIZE, Fps::FPS_25, Frame(50))));
        for _ in 0..times {
            scene.add(LayerKind::Comp { comp: inner });
        }
        scene.renderer = Renderer::new(Gpu::without_window().unwrap());
        scene.shown(1);
        scene.renderer.steps_done()
    });
    taken.sort_unstable();
    assert_eq!(taken[1] - taken[0], 1, "it only has to be laid on once more");
}

#[test]
fn nothing_that_is_kept_is_ever_too_old() {
    let mut much = Much::new();
    let gpu = Gpu::without_window().unwrap();
    let shot = much.scene.shot();
    much.is_fresh(&gpu, &shot, "at first");
    let number = Value::Number;
    let (node, solid) = (Thing::Item(much.node), much.solid);
    let changes: Vec<(&str, Thing, &str, Value)> = vec![
        ("the colour of a layer", solid, "solid_color", Value::Color([0.0, 0.2, 1.0, 1.0])),
        ("a value of an effect", much.blur, "radius", number(7.0)),
        ("how much of an effect there is", much.blur, "amount", number(40.0)),
        ("a node in a graph", node, "amount", number(30.0)),
        ("a layer in a comp in the comp", much.inner, "solid_color", Value::Color([1.0, 0.0, 1.0, 1.0])),
        ("an effect in a comp in the comp", much.inner_blur, "radius", number(1.0)),
        ("a word", much.text, "text", text_of("Cd")),
        ("the shape of a mask", much.mask_shape, "size", Value::Pair([8.0, 30.0])),
        ("how a mask is used", much.mask_user, "mask_feather", number(3.0)),
        ("an adjustment layer", much.adjust, "radius", number(4.0)),
        ("where a layer is", much.moving, "scale", Value::Pair([200.0, 200.0])),
        ("back again", much.blur, "radius", number(4.0)),
    ];
    let mut last = much.scene.shown_as(&shot);
    for (what, owner, param, value) in changes {
        much.scene.set(owner, param, value);
        much.is_fresh(&gpu, &shot, what);
        let now = much.scene.shown_as(&shot);
        assert!(now != last, "{what} makes no difference, so it is no test");
        last = now;
    }
    // In time, back and forth, in other sizes, and with an effect turned off and on.
    for frame in [20.0, 21.0, 30.0, 20.0, 0.0] {
        let shot = Shot { frame, ..much.scene.shot() };
        much.is_fresh(&gpu, &shot, &format!("frame {frame}"));
    }
    much.is_fresh(&gpu, &Shot { divide: 2, ..much.scene.shot() }, "half the size");
    much.scene.turn_off(much.blur);
    much.is_fresh(&gpu, &shot, "an effect that is turned off");
    assert!(much.scene.store.undo().is_some());
    much.is_fresh(&gpu, &shot, "undone");
}
