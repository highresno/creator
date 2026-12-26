//! The picture of the comp, moved around freely on an endless board, with handles, rulers and guides over it.

mod arrows;
mod cropping;
mod film;
mod gizmo;
mod guides;
pub(crate) mod lines;
mod menus;
mod path;
mod rulers;
mod snap;
pub(crate) mod stage;
mod transform;

use crate::shell::{ShownPictures, WantedPicture};
use crate::viewer_tools::{Reference, Tools, TraceBar, trace};
use crate::{comp_menus, media_drop};
use app_commands::holding::Held;
use app_commands::places::{Bounds, around};
use app_commands::{App, Operation, ViewRequest, ViewTool, Zoom};
use app_geom::space::Spot;
use app_geom::{Mat3, Point};
use app_project::{Comp, CompId, LayerId, LayerKind, Thing};
use app_ui_kit::buttons::{Button, Look, command_button, text_tile, tip_of_command};
use app_ui_kit::paint::{checker, frame, standing_line, text, width};
use app_ui_kit::panel::small_button;
use app_ui_kit::pointer::{self, Moved, moved};
use app_ui_kit::round;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align2, Desk, Id, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, cursors, keys, menu, picker, pie,
    pos2, rename, vec2,
};
use app_ui_kit::{carry, icons};
use cropping::{Cropping, Taken};
use film::Film;
use gizmo::Gizmo;
use path::Path;
use rulers::Rulers;
use stage::{Camera, Stage};
use std::collections::HashMap;
use transform::{Action, Helds, Kind};

/// How near a thin line is near enough, in points on the screen.
const REACH: f64 = 4.0;
/// The middle button: so many degrees for each point it is dragged.
const WALK: f32 = 0.35;
/// Room for the arrows around what is framed in space, as a part of it.
const ROOM: f64 = 0.06;
/// Up to so many pixels on the screen for each of the comp the picture is smooth. Nearer, each pixel has its edges. A hair
/// more than 4, so 400 % is smooth.
const SMOOTH_TO: f64 = 4.001;
/// The picture of space is asked for in whole tiles of this many texels, so a small pan needs no new one.
const TILE: f64 = 64.0;
/// Between the edge of the viewer and what stands in its corners.
const AROUND: f32 = 16.0;

#[derive(Default)]
pub struct Viewer {
    camera: Camera,
    /// What it looks at, and how he left the others.
    sight: Option<Sight>,
    others: HashMap<Sight, Camera>,
    /// He came to this for the first time, so all of it is to be framed.
    is_new: bool,
    /// What he walks around now.
    walk: Option<Spot>,
    /// Where everything is in the picture that is drawn now. `None` while the viewer is not seen.
    stage: Option<Stage>,
    /// It is seen, also when it has no comp to show.
    is_seen: bool,
    action: Option<Action>,
    /// The press that ended something is not a click on what is under it.
    spent: bool,
    rulers: Rulers,
    cropping: Cropping,
    film: Film,
    path: Path,
    tools: Tools,
    trace_bar: TraceBar,
    reference: Reference,
    /// How the comp lies while a surface in it is held still.
    held: Option<Mat3>,
}

/// A comp, and whether space is seen from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Sight {
    comp: CompId,
    is_free: bool,
}

/// The tool he holds, by the pointer.
fn show_tool(ui: &Ui, desk: &Desk, board: &Response) {
    if board.contains_pointer() {
        cursors::tool_box(ui.ctx(), &icons::of_command(desk.app.session.view_tool.command()));
    }
}

/// With nothing open, what he begins to draw makes the comp it lands in.
fn draw_in_new_comp(ui: &Ui, desk: &mut Desk, board: &Response) {
    if desk.app.session.view_tool == ViewTool::Select {
        return;
    }
    show_tool(ui, desk, board);
    if board.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
        desk.run("comp.new");
    }
}

/// The handles of what is picked are there. The frame of a crop has their place while he works with it.
fn has_gizmo(app: &App, held: &Held) -> bool {
    app.has_handles() && is_seen(app, held) && cropping::seen(app).is_none()
}

/// A click on a handle, without a drag, is for another layer that is under it.
fn pick_under_handle(ctx: &app_ui_kit::Context, desk: &mut Desk, stage: &Stage, action: &Action) -> bool {
    let from = stage.to_screen(action.from);
    let is_click = round::place(ctx).is_some_and(|at| at.distance(from) < tokens::GRAB);
    let under = layer_under(&desk.app, stage, from).filter(|l| is_click && !desk.app.session.picked.contains(l));
    let Some(layer) = under else { return false };
    let done = desk.app.store.cancel_drag();
    desk.check(done);
    desk.app.pick_one(Some(layer), keys::adds_to_pick(ctx));
    true
}

