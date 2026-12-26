//! New comps, layers and effects.

use crate::drawing::fill_new_layer;
use crate::mask_cmds::some_picture;
use crate::needs::when;
use crate::value_rows::RowGroup;
use crate::{ActsOn, App, Command, Need, Reason};
use app_cutout::is_film;
use app_project::{
    Address, Comp, CompId, Edit, EditError, Family, ItemId, LayerId, LayerKind, Name, Project, Span, Thing, Value,
    ValueKind, schema,
};
use app_time::{Fps, Frame};
use std::sync::Arc;

/// Size and rate of a new comp, as in the prototype.
pub(crate) const USUAL: ([u32; 2], Fps) = ([3840, 2160], Fps::FPS_25);

pub fn commands() -> Vec<Command> {
    let mut out = vec![Command::new("comp.new", Need::Always, ActsOn::NotLayers, new_comp)];
    for (id, kind) in [
        ("layer.new_solid", LayerKind::Solid),
        ("layer.new_empty", LayerKind::Empty),
        ("layer.new_adjustment", LayerKind::Adjustment),
        ("layer.new_vector", LayerKind::Vector),
    ] {
        out.push(Command::new(id, Need::Always, ActsOn::NotLayers, move |app| {
            let color = app.shelf.last.get("solid_color").cloned().filter(|_| kind == LayerKind::Solid);
            new_layer(app, &kind, |e, layer| match color {
                Some(color) => e.change_value(&Address::layer(layer, "solid_color"), Frame(0), &color, false),
                None => Ok(()),
            })
        }));
    }
    for effect in schema::items(Family::Effect) {
        let id = format!("{}.{}", Family::Effect.code(), effect.key);
        let need = if schema::ON_FILMS.contains(&effect.key) { some_film } else { some_picture };
        out.push(Command::new(id, Need::Check(need), ActsOn::AllSelected, |app| add_effect(app, effect.key)));
    }
    out
}

fn new_comp(app: &mut App) -> Result<(), EditError> {
    let comp = app.store.edit("comp.new", app.place(), |e| {
        let name = Name::next("comp", e.project().comps().map(|c| &c.name));
        usual_comp(e, name)
    })?;
    app.open_comp(comp);
    Ok(())
}

fn usual_comp(e: &mut Edit<'_>, name: Name) -> Result<CompId, EditError> {
    let comp = e.add_comp(name, USUAL.0, USUAL.1, Frame(250));
    e.filing(Thing::Comp(comp))?.added = crate::files::now();
    Ok(comp)
}

/// Where a new layer goes: right above `below`, else on top. No comp yet: one is made.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NewLayer {
    pub comp: Option<CompId>,
    pub below: Option<LayerId>,
    /// As long as this, before anything else.
    pub over: Option<Span>,
    /// It starts here and lasts a few seconds. Neither of them = it is as long as the comp.
    pub from: Option<Frame>,
}

/// How long a new layer from the playhead is, in seconds.
const SHORT: f64 = 5.0;

impl NewLayer {
    fn span(self, comp: &Comp, kind: &LayerKind) -> Span {
        // With a camera that stops, the picture would jump in the middle.
        if *kind == LayerKind::Camera {
            return comp.range;
        }
        let short = |start| Span { start, end: (start + comp.fps.frame_at(SHORT)).min(comp.range.end) };
        self.over.or(self.from.filter(|f| comp.range.contains(*f)).map(short)).unwrap_or(comp.range)
    }
}

/// On a track of its own.
pub fn add_new_layer(e: &mut Edit<'_>, place: NewLayer, kind: &LayerKind) -> Result<(CompId, LayerId), EditError> {
    let comp = match place.comp.filter(|c| e.project().comp(*c).is_some()) {
        Some(comp) => comp,
        None => {
            let name = Name::next("comp", e.project().comps().map(|c| &c.name));
            usual_comp(e, name)?
        }
    };
    let home = e.project().comp(comp).cloned().ok_or(EditError::Missing("the comp"))?;
    // A camera goes on top: the topmost one is the one that films.
    let below = place.below.filter(|_| *kind != LayerKind::Camera).and_then(|b| home.layer(b)).map(|l| l.track);
    let track = match home.tracks.first() {
        Some(first) if home.layers().next().is_none() && !first.locked => first.id,
        _ => e.add_track(comp, below)?,
    };
    // A text is called what it says.
    let name = match kind {
        LayerKind::Text => Name::Source,
        _ => Name::next(kind.code(), home.layers().map(|l| &l.name)),
    };
    let layer = e.add_layer(comp, track, place.span(&home, kind), kind.clone(), name)?;
    fill_new_layer(e, layer, kind)?;
    Ok((comp, layer))
}

