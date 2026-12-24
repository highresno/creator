//! Two at work: one makes pictures, the other mixes the sound and packs both into the file.

use crate::error::ExportError;
use crate::job::Progress;
use crate::plan::{Checked, ExportPlan, PictureAsk, PictureSource};
use app_audio::{BLOCK, MixInput, Mixer, Rate, SoundSource};
use app_media::{FilmSpec, FilmWriter, RgbaImage};
use app_project::Span;
use app_time::Frame;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// Pictures that wait to be packed. A 4K picture takes 66 MB.
const WAITING: usize = 2;
/// Sound is mixed in pieces of this many moments, about a sixth of a second.
const PIECE: i64 = 8 * BLOCK as i64;

pub(crate) fn write(
    plan: &ExportPlan,
    checked: Checked,
    pictures: &mut dyn PictureSource,
    sounds: Arc<dyn SoundSource>,
    progress: &Progress,
) -> Result<PathBuf, ExportError> {
    let Checked { range, film: spec, sound } = checked;
    let film = FilmWriter::create(&plan.path, &spec, plan.replace).map_err(ExportError::Film)?;
    let sound = sound.map(|(input, rate)| Sound::new(input, rate, sounds, range, &spec));
    let (give, take) = sync_channel(WAITING);
    let film = std::thread::scope(|scope| {
        let packing = scope.spawn(move || pack(film, sound, range, &take, progress));
        let made = make_pictures(plan, range, pictures, &give, progress);
        drop(give); // so that the other one knows there are no more
        let film = packing.join().unwrap_or(Err(ExportError::Stopped))?;
        made.map(|()| film)
    })?;
    progress.check()?;
    film.finish().map_err(ExportError::Film)
}

fn make_pictures(
    plan: &ExportPlan,
    range: Span,
    pictures: &mut dyn PictureSource,
    give: &SyncSender<RgbaImage>,
    progress: &Progress,
) -> Result<(), ExportError> {
    for frame in (range.start.0..range.end.0).map(Frame) {
        progress.check()?;
        let ask = PictureAsk {
            project: &plan.project,
            expressions: plan.expressions.as_ref(),
            comp: plan.comp,
            frame,
            color: plan.color,
            alpha: plan.alpha,
        };
        let image = pictures.picture(&ask).map_err(|fault| ExportError::Picture { frame, fault })?;
        if give.send(image).is_err() {
            break; // the other one stopped, and says why
        }
    }
    Ok(())
}

fn pack(
    mut film: FilmWriter,
    mut sound: Option<Sound>,
    range: Span,
    take: &Receiver<RgbaImage>,
    progress: &Progress,
) -> Result<FilmWriter, ExportError> {
    for (image, n) in take.iter().zip(1..) {
        progress.check()?;
        film.push(&image).map_err(ExportError::Film)?;
        if let Some(sound) = &mut sound {
            sound.push_until(range.start + Frame(n), &mut film)?;
        }
        progress.done(n);
    }
    Ok(film)
}

struct Sound {
    mixer: Mixer,
    input: MixInput,
    rate: Rate,
    fps: app_time::Fps,
    /// The next sample moment of the comp.
    at: i64,
    end: i64,
}

impl Sound {
    fn new(input: MixInput, rate: Rate, sounds: Arc<dyn SoundSource>, range: Span, spec: &FilmSpec) -> Self {
        let place = |frame| rate.first_sample(frame, spec.fps);
        let (at, end) = (place(range.start), place(range.end));
        Self { mixer: Mixer::new(sounds, rate), input, rate, fps: spec.fps, at, end }
    }

    /// Writes what is heard before a frame, and a little more: whole pieces are quickest to mix.
    fn push_until(&mut self, frame: Frame, film: &mut FilmWriter) -> Result<(), ExportError> {
        while self.at < self.rate.first_sample(frame, self.fps).min(self.end) {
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
