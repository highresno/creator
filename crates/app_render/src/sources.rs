//! What the engine is given besides the project: fonts, the code on values, and the pictures in his files.

use app_media::{MediaError, MediaPool, Picture, Purpose, Want};
use app_project::{Expressions, MediaItem};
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
    /// `None` = not here yet. The engine then shows the last one it had, and is asked again when it comes.
    /// `frame` counts in the file's own rate.
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>>;

    /// The same for a small picture in a list, which will not ask for the ones around it.
    fn picture_for_list(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.picture(item, frame)
    }

    /// These are needed now or soon, the most urgent first.
    fn prepare(&self, _: Vec<(Arc<MediaItem>, Frame)>) {}

    /// A file that can not be read stops the whole picture, instead of being left out.
    fn is_strict(&self) -> bool {
        false
    }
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
