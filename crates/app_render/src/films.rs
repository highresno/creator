//! Pictures of files on the card.

use crate::MediaPictures;
use crate::picture::Picture;
use app_project::MediaItem;
use app_time::Frame;
use std::sync::Arc;

/// So many frames of the comp are asked for before they are needed.
const AHEAD: u32 = 8;

pub(crate) struct Ask<'a> {
    pub item: &'a Arc<MediaItem>,
    /// Where in the file, and how much further the next frame of the comp is.
    pub seconds: f64,
    pub step: f64,
}

#[derive(Default)]
pub(crate) struct Films {
    wanted: Vec<Ahead>,
    is_waiting: bool,
}

struct Ahead {
    /// 0 = now.
    after: u32,
    item: Arc<MediaItem>,
    frame: Frame,
}

impl Films {
    pub fn begin(&mut self) {
        self.wanted.clear();
        self.is_waiting = false;
    }

    /// Now that all films in the picture are known, what they need next is fetched, the soonest first.
    pub fn end(&mut self, media: &dyn MediaPictures) {
        self.wanted.sort_by_key(|w| w.after);
        media.prepare(self.wanted.drain(..).map(|w| (w.item, w.frame)).collect());
    }

    pub fn is_waiting(&self) -> bool {
        self.is_waiting
    }

    pub fn picture(&mut self, ask: &Ask<'_>) -> Option<Picture> {
        for after in 0..=AHEAD {
            let frame = frame_at(ask.item, ask.seconds + ask.step * f64::from(after))?;
            self.wanted.push(Ahead { after, item: ask.item.clone(), frame });
        }
        self.is_waiting = true;
        None
    }
}

/// Which picture of the file is seen at this time. A still has only one.
fn frame_at(item: &MediaItem, seconds: f64) -> Option<Frame> {
    let Some(fps) = item.facts.fps else { return Some(Frame(0)) };
    let last = fps.frame_at(item.facts.seconds).0 - 1;
    let frame = fps.frame_at(seconds);
    (frame.0 >= 0).then(|| Frame(frame.0.min(last.max(0))))
}
