//! The round tool menu, in every panel that has tools. Hold the key, flick towards a tool, let go. A quick tap leaves it
//! open, and then a click picks. The order never changes, so the hand learns the direction.

use crate::paint::{arc, hairline, text};
use crate::tokens::{self, Type};
use crate::{Desk, icons, keys};
use app_commands::keys::key_of;
use egui::{Align2, Area, Context, Id, Order, Pos2, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// The command whose key opens it.
const COMMAND: &str = "tool.menu";

/// How far out things are.
const HUB: f32 = 52.0;
const INNER: [f32; 2] = [58.0, 116.0];
const OUTER: [f32; 2] = [122.0, 166.0];
/// How wide a tool in the outer ring is, and the space between two, in degrees.
const OUTER_STEP: f32 = 17.0;
const GAP: f32 = 1.2;
/// A tap is shorter than this and stays where it began.
const TAP: f64 = 0.25;
const TAP_REACH: f32 = 8.0;
/// Pushed in from the edge of the window, a flick faster than this is counted from where the key went down.
const FLICK: f64 = 0.3;
const FLICK_REACH: f32 = 20.0;
const OPENS_IN: f64 = 0.16;

/// The tools in one direction, each the id of its command. More than one opens an outer ring.
pub type Slot = Vec<&'static str>;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    id: Id,
    /// Where the pointer was, and where the middle is.
    from: Pos2,
    center: Pos2,
    since: f64,
    /// The key is still down.
    held: bool,
    /// The slot whose outer ring is open.
    ring: Option<usize>,
    /// The press that opened it must not pick.
    new: bool,
}

fn state() -> Id {
    Id::unique("the_open_pie")
}

/// The tool last used in a slot is the one it shows.
fn last_used(id: Id, slot: usize) -> Id {
    id.with(("last_used", slot))
}

pub fn any_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Open>(state())).is_some()
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<Open>(state())).is_some_and(|o| o.id == id)
}

pub fn close(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Open>(state()));
}

pub fn open(ctx: &Context, id: Id, at: Pos2) {
    let held = key_of(COMMAND).is_some_and(|key| keys::is_down(ctx, key));
    let since = ctx.input(|i| i.time);
    let open = Open { id, from: at, center: at, since, held, ring: None, new: true };
    ctx.data_mut(|d| d.insert_temp(state(), open));
    ctx.request_repaint();
}

/// What the pointer is over: the slot, its place in the outer ring, and the tool.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hot {
    slot: usize,
    outer: Option<usize>,
    tool: &'static str,
}

struct Pie<'a> {
    slots: &'a [Slot],
    /// The tool each slot shows.
    shown: Vec<&'static str>,
    now: &'a str,
}

/// Draws it when it is open, slots clockwise from the top. The tool he picks is run as a command.
pub fn show(ctx: &Context, desk: &mut Desk, id: Id, slots: &[Slot], now: &str) {
    let Some(mut open) = ctx.data(|d| d.get_temp::<Open>(state())).filter(|o| o.id == id) else { return };
    let window = ctx.content_rect();
    let room = 8.0 + if slots.iter().any(|s| s.len() > 1) { OUTER[1] } else { INNER[1] };
    let fit = |at: f32, from: f32, to: f32| at.min(to - room).max(from + room);
    open.center =
        pos2(fit(open.from.x, window.left(), window.right()), fit(open.from.y, window.top(), window.bottom()));
    let pie = Pie { slots, shown: shown(ctx, id, slots, now), now };
    let (time, at) = ctx.input(|i| (i.time - open.since, i.pointer.latest_pos().unwrap_or(open.from)));
    let mut hot = pie.under(&open, at, time);
    if let Some(Hot { slot, outer: None, .. }) = hot {
        open.ring = Some(slot).filter(|s| slots.get(*s).is_some_and(|s| s.len() > 1));
        // The ring opens as the pointer passes through on its way out.
        hot = pie.under(&open, at, time);
    }
    pie.draw(ctx, &open, hot, time);

    let key = key_of(COMMAND).unwrap_or_default();
    let let_go = open.held && !keys::is_down(ctx, key);
    let tapped = time < TAP && at.distance(open.from) < TAP_REACH;
    let pressed = ctx.input(|i| i.pointer.primary_pressed()) && !open.new;
    let again = !open.held && keys::went_down(ctx, key) && !open.new;
    if keys::cancelled(ctx) || again {
        close(ctx);
    } else if pressed || (let_go && !tapped) {
        close(ctx);
        if let Some(hot) = hot {
            ctx.data_mut(|d| d.insert_temp(last_used(id, hot.slot), hot.tool));
            desk.run(hot.tool);
        }
    } else {
        open.held &= !let_go;
        open.new = false;
        ctx.data_mut(|d| d.insert_temp(state(), open));
    }
}

