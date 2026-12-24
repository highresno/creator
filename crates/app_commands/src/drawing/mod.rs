//! What the drawing tools of the viewer do to the project, without a window: the panel tells where the pointer is, and
//! draws what is here. Shapes and masks go through the same functions.

mod direct;
mod feather;
mod forms;
mod holder;
mod make;
mod pen;
mod snap;

pub use direct::{GradientLine, Under};
pub use holder::{MASK, ToolShape};
pub use make::{Landed, Target};
pub(crate) use make::{add_mask_on, can_be_masked, is_outline, use_mask};
pub use snap::GuideLine;

use crate::{App, Session, ViewTool};
use app_geom::Point;
use app_project::{EditError, LayerId};
use direct::DirectDrag;
use forms::FormDrag;
use kurbo::BezPath;
use pen::PenDrag;

/// How close the pointer must be to a point, a side or a line, in pixels on the screen.
const POINT_REACH: f64 = 8.0;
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
    fn distance(&self, [x, y]: Point) -> f64 {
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
}

/// What a drag shows that is not in the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DragView {
    /// The box he picks points with, from corner to corner in the comp.
    pub box_: Option<[Point; 2]>,
    /// The line of what he will get, in the comp.
    pub outline: Option<BezPath>,
    pub guides: Vec<GuideLine>,
}

/// What a press did.
pub enum Pressed {
    Drag(Box<ToolDrag>),
    /// It is done; nothing follows the pointer.
    Done,
    /// Not on anything the tool works with.
    Nothing,
}

impl App {
    /// The button goes down with a drawing tool. `under` = the layer there.
    pub fn tool_press(&mut self, pointer: Pointer, under: Option<LayerId>) -> Result<Pressed, EditError> {
        let before = self.session.clone();
        let kind = match self.session.view_tool {
            ViewTool::Select => self.press_on_shape(&pointer).map(Kind::Direct),
            ViewTool::Direct => self.direct_press(&pointer, under)?.map(Kind::Direct),
            ViewTool::Pen => self.pen_press(&pointer)?.map(Kind::Pen),
            tool if tool.is_form() => Some(Kind::Form(self.form_press(&pointer))),
            _ => None,
        };
        let drag =
            |kind| Box::new(ToolDrag { kind, from: pointer, moved: false, guides: Vec::new(), before: before.clone() });
        Ok(match kind {
            Some(kind) => Pressed::Drag(drag(kind)),
            None if self.session != before || self.session.view_tool == ViewTool::Pen => Pressed::Done,
            None => Pressed::Nothing,
        })
    }
}

impl ToolDrag {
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
        }
    }

    pub fn end(self, app: &mut App) -> Result<(), EditError> {
        match self.kind {
            Kind::Direct(drag) => drag.end(app, self.moved),
            Kind::Pen(_) => app.store.end_drag(),
            Kind::Form(drag) => drag.end(app),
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
            Kind::Pen(_) => DragView::default(),
            Kind::Form(drag) => drag.view(),
        };
        view.guides.clone_from(&self.guides);
        view
    }
}
