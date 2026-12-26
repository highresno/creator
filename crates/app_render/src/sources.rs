//! What the engine is given besides the project: fonts, the code on values, and the pictures in his files.

use crate::{CleanAsk, Pixels};
use app_media::{MediaError, MediaPool, Picture, Purpose, Want};
use app_project::content::Hints;
use app_project::{Expressions, ItemId, MediaItem};
use app_text::Fonts;
use app_time::Frame;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
pub struct Sources {
    pub fonts: Arc<Fonts>,
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
    pub media: Arc<dyn MediaPictures>,
}

/// Where decoded pictures of files come from.
pub trait MediaPictures: Send + Sync {
    /// The ones this lies around. What it does not say itself, they say.
    fn under(&self) -> Option<&dyn MediaPictures> {
        None
    }

    /// `None` = not here yet. The engine then shows the last one it had, and is asked again when it comes.
    /// `frame` counts in the file's own rate.
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.under()?.picture(item, frame)
    }

    /// The same for a small picture in a list, which will not ask for the ones around it.
    fn picture_for_list(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.under().map_or_else(|| self.picture(item, frame), |under| under.picture_for_list(item, frame))
    }

    /// The same from the film itself, never from a light copy: when he stands still he sees what an export gets.
    fn original(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.under().map_or_else(|| self.picture(item, frame), |under| under.original(item, frame))
    }

    /// What [`MediaPictures::picture`] gives of this film is a light copy.
    fn is_light(&self, item: &MediaItem) -> bool {
        self.under().is_some_and(|under| under.is_light(item))
    }

    /// The memory there is for originals. Those that are needed at once must have room in it.
    fn room_for_originals(&self) -> usize {
        self.under().map_or(usize::MAX, |under| under.room_for_originals())
    }

    /// A clean picture that was made before. `None` = there is none, and it is cleaned now.
    fn cleaned(&self, ask: &CleanAsk<'_>) -> Option<Arc<Picture>> {
        self.under()?.cleaned(ask)
    }

    /// What is cut out of a picture of a film. `None` = it is not made yet, and then it covers nothing.
    fn cover(&self, ask: &CoverAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.under()?.cover(ask)
    }

    /// The edge a model finds. `None` = it is not made yet.
    fn hair(&self, ask: HairAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.under()?.hair(ask)
    }

    /// These are needed now or soon, the most urgent first.
    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        if let Some(under) = self.under() {
            under.prepare(wants);
        }
    }

    /// A file that can not be read stops the whole picture, instead of being left out.
    fn is_strict(&self) -> bool {
        self.under().is_some_and(|under| under.is_strict())
    }
}

/// Which cutout is wanted, of which picture.
#[derive(Clone, Copy)]
pub struct CoverAsk<'a> {
    pub item: &'a MediaItem,
    pub hints: &'a Arc<Hints>,
    /// The choice `cutout_edge`.
    pub edge: &'a str,
    pub frame: Frame,
}

/// An edge that a model is to find.
pub struct HairAsk<'a> {
    /// The effect that asks.
    pub part: ItemId,
    /// The same number = the same edge, also the next time the app runs.
    pub name: u64,
    /// What the model gets. It waits for the card, so only ask when it is to be made. `None` = the card does not answer.
    pub pixels: &'a mut dyn FnMut() -> Option<HairPixels>,
}

/// Raise it when the same picture is asked about in another way than before: all edges are then made again.
pub const HAIR_ASKED: u32 = 1;

/// What a model gets to find an edge from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HairPixels {
    pub size: [u32; 2],
    /// Red, green, blue as they are seen, and how much is known to be there: 255 all, 0 nothing, between = to be found.
    pub rgba: Vec<u8>,
}

impl HairPixels {
    pub(crate) fn of(pixels: Pixels) -> Self {
        let whole = |n: &f32| (n.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self { size: pixels.size, rgba: pixels.rgba.iter().map(whole).collect() }
    }
}

/// How much of each part of a picture is in a cutout. It covers the whole picture, however large that is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub size: [u32; 2],
    /// Row by row, 255 = all in.
    pub alpha: Vec<u8>,
}

/// A project without files.
pub struct NoMedia;

impl MediaPictures for NoMedia {
    fn picture(&self, _: &MediaItem, _: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        None
    }
}

/// The files of the project, through the one pool of the app.
pub struct Files {
    pool: Arc<MediaPool>,
    purpose: Purpose,
}

impl Files {
    /// For the viewer: never waits, and takes light copies.
    pub fn to_watch(pool: Arc<MediaPool>) -> Self {
        Self { pool, purpose: Purpose::Watch }
    }

    /// For the export: waits for exactly the right picture of the original.
    pub fn to_export(pool: Arc<MediaPool>) -> Self {
        Self { pool, purpose: Purpose::Export }
    }

    fn want(&self, item: &MediaItem, frame: Frame) -> Want {
        Want { path: Arc::from(Path::new(&item.path)), frame, purpose: self.purpose }
    }
}

impl MediaPictures for Files {
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        let want = self.want(item, frame);
        if self.is_strict() { Some(self.pool.get(&want)) } else { self.pool.peek(&want) }
    }

    fn original(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        // Without a light copy the film itself is what he watches.
        if !self.is_light(item) {
            return self.picture(item, frame);
        }
        self.pool.peek(&Want { purpose: Purpose::Look, ..self.want(item, frame) })
    }

    fn is_light(&self, item: &MediaItem) -> bool {
        !self.is_strict() && self.pool.has_copy(Path::new(&item.path))
    }

    fn room_for_originals(&self) -> usize {
        self.pool.room(Purpose::Look)
    }

    fn picture_for_list(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        let want = self.want(item, frame);
        if self.is_strict() { Some(self.pool.get(&want)) } else { self.pool.peek_one(&want) }
    }

    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        self.pool.prepare(self.purpose, wants.iter().map(|(item, frame)| self.want(item, *frame)));
    }

    fn is_strict(&self) -> bool {
        self.purpose == Purpose::Export
    }
}
