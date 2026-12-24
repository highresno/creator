//! What happens from he takes hold of an edge, a corner, a head or a window until he lets go. The layout follows all the
//! way; when he lets go it is one step, and Esc or the right button puts it all back.

use super::layouts::{Layout, LayoutStep};
use super::places::{self, AreaAt, DividerAt, Places};
use super::tree::{Arrangement, Drop, EDGE_PART, Side};
use super::{Docking, window_id};
use app_commands::keys::Panel;
use app_ui_kit::panel::{name_of, sign_of};
use app_ui_kit::{Context, LayerId, Order, Painter, Pos2, Rect, Vec2, keys, landing, tokens, vec2};

pub(super) enum Drag {
    /// The space between panels, and those that go on in the same line.
    Edge { line: Vec<DividerAt>, off: f32, before: Arrangement },
    /// An edge of a window that floats: -1, 0 or 1 across and down.
    Size { id: u32, side: [i8; 2], from: Rect, start: Pos2, before: Arrangement },
    /// A window that floats, by its head.
    Window { panel: Panel, id: u32, grab: Vec2, before: Arrangement },
    /// An area, or only one of its tabs, on its way to a new place.
    Panel { panel: Panel, only_tab: bool },
    /// Pulled in it cuts the panel in two, pulled out over a neighbour it takes that one's room.
    Corner { panel: Panel, start: Pos2, left: bool, top: bool, swap: bool },
}

/// What letting go here does.
enum End {
    Nothing,
    Dock(Drop),
    Float([f32; 4]),
    Split { across: bool, part: f32, new_first: bool },
    Join(Panel),
}

/// The size of a window made by letting go of a panel, in parts of the room.
const LOOSE: [f32; 2] = [0.3, 0.45];
/// A little beside a place counts too.
const NEAR: f32 = 3.0;

impl Drag {
    /// With Shift the panel is torn off, with Ctrl it changes places.
    pub fn corner(
        layout: &mut Layout,
        ctx: &Context,
        at: &AreaAt,
        panel: Panel,
        start: Pos2,
        (left, top): (bool, bool),
    ) -> Self {
        let room = ctx.content_rect();
        if keys::loose(ctx) && at.tree == 0 {
            let before = layout.now.clone();
            let place = [start.x / room.width(), start.y / room.height(), LOOSE[0], LOOSE[1]];
            if let Some(id) = layout.now.float(panel, false, place) {
                let grab = vec2(LOOSE[0] * room.width() / 2.0, tokens::CONTROL / 2.0);
                return Self::Window { panel, id, grab, before };
            }
        }
        Self::Corner { panel, start, left, top, swap: keys::in_steps(ctx) }
    }
}

pub(super) fn go_on(docking: &mut Docking, ctx: &Context, places: &Places, room: Rect) {
    let Some(drag) = docking.drag.take() else { return };
    let Some(pointer) = ctx.pointer_latest_pos() else { return };
    if keys::cancelled(ctx) {
        if let Drag::Edge { before, .. } | Drag::Size { before, .. } | Drag::Window { before, .. } = drag {
            docking.layouts.current().now = before;
        }
        return;
    }
    let let_go = !ctx.input(|i| i.pointer.primary_down());
    let now = &mut docking.layouts.current().now;
    let end = match &drag {
        Drag::Edge { line, off, .. } => {
            move_edge(now, ctx, places, line, pointer, *off);
            End::Nothing
        }
        Drag::Size { id, side, from, start, .. } => {
            let rect = resized(*from, *side, pointer - *start);
            put_window(now, *id, places::window_place(rect, room));
            End::Nothing
        }
        Drag::Window { panel, id, grab, .. } => {
            if let Some(window) = now.floating.iter().find(|w| w.id == *id) {
                let [_, _, w, h] = window.place;
                let rect = Rect::from_min_size(pointer - *grab, vec2(w * room.width(), h * room.height()));
                put_window(now, *id, places::kept_inside(places::window_place(rect, room), room));
            }
            ctx.move_to_top(LayerId::new(Order::Middle, window_id(*id)));
            carry(docking, ctx, places, room, (*panel, false, true), pointer)
        }
        Drag::Panel { panel, only_tab } => carry(docking, ctx, places, room, (*panel, *only_tab, false), pointer),
        Drag::Corner { panel, start, left, top, swap } => match places.area(*panel) {
            Some(at) if *swap => change_places(docking, ctx, places, at, pointer),
            Some(at) => pull_corner(docking, ctx, places, (at, *start, [*left, *top]), pointer),
            None => End::Nothing,
        },
    };
    if !let_go {
        docking.drag = Some(drag);
        return;
    }
    let layout = docking.layouts.current();
    let (panel, only_tab, before) = match drag {
        Drag::Edge { before, .. } | Drag::Size { before, .. } => {
            layout.remember(LayoutStep::Resize, before);
            return;
        }
        Drag::Window { panel, before, .. } => (panel, false, before),
        Drag::Panel { panel, only_tab } => (panel, only_tab, layout.now.clone()),
        Drag::Corner { panel, .. } => (panel, false, layout.now.clone()),
    };
    let step = match end {
        // A window was moved.
        End::Nothing => LayoutStep::Resize,
        End::Dock(drop) => {
            layout.now.dock(panel, only_tab, drop);
            if matches!(drop, Drop::Swap(_)) { LayoutStep::Swap } else { LayoutStep::Dock }
        }
        End::Float(place) => {
            layout.now.float(panel, only_tab, place);
            LayoutStep::Float
        }
        End::Split { across, part, new_first } => {
            layout.now.split(panel, across, part, new_first);
            LayoutStep::Split
        }
        End::Join(gone) => {
            layout.now.join(panel, gone);
            LayoutStep::Join
        }
    };
    layout.remember(step, before);
}

