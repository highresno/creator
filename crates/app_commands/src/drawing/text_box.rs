//! The edges of a text box, which wrap the text anew, and the two handles of an animator that takes a range of it.

use super::{Kind, Pointer, ToolDrag};
use crate::holding::Start;
use crate::{App, ViewTool};
use app_geom::{Mat3, Point};
use app_project::{Address, EditError, Eval, Family, ItemId, LayerId, LayerKind, Moment, Thing, Value};
use app_text::{Fonts, Layout, Unit, UnitBox, text_picture, unit_boxes};
use std::sync::Arc;

/// How close the pointer must be to a line of the range, on the screen.
const REACH: f64 = 7.0;

/// Which edges go along: -1 = left or top, 1 = right or bottom, 0 = neither.
pub type Edges = [i8; 2];

pub(super) struct BoxDrag {
    layer: LayerId,
    edges: Edges,
    start: Start,
    to_layer: Mat3,
    from: Point,
    size: Point,
    /// Where the anchor is, and whether that is the middle of the box.
    anchor: Point,
    is_centered: bool,
    now: Moment,
    fonts: Arc<Fonts>,
}

impl App {
    /// The text he has picked alone, when it has a box: its handles wrap it anew and do not scale it.
    pub fn text_box_to_pull(&self) -> Option<LayerId> {
        let &[layer] = &self.targets()[..] else { return None };
        // The handles are on a shape of its mask then.
        if self.held_shapes().is_some() {
            return None;
        }
        self.store.project().layer(layer).filter(|l| l.kind == LayerKind::Text)?;
        let kind = self.eval().values(Thing::Layer(layer), self.now()?).choice("box");
        (&*kind != "point").then_some(layer)
    }

    pub fn pull_text_box(&self, pointer: Pointer, edges: Edges) -> Option<ToolDrag> {
        let layer = self.text_box_to_pull()?;
        let (now, to_layer) = (self.now()?, self.seen_matrix(layer)?.inverse()?);
        let ([x0, y0, x1, y1], start) = (self.layer_box(layer)?, self.start(layer, &[])?);
        let drag = BoxDrag {
            layer,
            edges,
            from: to_layer.point(pointer.at),
            to_layer,
            size: [x1 - x0, y1 - y0],
            anchor: start.anchor(),
            is_centered: self.off_center_of([layer]).is_empty(),
            start,
            now,
            fonts: Arc::clone(&self.fonts),
        };
        Some(ToolDrag::new(Kind::Box(Box::new(drag)), pointer, self.session.clone()))
    }

    /// The animator whose range is shown over the text.
    fn shown_range(&self) -> Option<(LayerId, ItemId, Layout, Vec<UnitBox>, f64)> {
        let (project, now) = (self.store.project(), self.now()?);
        let layer = self.session.active.and_then(|l| project.layer(l))?;
        let is_open = self.is_shown(layer) && !self.session.view.clean && self.session.typing.is_none();
        if layer.kind != LayerKind::Text || !is_open || self.session.view_tool != ViewTool::Select {
            return None;
        }
        let parts = &self.session.parts;
        let animator = layer.items.of(Family::Animator).iter().find(|a| parts.contains(&a.id))?.id;
        let (eval, owner) = (self.eval(), Thing::Item(animator));
        let values = eval.values(owner, now);
        if &*values.choice("timing") != "range" || &*values.choice("order") != "forward" {
            return None;
        }
        let layout = self.text_layout(layer.id)?;
        let units = unit_boxes(&layout, Unit::from_code(&values.choice("unit")));
        let shift = values.number("range_shift");
        (!units.is_empty()).then_some((layer.id, animator, layout, units, shift))
    }

    /// The start and the end of the range of the picked animator, over the letters.
    pub fn range_handles(&self) -> Vec<RangeHandle> {
        let found = || {
            let (layer, animator, layout, units, shift) = self.shown_range()?;
            let to_comp = self.seen_matrix(layer)?;
            let one = |which: &'static str| {
                let to = Address::new(Thing::Item(animator), which);
                let at = (self.eval().value(&to, self.now()?)?.number()? + shift) / 100.0;
                let at = at.clamp(0.0, 1.0) * units.len() as f64;
                let i = (at.floor() as usize).min(units.len() - 1);
                let unit = units.get(i)?;
                let x = unit.bounds.x0 + unit.bounds.width() * (at - i as f64);
                let [top, bottom] = reach(&layout, unit)?;
                Some(RangeHandle { which, line: [[x, top], [x, bottom]].map(|p| to_comp.point(p)) })
            };
            Some(["start", "end"].into_iter().filter_map(one).collect())
        };
        found().unwrap_or_default()
    }

    /// The one under the pointer. Where both are, the end: it is the one that can go somewhere from 0.
    pub fn range_under(&self, pointer: &Pointer) -> Option<&'static str> {
        let away = |h: &RangeHandle| {
            let ([a, b], p) = (h.line, pointer.at);
            let ([dx, dy], [px, py]) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let along = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
            pointer.distance([a[0] + dx * along, a[1] + dy * along])
        };
        let near = self.range_handles().into_iter().rev().map(|h| (away(&h), h.which)).filter(|(d, _)| *d < REACH);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, which)| which)
    }

    pub(super) fn range_press(&self, which: &'static str) -> Option<RangeDrag> {
        let (layer, animator, layout, units, shift) = self.shown_range()?;
        let to_layer = self.seen_matrix(layer)?.inverse()?;
        Some(RangeDrag { at: Address::new(Thing::Item(animator), which), to_layer, layout, units, shift })
    }
}

