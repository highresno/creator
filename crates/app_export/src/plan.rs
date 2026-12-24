use crate::error::{ExportError, PictureFault};
use app_audio::{MixInput, Rate};
use app_media::{FilmColor, FilmKind, FilmSound, FilmSpec, MediaError, RgbaImage};
use app_project::{Comp, CompId, Expressions, Layer, LayerKind, Project, Span};
use app_time::Frame;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What to make a film of, and where. It holds the project as it was when he pressed the button: he can go on working.
#[derive(Clone)]
pub struct ExportPlan {
    pub project: Arc<Project>,
    /// Runs the code he writes on values (`app_expr`).
    pub expressions: Option<Arc<dyn Expressions + Send + Sync>>,
    pub comp: CompId,
    /// `None` = the range of the comp.
    pub range: Option<Span>,
    /// Ends in `.mov`.
    pub path: PathBuf,
    /// He has said that a film that is there already may go.
    pub replace: bool,
    pub kind: FilmKind,
    /// Keep what is see-through. Only with a kind that can.
    pub alpha: bool,
    pub color: FilmColor,
}

/// One picture of a comp.
pub struct PictureAsk<'a> {
    pub project: &'a Arc<Project>,
    pub expressions: Option<&'a Arc<dyn Expressions + Send + Sync>>,
    pub comp: CompId,
    pub frame: Frame,
    /// What the numbers in the picture must mean.
    pub color: FilmColor,
    /// `true`: straight alpha. `false`: the comp on black, with nothing see-through left.
    pub alpha: bool,
}

/// Makes the pictures: the engine that also fills the viewer. A fault is an answer, never a picture without
/// the part that failed. It is asked for one frame after the other from a thread of its own.
pub trait PictureSource: Send {
    /// As large as the comp.
    fn picture(&mut self, ask: &PictureAsk<'_>) -> Result<RgbaImage, PictureFault>;
}

/// A plan that can be carried out.
pub(crate) struct Checked {
    pub range: Span,
    pub film: FilmSpec,
    /// What to listen to, and how fast. `None` when there is nothing with sound in the comp.
    pub sound: Option<(MixInput, Rate)>,
}

impl ExportPlan {
    /// Finds everything that can be known beforehand, so it does not come after an hour.
    pub(crate) fn check(&self) -> Result<Checked, ExportError> {
        let comp = self.project.comp(self.comp).ok_or(ExportError::NoComp)?;
        let range = self.range.unwrap_or(comp.range);
        if range.end <= range.start {
            return Err(ExportError::NoFrames);
        }
        if !self.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) {
            return Err(ExportError::Film(MediaError::Impossible("a ProRes film ends in .mov".into())));
        }
        self.check_place()?;
        self.check_files(comp, range)?;
        let rate = Rate::HZ_48000;
        let has_sound = self.project.has_sound(&LayerKind::Comp { comp: self.comp });
        let input = MixInput {
            project: Arc::clone(&self.project),
            expressions: self.expressions.clone(),
            comp: self.comp,
            // Solo is for looking and listening while he works.
            solo: None,
        };
        let film = FilmSpec {
            size: comp.size,
            fps: comp.fps,
            kind: self.kind,
            alpha: self.alpha,
            color: self.color,
            sound: has_sound.then_some(FilmSound { rate: rate.hz(), channels: 2 }),
        };
        Ok(Checked { range, film, sound: has_sound.then_some((input, rate)) })
    }

    fn check_place(&self) -> Result<(), ExportError> {
        // The same file can be written in several ways, so the disk is asked which one it is.
        let Ok(place) = self.path.canonicalize() else { return Ok(()) };
        let is_place = |path: &str| Path::new(path).canonicalize().is_ok_and(|p| p == place);
        if self.project.media().any(|m| is_place(&m.path)) {
            return Err(ExportError::InUse(self.path.display().to_string()));
        }
        if self.replace { Ok(()) } else { Err(ExportError::Exists(self.path.display().to_string())) }
    }

    /// The files of all layers that are seen or heard in the range, in the comps inside too.
    fn check_files(&self, main: &Comp, range: Span) -> Result<(), ExportError> {
        let (mut seen, mut next) = (BTreeSet::from([main.id]), vec![main]);
        let mut missing = BTreeSet::new();
        while let Some(comp) = next.pop() {
            let is_used = |l: &&Arc<Layer>| !comp.is_muted(l) && (comp.id != main.id || l.span.overlaps(range));
            for layer in comp.layers().filter(is_used) {
                if let LayerKind::Comp { comp: inner } = &layer.kind
                    && seen.insert(*inner)
                {
                    next.extend(self.project.comp(*inner).map(|c| &**c));
                }
                let item = layer.kind.media().and_then(|m| self.project.media_item(m));
                missing.extend(item.filter(|m| !Path::new(&m.path).is_file()).map(|m| m.path.clone()));
            }
        }
        if missing.is_empty() { Ok(()) } else { Err(ExportError::FilesMissing(missing.into_iter().collect())) }
    }
}
