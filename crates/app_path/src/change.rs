//! Changes to shapes that are more than one value: for commands and tools, inside `Store::edit` or a drag.

use crate::contour::{bounds, moved_path, to_point};
use crate::shape::{Form, corners, own_path};
use app_project::content::Path;
use app_project::schema::Sizes;
use app_project::{
    Address, Edit, EditError, Eval, Expressions, Family, ItemId, Key, KeyId, Moment, Name, Prop, Thing, Value,
};
use app_time::Frame;
use kurbo::{Affine, Rect};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The numbers a form is made from.
const FORM_NUMBERS: [&str; 3] = ["size", "points", "inner_radius"];

/// What a shape can have on top: `offset_on`, `trim_on`, `repeat_on` and the values that go with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Offset,
    Trim,
    Repeat,
}

/// A shape to add. What it does not say gets the default.
#[derive(Debug, Clone)]
pub struct NewShape {
    pub form: Form,
    /// Its middle, in pixels of the layer.
    pub position: [f64; 2],
    /// Counted from the middle. Only for `Form::Path`.
    pub path: Path,
    pub size: [f64; 2],
    /// Fill, stroke and so on, as he set them on the last one.
    pub look: Vec<(&'static str, Value)>,
}

fn at(shape: ItemId, param: &str) -> Address {
    Address::new(Thing::Item(shape), param)
}

fn choice(code: &str) -> Value {
    Value::Choice(code.into())
}

fn path_value(path: Path) -> Value {
    Value::Path(Arc::new(path))
}

fn tenth(n: f64) -> f64 {
    (n * 10.0).round() / 10.0
}

fn is_outline(edit: &Edit<'_>, shape: ItemId) -> bool {
    edit.project().item(shape).is_some_and(|i| i.kind.as_str() == "outline")
}

fn form_of(edit: &Edit<'_>, shape: ItemId) -> Result<Form, EditError> {
    match edit.project().prop(&at(shape, "form")).map(|p| &p.base) {
        Some(Value::Choice(form)) if is_outline(edit, shape) => Ok(Form::from_code(form)),
        _ => Err(EditError::Missing("the outline")),
    }
}

/// Puts a shape, or another part of a mask, on top of the others, with the first free number of its kind as its name.
/// `named` = the kind he knows it by, such as the form of an outline.
pub fn add_part(edit: &mut Edit<'_>, holder: Thing, kind: &str, named: &str) -> Result<ItemId, EditError> {
    let others = edit.project().items(holder).map_or(&[][..], |items| items.of(Family::Shape));
    let name = Name::next(named, others.iter().filter_map(|i| i.name.as_ref()));
    let part = edit.add_item(holder, Family::Shape, kind)?;
    edit.item(part)?.name = Some(name);
    Ok(part)
}

/// Puts a shape on top of the others in a vector layer or a mask.
pub fn add_shape(edit: &mut Edit<'_>, holder: Thing, new: NewShape) -> Result<ItemId, EditError> {
    let shape = add_part(edit, holder, "outline", new.form.code())?;
    let mut set = |param: &str, value: Value| edit.change_value(&at(shape, param), Frame(0), &value, false);
    let is_line = new.form == Form::Path && new.path.contours.iter().all(|c| !c.closed);
    set("form", choice(new.form.code()))?;
    set("position", Value::Pair(new.position))?;
    set("size", Value::Pair(new.size))?;
    set("path", path_value(new.path))?;
    for (param, value) in new.look {
        set(param, value)?;
    }
    if matches!(holder, Thing::Mask(_)) {
        return Ok(shape);
    }
    // A line without a stroke can not be seen: it gets one in the colour of the fill.
    let is_bare = matches!(value_now(edit, shape, "stroke"), Some(Value::Choice(c)) if &*c == "none");
    if is_line && is_bare {
        if let Some(color) = value_now(edit, shape, "fill_color") {
            edit.change_value(&at(shape, "stroke_color"), Frame(0), &color, false)?;
        }
        edit.change_value(&at(shape, "stroke"), Frame(0), &choice("color"), false)?;
        edit.change_value(&at(shape, "fill"), Frame(0), &choice("none"), false)?;
    }
    Ok(shape)
}

fn value_now(edit: &Edit<'_>, shape: ItemId, param: &str) -> Option<Value> {
    edit.project().prop(&at(shape, param)).map(|p| p.base.clone())
}

/// Changes the points themselves, in the value and in every keyframe, so the shape never jumps between two keys with
/// different points. A rectangle and the like becomes a path first.
pub fn change_points(
    edit: &mut Edit<'_>,
    shape: ItemId,
    expressions: Option<&dyn Expressions>,
    change: impl Fn(&Path) -> Path,
) -> Result<(), EditError> {
    convert_to_path(edit, shape, expressions)?;
    let prop = edit.prop(&at(shape, "path"))?;
    for value in std::iter::once(&mut prop.base).chain(prop.keys.iter_mut().map(|k| &mut k.value)) {
        if let Value::Path(path) = value {
            *path = Arc::new(change(path));
        }
    }
    Ok(())
}

/// A rectangle, ellipse, polygon or star becomes points he can move. What its numbers did over time, the path does.
pub fn convert_to_path(
    edit: &mut Edit<'_>,
    shape: ItemId,
    expressions: Option<&dyn Expressions>,
) -> Result<(), EditError> {
    if form_of(edit, shape)? == Form::Path {
        return Ok(());
    }
    let Some((base, paths)) = path_over_time(edit, shape, expressions) else {
        return Err(EditError::Missing("the comp"));
    };
    let keys = paths
        .into_iter()
        .map(|(frame, (path, hold))| Key { hold, ..Key::new(edit.new_id::<KeyId>(), frame, Value::Path(path)) });
    let prop = Prop { keys: keys.collect(), ..Prop::fixed(Value::Path(base)) };
    *edit.prop(&at(shape, "path"))? = prop;
    for param in FORM_NUMBERS {
        let prop = edit.prop(&at(shape, param))?;
        *prop = Prop::fixed(prop.base.clone());
    }
    edit.prop(&at(shape, "form"))?.base = choice("path");
    Ok(())
}

type Paths = BTreeMap<Frame, (Arc<Path>, bool)>;

/// The path the numbers make, and a key wherever it must have one.
fn path_over_time(edit: &Edit<'_>, shape: ItemId, run: Option<&dyn Expressions>) -> Option<(Arc<Path>, Paths)> {
    let project = edit.project();
    let mut eval = Eval::new(project);
    if let Some(run) = run {
        eval = eval.with_expressions(run);
    }
    let comp = project.comp_of(Thing::Item(shape))?;
    let values_at = |frame| eval.values(Thing::Item(shape), Moment::new(comp.id, frame));
    // One number of corners for all keys: a path can only move between keys with the same points.
    let corners = corners(&values_at(Frame(0)));
    let path_at = |frame| own_path(&values_at(frame), corners);
    let props: Vec<&Prop> = FORM_NUMBERS.iter().filter_map(|p| project.prop(&at(shape, p))).collect();
    let moving: Vec<&&Prop> = props.iter().filter(|p| p.is_animated()).collect();
    let is_driven = props.iter().any(|p| !p.drivers.is_empty() || p.expression.as_ref().is_some_and(|e| e.enabled));
    let is_straight = |p: &Prop| p.keys.iter().all(|k| k.after.is_empty() && k.before.is_empty());
    let frames: Vec<Frame> = match moving.as_slice() {
        _ if is_driven => (comp.range.start.0..comp.range.end.0).map(Frame).collect(),
        [] => Vec::new(),
        // One value going straight from key to key: so does the path.
        [one] if is_straight(one) => one.keys.iter().map(|k| k.frame).collect(),
        several => {
            let all: BTreeSet<Frame> = several.iter().flat_map(|p| p.keys.iter().map(|k| k.frame)).collect();
            let (first, last) = (all.first()?.0, all.last()?.0);
            (first..=last).map(Frame).collect()
        }
    };
    let holds = |frame| match moving.as_slice() {
        [one] if !is_driven && is_straight(one) => one.key_at(frame).is_some_and(|k| k.hold),
        _ => false,
    };
    let mut paths: Paths = frames.into_iter().map(|f| (f, (path_at(f), holds(f)))).collect();
    let still = path_at(Frame(0));
    let first = paths.values().next().map(|(p, _)| Arc::clone(p));
    if paths.values().all(|(p, _)| Some(p) == first.as_ref()) {
        paths.clear();
    }
    Some((first.unwrap_or(still), paths))
}

/// Another form. From points back to numbers it gets the size and the place the path has on `frame`.
pub fn set_form(
    edit: &mut Edit<'_>,
    shape: ItemId,
    form: Form,
    frame: Frame,
    expressions: Option<&dyn Expressions>,
) -> Result<(), EditError> {
    let was = form_of(edit, shape)?;
    if form == was {
        return Ok(());
    }
    if form == Form::Path {
        return convert_to_path(edit, shape, expressions);
    }
    if was == Form::Path {
        if let Some(area) = path_box(edit, shape, frame) {
            edit.prop(&at(shape, "size"))?.base = Value::Pair([tenth(area.width()), tenth(area.height())]);
            shift(edit, shape, area, frame)?;
        }
        edit.clear_keys(&at(shape, "path"), frame)?;
    }
    edit.change_value(&at(shape, "form"), frame, &choice(form.code()), false)
}

fn path_box(edit: &Edit<'_>, shape: ItemId, frame: Frame) -> Option<Rect> {
    match edit.project().value(&at(shape, "path"), frame) {
        Some(Value::Path(path)) => bounds(&path),
        _ => None,
    }
}

/// Moves the shape so that the middle of `area`, in its own pixels, becomes its 0, 0 without anything moving on screen.
fn shift(edit: &mut Edit<'_>, shape: ItemId, area: Rect, frame: Frame) -> Result<(), EditError> {
    let value = |param: &str| edit.project().value(&at(shape, param), frame);
    let turn = value("rotation").and_then(|v| v.number()).unwrap_or(0.0).to_radians();
    let [x, y] = value("scale").and_then(|v| v.pair()).unwrap_or([100.0; 2]).map(|n| n / 100.0);
    let by = (Affine::rotate(turn) * Affine::scale_non_uniform(x, y) * area.center()).to_vec2();
    let prop = edit.prop(&at(shape, "position"))?;
    for value in std::iter::once(&mut prop.base).chain(prop.keys.iter_mut().map(|k| &mut k.value)) {
        *value = value.map(|i, n| n + if i == 0 { by.x } else { by.y });
    }
    Ok(())
}

/// Puts the middle of a path at its own 0, 0, so it turns and scales around itself. Not when the path or its place is
/// animated: the points would no longer be where he put them.
pub fn center_path(edit: &mut Edit<'_>, shape: ItemId) -> Result<(), EditError> {
    let moves = |param: &str| {
        let prop = edit.project().prop(&at(shape, param));
        prop.is_none_or(|p| p.is_animated() || !p.drivers.is_empty() || p.expression.is_some())
    };
    if ["path", "position", "rotation", "scale"].into_iter().any(moves) {
        return Ok(());
    }
    let Some(area) = path_box(edit, shape, Frame(0)) else { return Ok(()) };
    if area.center().distance(to_point([0.0; 2])) < 1e-6 {
        return Ok(());
    }
    shift(edit, shape, area, Frame(0))?;
    if let Value::Path(path) = &mut edit.prop(&at(shape, "path"))?.base {
        *path = Arc::new(moved_path(path, &Affine::translate(-area.center().to_vec2())));
    }
    Ok(())
}

impl Modifier {
    fn code(self) -> &'static str {
        match self {
            Self::Offset => "offset",
            Self::Trim => "trim",
            Self::Repeat => "repeat",
        }
    }

