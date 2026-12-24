//! The picture of the comp, moved around freely on an endless board, with handles, rulers and guides over it.

mod gizmo;
mod guides;
mod lines;
mod menus;
mod path;
mod rulers;
mod snap;
pub(crate) mod stage;
mod transform;

use crate::shell::ShownPicture;
use crate::viewer_tools::Tools;
use app_commands::places::{Held, around};
use app_commands::{App, Operation, ViewRequest, ViewTool, Zoom};
use app_project::{Comp, CompId, LayerId};
use app_ui_kit::buttons::{Button, Look, command_button, text_tile, tip_of_command};
use app_ui_kit::icons;
use app_ui_kit::paint::{checker, frame, standing_line, text};
use app_ui_kit::panel::small_button;
use app_ui_kit::pointer::{self, Moved, moved};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Id, Pos2, Rect, Response, Sense, Ui, carry, keys, picker, pie, pos2, vec2};
use gizmo::Gizmo;
use path::Path;
use rulers::Rulers;
use stage::{Camera, Stage};
use std::collections::HashMap;
use transform::{Action, Helds, Kind};

/// How near a thin line is near enough, in points on the screen.
const REACH: f64 = 4.0;

#[derive(Default)]
pub struct Viewer {
    camera: Camera,
    /// The comp it looks at, and how he left the others.
    comp: Option<CompId>,
    others: HashMap<CompId, Camera>,
    /// Where everything is in the picture that is drawn now. `None` while the viewer is not seen.
    stage: Option<Stage>,
    action: Option<Action>,
    /// The press that ended something is not a click on what is under it.
    spent: bool,
    rulers: Rulers,
    path: Path,
    tools: Tools,
}

impl Viewer {
    /// The largest halving that still gives a pixel for every pixel on the screen.
    pub fn divide(&self) -> u32 {
        let zoom = f64::from(self.camera.zoom());
        let halvings = (1.0 / zoom.clamp(1e-3, 1.0)).log2().floor() as u32;
        1 << halvings.min(6)
    }

    /// 1 = a pixel on the screen for every pixel of the comp.
    pub fn zoom(&self) -> f32 {
        self.camera.zoom()
    }

    /// Before the panels are drawn.
    pub fn begin(&mut self) {
        self.stage = None;
    }

    /// After them. What goes on ends when the viewer is no longer there to go on with it.
    pub fn end(&mut self, desk: &mut Desk) {
        if self.stage.is_none() && (self.action.take().is_some() | self.rulers.let_go()) {
            let done = desk.app.store.cancel_drag();
            desk.check(done);
        }
    }

    /// Each comp is looked at in its own way.
    fn look_at(&mut self, comp: CompId) {
        if self.comp == Some(comp) {
            return;
        }
        let new = self.others.remove(&comp).unwrap_or_default();
        let old = std::mem::replace(&mut self.camera, new);
        self.others.extend(self.comp.replace(comp).map(|c| (c, old)));
    }

