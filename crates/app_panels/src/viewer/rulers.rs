//! The rulers along the top and the left, and the guides pulled out of them.

use super::lines::Line;
use super::snap;
use super::stage::Stage;
use app_commands::App;
use app_project::{Axis, RulerGuide, RulerGuideId};
use app_ui_kit::paint::{text, turned_text};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{
    Align, Align2, CursorIcon, Desk, Id, Painter, Pos2, Rect, Response, Shape, Stroke, Ui, keys, menu, numbers,
    pointer, pos2, text_input, vec2,
};

/// How wide they are.
pub const RULER: f32 = 20.0;
/// How near a guide the pointer must be.
const HIT: f32 = 4.0;
/// Between two numbers there is at least this much room.
const ROOM: f64 = 80.0;
const STEPS: [f64; 15] =
    [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0, 50_000.0];
const LONG_TICK: f32 = 0.55;
const SHORT_TICK: f32 = 0.25;

/// A guide on its way.
#[derive(Debug, Clone, Copy)]
struct Dragged {
    /// Which one, or which way a new one lies.
    guide: Result<RulerGuideId, Axis>,
    axis: Axis,
    from: Pos2,
    /// It has left where it was.
    moved: bool,
    /// Where it is, also while it would go away.
    at: i32,
    gone: bool,
}

#[derive(Default)]
pub struct Rulers {
    dragged: Option<Dragged>,
    hover: Option<RulerGuideId>,
    /// The guide he types a place for.
    typing: Option<(RulerGuideId, String)>,
}

/// The part of the panel the rulers leave.
pub fn beside(body: Rect, on: bool) -> Rect {
    if on { Rect::from_min_max(body.min + vec2(RULER, RULER), body.max) } else { body }
}

/// A standing guide is dragged sideways.
fn number(axis: Axis, at: Pos2) -> f32 {
    axis.of([at.x, at.y])
}

impl Rulers {
    pub fn is_busy(&self) -> bool {
        self.dragged.is_some()
    }

    /// Lets go of a guide that is being moved. `true` = there was one.
    pub fn let_go(&mut self) -> bool {
        self.dragged.take().is_some()
    }

    pub fn type_place(&mut self, app: &App, guide: RulerGuideId) {
        let found = app.comp().and_then(|c| c.ruler_guides.iter().find(|g| g.id == guide));
        self.typing = found.map(|g| (g.id, g.at.to_string()));
    }

    /// Takes the pointer when it is on a ruler or a guide. `free` = nothing with more right to it is there.
    pub fn use_pointer(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response, free: bool) -> bool {
        if self.dragged.is_some() {
            self.drag(ui, desk, stage);
            if response.double_clicked() && self.dragged.is_none() {
                let picked = desk.app.picked_guide();
                picked.into_iter().for_each(|g| self.type_place(&desk.app, g.id));
            }
            return true;
        }
        self.hover = None;
        let Some(at) = response.hover_pos() else { return false };
        let on_ruler = desk.app.session.view.rulers && !stage.open.contains(at);
        let pressed = pointer::pressed(response);
        if on_ruler {
            let axis = match (at.x < stage.open.left(), at.y < stage.open.top()) {
                (false, true) => Axis::Y,
                (true, false) => Axis::X,
                _ => return true, // where they meet
            };
            if pressed.is_some() {
                self.begin(desk, Err(axis), axis, at, 0);
            }
            return true;
        }
        let Some(guide) = under(&desk.app, stage, at).filter(|_| free) else { return false };
        if self.menu(ui, desk, response, guide) {
            return true;
        }
        if desk.app.session.view.ruler_guides_locked {
            return false;
        }
        self.hover = Some(guide.id);
        ui.ctx().set_cursor_icon(cursor(guide.axis));
        if pressed.is_some() {
            desk.app.pick_guide(guide.id);
            self.begin(desk, Ok(guide.id), guide.axis, at, guide.at);
        }
        true
    }

    fn begin(&mut self, desk: &mut Desk, guide: Result<RulerGuideId, Axis>, axis: Axis, from: Pos2, at: i32) {
        self.typing = None;
        let begun = desk.app.drag_guide(guide, guide.ok().map(|_| at)).map(|_| ());
        desk.check(begun);
        self.dragged = Some(Dragged { guide, axis, from, moved: false, at, gone: false });
    }

