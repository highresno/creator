//! What an animator changes: `position`, `opacity`, ... or an axis of the font, `axis_wght`. A new animator changes
//! nothing; what is added starts with a value that shows at once.

use app_project::schema::{self, AXIS};
use app_project::{Address, Edit, EditError, Family, Item, ItemId, LayerId, Prop, Thing, Value};
use app_time::Frame;

const SWITCH: &str = "_on";

/// Everything an animator can change, in the order of the panel. A font's axes come on top.
pub fn changes() -> impl Iterator<Item = &'static str> {
    let letters = schema::items(Family::Animator).iter().filter(|spec| spec.key == "letters");
    letters.flat_map(|spec| spec.params).filter_map(|p| p.key.strip_suffix(SWITCH))
}

pub fn does_change(animator: &Item, what: &str) -> bool {
    if what.starts_with(AXIS) {
        return animator.params.get(what).is_some();
    }
    let switch = animator.params.get(&format!("{what}{SWITCH}"));
    switch.is_some_and(|p| p.base == Value::Bool(true))
}

pub(crate) fn does_anything(animator: &Item) -> bool {
    changes().any(|what| does_change(animator, what))
        || animator.params.iter().any(|(key, _)| key.as_str().starts_with(AXIS))
}

/// Adds a change to `animator`, or to a new one when there is none or it has this change already. `frame` = the
/// playhead, for what the text looks like now.
pub fn add_change(
    edit: &mut Edit<'_>,
    layer: LayerId,
    animator: Option<ItemId>,
    what: &str,
    frame: Frame,
) -> Result<ItemId, EditError> {
    let owner = Thing::Layer(layer);
    let known = edit.project().items(owner).map_or(&[][..], |items| items.of(Family::Animator));
    let free = known.iter().find(|i| Some(i.id) == animator && !does_change(i, what)).map(|i| i.id);
    let item = match free {
        Some(item) => item,
        None => edit.add_item(owner, Family::Animator, "letters")?,
    };
    if let Some(tag) = what.strip_prefix(AXIS) {
        let font = edit.project().font_of(owner).ok_or(EditError::Missing("the font"))?;
        let axis = font.axis(tag).ok_or(EditError::Missing("the axis"))?;
        let now = edit.project().value(&Address::new(owner, what), frame).and_then(|v| v.number());
        let now = now.unwrap_or(axis.default);
        let far = if axis.max - now >= now - axis.min { axis.max } else { axis.min };
        edit.item(item)?.params.insert(what, Prop::fixed(Value::Number(far)));
        return Ok(item);
    }
    let size = edit.project().value(&Address::new(owner, "font_size"), frame).and_then(|v| v.number()).unwrap_or(0.0);
    let mut set =
        |param: &str, value: Value| edit.change_value(&Address::new(Thing::Item(item), param), frame, &value, false);
    set(&format!("{what}{SWITCH}"), Value::Bool(true))?;
    let first = match what {
        "position" => Value::Pair([0.0, (size * 0.6).round()]),
        "scale" => Value::Pair([0.0; 2]),
        "rotation" => Value::Number(45.0),
        "skew" => Value::Number(30.0),
        "opacity" => Value::Number(0.0),
        "blur" => Value::Number((size * 0.2).round()),
        "stroke_width" => Value::Number((size * 0.03).round().max(2.0)),
        "tracking" => Value::Number(200.0),
        "line_height" => Value::Number(40.0),
        _ => return Ok(item), // the default shows
    };
    set(what, first)?;
    Ok(item)
}

/// The keyframes and expressions of the change go with it.
pub fn remove_change(edit: &mut Edit<'_>, animator: ItemId, what: &str) -> Result<(), EditError> {
    if what.starts_with(AXIS) {
        let gone = edit.item(animator)?.params.remove(what);
        return gone.map(|_| ()).ok_or(EditError::Missing("the change"));
    }
    let at = |param: &str| Address::new(Thing::Item(animator), param);
    edit.reset_value(&at(what))?;
    edit.reset_value(&at(&format!("{what}{SWITCH}")))
}
