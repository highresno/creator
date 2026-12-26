use crate::link::CutoutLink;
use app_media::{MediaError, Picture};
use app_project::MediaItem;
use app_render::{Cover, CoverAsk, MediaPictures};
use app_time::Frame;
use std::sync::Arc;

/// Pictures for the engine, and what is cut out of them. For a film that is being made each one is waited for.
pub struct WithCutouts {
    files: Arc<dyn MediaPictures>,
    link: Arc<CutoutLink>,
}

impl WithCutouts {
    pub fn new(files: Arc<dyn MediaPictures>, link: Arc<CutoutLink>) -> Self {
        Self { files, link }
    }
}

impl MediaPictures for WithCutouts {
    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.files.picture(item, frame)
    }

    fn picture_for_list(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        self.files.picture_for_list(item, frame)
    }

    fn cover(&self, ask: &CoverAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.link.cover(ask, self.is_strict()).map(|answer| answer.map_err(Into::into))
    }

    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        self.files.prepare(wants);
    }

    fn is_strict(&self) -> bool {
        self.files.is_strict()
    }
}
