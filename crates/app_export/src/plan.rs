use crate::error::{ExportError, PictureFault};
use app_audio::{MixInput, Rate};
use app_media::{FilmColor, FilmKind, FilmSound, FilmSpec, MediaError, RgbaImage, Squeeze};
use app_project::graph::{FilmFacts, FilmId, Flat, Timing};
use app_project::{Comp, CompId, Expressions, Layer, LayerKind, Project, Span, Thing, Value};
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
    /// This film of a graph, not the comp alone. The comp is then the one it begins with, and the size, the rate and the
    /// range are what the nodes say. A file it begins with must be a comp: `Project::with_files_as_comps`.
    pub output: Option<FilmId>,
    /// The film is so many times smaller than the comp. Not for one of a graph: that says itself how large it is.
    pub divide: u32,
    /// `None` = the range of the comp.
    pub range: Option<Span>,
    /// With the sound of the comp, when it has any.
    pub sound: bool,
    /// Ends in what the kind asks for.
    pub path: PathBuf,
    /// He has said that a film that is there already may go.
    pub replace: bool,
    pub kind: FilmKind,
    /// Keep what is see-through. Only with a kind that can.
    pub alpha: bool,
    pub color: FilmColor,
    /// Only for the small kinds.
    pub squeeze: Squeeze,
    /// 10 bits for each colour, in the kinds that can choose.
    pub deep: bool,
}

/// One picture of a film.
pub struct PictureAsk<'a> {
    pub project: &'a Arc<Project>,
    pub expressions: Option<&'a Arc<dyn Expressions + Send + Sync>>,
    pub comp: CompId,
    /// See `ExportPlan::output`.
    pub output: Option<&'a FilmId>,
    /// See `ExportPlan::divide`.
    pub divide: u32,
    /// Between two frames of the comp when the film has another rate.
    pub frame: f64,
    /// What the numbers in the picture must mean.
    pub color: FilmColor,
    /// `true`: straight alpha. `false`: the comp on black, with nothing see-through left.
    pub alpha: bool,
}

/// Makes the pictures: the engine that also fills the viewer. A fault is an answer, never a picture without
/// the part that failed. It is asked for one frame after the other from a thread of its own, and the next one is begun
/// before the last is taken: the card draws while the numbers are moved.
pub trait PictureSource: Send {
    fn begin(&mut self, ask: &PictureAsk<'_>) -> Result<(), PictureFault>;

    /// Waits for the first of those that were begun and are not taken yet. As large as the comp divided as asked,
    /// or as the nodes of its graph say.
    fn take(&mut self) -> Result<RgbaImage, PictureFault>;
}

/// A plan that can be carried out.
pub(crate) struct Checked {
    pub timing: Timing,
    pub frames: i64,
    pub film: FilmSpec,
    /// What to listen to, and how fast. `None` when there is nothing with sound in the comp.
    pub sound: Option<(MixInput, Rate)>,
    /// The films of numbered pictures where some are not there.
    pub holes: Vec<Holes>,
}

/// A film of numbered pictures, and the numbers it has no picture for. The one before is seen there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Holes {
    pub path: String,
    pub numbers: String,
}

