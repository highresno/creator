//! How a clip comes and goes: a fade at each end, and one clip that goes over into the next. A fade belongs to the end
//! of the clip, so it goes along when he trims. The ONE place that says how much of a clip is there on a frame, for
//! picture, sound, waveforms and what the timeline draws.

use crate::{Comp, Layer, LayerId, Span};
use app_time::Frame;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// An end of a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum End {
    Start,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fade {
    /// In frames of the comp. As he set it: on a shorter clip it is seen as `Layer::fades_now`.
    pub long: Frame,
    /// How the line bends, from -1 to 1. 0 = straight. More: it comes quickly. Less: it waits.
    #[serde(default)]
    pub bend: f64,
}

impl Fade {
    /// From how far along the fade to how much is there.
    pub fn shape(self, along: f64) -> f64 {
        along.clamp(0.0, 1.0).powf(2f64.powf(-2.0 * self.bend.clamp(-1.0, 1.0)))
    }

    /// The bend with which so much is there in the middle.
    pub fn bend_at(middle: f64) -> f64 {
        let bend = -(middle.clamp(0.004, 0.93).ln() / 0.5_f64.ln()).log2() / 2.0;
        bend.clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fades {
    #[serde(default)]
    pub start: Fade,
    #[serde(default)]
    pub finish: Fade,
}

impl Fades {
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    pub fn at(&self, end: End) -> Fade {
        if end == End::Start { self.start } else { self.finish }
    }

    pub fn at_mut(&mut self, end: End) -> &mut Fade {
        if end == End::Start { &mut self.start } else { &mut self.finish }
    }
}

/// How much of a clip is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Faded {
    /// Of its own fades.
    pub own: f64,
    /// It comes over from this clip, and is so far on its way.
    pub comes: Option<(LayerId, f64)>,
    /// The next clip comes over it, and is so far on its way.
    pub goes: Option<f64>,
}

impl Faded {
    const WHOLE: Self = Self { own: 1.0, comes: None, goes: None };

    /// For a picture that is laid over the others. What it comes over from stands still under it.
    pub fn picture(self) -> f64 {
        self.own * self.comes.map_or(1.0, |(_, on)| on)
    }

    /// Two sounds that have nothing to do with each other are together as loud all the way.
    pub fn sound(self) -> f64 {
        self.own * self.comes.map_or(1.0, |(_, on)| on).sqrt() * (1.0 - self.goes.unwrap_or(0.0)).sqrt()
    }
}

/// Two clips on a track that lie over each other, and the later one comes over the earlier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cross {
    pub from: LayerId,
    pub to: LayerId,
    /// Where both are there.
    pub span: Span,
}

impl Layer {
    /// The fades there is room for. The one at the start comes first.
    pub fn fades_now(&self) -> Fades {
        let long = self.span.end - self.span.start;
        let mut fades = self.fades;
        fades.start.long = fades.start.long.clamp(Frame(0), long);
        fades.finish.long = fades.finish.long.clamp(Frame(0), long - fades.start.long);
        fades
    }
}

impl Comp {
    /// The clip this one comes over from. A clip goes over into the next when that lies over its end and fades in for at
    /// least as long: then nothing is seen of what is under them both.
    pub fn cross_into(&self, to: &Layer) -> Option<Cross> {
        let long = to.fades_now().start.long;
        if long <= Frame(0) {
            return None;
        }
        let reach = to.span.start + long;
        let is_from = |l: &&Arc<Layer>| {
            l.track == to.track
                && l.span.start < to.span.start
                && to.span.start < l.span.end
                && l.span.end <= reach
                && (l.place, l.span.start, l.id) < (to.place, to.span.start, to.id)
                && l.muted == to.muted
        };
        let from = self.layers().filter(is_from).max_by_key(|l| (l.place, l.span.start, l.id))?;
        Some(Cross { from: from.id, to: to.id, span: Span { start: to.span.start, end: from.span.end } })
    }

    /// The clip that comes over this one.
    pub fn cross_out_of(&self, from: &Layer) -> Option<Cross> {
        let may =
            |l: &&Arc<Layer>| l.track == from.track && l.fades.start.long > Frame(0) && l.span.start < from.span.end;
        self.layers().filter(may).filter_map(|l| self.cross_into(l)).find(|c| c.from == from.id)
    }

    pub fn crosses(&self) -> Vec<Cross> {
        self.layers().filter_map(|l| self.cross_into(l)).collect()
    }

    /// The comp as if these were plain cuts: each clip ends where the next one begins.
    pub fn with_plain_cuts(&self, crosses: &[Cross]) -> Self {
        let mut plain = self.clone();
        for cross in crosses {
            if let Some(from) = plain.layers.get_mut(&cross.from) {
                Arc::make_mut(from).span.end = cross.span.start;
            }
        }
        plain
    }

    /// `frame` may lie between two. For the picture of a whole frame ask in the middle of it: then the first is not empty
    /// and the last not whole.
    pub fn faded(&self, layer: &Layer, frame: f64) -> Faded {
        let mut out = Faded::WHOLE;
        let along = |from: Frame, long: Frame| (frame - from.0 as f64) / long.0 as f64;
        let fades = layer.fades_now();
        if fades.start.long > Frame(0) && frame < (layer.span.start + fades.start.long).0 as f64 {
            match self.cross_into(layer) {
                Some(cross) => {
                    let on = fades.start.shape(along(cross.span.start, cross.span.end - cross.span.start));
                    out.comes = (frame < cross.span.end.0 as f64).then_some((cross.from, on));
                }
                None => out.own *= fades.start.shape(along(layer.span.start, fades.start.long)),
            }
        }
        if fades.finish.long > Frame(0) && frame > (layer.span.end - fades.finish.long).0 as f64 {
            out.own *= fades.finish.shape(1.0 - along(layer.span.end - fades.finish.long, fades.finish.long));
        }
        if let Some(cross) = self.cross_out_of(layer).filter(|c| frame > c.span.start.0 as f64)
            && let Some(to) = self.layer(cross.to)
        {
            out.goes = Some(to.fades.start.shape(along(cross.span.start, cross.span.end - cross.span.start)));
        }
        out
    }
}