fn move_edge(now: &mut Arrangement, ctx: &Context, places: &Places, line: &[DividerAt], pointer: Pos2, off: f32) {
    let moving = if keys::alone(ctx) { &line[..line.len().min(1)] } else { line };
    let Some(first) = moving.first() else { return };
    let mut at = if first.across { pointer.x } else { pointer.y } - off;
    if keys::in_steps(ctx) {
        at = places.snapped(first, moving, at);
    }
    let reach = moving.iter().map(DividerAt::reach);
    let [least, most] = reach.fold([f32::MIN, f32::MAX], |all, r| [all[0].max(r[0]), all[1].min(r[1])]);
    let at = at.min(most).max(least);
    for divider in moving {
        if let Some(split) = now.tree(divider.tree).and_then(|t| t.nth_split(divider.split)) {
            split.part = divider.part_at(at);
        }
    }
}

fn resized(from: Rect, side: [i8; 2], by: Vec2) -> Rect {
    let [least_w, least_h] = places::window_least();
    let mut rect = from;
    match side[0] {
        -1 => rect.min.x = (from.left() + by.x).min(from.right() - least_w),
        1 => rect.max.x = (from.right() + by.x).max(from.left() + least_w),
        _ => {}
    }
    match side[1] {
        -1 => rect.min.y = (from.top() + by.y).min(from.bottom() - least_h),
        1 => rect.max.y = (from.bottom() + by.y).max(from.top() + least_h),
        _ => {}
    }
    rect
}

fn put_window(now: &mut Arrangement, id: u32, place: [f32; 4]) {
    if let Some(window) = now.floating.iter_mut().find(|w| w.id == id) {
        window.place = place;
    }
}

/// Shows the places where a panel can be let go. With Shift it floats where it is.
fn carry(
    docking: &mut Docking,
    ctx: &Context,
    places: &Places,
    room: Rect,
    (panel, only_tab, in_window): (Panel, bool, bool),
    pointer: Pos2,
) -> End {
    let painter = landing::over_all(ctx);
    let own_tree = places.area(panel).map(|a| a.tree).filter(|_| in_window);
    let under = docking.area_under(ctx, places, pointer, own_tree).cloned();
    let now = &docking.layouts.current().now;
    let can = in_window || now.can_leave(panel, only_tab);
    let mut spots: Vec<(Pos2, Drop, Rect)> = Vec::new();
    let mine = |a: &AreaAt| a.area.tabs.contains(&panel);
    if let Some(at) = under.filter(|a| !mine(a) || (only_tab && a.area.tabs.len() > 1)) {
        // Beside its own area the tab goes beside one of those that stay.
        let there = at.area.tabs.iter().copied().find(|t| *t != panel).unwrap_or(panel);
        let step = tokens::TILE + tokens::SPACE_1;
        if can {
            let beside = |side| (at.rect.center() + step * toward(side), Drop::Beside(there, side));
            spots.extend(Side::ALL.map(beside).map(|(p, d)| (p, d, at.rect)));
        }
        if !only_tab && !mine(&at) && !in_window {
            spots.push((at.rect.center(), Drop::Swap(there), at.rect));
        }
    }
    if can {
        let far = tokens::TILE / 2.0 + 2.0 * tokens::AREA_GAP;
        let edge = |side| {
            let half = room.size() / 2.0 - vec2(far, far);
            (room.center() + toward(side) * half, Drop::Edge(side), room)
        };
        spots.extend(Side::ALL.map(edge));
    }
    let mut end = End::Nothing;
    for (at, drop, _) in &spots {
        let place = Rect::from_center_size(*at, Vec2::splat(tokens::TILE + 2.0 * NEAR));
        if place.contains(pointer) {
            end = End::Dock(*drop);
        }
    }
    if let End::Dock(drop) = &end
        && let Some((_, _, rect)) = spots.iter().find(|(_, d, _)| d == drop)
    {
        let (rect, sign, words) = landing_of(*drop, *rect);
        landing::field(&painter, rect, &sign, app_labels::text(&words));
    }
    for (at, drop, _) in &spots {
        landing::target(&painter, *at, &sign_of_drop(*drop), matches!(&end, End::Dock(d) if d == drop));
    }
    if in_window {
        return end;
    }
    landing::carried(&painter, pointer, sign_of(panel), name_of(panel));
    if matches!(end, End::Nothing) && can && keys::loose(ctx) {
        let size = vec2(LOOSE[0] * room.width(), LOOSE[1] * room.height());
        let rect = Rect::from_min_size(pointer - vec2(size.x / 2.0, tokens::CONTROL / 2.0), size);
        return End::Float(places::kept_inside(places::window_place(rect, room), room));
    }
    end
}

