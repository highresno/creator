//! Dragging something to a new place in its list. The ONE way to do that, for rows, tabs and tiles.
//!
//! Each picture the panel says where everything stands ([`run`]), draws each thing where it is told, and lets each be
//! [`grab`]bed. The others slide aside, a dashed frame shows where it lands, Esc or the right button puts it back. The
//! panel makes the change when it is let go, as one step.

use crate::paint::ghost;
use crate::{keys, tokens};
use egui::{Context, Id, PointerButton, Pos2, Rect, Response, Ui, Vec2, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Along {
    /// Tabs, column heads.
    X,
    /// Rows.
    Y,
    /// Tiles that all have the same size.
    Grid,
}

/// Where to draw everything now.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    /// One for each of the places that were given.
    pub places: Vec<Rect>,
    /// Those on their way, to be drawn last.
    pub carried: Vec<usize>,
    /// He let go: the numbers of all things in their new order.
    pub dropped: Option<Vec<usize>>,
}

#[derive(Debug, Clone)]
struct Carry {
    list: Id,
    /// The one under the pointer, and where in it he took hold.
    grabbed: usize,
    hold: Vec2,
    from: Pos2,
    moving: bool,
    carried: Vec<usize>,
}

fn slot() -> Id {
    Id::unique("carried_to_a_new_order")
}

fn carry(ctx: &Context) -> Option<Carry> {
    ctx.data(|d| d.get_temp::<Carry>(slot()))
}

/// What of this list is on its way, for a second place it can be dropped on (a bin, another panel).
pub fn carried(ctx: &Context, list: Id) -> Option<Vec<usize>> {
    carry(ctx).filter(|c| c.list == list && c.moving).map(|c| c.carried)
}

/// Something of this list is held, also before it has moved: then the list needs [`run`].
pub fn is_held(ctx: &Context, list: Id) -> bool {
    carry(ctx).is_some_and(|c| c.list == list)
}

/// It was dropped somewhere else: this list stays as it was.
pub fn stop(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Carry>(slot()));
}

/// Lets number `index` be dragged. `response` is that of the whole thing and must sense drags. `picked` = those that
/// come along when it is one of them.
pub fn grab(list: Id, response: &Response, index: usize, picked: &[usize]) {
    let pressed = response.ctx.input(|i| i.pointer.button_pressed(PointerButton::Primary));
    if !pressed || !response.is_pointer_button_down_on() {
        return;
    }
    let Some(from) = response.interact_pointer_pos() else { return };
    let mut carried = if picked.contains(&index) { picked.to_vec() } else { vec![index] };
    carried.sort_unstable();
    let hold = from - response.rect.min;
    response.ctx.data_mut(|d| {
        d.insert_temp(slot(), Carry { list, grabbed: index, hold, from, moving: false, carried });
    });
}

/// `rects` = where everything stands when nothing is dragged, in order.
pub fn run(ui: &Ui, list: Id, along: Along, rects: &[Rect]) -> Order {
    let still = |dropped| Order { places: rects.to_vec(), carried: Vec::new(), dropped };
    let ctx = ui.ctx();
    let Some(mut now) = carry(ctx).filter(|c| c.list == list) else { return still(None) };
    let pointer = ctx.pointer_latest_pos().unwrap_or(now.from);
    now.moving |= pointer.distance(now.from) > tokens::SORT_STARTS;
    let known = now.carried.iter().all(|i| *i < rects.len());
    let let_go = !ctx.input(|i| i.pointer.primary_down());
    if !known || keys::cancelled(ctx) || (let_go && !now.moving) {
        stop(ctx);
        return settle(ui, list, rects.len(), still(None));
    }
    let (Some(home), true) = (rects.get(now.grabbed).copied(), now.moving) else {
        ctx.data_mut(|d| d.insert_temp(slot(), now));
        return still(None);
    };
    let order = new_order(along, rects, &now, pointer);
    if let_go {
        stop(ctx);
        let changed = order.iter().enumerate().any(|(i, n)| i != *n);
        return settle(ui, list, rects.len(), still(changed.then_some(order)));
    }
    let targets = places(along, rects, &order);
    let mut min = pointer - now.hold;
    match along {
        Along::X => min.y = home.top(),
        Along::Y => min.x = home.left(),
        Along::Grid => {}
    }
    let first = targets.get(now.grabbed).map_or(home.min, |r| r.min);
    let mut drawn = Vec::with_capacity(rects.len());
    for (i, (rect, target)) in rects.iter().zip(&targets).enumerate() {
        if now.carried.contains(&i) {
            ghost(ui.painter(), *target);
            drawn.push(target.translate(min - first));
            continue;
        }
        let far = target.min - rect.min;
        let slide = |axis: &str, to| ctx.animate_value_with_time(list.with((axis, i)), to, tokens::SORT_SLIDES);
        drawn.push(rect.translate(vec2(slide("x", far.x), slide("y", far.y))));
    }
    scroll(ui, along, pointer);
    let carried = now.carried.clone();
    ctx.data_mut(|d| d.insert_temp(slot(), now));
    Order { places: drawn, carried, dropped: None }
}

