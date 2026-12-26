//! From a project and a moment to a picture.

use crate::compose::Stage;
use crate::films::Films;
use crate::graph::{Kept, Look};
use crate::passes::{Onto, Passes, shader};
use crate::picture::Picture;
use crate::pool::SHOWN;
use crate::recorded::Texture;
use crate::{Gpu, RenderError, Sources};
use app_geom::space::View;
use app_paint::StrokeShapes;
use app_project::graph::FilmId;
use app_project::{ColorView, CompId, Eval, Expressions, ItemId, LayerId, MaskId, Project, Thing};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Which picture is wanted.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub comp: CompId,
    /// In frames of the comp. Between two frames is allowed: motion blur needs it.
    pub frame: f64,
    /// 1 = every pixel, 2 = half the size, 4 = a quarter ... for when he looks from afar.
    pub divide: u32,
    /// Only these layers of the comp are seen. `None` = all of them. Comps inside it are seen whole.
    pub solo: Option<BTreeSet<LayerId>>,
    /// The layer he types or paints in: its text stands still, and all of its strokes are seen.
    pub at_work: Option<LayerId>,
    /// The paint layer whose drawings before and after are seen faintly over the comp.
    pub onion: Option<Thing>,
    /// The mask he paints in: it does not cut, and lies over everything in this colour, in display values.
    pub painting: Option<(MaskId, [f64; 3])>,
    /// He looks at one frame, so what is too heavy to play is done as for an export.
    pub still: bool,
    /// How he looks at the nodes of a graph.
    pub look: Look,
    /// Only what stands in space, seen from somewhere else than the camera.
    pub free: Option<FreeLook>,
    /// The picture of this film instead of the comp, which is then the one that gives it its time.
    pub output: Option<FilmId>,
    /// The colour the window lays the picture on, in display values. What is half see-through is then as light on it as
    /// in a film. `None` = it is not known.
    pub behind: Option<[f64; 3]>,
    /// It is small, and seen beside the one the viewer is about. That one goes first.
    pub is_beside: bool,
}

/// Space seen from outside. Never blurred by a camera, and nothing flat is in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeLook {
    pub view: View,
    /// The part of that endless picture that is wanted: left, top, right, bottom, in pixels of the comp.
    pub area: [f64; 4],
}

impl Shot {
    pub fn new(comp: CompId, frame: f64) -> Self {
        Self {
            comp,
            frame,
            divide: 1,
            solo: None,
            at_work: None,
            onion: None,
            painting: None,
            still: false,
            look: Look::default(),
            free: None,
            output: None,
            behind: None,
            is_beside: false,
        }
    }
}

/// Makes pictures. Keep it: it remembers shaders, textures and film frames from one picture to the next.
pub struct Renderer {
    pub(crate) passes: Passes,
    pub(crate) films: Films,
    pub(crate) strokes: StrokeShapes,
    pub(crate) graphs: Kept,
    /// Buffers that pictures came back from the card in, for the next ones.
    pub(crate) used: Vec<wgpu::Buffer>,
}

impl Renderer {
    pub fn new(gpu: Gpu) -> Self {
        let (films, strokes, graphs) = Default::default();
        Self { passes: Passes::new(gpu), films, strokes, graphs, used: Vec::new() }
    }

    /// The comp in linear light.
    pub fn light(&mut self, project: &Project, shot: &Shot, sources: &Sources) -> Result<Picture, RenderError> {
        let is_hdr = view(project, shot).is_hdr();
        self.light_for((project, shot, sources), is_hdr)
    }

    pub(crate) fn light_for(
        &mut self,
        (project, shot, sources): (&Project, &Shot, &Sources),
        is_hdr: bool,
    ) -> Result<Picture, RenderError> {
        let detail = 1.0 / f64::from(shot.divide.max(1));
        self.films.begin(is_hdr, shot.is_beside);
        self.on_stage(project, shot, sources, |stage| match &shot.output {
            Some(output) => stage.output(output, shot.frame, detail),
            None => stage.comp(shot.comp, shot.frame, detail),
        })
    }

