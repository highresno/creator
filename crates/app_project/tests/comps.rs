//! A comp that gets another size or another frame rate.

#![cfg(test)]

use app_geom::Point;
use app_project::content::{BrushStroke, Drawing};
use app_project::{
    Address, Axis, CompId, Edit, EditError, Eval, Family, LayerId, LayerKind, MaskId, Moment, Name, Place, Span, Store,
    Thing, Value,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

struct Scene {
    store: Store,
    comp: CompId,
}

impl Scene {
    fn new() -> Self {
        let mut store = Store::default();
        let made = store
            .edit("test", Place::default(), |e| Ok(e.add_comp(Name::own("C"), [1920, 1080], Fps::FPS_25, Frame(100))));
        Self { store, comp: made.unwrap() }
    }

    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn add(&mut self, comp: CompId, kind: LayerKind, values: &[(&str, Value)]) -> LayerId {
        self.edit(|e| {
            let track = e.add_track(comp, None)?;
            let layer = e.add_layer(comp, track, Span { start: Frame(0), end: Frame(100) }, kind, Name::own("L"))?;
            for (param, value) in values {
                e.change_value(&Address::layer(layer, param), Frame(0), value, false)?;
            }
            Ok(layer)
        })
    }

    /// Where a point of the layer's own picture is seen.
    fn seen(&self, layer: LayerId, at: Point) -> Point {
        let project = self.store.project();
        let comp = project.comp_of(Thing::Layer(layer)).unwrap().id;
        Eval::new(project).layer_matrix(layer, Moment::new(comp, Frame(10))).point(at)
    }

    fn pair(&self, owner: Thing, param: &str) -> Point {
        self.store.project().prop(&Address::new(owner, param)).unwrap().base.pair().unwrap()
    }
}

fn near(a: Point, b: Point) {
    assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} {b:?}");
}

fn at(x: f64, y: f64) -> Value {
    Value::Pair([x, y])
}

fn stroke() -> Value {
    let points = vec![[100.0, 200.0, 1.0]];
    let stroke =
        BrushStroke { erase: false, size: 9.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color: [1.0; 4], points };
    Value::Drawing(Arc::new(Drawing { strokes: vec![Arc::new(stroke)] }))
}

fn mask(e: &mut Edit<'_>, comp: CompId, follows: Option<LayerId>) -> Result<MaskId, EditError> {
    let mask = e.add_mask(comp, Name::own("M"), None)?;
    e.add_item(Thing::Mask(mask), Family::Shape, "outline")?;
    e.set_follows(mask, follows, Frame(0))?;
    Ok(mask)
}

#[test]
fn what_is_in_the_middle_stays_there_when_the_comp_gets_another_size() {
    let mut scene = Scene::new();
    let comp = scene.comp;
    let half = [("solid_size", at(300.0, 200.0)), ("scale", at(50.0, 50.0)), ("position", at(500.0, 300.0))];
    let flat = scene.add(comp, LayerKind::Solid, &half);
    let child = scene.add(comp, LayerKind::Solid, &half);
    let deep = [("three_d", Value::Bool(true)), ("position_z", Value::Number(400.0))];
    let deep = scene.add(comp, LayerKind::Solid, &deep);
    let camera = scene.add(comp, LayerKind::Camera, &[("focal", Value::Number(35.0))]);
    let adjustment = scene.add(comp, LayerKind::Adjustment, &[]);
    let hangs = scene.add(comp, LayerKind::Solid, &half);
    let painting = scene.edit(|e| {
        let painting = e.add_painting(comp, Name::own("P"), None)?;
        let part = e.add_item(Thing::Mask(painting), Family::Shape, "strokes")?;
        e.change_value(&Address::new(Thing::Item(part), "drawing"), Frame(0), &stroke(), false)?;
        Ok(part)
    });
    let vector = scene.add(comp, LayerKind::Vector, &[]);
    let outer = scene.edit(|e| Ok(e.add_comp(Name::own("O"), [1920, 1080], Fps::FPS_25, Frame(100))));
    let shows = scene.add(outer, LayerKind::Comp { comp }, &[("scale", at(50.0, 50.0))]);
    let (free, tied, shape) = scene.edit(|e| {
        e.set_parent(child, Some(flat), Frame(0))?;
        e.set_parent(hangs, Some(adjustment), Frame(0))?;
        e.set_key(&Address::layer(flat, "position"), Frame(0), &at(500.0, 300.0))?;
        e.set_key(&Address::layer(flat, "position"), Frame(20), &at(700.0, 300.0))?;
        e.add_ruler_guide(comp, Axis::X, 960)?;
        e.add_ruler_guide(comp, Axis::Y, 540)?;
        let shape = e.add_item(Thing::Layer(vector), Family::Shape, "outline")?;
        // A lock is about what he does to the layer, and it stays where it was.
        let track = e.project().layer(flat).unwrap().track;
        e.track(track)?.locked = true;
        Ok((mask(e, comp, None)?, mask(e, comp, Some(flat))?, shape))
    });
    let all = [flat, child, deep, hangs];
    let before = all.map(|l| scene.seen(l, [10.0, 20.0]));
    let was = scene.store.project().clone();
    let shape_of = |scene: &Scene, mask: MaskId| {
        let item = scene.store.project().mask(mask).unwrap().items.of(Family::Shape)[0].id;
        scene.pair(Thing::Item(item), "position")
    };
    let (free_at, tied_at, shape_at) =
        (shape_of(&scene, free), shape_of(&scene, tied), scene.pair(Thing::Item(shape), "position"));
    let shown = scene.seen(shows, [100.0, 200.0]);

    scene.edit(|e| e.resize_comp(comp, [1080, 1920]));
    let by = |[x, y]: Point| [x - 420.0, y + 420.0];
    for (layer, before) in all.into_iter().zip(before) {
        near(scene.seen(layer, [10.0, 20.0]), by(before));
    }
    near(scene.seen(adjustment, [0.0, 0.0]), [0.0, 0.0]);
    near(scene.pair(Thing::Item(shape), "position"), by(shape_at));
    near(scene.seen(vector, [0.0, 0.0]), [0.0, 0.0]);
    near(shape_of(&scene, free), by(free_at));
    near(shape_of(&scene, tied), tied_at);
    near(scene.pair(Thing::Item(painting), "position"), by([0.0; 2]));
    near(scene.seen(shows, by([100.0, 200.0])), shown);
    let guides = &scene.store.project().comp(comp).unwrap().ruler_guides;
    assert_eq!(guides.iter().map(|g| g.at).collect::<Vec<_>>(), [540, 960]);
    assert!(scene.store.project().prop(&Address::layer(camera, "focal")).unwrap().base.number().unwrap() > 35.0);

    // There and back is nothing at all, also by way of a size with half pixels.
    scene.edit(|e| e.resize_comp(comp, [1921, 1081]));
    scene.edit(|e| e.resize_comp(comp, [1920, 1080]));
    assert_eq!(all.map(|l| scene.pair(Thing::Layer(l), "position")), all.map(|l| pair_in(&was, l)));
}

