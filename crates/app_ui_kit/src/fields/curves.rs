//! Curves: a line for all colours and one for each, with points he adds, drags and pulls out. Also a single line, for a
//! number.

use super::boxed::{Boxed, To};
use super::{Field, TOP, follows, put, small_picture, touched_with};
use crate::Desk;
use crate::grip::{Grip, grip};
use crate::menu::{Pointed, Row};
use crate::paint::{frame, hairline, standing_line, text, width};
use crate::tokens::{self, Type};
use app_project::content::{CurveLine, Curves};
use app_project::{Address, Value};
use egui::{Align2, Color32, CursorIcon, Id, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use std::sync::Arc;

/// So far outside the square a point is let go for good.
const OUTSIDE: f64 = 0.12;
/// Between the square and the line, so a point in a corner is whole.
const EDGE: f32 = 7.0;
/// The tone there is most of reaches so far up.
const TONES: f32 = 0.9;
const NAMES: [&str; 4] = ["curve.all", "curve.red", "curve.green", "curve.blue"];

#[derive(Clone, Default)]
struct State {
    channel: usize,
    picked: Option<usize>,
    /// The curves as they were when he took hold of the point, and which it is.
    held: Option<(Arc<Curves>, usize)>,
    /// Where the point that is on its way out would be.
    going: Option<[f64; 2]>,
    /// How many points there were in the last picture. Another number = undo or another panel changed them.
    count: usize,
    /// The point the menu is about.
    asked: Option<usize>,
}

fn slot(at: &Address) -> Id {
    Id::unique("curves").with(at)
}

pub(super) fn height(wide: f32, one: bool) -> f32 {
    let chips = if one { 0.0 } else { tokens::CONTROL_SMALL + tokens::SPACE_2 };
    chips + wide + tokens::CONTROL_SMALL + 2.0 * tokens::SPACE_2 + TOP
}

fn color(channel: usize) -> Color32 {
    let code = ["", "red", "green", "blue"].get(channel).copied().unwrap_or_default();
    tokens::label(code).unwrap_or(tokens::TEXT)
}

/// `one` = a line for a number: no colours, and it goes from 0 to 1.
pub(super) fn curves(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &Arc<Curves>, one: bool) {
    let slot = slot(field.at);
    let mut state: State = ui.ctx().data(|d| d.get_temp(slot)).unwrap_or_default();
    let mut inside = rect.shrink(tokens::SPACE_2);
    inside.min.y += TOP;
    let whole = ui.interact(rect, field.id.with("around"), Sense::click());
    menu(ui, desk, field, &whole, &mut state, now, one);
    if !one {
        chips(ui, field.id, inside, &mut state, now);
        inside.min.y += tokens::CONTROL_SMALL + tokens::SPACE_2;
    }
    let count = state.count;
    state.picked = state.picked.filter(|_| count == now.points(state.channel).len());
    let square = inside.with_max_y(inside.top() + inside.width());
    let response =
        ui.interact(square, field.id, Sense::click_and_drag()).on_hover_and_drag_cursor(CursorIcon::Crosshair);
    let graph = Graph { line: square.shrink(EDGE) };
    if response.secondary_clicked() {
        state.asked = response.interact_pointer_pos().and_then(|at| graph.point_near(at, now.points(state.channel)));
    }
    menu(ui, desk, field, &response, &mut state, now, one);
    let done = work(desk, field, &graph, grip(&response), &mut state, now);
    desk.check(done);
    // What he sees is what it became.
    let shown = match super::now(desk, field.at) {
        Some(Value::Curves(new)) => new,
        _ => Arc::clone(now),
    };
    state.count = shown.points(state.channel).len();
    // In a graph it is the layer he works on.
    let layer = desk.app.eval().layer_of(field.at.owner).or(desk.app.session.active).filter(|_| !one);
    let tones = layer.and_then(|layer| desk.thumbs.tones(layer)?.0.get(state.channel));
    graph.draw(ui.painter(), square, &shown, &state, (one, tones));
    let row = square.bottom() + tokens::SPACE_2 + tokens::CONTROL_SMALL / 2.0;
    numbers(ui, desk, field, pos2(inside.right(), row), (&state, &shown, one));
    ui.ctx().data_mut(|d| d.insert_temp(slot, state));
}

fn chips(ui: &Ui, id: Id, row: Rect, state: &mut State, now: &Curves) {
    let mut left = row.left();
    for (channel, name) in NAMES.into_iter().enumerate() {
        let words = app_labels::text(name);
        let wide = (width(ui.painter(), words, Type::Small) + 2.0 * (tokens::SPACE_2 + tokens::HAIRLINE))
            .max(tokens::CONTROL_SMALL);
        let chip = Rect::from_min_size(pos2(left, row.top()), vec2(wide, tokens::CONTROL_SMALL));
        let response = ui.interact(chip, id.with(("channel", channel)), Sense::click());
        if response.clicked() {
            (state.channel, state.picked) = (channel, None);
        }
        let painter = ui.painter();
        painter.rect_filled(chip, tokens::RADIUS, tokens::surface_raised());
        let on = channel == state.channel;
        if on {
            frame(painter, chip, tokens::RADIUS, tokens::ACCENT);
        }
        let shade = match channel {
            0 if !on && !response.hovered() => tokens::TEXT_MUTED,
            _ => color(channel),
        };
        text(painter, chip.center(), Align2::CENTER_CENTER, words, Type::Small, shade);
        if !now.channel_is_straight(channel) {
            painter.circle_filled(chip.right_top() + vec2(-4.0, 4.0), 2.0, tokens::KEY);
        }
        left = chip.right() + tokens::SPACE_1;
    }
}

fn work(
    desk: &mut Desk,
    field: &Field<'_>,
    graph: &Graph,
    grip: Grip,
    state: &mut State,
    now: &Arc<Curves>,
) -> Result<(), app_project::EditError> {
    let channel = state.channel;
    match grip {
        Grip::No => {}
        Grip::Pressed(_) if follows(desk, field.at) => desk.say("reason.follows_another"),
        Grip::Pressed(at) => {
            let (start, point) = match graph.point_near(at, now.points(channel)) {
                Some(point) => (Arc::clone(now), point),
                None => {
                    let (new, point) = now.with_new_point(channel, graph.place(at));
                    let new = Arc::new(new);
                    if new != *now {
                        put(desk, field, true, Value::Curves(Arc::clone(&new)));
                    }
                    (new, point)
                }
            };
            state.picked = Some(point);
            state.held = Some((start, point));
        }
        Grip::Moved(at) => {
            let Some((start, point)) = &state.held else { return Ok(()) };
            let to = graph.place(at);
            let outside = to.iter().any(|n| !(-OUTSIDE..=1.0 + OUTSIDE).contains(n));
            let moved = start.with_point_at(channel, *point, to);
            let without = start.without_point(channel, *point).filter(|_| outside);
            state.going = without.as_ref().and_then(|_| moved.points(channel).get(*point).copied());
            state.picked = without.is_none().then_some(*point);
            put(desk, field, true, Value::Curves(without.unwrap_or(moved).into()));
        }
        Grip::LetGo | Grip::Cancelled => {
            state.going = None;
            if state.held.take().is_some() && desk.app.store.is_dragging() {
                if grip == Grip::LetGo {
                    return desk.app.store.end_drag();
                }
                state.picked = None;
                return desk.app.store.cancel_drag();
            }
        }
    }
    Ok(())
}

fn menu(
    ui: &Ui,
    desk: &mut Desk,
    field: &Field<'_>,
    response: &egui::Response,
    state: &mut State,
    now: &Curves,
    one: bool,
) {
    let channel = state.channel;
    touched_with(ui, desk, field, response, u8::try_from(channel).ok(), |m, desk| {
        let without = state.asked.and_then(|point| now.without_point(channel, point));
        let row = Row { words: app_labels::text("menu.delete_point"), grey: without.is_none(), ..Row::default() };
        if m.row(&row) == Pointed::Chosen
            && let Some(new) = without
        {
            state.picked = None;
            put(desk, field, false, Value::Curves(new.into()));
        }
        let row = Row {
            words: app_labels::text("menu.reset_channel"),
            grey: now.channel_is_straight(channel),
            ..Row::default()
        };
        if !one && m.row(&row) == Pointed::Chosen {
            state.picked = None;
            put(desk, field, false, Value::Curves(now.with_straight(channel).into()));
        }
        m.line();
    });
}

/// In and out of the picked point: 0 to 255 for colours, 0 to 1 for a number.
fn numbers(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, right: Pos2, (state, now, one): (&State, &Curves, bool)) {
    let (most, decimals) = if one { (1.0, 3) } else { (255.0, 0) };
    let picked = state.picked.and_then(|p| Some((p, *now.points(state.channel).get(p)?)));
    let mut right = right;
    for (axis, label) in [(1, "curve.out"), (0, "curve.in")] {
        let shown = picked.and_then(|(_, at)| at.get(axis).map(|n| n * most));
        let (left, to) = Boxed { label, shown, most, decimals }.show(ui, desk, field.id.with(("point", axis)), right);
        right.x = left - tokens::SPACE_2;
        let (Some((point, mut at)), Some(to)) = (picked, to) else { continue };
        let (going, to) = match to {
            To::Going(to) => (true, to),
            To::Typed(to) => (false, to),
        };
        if let Some(number) = at.get_mut(axis) {
            *number = to / most;
        }
        put(desk, field, going, Value::Curves(now.with_point_at(state.channel, point, at).into()));
    }
}

struct Graph {
    line: Rect,
}

impl Graph {
    fn on_screen(&self, [x, y]: [f64; 2]) -> Pos2 {
        self.line.left_bottom() + vec2(x as f32, -y as f32) * self.line.size()
    }

    fn place(&self, at: Pos2) -> [f64; 2] {
        let part = (at - self.line.left_bottom()) / self.line.size();
        [f64::from(part.x), f64::from(-part.y)]
    }

    fn point_near(&self, at: Pos2, points: &[[f64; 2]]) -> Option<usize> {
        points.iter().position(|p| self.on_screen(*p).distance(at) <= tokens::POINT_REACH)
    }

    fn draw(
        &self,
        painter: &Painter,
        square: Rect,
        now: &Curves,
        state: &State,
        (one, tones): (bool, Option<&Vec<f32>>),
    ) {
        painter.rect_filled(square, tokens::RADIUS, tokens::surface());
        let line = self.line;
        if let Some(tones) = tones {
            painter.add(standing(tones, line));
        }
        for quarter in 0..=4u8 {
            let along = f32::from(quarter) / 4.0;
            let x = (line.left() + line.width() * along).round();
            standing_line(painter, x, line.top(), line.bottom(), tokens::border());
            let y = (line.top() + line.height() * along).round();
            let lying = Rect::from_min_max(pos2(line.left(), y), pos2(line.right(), y + tokens::HAIRLINE));
            painter.rect_filled(lying, tokens::SQUARE, tokens::border());
        }
        painter.line_segment([line.left_bottom(), line.right_top()], hairline(tokens::border()));
        let lines = now.lines();
        let last = std::iter::once(state.channel);
        let others = (0..lines.len()).filter(|c| !one && *c != state.channel);
        for channel in others.chain(last) {
            let Some(curve) = lines.get(channel) else { continue };
            let on = channel == state.channel;
            let shade = if on { color(channel) } else { tokens::faded(color(channel), tokens::OTHER_LINE) };
            let wide = if on { 1.5 } else { tokens::HAIRLINE };
            painter.add(drawn(curve, line, Stroke::new(wide, shade)));
        }
        let shade = color(state.channel);
        for (i, point) in now.points(state.channel).iter().enumerate() {
            let fill = if state.picked == Some(i) { tokens::ACCENT } else { tokens::surface() };
            tile(painter, self.on_screen(*point), fill, shade);
        }
        if let Some(point) = state.going {
            let faint = |c| tokens::faded(c, tokens::GOING);
            tile(painter, self.on_screen(point), faint(tokens::ACCENT), faint(shade));
        }
    }
}

fn tile(painter: &Painter, at: Pos2, fill: Color32, edge: Color32) {
    let rect = Rect::from_center_size(pos2(at.x.round(), at.y.round()), egui::Vec2::splat(tokens::POINT));
    painter.rect_filled(rect, tokens::SQUARE, fill);
    frame(painter, rect, tokens::SQUARE, edge);
}

/// How much there is of each tone, as a ground that rises behind the line.
fn standing(tones: &[f32], rect: Rect) -> Shape {
    let mut mesh = Mesh::default();
    let step = rect.width() / (tones.len().max(2) - 1) as f32;
    for (i, much) in (0_u32..).zip(tones) {
        let x = rect.left() + step * i as f32;
        mesh.colored_vertex(pos2(x, rect.bottom() - rect.height() * TONES * much), tokens::surface_overlay());
        mesh.colored_vertex(pos2(x, rect.bottom()), tokens::surface_overlay());
        if i > 0 {
            let at = 2 * i;
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    mesh.into()
}

/// The line from side to side, with a corner on every pixel.
fn drawn(curve: &CurveLine, rect: Rect, stroke: Stroke) -> Shape {
    let steps = rect.width().round().max(1.0) as u32;
    let at = |i: u32| {
        let along = f64::from(i) / f64::from(steps);
        let up = curve.at(along).clamp(0.0, 1.0) as f32;
        pos2(rect.left() + rect.width() * along as f32, rect.bottom() - rect.height() * up)
    };
    Shape::line((0..=steps).map(at).collect(), stroke)
}

/// All the lines in a low row.
pub(super) fn small(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &Curves, one: bool) {
    small_picture(ui, desk, field, rect, |painter, rect| {
        let lines = now.lines();
        for channel in (0..if one { 1 } else { lines.len() }).rev() {
            let Some(curve) = lines.get(channel) else { continue };
            painter.add(drawn(curve, rect.shrink2(vec2(0.0, 1.0)), hairline(color(channel))));
        }
    });
}