    /// What a model still has to make for this picture, found without drawing it or reading a film. `None` = that can not
    /// be known yet: something else has to come first.
    pub fn no_hair(
        &mut self,
        project: &Project,
        shot: &Shot,
        sources: &Sources,
    ) -> Result<Option<Vec<(ItemId, u64)>>, RenderError> {
        self.films.begin_dry(view(project, shot).is_hdr());
        self.on_stage(project, shot, sources, |stage| {
            stage.comp(shot.comp, shot.frame, 1.0 / f64::from(shot.divide.max(1)))
        })?;
        Ok(self.films.no_hair())
    }

    /// The comp as the screen shows it.
    pub fn shown(&mut self, project: &Project, shot: &Shot, sources: &Sources) -> Result<Arc<Texture>, RenderError> {
        let light = self.light(project, shot, sources)?;
        let view = view(project, shot);
        let made = self.passes.watched(|passes| {
            let shown = for_screen(passes, &light, view, shot.behind);
            passes.made(&shown);
            Ok(shown)
        });
        self.checked(made)
    }

    /// How many steps the card has been given since the beginning. What stands still takes none.
    pub fn steps_done(&self) -> u64 {
        self.passes.steps_done()
    }

    /// Pictures that were not here yet were left out, or an earlier one is shown.
    pub fn is_waiting(&self) -> bool {
        self.films.is_waiting()
    }

    /// A film that begins now has nothing to show yet, not even an earlier frame.
    pub fn has_hole(&self) -> bool {
        self.films.has_hole()
    }

    pub(crate) fn on_stage<T>(
        &mut self,
        project: &Project,
        shot: &Shot,
        sources: &Sources,
        work: impl FnOnce(&mut Stage<'_>) -> Result<T, RenderError>,
    ) -> Result<T, RenderError> {
        let eval = match &sources.expressions {
            Some(run) => Eval::new(project).with_expressions(run.as_ref() as &dyn Expressions),
            None => Eval::new(project),
        };
        let (films, strokes, graphs) = (&mut self.films, &mut self.strokes, &mut self.graphs);
        graphs.begin(shot.is_beside);
        self.passes.begin(shot.is_beside);
        let made = self.passes.watched(|passes| {
            let mut stage = Stage::new(passes, &eval, sources, (films, strokes, graphs), shot);
            let made = work(&mut stage)?;
            stage.films.fault().map_or(Ok(made), Err)
        });
        self.films.end(sources.media.as_ref());
        self.checked(made)
    }

    /// When the card has failed, nothing that was made meanwhile can be trusted, so all of it is made anew.
    pub(crate) fn checked<T>(&mut self, made: Result<T, RenderError>) -> Result<T, RenderError> {
        if let Err(RenderError::Card(_)) = made {
            self.passes.forget();
            self.films.forget();
            self.graphs = Kept::default();
        }
        made
    }
}

pub(crate) fn for_screen(
    passes: &mut Passes,
    light: &Picture,
    view: ColorView,
    behind: Option<[f64; 3]>,
) -> Arc<Texture> {
    let target = passes.room_for(light.texture.size(), SHOWN);
    let [r, g, b] = behind.unwrap_or_default();
    let rows = [[view_number(view), f64::from(u8::from(behind.is_some())), 0.0, 0.0], [r, g, b, 1.0]];
    passes.draw(shader!("show"), &rows, &[&light.texture], Onto::Nothing, &target);
    target
}

/// The view's place in `common.wgsl`.
pub(crate) fn view_number(view: ColorView) -> f64 {
    match view {
        ColorView::Standard => 0.0,
        ColorView::Agx => 1.0,
        ColorView::HdrPq => 2.0,
        ColorView::HdrHlg => 3.0,
    }
}

pub(crate) fn view(project: &Project, shot: &Shot) -> ColorView {
    project.comp(shot.comp).map_or_else(ColorView::default, |c| c.color_view)
}