/// Above the picked layers, and then the picked one itself. `then` gives it what its kind starts with, in the same step.
pub(crate) fn new_layer(
    app: &mut App,
    kind: &LayerKind,
    then: impl FnOnce(&mut Edit<'_>, LayerId) -> Result<(), EditError>,
) -> Result<(), EditError> {
    // A text is typed in the picture at once.
    let place = if *kind == LayerKind::Text { app.drawn_layer_place() } else { app.new_layer_place() };
    let (comp, layer) = app.store.edit("layer.new", app.place(), |e| {
        let made = add_new_layer(e, place, kind)?;
        then(e, made.1)?;
        Ok(made)
    })?;
    app.open_comp(comp);
    app.pick_new([layer]);
    Ok(())
}

/// What he typed after its name goes into the value that says how much of it there is.
pub(crate) fn set_main(e: &mut Edit<'_>, item: ItemId, kind: &str, number: Option<f64>) -> Result<(), EditError> {
    let Some((number, spec)) = number.zip(schema::main_value(kind)) else { return Ok(()) };
    let value = if spec.kind() == ValueKind::Pair { Value::Pair([number; 2]) } else { Value::Number(number) };
    e.change_value(&Address::new(Thing::Item(item), &spec.key), Frame(0), &value, false)
}

fn some_film(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(schema::ON_FILMS.iter().any(|kind| !app.may_have_effect(kind).is_empty()), "no_film_picked")
}

fn add_effect(app: &mut App, kind: &str) -> Result<(), EditError> {
    let (targets, number) = (app.may_have_effect(kind), app.typed_number.take());
    let add = put_effect(app, kind, number);
    let new = app.store.edit("effect.add", app.place(), add)?;
    // Its values are what he wants next, and in Composite it has a row under its layer.
    targets.iter().zip(&new).for_each(|(layer, item)| app.open_group(*layer, RowGroup::Part(*item), false));
    app.session.parts = new.into_iter().collect();
    Ok(())
}

fn put_effect(
    app: &App,
    kind: &str,
    number: Option<f64>,
) -> impl FnOnce(&mut Edit<'_>) -> Result<Vec<ItemId>, EditError> + use<> {
    let (targets, kind) = (app.may_have_effect(kind), kind.to_owned());
    let fps = app.comp().map_or(USUAL.1, |c| c.fps);
    move |e| {
        let new = targets.iter().map(|layer| e.add_item(Thing::Layer(*layer), Family::Effect, &kind));
        let new: Vec<_> = new.collect::<Result<_, _>>()?;
        if kind == schema::GRAPH_EFFECT {
            crate::nodes::first_graph(e, &new, fps)?;
        }
        new.iter().try_for_each(|item| set_main(e, *item, &kind, number))?;
        Ok(new)
    }
}

impl App {
    /// The picked layers this effect does something on.
    fn may_have_effect(&self, kind: &str) -> Vec<LayerId> {
        let mut layers = self.with_picture();
        if schema::ON_FILMS.contains(&kind) {
            let project = self.store.project();
            layers.retain(|id| project.layer(*id).is_some_and(|layer| is_film(project, layer)));
        }
        layers
    }

    /// Shows an effect on the picked layers before he has chosen it, with the number he has typed. `None` = no more.
    pub fn try_effect(&mut self, kind: Option<&str>, number: Option<f64>) {
        let tried = kind.map(|kind| self.store.tried(put_effect(self, kind, number)));
        self.tried = tried.and_then(Result::ok);
    }

    /// What the viewer shows: the project, or what he only looks at.
    pub fn seen_project(&self) -> &Arc<Project> {
        self.tried.as_ref().unwrap_or_else(|| self.store.project())
    }
}
