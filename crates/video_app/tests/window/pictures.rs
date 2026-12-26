//! What layers show, all the way to the screen.

use crate::bench::Bench;
use app_project::content::BrushStroke;
use app_project::{
    Address, Edit, EditError, Family, LayerId, LayerKind, MediaFacts, MediaKind, Name, Place, Span, Thing, Value,
};
use app_time::Frame;

fn add(e: &mut Edit<'_>, kind: LayerKind, values: &[(&str, Value)]) -> Result<LayerId, EditError> {
    let comp = e.project().comps().next().map(|c| c.id).unwrap();
    let track = e.add_track(comp, None)?;
    let layer = e.add_layer(comp, track, Span { start: Frame(0), end: Frame(100) }, kind, Name::own("test"))?;
    set(e, Thing::Layer(layer), values)?;
    Ok(layer)
}

fn set(e: &mut Edit<'_>, owner: Thing, values: &[(&str, Value)]) -> Result<(), EditError> {
    values.iter().try_for_each(|(p, v)| e.change_value(&Address::new(owner, p), Frame(0), v, false))
}

fn pair(x: f64, y: f64) -> Value {
    Value::Pair([x, y])
}

#[test]
fn files_text_shapes_and_paint_are_seen() {
    let mut bench = Bench::with(&["layer.new_solid"]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/window/red.png");
    let facts = MediaFacts { kind: MediaKind::Image, size: [80, 40], fps: None, seconds: 0.0, has_sound: false };
    let store = &mut bench.window().desk.app.store;
    let made = store.edit("test", Place::default(), |e| {
        let below = e.project().comps().next().unwrap().layers().next().map(|l| l.id).unwrap();
        set(e, Thing::Layer(below), &[("solid_color", Value::Color([0.1, 0.12, 0.2, 1.0]))])?;
        let media = e.add_media("red", path, facts);
        let place = [("scale", pair(2400.0, 2400.0)), ("position", pair(1920.0, 1080.0)), ("anchor", pair(40.0, 20.0))];
        add(e, LayerKind::Image { media }, &place)?;
        let words = Value::StyledText(app_project::content::StyledText::plain("Create").into());
        add(
            e,
            LayerKind::Text,
            &[("text", words), ("font_size", Value::Number(500.0)), ("position", pair(1920.0, 1080.0))],
        )?;
        let layer = add(e, LayerKind::Vector, &[])?;
        let star = e.add_item(Thing::Layer(layer), Family::Shape, "outline")?;
        let look =
            [("form", Value::choice("star")), ("position", pair(600.0, 1600.0)), ("rotation", Value::Number(12.0))];
        set(e, Thing::Item(star), &look)?;
        let paint = add(e, LayerKind::Paint, &[])?;
        let points = (0..60).map(|i| f64::from(i) / 59.0);
        let points = points.map(|t| [1800.0 + 1600.0 * t, 1800.0 - 120.0 * (t * 9.0).sin(), 0.4 + 0.6 * t]).collect();
        let color = [0.2, 0.9, 0.5, 1.0];
        let stroke = BrushStroke { erase: false, size: 120.0, hardness: 0.6, opacity: 1.0, flow: 1.0, color, points };
        let comp = e.project().comp_of(Thing::Layer(paint)).unwrap().id;
        let painting = e.add_painting(comp, app_project::Name::own("P"), Some(paint))?;
        let part = e.add_item(Thing::Mask(painting), Family::Shape, "strokes")?;
        let user = e.add_item(Thing::Layer(paint), Family::Effect, "paint")?;
        set(e, Thing::Item(user), &[("painting", Value::Ref(Some(Thing::Mask(painting))))])?;
        app_paint::paint(e, &Address::new(Thing::Item(part), "drawing"), Frame(0), Frame(0), stroke, false)
    });
    made.unwrap();
    // It is read on another thread: a busy machine needs a moment for it.
    let is_red = |[r, g, b]: [u8; 3]| r > 200 && g < 70 && b < 60;
    bench.until("the picture from the file", |b| is_red(b.picture("all_kinds_of_layers").at(400, 330)));
    // The same on its clip, the second track from below.
    bench.until("the small picture on the clip", |bench| {
        let seen = bench.picture("all_kinds_of_layers");
        is_red(seen.at(346, 824)) && !is_red(seen.at(346, 857))
    });
    // Another colour profile is seen there too.
    let before = bench.picture("all_kinds_of_layers").at(346, 824);
    let made = bench.window().desk.app.store.edit("test", Place::default(), |e| {
        let media = e.project().media().next().map(|m| m.id).unwrap();
        e.media_item(media)?.color.picked = Some("slog3_sgamut3cine".into());
        Ok(())
    });
    made.unwrap();
    bench.until("a new small picture", |b| b.picture("all_kinds_of_layers").at(346, 824) != before);
}

#[test]
fn a_clip_says_where_its_film_ends_and_that_its_file_is_gone() {
    let mut bench = Bench::with(&["comp.new"]);
    let facts = MediaFacts {
        kind: MediaKind::Video,
        size: [1920, 1080],
        fps: Some(app_time::Fps::new(25, 1).unwrap()),
        seconds: 2.0,
        has_sound: false,
    };
    let made = bench.window().desk.app.store.edit("test", Place::default(), |e| {
        let gone = e.add_media("gone", "/nowhere/gone.mov", facts);
        let layer = add(e, LayerKind::Video { media: gone }, &[])?;
        e.layer(layer)?.source_start = -1.0;
        Ok(layer)
    });
    made.unwrap();
    bench.settle();
    bench.picture("clip_without_source");
}
