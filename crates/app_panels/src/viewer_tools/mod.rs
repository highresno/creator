//! Drawing in the viewer. What the tools do is in `app_commands` (`tool_press` and what it gives); here the pointer and
//! the keys are read and everything is shown.

mod brush;
mod overlay;
mod room;
pub mod trace;
mod typing;

pub use trace::{Reference, TraceBar};

use crate::viewer::stage::Stage;
use app_commands::{App, DragView, Edges, Pointer, Pressed, ToolDrag, Under, ViewTool};
use app_project::{EditError, LayerId};
use app_ui_kit::menu::Row;
use app_ui_kit::{Desk, Id, Pos2, Response, Ui, keys, menu, pointer, tokens};
use brush::BrushTool;
use overlay::Overlay;
use typing::TypingTool;

#[derive(Default)]
pub struct Tools {
    drag: Option<Box<ToolDrag>>,
    brush: BrushTool,
    typing: TypingTool,
}

impl Tools {
    /// The handles of the layer are away: the pointer draws.
    pub fn is_quiet(app: &App) -> bool {
        app.session.view_tool != ViewTool::Select
    }

    /// Direct selection would take hold of a point, a side or a handle here.
    pub fn is_on_point(ui: &Ui, app: &App, stage: &Stage, at: Pos2) -> bool {
        app.session.view_tool == ViewTool::Direct
            && app.under_direct(&on_comp(ui, stage, at)).is_some_and(|under| !matches!(under, Under::Shape(_)))
    }

    /// Something the effect he has picked shows in the picture is here.
    pub fn is_on_effect(ui: &Ui, app: &App, stage: &Stage, at: Pos2) -> bool {
        app.is_on_effect(&on_comp(ui, stage, at))
    }

    /// Something goes on until the button is let go; nothing else may use the pointer.
    pub fn is_busy(&self) -> bool {
        self.drag.is_some() || self.brush.is_busy()
    }

    /// `under` = the layer there. `true` = this used the pointer now.
    pub fn use_pointer(
        &mut self,
        ui: &Ui,
        desk: &mut Desk,
        stage: &Stage,
        response: &Response,
        under: Option<LayerId>,
    ) -> bool {
        if self.drag.is_none() && self.brush.use_pointer(ui, desk, stage, response) {
            return true;
        }
        let mut taken = self.drag.is_some();
        if let (None, Some(at)) = (&self.drag, pointer::pressed(response)) {
            match self.press(ui, &mut desk.app, stage, at, under) {
                Ok(Pressed::Drag(drag)) => (self.drag, taken) = (Some(drag), true),
                Ok(Pressed::Done) => taken = true,
                Ok(Pressed::Refused(why)) => {
                    desk.refuse(&why);
                    taken = true;
                }
                Ok(Pressed::Nothing) => {}
                Err(why) => desk.check(Err(why)),
            }
        }
        let done = self.go_on(ui, &mut desk.app, stage);
        desk.check(done);
        let twice = desk.app.session.view_tool == ViewTool::Direct && response.double_clicked();
        if let Some(at) = response.interact_pointer_pos().filter(|_| twice) {
            let done = desk.app.direct_twice(&on_comp(ui, stage, at));
            desk.check(done);
        }
        self.keys(ui, desk, response);
        if !self.is_busy() {
            TypingTool::cursor(ui, &desk.app, stage, response, under);
        }
        taken | self.menu(ui, desk, stage, response)
    }

    fn press(
        &mut self,
        ui: &Ui,
        app: &mut App,
        stage: &Stage,
        at: Pos2,
        under: Option<LayerId>,
    ) -> Result<Pressed, EditError> {
        let (clicks, pointer) = (self.typing.count(ui, at), on_comp(ui, stage, at));
        let tool = app.session.view_tool;
        if tool == ViewTool::Text || app.typing().is_some() || (tool == ViewTool::Select && clicks == 2) {
            let pressed = app.text_press(pointer, under, clicks)?;
            if !matches!(pressed, Pressed::Nothing) {
                return Ok(pressed);
            }
        }
        app.tool_press(pointer, under)
    }

    /// What he types, before the viewer looks at the keys or the pointer.
    pub fn type_keys(&mut self, ui: &Ui, desk: &mut Desk) {
        let is_busy = self.is_busy();
        if !(is_busy && desk.app.store.is_dragging()) {
            self.typing.keys(ui, desk);
        }
        if is_busy {
            // The button is down: no command runs.
            keys::hold(ui.ctx());
        }
    }

    /// He takes hold of an edge of the box of a text.
    pub fn pull_box(&mut self, ui: &Ui, app: &App, stage: &Stage, at: Pos2, edges: Edges) {
        self.drag = app.pull_text_box(on_comp(ui, stage, at), edges).map(Box::new);
    }

    fn go_on(&mut self, ui: &Ui, app: &mut App, stage: &Stage) -> Result<(), EditError> {
        let Some(mut drag) = self.drag.take() else { return Ok(()) };
        if keys::cancelled(ui.ctx()) {
            keys::lets_go(ui.ctx());
            drag.cancel(app);
            return Ok(());
        }
        let mut trail: Vec<_> = pointer::trail(ui);
        if trail.is_empty() {
            trail.extend(ui.ctx().pointer_latest_pos().map(|at| (at, pointer::pressure(ui))));
        }
        let trail: Vec<_> =
            trail.into_iter().map(|(at, pressure)| Pointer { pressure, ..on_comp(ui, stage, at) }).collect();
        if let Err(why) = drag.moved_along(app, &trail) {
            drag.cancel(app);
            return Err(why);
        }
        if ui.input(|i| i.pointer.primary_down()) {
            self.drag = Some(drag);
            return Ok(());
        }
        drag.end(app)
    }

