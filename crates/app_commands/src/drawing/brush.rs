//! The brush and the eraser. Where a stroke goes is decided when the button goes down; until it is let go the stroke
//! lies in the project as it will be, so the picture is right all the time and letting go changes nothing.

use super::Pointer;
use super::make::{Landed, add_mask_on};
use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::Reason;
use crate::{App, ViewTool};
use app_geom::{Mat3, Point, tenths};
use app_paint::{Smoother, on_layer, paint};
use app_path::add_part;
use app_project::content::BrushStroke;
use app_project::{
    Address, Edit, EditError, Eval, Expressions, ItemId, LayerId, LayerKind, MaskId, Moment, Thing, Value,
    schema::IN_SPACE,
};
use app_time::Frame;

/// A straight line begins when he has moved this far on the screen.
const LINE_FROM: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintTarget {
    Layer(LayerId),
    /// The strokes in a mask; `None` = the mask gets its first.
    Mask(MaskId, Option<ItemId>),
    /// The layer gets a mask, in this effect that has none yet.
    NewMask(LayerId, ItemId),
    /// A new paint layer right above this one, which it follows; without one, on top.
    NewLayer(Option<LayerId>),
}

impl App {
    /// The paint layer, or the strokes of the mask he paints in, whose drawings before and after are seen now. Never in
    /// a clean picture, nor while it plays.
    pub fn onion(&self) -> Option<Thing> {
        let (session, comp) = (&self.session, self.comp()?);
        if !session.view.onion || session.view.clean || session.playing {
            return None;
        }
        let layer = comp.layer(session.active?)?;
        let is_seen = layer.span.contains(session.frame) && !comp.is_muted(layer);
        if let Ok(PaintTarget::Mask(_, Some(part))) = self.paint_target() {
            return Some(Thing::Item(part));
        }
        (layer.kind == LayerKind::Paint && is_seen).then_some(Thing::Layer(layer.id))
    }

    /// Where the next stroke goes, or why it can not.
    pub fn paint_target(&self) -> Result<PaintTarget, Reason> {
        let project = self.store.project();
        let erases = self.session.view_tool == ViewTool::Eraser;
        let Some(layer) = self.selected().into_iter().find(|l| Some(l.id) == self.session.active) else {
            return if erases { Err(Reason("no_paint_layer")) } else { Ok(PaintTarget::NewLayer(None)) };
        };
        let mask = self.active_mask_even_locked();
        let empty = self.empty_mask_effect(layer.id).filter(|_| mask.is_none());
        let is_paint = layer.kind == LayerKind::Paint;
        let in_time = layer.span.contains(self.session.frame);
        let seen = in_time && self.comp().is_some_and(|c| !c.is_muted(layer));
        if mask.is_some() || empty.is_some() || is_paint {
            if self.comp().is_some_and(|c| c.is_locked(layer)) {
                return Err(Reason("locked"));
            }
            if !seen {
                return Err(Reason(if in_time { "layer_hidden" } else { "playhead_outside" }));
            }
        }
        if let Some(mask) = mask {
            let items = self.shape_items(Thing::Mask(mask));
            if erases && items.is_empty() {
                return Err(Reason("nothing_to_erase"));
            }
            let is_strokes = |i: &&app_project::Item| i.enabled && i.kind.as_str() == "strokes";
            let picked = items.iter().rev().find(|i| self.session.parts.contains(&i.id) && is_strokes(i));
            return Ok(PaintTarget::Mask(mask, picked.or(items.last().filter(is_strokes)).map(|i| i.id)));
        }
        match empty {
            Some(_) if erases => return Err(Reason("nothing_to_erase")),
            Some(effect) => return Ok(PaintTarget::NewMask(layer.id, effect)),
            None if is_paint => return Ok(PaintTarget::Layer(layer.id)),
            None if erases => return Err(Reason("no_paint_layer")),
            None => {}
        }
        let has_place = project.prop(&Address::layer(layer.id, "position")).is_some();
        Ok(PaintTarget::NewLayer((seen && has_place).then_some(layer.id)))
    }

    fn active_mask_even_locked(&self) -> Option<MaskId> {
        self.mask_of(self.shown_effect()?)
    }

