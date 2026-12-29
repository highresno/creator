//! What the drawing tools of the viewer do to the project, without a window: the panel tells where the pointer is, and
//! draws what is here. Shapes and masks go through the same functions.

mod brush;
mod cutout;
mod cutout_runs;
mod direct;
mod feather;
mod flare;
mod forms;
mod framing;
mod held;
mod holder;
mod kinds;
mod make;
mod middle;
mod pen;
mod snap;
mod text;
mod text_box;

pub(crate) use cutout::HINTS;
pub use cutout::HintLine;
pub use cutout_runs::CutoutMark;
pub(crate) use direct::put_path;
pub use direct::{GradientLine, Under};
pub(crate) use flare::FlareSeen;
pub use flare::{FlareView, PickedReflection, SeenReflection};
pub use holder::ToolShape;
pub use kinds::{DrawnKind, drawings_on};
pub(crate) use kinds::{add_drawn_on, fill_new_layer, place_of_strokes, use_drawn};
pub(crate) use make::is_outline;
pub use make::{Landed, Target};
pub(crate) use middle::Middle;
pub use snap::GuideLine;
pub use text_box::{Edges, RangeHandle};

use crate::surveys::RoomDrag;
use crate::traces::TraceDrag;
use crate::{App, Reason, Session, ViewTool};
use app_geom::Point;
use app_project::{EditError, LayerId};
use brush::BrushDrag;
pub(crate) use brush::{STROKES, first_frame, is_unpainted};
use cutout::CutoutDrag;
use direct::DirectDrag;
use flare::LampDrag;
use forms::FormDrag;
use framing::EdgeDrag;
pub use framing::FramingView;
use kurbo::BezPath;
use pen::PenDrag;
use text::{MarkDrag, TextDrag};
use text_box::{BoxDrag, RangeDrag};

/// How close the pointer must be to a point, a side or a line, in pixels on the screen.
pub(crate) const POINT_REACH: f64 = 8.0;
const SIDE_REACH: f64 = 6.0;
const LINE_REACH: f64 = 5.0;
/// A move shorter than this is a click.
const DRAG_FROM: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeldKeys {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// The pointer over the viewer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    /// In pixels of the comp.
    pub at: Point,
    /// How many pixels of the comp one pixel on the screen is.
    pub pixel: f64,
    /// 0..1, for a pen. 1 for a mouse.
    pub pressure: f64,
    pub held: HeldKeys,
}

impl Pointer {
    fn is_near(&self, spot: Point, reach: f64) -> bool {
        self.distance(spot) <= reach
    }

    /// On the screen.
    pub(crate) fn distance(&self, [x, y]: Point) -> f64 {
        (self.at[0] - x).hypot(self.at[1] - y) / self.pixel
    }

    fn from(&self, [x, y]: Point) -> Point {
        [self.at[0] - x, self.at[1] - y]
    }
}

/// Shift: only along one of the two sides.
fn one_way([x, y]: Point) -> Point {
    if x.abs() > y.abs() { [x, 0.0] } else { [0.0, y] }
}

/// Shift on a line or a handle: every 45 degrees.
fn eighths([x, y]: Point) -> Point {
    let step = std::f64::consts::FRAC_PI_4;
    let (sin, cos) = ((y.atan2(x) / step).round() * step).sin_cos();
    let length = x * cos + y * sin;
    [cos * length, sin * length]
}

/// Something that goes on until the button is let go. One undo step, or none when it is cancelled.
pub struct ToolDrag {
    kind: Kind,
    from: Pointer,
    moved: bool,
    guides: Vec<GuideLine>,
    before: Session,
}

enum Kind {
    Direct(DirectDrag),
    Pen(PenDrag),
    Form(FormDrag),
    Brush(BrushDrag),
    Cutout(CutoutDrag),
    Mark(MarkDrag),
    Text(TextDrag),
    Box(Box<BoxDrag>),
    Range(Box<RangeDrag>),
    Lamp(Box<LampDrag>),
    Trace(Box<TraceDrag>),
    Edge(EdgeDrag),
    Room(Box<RoomDrag>),
}

