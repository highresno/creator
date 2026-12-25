//! What Windows usually draws around a window: the bar he moves it by, the three buttons, and edges that make it larger
//! or smaller. The app has no frame of its own from Windows, so that all of it stands on the one line at the top.

use crate::buttons::tip;
use crate::cursors::{self, Along};
use crate::icons::icon;
use crate::tokens;
use app_labels::text as label;
use egui::{
    Area, Context, Id, Order, PointerButton, Rect, Response, Sense, Ui, ViewportCommand, pos2, vec2,
    viewport::ResizeDirection,
};

const BAR: &str = "window_bar";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    Minimize,
    Maximize,
    Close,
}

const BUTTONS: [(&str, Does); 3] =
    [("window_minimize", Does::Minimize), ("window_maximize", Does::Maximize), ("window_close", Does::Close)];

const EDGES: [(&str, ResizeDirection, Along); 8] = [
    ("window_north", ResizeDirection::North, Along::Down),
    ("window_south", ResizeDirection::South, Along::Down),
    ("window_west", ResizeDirection::West, Along::Across),
    ("window_east", ResizeDirection::East, Along::Across),
    ("window_north_west", ResizeDirection::NorthWest, Along::Falling),
    ("window_south_east", ResizeDirection::SouthEast, Along::Falling),
    ("window_north_east", ResizeDirection::NorthEast, Along::Rising),
    ("window_south_west", ResizeDirection::SouthWest, Along::Rising),
];

fn is_maximized(ctx: &Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

fn change_size(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized(ctx)));
}

/// Where nothing stands on the bar he takes hold of the window, and a double-click fills the screen or goes back.
pub fn bar(ui: &Ui, rect: Rect) -> Response {
    let response = ui.interact(rect, Id::unique(BAR), Sense::click_and_drag());
    if response.drag_started_by(PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        change_size(ui.ctx());
    }
    response
}

/// Minimize, maximize and close in the corner. Gives the room that is left for the rest of the bar.
pub fn buttons(ui: &Ui, bar: Rect) -> Rect {
    let mut right = bar.right();
    for (name, does) in BUTTONS.into_iter().rev() {
        let rect = Rect::from_min_max(pos2(right - tokens::WINDOW_BUTTON, bar.top()), pos2(right, bar.bottom()));
        right = rect.left();
        let response = ui.interact(rect, Id::unique(name), Sense::click());
        let (sign, words) = match does {
            Does::Minimize => ("window_minimize", "window.minimize"),
            Does::Maximize if is_maximized(ui.ctx()) => ("window_restore", "menu.restore"),
            Does::Maximize => ("window_maximize", "menu.maximize"),
            Does::Close => ("close", "menu.close"),
        };
        if response.hovered() {
            ui.painter().rect_filled(rect, tokens::SQUARE, tokens::surface_overlay());
        }
        let color = match response.hovered() {
            true if does == Does::Close => tokens::DANGER,
            true => tokens::TEXT,
            false => tokens::TEXT_MUTED,
        };
        icon(ui.painter(), sign, rect.center(), tokens::ICON_SMALL, color);
        if tip(response, label(words), None).clicked() {
            match does {
                Does::Minimize => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                Does::Maximize => change_size(ui.ctx()),
                Does::Close => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            }
        }
    }
    bar.with_max_x(right)
}

/// Thin strips along the window, over all the panels. A window that fills the screen has none.
pub fn edges(ctx: &Context) {
    if is_maximized(ctx) {
        return;
    }
    let window = ctx.content_rect();
    for (name, way, along) in EDGES {
        let rect = strip(window, way);
        let area = Area::new(Id::unique(name).with("area")).order(Order::Foreground).fixed_pos(rect.min);
        let response =
            area.constrain(false).show(ctx, |ui| ui.interact(rect, Id::unique(name), Sense::click_and_drag())).inner;
        if response.hovered() || response.is_pointer_button_down_on() {
            cursors::scale(ctx, along);
        }
        // At once: from here on Windows follows the pointer.
        if response.is_pointer_button_down_on() && ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(way));
        }
    }
}

fn strip(window: Rect, way: ResizeDirection) -> Rect {
    let (thin, corner) = (tokens::WINDOW_EDGE, 2.0 * tokens::WINDOW_EDGE);
    let across = window.shrink2(vec2(corner, 0.0));
    let down = window.shrink2(vec2(0.0, corner));
    let square = vec2(corner, corner);
    match way {
        ResizeDirection::North => across.with_max_y(window.top() + thin),
        ResizeDirection::South => across.with_min_y(window.bottom() - thin),
        ResizeDirection::West => down.with_max_x(window.left() + thin),
        ResizeDirection::East => down.with_min_x(window.right() - thin),
        ResizeDirection::NorthWest => Rect::from_min_size(window.min, square),
        ResizeDirection::SouthEast => Rect::from_min_size(window.max - square, square),
        ResizeDirection::NorthEast => Rect::from_min_size(window.right_top() - vec2(square.x, 0.0), square),
        ResizeDirection::SouthWest => Rect::from_min_size(window.left_bottom() - vec2(0.0, square.y), square),
    }
}

/// He presses on the frame of the window. That is not a click beside what stands open.
pub fn is_held(ctx: &Context) -> bool {
    let names = [BAR].into_iter().chain(BUTTONS.map(|b| b.0)).chain(EDGES.map(|e| e.0));
    names.into_iter().any(|name| ctx.read_response(Id::unique(name)).is_some_and(|r| r.is_pointer_button_down_on()))
}