impl ExportPlan {
    /// Finds everything that can be known beforehand, so it does not come after an hour.
    pub(crate) fn check(&self) -> Result<Checked, ExportError> {
        let comp = self.project.comp(self.comp).ok_or(ExportError::NoComp)?;
        let own = self.output.as_ref().map(|film| self.project.film_facts(film).ok_or(ExportError::NoComp));
        let own: Option<FilmFacts> = own.transpose()?;
        if own.as_ref().is_some_and(|f| f.lead.comp() != Some(comp.id)) {
            return Err(ExportError::NoComp);
        }
        let as_comp = || Timing { lead_fps: comp.fps, fps: comp.fps, range: self.range.unwrap_or(comp.range) };
        let timing = own.as_ref().map_or_else(as_comp, FilmFacts::timing);
        let range = timing.range;
        if range.end <= range.start {
            return Err(ExportError::NoFrames);
        }
        let ending = self.kind.ending();
        if !self.path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
            return Err(ExportError::Film(MediaError::Impossible(format!("this film ends in .{ending}"))));
        }
        self.check_place()?;
        let holes = self.check_files(comp, range)?;
        let rate = Rate::HZ_48000;
        let has_sound = self.sound && self.project.has_sound(&LayerKind::Comp { comp: self.comp });
        let input = MixInput {
            project: Arc::clone(&self.project),
            expressions: self.expressions.clone(),
            comp: self.comp,
            // Solo is for looking and listening while he works.
            solo: None,
        };
        let whole = own.map_or(comp.size, |f| f.size).map(|n| n.div_ceil(self.divide()));
        let film = FilmSpec {
            size: if self.kind.is_small() { whole.map(|n| (n & !1).max(2)) } else { whole },
            fps: timing.fps,
            kind: self.kind,
            alpha: self.alpha,
            color: self.color,
            sound: has_sound.then_some(FilmSound { rate: rate.hz(), channels: 2 }),
            squeeze: self.squeeze,
            deep: self.deep,
        };
        Ok(Checked { timing, frames: timing.frames(), film, sound: has_sound.then_some((input, rate)), holes })
    }

    pub(crate) fn divide(&self) -> u32 {
        if self.output.is_some() { 1 } else { self.divide.max(1) }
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

    /// The comps and files that nodes on the way to the film point at, also those in groups.
    fn used_before(&self) -> Vec<Thing> {
        let film = self.output.as_ref().and_then(|f| Some((f, Flat::of_film(&self.project, f)?)));
        let Some((film, flat)) = film else { return Vec::new() };
        let used = |spot: &app_project::graph::Spot| {
            let source = flat.comp_at(spot).map(Thing::Comp).or_else(|| flat.media_at(spot).map(Thing::Media));
            source.or_else(|| {
                let item = flat.item(spot).filter(|i| i.kind.as_str() == "image")?;
                if let Value::Ref(thing) = &item.params.get("media")?.base { *thing } else { None }
            })
        };
        flat.all_before(&film.output).iter().filter(|s| !flat.is_off(s)).filter_map(used).collect()
    }

    /// The files of all layers that are seen or heard in the range, in the comps inside too. Gives those with holes.
    fn check_files(&self, main: &Comp, range: Span) -> Result<Vec<Holes>, ExportError> {
        let (mut seen, mut next) = (BTreeSet::from([main.id]), vec![main]);
        let mut used = BTreeSet::new();
        for thing in self.used_before() {
            match thing {
                Thing::Comp(id) if seen.insert(id) => next.extend(self.project.comp(id).map(|c| &**c)),
                Thing::Media(id) => used.extend(self.project.media_item(id).map(|m| m.path.as_str())),
                _ => {}
            }
        }
        while let Some(comp) = next.pop() {
            let is_used = |l: &&Arc<Layer>| !comp.is_muted(l) && (comp.id != main.id || l.span.overlaps(range));
            for layer in comp.layers().filter(is_used) {
                if let LayerKind::Comp { comp: inner } = &layer.kind
                    && seen.insert(*inner)
                {
                    next.extend(self.project.comp(*inner).map(|c| &**c));
                }
                let items = layer.files().into_iter().filter_map(|m| self.project.media_item(m));
                used.extend(items.map(|m| m.path.as_str()));
            }
        }
        let missing: Vec<_> = used.iter().filter(|p| !is_there(p)).map(|p| (*p).to_owned()).collect();
        if !missing.is_empty() {
            return Err(ExportError::FilesMissing(missing));
        }
        let holes = used.iter().map(|p| Holes { path: (*p).to_owned(), numbers: app_media::holes_in(Path::new(p)) });
        Ok(holes.filter(|h| !h.numbers.is_empty()).collect())
    }
}

/// Of numbered pictures: the first and the last. In a hole between them the one before is seen, and he is told.
fn is_there(path: &str) -> bool {
    let files = app_media::files_of(Path::new(path));
    [files.first(), files.last()].into_iter().flatten().all(|f| f.is_file())
}
