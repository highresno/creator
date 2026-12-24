//! Layers that stand in space, and cameras.

use crate::add_cmds::new_layer;
use crate::letters::Change;
use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need};
use app_project::schema::IN_SPACE;
use app_project::{Address, Edit, EditError, Layer, LayerId, LayerKind, Project, Thing, Value};

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("layer.new_camera", Need::Always, ActsOn::WholeComp, |app| {
            // It would film nothing when all is flat: the first one makes the picked layers stand in space, else all.
            let (first, frame) = (first_in_space(app), app.session.frame);
            new_layer(app, &LayerKind::Camera, |e, _| {
                let turn_on =
                    |l: &LayerId| e.change_value(&Address::layer(*l, IN_SPACE), frame, &Value::Bool(true), false);
                first.iter().try_for_each(turn_on)
            })
        }),
        Command::new("layer.three_d", Need::Check(can_stand), ActsOn::AllSelected, |app| {
            let (all, frame) = (app.target_values(IN_SPACE), app.session.frame);
            // Any one flat = all stand in space, so they always end up the same.
            let on = Value::Bool(all.iter().any(|at| !is_on(app.store.project(), at)));
            app.store.edit("layer.three_d", app.place(), |e| {
                all.iter().try_for_each(|at| e.change_value(at, frame, &on, false))
            })
        }),
    ]
}

fn is_on(project: &Project, at: &Address) -> bool {
    project.prop(at).is_some_and(|p| p.base == Value::Bool(true))
}

fn can_stand(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.target_values(IN_SPACE).is_empty(), "not_for_this_layer")
}

fn first_in_space(app: &App) -> Vec<LayerId> {
    let Some(comp) = app.comp() else { return Vec::new() };
    if comp.layers().any(|l| l.is_in_space()) {
        return Vec::new();
    }
    let picked = app.selected();
    let all = comp.layers().filter(|l| picked.is_empty() || picked.iter().any(|p| p.id == l.id));
    all.filter(|l| l.spec(IN_SPACE).is_some() && !comp.is_locked(l)).map(|l| l.id).collect()
}

/// What a camera looks at or focuses on must have a place, and not hang on the camera itself. Other values may point at
/// any layer.
pub(crate) fn may_be_faced(project: &Project, from: &[Address], layer: &Layer) -> bool {
    let owners = from.iter().filter_map(|at| if let Thing::Layer(id) = at.owner { Some(id) } else { None });
    let cameras: Vec<_> = owners.filter(|id| project.layer(*id).is_some_and(|l| l.kind == LayerKind::Camera)).collect();
    if cameras.is_empty() {
        return true;
    }
    let comp = project.comp_of(Thing::Layer(layer.id));
    layer.spec(IN_SPACE).is_some() && comp.is_some_and(|c| !c.hangs_on(layer.id, &cameras))
}

const DEEP: &str = "scale_z";

/// Has it something to spread in depth, so that there is a row for it?
pub(crate) fn has_depth(project: &Project, layer: LayerId) -> bool {
    project.rows(Thing::Layer(layer)).iter().any(|s| s.key == DEEP)
}

/// Makes a change. When the numbers of the scale are linked, the depth grows just as much as they do.
pub(crate) fn make_with_depth(
    how: &Change,
    e: &mut Edit<'_>,
    at: &Address,
    is_linked: bool,
    new: impl Fn(&Value) -> Value,
) -> Result<(), EditError> {
    let layer = if let Thing::Layer(layer) = at.owner { layer } else { return how.make(e, at, new) };
    if !is_linked || !has_depth(e.project(), layer) {
        return how.make(e, at, new);
    }
    let width = |e: &Edit<'_>| e.project().value(at, how.frame).and_then(|v| v.pair()).map_or(0.0, |[x, _]| x);
    let was = width(e);
    how.make(e, at, new)?;
    let times = width(e) / was;
    if was == 0.0 || times == 1.0 {
        return Ok(());
    }
    how.make(e, &Address::layer(layer, DEEP), |deep| deep.map(|_, n| n * times))
}
