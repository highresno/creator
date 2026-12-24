//! Keeps the small pictures of the layers that are on screen up to date.

use app_commands::App;
use app_project::{Layer, LayerId, LayerKind};
use app_render::{Engine, FinishedSmall, SmallJob, Sources};
use app_text::Fonts;
use app_ui_kit::{Context, Desk, Thumb};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// In texels: sharp in the largest place it is shown.
const SIDE: u32 = 128;
/// While he changes something they follow a few times in a second, not in every frame.
const REST: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Thumbnails {
    known: BTreeMap<LayerId, Known>,
    /// How many the engine still has to make.
    under_way: usize,
    asked: Option<Instant>,
}

/// What a small picture was made from.
struct Known {
    layer: Arc<Layer>,
    /// Of the project, for a comp: anything inside it may have changed.
    revision: Option<u64>,
    /// Of the files.
    round: u64,
    fonts: Arc<Fonts>,
    /// How many pictures of files had come by then.
    arrived: u64,
    /// Its own was not among them.
    is_waiting: bool,
}

impl Known {
    fn new(app: &App, layer: &Arc<Layer>, arrived: u64) -> Self {
        let is_comp = matches!(layer.kind, LayerKind::Comp { .. });
        Self {
            layer: layer.clone(),
            revision: is_comp.then(|| app.store.revision()),
            round: if layer.kind.media().is_some() { app.files.round() } else { 0 },
            fonts: app.fonts.clone(),
            arrived,
            is_waiting: false,
        }
    }

    fn is_same(&self, now: &Self) -> bool {
        Arc::ptr_eq(&self.layer, &now.layer)
            && (self.revision, self.round) == (now.revision, now.round)
            && Arc::ptr_eq(&self.fonts, &now.fonts)
            && !(self.is_waiting && self.arrived != now.arrived)
    }
}

impl Thumbnails {
    /// Once in each frame, after the panels have been drawn.
    pub fn look_after(&mut self, ctx: &Context, desk: &mut Desk, engine: &Engine, sources: &Sources, arrived: u64) {
        for made in engine.finished_small() {
            self.under_way = self.under_way.saturating_sub(1);
            self.take(ctx, desk, made);
        }
        let project = Arc::clone(desk.app.store.project());
        desk.thumbs.keep(|id| project.layer(id).is_some());
        self.known.retain(|id, _| project.layer(*id).is_some());
        let mut now = BTreeMap::new();
        for id in desk.thumbs.take_wanted() {
            let Some(layer) = project.layer(id) else { continue };
            let new = Known::new(&desk.app, layer, arrived);
            if !self.known.get(&id).is_some_and(|k| k.is_same(&new)) {
                now.insert(id, new);
            }
        }
        if now.is_empty() || self.under_way > 0 {
            return; // the engine wakes the window when they are made
        }
        // Those that have none are made at once.
        let is_first = now.keys().any(|id| !self.known.contains_key(id));
        let rested = self.asked.map_or(REST, |at| at.elapsed());
        if !is_first && rested < REST {
            return ctx.request_repaint_after(REST - rested);
        }
        let layers: Vec<_> = now.keys().copied().collect();
        (self.under_way, self.asked) = (layers.len(), Some(Instant::now()));
        self.known.extend(now);
        engine.ask_small(SmallJob { project, sources: sources.clone(), layers, side: SIDE });
    }

    fn take(&mut self, ctx: &Context, desk: &mut Desk, made: FinishedSmall) {
        let FinishedSmall { layer, picture, is_waiting } = made;
        if let Some(known) = self.known.get_mut(&layer) {
            known.is_waiting = is_waiting;
        }
        let picture = picture.unwrap_or_else(|why| {
            log::error!("no small picture of a layer: {why}");
            None
        });
        // Until the new one is here the old one stands.
        if picture.is_some() || !is_waiting {
            let thumb = picture.map(|p| Thumb::new(ctx, p.side, &p.rgba, p.is_see_through));
            desk.thumbs.put(layer, thumb);
        }
        ctx.request_repaint();
    }
}
