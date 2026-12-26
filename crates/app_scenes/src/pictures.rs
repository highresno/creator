use crate::link::SceneLink;
use app_media::{MediaError, Picture};
use app_project::MediaItem;
use app_render::MediaPictures;
use app_time::Frame;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// Pictures for the engine, of films and of scenes. For the viewer when `files` is, for a film when `files` is strict.
///
/// For a film each scene is held as it is when it is first asked for. Let go of this when the film is done.
pub struct WithScenes {
    files: Arc<dyn MediaPictures>,
    link: Arc<SceneLink>,
    pins: Mutex<HashMap<Arc<Path>, Arc<str>>>,
}

impl WithScenes {
    pub fn new(files: Arc<dyn MediaPictures>, link: Arc<SceneLink>) -> Self {
        Self { files, link, pins: Mutex::default() }
    }

    fn finished(&self, item: &MediaItem, frame: Frame) -> Result<Arc<Picture>, MediaError> {
        let file: Arc<Path> = Path::new(&item.path).into();
        let mut pins = self.pins.lock().unwrap_or_else(PoisonError::into_inner);
        let pin = match pins.get(&file) {
            Some(pin) => pin.clone(),
            None => {
                let pin = self.link.pin(&file)?;
                pins.insert(file, pin.clone());
                pin
            }
        };
        drop(pins);
        Ok(self.link.get(item, frame, &pin)?)
    }
}

impl MediaPictures for WithScenes {
    fn under(&self) -> Option<&dyn MediaPictures> {
        Some(self.files.as_ref())
    }

    fn picture(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        if item.scene.is_none() {
            return self.files.picture(item, frame);
        }
        if self.is_strict() {
            return Some(self.finished(item, frame));
        }
        self.link.peek(item, frame).map(|answer| answer.map_err(Into::into))
    }

    fn picture_for_list(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        if item.scene.is_none() { self.files.picture_for_list(item, frame) } else { self.picture(item, frame) }
    }

    fn original(&self, item: &MediaItem, frame: Frame) -> Option<Result<Arc<Picture>, MediaError>> {
        if item.scene.is_none() { self.files.original(item, frame) } else { self.picture(item, frame) }
    }

    fn prepare(&self, wants: Vec<(Arc<MediaItem>, Frame)>) {
        let (scenes, files): (Vec<_>, Vec<_>) = wants.into_iter().partition(|(item, _)| item.scene.is_some());
        self.files.prepare(files);
        // A film asks for one picture after the other, and only for finished ones.
        if !self.is_strict() {
            self.link.prepare(&scenes);
        }
    }
}

impl Drop for WithScenes {
    fn drop(&mut self) {
        let pins = self.pins.get_mut().unwrap_or_else(PoisonError::into_inner);
        pins.keys().for_each(|file| self.link.unpin(file));
    }
}
