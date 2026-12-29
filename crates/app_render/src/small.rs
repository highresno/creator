//! Small pictures for clips and lists: of a layer, what it shows by itself, without effects and place; of a comp, all.

use crate::compose::{Laying, Stage};
use crate::content::Content;
use crate::passes::{Onto, shader};
use crate::pool::SHOWN;
use crate::recorded::Texture;
use crate::{RenderError, Renderer, Shot, Sources, blend};
use app_geom::Mat3;
use app_project::{CompId, Layer, LayerId, LayerKind, Mask, MaskId, Moment, Project, Thing};
use app_time::Frame;
use kurbo::Rect;
use std::sync::Arc;

/// Below this it counts as see-through.
const SOLID: u8 = 250;

/// What a small picture is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small {
    /// In the middle of its clip, so large that it fills the square.
    Layer(LayerId),
    /// All of the layer on this frame, in a square.
    Whole(LayerId, Frame),
    /// A part of the layer on this frame, a texel for each of its pixels: left, top, right and bottom.
    Close(LayerId, Frame, [i32; 4]),
    /// What a mask covers on this frame, white, with all of its comp in the square.
    Mask(MaskId, Frame),
    /// A comp in its own shape.
    Comp(CompId, Frame),
}

/// As the screen shows it: 8 bits each, multiplied with alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallPicture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    pub is_see_through: bool,
}

/// How a layer lies in its small picture. The number = the side of a square.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Filled(u32),
    Whole(u32),
    /// From this place, so large, a texel for each pixel.
    Close([f64; 2], [u32; 2]),
}

/// No close picture is wider: that is a whole screen.
const MOST_CLOSE: u32 = 4096;

impl Renderer {
    /// `side` = that of the square, and about the longest of a comp. `None` = it has nothing to show, or its file has not been read yet
    /// ([`Renderer::is_waiting`]).
    pub fn small(
        &mut self,
        project: &Project,
        of: Small,
        side: u32,
        sources: &Sources,
    ) -> Result<Option<SmallPicture>, RenderError> {
        let of = match of {
            Small::Layer(layer) => (layer, None, How::Filled(side)),
            Small::Whole(layer, frame) => (layer, Some(frame), How::Whole(side)),
            Small::Close(layer, frame, [l, t, r, b]) => {
                let wide =
                    |from: i32, to: i32| u32::try_from(to.saturating_sub(from)).unwrap_or(0).clamp(1, MOST_CLOSE);
                let how = How::Close([l, t].map(f64::from), [wide(l, r), wide(t, b)]);
                return self.small_layer(project, (layer, Some(frame), how), sources);
            }
            Small::Mask(mask, frame) => return self.small_mask(project, (mask, frame), side, sources),
            Small::Comp(comp, frame) => {
                let Some([w, h]) = project.comp(comp).map(|c| c.size) else { return Ok(None) };
                let shot = Shot { divide: (w.max(h) / side.max(1)).max(1), ..Shot::new(comp, frame.0 as f64) };
                let texture = self.shown(project, &shot, sources)?;
                return self.small_picture(&texture).map(Some);
            }
        };
        self.small_layer(project, of, sources)
    }

    fn small_layer(
        &mut self,
        project: &Project,
        (id, whole_on, how): (LayerId, Option<Frame>, How),
        sources: &Sources,
    ) -> Result<Option<SmallPicture>, RenderError> {
        let thing = Thing::Layer(id);
        let (Some(layer), Some(comp)) = (project.layer(id), project.comp_of(thing)) else { return Ok(None) };
        let middle = ((layer.span.start.0 + layer.span.end.0) as f64 / 2.0).floor();
        let middle = whole_on.map_or(middle, |frame| frame.0 as f64);
        // Text without what its animators do now, and all that is painted.
        let shot = Shot { at_work: Some(id), ..Shot::new(comp.id, middle) };
        self.films.begin_small();
        let moment = Moment { comp: comp.id, frame: middle };
        let made = self.on_stage(project, &shot, sources, |stage| Ok(stage.small(layer, moment, how)))?;
        let Some(texture) = made else { return Ok(None) };
        self.small_picture(&texture).map(Some)
    }