impl Viewer {
    pub fn wanted(&self, app: &App) -> WantedPicture {
        let zoom = f64::from(self.camera.zoom());
        let divide = halved(zoom);
        let area = |stage: Stage| {
            let ([l, t], [r, b]) = (stage.to_comp(stage.body.min), stage.to_comp(stage.body.max));
            let tile = TILE * f64::from(divide);
            let (from, to) = (|n: f64| (n / tile).floor() * tile, |n: f64| (n / tile).ceil() * tile);
            [from(l), from(t), to(r), to(b)]
        };
        let film = self.film.zoom().map(halved);
        WantedPicture { divide, has_edges: zoom > SMOOTH_TO, free: app.free_view().zip(self.stage.map(area)), film }
    }

    /// 1 = a pixel on the screen for every pixel of the comp.
    pub fn zoom(&self) -> f32 {
        self.camera.zoom()
    }

    pub fn seen_at(&self, at: Point) -> Option<Pos2> {
        self.stage.map(|stage| stage.to_screen(at))
    }

    /// Before the panels are drawn.
    pub fn begin(&mut self) {
        self.stage = None;
        self.is_seen = false;
        self.film.begin();
    }

    /// After them. What goes on ends when the viewer is no longer there to go on with it.
    pub fn end(&mut self, desk: &mut Desk) {
        self.film.end(&mut desk.app.session.view.camera_picture);
        if !self.is_seen && desk.app.typing().is_some() {
            let done = desk.app.leave_typing();
            desk.check(done);
        }
        if self.stage.is_none() && (self.action.take().is_some() | self.rulers.let_go() | self.cropping.let_go()) {
            let done = desk.app.store.cancel_drag();
            desk.check(done);
        }
    }

    /// Each comp is looked at in its own way, and its space from outside in another.
    fn look_at(&mut self, app: &App, comp: CompId) {
        let sight = Sight { comp, is_free: app.free_view().is_some() };
        if self.sight == Some(sight) {
            return;
        }
        let known = self.others.remove(&sight);
        self.is_new = sight.is_free && known.is_none();
        // It glides from here to all of it.
        let new = known.unwrap_or(if self.is_new { self.camera } else { Camera::default() });
        let old = std::mem::replace(&mut self.camera, new);
        self.others.extend(self.sight.replace(sight).map(|s| (s, old)));
    }