/// The tool in use, else the one last used there, else the first.
fn shown(ctx: &Context, id: Id, slots: &[Slot], now: &str) -> Vec<&'static str> {
    let one = |(i, slot): (usize, &Slot)| {
        let last = ctx.data(|d| d.get_temp::<&'static str>(last_used(id, i)));
        let known = slot.iter().find(|t| **t == now).or_else(|| slot.iter().find(|t| Some(**t) == last));
        known.or(slot.first()).copied().unwrap_or_default()
    };
    slots.iter().enumerate().map(one).collect()
}

fn away(center: Pos2, radius: f32, degrees: f32) -> Pos2 {
    center + Vec2::angled(degrees.to_radians()) * radius
}

/// How far it is from one direction to another, the short way round.
fn between(a: f32, b: f32) -> f32 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

impl Pie<'_> {
    fn width(&self) -> f32 {
        360.0 / self.slots.len().max(1) as f32
    }

    fn middle(&self, slot: usize) -> f32 {
        slot as f32 * self.width() - 90.0
    }

    /// Where the outer ring of a slot begins.
    fn ring_start(&self, slot: usize) -> f32 {
        let count = self.slots.get(slot).map_or(0, Vec::len) as f32;
        self.middle(slot) - (count * OUTER_STEP + (count - 1.0) * GAP) / 2.0
    }

    fn under(&self, open: &Open, at: Pos2, time: f64) -> Option<Hot> {
        let flick = open.held && open.center.distance(open.from) > 1.0 && time < FLICK;
        let by = at - if flick { open.from } else { open.center };
        let (far, angle) = (by.length(), by.angle().to_degrees());
        if far < if flick { FLICK_REACH } else { INNER[0] - 10.0 } {
            return None;
        }
        if let Some(slot) = open.ring.filter(|_| far > INNER[1] + 2.0 && far < OUTER[1] + 30.0) {
            let place = ((angle - self.ring_start(slot)).rem_euclid(360.0) / (OUTER_STEP + GAP)) as usize;
            if let Some(tool) = self.slots.get(slot).and_then(|s| s.get(place)) {
                return Some(Hot { slot, outer: Some(place), tool });
            }
        }
        if !open.held && far > INNER[1] + 24.0 {
            return None;
        }
        let turn = |slot: usize| between(angle, self.middle(slot));
        let slot = (0..self.slots.len()).min_by(|a, b| turn(*a).total_cmp(&turn(*b)))?;
        Some(Hot { slot, outer: None, tool: self.shown.get(slot)? })
    }

    fn draw(&self, ctx: &Context, open: &Open, hot: Option<Hot>, time: f64) {
        let part = (time / OPENS_IN).clamp(0.0, 1.0) as f32;
        let grown = 1.0 - (1.0 - part).powi(3);
        if part < 1.0 {
            ctx.request_repaint();
        }
        let window = ctx.content_rect();
        let area = Area::new(open.id.with("pie")).order(Order::Foreground).fixed_pos(window.min).constrain(false);
        area.show(ctx, |ui| {
            // It takes every click in the window while it is open.
            ui.allocate_rect(window, Sense::click_and_drag());
            ui.set_opacity(grown);
            self.inner_ring(ui, open.center, hot, 0.9 + 0.1 * grown);
            self.outer_ring(ui, open, hot);
            self.hub(ui, open.center, hot);
        });
    }

    fn inner_ring(&self, ui: &Ui, center: Pos2, hot: Option<Hot>, size: f32) {
        let painter = ui.painter();
        painter.circle(center, (INNER[1] + 6.0) * size, tokens::menu(), hairline(tokens::menu_border()));
        for (i, (slot, tool)) in self.slots.iter().zip(&self.shown).enumerate() {
            let look = (slot.contains(&self.now), hot.is_some_and(|h| h.slot == i));
            let (middle, half) = (self.middle(i), (self.width() - GAP) / 2.0);
            wedge(ui, center, INNER.map(|r| r * size), [middle - half, middle + half], look);
            let radius = f32::midpoint(INNER[0], INNER[1]) * size;
            icons::icon(painter, &icons::of_command(tool), away(center, radius, middle), 24.0 * size, ink(look));
            if slot.len() > 1 {
                painter.circle_filled(away(center, (INNER[1] - 7.0) * size, middle), 2.0, tokens::TEXT_MUTED);
            }
        }
    }

    fn outer_ring(&self, ui: &Ui, open: &Open, hot: Option<Hot>) {
        let Some((slot, tools)) = open.ring.and_then(|s| Some((s, self.slots.get(s)?))) else { return };
        for (i, tool) in tools.iter().enumerate() {
            let from = self.ring_start(slot) + i as f32 * (OUTER_STEP + GAP);
            let to = from + OUTER_STEP;
            let look = (*tool == self.now, hot.is_some_and(|h| h.outer == Some(i)));
            ui.painter().add(egui::Shape::line(
                arc(open.center, f32::midpoint(OUTER[0], OUTER[1]), [from, to]),
                Stroke::new(OUTER[1] - OUTER[0], tokens::menu()),
            ));
            wedge(ui, open.center, OUTER, [from, to], look);
            if look == (false, false) || look == (false, true) {
                edge(ui, open.center, OUTER, [from, to], hairline(tokens::menu_border()));
            }
            let at = away(open.center, f32::midpoint(OUTER[0], OUTER[1]), f32::midpoint(from, to));
            icons::icon(ui.painter(), &icons::of_command(tool), at, 21.0, ink(look));
        }
    }

    /// The name of the tool the pointer is over, else of the one in use, and its key.
    fn hub(&self, ui: &Ui, center: Pos2, hot: Option<Hot>) {
        let painter = ui.painter();
        painter.circle(center, HUB, tokens::surface(), hairline(tokens::menu_border()));
        let in_use = self.slots.iter().flatten().find(|t| **t == self.now);
        let Some(tool) = hot.map(|h| h.tool).or(in_use.copied()).or(self.shown.first().copied()) else { return };
        let key = format!("pie.{tool}");
        let name = app_labels::text(&key);
        let words: Vec<_> = name.split(' ').collect();
        let mut lines = match words.split_at_checked(2) {
            Some((first, rest)) if !rest.is_empty() => {
                vec![(first.join(" "), Type::MenuStrong), (rest.join(" "), Type::MenuStrong)]
            }
            _ => vec![(name.to_owned(), Type::MenuStrong)],
        };
        lines.extend(key_of(tool).map(|k| (k.to_owned(), Type::Number)));
        let top = -(lines.len() as f32 - 1.0) * LINE / 2.0;
        for (i, (words, look)) in lines.into_iter().enumerate() {
            let color = if look == Type::Number { tokens::TEXT_MUTED } else { tokens::TEXT };
            text(painter, center + vec2(0.0, top + i as f32 * LINE), Align2::CENTER_CENTER, words, look, color);
        }
    }
}

