//! Drawings in time, on paint layers and in the mask he paints in.

use crate::drawing::PaintTarget;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_paint::{drawing_at, new_drawing};
use app_project::content::Drawing;
use app_project::{Address, EditError, Layer, LayerKind, Prop, Thing, Value};
use app_time::Frame;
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
    when(has || painted_mask(app).is_some(), "no_drawing_layer")
}

/// What is painted in time: a paint layer that is picked, or the mask he paints in.
struct Painted<'a> {
    at: Address,
    prop: &'a Prop,
    /// Where its first drawing begins.
    start: Frame,
    is_shown: bool,
}

fn painted_mask(app: &App) -> Option<Painted<'_>> {
    let Ok(PaintTarget::Mask(_, Some(part))) = app.paint_target() else { return None };
    let at = Address::new(Thing::Item(part), DRAWING);
    let prop = app.store.project().prop(&at)?;
    Some(Painted { at, prop, start: Frame(0), is_shown: true })
}

fn painted(app: &App) -> Vec<Painted<'_>> {
    if let Some(mask) = painted_mask(app) {
        return vec![mask];
    }
    let layers = app.targets().into_iter().filter_map(|id| app.store.project().layer(id));
    let paint = layers.filter(|l| l.kind == LayerKind::Paint);
    paint.filter_map(|l| of_layer(app, l)).collect()
}

fn of_layer<'a>(app: &App, layer: &'a Layer) -> Option<Painted<'a>> {
    let is_shown = layer.span.holds(app.session.frame.0 as f64);
    let (at, prop) = (Address::layer(layer.id, DRAWING), layer.params.get(DRAWING)?);
    Some(Painted { at, prop, start: layer.span.start, is_shown })
}

/// The drawing it starts with is there from its first frame.
fn is_free(app: &App, one: &Painted<'_>) -> bool {
    let frame = app.session.frame;
    one.is_shown && one.prop.key_at(frame).is_none() && (one.prop.is_animated() || frame != one.start)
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
    let all = painted(app);
    when(!all.is_empty(), "no_paint_layer")?;
    when(all.iter().any(|one| one.is_shown), "playhead_outside")?;
    when(all.iter().any(|one| is_free(app, one)), "already_a_drawing")
}

fn has_drawing(app: &App) -> Result<(), Reason> {
    has_room(app)?;
    let mut free = painted(app).into_iter().filter(|one| is_free(app, one));
    when(free.any(|one| to_copy(app, one.prop).is_some()), "no_drawing_to_copy")
}

/// A drawing at the playhead on everything that has room for one.
fn add(app: &mut App, step: &'static str, make: fn(&App, &Prop) -> Option<Arc<Drawing>>) -> Result<(), EditError> {
    let free = painted(app).into_iter().filter(|one| is_free(app, one));
    let new: Vec<_> = free.filter_map(|one| Some((make(app, one.prop)?, one.at, one.start))).collect();
    let frame = app.session.frame;
    app.store.edit(step, app.place(), |e| {
        new.into_iter().try_for_each(|(drawing, at, start)| new_drawing(e, &at, frame, start, drawing))
    })
}
