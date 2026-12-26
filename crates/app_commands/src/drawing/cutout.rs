//! Painting roughly on what is to be cut out of a film. The stroke itself is only a hint, so nothing of it goes into the
//! project before he lets go: then the cutout is found anew, once.

use super::kinds::{DrawnKind, add_drawn_on};
use super::make::Landed;
use super::{Pointer, ToolDrag};
use crate::needs::when;
use crate::{App, Reason, ViewTool};
use app_cutout::{CUTOUT, film_of, is_film};
use app_geom::{Mat3, Point};
use app_path::add_part;
use app_project::content::{HintStroke, Hints};
use app_project::{Address, EditError, Family, Item, ItemId, Layer, LayerId, LayerKind, MaskId, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

const HINTS: &str = "hints";
/// Points closer than this, in parts of the size of the brush, tell nothing new.
const STEP: f64 = 0.125;

/// A stroke as it is seen, in pixels of the comp.
#[derive(Debug, Clone, PartialEq)]
pub struct HintLine {
    pub points: Vec<Point>,
    pub size: f64,
    /// It takes away.
    pub out: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Part(ItemId),
    /// This mask gets its first one, of the layer.
    Mask(LayerId, MaskId),
    /// The layer gets a mask with one in it, in this effect if there is one without a mask.
    NewMask(LayerId, Option<ItemId>),
}

/// Where the film lies in the comp now, and which of its pictures is seen.
struct Place {
    frame: i64,
    to_comp: Mat3,
}

impl App {
    /// The cutout he paints on, while the tool for that is in his hand.
    pub fn painted_cutout(&self) -> Option<ItemId> {
        if self.session.view_tool != ViewTool::Cutout || self.free_view().is_some() {
            return None;
        }
        self.cutout_at_hand().map(|i| i.id)
    }

    /// What he has painted on it in the picture that is seen now.
    pub fn cutout_lines(&self) -> Vec<HintLine> {
        let Some(item) = self.painted_cutout().and_then(|id| self.store.project().item(id)) else { return Vec::new() };
        let Some(place) = self.cutout_film(item).and_then(|layer| self.film_now(layer)) else { return Vec::new() };
        let Some(hints) = hints_of(item) else { return Vec::new() };
        let here = hints.strokes.iter().filter(|s| s.frame == place.frame);
        let line = |s: &Arc<HintStroke>| {
            let points: Vec<_> = s.points.iter().map(|p| place.to_comp.point(*p)).collect();
            let scale = points.first().map_or(1.0, |p| grows(&place.to_comp, *p, true));
            HintLine { size: s.size * scale, out: s.out, points }
        };
        here.map(line).collect()
    }

    /// Why nothing can be cut out with a brush here.
    pub(crate) fn can_cut_out(&self) -> Result<(), Reason> {
        when(self.free_view().is_none(), "in_free_view")?;
        self.cutout_target().map(|_| ())
    }

    /// In the open mask the picked one, else the uppermost of its own film, else the uppermost. With no mask open the first one the layer has of its own film.
    fn cutout_at_hand(&self) -> Option<&Item> {
        let layer = self.open_layer()?;
        let project = self.store.project();
        let is_it = |i: &&Item| i.kind.as_str() == CUTOUT && i.enabled;
        if let Some(mask) = self.active_mask() {
            let items = self.shape_items(Thing::Mask(mask));
            let picked = items.iter().rev().find(|i| self.session.parts.contains(&i.id) && is_it(i));
            // After a cut the mask has one for each half.
            let own = items.iter().rev().find(|i| is_it(i) && self.cutout_film(i).is_some_and(|film| film.id == layer));
            return picked.or(own).or(items.iter().rev().find(is_it));
        }
        if self.empty_effect(DrawnKind::Mask, layer).is_some() {
            return None;
        }
        let effects = project.items(Thing::Layer(layer))?.of(Family::Effect).iter();
        let masks = effects
            .filter(|e| e.kind.as_str() == DrawnKind::Mask.effect() && e.enabled)
            .filter_map(|e| self.mask_of(e.id));
        let mut parts = masks.flat_map(|mask| self.shape_items(Thing::Mask(mask)));
        parts.find(|i| is_it(i) && self.cutout_film(i).is_some_and(|film| film.id == layer))
    }

    fn cutout_film(&self, item: &Item) -> Option<&Layer> {
        film_of(self.store.project(), self.comp()?, item)
    }

    fn cutout_target(&self) -> Result<(Target, &Layer), Reason> {
        let project = self.store.project();
        when(self.session.active.is_some(), "no_layer_selected")?;
        let layer = self.open_layer().ok_or(Reason("locked"))?;
        if let Some(item) = self.cutout_at_hand() {
            let film = self.cutout_film(item).ok_or(Reason("no_film_picked"))?;
            let is_frozen = matches!(item.params.get("frozen").map(|p| &p.base), Some(Value::Bool(true)));
            when(!is_frozen, "cutout_frozen")?;
            return Ok((Target::Part(item.id), film));
        }
        let film = project.layer(layer).filter(|l| is_film(project, l)).ok_or(Reason("no_film_picked"))?;
        let target = match self.active_mask() {
            Some(mask) => Target::Mask(layer, mask),
            None => Target::NewMask(layer, self.empty_effect(DrawnKind::Mask, layer)),
        };
        Ok((target, film))
    }

    fn film_now(&self, layer: &Layer) -> Option<Place> {
        let LayerKind::Video { media } = layer.kind else { return None };
        if !layer.span.contains(self.session.frame) {
            return None;
        }
        let seconds = layer.picture_time(self.session.frame.0 as f64, self.comp()?.fps);
        let frame = self.store.project().media_item(media)?.frame_at(seconds)?.0;
        Some(Place { frame, to_comp: self.seen_matrix(layer.id)? })
    }

    pub(super) fn begin_hint(&mut self, pointer: &Pointer) -> Result<CutoutDrag, Reason> {
        self.can_cut_out()?;
        let (target, film) = self.cutout_target()?;
        when(self.comp().is_some_and(|c| !c.is_muted(film)), "layer_hidden")?;
        let place = self.film_now(film).ok_or(Reason("playhead_outside"))?;
        let to_film = place.to_comp.inverse().ok_or(Reason("layer_hidden"))?;
        let size = self.brush().size;
        let line = HintLine { points: vec![pointer.at], size, out: pointer.held.alt };
        self.session.playing = false;
        Ok(CutoutDrag { target, frame: place.frame, to_film, line })
    }

    /// He begins to paint: the drag that goes on until the button is let go.
    pub(super) fn cutout_press(&mut self, pointer: &Pointer) -> Result<ToolDrag, Reason> {
        let before = self.session.clone();
        let drag = self.begin_hint(pointer)?;
        Ok(ToolDrag::new(super::Kind::Cutout(drag), *pointer, before))
    }
}

pub(super) struct CutoutDrag {
    target: Target,
    /// Of the film.
    frame: i64,
    to_film: Mat3,
    line: HintLine,
}

impl CutoutDrag {
    pub fn moved(&mut self, all: &[Pointer]) {
        for to in all {
            let is_new = |[x, y]: &Point| (to.at[0] - x).hypot(to.at[1] - y) >= self.line.size * STEP;
            if self.line.points.last().is_none_or(is_new) {
                self.line.points.push(to.at);
            }
        }
    }

    pub fn line(&self) -> &HintLine {
        &self.line
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        let Some(first) = self.line.points.first() else { return Ok(()) };
        let stroke = HintStroke {
            frame: self.frame,
            out: self.line.out,
            size: self.line.size * grows(&self.to_film, *first, false),
            points: self.line.points.iter().map(|p| self.to_film.point(*p)).collect(),
        };
        let landed = app.store.edit("step.cut_out", app.place(), |e| {
            let new_part = |e: &mut _, layer, mask| {
                let part = add_part(e, Thing::Mask(mask), CUTOUT, CUTOUT)?;
                let at = Address::new(Thing::Item(part), "layer");
                e.change_value(&at, Frame(0), &Value::Ref(Some(Thing::Layer(layer))), false)?;
                Ok::<_, EditError>(part)
            };
            let landed = match self.target {
                Target::Part(part) => Landed { shape: Some(part), ..Landed::default() },
                Target::Mask(layer, mask) => Landed { shape: Some(new_part(e, layer, mask)?), ..Landed::default() },
                Target::NewMask(layer, effect) => {
                    let (mask, effect) = add_drawn_on(e, DrawnKind::Mask, layer, effect)?;
                    let shape = Some(new_part(e, layer, mask)?);
                    Landed { layer: Some(layer), effect: Some(effect), shape, comp: None }
                }
            };
            let part = landed.shape.ok_or(EditError::Missing("the cutout"))?;
            let item = e.project().item(part).ok_or(EditError::Missing("the cutout"))?;
            let mut hints = hints_of(item).map(|h| Hints::clone(h)).unwrap_or_default();
            hints.strokes.push(Arc::new(stroke));
            e.change_value(&Address::new(Thing::Item(part), HINTS), Frame(0), &Value::Hints(hints.into()), false)?;
            Ok(landed)
        })?;
        app.land(landed);
        Ok(())
    }
}

fn hints_of(item: &Item) -> Option<&Arc<Hints>> {
    match item.params.get(HINTS).map(|p| &p.base) {
        Some(Value::Hints(hints)) => Some(hints),
        _ => None,
    }
}

/// How much larger things get there. `back` = the point is where it comes to, not where it comes from.
fn grows(by: &Mat3, at: Point, back: bool) -> f64 {
    let at = if back { by.inverse().map_or(at, |i| i.point(at)) } else { at };
    let size = by.grows_at(at);
    if size.is_finite() && size > 0.0 { size } else { 1.0 }
}
