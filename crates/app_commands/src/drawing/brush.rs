//! The brush and the eraser. Where a stroke goes is decided when the button goes down; until it is let go the stroke
//! lies in the project as it will be, so the picture is right all the time and letting go changes nothing.

use super::Pointer;
use super::kinds::{DrawnKind, add_drawn_on, place_of_strokes};
use super::make::Landed;
use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::{Reason, when};
use crate::{App, ViewTool};
use app_geom::{Mat3, Point, tenths};
use app_paint::{Smoother, is_ever_painted, on_layer, paint, paint_once};
use app_path::add_part;
use app_project::content::BrushStroke;
use app_project::{
    Address, CUTOUT, Edit, EditError, Eval, Expressions, FIXES, Family, Item, ItemId, Layer, LayerId, LayerKind, Mask,
    MaskId, Moment, Project, Thing, Value, schema::IN_SPACE,
};
use app_time::Frame;

/// A straight line begins when he has moved this far on the screen.
const LINE_FROM: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PaintTarget {
    /// The strokes in this mask or painting, which this effect of the picked layer uses.
    In { drawn: MaskId, part: Option<ItemId>, effect: ItemId },
    /// The layer gets a mask or a painting: in this effect that has none yet, else with a new effect.
    New(DrawnKind, LayerId, Option<ItemId>),
    /// A new paint layer right above this one, which it follows; without one, on top.
    NewLayer(Option<LayerId>),
}

impl App {
    /// The strokes he paints in, whose drawings before and after are seen now. Never in a clean picture, nor while it
    /// plays.
    pub fn onion(&self) -> Option<Thing> {
        let session = &self.session;
        if !session.view.onion || session.view.clean || session.playing {
            return None;
        }
        let layer = self.comp()?.layer(session.active?)?;
        self.is_there(layer).ok()?;
        self.painted_part(layer).map(Thing::Item)
    }

    /// Where the next stroke goes, or why it can not: into the mask of the picked effect, or into the picked painting,
    /// else into the topmost painting of the layer, which gets one when it has none (Magnus 2026-12-26).
    pub fn paint_target(&self) -> Result<PaintTarget, Reason> {
        let project = self.store.project();
        let erases = self.session.view_tool == ViewTool::Eraser;
        let Some(layer) = self.selected().into_iter().find(|l| Some(l.id) == self.session.active) else {
            return if erases { Err(Reason("no_paint_layer")) } else { Ok(PaintTarget::NewLayer(None)) };
        };
        let there = self.is_there(layer);
        // Sound, a camera and an Empty have no picture to paint on.
        if !layer.kind.has_picture() {
            let has_place = project.prop(&Address::layer(layer.id, "position")).is_some();
            let over = (there.is_ok() && has_place).then_some(layer.id);
            return if erases { Err(Reason("no_paint_layer")) } else { Ok(PaintTarget::NewLayer(over)) };
        }
        when(!self.comp().is_some_and(|c| c.is_locked(layer)), "locked")?;
        there?;
        let Some((effect, drawn)) = self.painted_effect(layer) else {
            when(!erases, "nothing_to_erase")?;
            let painting = self.empty_effect(DrawnKind::Painting, layer.id).map(|e| (DrawnKind::Painting, e));
            let empty = painting.or_else(|| Some((DrawnKind::Mask, self.unmasked_effect(layer.id)?)));
            let (kind, effect) = empty.map_or((DrawnKind::Painting, None), |(kind, effect)| (kind, Some(effect)));
            return Ok(PaintTarget::New(kind, layer.id, effect));
        };
        let is_in_mask = self.is_mask(drawn);
        when(effect.enabled || is_in_mask, "effect_off")?;
        when(!erases || !self.shape_items(Thing::Mask(drawn)).is_empty(), "nothing_to_erase")?;
        Ok(PaintTarget::In { drawn, part: self.strokes_for(drawn, erases && is_in_mask), effect: effect.id })
    }

    fn is_there(&self, layer: &Layer) -> Result<(), Reason> {
        when(layer.span.contains(self.session.frame), "playhead_outside")?;
        when(self.comp().is_some_and(|c| !c.is_muted(layer)), "layer_hidden")
    }

