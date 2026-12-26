//! A part of a film that is found and followed, as something to lie in a mask. What it covers comes from outside, as the
//! film itself does.

use crate::blend;
use crate::compose::{Board, Laying, Stage};
use crate::content::Content;
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use crate::sources::CoverAsk;
use app_geom::Mat3;
use app_project::{Family, Item, ItemId, LayerKind, Mask, Moment, Thing, Value};
use std::sync::Arc;

pub(crate) const CUTOUT: &str = "cutout";

/// While he paints: how much of the colour lies over what is found.
const TINTED: f64 = 0.45;

pub(crate) struct CutoutPicture {
    texture: Arc<Texture>,
    /// From its texels to the comp.
    to_comp: Mat3,
}

impl Stage<'_> {
    pub(crate) fn cutout(&mut self, item: &Item, moment: Moment) -> Option<CutoutPicture> {
        let project = self.eval.project();
        let value = |param| item.params.get(param).map(|p| &p.base);
        let (Some(Value::Ref(Some(Thing::Layer(id)))), Some(Value::Hints(hints))) = (value("layer"), value("hints"))
        else {
            return None;
        };
        let edge = if let Some(Value::Choice(edge)) = value("cutout_edge") { edge } else { "" };
        let comp = project.comp(moment.comp)?;
        let layer = comp.layer(*id).filter(|l| l.span.holds(moment.frame))?;
        let LayerKind::Video { media } = layer.kind else { return None };
        // What he painted on is another film.
        if self.eval.media_of(layer) != Some(media) {
            return None;
        }
        let film = project.media_item(media)?;
        let frame = film.frame_at(layer.picture_time(moment.frame, comp.fps))?;
        let ask = CoverAsk { item: film, hints, edge, frame };
        let texture = self.films.cover(self.passes, self.sources.media.as_ref(), (item.id, &ask))?;
        let ([w, h], [across, down]) = (film.facts.size.map(f64::from), texture.size().map(f64::from));
        let to_film = Mat3::scaled([w / across, h / down]);
        Some(CutoutPicture { texture, to_comp: self.eval.layer_matrix(*id, moment).after(&to_film) })
    }

    /// `tint` = that colour, else white.
    pub(crate) fn lay_cutout(&mut self, cutout: &CutoutPicture, board: &Board<'_>, tint: Option<[f64; 3]>) {
        let size = cutout.texture.size();
        let area = [0.0, 0.0, f64::from(size[0]), f64::from(size[1])];
        let texture = match tint {
            Some([r, g, b]) => {
                let tinted = self.passes.room(size);
                let rows = [[r, g, b, 0.0]];
                self.passes.draw(shader!("cutout_tint"), &rows, &[&cutout.texture], Onto::Nothing, &tinted);
                tinted
            }
            None => cutout.texture.clone(),
        };
        let opacity = if tint.is_some() { TINTED } else { 1.0 };
        let laying = Laying { to_texels: board.from_comp.after(&cutout.to_comp), opacity, blend: blend::NORMAL };
        self.over(&laying, &Content::Picture(Picture::new(texture, [0.0; 2], 1.0)), area, &[], board.target);
    }

    /// He paints on a cutout in this mask, so what it cuts must be seen whole.
    pub(crate) fn is_painted_on(&self, mask: &Mask) -> bool {
        let is_it = |(id, _)| mask.items.of(Family::Shape).iter().any(|i| i.id == id);
        self.painting.is_some_and(is_it)
    }

    /// What is found so far, over everything.
    pub(crate) fn painted_cutout(&mut self, (part, tint): (ItemId, [f64; 3]), moment: Moment, board: &Board<'_>) {
        let Some(item) = self.eval.project().item(part).filter(|i| is_begun(i)) else { return };
        if let Some(found) = self.cutout(item, moment) {
            self.lay_cutout(&found, board, Some(tint));
        }
    }
}

/// He has painted what is in it, so it cuts.
pub(crate) fn is_begun(item: &Item) -> bool {
    let hints = item.params.get("hints").map(|p| &p.base);
    matches!(hints, Some(Value::Hints(hints)) if hints.start().is_some())
}
