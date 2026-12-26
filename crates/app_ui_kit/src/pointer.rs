//! Moving around in a panel, the same in all of them: the wheel zooms, Alt + wheel goes through time, Ctrl + wheel
//! sideways, the middle button takes hold of the view.

use crate::board::on_screen;
use crate::{keys, round};
use egui::{Area, Context, Event, Id, MouseWheelUnit, Order, PointerButton, Pos2, Rect, Response, Sense, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Moved {
    /// So many times larger, around this point.
    Zoom(f32, Pos2),
    /// So many frames.
    Time(f32),
    Pan(Vec2),
}

/// A notch of the wheel makes things this much larger.
const NOTCH: f32 = 1.1;
/// A touchpad or a fine wheel gives pixels: this many are a notch.
const NOTCH_PIXELS: f32 = 100.0;

/// Ctrl and the middle button: how fast it grows when it is dragged to the right or up.
const DRAG_ZOOM: f32 = 0.006;
/// How hard he presses with a pen, 0..1. A mouse is always 1.
pub fn pressure(ui: &Ui) -> f64 {
    let force = |e: &Event| match e {
        Event::Touch { force, .. } => *force,
        _ => None,
    };
    let force = ui.input(|i| i.events.iter().rev().find_map(force));
    f64::from(force.unwrap_or(1.0).clamp(0.0, 1.0))
}

/// How far he has pulled it sideways since the last picture. The screen has no end for it.
pub fn pulled_sideways(ui: &Ui, response: &Response) -> f32 {
    if !response.dragged() {
        return 0.0;
    }
    let size = ui.ctx().layer_transform_from_global(response.layer_id).map_or(1.0, |t| t.scaling);
    round::pulled(ui.ctx(), round::SIDEWAYS).x * size
}

/// Every place the pointer has been since the last picture, with how hard he pressed there. A fast hand gives several.
pub fn trail(ui: &Ui) -> Vec<(Pos2, f64)> {
    let mut hard = 1.0;
    let mut places = Vec::new();
    ui.input(|i| {
        for event in &i.events {
            match event {
                Event::Touch { force: Some(force), .. } => hard = f64::from(force.clamp(0.0, 1.0)),
                Event::PointerMoved(at) => places.push((*at, hard)),
                _ => {}
            }
        }
    });
    places
}

/// What the wheel and the middle button do to a view now, while the pointer is in it.
pub fn moved(ui: &Ui, rect: Rect) -> Option<Moved> {
    let ctx = ui.ctx();
    let screen = on_screen(ui, rect);
    let at = ctx.pointer_latest_pos().filter(|p| screen.contains(*p) && ui.rect_contains_pointer(rect));
    if let Some((by, _)) = held_by_middle(ctx, screen).filter(|(by, _)| *by != Vec2::ZERO) {
        return Some(Moved::Pan(by));
    }
    let at = at?;
    let notches: f32 = ctx.input(|i| {
        let wheel = i.events.iter().filter_map(|e| match e {
            Event::MouseWheel { unit, delta, .. } => Some(match unit {
                MouseWheelUnit::Point => delta.y / NOTCH_PIXELS,
                MouseWheelUnit::Line | MouseWheelUnit::Page => delta.y,
            }),
            _ => None,
        });
        wheel.sum()
    });
    if notches == 0.0 {
        return None;
    }
    Some(if keys::through_time(ctx) {
        Moved::Time(-notches)
    } else if keys::sideways(ctx) {
        Moved::Pan(Vec2::new(notches * NOTCH_PIXELS, 0.0))
    } else {
        Moved::Zoom(NOTCH.powf(notches), at)
    })
}

/// How far the middle button has pulled since the last picture, and where it went down, when that was in here.
fn held_by_middle(ctx: &Context, screen: Rect) -> Option<(Vec2, Pos2)> {
    let (down, from) = ctx.input(|i| (i.pointer.button_down(PointerButton::Middle), i.pointer.press_origin()));
    let from = from.filter(|p| down && screen.contains(*p))?;
    Some((round::pulled(ctx, round::BOTH), from))
}

/// Ctrl and the middle button: so many times larger now, around where it went down. Ask before `moved`.
pub fn zoomed_by_hand(ui: &Ui, rect: Rect) -> Option<(f32, Pos2)> {
    let (by, from) = held_by_middle(ui.ctx(), on_screen(ui, rect)).filter(|_| keys::in_steps(ui.ctx()))?;
    Some((((by.x - by.y) * DRAG_ZOOM).exp(), from))
}

/// The middle button alone: how far it is dragged now, for a view one can walk around in. With a key it moves or zooms the
/// view, as everywhere. Ask before `moved`.
pub fn walked_by_hand(ui: &Ui, rect: Rect) -> Option<Vec2> {
    let held = held_by_middle(ui.ctx(), on_screen(ui, rect)).filter(|_| !keys::moves_view(ui.ctx()));
    held.map(|(by, _)| by)
}

/// Where the left button went down on this, just now. For what must follow the hand from the first pixel.
pub fn pressed(response: &Response) -> Option<Pos2> {
    let now = response.is_pointer_button_down_on() && response.ctx.input(|i| i.pointer.primary_pressed());
    response.interact_pointer_pos().filter(|_| now)
}

/// Did the right button go down in this part now?
pub fn pressed_right(ui: &Ui, rect: Rect) -> bool {
    ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary)) && ui.rect_contains_pointer(rect)
}