    pub fn head(&mut self, ui: &mut Ui, desk: &mut Desk, head: Rect) {
        let Some(comp) = desk.app.comp().cloned() else { return };
        let tool = desk.app.session.view_tool.command();
        tool_button(ui, desk, small_button(head, head.left()), tool, pie_id());
        let middle = pos2(head.left() + 39.0, head.center().y + 0.5);
        let after = comp_name(ui, desk, comp.id, head.with_min_x(middle.x));
        let [w, h] = comp.size;
        let facts =
            format!("{w} \u{d7} {h} \u{b7} {} {}", app_labels::media::rate(comp.fps), app_labels::text("viewer.fps"));
        let at = pos2(after.right() + tokens::SPACE_2, middle.y + 1.0);
        text(ui.painter(), at, Align2::LEFT_CENTER, facts, Type::NumberSmall, tokens::TEXT_MUTED);
        let right = small_button(head, head.right() - tokens::SPACE_1 - tokens::CONTROL_SMALL);
        guides::button(ui, desk, right);
        let button = Button::new("rulers").on(desk.app.session.view.rulers);
        let left = right.translate(vec2(-tokens::CONTROL_SMALL - 2.0, 0.0));
        command_button(ui, desk, button, "view.rulers", left);
        let mut left = left;
        if desk.app.has_space() {
            left = left.translate(vec2(-tokens::CONTROL_SMALL - 2.0, 0.0));
            let icon = icons::of_command("view.free_3d");
            let button = Button::new(&icon).on(desk.app.free_view().is_some());
            command_button(ui, desk, button, "view.free_3d", left);
        }
        if desk.app.free_view().is_some() {
            left = left.translate(vec2(-tokens::CONTROL_SMALL - 2.0, 0.0));
            let icon = icons::of_command("view.camera_picture");
            let button = Button::new(&icon).on(desk.app.session.view.camera_picture.is_on);
            command_button(ui, desk, button, "view.camera_picture", left);
        }
        menus::color_view_button(ui, desk, left.left_center() - vec2(tokens::SPACE_1, 0.0));
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect, pictures: ShownPictures) {
        let response = ui.interact(body, ui.scope_id().with("board"), Sense::click_and_drag());
        ui.painter().rect_filled(body, tokens::SQUARE, tokens::bg());
        self.is_seen = true;
        if desk.app.comp().is_none() {
            draw_in_new_comp(ui, desk, &response);
        }
        let Some(comp) = desk.app.comp().cloned() else { return media_drop::into_new_comp(ui, desk, body) };
        self.look_at(&desk.app, comp.id);
        let stage = self.navigate(ui, desk, body, &comp);
        // What he moves would run away from the pointer if the surface went along with it.
        if self.action.is_none() && !self.tools.is_busy() {
            self.held = desk.app.held_still();
        }
        let stage = stage.holding(self.held);
        if desk.app.session.view.dots {
            guides::dots(ui.painter(), &stage);
        }
        let sheet = stage.sheet(comp.size);
        let (clean, is_free) = (desk.app.session.view.clean, desk.app.free_view().is_some());
        // The comp lies straight on the screen.
        let is_flat = !is_free && stage.held.is_none();
        if is_flat {
            checker(ui.painter(), sheet);
        }
        let mut place = sheet;
        let picture = pictures.main;
        if let Some(picture) = picture.filter(|p| p.comp == comp.id) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if let Some([l, t, r, b]) = picture.area {
                place = Rect::from_min_max(stage.to_screen([l, t]), stage.to_screen([r, b]));
            }
            if stage.held.is_some() {
                ui.painter().add(stage.askew(picture.texture, comp.size));
            } else {
                ui.painter().image(picture.texture, place, whole, tokens::AS_IT_IS);
            }
        }
        let is_late = picture.is_some_and(|p| p.is_late);
        if is_flat {
            frame(ui.painter(), sheet.expand(tokens::HAIRLINE), tokens::SQUARE, tokens::BORDER_CONTROL);
            if desk.app.session.view.pixel_grid && !clean {
                guides::pixels(ui.painter(), &stage, sheet);
            }
        }
        self.tools.type_keys(ui, desk);
        let film_there = self.film.under_pointer(ui);
        desk.probe.is_beside = film_there.is_some();
        let straight =
            film_there.or_else(|| stage.as_if_straight(ui.ctx().pointer_latest_pos()?, sheet)).unwrap_or(place);
        let sampled = self.action.is_none() && picker::sample(ui, desk, straight);
        let sampled = sampled
            || (self.action.is_none()
                && film_there.is_none()
                && !is_free
                && app_ui_kit::use_tool(ui, desk, &response, |at| stage.to_comp(at)));
        let hot = if sampled { None } else { self.use_pointer(ui, desk, &stage, &response) };
        if Tools::is_quiet(&desk.app) {
            show_tool(ui, desk, &response);
        }
        if !clean {
            if is_flat {
                guides::draw(ui.painter(), &stage, &desk.app.session.view, comp.size);
            }
            self.cropping.show(ui, desk, &stage);
            Tools::draw_under_handles(ui, &desk.app, &stage);
            self.marks(ui, &desk.app, &stage, &response, hot);
            trace::draw(ui, &desk.app, &stage, &response);
            self.tools.draw(ui, desk, &stage, &response);
            if is_flat {
                self.rulers.show(ui, desk, &stage);
            }
            self.tiles(ui, desk, &stage, is_late);
            self.path.show(ui, desk, stage.open);
            let under_path = stage.open.with_min_y(stage.open.top() + self.path.height()).shrink(tokens::SPACE_2);
            self.trace_bar.show(ui, desk, under_path);
            let start = pos2(stage.open.left(), self.trace_bar.bottom(&stage));
            self.reference.show(ui, desk, start, self.tools.is_busy());
            if is_free {
                // Under the row of comps.
                let room = stage.open.shrink(AROUND);
                let room = room.with_min_y(room.top() + self.path.height());
                let film = pictures.film.filter(|p| p.comp == comp.id);
                let is_busy = self.action.is_some() || self.spent || sampled;
                self.spent |= self.film.show(ui, desk, room, film, is_busy);
            }
        }
        let effects = carry::assets(ui.ctx())
            .is_some_and(|a: std::sync::Arc<[std::sync::Arc<str>]>| !desk.app.for_layers(&a).is_empty());
        let at = ui.ctx().pointer_latest_pos().filter(|at| effects && stage.open.contains(*at));
        let under = at.and_then(|at| layer_under(&desk.app, &stage, at));
        // The layers the effect would go on.
        for layer in under.map(|l| desk.app.takes_effect(Some(l))).unwrap_or_default() {
            if let Some(outline) = desk.app.layer_outline(layer) {
                gizmo::outline(ui.painter(), &stage, &outline, tokens::accent(), true);
            }
        }
        media_drop::over_picture(ui, desk, body, under);
        menus::show(ui, desk);
        self.stage = Some(stage);
    }

    fn navigate(&mut self, ui: &Ui, desk: &mut Desk, body: Rect, comp: &Comp) -> Stage {
        let is_walking = self.walk(ui, desk, body);
        let view = &desk.app.session.view;
        let open = rulers::beside(
            body,
            view.rulers && !view.clean && view.trace.hold.is_none() && desk.app.free_view().is_none(),
        );
        let mut stage = self.camera.stage(ui.ctx(), body, open, comp.size);
        if std::mem::take(&mut self.is_new) {
            self.look(ui, &desk.app, &stage, Zoom::All, open.center());
            stage = self.camera.stage(ui.ctx(), body, open, comp.size);
        }
        if is_walking {
            return stage;
        }
        if let Some((times, at)) = pointer::zoomed_by_hand(ui, body) {
            self.camera.zoom_now(&stage, times, at);
            return self.camera.stage(ui.ctx(), body, open, comp.size);
        }
        if self.path.wheel(ui) {
            return stage;
        }
        match moved(ui, body) {
            // While he holds a point he looks at the close pictures of it, and turns their cross.
            Some(Moved::Zoom(times, _)) if self.tools.is_busy() && self.reference.is_seen() => {
                Reference::turn(desk, times > 1.0);
            }
            Some(Moved::Zoom(times, at)) => self.camera.zoom_by(ui.ctx(), &stage, times, at),
            Some(Moved::Pan(by)) => self.camera.pan(&stage, by),
            Some(Moved::Time(frames)) => step_time(desk, frames),
            None => return stage,
        }
        self.camera.stage(ui.ctx(), body, open, comp.size)
    }

    /// Out of the picture of the camera, to where the camera stands. Everything stays where he sees it.
    fn step_outside(&mut self, desk: &mut Desk, comp: CompId) {
        if desk.app.free_view().is_some() {
            return;
        }
        desk.app.look_freely(true);
        let mut there = self.camera;
        there.fits = false;
        self.others.insert(Sight { comp, is_free: true }, there);
        self.look_at(&desk.app, comp);
    }

    /// Around what is picked in space, else around everything there. Only when he looks at space from outside: the mouse
    /// alone never takes him out of the picture of the comp.
    fn walk(&mut self, ui: &Ui, desk: &mut Desk, body: Rect) -> bool {
        let is_open = self.action.is_none() && desk.app.free_view().is_some();
        let Some(by) = pointer::walked_by_hand(ui, body).filter(|_| is_open) else {
            self.walk = None;
            return false;
        };
        self.walk = self.walk.or_else(|| desk.app.orbit_middle());
        if let Some(around) = self.walk.filter(|_| by != vec2(0.0, 0.0)) {
            desk.app.orbit(around, [f64::from(by.x * WALK), f64::from(-by.y * WALK)]);
        }
        true
    }

    /// Only one thing gets the pointer: what is going on, then the rulers, then the handles, then the layers. Gives the
    /// handle under it.
    fn use_pointer(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) -> Option<Kind> {
        let spent = std::mem::replace(&mut self.spent, false);
        if self.action.is_some() {
            self.act(ui, desk, stage);
            return None;
        }
        if self.tools.is_busy() {
            self.tools.use_pointer(ui, desk, stage, response, None);
            return None;
        }
        if spent && ui.ctx().input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.spent = true;
            return None;
        }
        if let Some(at) = response.hover_pos() {
            desk.app.session.pointed.layer = layer_under(&desk.app, stage, at);
        }
        let clean = desk.app.session.view.clean;
        let held = desk.app.held().filter(|h| !clean && has_gizmo(&desk.app, h));
        let at = response.hover_pos().filter(|p| stage.open.contains(*p));
        let hot = held.as_ref().zip(at).and_then(|(h, at)| gizmo::under(stage, h, at, keys::evenly(ui.ctx())));
        // With Direct selection a point under the pointer is nearer than the box around it. So is what an effect shows.
        let on_point = |at: Pos2| {
            let app = &desk.app;
            Tools::is_quiet(app) && Tools::is_on_point(ui, app, stage, at) || Tools::is_on_effect(ui, app, stage, at)
        };
        let hot = hot.filter(|_| !at.is_some_and(on_point));
        let boxed = desk.app.text_box_to_pull();
        // While he types only the edges of a box are there.
        let hot = hot.filter(|h| desk.app.typing().is_none() || (boxed.is_some() && matches!(h, Kind::Scale(_))));
        let has_rulers = !clean && desk.app.free_view().is_none() && stage.held.is_none();
        if has_rulers && self.rulers.use_pointer(ui, desk, stage, response, hot.is_none()) {
            return None;
        }
        if !Tools::is_quiet(&desk.app) || self.cropping.is_busy() {
            match self.cropping.use_pointer(ui, desk, stage, response) {
                Taken::No => {}
                Taken::Yes => return None,
                Taken::Click => {
                    let hit = response.hover_pos().and_then(|at| layer_under(&desk.app, stage, at));
                    desk.app.pick_one(hit, keys::adds_to_pick(ui.ctx()));
                    self.spent = true;
                    return None;
                }
            }
        }
        // A shape inside the box of its layer is nearer than the box.
        let free = hot.is_none_or(|h| h == Kind::Move);
        if free && self.tools.use_pointer(ui, desk, stage, response, desk.app.session.pointed.layer) {
            self.spent = !self.tools.is_busy();
            return None;
        }
        let pressed = pointer::pressed(response);
        if let (Some(held), Some(kind), Some(at)) = (held, hot, at) {
            gizmo::cursor(ui.ctx(), stage, &held, kind, at);
            if let (Some(at), Kind::Scale(Some(handle)), true) = (pressed, kind, boxed == Some(held.layer)) {
                self.tools.pull_box(ui, &desk.app, stage, at, handle.edges());
                return None;
            }
            if pressed.is_some() {
                self.take_hold(desk, stage, (kind, held), false, round::beyond(ui.ctx(), at));
                return None;
            }
        } else if let Some(at) =
            response.interact_pointer_pos().filter(|_| response.clicked() && !Tools::is_quiet(&desk.app))
        {
            let hit = layer_under(&desk.app, stage, at);
            desk.app.pick_one(hit, keys::adds_to_pick(ui.ctx()));
            if let Some(layer) = hit.filter(|_| response.double_clicked()) {
                desk.app.enter(layer);
            }
        }
        menus::wanted(ui, desk, stage, response);
        hot
    }

    fn take_hold(&mut self, desk: &mut Desk, stage: &Stage, (kind, held): (Kind, Held), by_key: bool, at: Pos2) {
        // The anchor is that of the layer, also when the handles are on its shape.
        let held = desk.app.held_layers().filter(|_| kind == Kind::Anchor).unwrap_or(held);
        let action = Action::new(kind, by_key, held, stage.to_comp(at));
        // At once, so that every command waits until it is over.
        let begun = desk.app.store.begin_drag(action.step(), desk.app.place());
        if begun.is_ok() {
            self.action = Some(action);
        }
        desk.check(begun);
    }

    /// Goes on with what is moved, scaled or turned.
    fn act(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage) {
        let Some(mut action) = self.action.take() else { return };
        let ctx = ui.ctx();
        if action.by_key {
            pointer::shield(ctx, stage.body);
        }
        if keys::cancelled(ctx) {
            self.spent = true;
            let done = desk.app.store.cancel_drag();
            return desk.check(done);
        }
        let (before, mut over) = (action.step(), false);
        for key in keys::moving(ctx) {
            over |= action.key(key);
        }
        if action.step() != before {
            let done = desk.app.store.cancel_drag();
            desk.check(done);
        }
        // An anchor is put on a place he points at.
        let at = match action.kind {
            Kind::Anchor => ctx.pointer_latest_pos().map(|at| round::beyond(ctx, at)),
            _ => round::place(ctx),
        };
        if let Some(at) = at {
            let keys = Helds { straight: keys::straight(ctx), steps: keys::in_steps(ctx), evenly: keys::evenly(ctx) };
            let moving = desk.app.targets();
            let places = |axis| snap::places(&desk.app, axis, &moving, None);
            let change = action.change(stage.to_comp(at), keys, stage.zoom, places);
            let done = action.held.change(&mut desk.app, action.step(), change);
            desk.check(done);
            if let Some(held) = desk.app.held().filter(|_| !action.by_key) {
                gizmo::cursor(ctx, stage, &held, action.kind, at);
            }
        }
        let (pressed, down) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        over |= if action.by_key { pressed } else { !down };
        if over && !action.by_key && pick_under_handle(ctx, desk, stage, &action) {
            self.spent = true;
            return;
        }
        if over {
            self.spent = true;
            let done = desk.app.store.end_drag();
            desk.check(done);
        } else {
            self.action = Some(action);
        }
    }

    /// Everything about the layers that lies over the picture.
    fn marks(&self, ui: &Ui, app: &App, stage: &Stage, response: &Response, hot: Option<Kind>) {
        let is_anchor = self.action.as_ref().is_some_and(|a| a.kind == Kind::Anchor);
        let held = if is_anchor { app.held_layers() } else { app.held() };
        let (painter, held) = (ui.painter(), held.filter(|h| has_gizmo(app, h)));
        let is_bare = app.is_stroke_dragged();
        let held = held.filter(|_| !is_bare);
        let Some(comp) = app.comp() else { return };
        let lead = held.as_ref().filter(|h| h.has_box).map(|h| h.corners());
        let whole = comp.size.map(f64::from);
        let is_free = app.free_view().is_some();
        for layer in comp.layers().filter(|l| app.is_shown(l)) {
            let picked = app.session.picked.contains(&layer.id);
            let outline = if picked { app.picked_outline(layer.id) } else { app.layer_outline(layer.id) };
            let Some(outline) = outline.filter(|_| !(picked && is_bare)) else { continue };
            if picked && lead.is_none_or(|lead| lead[..] != outline) {
                gizmo::outline(painter, stage, &outline, tokens::accent(), false);
            } else if !picked && !is_free && is_outside(&outline, whole) {
                gizmo::outline(painter, stage, &outline, tokens::faded(tokens::TEXT_MUTED, tokens::FAR_OUT), true);
            }
        }
        for layer in comp.layers().filter(|l| l.kind == LayerKind::Empty && app.is_shown(l)) {
            let color = layer.color.as_deref().and_then(tokens::label).unwrap_or(tokens::accent());
            let wide = if app.session.picked.contains(&layer.id) { 2.0 } else { 1.0 };
            if let Some(at) = app.anchor_seen(layer) {
                gizmo::cross(painter, stage, at, Stroke::new(wide * tokens::HAIRLINE, color));
            }
        }
        let free = self.action.is_none() && !self.rulers.is_busy() && hot.is_none();
        let over = response.hover_pos().filter(|p| free && stage.open.contains(*p));
        let under = over.and_then(|at| layer_under(app, stage, at)).filter(|l| !app.session.picked.contains(l));
        if let Some(outline) = under.and_then(|l| app.layer_outline(l)) {
            gizmo::outline(painter, stage, &outline, tokens::TEXT_MUTED, false);
        }
        if is_free {
            from_outside(painter, app, stage, under);
        }
        let Some(held) = held else { return };
        if held.deep.is_some_and(|d| d.is_own) {
            // He looks through it, so the whole picture is what is picked.
            frame_wide(painter, stage.sheet(comp.size));
        }
        if app.typing().is_some() && app.text_box_to_pull().is_none() {
            return gizmo::outline(painter, stage, &held.corners(), tokens::accent(), false);
        }
        let gizmo = Gizmo { stage, held: &held, hot, action: self.action.as_ref() };
        gizmo.draw(painter);
        if let Some(action) = self.action.as_ref().filter(|a| a.kind == Kind::Move) {
            rulers::caught(painter, stage, &action.caught);
        }
        if let Some(numbers) = gizmo.numbers() {
            gizmo::beside_pointer(ui.ctx(), &numbers);
        }
    }

    fn tiles(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, is_late: bool) {
        let id = ui.scope_id();
        let corner = stage.open.left_bottom() + vec2(AROUND, -AROUND - tokens::TILE);
        let first = Rect::from_min_size(corner, vec2(tokens::TILE, tokens::TILE));
        let fit = Button::new("fit").look(Look::Tile).icon_size(tokens::ICON_LARGE);
        command_button(ui, desk, fit, "view.frame_comp", first);
        let one = Rect::from_min_size(pos2(first.right() + 4.0, first.top()), vec2(40.0, tokens::TILE));
        let tile = text_tile(ui, id.with("one"), one, app_labels::text("viewer.actual_size"));
        if tip_of_command(desk, tile, "view.actual_pixels").clicked() {
            self.camera.zoom_to(ui.ctx(), stage, 1.0, stage.open.center());
        }
        // The click that ends something does not press them.
        if self.action.is_some() || self.spent {
            ui.interact(first.union(one), id.with("nothing"), Sense::click());
        }
        let line = one.right() + tokens::SPACE_2;
        standing_line(ui.painter(), line, one.top() + 8.0, one.bottom() - 8.0, tokens::border());
        let percent = format!("{:.0}%", stage.zoom * f64::from(stage.pixels_per_point) * 100.0);
        let words = if self.camera.fits { app_labels::text("viewer.fit").to_owned() } else { percent };
        let at = pos2(line + 40.0, one.center().y);
        text(ui.painter(), at, Align2::CENTER_CENTER, words, Type::NumberThin, tokens::TEXT);
        if is_late {
            icons::icon(ui.painter(), "clock", at + vec2(48.0, 0.0), tokens::ICON, tokens::TEXT_MUTED);
        }
    }

    /// Does what a command asked for. `false` = it is not for the viewer.
    pub fn asked(&mut self, ui: &Ui, desk: &mut Desk, request: ViewRequest) -> bool {
        let Some(stage) = self.stage else { return false };
        let middle = stage.open.center();
        let pointer = ui.ctx().pointer_latest_pos();
        let at = pointer.filter(|p| stage.body.contains(*p)).unwrap_or(middle);
        match request {
            ViewRequest::Zoom(zoom) => self.look(ui, &desk.app, &stage, zoom, at),
            ViewRequest::Transform(operation) => {
                let kind = match operation {
                    Operation::Move => Kind::Move,
                    Operation::Scale => Kind::Scale(None),
                    Operation::Turn => Kind::Turn,
                };
                if let Some(held) = desk.app.held().filter(|_| self.action.is_none()) {
                    // From where the pointer is, also outside the viewer: it goes on from there.
                    let from = round::beyond(ui.ctx(), pointer.unwrap_or(middle));
                    self.take_hold(desk, &stage, (kind, held), true, from);
                }
            }
            ViewRequest::TurnFreeView if desk.app.free_view().is_some() => desk.app.look_through_camera(),
            ViewRequest::LookThroughCamera => desk.app.look_through_camera(),
            ViewRequest::TurnFreeView => desk.app.look_freely(false),
            ViewRequest::LookFrom(side) => {
                let Some((comp, size)) = desk.app.comp().map(|c| (c.id, c.size)) else { return true };
                self.step_outside(desk, comp);
                desk.app.look_from(side);
                self.camera.center(size);
            }
            ViewRequest::CameraHere => {
                let Some(comp) = desk.app.comp().map(|c| (c.id, c.size)) else { return true };
                let done = desk.app.camera_here(Camera::seen(&stage, comp.1));
                // The whole picture of the camera, which shows what he saw.
                self.others.insert(Sight { comp: comp.0, is_free: false }, Camera::default());
                desk.check(done);
            }
            ViewRequest::EditGuide(guide) => self.rulers.type_place(&desk.app, guide),
            other => return menus::asked(ui, other, stage.body),
        }
        true
    }

    fn look(&mut self, ui: &Ui, app: &App, stage: &Stage, zoom: Zoom, at: Pos2) {
        let boxes = |layers: Vec<LayerId>| layers.into_iter().filter_map(|l| app.layer_corners(l)).flatten();
        let Some(comp) = app.comp() else { return };
        if app.free_view().is_some() && !matches!(zoom, Zoom::Percent(_)) {
            let picked = app.selected().iter().map(|l| l.id).collect();
            let bounds = space_around(app, if zoom == Zoom::Picked { picked } else { Vec::new() });
            return bounds.into_iter().for_each(|b| self.camera.frame(ui.ctx(), stage, b));
        }
        let [w, h] = comp.size.map(f64::from);
        let bounds = match zoom {
            Zoom::Percent(percent) => return self.camera.zoom_to(ui.ctx(), stage, percent / 100.0, at),
            Zoom::Comp => None,
            Zoom::Picked => around(boxes(app.selected().iter().map(|l| l.id).collect())),
            Zoom::All => {
                let there = comp.layers().filter(|l| app.is_shown(l)).map(|l| l.id).collect();
                around(boxes(there).chain([[0.0, 0.0], [w, h]]))
            }
        };
        match bounds {
            Some(bounds) => self.camera.frame(ui.ctx(), stage, bounds),
            None => self.camera.fit(ui.ctx()),
        }
    }

    /// The round menu of the viewer.
    pub fn pie(ui: &Ui, desk: &mut Desk) {
        let mut slots: Vec<pie::Slot> = Vec::new();
        for tool in ViewTool::ALL.into_iter().filter(|t| t.is_in_pie()) {
            // The shapes share a place.
            match slots.last_mut().filter(|_| tool.is_form() && tool != ViewTool::Rectangle) {
                Some(shapes) => shapes.push(tool.command()),
                None => slots.push(vec![tool.command()]),
            }
        }
        let now = desk.app.session.view_tool.command();
        pie::show(ui.ctx(), desk, pie_id(), &slots, now);
    }

    pub fn open_pie(ui: &Ui) {
        let at = ui.ctx().pointer_latest_pos().unwrap_or(ui.max_rect().center());
        pie::open(ui.ctx(), pie_id(), at);
    }
}

