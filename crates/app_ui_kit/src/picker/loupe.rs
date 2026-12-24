//! A colour from the picture: while the picker is open the pointer over the picture is a round glass, and a press takes
//! the pixel in the middle. The window fetches the pixels ([`Probe`]).

use super::slot;
use crate::paint::{hairline, text};
use crate::tokens::{self, Type};
use crate::{Desk, menu};
use app_color::{Picked, hex};
use egui::{Align2, Context, CursorIcon, Id, LayerId, Order, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// How many pixels are in the glass each way.
pub const SEEN: u32 = 11;

/// What the panels want to see of the picture, and what the window has found there.
#[derive(Debug, Clone, Default)]
pub struct Probe {
    /// A place in the picture, 0 to 1 both ways.
    pub wanted: Option<[f64; 2]>,
    /// [`SEEN`] times [`SEEN`] pixels around a place.
    pub seen: Option<([f64; 2], Vec<[f32; 4]>)>,
}

/// What came out of it since the picker asked last.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Taken {
    /// The pointer is on the picture: a press there is not beside the picker.
    pub over: bool,
    pub color: Option<[f64; 4]>,
}

/// The place he pressed, until its pixels are here.
#[derive(Debug, Clone, Copy, Default)]
struct Pressed(Option<[f64; 2]>);

fn taken_slot() -> Id {
    slot().with("taken")
}

pub(super) fn taken(ctx: &Context) -> Taken {
    ctx.data_mut(|d| d.remove_temp::<Taken>(taken_slot())).unwrap_or_default()
}

/// For a panel that shows the picture in `sheet`. `true` = the pointer picks a colour there and does nothing else.
pub fn sample(ui: &Ui, desk: &mut Desk, sheet: Rect) -> bool {
    let ctx = ui.ctx();
    if !super::is_open(ctx) || menu::any_open(ctx) {
        return false;
    }
    let Some(pointer) = ctx.pointer_latest_pos().filter(|p| sheet.intersect(ui.clip_rect()).contains(*p)) else {
        return false;
    };
    if ctx.layer_id_at(pointer).is_some_and(|l| l != ui.layer_id()) {
        return false;
    }
    let at = [(pointer.x - sheet.left()) / sheet.width(), (pointer.y - sheet.top()) / sheet.height()].map(f64::from);
    ctx.set_cursor_icon(CursorIcon::None);
    let down = ctx.input(|i| i.pointer.primary_down());
    let pressed_slot = slot().with("pressed");
    let mut pressed = ctx.data(|d| d.get_temp::<Pressed>(pressed_slot)).unwrap_or_default();
    if down {
        pressed = Pressed(Some(at));
    }
    let mut taken = Taken { over: true, color: None };
    if let Some((place, pixels)) = &desk.probe.seen {
        let middle = pixels.get(pixels.len() / 2).and_then(solid);
        glass(ui, pointer.to_vec2(), pixels, middle);
        let is_there = pressed.0 == Some(*place);
        if pressed.0.is_some() && (down || is_there) {
            taken.color = middle;
        }
        if is_there && !down {
            pressed = Pressed(None);
        }
    }
    if desk.probe.seen.as_ref().is_none_or(|(place, _)| *place != at) {
        desk.probe.wanted = Some(at);
        ctx.request_repaint();
    }
    ctx.data_mut(|d| {
        d.insert_temp(pressed_slot, pressed);
        d.insert_temp(taken_slot(), taken);
    });
    true
}

/// The colour itself, without what shows through it. `None` = there is nothing there.
fn solid(pixel: &[f32; 4]) -> Option<[f64; 4]> {
    let [r, g, b, a] = pixel.map(f64::from);
    (a > 0.0).then(|| [r / a, g / a, b / a, 1.0].map(|n| n.min(1.0)))
}

fn glass(ui: &Ui, center: Vec2, pixels: &[[f32; 4]], middle: Option<[f64; 4]>) {
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, slot().with("glass")));
    let (radius, ring) = (tokens::LOUPE / 2.0, tokens::LOUPE_RING);
    let center = center.to_pos2();
    painter.circle_filled(center, radius, tokens::bg());
    let cell = tokens::LOUPE / SEEN as f32;
    // In small squares, so the round edge lies under the ring.
    const PARTS: u32 = 5;
    let part = cell / PARTS as f32;
    let mut mesh = egui::Mesh::default();
    let corner = center - Vec2::splat(radius);
    for (y, x) in (0..SEEN * PARTS).flat_map(|y| (0..SEEN * PARTS).map(move |x| (y, x))) {
        let square = Rect::from_min_size(corner + vec2(x as f32, y as f32) * part, Vec2::splat(part));
        let pixel = pixels.get((y / PARTS * SEEN + x / PARTS) as usize).and_then(solid);
        if let Some([r, g, b, _]) = pixel.filter(|_| square.center().distance(center) < radius - part) {
            mesh.add_colored_rect(square, tokens::screen([r, g, b]));
        }
    }
    painter.add(mesh);
    let one = Rect::from_center_size(center, Vec2::splat(cell));
    painter.rect_stroke(one, tokens::SQUARE, hairline(tokens::HALO), StrokeKind::Inside);
    painter.rect_stroke(one, tokens::SQUARE, hairline(tokens::AS_IT_IS), StrokeKind::Outside);
    let color = middle.map_or(tokens::surface_raised(), tokens::picked);
    painter.circle_stroke(center, radius - ring / 2.0, Stroke::new(ring, color));
    painter.circle_stroke(center, radius, hairline(tokens::SWATCH_EDGE));
    let Some(middle) = middle else { return };
    let words = hex(Picked::of(middle, None));
    let place = pos2(center.x, center.y + radius + tokens::SPACE_1 + 10.0);
    let wide = crate::paint::width(&painter, &words, Type::NumberSmall) + 2.0 * tokens::SPACE_2;
    let tag = Rect::from_center_size(place, vec2(wide, 20.0));
    painter.rect_filled(tag, tokens::RADIUS_FLOATING, tokens::floating());
    painter.rect_stroke(tag, tokens::RADIUS_FLOATING, hairline(tokens::border()), StrokeKind::Inside);
    text(&painter, place, Align2::CENTER_CENTER, words, Type::NumberSmall, tokens::TEXT);
}
