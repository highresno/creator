//! Drawings in time on paint layers.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_paint::{drawing_at, new_drawing};
use app_project::content::Drawing;
use app_project::{Address, EditError, Layer, LayerKind, Prop, Value};
use std::sync::Arc;

const DRAWING: &str = "drawing";

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("paint.new_drawing", Need::Check(has_room), ActsOn::AllSelected, |app| {
            add(app, "paint.new_drawing", |_, _| Some(Arc::default()))
        }),
        Command::new("paint.duplicate_drawing", Need::Check(has_drawing), ActsOn::AllSelected, |app| {
            add(app, "paint.duplicate_drawing", to_copy)
        }),
        Command::new("paint.onion", Need::Check(some_drawings), ActsOn::NotLayers, |app| {
            app.session.view.onion = !app.session.view.onion;
            Ok(())
        }),
    ]
}

fn some_drawings(app: &App) -> Result<(), Reason> {
    Need::Comp.check(app)?;
    let has = app.comp().is_some_and(|c| c.layers().any(|l| l.kind == LayerKind::Paint));
    when(has, "no_drawing_layer")
}

fn paint_layers(app: &App) -> Vec<(&Layer, &Prop)> {
    let layers = app.targets().into_iter().filter_map(|id| app.store.project().layer(id));
    let paint = layers.filter(|l| l.kind == LayerKind::Paint);
    paint.filter_map(|l| Some((l.as_ref(), l.params.get(DRAWING)?))).collect()
}

fn is_shown(app: &App, layer: &Layer) -> bool {
    layer.span.holds(app.session.frame.0 as f64)
}

/// The drawing a layer starts with is there from its first frame.
fn is_free(app: &App, layer: &Layer, prop: &Prop) -> bool {
    let frame = app.session.frame;
    is_shown(app, layer) && prop.key_at(frame).is_none() && (prop.is_animated() || frame != layer.span.start)
}

/// The picked one, else the one that shows.
fn to_copy(app: &App, prop: &Prop) -> Option<Arc<Drawing>> {
    let picked = prop.keys.iter().find(|k| app.session.keys.contains(&k.id)).map(|k| &k.value);
    match picked {
        Some(Value::Drawing(drawing)) => Some(Arc::clone(drawing)),
        _ => drawing_at(prop, app.session.frame).filter(|d| prop.is_animated() || !d.strokes.is_empty()),
    }
}

fn has_room(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let layers = paint_layers(app);
    when(!layers.is_empty(), "no_paint_layer")?;
    when(layers.iter().any(|(l, _)| is_shown(app, l)), "playhead_outside")?;
    when(layers.iter().any(|(l, prop)| is_free(app, l, prop)), "already_a_drawing")
}

fn has_drawing(app: &App) -> Result<(), Reason> {
    has_room(app)?;
    let mut free = paint_layers(app).into_iter().filter(|(l, prop)| is_free(app, l, prop));
    when(free.any(|(_, prop)| to_copy(app, prop).is_some()), "no_drawing_to_copy")
}

/// A drawing at the playhead on every layer that has room for one.
fn add(app: &mut App, step: &'static str, make: fn(&App, &Prop) -> Option<Arc<Drawing>>) -> Result<(), EditError> {
    let free = paint_layers(app).into_iter().filter(|(l, prop)| is_free(app, l, prop));
    let new = free.filter_map(|(l, prop)| Some((l.id, l.span.start, make(app, prop)?)));
    let (new, frame): (Vec<_>, _) = (new.collect(), app.session.frame);
    app.store.edit(step, app.place(), |e| {
        new.into_iter()
            .try_for_each(|(l, start, drawing)| new_drawing(e, &Address::layer(l, DRAWING), frame, start, drawing))
    })
}