    fn drag(&mut self, ui: &Ui, desk: &mut Desk, stage: &Stage) {
        let Some(mut dragged) = self.dragged else { return };
        if keys::cancelled(ui.ctx()) {
            self.dragged = None;
            if dragged.guide.is_err() {
                desk.app.session.view.picked_guide = None;
            }
            let done = desk.app.store.cancel_drag();
            return desk.check(done);
        }
        let Dragged { guide, axis, from, .. } = dragged;
        ui.ctx().set_cursor_icon(cursor(axis));
        if let Some(at) = ui.ctx().pointer_latest_pos() {
            dragged.moved |= (number(axis, at) - number(axis, from)).abs() >= tokens::DRAG_STARTS;
            let [x, y] = stage.to_comp(at);
            let mut place = axis.of([x, y]);
            if keys::in_steps(ui.ctx()) {
                let places = snap::places(&desk.app, axis, &[], guide.ok());
                place = snap::nearest(&places, &[place], snap::REACH / stage.zoom).map_or(place, |(_, to)| to);
            }
            dragged.at = place.round() as i32;
            let own_ruler = number(axis, at) < number(axis, stage.open.min);
            dragged.gone = !stage.body.contains(at) || own_ruler;
        }
        if dragged.moved {
            let place = (!dragged.gone).then_some(dragged.at);
            let there = desk.app.drag_guide(guide, place);
            if let Ok(Some(new)) = there {
                let app = &mut desk.app;
                app.pick_guide(new);
            }
            desk.check(there.map(|_| ()));
        }
        self.dragged = Some(dragged);
        if !ui.ctx().input(|i| i.pointer.primary_down()) {
            self.dragged = None;
            let away = dragged.gone && dragged.moved;
            // A click on a ruler makes nothing, a click on a guide only picks it.
            let kept = dragged.moved && !away;
            let done = if kept { desk.app.store.end_drag() } else { desk.app.store.cancel_drag() };
            desk.check(done);
            if away {
                desk.app.session.view.picked_guide = None;
                let done = guide.map_or(Ok(()), |g| desk.app.delete_guide(g));
                desk.check(done);
            }
        }
    }

    /// `true` = it was opened now.
    fn menu(&mut self, ui: &Ui, desk: &mut Desk, response: &Response, guide: RulerGuide) -> bool {
        let Some(at) = keys::menu_wanted(response) else { return false };
        if !desk.app.session.view.ruler_guides_locked {
            desk.app.pick_guide(guide.id);
        }
        menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
        true
    }