    pub fn head(&mut self, ui: &Ui, desk: &mut Desk, head: Rect) {
        let Some(comp) = desk.app.comp().cloned() else { return };
        tool_button(ui, desk, small_button(head, head.left()));
        let painter = ui.painter();
        let middle = pos2(head.left() + 39.0, head.center().y + 0.5);
        let name = app_labels::name(&comp.name, None);
        let after = text(painter, middle, Align2::LEFT_CENTER, name, Type::LabelBold, tokens::TEXT);
        let [w, h] = comp.size;
        let facts = format!("{w} \u{d7} {h} \u{b7} {} {}", rate(comp.fps), app_labels::text("viewer.fps"));
        let at = pos2(after.right() + tokens::SPACE_2, middle.y + 1.0);
        text(painter, at, Align2::LEFT_CENTER, facts, Type::NumberSmall, tokens::TEXT_MUTED);
        let right = small_button(head, head.right() - tokens::SPACE_1 - tokens::CONTROL_SMALL);
        guides::button(ui, desk, right);
        let button = Button::new("rulers").on(desk.app.session.view.rulers);
        let left = right.translate(vec2(-tokens::CONTROL_SMALL - 2.0, 0.0));
        command_button(ui, desk, button, "view.rulers", left);
        menus::color_view_button(ui, desk, left.left_center() - vec2(tokens::SPACE_1, 0.0));
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect, picture: Option<ShownPicture>) {
        let response = ui.interact(body, ui.scope_id().with("board"), Sense::click_and_drag());
        ui.painter().rect_filled(body, tokens::SQUARE, tokens::bg());
        if desk.app.session.view.dots {
            guides::dots(ui.painter(), body);
        }
        take_media(ui, desk, body);
        let Some(comp) = desk.app.comp().cloned() else { return };
        self.look_at(comp.id);
        let stage = self.navigate(ui, desk, body, &comp);
        let sheet = stage.sheet(comp.size);
        checker(ui.painter(), sheet);
        if let Some(picture) = picture.filter(|p| p.comp == comp.id) {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(picture.texture, sheet, whole, tokens::AS_IT_IS);
        }
        frame(ui.painter(), sheet.expand(tokens::HAIRLINE), tokens::SQUARE, tokens::BORDER_CONTROL);
        let clean = desk.app.session.view.clean;
        if desk.app.session.view.pixel_grid && !clean {
            guides::pixels(ui.painter(), &stage, sheet);
        }
        let sampled = self.action.is_none() && picker::sample(ui, desk, sheet);
        let hot = if sampled { None } else { self.use_pointer(ui, desk, &stage, &response) };
        if Tools::is_quiet(&desk.app) && response.contains_pointer() {
            pointer::tool_box(ui.ctx(), &icons::of_command(desk.app.session.view_tool.command()));
        }
        if !clean {
            guides::draw(ui.painter(), &stage, &desk.app.session.view, comp.size);
            self.marks(ui, &desk.app, &stage, &response, hot);
            self.tools.draw(ui, desk, &stage, &response);
            self.rulers.show(ui, desk, &stage);
            self.tiles(ui, desk, &stage);
            self.path.show(ui, desk, stage.open);
        }
        menus::show(ui, desk);
        self.stage = Some(stage);
    }

