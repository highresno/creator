//! Two at work: one makes pictures, the other mixes the sound and packs both into the file. Then the film is played
//! through once, and each picture in it is compared with the one that was made.

use crate::error::ExportError;
use crate::job::Progress;
use crate::plan::{Checked, ExportPlan, PictureAsk, PictureSource};
use app_audio::{BLOCK, MixInput, Mixer, Rate, SoundSource};
use app_media::{FilmWriter, MediaError, RgbaImage};
use app_project::graph::Timing;
use app_time::Frame;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// Pictures that wait to be packed. A 4K picture takes 66 MB.
const WAITING: usize = 2;
/// So many pictures are being drawn when the next is begun.
const BEGUN: i64 = 1;
/// Sound is mixed in pieces of this many moments, about a sixth of a second.
const PIECE: i64 = 8 * BLOCK as i64;

pub(crate) fn write(
    plan: &ExportPlan,
    checked: Checked,
    pictures: &mut dyn PictureSource,
    sounds: Arc<dyn SoundSource>,
    progress: &Progress,
) -> Result<PathBuf, ExportError> {
    let Checked { timing, frames, film: spec, sound, .. } = checked;
    let film = FilmWriter::create(&plan.path, &spec, plan.replace).map_err(ExportError::Film)?;
    let sound = sound.map(|(input, rate)| Sound::new(input, rate, sounds, &timing, frames));
    let (give, take) = sync_channel(WAITING);
    let film = std::thread::scope(|scope| {
        let packing = scope.spawn(move || pack(film, sound, &take, progress));
        let made = make_pictures(plan, (&timing, frames), pictures, &give, progress);
        drop(give); // so that the other one knows there are no more
        let film = packing.join().unwrap_or(Err(ExportError::Stopped))?;
        made.map(|()| film)
    })?;
    progress.check()?;
    progress.checks();
    let done = film.finish_checked(&mut |n| {
        progress.done(n);
        progress.check().map_err(|_| MediaError::Canceled)
    });
    done.map_err(|e| if e == MediaError::Canceled { ExportError::Canceled } else { ExportError::Film(e) })
}

fn make_pictures(
    plan: &ExportPlan,
    (timing, frames): (&Timing, i64),
    pictures: &mut dyn PictureSource,
    give: &SyncSender<RgbaImage>,
    progress: &Progress,
) -> Result<(), ExportError> {
    let failed = |n, fault| ExportError::Picture { frame: Frame(timing.lead_frame(n).floor() as i64), fault };
    // Goes on past the last frame until all that were begun are taken.
    for n in 0..frames + BEGUN {
        progress.check()?;
        if n < frames {
            let ask = PictureAsk {
                project: &plan.project,
                expressions: plan.expressions.as_ref(),
                comp: plan.comp,
                output: plan.output.as_ref(),
                divide: plan.divide(),
                frame: timing.lead_frame(n),
                color: plan.color,
                alpha: plan.alpha,
            };
            pictures.begin(&ask).map_err(|fault| failed(n, fault))?;
        }
        if let last @ 0.. = n - BEGUN {
            let image = pictures.take().map_err(|fault| failed(last, fault))?;
            if give.send(image).is_err() {
                break; // the other one stopped, and says why
            }
        }
    }
    Ok(())
}

fn pack(
    mut film: FilmWriter,
    mut sound: Option<Sound>,
    take: &Receiver<RgbaImage>,
    progress: &Progress,
) -> Result<FilmWriter, ExportError> {
    for (image, n) in take.iter().zip(1..) {
        progress.check()?;
        film.push(&image).map_err(ExportError::Film)?;
        if let Some(sound) = &mut sound {
            sound.push_until(Frame(n), &mut film)?;
        }
        progress.done(n);
    }
    Ok(film)
}

struct Sound {
    mixer: Mixer,
    input: MixInput,
    rate: Rate,
    /// The rate of the film: the comp may have another.
    fps: app_time::Fps,
    /// The next sample moment of the comp.
    at: i64,
    start: i64,
    end: i64,
}

impl Sound {
    fn new(input: MixInput, rate: Rate, sounds: Arc<dyn SoundSource>, timing: &Timing, frames: i64) -> Self {
        let start = rate.first_sample(timing.range.start, timing.lead_fps);
        let end = start + rate.first_sample(Frame(frames), timing.fps);
        Self { mixer: Mixer::new(sounds, rate), input, rate, fps: timing.fps, at: start, start, end }
    }

    /// Writes what is heard before a frame of the film, and a little more: whole pieces are quickest to mix.
    fn push_until(&mut self, frame: Frame, film: &mut FilmWriter) -> Result<(), ExportError> {
        while self.at < (self.start + self.rate.first_sample(frame, self.fps)).min(self.end) {
            let end = ((self.at.div_euclid(PIECE) + 1) * PIECE).min(self.end);
            let mut piece = vec![[0.0; 2]; (end - self.at) as usize];
            let faults = self.mixer.mix(&self.input, self.at, &mut piece);
            if let Some((media, error)) = faults.into_iter().next() {
                let path = self.input.project.media_item(media).map(|m| m.path.clone()).unwrap_or_default();
                return Err(ExportError::Sound { path, error });
            }
            film.push_sound(piece.as_flattened()).map_err(ExportError::Film)?;
            self.at = end;
        }
        Ok(())
    }
}
