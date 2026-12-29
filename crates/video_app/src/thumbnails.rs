//! Keeps the small pictures of the layers, comps and assets that are on screen up to date.

use app_commands::App;
use app_project::{CompId, Layer, LayerId, LayerKind, MaskId, MediaItem, Project};
use app_render::{Engine, FinishedSmall, Small, SmallJob, SmallPicture, Sources};
use app_text::Fonts;
use app_time::Frame;
use app_ui_kit::{ClosePicture, Context, Desk, Thumb, Tones};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// In texels: sharp in the largest place it is shown.
const SIDE: u32 = 128;
/// Comps are shown larger, in the media.
const COMP_SIDE: u32 = 512;
/// Of a mask. Not more than twice what is shown, or a thin stroke comes out as dots.
const MASK_SIDE: u32 = 36;
/// While he changes something they follow a few times in a second, not in every frame.
const REST: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Thumbnails {
    known: BTreeMap<What, Known>,
    assets: BTreeMap<Arc<str>, KnownAsset>,
    /// How many the engine still has to make.
    under_way: usize,
    /// The one of his library they are of. `None` = they are of the project.
    asset: Option<Arc<str>>,
    asked: Option<Instant>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum What {
    /// The one for lists.
    Layer(LayerId),
    /// The one its colours are counted in.
    Tones(LayerId),
    Close(LayerId, Frame),
    Comp(CompId),
    Mask(MaskId),
}

fn what(of: Small) -> What {
    match of {
        Small::Layer(layer) => What::Layer(layer),
        Small::Whole(layer, _) => What::Tones(layer),
        Small::Close(layer, frame, _) => What::Close(layer, frame),
        Small::Comp(comp, _) => What::Comp(comp),
        Small::Mask(mask, _) => What::Mask(mask),
    }
}

/// What a small picture was made from.
struct Known {
    of: Small,
    /// `None` for a comp and a mask: anything in the project may count for them.
    layer: Option<Arc<Layer>>,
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
    fn new(app: &App, of: Small, arrived: u64) -> Option<Self> {
        let project = app.store.project();
        let layer = match of {
            Small::Layer(id) | Small::Whole(id, _) | Small::Close(id, ..) => Some(project.layer(id)?.clone()),
            Small::Comp(comp, _) => project.comp(comp).map(|_| None)?,
            Small::Mask(mask, _) => project.mask(mask).map(|_| None)?,
        };
        let kind = layer.as_ref().map(|l| &l.kind);
        let is_comp = kind.is_none_or(|k| matches!(k, LayerKind::Comp { .. }));
        let media = kind.and_then(LayerKind::media);
        Some(Self {
            of,
            media: media.and_then(|m| project.media_item(m)).cloned(),
            revision: (is_comp || layer.as_deref().is_some_and(follows)).then(|| app.store.revision()),
            layer,
            round: if is_comp || media.is_some() { app.media_round() } else { 0 },
            fonts: app.fonts.clone(),
            arrived,
            is_waiting: false,
        })
    }

    fn is_same(&self, now: &Self) -> bool {
        same(self.layer.as_ref(), now.layer.as_ref())
            && same(self.media.as_ref(), now.media.as_ref())
            && (self.of, self.revision, self.round) == (now.of, now.revision, now.round)
            && Arc::ptr_eq(&self.fonts, &now.fonts)
            && !(self.is_waiting && self.arrived != now.arrived)
    }
}

/// What the small picture of an asset was made from.
struct KnownAsset {
    project: Arc<Project>,
    frame: Frame,
    round: u64,
    arrived: u64,
    is_waiting: bool,
}

impl KnownAsset {
    fn is_same(&self, now: &Self) -> bool {
        Arc::ptr_eq(&self.project, &now.project)
            && (self.frame, self.round) == (now.frame, now.round)
            && !(self.is_waiting && self.arrived != now.arrived)
    }
}

fn same<T>(a: Option<&Arc<T>>, b: Option<&Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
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
        desk.thumbs.keep(|id| project.layer(id).is_some(), |id| project.comp(id).is_some());
        desk.thumbs.keep_masks(|id| project.mask(id).is_some());
        let close = desk.thumbs.take_wanted_close();
        self.known.retain(|what, _| match what {
            What::Layer(id) | What::Tones(id) => project.layer(*id).is_some(),
            What::Close(id, frame) => close.contains_key(&(*id, *frame)),
            What::Comp(id) => project.comp(*id).is_some(),
            What::Mask(id) => project.mask(*id).is_some(),
        });
        let mut now = BTreeMap::new();
        let [pictures, tones] = desk.thumbs.take_wanted();
        let frame = desk.app.session.frame;
        let comps = desk.thumbs.take_wanted_comps().into_iter().map(|(id, frame)| Small::Comp(id, frame));
        let whole = tones.into_iter().map(|id| Small::Whole(id, frame));
        let near = close.iter().map(|((id, frame), wish)| Small::Close(*id, *frame, wish.area));
        let masks = desk.thumbs.take_wanted_masks().into_iter().map(|id| Small::Mask(id, frame));
        for of in pictures.into_iter().map(Small::Layer).chain(whole).chain(comps).chain(near).chain(masks) {
            let Some(new) = Known::new(&desk.app, of, arrived) else { continue };
            if !self.known.get(&what(of)).is_some_and(|k| k.is_same(&new)) {
                now.insert(what(of), new);
            }
        }
        let assets = desk.thumbs.take_wanted_assets();
        desk.thumbs.keep_assets(|number| desk.app.library.get(number).is_some());
        self.assets.retain(|number, _| desk.app.library.get(number).is_some());
        if self.under_way > 0 {
            return; // the engine wakes the window when they are made
        }
        if now.is_empty() {
            return self.ask_asset(&desk.app, engine, sources, assets, arrived);
        }
        // Those that have none are made at once, and so is what he looks at from close by while he moves it.
        let is_first = now.keys().any(|key| matches!(key, What::Close(..)) || !self.known.contains_key(key));
        let rested = self.asked.map_or(REST, |at| at.elapsed());
        if !is_first && rested < REST {
            return ctx.request_repaint_after(REST - rested);
        }
        let side = |of| match of {
            Small::Comp(..) => COMP_SIDE,
            Small::Mask(..) => MASK_SIDE,
            _ => SIDE,
        };
        let wanted: Vec<_> = now.values().map(|k| (k.of, side(k.of))).collect();
        (self.under_way, self.asset, self.asked) = (wanted.len(), None, Some(Instant::now()));
        self.known.extend(now);
        engine.ask_small(SmallJob { project, sources: sources.clone(), wanted });
    }

    /// One at a time: each is a project of its own.
    fn ask_asset(
        &mut self,
        app: &App,
        engine: &Engine,
        sources: &Sources,
        wanted: BTreeMap<Arc<str>, Frame>,
        arrived: u64,
    ) {
        for (number, frame) in wanted {
            let Some(kept) = app.library.get(&number) else { continue };
            let project = Arc::clone(&kept.project);
            let now = KnownAsset { project, frame, round: app.media_round(), arrived, is_waiting: false };
            if self.assets.get(&number).is_some_and(|k| k.is_same(&now)) {
                continue;
            }
            self.assets.insert(Arc::clone(&number), now);
            let Some((project, comp)) = kept.preview() else { continue };
            (self.under_way, self.asset) = (1, Some(number));
            let wanted = vec![(Small::Comp(comp, frame), COMP_SIDE)];
            return engine.ask_small(SmallJob { project, sources: sources.clone(), wanted });
        }
    }

    fn take(&mut self, ctx: &Context, desk: &mut Desk, made: FinishedSmall) {
        let FinishedSmall { of, picture, is_waiting } = made;
        let asset = self.asset.clone();
        if let Some(known) = asset.as_ref().and_then(|a| self.assets.get_mut(a)) {
            known.is_waiting = is_waiting;
        } else if let Some(known) = self.known.get_mut(&what(of)).filter(|_| asset.is_none()) {
            known.is_waiting = is_waiting;
        }
        let picture = picture.unwrap_or_else(|why| {
            log::error!("no small picture: {why}");
            None
        });
        // Until the new one is here the old one stands.
        if picture.is_none() && is_waiting {
            return;
        }
        let thumb = |p: SmallPicture| Thumb::new(ctx, p.size, &p.rgba, p.is_see_through);
        if let Some(number) = asset {
            _ = picture.map(|p| desk.thumbs.put_asset(number, thumb(p)));
            return ctx.request_repaint();
        }
        match of {
            Small::Whole(layer, _) => desk.thumbs.put_tones(layer, picture.map(|p| Tones::count(&p.rgba))),
            Small::Layer(layer) => desk.thumbs.put(layer, picture.map(thumb)),
            Small::Close(layer, frame, area) => {
                let close = picture.map(|p| ClosePicture::new(ctx, area, p.size, &p.rgba));
                desk.thumbs.put_close(layer, frame, close);
            }
            Small::Comp(comp, _) => _ = picture.map(|p| desk.thumbs.put_comp(comp, thumb(p))),
            Small::Mask(mask, _) => _ = picture.map(|p| desk.thumbs.put_mask(mask, thumb(p))),
        }
        ctx.request_repaint();
    }
}
