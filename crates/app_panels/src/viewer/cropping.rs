//! The frame of the Crop node he has picked in Render, over the comp: the rest is dimmed, and it is moved by the pointer.

use super::lines::{Line, box_points};
use super::stage::Stage;
use super::{guides, snap};
use app_commands::App;
use app_geom::Point;
use app_project::Axis;
use app_project::graph::Framing;
use app_ui_kit::{Desk, Id, Pos2, Rect, Response, Ui, keys, menu, pointer, tokens};

/// It is on its way.
struct Dragged {
    /// As it was when he took hold.
    seen: Framing,
    from: Pos2,
    has_moved: bool,
}

#[derive(Default)]
pub struct Cropping {
    dragged: Option<Dragged>,
    /// Lines it has caught on.
    caught: Vec<(Axis, f64)>,
}

/// What a press on the frame came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// It is for what lies under.
    No,
    Yes,
    /// He let go again without moving it: a click on what lies under.
    Click,
}

/// It lies on the picture of the comp, so never in space seen from outside.
pub fn seen(app: &App) -> Option<Framing> {
    app.crop_seen().filter(|_| app.free_view().is_none() && !app.session.view.clean)
}

fn on_screen(stage: &Stage, [l, t, r, b]: [f64; 4]) -> Rect {
    let at = |point: Point| stage.sharp(stage.to_screen(point));
    Rect::from_min_max(at([l, t]), at([r, b]))
}

impl Cropping {
    pub fn is_busy(&self) -> bool {
        self.dragged.is_some()
    }

    /// `true` = there was a drag to let go of.
    pub fn let_go(&mut self) -> bool {
        self.caught.clear();
        self.dragged.take().is_some()
    }

    pub fn use_pointer(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) -> Taken {
        if self.dragged.is_some() {
            return self.drag(ui, desk, stage);
        }
        let Some(seen) = seen(&desk.app) else { return Taken::No };
        let inside = |at: &Pos2| stage.open.contains(*at) && on_screen(stage, seen.frame).contains(*at);
        let Some(at) = response.hover_pos().filter(inside) else { return Taken::No };
        if let Some(at) = keys::menu_wanted(response) {
            menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
            return Taken::Yes;
        }
        let [x, y, ..] = seen.frame;
        if !desk.app.may_move_crop(&seen) || seen.share_at([x, y]).is_none() {
            return Taken::No;
        }
        if pointer::pressed(response).is_some() {
            let begun = desk.app.store.begin_drag("render.move_frame", desk.app.place());
            if begun.is_ok() {
                self.dragged = Some(Dragged { seen, from: at, has_moved: false });
            }
            desk.check(begun);
        }
        Taken::Yes
    }

    fn drag(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage) -> Taken {
        let Some(mut dragged) = self.dragged.take() else { return Taken::No };
        self.caught.clear();
        let ctx = ui.ctx();
        if keys::cancelled(ctx) {
            let done = desk.app.store.cancel_drag();
            desk.check(done);
            return Taken::Yes;
        }
        if let Some(at) = ctx.pointer_latest_pos() {
            dragged.has_moved |= at.distance(dragged.from) >= tokens::DRAG_STARTS;
            if dragged.has_moved {
                let corner = self.corner(ui, &desk.app, stage, &dragged, at);
                let done = desk.app.move_crop(&dragged.seen, corner);
                desk.check(done);
            }
        }
        let has_moved = dragged.has_moved;
        if ctx.input(|i| i.pointer.primary_down()) {
            self.dragged = Some(dragged);
            return Taken::Yes;
        }
        self.caught.clear();
        let done = if has_moved { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
        desk.check(done);
        if has_moved { Taken::Yes } else { Taken::Click }
    }

    /// Where its left and top corner goes: only one way with Shift, and with Ctrl it catches on lines and edges.
    fn corner(&mut self, ui: &Ui, app: &App, stage: &Stage, dragged: &Dragged, at: Pos2) -> Point {
        let ([x0, y0], [x1, y1]) = (stage.to_comp(dragged.from), stage.to_comp(at));
        let mut by = [x1 - x0, y1 - y0];
        if keys::straight(ui.ctx()) {
            by = if by[0].abs() >= by[1].abs() { [by[0], 0.0] } else { [0.0, by[1]] };
        }
        let [l, t, r, b] = dragged.seen.frame;
        let (from, to) = ([l, t], [r, b]);

        Axis::BOTH.map(|axis| {
            let (from, to, by) = (axis.of(from), axis.of(to), axis.of(by));
            let points = [from, f64::midpoint(from, to), to].map(|n| n + by);
            let places = if keys::in_steps(ui.ctx()) { snap::places(app, axis, &[], None) } else { Vec::new() };
            let near = snap::nearest(&places, &points, snap::REACH / stage.zoom);
            self.caught.extend(near.map(|(_, place)| (axis, place)));
            from + by + near.map_or(0.0, |(more, _)| more)
        })
    }

    pub fn show(&self, ui: &Ui, desk: &mut Desk, stage: &Stage) {
        menu::show(ui.ctx(), menu_id(), |m| m.command(desk, "render.share_frame"));
        let Some(seen) = seen(&desk.app) else { return };
        let rect = on_screen(stage, seen.frame);
        let whole = on_screen(stage, seen.picture).intersect(stage.open);
        guides::dim(&ui.painter().with_clip_rect(whole), rect, 1.0);
        let painter = ui.painter().with_clip_rect(stage.open);
        Line::new(1.0, tokens::accent()).closed(&painter, &box_points(rect));
        super::rulers::caught(&painter, stage, &self.caught);
    }
}

fn menu_id() -> Id {
    Id::unique("crop_frame_menu")
}