    fn small_mask(
        &mut self,
        project: &Project,
        (id, frame): (MaskId, Frame),
        side: u32,
        sources: &Sources,
    ) -> Result<Option<SmallPicture>, RenderError> {
        let (Some(mask), Some(comp)) = (project.mask(id), project.comp_of(Thing::Mask(id))) else { return Ok(None) };
        let moment = Moment { comp: comp.id, frame: frame.0 as f64 };
        self.films.begin_small();
        let shot = Shot::new(comp.id, moment.frame);
        let size = comp.size.map(f64::from);
        let texture = self.on_stage(project, &shot, sources, |stage| Ok(stage.small_mask(mask, moment, size, side)))?;
        self.small_picture(&texture).map(Some)
    }

    fn small_picture(&mut self, texture: &Texture) -> Result<SmallPicture, RenderError> {
        let rgba = self.bytes(texture)?;
        let is_see_through = rgba.iter().skip(3).step_by(4).any(|a| *a < SOLID);
        Ok(SmallPicture { size: texture.size(), rgba, is_see_through })
    }
}

impl Stage<'_> {
    fn small_mask(&mut self, mask: &Mask, moment: Moment, [w, h]: [f64; 2], side: u32) -> Arc<Texture> {
        let (size, half) = ([side; 2], f64::from(side) / 2.0);
        let scale = f64::from(side) / w.max(h).max(1.0);
        let from_comp =
            Mat3::moved([half; 2]).after(&Mat3::scaled([scale; 2])).after(&Mat3::moved([-w / 2.0, -h / 2.0]));
        let light = self.passes.room(size);
        match self.parts(mask, moment, from_comp, size) {
            Some(covers) => {
                self.passes.draw(shader!("cutout_tint"), &[[1.0, 1.0, 1.0, 0.0]], &[&covers], Onto::Nothing, &light);
            }
            // With nothing in it, it is no limit.
            None => self.passes.fill(&light, [1.0; 4]),
        }
        let shown = self.passes.room_for(size, SHOWN);
        self.passes.draw(shader!("show"), &[], &[&light], Onto::Nothing, &shown);
        shown
    }

    fn small(&mut self, layer: &Layer, moment: Moment, how: How) -> Option<Arc<Texture>> {
        let comp = self.eval.project().comp(moment.comp)?;
        let [w, h] = self.layer_size(comp, layer, moment);
        let (size, square) = match how {
            How::Filled(side) | How::Whole(side) => ([side; 2], f64::from(side)),
            How::Close(_, size) => (size, w.min(h).max(1.0)),
        };
        let content = self.content(layer, comp, moment, square / w.min(h).max(1.0), false)?;
        let box_ = match &content {
            Content::Outlines(outlines) if layer.kind == LayerKind::Vector => outlines.ink,
            Content::Outlines(outlines) => outlines.own,
            _ => Rect::new(0.0, 0.0, w, h),
        };
        // Shapes are seen whole with a little air, a text can be read; everything else fills the square.
        let across = if layer.kind == LayerKind::Vector {
            box_.width().max(box_.height()) * 1.1
        } else if matches!(how, How::Whole(_)) || layer.kind == LayerKind::Text {
            box_.width().max(box_.height())
        } else {
            box_.width().min(box_.height())
        };
        let (scale, middle) = (square / across.max(1.0), box_.center());
        let to_texels = match how {
            How::Close([left, top], _) => Mat3::moved([-left, -top]),
            _ => {
                let from_middle = Mat3::scaled([scale; 2]).after(&Mat3::moved([-middle.x, -middle.y]));
                Mat3::moved([square / 2.0; 2]).after(&from_middle)
            }
        };
        let light = self.passes.room(size);
        self.passes.clear(&light);
        let laying = Laying { to_texels, opacity: 1.0, blend: blend::NORMAL };
        match content {
            Content::Outlines(outlines) => self.outlines(&outlines, &laying, &light),
            content => self.over(&laying, &content, [0.0, 0.0, w, h], &[], &light),
        }
        let shown = self.passes.room_for(size, SHOWN);
        self.passes.draw(shader!("show"), &[], &[&light], Onto::Nothing, &shown);
        Some(shown)
    }
}