/// From one line in the hub to the next.
const LINE: f32 = 17.0;

/// `(in use, under the pointer)`
type State = (bool, bool);

fn ink(state: State) -> egui::Color32 {
    match state {
        (true, _) => tokens::accent(),
        (_, true) => tokens::TEXT,
        _ => tokens::TEXT_MUTED,
    }
}

fn wedge(ui: &Ui, center: Pos2, [near, far]: [f32; 2], angles: [f32; 2], state: State) {
    let fill = match state {
        (true, true) => tokens::mix(tokens::accent(), tokens::TINT_HOVER, tokens::menu()),
        (true, false) => tokens::mix(tokens::accent(), tokens::TINT, tokens::menu()),
        (false, true) => tokens::menu_hover(),
        (false, false) => return,
    };
    let path = arc(center, f32::midpoint(near, far), angles);
    ui.painter().add(egui::Shape::line(path, Stroke::new(far - near, fill)));
    if state.0 {
        edge(ui, center, [near, far], angles, hairline(tokens::faded(tokens::accent(), tokens::TINT_EDGE)));
    }
}

fn edge(ui: &Ui, center: Pos2, [near, far]: [f32; 2], angles: [f32; 2], line: Stroke) {
    let mut points = arc(center, far, angles);
    points.extend(arc(center, near, angles).into_iter().rev());
    ui.painter().add(egui::Shape::closed_line(points, line));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(held: bool, center: Pos2) -> Open {
        Open { id: Id::unique("t"), from: Pos2::ZERO, center, since: 0.0, held, ring: None, new: false }
    }

    #[test]
    fn a_direction_is_a_tool() {
        let slots = [vec!["a"], vec!["b", "c", "d"], vec!["e"], vec!["f"]];
        let pie = Pie { slots: &slots, shown: vec!["a", "c", "e", "f"], now: "a" };
        let tool = |o: &Open, x: f32, y: f32| pie.under(o, pos2(x, y), 1.0).map(|h| h.tool);
        let held = open(true, Pos2::ZERO);
        assert_eq!(tool(&held, 5.0, 5.0), None);
        assert_eq!(tool(&held, 3.0, -90.0), Some("a"));
        assert_eq!(tool(&held, 90.0, 3.0), Some("c"));
        assert_eq!(tool(&held, -400.0, 3.0), Some("f"));
        assert_eq!(tool(&open(false, Pos2::ZERO), -400.0, 3.0), None, "a click far outside closes it");
        let ring = Open { ring: Some(1), ..held };
        assert_eq!(tool(&ring, 140.0, 0.0), Some("c"));
        assert_eq!(tool(&ring, 135.0, -45.0), Some("b"));
        assert_eq!(tool(&ring, 135.0, 45.0), Some("d"));
    }

    #[test]
    fn pushed_in_from_the_edge_a_flick_counts_from_the_key() {
        let slots = [vec!["a"], vec!["b"], vec!["c"], vec!["d"]];
        let pie = Pie { slots: &slots, shown: vec!["a", "b", "c", "d"], now: "a" };
        let pushed = open(true, pos2(124.0, 124.0));
        assert_eq!(pie.under(&pushed, pos2(30.0, 0.0), 0.1).map(|h| h.tool), Some("b"));
        assert_eq!(pie.under(&pushed, pos2(124.0, 60.0), 1.0).map(|h| h.tool), Some("a"));
    }
}
