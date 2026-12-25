//! What single nodes give, and how long each takes, for the small pictures on them. They are made together with the
//! picture of the comp, from what the graph has just drawn.

use super::Walk;
use super::place::Frame;
use crate::passes::{Onto, shader};
use crate::pool::SHOWN;
use crate::recorded::Texture;
use crate::renderer::view_number;
use crate::{RenderError, Renderer};
use app_project::graph::{Source, Spot};
use app_project::{ItemId, ParamKey};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// These nodes of the graph that this effect has.
#[derive(Debug, Clone, PartialEq)]
pub struct Watched {
    pub effect: ItemId,
    pub nodes: Vec<WatchedNode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WatchedNode {
    pub spot: Spot,
    /// What comes out here.
    pub out: ParamKey,
    pub picture: bool,
    /// Drawing it twice to see how long it takes.
    pub time: bool,
}

/// What a node gave.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenNode {
    pub spot: Spot,
    /// As the screen shows it: its size, and 8 bits for each number, multiplied with alpha.
    pub picture: Option<([u32; 2], Vec<u8>)>,
    pub took: Option<Duration>,
}

/// The same while its picture is still on the card.
pub(crate) struct Watching {
    spot: Spot,
    picture: Option<Arc<Texture>>,
    took: Option<Duration>,
}

/// The largest a small picture is, in texels: sharp on a node that is seen close.
const LARGEST: [f64; 2] = [512.0, 288.0];

impl Renderer {
    /// What was seen of the watched nodes in the last picture. Fetches them from the card.
    pub fn seen_nodes(&mut self) -> Result<Vec<SeenNode>, RenderError> {
        let all = std::mem::take(&mut self.graphs.watching);
        let fetch = |w: Watching| {
            let bytes = w.picture.map(|p| Ok((p.size(), self.bytes(&p)?))).transpose()?;
            Ok(SeenNode { spot: w.spot, picture: bytes, took: w.took })
        };
        all.into_iter().map(fetch).collect()
    }
}

impl Walk<'_, '_> {
    /// After the graph has been drawn.
    pub(super) fn watch(&self, nodes: &[WatchedNode]) {
        for node in nodes {
            let source = self.flat.out_of(&node.spot, &node.out);
            let picture = node.picture.then(|| self.small(&source)).flatten();
            let took = node.time.then(|| self.time(&source));
            let mut stage = self.stage.borrow_mut();
            // An effect may be drawn more than once in a picture.
            stage.graphs.watching.retain(|w| w.spot != node.spot);
            stage.graphs.watching.push(Watching { spot: node.spot.clone(), picture, took });
        }
    }

    fn small(&self, source: &Source) -> Option<Arc<Texture>> {
        let made = self.picture(source)?.picture;
        let mut stage = self.stage.borrow_mut();
        let [wide, high] = Frame::of(&made).covers();
        let detail = (LARGEST[0] / wide).min(LARGEST[1] / high).min(made.detail);
        let frame = Frame::around(made.edges(), detail, made.loose, stage.passes);
        let laid = stage.laid(&made, &frame);
        let shown = stage.passes.room_for(frame.size, SHOWN);
        let view = stage.eval.project().comp(self.site.now.comp).map_or(0.0, |c| view_number(c.color_view));
        stage.passes.draw(shader!("show"), &[[view, 0.0, 0.0, 0.0]], &[&laid], Onto::Nothing, &shown);
        Some(shown)
    }

    /// Drawn twice: once so that everything that goes into it is there, and once on the clock.
    fn time(&self, source: &Source) -> Duration {
        self.picture(source);
        self.stage.borrow_mut().graphs.is_timing = true;
        self.draw_again(source);
        let began = Instant::now();
        self.draw_again(source);
        let took = began.elapsed();
        self.stage.borrow_mut().graphs.is_timing = false;
        took
    }

    fn draw_again(&self, source: &Source) {
        let made = self.seen(source);
        let mut stage = self.stage.borrow_mut();
        if let Some(made) = made {
            stage.passes.made_again(&made.picture.texture);
        }
        stage.passes.submit();
        stage.passes.wait_for_card();
    }
}
