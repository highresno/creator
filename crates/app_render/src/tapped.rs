//! What goes into an effect and what has come of it, for who works with it: tones to count, colours to pick. They are made
//! together with the picture of the comp, from what was drawn for it.

use crate::compose::Stage;
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::pool::SHOWN;
use crate::recorded::Texture;
use crate::{Pixels, RenderError, Renderer};
use app_project::ItemId;
use std::sync::Arc;

/// An effect he works with.
#[derive(Debug, Clone, PartialEq)]
pub struct Tapped {
    pub effect: ItemId,
    /// What goes into it is wanted too, as light.
    pub before: bool,
    /// What has become altogether black is seen as blue, what has become white as red.
    pub clipped: [bool; 2],
}

/// What was seen of it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenEffect {
    pub effect: ItemId,
    pub after: SeenAfter,
    pub before: Option<SeenBefore>,
}

/// What has come of it, small: 8 bits for each number as the screen shows it, multiplied with alpha.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenAfter {
    /// As those of what went in.
    pub edges: [f64; 4],
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// Light, multiplied with alpha.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenBefore {
    /// Left, top, right, bottom, in pixels of the layer; on an adjustment layer in those of the comp.
    pub edges: [f64; 4],
    pub light: Pixels,
}

/// The same while it is still on the card.
pub(crate) struct Tapping {
    effect: ItemId,
    after: ([f64; 4], Arc<Texture>),
    before: Option<([f64; 4], Arc<Texture>)>,
}

/// The longest side, in texels: enough to count tones in, and to pick a colour from.
const AFTER: f64 = 320.0;
const BEFORE: f64 = 640.0;

impl Renderer {
    /// What was seen of the tapped effects in the last picture. Fetches it from the card.
    pub fn seen_effects(&mut self) -> Result<Vec<SeenEffect>, RenderError> {
        let all = std::mem::take(&mut self.graphs.tapping);
        let fetch = |t: Tapping| {
            let light =
                |(edges, texture): ([f64; 4], Arc<Texture>)| Ok(SeenBefore { edges, light: self.read(&texture)? });
            let before = t.before.map(light).transpose()?;
            let (edges, texture) = t.after;
            let after = SeenAfter { edges, size: texture.size(), rgba: self.bytes(&texture)? };
            Ok(SeenEffect { effect: t.effect, after, before })
        };
        all.into_iter().map(fetch).collect()
    }
}

impl Stage<'_> {
    /// Gives what is to be seen in the place of `after`.
    pub(crate) fn tap(&mut self, effect: ItemId, before: &Picture, after: Picture) -> Picture {
        let Some(tapped) = self.look.tapped.iter().find(|t| t.effect == effect).cloned() else { return after };
        let small = |picture: &Picture, side: f64| {
            let [w, h] = picture.texture.size().map(f64::from);
            let by = (side / w.max(h)).min(1.0);
            [w, h].map(|n| (n * by).ceil().max(1.0) as u32)
        };
        let shown = self.passes.room_for(small(&after, AFTER), SHOWN);
        self.passes.draw(shader!("show"), &[], &[&after.texture], Onto::Nothing, &shown);
        let before = tapped.before.then(|| {
            let light = self.passes.room(small(before, BEFORE));
            self.passes.draw(shader!("copy"), &[], &[&before.texture], Onto::Nothing, &light);
            (before.edges(), light)
        });
        // An effect may be drawn more than once in a picture.
        self.graphs.tapping.retain(|t| t.effect != effect);
        self.graphs.tapping.push(Tapping { effect, after: (after.edges(), shown), before });
        if tapped.clipped == [false; 2] {
            return after;
        }
        let texture = self.passes.room(after.texture.size());
        let [low, high] = tapped.clipped.map(|on| f64::from(u8::from(on)));
        self.passes.draw(shader!("clipped"), &[[low, high, 0.0, 0.0]], &[&after.texture], Onto::Nothing, &texture);
        Picture { texture, ..after }
    }
}