/// Nothing slides any more: the next one starts from where things stand.
fn settle(ui: &Ui, list: Id, count: usize, order: Order) -> Order {
    for i in 0..count {
        let _ = ["x", "y"].map(|axis| ui.ctx().animate_value_with_time(list.with((axis, i)), 0.0, 0.0));
    }
    order
}

/// The others give way when half of them is covered.
fn new_order(along: Along, rects: &[Rect], now: &Carry, pointer: Pos2) -> Vec<usize> {
    let others: Vec<usize> = (0..rects.len()).filter(|i| !now.carried.contains(i)).collect();
    let size = rects.get(now.grabbed).map_or(Vec2::ZERO, Rect::size);
    let moved = Rect::from_min_size(pointer - now.hold, size);
    let passed = |i: usize| {
        let Some(rect) = rects.get(i) else { return false };
        let before = i < now.grabbed;
        match along {
            Along::X if before => rect.center().x <= moved.left(),
            Along::X => rect.center().x < moved.right(),
            Along::Y if before => rect.center().y <= moved.top(),
            Along::Y => rect.center().y < moved.bottom(),
            Along::Grid => false,
        }
    };
    let to = match along {
        Along::Grid => {
            let far = |r: &Rect| r.center().distance_sq(moved.center());
            let near = rects.iter().enumerate().min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
            near.map_or(0, |(i, _)| i).min(others.len())
        }
        _ => others.iter().filter(|i| passed(**i)).count(),
    };
    let (before, after) = others.split_at(to);
    before.iter().chain(&now.carried).chain(after).copied().collect()
}

/// Where each thing stands in this order.
fn places(along: Along, rects: &[Rect], order: &[usize]) -> Vec<Rect> {
    let mut out = rects.to_vec();
    let mut at = rects.first().map_or(Pos2::ZERO, |r| r.min);
    let gap = match rects {
        [a, b, ..] if along == Along::X => b.left() - a.right(),
        [a, b, ..] => b.top() - a.bottom(),
        _ => 0.0,
    };
    for (place, thing) in order.iter().enumerate() {
        let (Some(own), Some(slot)) = (rects.get(*thing), rects.get(place)) else { continue };
        let min = if along == Along::Grid { slot.min } else { at };
        if let Some(rect) = out.get_mut(*thing) {
            *rect = Rect::from_min_size(min, own.size());
        }
        match along {
            Along::X => at.x += own.width() + gap,
            Along::Y => at.y += own.height() + gap,
            Along::Grid => {}
        }
    }
    out
}

/// Near an edge the list scrolls, faster the nearer.
fn scroll(ui: &Ui, along: Along, pointer: Pos2) {
    let seen = ui.clip_rect();
    let push = |at: f32, low: f32, high: f32| {
        let near = |far: f32| (1.0 - far / tokens::SORT_SCROLLS).clamp(0.0, 1.0);
        (near(at - low) - near(high - at)) * STEP
    };
    let by = match along {
        Along::X => vec2(push(pointer.x, seen.left(), seen.right()), 0.0),
        _ => vec2(0.0, push(pointer.y, seen.top(), seen.bottom())),
    };
    if by != Vec2::ZERO {
        ui.scroll_with_delta(by);
        ui.ctx().request_repaint();
    }
}

/// The most it scrolls in one picture.
const STEP: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn rows() -> Vec<Rect> {
        (0..4u8).map(|i| Rect::from_min_size(pos2(0.0, f32::from(i) * 24.0), vec2(100.0, 24.0))).collect()
    }

    fn carry(grabbed: usize, carried: &[usize]) -> Carry {
        let (list, hold, from) = (slot(), vec2(5.0, 12.0), Pos2::ZERO);
        Carry { list, grabbed, hold, from, moving: true, carried: carried.to_vec() }
    }

    #[test]
    fn a_row_changes_place_when_half_of_the_next_is_covered() {
        let to = |y| new_order(Along::Y, &rows(), &carry(0, &[0]), pos2(5.0, y));
        assert_eq!(to(23.0), [0, 1, 2, 3]);
        assert_eq!(to(25.0), [1, 0, 2, 3]);
        assert_eq!(to(500.0), [1, 2, 3, 0]);
    }

    #[test]
    fn picked_ones_travel_together_and_the_rest_closes_up() {
        let order = new_order(Along::Y, &rows(), &carry(1, &[1, 3]), pos2(5.0, -20.0));
        assert_eq!(order, [1, 3, 0, 2]);
        let tops: Vec<_> = places(Along::Y, &rows(), &order).iter().map(|r| r.top()).collect();
        assert_eq!(tops, [48.0, 0.0, 72.0, 24.0]);
    }

    #[test]
    fn tiles_go_to_the_nearest_place() {
        let tiles: Vec<_> = [(0.0, 0.0), (50.0, 0.0), (0.0, 50.0)]
            .map(|(x, y)| Rect::from_min_size(pos2(x, y), vec2(40.0, 40.0)))
            .into();
        assert_eq!(new_order(Along::Grid, &tiles, &carry(2, &[2]), pos2(50.0, 10.0)), [0, 2, 1]);
    }
}