    /// The menu of a guide, the field for its place, and the lines. After everything else, so they lie on top.
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, stage: &Stage) {
        guide_menu(ui, desk);
        if desk.app.session.view.ruler_guides {
            self.guides(ui.painter(), &desk.app, stage);
        }
        if desk.app.session.view.rulers {
            strips(ui, stage);
            if desk.app.session.view.ruler_guides {
                self.marks(ui.painter(), &desk.app, stage);
            }
            let corner = Rect::from_min_size(stage.body.min, vec2(RULER, RULER));
            ui.painter().rect_filled(corner, tokens::SQUARE, tokens::surface());
        }
        self.field(ui, desk, stage);
    }

    fn is_active(&self, app: &App, guide: RulerGuideId) -> bool {
        app.session.view.picked_guide == Some(guide) || self.hover == Some(guide)
    }

    fn guides(&self, painter: &Painter, app: &App, stage: &Stage) {
        let line = |axis: Axis, at: i32, active: bool, seen: f32| {
            let place = stage.sharp(on_screen(stage, axis, at));
            let ends = match axis {
                Axis::X => [pos2(place.x, stage.open.top()), pos2(place.x, stage.open.bottom())],
                Axis::Y => [pos2(stage.open.left(), place.y), pos2(stage.open.right(), place.y)],
            };
            let width = if active { 2.0 } else { 1.0 };
            let strong = if active { seen } else { seen * 0.8 };
            // Not as segments: egui would lay each of the two on the pixels by itself, and not always in the same place.
            let strokes = [(3.0, tokens::faded(tokens::HALO, seen)), (width, tokens::faded(tokens::accent(), strong))];
            painter.extend(strokes.map(|(width, color)| Shape::line(ends.to_vec(), Stroke::new(width, color))));
        };
        for guide in app.comp().into_iter().flat_map(|c| &c.ruler_guides) {
            line(guide.axis, guide.at, self.is_active(app, guide.id), 1.0);
        }
        if let Some(dragged) = self.dragged.filter(|d| d.gone && d.moved) {
            line(dragged.axis, dragged.at, true, 0.35);
        }
    }

    /// Where each guide is on its ruler, and the number of the active one.
    fn marks(&self, painter: &Painter, app: &App, stage: &Stage) {
        for guide in app.comp().into_iter().flat_map(|c| &c.ruler_guides) {
            let at = stage.sharp(on_screen(stage, guide.axis, guide.at));
            if number(guide.axis, at) < number(guide.axis, stage.open.min) {
                continue;
            }
            tick(painter, stage, guide.axis, number(guide.axis, at), LONG_TICK, tokens::accent());
            if self.is_active(app, guide.id) {
                pill(painter, stage, guide.axis, number(guide.axis, at), &guide.at.to_string());
            }
        }
    }

    fn field(&mut self, ui: &mut Ui, desk: &mut Desk, stage: &Stage) {
        let Some((id, mut typed)) = self.typing.take() else { return };
        let comp = desk.app.comp().cloned();
        let Some(guide) = comp.as_ref().and_then(|c| c.ruler_guides.iter().find(|g| g.id == id)) else { return };
        let at = on_screen(stage, guide.axis, guide.at);
        let size = vec2(tokens::FIELD_WIDTH, tokens::CONTROL_SMALL);
        let beside = |n: f32, half: f32, edge: f32| (n - half).max(edge);
        let corner = match guide.axis {
            Axis::X => pos2(beside(at.x, size.x / 2.0, stage.open.left()), stage.open.top() + tokens::SPACE_1),
            Axis::Y => pos2(stage.open.left() + tokens::SPACE_1, beside(at.y, size.y / 2.0, stage.open.top())),
        };
        let field = ui.scope_id().with(("ruler_guide", id));
        let rect = Rect::from_min_size(corner, size);
        match text_input::over(ui, field, rect, &mut typed, Type::Number, Align::Max) {
            text_input::Typing::Going => self.typing = Some((id, typed)),
            text_input::Typing::Dropped => {}
            text_input::Typing::Done => {
                let whole = comp.as_ref().map_or(0.0, |c| f64::from(guide.axis.of(c.size)));
                if let Some(place) = numbers::typed_place(&typed, f64::from(guide.at), whole) {
                    let done = desk.app.set_guide(id, place.round() as i32);
                    desk.check(done);
                } else {
                    desk.say("message.not_a_number");
                }
            }
        }
    }
}

fn menu_id() -> Id {
    Id::unique("ruler_guide_menu")
}

fn guide_menu(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), menu_id(), |m| {
        let locked = desk.app.session.view.ruler_guides_locked;
        let picked = desk.app.picked_guide();
        m.command(desk, "rguide.edit");
        let words = app_labels::text("step.delete_guide");
        let key = app_commands::keys::key_of("layer.delete");
        let row = menu::Row { words, key, grey: locked || picked.is_none(), danger: true, ..menu::Row::default() };
        if let (menu::Pointed::Chosen, Some(guide)) = (m.row(&row), picked) {
            let done = desk.app.delete_guide(guide.id);
            desk.check(done);
        }
        m.line();
        let words = app_labels::text(if locked { "viewer.unlock_guides" } else { "viewer.lock_guides" });
        if m.row(&menu::Row { words, ..menu::Row::default() }) == menu::Pointed::Chosen {
            desk.run("rguide.lock");
        }
        m.command_row(desk, "rguide.clear", &menu::Row { danger: true, ..menu::Row::default() });
    });
}

fn cursor(axis: Axis) -> CursorIcon {
    if axis == Axis::X { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical }
}

fn on_screen(stage: &Stage, axis: Axis, at: i32) -> Pos2 {
    let at = f64::from(at);
    stage.to_screen(if axis == Axis::X { [at, 0.0] } else { [0.0, at] })
}

/// The guide under the pointer, also a locked one: its menu unlocks it.
fn under(app: &App, stage: &Stage, at: Pos2) -> Option<RulerGuide> {
    if !app.session.view.ruler_guides {
        return None;
    }
    let far = |g: &RulerGuide| (number(g.axis, at) - number(g.axis, on_screen(stage, g.axis, g.at))).abs();
    let near = app.comp()?.ruler_guides.iter().filter(|g| far(g) <= HIT);
    near.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
}

/// A line from the edge of the ruler inwards.
fn tick(painter: &Painter, stage: &Stage, axis: Axis, at: f32, part: f32, color: app_ui_kit::Color32) {
    let Rect { min, .. } = stage.open;
    let long = RULER * part;
    let ends = match axis {
        Axis::X => [pos2(at, min.y - long), pos2(at, min.y)],
        Axis::Y => [pos2(min.x - long, at), pos2(min.x, at)],
    };
    painter.line_segment(ends, Stroke::new(tokens::HAIRLINE, color));
}