    /// The effect of a layer that he paints in now, and what it uses. `None` = there is none, or the picked one is empty.
    fn painted_effect<'l>(&self, layer: &'l Layer) -> Option<(&'l Item, MaskId)> {
        let project = self.store.project();
        let effects = layer.items.of(Family::Effect);
        if let Some(picked) = effects.iter().find(|e| self.session.parts.contains(&e.id)) {
            if is_paint(picked) && !self.is_at_mask(picked.id) {
                return Some((picked, DrawnKind::Painting.used_by(project, picked)?));
            }
            if let Some(mask) = DrawnKind::Mask.used_by(project, picked) {
                return Some((picked, mask));
            }
            // It gets one from the first stroke.
            if self.unmasked_effect(layer.id) == Some(picked.id) {
                return None;
            }
        }
        let mut on = effects.iter().rev().filter(|e| e.enabled);
        let painting =
            on.clone().find_map(|e| Some((e, DrawnKind::Painting.used_by(project, e).filter(|_| is_paint(e))?)));
        // With nothing picked and nothing painted, a Roto brush is what there is to paint in.
        let is_none_picked = !effects.iter().any(|e| self.session.parts.contains(&e.id));
        painting.or_else(|| {
            let cutout = on.find(|e| is_none_picked && project.cutout_of(e).is_some())?;
            Some((cutout, DrawnKind::Mask.used_by(project, cutout)?))
        })
    }

    /// The strokes in it that are picked, else the uppermost part when that one is painted. Where something is cut out
    /// of a film, else what he has put right in that.
    fn strokes_at_hand(&self, drawn: MaskId) -> Option<ItemId> {
        self.strokes_for(drawn, false)
    }

    /// `erases` = in a mask the eraser takes from all of it, so its strokes lie over everything there (Magnus
    /// 2026-12-29): in the uppermost part when that one is painted and adds, else in one of its own.
    fn strokes_for(&self, drawn: MaskId, erases: bool) -> Option<ItemId> {
        let items = self.shape_items(Thing::Mask(drawn));
        if erases && !self.is_of_a_film(drawn) {
            let top = items.last().filter(|i| i.enabled && i.kind.as_str() == STROKES && adds(i));
            return top.map(|i| i.id);
        }
        let is_strokes = |i: &&Item| i.enabled && [STROKES, FIXES].contains(&i.kind.as_str());
        let picked = items.iter().rev().find(|i| self.session.parts.contains(&i.id) && is_strokes(i));
        let fixes = || items.iter().rev().find(|i| i.enabled && i.kind.as_str() == FIXES);
        picked.or(items.last().filter(|i| is_strokes(i) && !only_erases(i))).or_else(fixes).map(|i| i.id)
    }

    fn is_mask(&self, drawn: MaskId) -> bool {
        self.store.project().mask(drawn).is_some_and(|m| DrawnKind::of(m) == DrawnKind::Mask)
    }

    /// Is something in this mask cut out of a film?
    pub(crate) fn is_of_a_film(&self, drawn: MaskId) -> bool {
        self.shape_items(Thing::Mask(drawn)).iter().any(|i| i.enabled && i.kind.as_str() == CUTOUT)
    }

    /// The mask of a cutout that he puts right by hand now, with the brush or the eraser.
    pub(crate) fn mask_put_right(&self) -> Option<MaskId> {
        if !self.session.view_tool.paints() {
            return None;
        }
        let layer = self.comp()?.layer(self.session.active?)?;
        let (_, drawn) = self.painted_effect(layer)?;
        self.is_of_a_film(drawn).then_some(drawn)
    }

    /// The strokes on a layer that the drawings in time are about. What is put right by hand has none of its own: it
    /// belongs to the frame he painted it in.
    pub(crate) fn painted_part(&self, layer: &Layer) -> Option<ItemId> {
        let part = self.strokes_at_hand(self.painted_effect(layer)?.1)?;
        self.store.project().item(part).filter(|i| i.kind.as_str() != FIXES).map(|i| i.id)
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
        let kept = self.kept_after(app);
        app.land(self.landed);
        if let Some(kept) = kept {
            app.pick_shapes(kept);
        }
        // The first time he puts a cutout right by hand.
        if let (PaintTarget::In { part: None, .. }, Some(part), Some(effect)) =
            (self.target, self.landed.shape, self.landed.effect)
        {
            let at = Address::new(Thing::Item(part), DRAWING);
            if app.store.project().is_fixes(&at) {
                app.show_cutout_row(effect, &at);
            }
        }
        app.session.last_stroke = app.session.comp.map(|comp| (comp, self.end));
        Ok(())
    }

    /// The eraser is on all of a mask, so the part he paints in stays picked. One that adds below what is erased would
    /// not be seen there, so the next stroke begins one on top. `None` = what he painted is picked.
    fn kept_after(&self, app: &App) -> Option<Vec<ItemId>> {
        let PaintTarget::In { drawn, .. } = self.target else { return None };
        if !self.stroke.erase || !app.is_mask(drawn) || app.is_of_a_film(drawn) {
            return None;
        }
        let picked = app.picked_shapes(Thing::Mask(drawn));
        let items = app.shape_items(Thing::Mask(drawn)).iter().filter(|i| picked.contains(&i.id));
        let is_seen = |i: &&Item| Some(i.id) == self.landed.shape || i.kind.as_str() != STROKES || !adds(i);
        Some(items.filter(is_seen).map(|i| i.id).collect())
    }

    /// The layer he paints on, which is not picked yet when it is new.
    pub fn layer(&self) -> Option<LayerId> {
        self.landed.layer
    }

    fn show(&mut self, app: &mut App) -> Result<(), EditError> {
        let plan = Plan {
            target: self.target,
            active: app.session.active,
            stroke: &self.stroke,
            place: app.drawn_layer_place(),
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
    active: Option<LayerId>,
    stroke: &'a BrushStroke,
    place: NewLayer,
    frame: Frame,
    auto_key: bool,
    code: Option<std::sync::Arc<dyn Expressions + Send + Sync>>,
}

const DRAWING: &str = "drawing";
pub(crate) const STROKES: &str = "strokes";
/// What strokes that only take away are called.
const ERASER: &str = "eraser";

impl Plan<'_> {
    fn put(&self, e: &mut Edit<'_>) -> Result<Landed, EditError> {
        let (comp, layer, (drawn, effect), part) = match self.target {
            PaintTarget::In { drawn, part, effect } => (None, self.active, (drawn, effect), part),
            PaintTarget::New(kind, layer, effect) => (None, Some(layer), add_drawn_on(e, kind, layer, effect)?, None),
            PaintTarget::NewLayer(over) => {
                let (comp, layer) = add_new_layer(e, self.place, &LayerKind::Paint)?;
                if let Some(over) = over {
                    self.follow(e, layer, over)?;
                }
                let effects = e.project().items(Thing::Layer(layer)).map_or(&[][..], |i| i.of(Family::Effect));
                let made = effects.iter().find_map(|i| Some((DrawnKind::Painting.used_by(e.project(), i)?, i.id)));
                (Some(comp), Some(layer), made.ok_or(EditError::Missing("the painting"))?, None)
            }
        };
        let shape = Some(self.paint_in(e, drawn, part)?);
        Ok(Landed { comp, layer, effect: Some(effect), shape })
    }

    /// The stroke in the pixels of what it is painted on.
    fn on(&self, to_comp: &Mat3) -> BrushStroke {
        let mut stroke = to_comp.inverse().map_or_else(|| self.stroke.clone(), |own| on_layer(self.stroke, &own));
        // Beyond where a layer in space can be seen there is no place on it.
        stroke.points.retain(|p| p.iter().all(|n| n.is_finite()));
        stroke
    }

    /// The new layer moves with the one it is painted over.
    fn follow(&self, e: &mut Edit<'_>, layer: LayerId, over: LayerId) -> Result<(), EditError> {
        let Some(below) = e.project().layer(over).cloned() else { return Ok(()) };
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

    /// With auto key on a frame gets a drawing of its own, in a mask as in a painting (Magnus 2026-12-29). Over what is
    /// cut out of a film a stroke is only for the frame he sees.
    fn paint_in(&self, e: &mut Edit<'_>, drawn: MaskId, part: Option<ItemId>) -> Result<ItemId, EditError> {
        let holder = Thing::Mask(drawn);
        let part = match part {
            Some(part) => part,
            None => {
                let items = e.project().items(holder).map_or(&[][..], |i| i.of(Family::Shape));
                let is_cutout = items.iter().any(|i| i.enabled && i.kind.as_str() == CUTOUT);
                let kind = if is_cutout { FIXES } else { STROKES };
                let name = if self.stroke.erase && !is_cutout { ERASER } else { kind };
                add_part(e, holder, kind, name)?
            }
        };
        let at = Address::new(Thing::Item(part), "position");
        if e.project().item(part).is_some_and(is_unpainted) && !e.project().is_changed(&at) {
            // Its middle is where the first stroke begins.
            let first = self.stroke.points.first().map_or([0.0; 2], |[x, y, _]| [*x, *y]);
            let to_part = self.place(e, part)?.inverse().unwrap_or(Mat3::IDENTITY);
            e.change_value(&at, Frame(0), &Value::Pair(to_part.point(first).map(tenths)), false)?;
        }
        let mut stroke = self.on(&self.place(e, part)?);
        let owner = Thing::Item(part);
        let mask = e.project().mask(drawn).ok_or(EditError::Missing("the mask"))?;
        let at = Address::new(owner, DRAWING);
        if e.project().item(part).is_some_and(|i| i.kind.as_str() == FIXES) {
            stroke.color = [1.0; 4];
            paint_once(e, &at, self.frame, stroke)?;
            return Ok(part);
        }
        let (is_mask, start) = (!mask.paints, first_frame(e.project(), mask));
        if is_mask {
            stroke.color = [1.0; 4];
        }
        // Before the first drawing of a mask that one shows, so it is the one he paints on.
        let first = e.project().prop(&at).and_then(|p| Some(p.keys.first()?.frame));
        let frame = first.filter(|_| is_mask && !self.auto_key).map_or(self.frame, |first| first.max(self.frame));
        paint(e, &at, frame, start, stroke, self.auto_key)?;
        Ok(part)
    }

    fn place(&self, e: &Edit<'_>, part: ItemId) -> Result<Mat3, EditError> {
        let comp = e.project().comp_of(Thing::Item(part)).ok_or(EditError::Missing("the comp"))?.id;
        let eval = Eval::new(e.project());
        let eval = if let Some(code) = &self.code { eval.with_expressions(code.as_ref()) } else { eval };
        Ok(place_of_strokes(&eval, part, Moment::new(comp, self.frame)))
    }
}

/// Where the first drawing begins: with the layer the painting follows.
pub(crate) fn first_frame(project: &Project, mask: &Mask) -> Frame {
    let layer = mask.follows.filter(|_| mask.paints).and_then(|l| project.layer(l));
    layer.map_or(Frame(0), |l| l.span.start)
}

/// Does it lie over what is below it, and not take from it?
fn adds(part: &Item) -> bool {
    let combine = part.params.get("combine").map(|p| &p.base);
    !matches!(combine, Some(Value::Choice(c)) if !["own", "add"].contains(&&**c))
}

fn only_erases(part: &Item) -> bool {
    let strokes = |value: &Value| if let Value::Drawing(d) = value { d.strokes.clone() } else { Vec::new() };
    let Some(prop) = part.params.get(DRAWING) else { return false };
    let mut all = std::iter::once(&prop.base).chain(prop.keys.iter().map(|k| &k.value)).flat_map(strokes).peekable();
    all.peek().is_some() && all.all(|s| s.erase)
}

/// Strokes without a stroke in them.
pub(crate) fn is_unpainted(part: &Item) -> bool {
    [STROKES, FIXES].contains(&part.kind.as_str()) && part.params.get(DRAWING).is_some_and(|p| !is_ever_painted(p))
}

fn is_paint(effect: &Item) -> bool {
    effect.kind.as_str() == DrawnKind::Painting.effect()
}
