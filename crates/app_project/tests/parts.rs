//! Text and vector layers, and paintings: which values they have, and which are shown when.

#![cfg(test)]

use app_project::content::{BrushStroke, Drawing, Font, FontAxis};
use app_project::{Address, Family, LayerId, LayerKind, Name, Place, Span, Store, Thing, Value};
use app_time::{Fps, Frame};
use std::sync::Arc;

fn with_layer(kind: LayerKind) -> (Store, LayerId) {
    let mut store = Store::default();
    let layer = store
        .edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            let span = Span { start: Frame(0), end: Frame(100) };
            e.add_layer(comp, track, span, kind, Name::Source)
        })
        .unwrap();
    (store, layer)
}

fn rows(store: &Store, owner: Thing) -> Vec<String> {
    store.project().rows(owner).iter().map(|s| s.key.to_string()).collect()
}

fn set(store: &mut Store, owner: Thing, key: &str, value: Value) {
    store
        .edit("set", Place::default(), |e| e.change_value(&Address::new(owner, key), Frame(0), &value, false))
        .unwrap();
}

#[test]
fn rows_come_and_go_with_the_choices() {
    let (mut store, layer) = with_layer(LayerKind::Vector);
    let add = |store: &mut Store| {
        store.edit("add", Place::default(), |e| e.add_item(Thing::Layer(layer), Family::Shape, "outline")).unwrap()
    };
    let shape = Thing::Item(add(&mut store));
    let has = |store: &Store, key: &str| rows(store, shape).iter().any(|k| k == key);
    assert!(has(&store, "size") && has(&store, "fill_color") && !has(&store, "path") && !has(&store, "stroke_width"));
    set(&mut store, shape, "form", Value::choice("star"));
    set(&mut store, shape, "stroke", Value::choice("linear"));
    assert!(
        ["points", "inner_radius", "stroke_gradient", "gradient_start", "stroke_width"].iter().all(|k| has(&store, k))
    );
    set(&mut store, shape, "combine", Value::choice("subtract"));
    assert!(!has(&store, "fill") && !has(&store, "stroke_width") && !has(&store, "gradient_start"));
    assert!(!has(&store, "trim_start"));
    set(&mut store, shape, "trim_on", Value::Bool(true));
    assert!(has(&store, "trim_start") && !has(&store, "trim_on"));
}

#[test]
fn a_font_brings_its_axes_as_values() {
    let (mut store, layer) = with_layer(LayerKind::Text);
    let layer = Thing::Layer(layer);
    let shown = rows(&store, layer);
    let size = shown.iter().position(|k| k == "font_size").unwrap();
    assert_eq!(shown[size + 1..size + 6], ["axis_opsz", "axis_wdth", "axis_wght", "axis_ROND", "axis_slnt"]);
    let value = |store: &Store, key: &str| store.project().value(&Address::new(layer, key), Frame(0));
    assert_eq!(value(&store, "axis_opsz"), Some(Value::Number(144.0)), "follows the size of the letters");
    set(&mut store, layer, "axis_wght", Value::Number(5000.0));
    assert_eq!(value(&store, "axis_wght"), Some(Value::Number(1000.0)), "the font says how far it goes");

    let axis = FontAxis { tag: "SOFT".to_owned(), name: "Softness".to_owned(), min: 0.0, default: 20.0, max: 50.0 };
    let other = Font { family: "Other".to_owned(), axes: vec![axis], ..Font::built_in() };
    set(&mut store, layer, "font", Value::Font(other.into()));
    let shown = rows(&store, layer);
    assert!(shown.contains(&"axis_SOFT".to_owned()) && !shown.contains(&"axis_wght".to_owned()));
    assert_eq!(value(&store, "axis_SOFT"), Some(Value::Number(20.0)));
}

#[test]
fn parts_only_go_where_they_belong() {
    for (kind, fits) in [(LayerKind::Vector, Family::Shape), (LayerKind::Text, Family::Animator)] {
        let (mut store, layer) = with_layer(kind);
        for (family, item) in [(Family::Shape, "outline"), (Family::Animator, "letters")] {
            let added = store.edit("add", Place::default(), |e| e.add_item(Thing::Layer(layer), family, item));
            assert_eq!(added.is_ok(), family == fits);
        }
    }
}

#[test]
fn a_drawing_holds_until_the_next_one() {
    let (mut store, layer) = with_layer(LayerKind::Paint);
    let comp = store.project().comp_of(Thing::Layer(layer)).unwrap().id;
    let made = store.edit("painting", Place::default(), |e| {
        let painting = Thing::Mask(e.add_painting(comp, Name::own("P"), Some(layer))?);
        assert!(e.add_item(painting, Family::Shape, "outline").is_err(), "an outline has no colour to paint with");
        e.add_item(painting, Family::Shape, "strokes")
    });
    let at = Address::new(Thing::Item(made.unwrap()), "drawing");
    let stroke = |x| {
        let points = vec![[x, 0.0, 1.0]];
        Arc::new(BrushStroke {
            erase: false,
            size: 10.0,
            hardness: 1.0,
            opacity: 1.0,
            flow: 1.0,
            color: [1.0; 4],
            points,
        })
    };
    let drawing = |x| Value::Drawing(Drawing { strokes: vec![stroke(x)] }.into());
    for (frame, x) in [(0, 1.0), (10, 2.0)] {
        store.edit("paint", Place::default(), |e| e.set_key(&at, Frame(frame), &drawing(x))).unwrap();
    }
    let shown = [0, 9, 10, 50].map(|f| store.project().value(&at, Frame(f)));
    assert_eq!(shown, [1.0, 1.0, 2.0, 2.0].map(|x| Some(drawing(x))));
    let bad = Value::Drawing(Drawing { strokes: vec![stroke(f64::NAN)] }.into());
    assert!(store.edit("paint", Place::default(), |e| e.change_value(&at, Frame(0), &bad, false)).is_err());
}
