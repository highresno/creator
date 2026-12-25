//! Finding exactly the right frame, whatever the file does with its frames: long groups, open groups, uneven rates.

use crate::decode::{PictureStream, ProcessorDecoder, Shown};
use crate::error::MediaError;
use crate::picture::{Coding, Picture};
use crate::sequence::{Sequence, SequenceStream, is_sequence};
use crate::source::{Moment, check_whole};
use app_time::{Fps, Frame};
use std::path::Path;
use std::sync::Arc;

/// How far ahead it is quicker to decode on than to jump, in frames.
const NEAR_INTRA: i64 = 2;
const NEAR_GROUPS: i64 = 12;
/// Within one group the pictures on the way have to be decoded in any case. Longer ones than this are not believed.
const LONGEST_GROUP: i64 = 600;

/// Where the groups of a film begin, as far as the file says so: only there a jump can land.
#[derive(Debug, Default)]
pub(crate) struct Groups {
    starts: Vec<i64>,
    last: i64,
}

impl Groups {
    pub fn new(starts: Vec<i64>, last: i64) -> Self {
        Self { starts, last }
    }

    /// Whether one who has got to `at` comes to `wanted` soonest by going on.
    pub fn go_on(&self, at: Frame, wanted: Frame) -> bool {
        let ahead = wanted.0 - at.0;
        if !(0..=LONGEST_GROUP).contains(&ahead) || wanted.0 > self.last {
            return false;
        }
        let begun = self.starts.partition_point(|start| *start <= wanted.0);
        begun.checked_sub(1).and_then(|i| self.starts.get(i)).is_some_and(|start| *start <= at.0)
    }
}

/// Reads the pictures of one file. One thread at a time; for several places in a file at once, open several.
///
/// Frame `n` is what is on screen `n` frames of the file's rate after its first picture. For a file with an even rate
/// that is simply its n-th picture; for a phone that skips some, the picture before stays on.
pub struct PictureReader {
    stream: Box<dyn PictureStream>,
    fps: Fps,
    /// The last picture handed on by the stream, and the one after it when that came too early.
    last: Option<(Moment, Arc<Picture>)>,
    ahead: Option<(Moment, Arc<Picture>)>,
    /// When the last picture of the stream is over, as far as the stream has been read.
    until: Moment,
    /// How many frames there must be. A broken or missing picture then gives an error instead of the one before it.
    strict: Option<i64>,
    coding: Option<Coding>,
    groups: Option<Arc<Groups>>,
}

impl PictureReader {
    pub fn open(path: &Path, fps: Fps) -> Result<Self, MediaError> {
        match Sequence::of(path) {
            Some(sequence) => Ok(Self::on(Box::new(SequenceStream::new(sequence, fps)), fps)),
            None => Ok(Self::on(Box::new(ProcessorDecoder::open(path)?), fps)),
        }
    }

    /// For export: nothing may be wrong in silence. `frames` is how many the file says it has (`PictureFacts::frames`).
    /// Damage that still makes sense to the decoder, about one changed bit in seventy, can not be seen by anyone.
    pub fn open_strict(path: &Path, fps: Fps, frames: i64) -> Result<Self, MediaError> {
        if !is_sequence(path) {
            check_whole(path)?;
        }
        let mut reader = Self::open(path, fps)?;
        reader.stream.be_strict();
        reader.strict = Some(frames);
        Ok(reader)
    }

    /// On top of any decoder.
    pub fn on(stream: Box<dyn PictureStream>, fps: Fps) -> Self {
        Self { stream, fps, last: None, ahead: None, until: Moment(0), strict: None, coding: None, groups: None }
    }

    /// For a light copy: its numbers are the original's, so they are read the original's way.
    pub(crate) fn coded_as(mut self, coding: Coding) -> Self {
        self.coding = Some(coding);
        self
    }

    /// About how much memory it holds on to. A decoder keeps the pictures that others are built on, and one for each
    /// thread.
    pub(crate) fn memory(&self) -> usize {
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        let pictures = if self.stream.is_intra() { 2 } else { threads + 8 };
        self.last.as_ref().map_or(0, |(_, picture)| picture.bytes()) * pictures
    }

    /// The frame it stands on. The next one costs least.
    pub fn position(&self) -> Option<Frame> {
        self.last.as_ref().map(|(at, _)| Frame(self.nearest(*at)))
    }

    /// Whether `frame` comes soon by decoding on.
    pub fn is_near(&self, frame: Frame) -> bool {
        let near = if self.stream.is_intra() { NEAR_INTRA } else { NEAR_GROUPS };
        let is_near = |at: Frame| {
            (0..=near).contains(&(frame.0 - at.0)) || self.groups.as_ref().is_some_and(|g| g.go_on(at, frame))
        };
        self.position().is_some_and(is_near)
    }

    /// Known once it has read something.
    pub(crate) fn groups(&self) -> Option<&Arc<Groups>> {
        self.groups.as_ref()
    }

    fn learn_groups(&mut self) {
        if self.groups.is_some() || self.stream.is_intra() {
            return;
        }
        let Some((starts, last)) = self.stream.landings() else { return };
        // Files with B pictures say when a picture is decoded, which is a little before it is shown. How much is seen
        // from the first one.
        let early = starts.first().map_or(0, |first| first.0.min(0));
        let shown = |at: Moment| self.nearest(Moment(at.0 - early));
        self.groups = Some(Arc::new(Groups::new(starts.into_iter().map(shown).collect(), shown(last))));
    }