/// The largest halving that still gives a pixel for every pixel on the screen.
fn halved(zoom: f64) -> u32 {
    let halvings = (1.0 / zoom.clamp(1e-3, 1.0)).log2().floor() as u32;
    1 << halvings.min(6)
}

fn pie_id() -> Id {
    Id::unique("viewer_tools")
}

/// The tool in use, here and in the timeline. A click opens the round menu around it.
pub fn tool_button(ui: &Ui, desk: &Desk, rect: Rect, tool: &str, pie: Id) {
    let icon = icons::of_command(tool);
    let button = Button::new(&icon).color(tokens::TEXT).show(ui, ui.scope_id().with("tool"), rect);
    if tip_of_command(desk, button, "tool.menu").clicked() {
        pie::open(ui.ctx(), pie, rect.center());
    }
}

fn is_seen(app: &App, held: &Held) -> bool {
    let is_there = |l: &app_project::Layer| {
        if l.kind == LayerKind::Camera { app.cameras().iter().any(|c| c.id == l.id) } else { app.has_place(l) }
    };
    app.store.project().layer(held.layer).is_some_and(|l| is_there(l))
}

/// Around these layers as they are seen from outside, or around everything there and the frame of the comp.
fn space_around(app: &App, only: Vec<LayerId>) -> Option<Bounds> {
    let lines = |lines: Vec<[Point; 2]>| lines.into_iter().flatten().collect::<Vec<_>>();
    let seen = |layer: LayerId| {
        let is_shown = app.store.project().layer(layer).is_some_and(|l| app.is_shown(l));
        app.layer_outline(layer).filter(|_| is_shown).unwrap_or_default()
    };
    let some: Vec<_> = only.iter().flat_map(|l| [seen(*l), lines(app.camera_lines(*l))].concat()).collect();
    let all = || {
        let comp = app.comp().map_or_else(Vec::new, |c| c.layers().flat_map(|l| seen(l.id)).collect());
        let cameras = app.cameras().into_iter().flat_map(|c| lines(app.camera_lines(c.id))).collect();
        [comp, cameras, lines(app.comp_lines())].concat()
    };
    let [l, t, r, b] = around(if some.is_empty() { all() } else { some })?;
    let (w, h) = ((r - l) * ROOM, (b - t) * ROOM);
    Some([l - w, t - h, r + w, b + h])
}

