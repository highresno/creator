//! Gradients: a strip that shows it, and the stops under it. A press on the strip makes a new stop.

use super::boxed::{Boxed, To};
use super::{Field, TOP, color, follows, put, small_picture, touched_with};
use crate::board::on_screen;
use crate::grip::{Grip, grip};
use crate::menu::{Pointed, Row};
use crate::paint::{across, checker, frame, rounded};
use crate::tokens;
use crate::{Desk, swatch};
use app_project::content::{Between, Gradient, Stop};
use app_project::{Address, Value};
use egui::{CursorIcon, Id, Painter, Pos2, Rect, Response, Sense, Ui, pos2, vec2};
use std::sync::Arc;

/// So far over or under the strip a stop is let go for good.
const OUTSIDE: f32 = 40.0;
/// The value beside it that says how it goes from stop to stop.
const BETWEEN: &str = "ramp_between";

#[derive(Clone, Default)]
struct State {
    picked: Option<usize>,
    /// The gradient as it was when he took hold of the stop, and which it is.
    held: Option<(Arc<Gradient>, usize)>,
    /// The stop that is on its way out.
    going: Option<Stop>,
    /// How many there were in the last picture. Another number = undo or another panel changed them.
    count: usize,
    /// The stop the menu is about.
    asked: Option<usize>,
}

fn slot(at: &Address) -> Id {
    Id::unique("ramp").with(at)
}

pub(super) fn height() -> f32 {
    tokens::RAMP + tokens::SPACE_1 + tokens::STOP + tokens::CONTROL_SMALL + 3.0 * tokens::SPACE_2 + TOP
}

fn between(desk: &Desk, at: &Address) -> Between {
    match super::now(desk, &Address::new(at.owner, BETWEEN)) {
        Some(Value::Choice(code)) => Between::of(&code),
        _ => Between::default(),
    }
}

pub(super) fn ramp(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &Arc<Gradient>) {
    let slot = slot(field.at);
    let mut state: State = ui.ctx().data(|d| d.get_temp(slot)).unwrap_or_default();
    let count = state.count;
    state.picked = state.picked.filter(|_| count == now.stops.len());
    let mut inside = rect.shrink(tokens::SPACE_2);
    inside.min.y += TOP;
    let strip = inside.with_max_y(inside.top() + tokens::RAMP);
    let under =
        Rect::from_min_size(strip.left_bottom() + vec2(0.0, tokens::SPACE_1), vec2(strip.width(), tokens::STOP));
    let bar = under.bottom() + tokens::SPACE_2 + tokens::CONTROL_SMALL / 2.0;
    let button = Rect::from_min_max(
        pos2(inside.right() - tokens::CONTROL, bar - tokens::CONTROL_SMALL / 2.0),
        pos2(inside.right(), bar + tokens::CONTROL_SMALL / 2.0),
    );
    let mut to_pick = None;

    let around = ui.interact(rect, field.id.with("around"), Sense::click());
    menu(ui, desk, field, &around, &mut state, now, &mut to_pick);
    let on_strip = ui.interact(strip, field.id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Copy);
    if on_strip.secondary_clicked() {
        state.asked = None;
    }
    menu(ui, desk, field, &on_strip, &mut state, now, &mut to_pick);
    let reach = under.expand2(vec2(tokens::STOP / 2.0, 0.0));
    let stops = ui.interact(reach, field.id.with("stops"), Sense::click_and_drag());
    let near = |at: Pos2| {
        let far = |s: &Stop| (x_of(strip, s.at) - at.x).abs();
        let close = now.stops.iter().enumerate().filter(|(_, s)| far(s) <= tokens::STOP / 2.0);
        close.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b))).map(|(i, _)| i)
    };
    if stops.hover_pos().and_then(near).is_some() || stops.dragged() {
        ui.set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if stops.secondary_clicked() {
        state.asked = stops.interact_pointer_pos().and_then(near);
    }
    menu(ui, desk, field, &stops, &mut state, now, &mut to_pick);

    let pressed = grip(&stops);
    let taken = if let Grip::Pressed(at) = pressed { near(at) } else { None };
    let done = work(desk, field, strip, pressed, taken, &mut state, now);
    desk.check(done);
    let done = work(desk, field, strip, grip(&on_strip), None, &mut state, now);
    desk.check(done);
    if stops.double_clicked() {
        to_pick = stops.interact_pointer_pos().and_then(near);
    }

    let shown = match super::now(desk, field.at) {
        Some(Value::Gradient(new)) => new,
        _ => Arc::clone(now),
    };
    draw_strip(ui.painter(), strip, &shown, between(desk, field.at));
    rounded(ui.painter(), strip, tokens::RADIUS, tokens::surface());
    frame(ui.painter(), strip, tokens::RADIUS, tokens::border());
    draw_stops(ui.painter(), strip, under, &shown, &state);
    state.count = shown.stops.len();
    let stop = state.picked.and_then(|i| Some((i, *shown.stops.get(i)?)));
    let id = field.id.with("stop_color");
    let edge = tokens::BORDER_CONTROL;
    match stop {
        Some((i, stop)) => {
            let response = ui.interact(button, id, Sense::click());
            swatch::draw(ui.painter(), button, stop.color, edge);
            if response.clicked() {
                to_pick = Some(i);
            }
        }
        None => frame(ui.painter(), button, tokens::RADIUS, tokens::faded(edge, tokens::GOING)),
    }
    if let Some(i) = to_pick {
        state.picked = Some(i);
        color::pick_stop(ui.ctx(), desk, field.at, i, id, on_screen(ui, button));
    }
    place(ui, desk, field, pos2(button.left() - tokens::SPACE_2, bar), (&mut state, &shown));
    ui.ctx().data_mut(|d| d.insert_temp(slot, state));
}