    /// The picture at `frame`. Before the first: the first. After the last: the last.
    pub fn picture(&mut self, frame: Frame) -> Result<Arc<Picture>, MediaError> {
        self.picture_with(frame, |_, _| ())
    }

    /// The same, and shows `passed` every picture that is decoded on the way, with its frame.
    pub fn picture_with(
        &mut self,
        frame: Frame,
        mut passed: impl FnMut(Frame, &Arc<Picture>),
    ) -> Result<Arc<Picture>, MediaError> {
        let result = self.find(frame.max(Frame(0)), &mut passed);
        if result.is_err() && self.strict.is_some() {
            // What comes after damage may be built on it. The next one starts afresh.
            (self.last, self.ahead) = (None, None);
        }
        result
    }

    fn find(
        &mut self,
        frame: Frame,
        passed: &mut impl FnMut(Frame, &Arc<Picture>),
    ) -> Result<Arc<Picture>, MediaError> {
        self.learn_groups();
        if !self.is_near(frame) {
            self.jump(self.start_of(frame))?;
        }
        // How much earlier to try when the file put us too late.
        let mut back = Moment::SECOND / 2;
        loop {
            if let Some(found) = self.walk_to(frame, passed)? {
                return Ok(found);
            }
            let from = Moment(self.start_of(frame).0.saturating_sub(back));
            if back > Moment::SECOND * 4 || from.0 <= 0 {
                // Rather all the way from the start than the wrong picture.
                self.jump(Moment(0))?;
                return match self.walk_to(frame, passed)? {
                    Some(found) => Ok(found),
                    None => self.first(),
                };
            }
            self.jump(from)?;
            back *= 3;
        }
    }

    /// Decodes on until `frame` is found. `None` when we stand after it already.
    fn walk_to(
        &mut self,
        frame: Frame,
        passed: &mut impl FnMut(Frame, &Arc<Picture>),
    ) -> Result<Option<Arc<Picture>>, MediaError> {
        let [from, to] = [self.start_of(frame), self.start_of(frame + Frame(1))];
        if let Some((at, picture)) = &self.last
            && (from..to).contains(at)
        {
            return Ok(Some(picture.clone()));
        }
        loop {
            let Some((at, picture)) = self.step()? else {
                self.check_end()?;
                // After the end the last one stays.
                return match &self.last {
                    Some((_, picture)) => Ok(Some(picture.clone())),
                    None if frame.0 > 0 => Ok(None),
                    None => Err(MediaError::Damaged("there is no picture in it".into())),
                };
            };
            if at >= to {
                self.ahead = Some((at, picture));
                return Ok(self.last.as_ref().map(|(_, picture)| picture.clone()));
            }
            passed(Frame(self.nearest(at)), &picture);
            self.last = Some((at, picture.clone()));
            if at >= from {
                return Ok(Some(picture));
            }
        }
    }

    /// Is the film as long as it says? A file that was cut off is not. A frame less is only rounding.
    fn check_end(&self) -> Result<(), MediaError> {
        // Nothing since the last jump: it landed too late, and an earlier place comes next.
        let Some(Frame(last)) = self.position() else { return Ok(()) };
        let there = self.nearest(self.until).max(last + 1);
        match self.strict {
            Some(frames) if there + 1 < frames => {
                Err(MediaError::Damaged(format!("the film ends after {there} of {frames} frames")))
            }
            _ => Ok(()),
        }
    }

    fn step(&mut self) -> Result<Option<(Moment, Arc<Picture>)>, MediaError> {
        if let Some(ahead) = self.ahead.take() {
            return Ok(Some(ahead));
        }
        // A file that is broken from here to its end must not keep us for ever.
        let mut tries = 100;
        loop {
            match self.stream.next() {
                Ok(next) => {
                    return Ok(next.map(|Shown { at, until, mut picture }| {
                        self.until = until;
                        if let Some(coding) = self.coding {
                            picture.set_coding(coding);
                        }
                        (at, Arc::new(picture))
                    }));
                }
                Err(MediaError::Damaged(_)) if self.strict.is_none() && tries > 0 => tries -= 1,
                Err(e) => return Err(e),
            }
        }
    }

    fn jump(&mut self, at: Moment) -> Result<(), MediaError> {
        (self.last, self.ahead) = (None, None);
        self.stream.jump(Moment(at.0.max(0)))
    }

    /// The file has nothing at its start; the first there is will do.
    fn first(&mut self) -> Result<Arc<Picture>, MediaError> {
        match &self.ahead {
            Some((_, picture)) => Ok(picture.clone()),
            None => Err(MediaError::Damaged("there is no picture in it".into())),
        }
    }

    /// Half a frame before a frame's own time. Files round their times, so a picture can come a little early or late.
    fn start_of(&self, frame: Frame) -> Moment {
        let (num, den): (u32, u32) = self.fps.into();
        let halves = i128::from(frame.0) * 2 - 1;
        let at = halves * i128::from(den) * i128::from(Moment::SECOND);
        Moment(i64::try_from(at.div_euclid(i128::from(num) * 2)).unwrap_or(i64::MAX))
    }

    fn nearest(&self, at: Moment) -> i64 {
        (at.seconds() * self.fps.per_second()).round() as i64
    }
}
