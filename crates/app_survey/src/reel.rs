use crate::film::Film;
use app_geom::Mat3;
use app_media::{MediaError, PictureReader};
use app_solve::{Gray, LeaveOut};
use app_time::{Fps, Frame};
use app_trace::LeftOut;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// No more pixels across than this are looked at. It only takes longer.
const WIDEST: usize = 2048;
/// Going back in a film means starting from an earlier place each time. So many are then read at once.
const BLOCK: i64 = 12;

/// The longest side of the sheet that says what is left out.
const SHEET: f64 = 640.0;

/// The film from the disk.
pub(crate) struct Reel<'a> {
    inner: Mutex<Inner>,
    size: [u32; 2],
    left_out: Option<&'a LeftOut>,
}

struct Inner {
    reader: PictureReader,
    kept: BTreeMap<i64, Gray>,
    last: i64,
    fault: Option<MediaError>,
}

impl<'a> Reel<'a> {
    pub fn open(path: &Path, fps: Fps, size: [u32; 2], left_out: Option<&'a LeftOut>) -> Result<Self, MediaError> {
        let reader = PictureReader::open(path, fps)?;
        let inner = Inner { reader, kept: BTreeMap::new(), last: 0, fault: None };
        Ok(Self { inner: Mutex::new(inner), size, left_out })
    }

    /// Why a frame was not there.
    pub fn fault(&self) -> Option<MediaError> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).fault.take()
    }
}

impl Film for Reel<'_> {
    fn size(&self) -> [u32; 2] {
        self.size
    }

    fn gray(&self, frame: i64) -> Option<Gray> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        let inner = &mut *inner;
        // One step back from where it was: those before that come next.
        let goes_back = frame == inner.last - 1;
        inner.last = frame;
        if let Some(gray) = inner.kept.remove(&frame) {
            return Some(gray);
        }
        inner.kept.clear();
        let first = if goes_back { (frame - BLOCK + 1).max(0) } else { frame };
        for at in first..=frame {
            match inner.reader.picture(Frame(at)) {
                Ok(picture) => {
                    let gray = smaller(&app_trace::Gray::of(&picture))?;
                    inner.kept.insert(at, gray);
                }
                Err(why) => {
                    inner.fault = Some(why);
                    return None;
                }
            }
        }
        inner.kept.remove(&frame)
    }

    fn left_out(&self, frame: i64) -> Option<Box<dyn LeaveOut + Sync + '_>> {
        let hidden = self.left_out?.at(frame)?;
        let size = self.size.map(f64::from);
        let times = (size[0].max(size[1]) / SHEET).max(1.0);
        let small = size.map(|n| (n / times).ceil().max(1.0) as usize);
        Some(Box::new(Hidden { sheet: hidden.seen(&Mat3::scaled([times; 2]), small), times }))
    }
}

/// The mean of a square of pixels for each new one, so that a place on the film is the same part of it as before.
fn smaller(gray: &app_trace::Gray) -> Option<Gray> {
    let [width, height] = gray.size;
    let times = width.div_ceil(WIDEST).max(1);
    let [w, h] = [width / times, height / times];
    let share = 1.0 / (255.0 * (times * times) as f32);
    let values = (0..h).flat_map(|y| {
        (0..w).map(move |x| {
            let row = |y: usize| gray.data.get(y * width + x * times..y * width + (x + 1) * times).unwrap_or_default();
            (y * times..(y + 1) * times).flat_map(row).sum::<f32>() * share
        })
    });
    Gray::new(w, h, values.collect()).ok()
}

struct Hidden {
    sheet: app_trace::Gray,
    /// How many pixels of the film one of the sheet is.
    times: f64,
}

impl LeaveOut for Hidden {
    fn is_out(&self, at: [f64; 2]) -> bool {
        let [w, h] = self.sheet.size;
        let [x, y] = at.map(|n| (n / self.times).max(0.0) as usize);
        self.sheet.data.get(y.min(h.saturating_sub(1)) * w + x.min(w.saturating_sub(1))).is_some_and(|n| *n > 0.5)
    }
}
