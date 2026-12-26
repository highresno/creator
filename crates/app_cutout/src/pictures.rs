use crate::link::CutoutLink;
use app_media::MediaError;
use app_render::{Cover, CoverAsk, HairAsk, MediaPictures};
use std::sync::Arc;

/// Pictures for the engine, and what is cut out of them. For a film that is being made each one is waited for.
pub struct WithCutouts {
    files: Arc<dyn MediaPictures>,
    link: Arc<CutoutLink>,
    /// Nobody waits, whatever the files say.
    only_looks: bool,
}

impl WithCutouts {
    pub fn new(files: Arc<dyn MediaPictures>, link: Arc<CutoutLink>) -> Self {
        Self { files, link, only_looks: false }
    }

    /// Only what is there already.
    pub(crate) fn there(files: Arc<dyn MediaPictures>, link: Arc<CutoutLink>) -> Self {
        Self { files, link, only_looks: true }
    }
}

impl MediaPictures for WithCutouts {
    fn under(&self) -> Option<&dyn MediaPictures> {
        Some(self.files.as_ref())
    }

    fn cover(&self, ask: &CoverAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.link.cover(ask, self.is_strict()).map(|answer| answer.map_err(Into::into))
    }

    fn hair(&self, ask: HairAsk<'_>) -> Option<Result<Arc<Cover>, MediaError>> {
        self.link.mattes().edge(ask, self.is_strict()).map(|answer| answer.map_err(Into::into))
    }

    fn is_strict(&self) -> bool {
        !self.only_looks && self.files.is_strict()
    }
}