    /// Enter and Esc end the line of the pen; Esc on its own goes back to Selection.
    fn keys(&mut self, ui: &Ui, desk: &mut Desk, response: &Response) {
        if menu::any_open(ui.ctx()) {
            return;
        }
        let app = &mut desk.app;
        if app.session.view_tool != ViewTool::Pen && app.session.growing.is_some() {
            end_pen(desk);
        } else if app.session.growing.is_some() && app.growing().is_none() {
            // He has picked something else since.
            app.session.growing = None;
        } else if app.growing().is_some() {
            if keys::line_is_done(ui.ctx()) {
                end_pen(desk);
            }
        } else if self.drag.is_none() && Self::is_quiet(app) && response.contains_pointer() && keys::lets_go(ui.ctx()) {
            app.session.view_tool = ViewTool::Select;
        }
    }

    fn menu(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) -> bool {
        let Some(at) = keys::menu_wanted(response).filter(|_| self.drag.is_none()) else { return false };
        if desk.app.growing().is_some() {
            end_pen(desk);
            return true;
        }
        if desk.app.session.view_tool == ViewTool::Text {
            desk.app.session.view_tool = ViewTool::Select;
            return true;
        }
        if desk.app.points_at_room(&on_comp(ui, stage, at)) {
            room::open_menu(ui, at);
            return true;
        }
        // With the arrow in hand a layer is what he points at.
        if desk.app.session.view_tool == ViewTool::Select {
            return false;
        }
        let found = open_on(&mut desk.app, &on_comp(ui, stage, at));
        if found {
            menu::open(ui.ctx(), shape_menu(), at, tokens::MENU_MIN_WIDTH);
        }
        found
    }

    /// The lines of picked shapes, when the handles around them are to be seen and not the points in them.
    pub fn draw_under_handles(ui: &Ui, app: &App, stage: &Stage) {
        if !Self::is_quiet(app) {
            Overlay { painter: &ui.painter().with_clip_rect(stage.open), stage: *stage }.shapes(app);
        }
    }

    /// Everything of the tools that lies over the picture.
    pub fn draw(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) {
        let overlay = Overlay { painter: &ui.painter().with_clip_rect(stage.open), stage: *stage };
        if Self::is_quiet(&desk.app) {
            overlay.shapes(&desk.app);
        }
        if let Some(at) = response.hover_pos().filter(|_| self.drag.is_none()) {
            overlay.next_side(&desk.app, &on_comp(ui, stage, at));
        }
        overlay.room(&desk.app);
        overlay.ranges(&desk.app);
        let rests = response.hover_pos().filter(|_| self.drag.is_none() && !ui.input(|i| i.pointer.any_down()));
        overlay.flare(&desk.app, rests.map(|at| on_comp(ui, stage, at)).as_ref());
        overlay.framing(&desk.app);
        self.typing.draw(ui, &desk.app, &overlay);
        overlay.hints(&desk.app);
        self.brush.draw(ui, desk, stage, response);
        overlay.drag(&self.drag.as_ref().map_or_else(DragView::default, |d| d.view()));
        room::show_menu(ui, desk);
        menu::show(ui.ctx(), shape_menu(), |menu| {
            let on_point = !desk.app.session.points.is_empty();
            for row in if on_point { POINT_MENU } else { SHAPE_MENU } {
                match *row {
                    "" => menu.line(),
                    // Only the way that would change something.
                    "shape.make_smooth" | "shape.make_corner" if desk.why_not(row).is_some() => {}
                    row => {
                        let danger = matches!(row, "shape.delete" | "shape.delete_points");
                        menu.command_row(desk, row, &Row { danger, ..Row::default() });
                    }
                }
            }
        });
    }
}

fn end_pen(desk: &mut Desk) {
    let done = desk.app.end_pen().map(|_| ());
    desk.check(done);
}

fn shape_menu() -> Id {
    Id::unique("shape_menu")
}

/// An empty one is a line between.
const POINT_MENU: &[&str] = &["shape.make_smooth", "shape.make_corner", "shape.delete_points"];
const SHAPE_MENU: &[&str] = &[
    "shape.trim",
    "shape.repeat",
    "shape.offset",
    "",
    "shape.to_path",
    "shape.close",
    "shape.reverse",
    "",
    "effect_name.rename",
    "shape.duplicate",
    "shape.move_up",
    "shape.move_down",
    "",
    "shape.delete",
];

/// Picks what the menu is about. `false` = there is no shape here.
fn open_on(app: &mut App, pointer: &Pointer) -> bool {
    let direct = app.session.view_tool == ViewTool::Direct;
    let found = if direct { app.under_direct(pointer) } else { app.shape_under(pointer).map(Under::Shape) };
    let (shape, point) = match found {
        Some(Under::Point { shape, at, .. }) => (shape.id(), Some(at)),
        Some(Under::Side { shape, .. }) => (shape.id(), None),
        Some(Under::Shape(shape) | Under::GradientEnd { shape, .. }) => (shape, None),
        None => return false,
    };
    if !app.session.parts.contains(&shape) {
        app.pick_shapes([shape]);
    }
    match point {
        Some(at) if app.session.points.get(&shape).is_some_and(|p| p.contains(&at)) => {}
        Some(at) => app.session.points = [(shape, [at].into())].into(),
        None => app.session.points.clear(),
    }
    true
}

fn on_comp(ui: &Ui, stage: &Stage, at: Pos2) -> Pointer {
    let (pixel, pressure) = (1.0 / stage.zoom, pointer::pressure(ui));
    Pointer { at: stage.to_comp(at), pixel, pressure, held: keys::held_keys(ui.ctx()) }
}