    fn navigate(&mut self, ui: &Ui, desk: &mut Desk, body: Rect, comp: &Comp) -> Stage {
        let view = &desk.app.session.view;
        let open = rulers::beside(body, view.rulers && !view.clean);
        let stage = self.camera.stage(ui.ctx(), body, open, comp.size);
        if let Some((times, at)) = pointer::zoomed_by_hand(ui, body) {
            self.camera.zoom_now(&stage, times, at);
            return self.camera.stage(ui.ctx(), body, open, comp.size);
        }
        if self.path.wheel(ui) {
            return stage;
        }
        match moved(ui, body) {
            Some(Moved::Zoom(times, at)) => self.camera.zoom_by(ui.ctx(), &stage, times, at),
            Some(Moved::Pan(by)) => self.camera.pan(&stage, by),
            Some(Moved::Time(frames)) => step_time(desk, frames),
            None => return stage,
        }
        self.camera.stage(ui.ctx(), body, open, comp.size)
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
        let held = desk.app.held_layers().filter(|h| !clean && !Tools::is_quiet(&desk.app) && is_seen(&desk.app, h));
        let at = response.hover_pos().filter(|p| stage.open.contains(*p));
        let hot = held.as_ref().zip(at).and_then(|(h, at)| gizmo::under(stage, h, at, keys::evenly(ui.ctx())));
        if !clean && self.rulers.use_pointer(ui, desk, stage, response, hot.is_none()) {
            return None;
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
            if pressed.is_some() {
                self.take_hold(desk, stage, (kind, held), false, at);
                return None;
            }
            // A click on a handle does nothing.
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
        if let Some(at) = ctx.pointer_latest_pos() {
            let keys = Helds { straight: keys::straight(ctx), steps: keys::in_steps(ctx), evenly: keys::evenly(ctx) };
            let moving = desk.app.targets();
            let places = |axis| snap::places(&desk.app, axis, &moving, None);
            let change = action.change(stage.to_comp(at), keys, stage.zoom, places);
            let done = action.held.change(&mut desk.app, action.step(), change);
            desk.check(done);
            if let Some(held) = desk.app.held_layers().filter(|_| !action.by_key) {
                gizmo::cursor(ctx, stage, &held, action.kind, at);
            }
        }
        let (pressed, down) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        over |= if action.by_key { pressed } else { !down };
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
        let (painter, held) = (ui.painter(), app.held_layers().filter(|h| !Tools::is_quiet(app) && is_seen(app, h)));
        let Some(comp) = app.comp() else { return };
        let lead = held.as_ref().map(|h| h.corners());
        let whole = comp.size.map(f64::from);
        for layer in comp.layers().filter(|l| app.is_shown(l)) {
            let Some(corners) = app.layer_corners(layer.id) else { continue };
            let picked = app.session.picked.contains(&layer.id);
            if picked && Some(corners) != lead {
                gizmo::outline(painter, stage, corners, tokens::ACCENT, false);
            } else if !picked && is_outside(corners, whole) {
                gizmo::outline(painter, stage, corners, tokens::faded(tokens::TEXT_MUTED, tokens::FAR_OUT), true);
            }
        }
        let free = self.action.is_none() && !self.rulers.is_busy() && hot.is_none();
        let over = response.hover_pos().filter(|p| free && stage.open.contains(*p));
        let under = over.and_then(|at| layer_under(app, stage, at)).filter(|l| !app.session.picked.contains(l));
        if let Some(corners) = under.and_then(|l| app.layer_corners(l)) {
            gizmo::outline(painter, stage, corners, tokens::TEXT_MUTED, false);
        }
        let Some(held) = held else { return };
        let gizmo = Gizmo { stage, held: &held, hot, action: self.action.as_ref() };
        gizmo.draw(painter);
        if let Some(action) = self.action.as_ref().filter(|a| a.kind == Kind::Move) {
            rulers::caught(painter, stage, &action.caught);
        }
        if let Some(numbers) = gizmo.numbers() {
            gizmo::beside_pointer(ui.ctx(), &numbers);
        }
    }

    fn tiles(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage) {
        let id = ui.scope_id();
        let corner = pos2(stage.open.left() + 16.0, stage.open.bottom() - 48.0);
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
                if let Some(held) = desk.app.held_layers().filter(|_| self.action.is_none()) {
                    // From where the pointer is, also outside the viewer: it goes on from there.
                    self.take_hold(desk, &stage, (kind, held), true, pointer.unwrap_or(middle));
                }
            }
            ViewRequest::EditGuide(guide) => self.rulers.type_place(&desk.app, guide),
            other => return menus::asked(ui, other, stage.body),
        }
        true
    }

    fn look(&mut self, ui: &Ui, app: &App, stage: &Stage, zoom: Zoom, at: Pos2) {
        let boxes = |layers: Vec<LayerId>| layers.into_iter().filter_map(|l| app.layer_corners(l)).flatten();
        let Some(comp) = app.comp() else { return };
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
        for tool in ViewTool::ALL {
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

fn pie_id() -> Id {
    Id::unique("viewer_tools")
}

/// The tool in use. A click opens the round menu around it.
fn tool_button(ui: &Ui, desk: &Desk, rect: Rect) {
    let icon = icons::of_command(desk.app.session.view_tool.command());
    let button = Button::new(&icon).color(tokens::TEXT).show(ui, ui.scope_id().with("tool"), rect);
    if tip_of_command(desk, button, "tool.menu").clicked() {
        pie::open(ui.ctx(), pie_id(), rect.center());
    }
}

/// Files and comps from the Media panel, let go here.
fn take_media(ui: &Ui, desk: &mut Desk, body: Rect) {
    let things = carry::carried(ui.ctx()).map(|t| desk.app.for_this_comp(&t)).unwrap_or_default();
    if !things.is_empty() && carry::dropped_on(ui, body).is_some() {
        let done = desk.app.add_media_on_top(&things);
        desk.check(done);
    }
}

fn is_seen(app: &App, held: &Held) -> bool {
    app.store.project().layer(held.layer).is_some_and(|l| app.is_shown(l))
}

fn is_outside(corners: [app_geom::Point; 4], [w, h]: app_geom::Point) -> bool {
    around(corners).is_some_and(|[x0, y0, x1, y1]| x1 <= 0.0 || y1 <= 0.0 || x0 >= w || y0 >= h)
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

/// 25, 23.976: no more figures than it needs.
fn rate(fps: app_time::Fps) -> String {
    let text = format!("{:.3}", fps.per_second());
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
