//! What is done to picked layers.

use crate::needs::Reason;
use crate::{ActsOn, App, Command, Need};
use app_project::{Edit, EditError, LayerId, Span};
use app_time::Frame;

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("layer.delete", Need::Targets, ActsOn::AllSelected, |app| {
            let (Some(comp), frame) = (app.session.comp, app.session.frame) else { return Ok(()) };
            each(app, "layer.delete", move |e, layer| e.remove_layer(comp, layer, frame))?;
            app.pick([]);
            Ok(())
        }),
        Command::new("km.mute", Need::Targets, ActsOn::AllSelected, |app| {
            let Some(comp) = app.session.comp else { return Ok(()) };
            // Any one on = turn all off, so they always end up the same.
            let targets = app.targets();
            let mute = app.selected().iter().any(|l| targets.contains(&l.id) && !l.muted);
            each(app, "km.mute", move |e, layer| {
                e.layer(comp, layer)?.muted = mute;
                Ok(())
            })
        }),
        nudge("layer.nudge_left", -1, |a| has_room(a, -1)),
        nudge("layer.nudge_right", 1, |a| has_room(a, 1)),
        nudge("layer.nudge_left_10", -10, |a| has_room(a, -10)),
        nudge("layer.nudge_right_10", 10, |a| has_room(a, 10)),
    ]
}

/// The same change on every target, as one step.
fn each(
    app: &mut App,
    step: &'static str,
    change: impl Fn(&mut Edit<'_>, LayerId) -> Result<(), EditError>,
) -> Result<(), EditError> {
    let targets = app.targets();
    app.store.edit(step, app.place(), |e| targets.iter().try_for_each(|layer| change(e, *layer)))
}

fn nudge(id: &'static str, by: i64, need: fn(&App) -> Result<(), Reason>) -> Command {
    Command::new(id, Need::Check(need), ActsOn::AllSelected, move |app| {
        let (Some(comp), step) = (app.session.comp, room(app, by)) else { return Ok(()) };
        each(app, id, move |e, layer| {
            let span = &mut e.layer(comp, layer)?.span;
            *span = moved(*span, step);
            Ok(())
        })
    })
}

fn moved(span: Span, by: i64) -> Span {
    Span { start: span.start + Frame(by), end: span.end + Frame(by) }
}

fn has_room(app: &App, by: i64) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    if room(app, by) == 0 { Err(Reason("no_room")) } else { Ok(()) }
}

/// How far the picked clips can go together: they stop at the next clip on their own track.
fn room(app: &App, by: i64) -> i64 {
    let (Some(comp), targets) = (app.comp(), app.targets()) else { return 0 };
    let others = || comp.layers.values().filter(|l| !targets.contains(&l.id));
    let mut far = by.abs();
    for layer in targets.iter().filter_map(|t| comp.layers.get(t)) {
        for other in others().filter(|o| o.track == layer.track) {
            let gap = if by > 0 { other.span.start - layer.span.end } else { layer.span.start - other.span.end };
            if gap.0 >= 0 {
                far = far.min(gap.0);
            }
        }
    }
    far * by.signum()
}