    /// Everything is seen of what he paints on now, also what comes later when it paints itself.
    pub(super) fn begin_stroke(&mut self, pointer: &Pointer) -> Result<Result<BrushDrag, Reason>, EditError> {
        let target = match self.paint_target() {
            Ok(target) => target,
            Err(why) => return Ok(Err(why)),
        };
        self.session.playing = false;
        let (brush, tool) = (*self.brush(), self.session.view_tool);
        let last = self.session.last_stroke.filter(|(comp, _)| Some(*comp) == self.session.comp).map(|(_, at)| at);
        let first = [pointer.at[0], pointer.at[1], pointer.pressure];
        let stroke = BrushStroke {
            erase: tool == ViewTool::Eraser,
            size: brush.size,
            hardness: brush.hardness / 100.0,
            opacity: brush.opacity / 100.0,
            flow: brush.flow / 100.0,
            color: self.shelf.brushes.color,
            points: vec![first],
        };
        let mut drag = BrushDrag {
            target,
            smoother: Smoother::new(brush.smoothing / 100.0, pointer.pixel, first),
            line: pointer.held.shift.then_some(pointer.at),
            stroke,
            end: pointer.at,
            landed: Landed::default(),
        };
        if let Some(from) = last.filter(|_| pointer.held.shift) {
            drag.stroke.points = vec![[from[0], from[1], pointer.pressure], first];
        }
        let step = if drag.stroke.erase { "step.erase" } else { "step.paint" };
        self.store.begin_drag(step, self.place())?;
        if let Err(why) = drag.show(self) {
            self.store.cancel_drag()?;
            return Err(why);
        }
        Ok(Ok(drag))
    }
}

pub(super) struct BrushDrag {
    target: PaintTarget,
    /// In pixels of the comp.
    stroke: BrushStroke,
    smoother: Smoother,
    /// Shift: a straight line from here.
    line: Option<Point>,
    end: Point,
    landed: Landed,
}

impl BrushDrag {
    /// Every place the pointer has been since last time.
    pub fn moved(&mut self, app: &mut App, from: &Pointer, all: &[Pointer]) -> Result<(), EditError> {
        for to in all {
            if let Some(start) = self.line {
                if to.distance(from.at) < LINE_FROM && self.end == from.at {
                    continue;
                }
                self.end = to.at;
                self.stroke.points = [start, self.end].map(|[x, y]| [x, y, to.pressure]).to_vec();
            } else {
                self.end = to.at;
                self.stroke.points.extend(self.smoother.to([to.at[0], to.at[1], to.pressure]));
            }
        }
        self.show(app)
    }

    pub fn end(mut self, app: &mut App) -> Result<(), EditError> {
        // What is smoothed lags behind: the end is where he lets go.
        if self.line.is_none()
            && let Some(last) = self.smoother.finish(self.end)
        {
            self.stroke.points.push(last);
            self.show(app)?;
        }
        app.store.end_drag()?;
        app.land(self.landed);
        app.session.last_stroke = app.session.comp.map(|comp| (comp, self.end));
        Ok(())
    }

    /// The layer he paints on, which is not picked yet when it is new.
    pub fn layer(&self) -> Option<LayerId> {
        match self.target {
            PaintTarget::Layer(layer) => Some(layer),
            _ => self.landed.layer,
        }
    }

    fn show(&mut self, app: &mut App) -> Result<(), EditError> {
        let plan = Plan {
            target: self.target,
            stroke: &self.stroke,
            place: app.new_layer_place(),
            frame: app.session.frame,
            auto_key: app.session.auto_key,
            code: app.code(),
        };
        let landed = &mut self.landed;
        app.store.drag(|e| {
            *landed = plan.put(e)?;
            Ok(())
        })
    }
}

struct Plan<'a> {
    target: PaintTarget,
    stroke: &'a BrushStroke,
    place: NewLayer,
    frame: Frame,
    auto_key: bool,
    code: Option<std::sync::Arc<dyn Expressions + Send + Sync>>,
}

const DRAWING: &str = "drawing";

