//! Keeps the small pictures of the layers that are on screen up to date.

use app_commands::App;
use app_project::{Layer, LayerId, LayerKind, MediaItem};
use app_render::{Engine, FinishedSmall, Small, SmallJob, Sources};
use app_text::Fonts;
use app_time::Frame;
use app_ui_kit::{Context, Desk, Thumb, Tones};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// In texels: sharp in the largest place it is shown.
const SIDE: u32 = 128;
/// While he changes something they follow a few times in a second, not in every frame.
const REST: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Thumbnails {
    /// Of each layer: the one for lists, and the one its colours are counted in.
    known: BTreeMap<(LayerId, bool), Known>,
    /// How many the engine still has to make.
    under_way: usize,
    asked: Option<Instant>,
}

/// What a small picture was made from.
struct Known {
    of: Small,
    layer: Arc<Layer>,
    media: Option<Arc<MediaItem>>,
    /// Of the project, when anything else in it may count: for a comp, and for values that follow others.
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
    fn new(app: &App, layer: &Arc<Layer>, whole_on: Option<Frame>, arrived: u64) -> Self {
        let is_comp = matches!(layer.kind, LayerKind::Comp { .. });
        let media = layer.kind.media();
        Self {
            of: Small { layer: layer.id, whole_on },
            layer: layer.clone(),
            media: media.and_then(|m| app.store.project().media_item(m)).cloned(),
            revision: (is_comp || follows(layer)).then(|| app.store.revision()),
            round: if is_comp || media.is_some() { app.files.round() } else { 0 },
            fonts: app.fonts.clone(),
            arrived,
            is_waiting: false,
        }
    }

    fn is_same(&self, now: &Self) -> bool {
        Arc::ptr_eq(&self.layer, &now.layer)
            && match (&self.media, &now.media) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
            && (self.of, self.revision, self.round) == (now.of, now.revision, now.round)
            && Arc::ptr_eq(&self.fonts, &now.fonts)
            && !(self.is_waiting && self.arrived != now.arrived)
    }
}

/// Has it values that follow others, or are worked out by code?
fn follows(layer: &Layer) -> bool {
    let sets = std::iter::once(&layer.params).chain(layer.items.all().map(|(_, item)| &item.params));
    sets.flat_map(|set| set.iter()).any(|(_, prop)| !prop.drivers.is_empty() || prop.expression.is_some())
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
        self.known.retain(|(id, _), _| project.layer(*id).is_some());
        let mut now = BTreeMap::new();
        let [pictures, tones] = desk.thumbs.take_wanted();
        let frame = desk.app.session.frame;
        let whole = tones.into_iter().map(|id| (id, Some(frame)));
        for (id, whole_on) in pictures.into_iter().map(|id| (id, None)).chain(whole) {
            let Some(layer) = project.layer(id) else { continue };
            let new = Known::new(&desk.app, layer, whole_on, arrived);
            let key = (id, whole_on.is_some());
            if !self.known.get(&key).is_some_and(|k| k.is_same(&new)) {
                now.insert(key, new);
            }
        }
        if now.is_empty() || self.under_way > 0 {
            return; // the engine wakes the window when they are made
        }
        // Those that have none are made at once.
        let is_first = now.keys().any(|key| !self.known.contains_key(key));
        let rested = self.asked.map_or(REST, |at| at.elapsed());
        if !is_first && rested < REST {
            return ctx.request_repaint_after(REST - rested);
        }
        let wanted: Vec<_> = now.values().map(|k| k.of).collect();
        (self.under_way, self.asked) = (wanted.len(), Some(Instant::now()));
        self.known.extend(now);
        engine.ask_small(SmallJob { project, sources: sources.clone(), wanted, side: SIDE });
    }

    fn take(&mut self, ctx: &Context, desk: &mut Desk, made: FinishedSmall) {
        let FinishedSmall { of, picture, is_waiting } = made;
        if let Some(known) = self.known.get_mut(&(of.layer, of.whole_on.is_some())) {
            known.is_waiting = is_waiting;
        }
        let picture = picture.unwrap_or_else(|why| {
            log::error!("no small picture of a layer: {why}");
            None
        });
        // Until the new one is here the old one stands.
        if of.whole_on.is_some() {
            if picture.is_some() || !is_waiting {
                desk.thumbs.put_tones(of.layer, picture.map(|p| Tones::count(&p.rgba)));
            }
        } else if picture.is_some() || !is_waiting {
            let thumb = picture.map(|p| Thumb::new(ctx, p.side, &p.rgba, p.is_see_through));
            desk.thumbs.put(of.layer, thumb);
        }
        ctx.request_repaint();
    }
}