/// The frame of the comp, and the cameras. `under` = what the pointer is over.
fn from_outside(painter: &Painter, app: &App, stage: &Stage, under: Option<LayerId>) {
    let draw = |lines: Vec<[Point; 2]>, stroke: Stroke| {
        for line in lines {
            painter.line_segment(line.map(|p| stage.to_screen(p)), stroke);
        }
    };
    draw(app.comp_lines(), Stroke::new(tokens::HAIRLINE, tokens::BORDER_CONTROL));
    let films = app.filming_camera();
    for camera in app.cameras() {
        let is_lit = under == Some(camera.id) || films == Some(camera.id);
        let stroke = match app.session.picked.contains(&camera.id) {
            true => Stroke::new(2.0 * tokens::HAIRLINE, tokens::accent()),
            false if is_lit => Stroke::new(tokens::HAIRLINE, tokens::OVERLAY_LINE),
            false => Stroke::new(tokens::HAIRLINE, tokens::TEXT_MUTED),
        };
        draw(app.camera_lines(camera.id), stroke);
    }
}

/// The comp he looks at: its name is changed here and it has the menu of its tab. Gives the place of the name.
fn comp_name(ui: &mut Ui, desk: &mut Desk, comp: CompId, room: Rect) -> Rect {
    let words = app_labels::thing(desk.app.store.project(), Thing::Comp(comp));
    let wide = width(ui.painter(), &words, Type::LabelBold).min(room.width());
    let (rect, id) = (room.with_max_x(room.left() + wide), ui.scope_id().with("comp_name"));
    // It takes the press, so that twice on the name does not make the panel large.
    let response = ui.interact(rect, id, Sense::click());
    rename::name(ui, desk, Thing::Comp(comp), rect, Type::LabelBold, tokens::TEXT);
    if let Some(at) = keys::menu_wanted(&response) {
        menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
    }
    comp_menus::tab(ui.ctx(), desk, id, comp);
    rect
}