impl Plan<'_> {
    fn put(&self, e: &mut Edit<'_>) -> Result<Landed, EditError> {
        match self.target {
            PaintTarget::Layer(layer) => {
                self.paint_layer(e, layer)?;
                Ok(Landed { layer: Some(layer), ..Landed::default() })
            }
            PaintTarget::NewLayer(over) => {
                let (comp, layer) = add_new_layer(e, self.place, &LayerKind::Paint)?;
                if let Some(over) = over {
                    self.follow(e, layer, over)?;
                }
                self.paint_layer(e, layer)?;
                Ok(Landed { comp: Some(comp), layer: Some(layer), ..Landed::default() })
            }
            PaintTarget::Mask(mask, part) => {
                let shape = self.paint_mask(e, mask, part)?;
                Ok(Landed { shape: Some(shape), ..Landed::default() })
            }
            PaintTarget::NewMask(layer, effect) => {
                let (mask, effect) = add_mask_on(e, layer, Some(effect))?;
                let shape = Some(self.paint_mask(e, mask, None)?);
                Ok(Landed { layer: Some(layer), effect: Some(effect), shape, comp: None })
            }
        }
    }

    /// The stroke in the pixels of what it is painted on.
    fn on(&self, to_comp: &Mat3) -> BrushStroke {
        let mut stroke = to_comp.inverse().map_or_else(|| self.stroke.clone(), |own| on_layer(self.stroke, &own));
        // Beyond where a layer in space can be seen there is no place on it.
        stroke.points.retain(|p| p.iter().all(|n| n.is_finite()));
        stroke
    }

    fn matrix(&self, e: &Edit<'_>, layer: LayerId) -> Mat3 {
        let project = e.project();
        let Some(comp) = project.comp_of(Thing::Layer(layer)) else { return Mat3::IDENTITY };
        let eval = Eval::new(project);
        let eval = if let Some(code) = &self.code { eval.with_expressions(code.as_ref()) } else { eval };
        eval.layer_matrix(layer, Moment::new(comp.id, self.frame))
    }

    /// The new layer is there as long as the one it is painted over, and moves with it.
    fn follow(&self, e: &mut Edit<'_>, layer: LayerId, over: LayerId) -> Result<(), EditError> {
        let Some(below) = e.project().layer(over).cloned() else { return Ok(()) };
        e.layer(layer)?.span = below.span;
        if below.kind == LayerKind::Adjustment {
            return Ok(());
        }
        if below.is_in_space() {
            // It lies in the same plane: at the origin of the one it follows.
            e.change_value(&Address::layer(layer, IN_SPACE), Frame(0), &Value::Bool(true), false)?;
            e.layer(layer)?.parent = Some(over);
            let zero = Value::Pair([0.0; 2]);
            for param in ["anchor", "position"] {
                e.change_value(&Address::layer(layer, param), Frame(0), &zero, false)?;
            }
            return Ok(());
        }
        e.set_parent(layer, Some(over), self.frame)
    }

    fn paint_layer(&self, e: &mut Edit<'_>, layer: LayerId) -> Result<(), EditError> {
        let stroke = self.on(&self.matrix(e, layer));
        let start = e.project().layer(layer).map_or(Frame(0), |l| l.span.start);
        paint(e, &Address::layer(layer, DRAWING), self.frame, start, stroke, self.auto_key)
    }

    /// A mask has one drawing, whatever auto key says: its strokes paint themselves with start and end. Once he has made
    /// a second one it is painted frame by frame, as a layer is.
    fn paint_mask(&self, e: &mut Edit<'_>, mask: MaskId, part: Option<ItemId>) -> Result<ItemId, EditError> {
        let follows = e.project().mask(mask).and_then(|m| m.follows);
        let place = follows.map_or(Mat3::IDENTITY, |l| self.matrix(e, l));
        let part = match part {
            Some(part) => part,
            None => {
                let part = add_part(e, Thing::Mask(mask), "strokes", "strokes")?;
                // Its middle is where the first stroke begins.
                let first = self.stroke.points.first().map_or([0.0; 2], |[x, y, _]| [*x, *y]);
                let first = place.inverse().unwrap_or(Mat3::IDENTITY).point(first).map(tenths);
                let at = Address::new(Thing::Item(part), "position");
                e.change_value(&at, Frame(0), &Value::Pair(first), false)?;
                part
            }
        };
        let owner = Thing::Item(part);
        let Some(comp) = e.project().comp_of(owner).map(|c| c.id) else { return Err(EditError::Missing("the comp")) };
        let (own, takes) = {
            let eval = Eval::new(e.project());
            let eval = if let Some(code) = &self.code { eval.with_expressions(code.as_ref()) } else { eval };
            let now = Moment::new(comp, self.frame);
            let [across, down] = eval.pair(owner, "scale", now);
            let own = Mat3::moved(eval.pair(owner, "position", now))
                .after(&Mat3::rotated(eval.number(owner, "rotation", now)))
                .after(&Mat3::scaled([across / 100.0, down / 100.0]));
            let combine = e.project().prop(&Address::new(owner, "combine")).map(|p| &p.base);
            (own, matches!(combine, Some(Value::Choice(c)) if &**c == "subtract"))
        };
        let mut stroke = self.on(&place.after(&own));
        // Where strokes take away from the mask, more of them is less mask.
        stroke.erase ^= takes;
        stroke.color = [1.0; 4];
        let at = Address::new(owner, DRAWING);
        let in_time = e.project().prop(&at).is_some_and(|p| p.is_animated());
        paint(e, &at, self.frame, Frame(0), stroke, self.auto_key && in_time)?;
        Ok(part)
    }
}
