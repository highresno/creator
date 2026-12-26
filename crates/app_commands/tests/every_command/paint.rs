//! Paint layers for the scenes.

use app_commands::App;
use app_project::content::{BrushStroke, Drawing};
use app_project::{Address, Family, Layer, LayerId, LayerKind, Mask, Name, Project, Span, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

/// A picked paint layer with so many strokes.
pub fn add_paint(app: &mut App, strokes: usize, playhead: i64) {
    let (comp, place) = (app.session.comp.unwrap(), app.place());
    let points = vec![[0.0, 0.0, 1.0], [50.0, 50.0, 1.0]];
    let stroke =
        BrushStroke { erase: false, size: 10.0, hardness: 1.0, opacity: 1.0, flow: 1.0, color: [1.0; 4], points };
    let drawing = Drawing { strokes: std::iter::repeat_n(Arc::new(stroke), strokes).collect() };
    let made = app.store.edit("paint", place, |e| {
        let track = e.add_track(comp, None)?;
        let span = Span { start: Frame(0), end: Frame(250) };
        let layer = e.add_layer(comp, track, span, LayerKind::Paint, Name::next("paint", std::iter::empty()))?;
        let painting = e.add_painting(comp, Name::next("painting", std::iter::empty()), Some(layer))?;
        let part = e.add_item(Thing::Mask(painting), Family::Shape, "strokes")?;
        let value = Value::Drawing(Arc::new(drawing));
        e.change_value(&Address::new(Thing::Item(part), "drawing"), Frame(0), &value, false)?;
        let user = e.add_item(Thing::Layer(layer), Family::Effect, "paint")?;
        let to = Value::Ref(Some(Thing::Mask(painting)));
        e.change_value(&Address::new(Thing::Item(user), "painting"), Frame(0), &to, false)?;
        Ok(layer)
    });
    app.pick([made.unwrap()]);
    app.go_to(Frame(playhead));
}

/// A layer and what is painted on it, which lies beside it in the comp. `None` = the layer is gone.
pub fn with_paintings(project: &Project, layer: LayerId) -> Option<(&Layer, Vec<&Mask>)> {
    let layer = project.layer(layer)?;
    let effects = layer.items.of(Family::Effect).iter();
    Some((
        layer,
        effects.flat_map(|e| project.painting_of(e).into_iter().chain(project.mask_of(e))).map(|m| &**m).collect(),
    ))
}