/// Nothing outside `open` gets the pointer: something goes on until he clicks, and that click must not do more.
pub fn shield(ctx: &Context, open: Rect) {
    let whole = ctx.content_rect();
    let beside = whole.with_min_y(open.top()).with_max_y(open.bottom());
    let around = [
        whole.with_max_y(open.top()),
        whole.with_min_y(open.bottom()),
        beside.with_max_x(open.left()),
        beside.with_min_x(open.right()),
    ];
    // Commands can begin something in two panels at once.
    let id = Id::unique("shield").with((open.left() as i32, open.top() as i32));
    for (i, rect) in around.into_iter().enumerate().filter(|(_, r)| r.is_positive()) {
        let area = Area::new(id.with(i)).order(Order::Foreground).fixed_pos(rect.min).constrain(false);
        area.show(ctx, |ui| ui.allocate_exact_size(rect.size(), Sense::click_and_drag()));
    }
}

/// In a list the wheel moves it, Shift + wheel sideways, and Ctrl + wheel makes what is in it larger or smaller. The
/// middle button takes hold of it, as everywhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Listed {
    /// Moved by this much.
    By(Vec2),
    /// So many notches larger.
    Size(f32, Pos2),
}

pub fn listed(ui: &Ui, rect: Rect) -> Option<Listed> {
    let at = ui.ctx().pointer_latest_pos().filter(|p| rect.contains(*p) && ui.rect_contains_pointer(rect));
    if at.is_some() && !keys::in_steps(ui.ctx()) {
        // Smooth, and sideways with Shift, is what egui makes of the wheel by itself.
        let by = ui.input(|i| i.smooth_scroll_delta());
        if by != Vec2::ZERO {
            return Some(Listed::By(by));
        }
    }
    match moved(ui, rect)? {
        Moved::Pan(by) if !keys::in_steps(ui.ctx()) => Some(Listed::By(by)),
        // Never while the middle button holds it.
        Moved::Pan(by) if !ui.input(|i| i.pointer.any_down()) => {
            let notches = whole_notches(ui.ctx(), by.x / NOTCH_PIXELS);
            (notches != 0.0).then_some(Listed::Size(notches, at?))
        }
        _ => None,
    }
}

/// A touchpad and a fine wheel give parts of a notch. They are put together until they make a whole one.
fn whole_notches(ctx: &Context, part: f32) -> f32 {
    let slot = Id::unique("parts_of_a_notch");
    let before = ctx.data(|d| d.get_temp::<f32>(slot)).filter(|b| b * part > 0.0).unwrap_or(0.0);
    let (all, whole) = (before + part, |n: f32| (n.abs() + 0.01).floor() * n.signum());
    ctx.data_mut(|d| d.insert_temp(slot, all - whole(all)));
    whole(all)
}