fn pill(painter: &Painter, stage: &Stage, axis: Axis, at: f32, words: &str) {
    let long = app_ui_kit::paint::width(painter, words, Type::Ruler) + 8.0;
    let body = stage.body;
    let (first, last) = (number(axis, stage.open.min) + 2.0, number(axis, body.max) - long - 2.0);
    let from = (at - long / 2.0).min(last).max(first);
    let high = RULER - 4.0;
    let rect = match axis {
        Axis::X => Rect::from_min_size(pos2(from, body.top() + 2.0), vec2(long, high)),
        Axis::Y => Rect::from_min_size(pos2(body.left() + 2.0, from), vec2(high, long)),
    };
    painter.rect_filled(rect, tokens::RADIUS, tokens::accent());
    match axis {
        Axis::X => _ = text(painter, rect.center(), Align2::CENTER_CENTER, words, Type::Ruler, tokens::on_accent()),
        Axis::Y => turned_text(painter, rect.center(), Align2::CENTER_CENTER, words, Type::Ruler, tokens::on_accent()),
    }
}

/// The two strips with numbers.
fn strips(ui: &Ui, stage: &Stage) {
    let (painter, body, open) = (ui.painter(), stage.body, stage.open);
    for (strip, line) in [
        (body.with_max_y(open.top()), body.with_max_y(open.top()).with_min_y(open.top() - tokens::HAIRLINE)),
        (body.with_max_x(open.left()), body.with_max_x(open.left()).with_min_x(open.left() - tokens::HAIRLINE)),
    ] {
        painter.rect_filled(strip, tokens::SQUARE, tokens::surface());
        painter.rect_filled(line, tokens::SQUARE, tokens::border());
    }
    let step = STEPS.into_iter().find(|s| s * stage.zoom >= ROOM).unwrap_or(50_000.0);
    let parts = if step.to_string().starts_with('2') { 4 } else { 5 };
    for axis in Axis::BOTH {
        numbers_along(painter, stage, axis, step, parts);
    }
    if let Some(at) = ui.ctx().pointer_latest_pos().filter(|p| body.contains(*p)) {
        Axis::BOTH.into_iter().for_each(|a| tick(painter, stage, a, number(a, at), 1.0, tokens::accent()));
    }
}

fn numbers_along(painter: &Painter, stage: &Stage, axis: Axis, step: f64, parts: i64) {
    let small = step / parts as f64;
    let ends = [stage.open.min, stage.open.max].map(|p| axis.of(stage.to_comp(p)));
    let [first, last] = [(ends[0] / small).floor() as i64, (ends[1] / small).ceil() as i64];
    for i in first..=last {
        let value = i as f64 * small;
        let place = stage.sharp(stage.to_screen([value; 2]));
        let at = number(axis, place);
        if at < number(axis, stage.open.min) {
            continue;
        }
        let whole = i % parts == 0;
        tick(painter, stage, axis, at, if whole { LONG_TICK } else { SHORT_TICK }, tokens::TEXT_MUTED);
        if whole {
            let words = value.round().to_string();
            let Rect { min, .. } = stage.body;
            match axis {
                Axis::X => {
                    text(
                        painter,
                        pos2(at + 3.0, min.y + 1.0),
                        Align2::LEFT_TOP,
                        words,
                        Type::Ruler,
                        tokens::TEXT_MUTED,
                    );
                }
                Axis::Y => {
                    let corner = pos2(min.x + 1.0, at - 3.0);
                    turned_text(painter, corner, Align2::LEFT_TOP, &words, Type::Ruler, tokens::TEXT_MUTED);
                }
            }
        }
    }
}

/// Lines something caught on, across the whole panel.
pub fn caught(painter: &Painter, stage: &Stage, places: &[(Axis, f64)]) {
    for (axis, at) in places {
        let place = stage.sharp(stage.to_screen([*at; 2]));
        let ends = match axis {
            Axis::X => [pos2(place.x, stage.body.top()), pos2(place.x, stage.body.bottom())],
            Axis::Y => [pos2(stage.body.left(), place.y), pos2(stage.body.right(), place.y)],
        };
        Line::new(1.0, tokens::accent()).edge(0.0).dashed(painter, &ends, super::lines::DASH);
    }
}
