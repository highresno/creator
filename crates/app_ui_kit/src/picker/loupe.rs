//! A colour from the picture: while the picker is open the pointer over the picture is a round glass, and a press takes
//! the pixel in the middle. The window fetches the pixels ([`Probe`]).

use super::slot;
use crate::paint::{hairline, tag};
use crate::tokens;
use crate::{Desk, menu};
use app_color::{Picked, hex};
use egui::{Context, CursorIcon, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

/// How many pixels are in the glass each way.
pub const SEEN: u32 = 11;

/// What the panels want to see of the picture, and what the window has found there.
#[derive(Debug, Clone, Default)]
pub struct Probe {
    /// A place in the picture, 0 to 1 both ways.
    pub wanted: Option<[f64; 2]>,
    /// It is about the small film in the corner of the viewer.
    pub is_beside: bool,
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
    let at = place_on(sheet, pointer);
    let down = ctx.input(|i| i.pointer.primary_down());
    let pressed_slot = slot().with("pressed");
    let mut pressed = ctx.data(|d| d.get_temp::<Pressed>(pressed_slot)).unwrap_or_default();
    if down {
        pressed = Pressed(Some(at));
    }
    let mut taken = Taken { over: true, color: None };
    if let Some((place, middle)) = glass_over(ui, desk, sheet, pointer) {
        let is_there = pressed.0 == Some(place);
        if pressed.0.is_some() && (down || is_there) {
            taken.color = middle;
        }
        if is_there && !down {
            pressed = Pressed(None);
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(pressed_slot, pressed);
        d.insert_temp(taken_slot(), taken);
    });
    true
}

/// Where on the picture this is, 0 to 1 both ways.
pub fn place_on(sheet: Rect, at: Pos2) -> [f64; 2] {
    [(at.x - sheet.left()) / sheet.width(), (at.y - sheet.top()) / sheet.height()].map(f64::from)
}

/// Shows the glass at the pointer and asks for the pixels there. Gives the newest that came: the place, and the colour
/// in the middle if there is any.
pub fn glass_over(ui: &Ui, desk: &mut Desk, sheet: Rect, pointer: Pos2) -> Option<([f64; 2], Option<[f64; 4]>)> {
    let (ctx, at) = (ui.ctx(), place_on(sheet, pointer));
    ctx.set_cursor_icon(CursorIcon::None);
    let seen = desk.probe.seen.as_ref().map(|(place, pixels)| {
        let middle = pixels.get(pixels.len() / 2).and_then(solid);
        glass(ui, pointer.to_vec2(), pixels, middle);
        (*place, middle)
    });
    if seen.is_none_or(|(place, _)| place != at) {
        desk.probe.wanted = Some(at);
        ctx.request_repaint();
    }
    seen
}

/// The colour itself, without what shows through it. `None` = there is nothing there.
fn solid(pixel: &[f32; 4]) -> Option<[f64; 4]> {
    let [r, g, b, a] = pixel.map(f64::from);
    let light = |x: f64| app_color::to_linear(app_color::Curve::Srgb, x);
    // The picture was mixed in light with what it lies on.
    let own = |(seen, behind): (f64, f64)| {
        let (seen, behind) = (light(seen + behind * (1.0 - a)), light(behind) * (1.0 - a));
        app_color::from_linear(((seen - behind) / a).clamp(0.0, 1.0))
    };
    let [x, y, z] = tokens::behind_picture();
    (a > 0.0).then(|| if a < 1.0 { [own((r, x)), own((g, y)), own((b, z)), 1.0] } else { [r, g, b, 1.0] })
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
    tag(&painter, pos2(center.x, center.y + radius + tokens::SPACE_1 + tokens::TAG / 2.0), &words);
}
