//! Small pictures of layers, for clips and lists: what a layer shows by itself, without effects and place.

use crate::compose::{Laying, Stage};
use crate::content::Content;
use crate::passes::{Onto, shader};
use crate::pool::{SHOWN, Texture};
use crate::{RenderError, Renderer, Shot, Sources, blend};
use app_geom::Mat3;
use app_project::{Layer, LayerId, LayerKind, Moment, Project};
use app_time::Frame;
use kurbo::Rect;
use std::sync::Arc;

/// Below this it counts as see-through.
const SOLID: u8 = 250;

/// What a small picture is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Small {
    pub layer: LayerId,
    /// All of the layer on this frame. `None` = the middle of its clip, so large that it fills the square.
    pub whole_on: Option<Frame>,
}

/// A square, as the screen shows it: 8 bits each, multiplied with alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallPicture {
    pub side: u32,
    pub rgba: Vec<u8>,
    pub is_see_through: bool,
}

impl Renderer {
    /// `None` = it has nothing to show, or its file has not been read yet
    /// ([`Renderer::is_waiting`]).
    pub fn small(
        &mut self,
        project: &Project,
        of: Small,
        side: u32,
        sources: &Sources,
    ) -> Result<Option<SmallPicture>, RenderError> {
        let id = of.layer;
        let thing = app_project::Thing::Layer(id);
        let (Some(layer), Some(comp)) = (project.layer(id), project.comp_of(thing)) else { return Ok(None) };
        let middle = ((layer.span.start.0 + layer.span.end.0) as f64 / 2.0).floor();
        let middle = of.whole_on.map_or(middle, |frame| frame.0 as f64);
        // Text without what its animators do now, and all that is painted.
        let shot = Shot { at_work: Some(id), ..Shot::new(comp.id, middle) };
        self.films.begin_small();
        let moment = Moment { comp: comp.id, frame: middle };
        let made = self
            .on_stage(project, &shot, sources, |stage| Ok(stage.small(layer, moment, side, of.whole_on.is_some())))?;
        let Some(texture) = made else { return Ok(None) };
        let rgba = self.bytes(&texture)?;
        let is_see_through = rgba.iter().skip(3).step_by(4).any(|a| *a < SOLID);
        Ok(Some(SmallPicture { side, rgba, is_see_through }))
    }
}

impl Stage<'_> {
    fn small(&mut self, layer: &Layer, moment: Moment, side: u32, is_whole: bool) -> Option<Arc<Texture>> {
        let comp = self.eval.project().comp(moment.comp)?;
        let square = f64::from(side);
        let [w, h] = self.layer_size(comp, layer, moment);
        let content = self.content(layer, comp, moment, square / w.min(h).max(1.0))?;
        let box_ = match &content {
            Content::Outlines(outlines) if layer.kind == LayerKind::Vector => outlines.ink,
            Content::Outlines(outlines) => outlines.own,
            _ => Rect::new(0.0, 0.0, w, h),
        };
        // Shapes are seen whole with a little air; everything else fills the square.
        let across = if layer.kind == LayerKind::Vector {
            box_.width().max(box_.height()) * 1.1
        } else if is_whole {
            box_.width().max(box_.height())
        } else {
            box_.width().min(box_.height())
        };
        let (scale, middle) = (square / across.max(1.0), box_.center());
        let to_texels =
            Mat3::moved([square / 2.0; 2]).after(&Mat3::scaled([scale; 2])).after(&Mat3::moved([-middle.x, -middle.y]));
        let light = self.passes.room([side; 2]);
        self.passes.clear(&light);
        let laying = Laying { to_texels, opacity: 1.0, blend: blend::NORMAL };
        match content {
            Content::Outlines(outlines) => self.outlines(&outlines, &laying, &light),
            content => self.over(&laying, &content, [0.0, 0.0, w, h], &light),
        }
        let shown = self.passes.room_for([side; 2], SHOWN);
        self.passes.draw(shader!("show"), &[], &[&light], Onto::Nothing, &shown);
        Some(shown)
    }
}