fn x_of(strip: Rect, at: f64) -> f32 {
    strip.left() + strip.width() * at as f32
}

/// `taken` = the stop he pressed; none = a new one where he pressed, when that was on the strip.
fn work(
    desk: &mut Desk,
    field: &Field<'_>,
    strip: Rect,
    grip: Grip,
    taken: Option<usize>,
    state: &mut State,
    now: &Arc<Gradient>,
) -> Result<(), app_project::EditError> {
    let along = |at: Pos2| f64::from((at.x - strip.left()) / strip.width());
    match grip {
        Grip::No => {}
        Grip::Pressed(at) if taken.is_none() && !strip.contains(at) => {}
        Grip::Pressed(_) if follows(desk, field.at) => desk.say("reason.follows_another"),
        Grip::Pressed(at) => {
            let (start, stop) = match taken {
                Some(stop) => (Arc::clone(now), stop),
                None => {
                    let (new, stop) = now.with_new_stop(along(at), between(desk, field.at));
                    let new = Arc::new(new);
                    put(desk, field, true, Value::Gradient(Arc::clone(&new)));
                    (new, stop)
                }
            };
            state.picked = Some(stop);
            state.held = Some((start, stop));
        }
        Grip::Moved(at) => {
            let Some((start, stop)) = &state.held else { return Ok(()) };
            let (moved, new) = start.with_stop_at(*stop, along(at));
            let outside = (at.y - strip.bottom()).abs() > OUTSIDE;
            let without = start.without_stop(*stop).filter(|_| outside);
            state.going = without.as_ref().and_then(|_| moved.stops.get(new).copied());
            state.picked = without.is_none().then_some(new);
            put(desk, field, true, Value::Gradient(without.unwrap_or(moved).into()));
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
    response: &Response,
    state: &mut State,
    now: &Gradient,
    to_pick: &mut Option<usize>,
) {
    touched_with(ui, desk, field, response, None, |m, desk| {
        let mut row = |label: &str, grey: bool| {
            m.row(&Row { words: app_labels::text(label), grey, ..Row::default() }) == Pointed::Chosen
        };
        let without = state.asked.and_then(|stop| now.without_stop(stop));
        let mut new = None;
        if row("menu.delete_stop", without.is_none()) {
            state.picked = None;
            new = without;
        }
        if row("menu.stop_color", state.asked.is_none()) {
            *to_pick = state.asked;
        }
        if row("menu.flip", false) {
            state.picked = state.picked.map(|i| now.stops.len().saturating_sub(i + 1));
            new = Some(now.flipped());
        }
        if row("menu.spread_evenly", now.stops.len() < 3) {
            new = Some(now.spread_evenly());
        }
        if let Some(new) = new {
            put(desk, field, false, Value::Gradient(new.into()));
        }
        m.line();
    });
}

/// Where the picked stop is, 0 to 100.
fn place(ui: &mut Ui, desk: &mut Desk, field: &Field<'_>, right: Pos2, (state, now): (&mut State, &Gradient)) {
    let shown = state.picked.and_then(|i| now.stops.get(i)).map(|s| s.at * 100.0);
    let numbers = Boxed { label: "ramp.place", shown, most: 100.0, decimals: 1 };
    let (_, to) = numbers.show(ui, desk, field.id.with("place"), right);
    let (Some(stop), Some(to)) = (state.picked, to) else { return };
    let (going, to) = match to {
        To::Going(to) => (true, to),
        To::Typed(to) => (false, to),
    };
    let (new, stop) = now.with_stop_at(stop, to / 100.0);
    state.picked = Some(stop);
    put(desk, field, going, Value::Gradient(new.into()));
}

/// The gradient from side to side, with a colour for every pixel.
fn draw_strip(painter: &Painter, rect: Rect, now: &Gradient, between: Between) {
    if now.stops.iter().any(|s| s.color[3] < 1.0) {
        checker(painter, rect);
    }
    let steps = rect.width().round().max(1.0) as u32;
    let color = |i: u32| tokens::picked(now.color_at(f64::from(i) / f64::from(steps), between));
    painter.add(across(rect, &(0..=steps).map(color).collect::<Vec<_>>()));
}

fn draw_stops(painter: &Painter, strip: Rect, under: Rect, now: &Gradient, state: &State) {
    let tile = |at: f64| {
        let left = (x_of(strip, at) - tokens::STOP / 2.0).round();
        Rect::from_min_size(pos2(left, under.top()), vec2(tokens::STOP, tokens::STOP))
    };
    for (i, stop) in now.stops.iter().enumerate() {
        let on = state.picked == Some(i);
        let edge = if on { tokens::ACCENT } else { tokens::TEXT_MUTED };
        if on {
            frame(painter, tile(stop.at).expand(tokens::HAIRLINE), tokens::RADIUS, edge);
        }
        swatch::draw(painter, tile(stop.at), stop.color, edge);
    }
    if let Some(stop) = state.going {
        let [r, g, b, a] = stop.color;
        let faint = [r, g, b, a * f64::from(tokens::GOING)];
        swatch::draw(painter, tile(stop.at), faint, tokens::faded(tokens::ACCENT, tokens::GOING));
    }
}

pub(super) fn small(ui: &Ui, desk: &mut Desk, field: &Field<'_>, rect: Rect, now: &Gradient) {
    let between = between(desk, field.at);
    small_picture(ui, desk, field, rect, |painter, rect| draw_strip(painter, rect, now, between));
}