fn frame_wide(painter: &Painter, sheet: Rect) {
    let stroke = Stroke::new(2.0 * tokens::HAIRLINE, tokens::accent());
    painter.rect_stroke(sheet, tokens::SQUARE, stroke, StrokeKind::Middle);
}

fn is_outside(outline: &[Point], [w, h]: Point) -> bool {
    around(outline.iter().copied()).is_some_and(|[x0, y0, x1, y1]| x1 <= 0.0 || y1 <= 0.0 || x0 >= w || y0 >= h)
}

/// What a click here picks. One too small to hit is also caught in its frame, unless something in front of it is hit.
fn layer_under(app: &App, stage: &Stage, at: Pos2) -> Option<LayerId> {
    let frame = |l: LayerId| gizmo::catch_frame(stage, app.layer_corners(l)?);
    let hit = app.layer_at(stage.to_comp(at), REACH / stage.zoom);
    if hit.and_then(frame).is_some() {
        return hit;
    }
    let comp = app.comp()?;
    let order = comp.draw_order();
    let in_front = order.iter().rev().take_while(|l| Some(l.id) != hit);
    let mut open = in_front.filter(|l| app.is_shown(l) && !comp.is_locked(l));
    open.find(|l| frame(l.id).is_some_and(|f| f.contains(at))).map(|l| l.id).or(hit)
}

pub(crate) fn step_time(desk: &mut Desk, frames: f32) {
    desk.app.session.playing = false;
    let by = app_time::Frame(frames.round() as i64);
    let to = desk.app.session.frame + by;
    desk.app.go_to(to);
}