fn toward(side: Side) -> Vec2 {
    match side {
        Side::Left => vec2(-1.0, 0.0),
        Side::Right => vec2(1.0, 0.0),
        Side::Top => vec2(0.0, -1.0),
        Side::Bottom => vec2(0.0, 1.0),
    }
}

fn sign_of_drop(drop: Drop) -> String {
    match drop {
        Drop::Beside(_, side) => format!("side_{}", side.code()),
        Drop::Edge(side) => format!("edge_{}", side.code()),
        Drop::Swap(_) => "swap".to_owned(),
    }
}

/// The room it gets, its sign and its words.
fn landing_of(drop: Drop, rect: Rect) -> (Rect, String, String) {
    let (rect, words) = match drop {
        Drop::Beside(_, side) => (places::side_of(rect, side, 0.5), format!("landing.{}", side.code())),
        Drop::Edge(side) => (places::side_of(rect, side, EDGE_PART), format!("landing.edge_{}", side.code())),
        Drop::Swap(_) => (rect, "landing.swap".to_owned()),
    };
    (rect, sign_of_drop(drop), words)
}

fn change_places(docking: &mut Docking, ctx: &Context, places: &Places, at: &AreaAt, pointer: Pos2) -> End {
    let Some(other) = docking.area_under(ctx, places, pointer, None).filter(|o| *o != at) else { return End::Nothing };
    let painter = landing::over_all(ctx);
    landing::field(&painter, other.rect, "swap", app_labels::text("landing.swap"));
    End::Dock(Drop::Swap(other.area.panel()))
}

fn pull_corner(
    docking: &mut Docking,
    ctx: &Context,
    places: &Places,
    (at, start, [left, top]): (&AreaAt, Pos2, [bool; 2]),
    pointer: Pos2,
) -> End {
    let painter = landing::over_all(ctx);
    if at.rect.contains(pointer) {
        let by = pointer - start;
        let across = by.x.abs() >= by.y.abs();
        let new = docking.layouts.current().now.free().first().copied();
        return cut_in_two(&painter, ctx, at.rect, (across, if across { left } else { top }), new, pointer);
    }
    let other = docking.area_under(ctx, places, pointer, None).filter(|o| o.tree == at.tree);
    let Some(other) = other else { return End::Nothing };
    if Places::neighbour(at.rect, other.rect).is_none() {
        landing::scrim(&painter, other.rect, "close", app_labels::text("landing.no_join"));
        return End::Nothing;
    }
    landing::scrim(&painter, other.rect, "join", app_labels::text("landing.join"));
    End::Join(other.area.panel())
}

fn cut_in_two(
    painter: &Painter,
    ctx: &Context,
    rect: Rect,
    (across, new_first): (bool, bool),
    new: Option<Panel>,
    pointer: Pos2,
) -> End {
    let gap = tokens::AREA_GAP;
    let (from, size, at) =
        if across { (rect.left(), rect.width(), pointer.x) } else { (rect.top(), rect.height(), pointer.y) };
    let least = tokens::AREA_LEAST[usize::from(!across)];
    let why_not = match new {
        None => Some("landing.none_left"),
        Some(_) if size < 2.0 * least + gap => Some("landing.too_small"),
        Some(_) => None,
    };
    let (None, Some(new)) = (why_not, new) else {
        landing::scrim(painter, rect, "close", app_labels::text(why_not.unwrap_or("landing.too_small")));
        return End::Nothing;
    };
    let at = if keys::in_steps(ctx) { size / 2.0 } else { (at - from).clamp(least, size - least) };
    let (first, line, second) = places::cut(rect, across, at - gap / 2.0);
    landing::field(painter, if new_first { first } else { second }, sign_of(new), name_of(new));
    landing::edge(
        painter,
        Rect::from_center_size(line.center(), if across { vec2(2.0, line.height()) } else { vec2(line.width(), 2.0) }),
    );
    End::Split { across, part: ((at - gap / 2.0) / (size - gap)).clamp(0.0, 1.0), new_first }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_ui_kit::pos2;

    #[test]
    fn a_window_grows_from_the_edge_he_pulls() {
        let from = Rect::from_min_size(pos2(100.0, 100.0), vec2(400.0, 300.0));
        assert_eq!(resized(from, [-1, 0], vec2(-50.0, 9.0)).left(), 50.0);
        let least = resized(from, [1, 1], vec2(-900.0, -900.0));
        assert_eq!((least.min, [least.width(), least.height()]), (from.min, places::window_least()));
    }
}
