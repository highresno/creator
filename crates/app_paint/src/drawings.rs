//! Drawings in time. Every keyframe of the value `drawing` holds a whole drawing until the next one; that is what makes
//! frame by frame animation, and moving, deleting and undoing them is the same as for every other keyframe.

use app_project::content::{BrushStroke, Drawing};
use app_project::{Address, Edit, EditError, KeyId, Prop, Value};
use app_time::Frame;
use std::sync::Arc;

fn drawing_of(value: &Value) -> Arc<Drawing> {
    if let Value::Drawing(drawing) = value { Arc::clone(drawing) } else { Arc::default() }
}

/// Is there a stroke in any of its drawings?
pub fn is_ever_painted(prop: &Prop) -> bool {
    let has_strokes = |value: &Value| matches!(value, Value::Drawing(d) if !d.strokes.is_empty());
    if prop.is_animated() { prop.keys.iter().any(|k| has_strokes(&k.value)) } else { has_strokes(&prop.base) }
}

/// The drawing that shows. Before the first key nothing does.
pub fn drawing_at(prop: &Prop, frame: Frame) -> Option<Arc<Drawing>> {
    if !prop.is_animated() {
        return Some(drawing_of(&prop.base));
    }
    prop.keys.iter().rev().find(|k| k.frame <= frame).map(|k| drawing_of(&k.value))
}

/// The drawings before and after the one that shows, to see them faintly while drawing.
pub fn around(prop: &Prop, frame: Frame) -> [Option<Arc<Drawing>>; 2] {
    let next = prop.keys.partition_point(|k| k.frame <= frame);
    let get = |i: Option<usize>| i.and_then(|i| prop.keys.get(i)).map(|k| drawing_of(&k.value));
    [get(next.checked_sub(2)), get(Some(next))]
}

/// The same in a mask: before the first drawing the first one shows, as every value is before its first key. Else
/// all of the layer would be gone until then.
pub fn drawing_in_mask(prop: &Prop, frame: Frame) -> Option<Arc<Drawing>> {
    drawing_at(prop, prop.keys.first().map_or(frame, |first| frame.max(first.frame)))
}

/// Adds a stroke to the right drawing. `start` = where the layer begins (for a mask: the comp).
///
/// With auto key on, a frame without a drawing gets a new one: empty for the brush, a copy of what shows for the eraser,
/// so there is something to erase and earlier frames stay as they are. With auto key off it goes on what shows.
pub fn paint(
    edit: &mut Edit<'_>,
    at: &Address,
    frame: Frame,
    start: Frame,
    stroke: BrushStroke,
    auto_key: bool,
) -> Result<(), EditError> {
    let prop = edit.prop(at)?;
    let shown = drawing_at(prop, frame);
    let here = prop.key_at(frame).is_some();
    let is_erasing = stroke.erase;
    let with = |drawing: Arc<Drawing>| {
        let mut drawing = Arc::unwrap_or_clone(drawing);
        drawing.strokes.push(Arc::new(stroke));
        Arc::new(drawing)
    };
    match shown {
        Some(shown) if here || !auto_key => {
            let key = prop.keys.iter_mut().rev().find(|k| k.frame <= frame).map(|k| &mut k.value);
            *key.unwrap_or(&mut prop.base) = Value::Drawing(with(shown));
            Ok(())
        }
        // The first drawing of all simply starts here.
        Some(shown) if !prop.is_animated() && (shown.strokes.is_empty() || frame == start) => {
            let value = Value::Drawing(with(shown));
            let new: KeyId = edit.new_id();
            let prop = edit.prop(at)?;
            prop.base = value.clone();
            prop.set_key(frame, value, new);
            Ok(())
        }
        shown => {
            let from = shown.filter(|_| is_erasing).unwrap_or_default();
            new_drawing(edit, at, frame, start, with(from))
        }
    }
}

/// Adds a stroke to what shows in this one frame. Those before and after stay as they are.
pub fn paint_once(edit: &mut Edit<'_>, at: &Address, frame: Frame, stroke: BrushStroke) -> Result<(), EditError> {
    let (here, next): (KeyId, KeyId) = (edit.new_id(), edit.new_id());
    let prop = edit.prop(at)?;
    let shown = drawing_at(prop, frame).unwrap_or_default();
    if prop.key_at(frame + Frame(1)).is_none() {
        prop.set_key(frame + Frame(1), Value::Drawing(Arc::clone(&shown)), next);
    }
    let mut drawing = Arc::unwrap_or_clone(shown);
    drawing.strokes.push(Arc::new(stroke));
    prop.set_key(frame, Value::Drawing(Arc::new(drawing)), here);
    Ok(())
}

/// A drawing of its own from this frame on: empty, or a copy to work on. What was there so far stays until then.
pub fn new_drawing(
    edit: &mut Edit<'_>,
    at: &Address,
    frame: Frame,
    start: Frame,
    drawing: Arc<Drawing>,
) -> Result<(), EditError> {
    let (first, new): (KeyId, KeyId) = (edit.new_id(), edit.new_id());
    let prop = edit.prop(at)?;
    if !prop.is_animated() && start < frame {
        prop.set_key(start, prop.base.clone(), first);
    }
    prop.set_key(frame, Value::Drawing(drawing), new);
    Ok(())
}