fn pair_in(project: &app_project::Project, layer: LayerId) -> Point {
    project.prop(&Address::layer(layer, "position")).unwrap().base.pair().unwrap()
}

fn frames(scene: &Scene, layer: LayerId, param: &str) -> Vec<i64> {
    let prop = scene.store.project().prop(&Address::layer(layer, param)).unwrap();
    prop.keys.iter().map(|k| k.frame.0).collect()
}

#[test]
fn everything_keeps_its_second_when_the_comp_gets_another_rate() {
    let mut scene = Scene::new();
    let comp = scene.comp;
    let text = scene.add(comp, LayerKind::Text, &[]);
    let outer = scene.edit(|e| Ok(e.add_comp(Name::own("O"), [1920, 1080], Fps::FPS_25, Frame(100))));
    let shows = scene.add(outer, LayerKind::Comp { comp }, &[]);
    let letters = scene.edit(|e| {
        for frame in [0, 25, 75] {
            e.set_key(&Address::layer(text, "opacity"), Frame(frame), &Value::Number(1.0))?;
        }
        e.add_marker(Thing::Layer(text), Frame(50))?;
        e.layer(text)?.markers[0].length = Frame(10);
        let mask = mask(e, comp, None)?;
        let shape = e.project().mask(mask).unwrap().items.of(Family::Shape)[0].id;
        e.set_key(&Address::new(Thing::Item(shape), "opacity"), Frame(25), &Value::Number(1.0))?;
        let letters = e.add_item(Thing::Layer(text), Family::Animator, "letters")?;
        let track = e.project().layer(text).unwrap().track;
        e.track(track)?.locked = true;
        Ok(letters)
    });
    let was = scene.store.project().clone();
    let fast = Fps::new(50, 1).unwrap();
    scene.edit(|e| e.retime_comp(comp, fast));
    let project = scene.store.project();
    let home = project.comp(comp).unwrap();
    let layer = project.layer(text).unwrap();
    assert_eq!((home.fps, home.range.end, layer.span.end), (fast, Frame(200), Frame(200)));
    assert_eq!(frames(&scene, text, "opacity"), [0, 50, 150]);
    assert_eq!((layer.markers[0].frame, layer.markers[0].length), (Frame(100), Frame(20)));
    let shape = &home.masks().next().unwrap().items.of(Family::Shape)[0];
    assert_eq!(shape.params.get("opacity").unwrap().keys[0].frame, Frame(50));
    let delay = project.prop(&Address::new(Thing::Item(letters), "delay")).unwrap();
    assert_eq!(delay.base.number(), Some(4.0), "it is counted in frames");
    assert_eq!(project.source_seconds(project.layer(shows).unwrap()), Some(4.0));
    assert_eq!(project.layer(shows).unwrap().span.end, Frame(100), "the other comp has its own rate");
    scene.edit(|e| e.retime_comp(comp, Fps::FPS_25));
    assert!(scene.store.project().same_content(&was), "there and back");
}

#[test]
fn short_clips_never_lie_over_each_other_in_a_slower_comp() {
    let mut scene = Scene::new();
    let comp = scene.comp;
    let fast = Fps::new(60, 1).unwrap();
    let made = scene.edit(|e| {
        e.retime_comp(comp, fast)?;
        let track = e.add_track(comp, None)?;
        let add = |i| {
            let span = Span { start: Frame(i), end: Frame(i + 1) };
            e.add_layer(comp, track, span, LayerKind::Solid, Name::own("L"))
        };
        (0..7).map(add).collect::<Result<Vec<_>, _>>()
    });
    scene.edit(|e| e.set_key(&Address::layer(made[0], "opacity"), Frame(0), &Value::Number(1.0)));
    scene.edit(|e| e.set_key(&Address::layer(made[0], "opacity"), Frame(1), &Value::Number(2.0)));
    scene.edit(|e| e.retime_comp(comp, Fps::new(24, 1).unwrap()));
    let spans: Vec<_> = made.iter().map(|l| scene.store.project().layer(*l).unwrap().span).collect();
    assert!(spans.iter().all(|s| s.start < s.end) && spans.windows(2).all(|s| s[0].end <= s[1].start), "{spans:?}");
    assert_eq!(frames(&scene, made[0], "opacity"), [0], "one key on a frame");
}