/// What a drag shows that is not in the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DragView {
    /// The box he picks points with, from corner to corner in the comp.
    pub box_: Option<[Point; 2]>,
    /// The line of what he will get, in the comp.
    pub outline: Option<BezPath>,
    pub guides: Vec<GuideLine>,
    /// What he paints on a film to have it cut out.
    pub hint: Option<HintLine>,
}

/// What a press did.
pub enum Pressed {
    Drag(Box<ToolDrag>),
    /// It is done; nothing follows the pointer.
    Done,
    /// It can not be done here, and why.
    Refused(Reason),
    /// Not on anything the tool works with.
    Nothing,
}

impl App {
    /// The button goes down with a drawing tool. `under` = the layer there.
    pub fn tool_press(&mut self, pointer: Pointer, under: Option<LayerId>) -> Result<Pressed, EditError> {
        let before = self.session.clone();
        if self.session.view_tool.paints() {
            return Ok(match self.begin_stroke(&pointer)? {
                Ok(stroke) => {
                    self.session.at_work = stroke.layer();
                    Pressed::Drag(Box::new(ToolDrag::new(Kind::Brush(stroke), pointer, before)))
                }
                Err(why) => Pressed::Refused(why),
            });
        }
        if self.session.view_tool == ViewTool::Cutout {
            return Ok(match self.cutout_press(&pointer) {
                Ok(drag) => Pressed::Drag(Box::new(drag)),
                Err(why) => Pressed::Refused(why),
            });
        }
        if let Some(drag) = self.room_press(&pointer, under)? {
            return Ok(Pressed::Drag(Box::new(ToolDrag::new(Kind::Room(Box::new(drag)), pointer, before))));
        }
        if self.session.view_tool == ViewTool::Spot {
            self.add_spot(&pointer)?;
            return Ok(Pressed::Done);
        }
        if self.session.view_tool.is_picking()
            && let Some(drag) = self.trace_press(&pointer)
        {
            return Ok(Pressed::Drag(Box::new(ToolDrag::new(Kind::Trace(Box::new(drag)), pointer, before))));
        }
        let film = self.traced_film();
        let kind = match self.session.view_tool {
            ViewTool::Select => match self.handle_press(&pointer) {
                Some(handle) => Some(handle),
                None if self.reflection_press(&pointer) => return Ok(Pressed::Done),
                None => self.press_on_shape(&pointer, under).map(Kind::Direct),
            },
            ViewTool::Direct => self.direct_press(&pointer, under)?.map(Kind::Direct),
            ViewTool::Pen => self.pen_press(&pointer)?,
            tool if tool.is_form() => Some(Kind::Form(self.form_press(&pointer))),
            _ => None,
        };
        Ok(match kind {
            Some(kind) => Pressed::Drag(Box::new(ToolDrag::new(kind, pointer, before))),
            // Beside what is drawn on a track is its film. That one stays where it is while he works on the track.
            None if film.is_some() && self.session.view_tool.is_picking() && under.is_none_or(|l| Some(l) == film) => {
                self.pick_shapes([]);
                Pressed::Done
            }
            None if self.session != before || self.session.view_tool == ViewTool::Pen => Pressed::Done,
            None => Pressed::Nothing,
        })
    }
}

impl App {
    /// What the arrow takes hold of before anything else: the handles of what is picked.
    fn handle_press(&self, pointer: &Pointer) -> Option<Kind> {
        let range = self.range_under(pointer).and_then(|which| self.range_press(which));
        let lamp = || self.lamp_press(pointer).map(|lamp| Kind::Lamp(Box::new(lamp)));
        let centre = || self.centre_press(pointer).map(|centre| Kind::Lamp(Box::new(centre)));
        let edge = || self.edge_press(pointer).map(Kind::Edge);
        range.map(|range| Kind::Range(Box::new(range))).or_else(lamp).or_else(centre).or_else(edge)
    }
}

