//! What can be done with the expression on a value. The commands, the menus and the editor all use these, one call for
//! each picked layer (`App::same_value`).

use crate::written::written;
use app_project::{Address, Edit, EditError, Eval, Expressions, Key, LayerId, Project, Prop, Thing, Value};
use app_time::Frame;

/// He typed `code` for this value. Nothing typed takes the expression away. A value that follows another one stops
/// following: it is worked out by the one or the other.
/// `using` = the layer a shared graph is looked at from.
pub fn set(edit: &mut Edit<'_>, at: &Address, code: &str, using: Option<LayerId>) -> Result<(), EditError> {
    if code.trim().is_empty() {
        return remove(edit, at);
    }
    let made = written(&eval(edit.project(), using), at, code);
    let prop = edit.prop(at)?;
    // Changing the code of one that is off does not turn it on.
    let enabled = prop.expression.as_ref().is_none_or(|old| old.enabled);
    let seed = prop.expression.as_ref().and_then(|old| old.seed);
    prop.expression = Some(app_project::Expression { enabled, seed, ..made });
    prop.drivers.clear();
    Ok(())
}

pub fn turn(edit: &mut Edit<'_>, at: &Address, on: bool) -> Result<(), EditError> {
    if let Some(code) = &mut edit.prop(at)?.expression {
        code.enabled = on;
    }
    Ok(())
}

pub fn remove(edit: &mut Edit<'_>, at: &Address) -> Result<(), EditError> {
    edit.prop(at)?.expression = None;
    Ok(())
}

/// Keyframes that move the way the expression does, only where they are needed. Does nothing to a value without one.
pub fn to_keys(
    edit: &mut Edit<'_>,
    at: &Address,
    runner: &dyn Expressions,
    using: Option<LayerId>,
) -> Result<(), EditError> {
    let before = edit.project().clone();
    let prop = before.prop(at).ok_or(EditError::Missing("the value"))?;
    if !prop.expression.as_ref().is_some_and(|e| e.enabled) {
        return Ok(());
    }
    if !before.spec(at).is_none_or(|s| s.keyable) {
        return Err(EditError::BadValue(format!("{} can not have keyframes", at.param.as_str())));
    }
    let eval = eval(&before, using).with_expressions(runner);
    let (first, last) = frames(&eval, at);
    let shown = (first..=last).filter_map(|f| Some((Frame(f), eval.on_frame(at, Frame(f))?))).collect::<Vec<_>>();
    let keys = needed(&shown);
    let base = shown.first().map_or_else(|| prop.base.clone(), |(_, v)| v.clone());
    // One that never moves needs no keyframes.
    let still = shown.iter().all(|(_, v)| *v == base);
    let keys = if still { Vec::new() } else { keys };
    let keys = keys.into_iter().map(|(frame, value)| Key::new(edit.new_id(), frame, value)).collect();
    *edit.prop(at)? = Prop::keyed(base, keys);
    Ok(())
}

fn eval(project: &Project, using: Option<LayerId>) -> Eval<'_> {
    let eval = Eval::new(project);
    using.map_or(eval, |layer| Eval::new(project).used_by(layer))
}

/// The first and the last frame where the value can be seen, in its own rate: the layer inside the part of the comp that
/// is played, or all of the layer when it is outside.
fn frames(eval: &Eval<'_>, at: &Address) -> (i64, i64) {
    let project = eval.project();
    let layer = eval.layer_of(at.owner);
    let Some(comp) = project.comp_of(layer.map_or(at.owner, Thing::Layer)) else { return (0, 0) };
    let played = comp.range;
    let span = layer.and_then(|l| comp.layer(l)).map_or(played, |l| l.span);
    let start = span.start.max(Frame(0));
    let end = span.end.min(if start < played.end { played.end } else { span.end });
    let own = |f: Frame| project.fps_of(at.owner).map_or(f, |to| comp.fps.convert(f, to)).0;
    (own(start), own(end).saturating_sub(1).max(own(start)))
}

/// How far a keyframe between may be from the truth: less than anybody can see, also for a colour (0..1).
const NEAR: f64 = 1e-4;

/// The frames that can not be left out, as the line between two keyframes would not go through them. Each line is made
/// as long as it can be while it passes every frame on the way, so a slow curve can not drift off.
fn needed(all: &[(Frame, Value)]) -> Vec<(Frame, Value)> {
    let mut out: Vec<(Frame, Value)> = Vec::new();
    let mut lanes: Vec<(f64, f64)> = Vec::new();
    let mut last: Option<&(Frame, Value)> = None;
    for one in all {
        let (Some(from), Some(before)) = (out.last(), last) else {
            out.push(one.clone());
            last = Some(one);
            lanes = open(&one.1);
            continue;
        };
        if !reaches(from, one, &lanes) {
            let start = before.clone();
            lanes = open(&start.1);
            if start.0 != from.0 {
                out.push(start);
            }
        }
        if let Some(from) = out.last() {
            narrow(from, one, &mut lanes);
        }
        last = Some(one);
    }
    if let Some(end) = last.filter(|l| out.last().is_some_and(|o| o.0 != l.0)) {
        out.push(end.clone());
    }
    out
}

fn open(value: &Value) -> Vec<(f64, f64)> {
    vec![(f64::NEG_INFINITY, f64::INFINITY); value.numbers().len()]
}

fn slope(from: (&Frame, f64), to: (&Frame, f64)) -> f64 {
    (to.1 - from.1) / (*to.0 - *from.0).0.max(1) as f64
}

/// Does a straight line to this one pass all that came before it?
fn reaches(from: &(Frame, Value), to: &(Frame, Value), lanes: &[(f64, f64)]) -> bool {
    if from.1.numbers().is_empty() {
        return from.1 == to.1;
    }
    let ends = from.1.numbers().iter().zip(to.1.numbers());
    ends.zip(lanes).all(|((a, b), (low, high))| (*low..=*high).contains(&slope((&from.0, *a), (&to.0, *b))))
}

fn narrow(from: &(Frame, Value), to: &(Frame, Value), lanes: &mut [(f64, f64)]) {
    for ((a, b), lane) in from.1.numbers().iter().zip(to.1.numbers()).zip(lanes) {
        let (low, high) = (slope((&from.0, *a), (&to.0, b - NEAR)), slope((&from.0, *a), (&to.0, b + NEAR)));
        *lane = (lane.0.max(low), lane.1.min(high));
    }
}