    /// The switch that says whether the shape has it.
    pub fn switch(self) -> &'static str {
        match self {
            Self::Offset => "offset_on",
            Self::Trim => "trim_on",
            Self::Repeat => "repeat_on",
        }
    }
}

/// Gives a shape offset, trim or copies, or takes it away. Its numbers stay for the next time, their animation does not.
pub fn set_modifier(
    edit: &mut Edit<'_>,
    shape: ItemId,
    modifier: Modifier,
    on: bool,
    frame: Frame,
) -> Result<(), EditError> {
    edit.change_value(&at(shape, modifier.switch()), frame, &Value::Bool(on), false)?;
    if on {
        return if modifier == Modifier::Repeat { spread_copies(edit, shape, frame) } else { Ok(()) };
    }
    let start = format!("{}_", modifier.code());
    let specs = edit.project().specs(Thing::Item(shape));
    let own: Vec<_> = specs.iter().filter(|s| s.key.starts_with(&start)).map(|s| at(shape, &s.key)).collect();
    for param in own {
        edit.clear_keys(&param, frame)?;
        let prop = edit.prop(&param)?;
        prop.drivers.clear();
        prop.expression = None;
    }
    Ok(())
}

/// The first time, the copies start beside each other instead of on top.
fn spread_copies(edit: &mut Edit<'_>, shape: ItemId, frame: Frame) -> Result<(), EditError> {
    let param = at(shape, "repeat_position");
    let default = edit.project().spec(&param).map(|s| s.default_value(Sizes::none()));
    if edit.project().prop(&param).is_none_or(|p| p.is_animated() || Some(&p.base) != default.as_ref()) {
        return Ok(());
    }
    let Some(comp) = edit.project().comp_of(Thing::Item(shape)).map(|c| c.id) else { return Ok(()) };
    let width = {
        let eval = Eval::new(edit.project());
        let values = eval.values(Thing::Item(shape), Moment::new(comp, frame));
        let line = crate::shape::read(shape, &values).outline();
        crate::contour::outline_bounds(&line).map_or(0.0, |b| b.width())
    };
    if width > 0.0 {
        edit.prop(&param)?.base = Value::Pair([tenth(width * 1.2), 0.0]);
    }
    Ok(())
}