impl ToolDrag {
    fn new(kind: Kind, from: Pointer, before: Session) -> Self {
        Self { kind, from, moved: false, guides: Vec::new(), before }
    }

    /// `trail` = where the pointer has been since last time, the last one is where it is now. Only the brush needs all.
    pub fn moved_along(&mut self, app: &mut App, trail: &[Pointer]) -> Result<(), EditError> {
        match (&mut self.kind, trail.last()) {
            (Kind::Brush(drag), Some(_)) => {
                drag.moved(app, &self.from, trail)?;
                app.session.at_work = drag.layer();
                Ok(())
            }
            (Kind::Cutout(drag), Some(_)) => {
                drag.moved(trail);
                Ok(())
            }
            (_, Some(last)) => self.moved(app, *last),
            (_, None) => Ok(()),
        }
    }

    pub fn moved(&mut self, app: &mut App, to: Pointer) -> Result<(), EditError> {
        if !self.moved && to.distance(self.from.at) < DRAG_FROM {
            return Ok(());
        }
        self.moved = true;
        self.guides.clear();
        match &mut self.kind {
            Kind::Direct(drag) => drag.moved(app, &self.from, &to, &mut self.guides),
            Kind::Pen(drag) => drag.moved(app, &to),
            Kind::Form(drag) => {
                drag.moved(app, &to, &mut self.guides);
                Ok(())
            }
            Kind::Brush(drag) => drag.moved(app, &self.from, &[to]),
            Kind::Cutout(drag) => {
                drag.moved(&[to]);
                Ok(())
            }
            Kind::Mark(drag) => {
                drag.moved(app, &to);
                Ok(())
            }
            Kind::Text(drag) => {
                drag.moved(&to);
                Ok(())
            }
            Kind::Box(drag) => drag.moved(app, &to),
            Kind::Range(drag) => drag.moved(app, &to),
            Kind::Lamp(drag) => drag.moved(app, &self.from, &to),
            Kind::Trace(drag) => drag.moved(app, &to),
            Kind::Edge(drag) => drag.moved(app, &self.from, &to),
            Kind::Room(drag) => drag.moved(app, &to),
        }
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        match self.kind {
            Kind::Direct(drag) => drag.end(app, self.moved),
            Kind::Pen(_) => app.store.end_drag(),
            Kind::Box(_) | Kind::Range(_) | Kind::Lamp(_) | Kind::Edge(_) if app.store.is_dragging() => {
                app.store.end_drag()
            }
            Kind::Mark(_) | Kind::Box(_) | Kind::Range(_) | Kind::Lamp(_) | Kind::Edge(_) => Ok(()),
            Kind::Text(drag) => drag.end(app),
            Kind::Trace(drag) => drag.end(app),
            Kind::Room(drag) => drag.end(app),
            Kind::Form(drag) => drag.end(app),
            Kind::Cutout(drag) => drag.end(app),
            Kind::Brush(drag) => {
                app.session.at_work = None;
                drag.end(app)
            }
        }
    }

    /// As if the button never went down.
    pub fn cancel(self, app: &mut App) {
        if app.store.is_dragging() {
            _ = app.store.cancel_drag();
        }
        app.session = self.before;
    }

    pub fn view(&self) -> DragView {
        let mut view = match &self.kind {
            Kind::Direct(drag) => drag.view(),
            Kind::Pen(_) | Kind::Brush(_) | Kind::Mark(_) | Kind::Box(_) => DragView::default(),
            Kind::Range(_) | Kind::Lamp(_) | Kind::Trace(_) | Kind::Edge(_) => DragView::default(),
            Kind::Room(drag) => DragView { box_: drag.area(), ..DragView::default() },
            Kind::Cutout(drag) => DragView { hint: Some(drag.line().clone()), ..DragView::default() },
            Kind::Text(drag) => drag.view(),
            Kind::Form(drag) => drag.view(),
        };
        view.guides.clone_from(&self.guides);
        view
    }
}