/// From the top of the first line of a unit to under the last.
fn reach(layout: &Layout, unit: &UnitBox) -> Option<[f64; 2]> {
    let line = |letter: Option<&usize>| layout.lines.get(layout.letters.get(*letter?)?.line);
    let (first, last) = (line(unit.letters.first())?, line(unit.letters.last())?);
    Some([first.y - first.ascent, last.y + last.descent])
}

impl BoxDrag {
    /// The edge on the other side stays where it is, and a middle stays the middle.
    pub fn moved(&self, app: &mut App, to: &Pointer) -> Result<(), EditError> {
        let at = self.to_layer.point(to.at);
        let by = [0, 1].map(|i| (at[i] - self.from[i]) * f64::from(self.edges[i]));
        if !by.iter().all(|n| n.is_finite()) {
            return Ok(());
        }
        let size = [0, 1].map(|i| (self.size[i] + by[i]).round().max(1.0));
        let (frame, auto) = (app.session.frame, app.session.auto_key);
        if !app.store.is_dragging() {
            app.store.begin_drag("step.text_box", app.place())?;
        }
        app.store.drag(|e| {
            let set = |param: &'static str| Address::layer(self.layer, param);
            if self.edges[0] != 0 {
                e.change_value(&set("box_width"), frame, &Value::Number(size[0]), auto)?;
            }
            if self.edges[1] != 0 {
                let is_auto =
                    matches!(e.project().prop(&set("box")).map(|p| &p.base), Some(Value::Choice(c)) if &**c == "auto");
                if is_auto {
                    e.change_value(&set("box"), frame, &Value::choice("fixed"), false)?;
                }
                e.change_value(&set("box_height"), frame, &Value::Number(size[1]), auto)?;
            }
            // Its height may follow from its width.
            let picture = text_picture(&Eval::new(e.project()), &self.fonts, self.layer, self.now, true);
            let Some(new) = picture.map(|p| p.bounds()) else { return Ok(()) };
            let new = [new.width(), new.height()];
            // The box begins at 0: pulled to the left it is the text that moves in its own picture.
            let shift = [0, 1].map(|i| if self.edges[i] < 0 { new[i] - self.size[i] } else { 0.0 });
            let still = [self.anchor[0] + shift[0], self.anchor[1] + shift[1]];
            let middle = if self.is_centered { new.map(|n| n / 2.0) } else { still };
            let more = [middle[0] - still[0], middle[1] - still[1]];
            self.start.follow(e, shift, more, frame, auto)
        })
    }
}

/// One end of the range of an animator, over the letters it is at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeHandle {
    pub which: &'static str,
    /// From the top to the bottom of the letters, in the comp.
    pub line: [Point; 2],
}

pub(super) struct RangeDrag {
    at: Address,
    to_layer: Mat3,
    layout: Layout,
    units: Vec<UnitBox>,
    shift: f64,
}

impl RangeDrag {
    pub fn moved(&self, app: &mut App, to: &Pointer) -> Result<(), EditError> {
        let [x, y] = self.to_layer.point(to.at);
        let past = |n: f64, from: f64, to: f64| (from - n).max(n - to).max(0.0);
        let away = |unit: &UnitBox| {
            let [top, bottom] = reach(&self.layout, unit).unwrap_or_default();
            // The right line first, then the nearest on it.
            (past(y, top, bottom), past(x, unit.bounds.x0, unit.bounds.x1))
        };
        let nearest = self.units.iter().enumerate().map(|(i, unit)| (away(unit), i, unit));
        let nearest = nearest.min_by(|(a, ..), (b, ..)| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let Some((_, i, unit)) = nearest.filter(|_| x.is_finite() && y.is_finite()) else { return Ok(()) };
        let part = ((x - unit.bounds.x0) / unit.bounds.width().max(1e-6)).clamp(0.0, 1.0);
        let at = i as f64 + if to.held.ctrl { part.round() } else { part };
        let share = at / self.units.len() as f64 * 100.0 - self.shift;
        let share = (share.clamp(0.0, 100.0) * 10.0).round() / 10.0;
        app.drag_value(&self.at, |_| Value::Number(share))
    }
}
