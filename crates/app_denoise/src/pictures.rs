use crate::link::CleanLink;
use app_media::Picture;
use app_project::MediaItem;
use app_render::{CleanAsk, MediaPictures};
use app_time::Frame;
use std::path::Path;
use std::sync::Arc;

/// Pictures for the viewer, and the clean ones that are made already. They come through the same files as all others, so
/// they are read ahead and kept in memory in the same way.
pub struct WithClean {
    files: Arc<dyn MediaPictures>,
    link: Arc<CleanLink>,
}

impl WithClean {
    pub fn new(files: Arc<dyn MediaPictures>, link: Arc<CleanLink>) -> Self {
        Self { files, link }
    }
}

/// A clean copy, as if it were a film of his own.
fn as_film(item: &MediaItem, path: &Path) -> MediaItem {
    MediaItem { path: path.to_string_lossy().into_owned(), ..item.clone() }
}

impl MediaPictures for WithClean {
    fn under(&self) -> Option<&dyn MediaPictures> {
        Some(self.files.as_ref())
    }

    fn cleaned(&self, ask: &CleanAsk<'_>) -> Option<Arc<Picture>> {
        let (path, frame) = self.link.place(ask)?;
        match self.files.picture(&as_film(ask.item, &path), frame)? {
            Ok(picture) => Some(picture),
            Err(why) => {
                log::warn!("a clean copy can not be read: {why}");
                self.link.lost(ask);
                None
            }
        }
    }

    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        let with_clean = wants.into_iter().flat_map(|(item, frame)| {
            let clean = self.link.places(&item, frame).into_iter();
            let clean: Vec<_> = clean.map(|(path, n)| (Arc::new(as_film(&item, &path)), n)).collect();
            std::iter::once((item, frame)).chain(clean)
        });
        self.files.prepare(with_clean.collect());
    }
}
