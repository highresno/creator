//! What the mouse pointer looks like. It is always the same arrow and hits at its tip; a tool never changes it. A box
//! beside it shows the tool (`tool_box`). The two are ONE picture that the system moves: what the app draws itself comes
//! later than the pointer. Only handles that scale or rotate, and fields, have a sign of their own, without the box.

use crate::{icons, menu, tokens};
use egui::{Color32, Context, CursorIcon, CustomCursorImage, Id};
use kurbo::{Affine, BezPath, ParamCurveNearest, Point, Rect, Shape};

const ARROW_SIZE: f64 = 20.0;
const ARROW_TIP: f64 = 2.0;
/// All the other signs, which hit in their middle.
const SIGN_SIZE: f64 = 24.0;
/// The turned sign follows the corner in steps this large.
const TURN_STEP: f64 = 15.0;

/// Which way a handle is dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Along {
    Across,
    Down,
    /// Top left to bottom right.
    Falling,
    Rising,
}

impl Along {
    /// The nearest of the four, for a direction in degrees.
    pub fn from_angle(degrees: f64) -> Self {
        match (degrees.rem_euclid(180.0) / 45.0).round() as i32 {
            1 => Self::Falling,
            2 => Self::Down,
            3 => Self::Rising,
            _ => Self::Across,
        }
    }
}

pub fn scale(ctx: &Context, along: Along) {
    ctx.set_cursor_icon(match along {
        Along::Across => CursorIcon::ResizeHorizontal,
        Along::Down => CursorIcon::ResizeVertical,
        Along::Falling => CursorIcon::ResizeNwSe,
        Along::Rising => CursorIcon::ResizeNeSw,
    });
}

/// `degrees` = the way out from the middle of what is turned.
pub fn turn(ctx: &Context, degrees: f64) {
    let step = (degrees / TURN_STEP).round() * TURN_STEP;
    ctx.set_cursor_image(Some(sign(ctx, "pointer_turn", step)));
}

/// Light lines with a dark edge, turned so many degrees.
fn sign(ctx: &Context, name: &str, degrees: f64) -> CustomCursorImage {
    kept(ctx, Id::unique("cursor").with((name, degrees.to_bits())), |scale| {
        let mut path = icons::outline(name);
        path.apply_affine(Affine::rotate_about(degrees.to_radians(), (SIGN_SIZE / 2.0, SIGN_SIZE / 2.0)));
        let lines = [Line { wide: 4.0, color: tokens::TOOL_INK }, Line { wide: 1.5, color: tokens::TEXT }];
        drawn(&path, None, &lines, (SIGN_SIZE, SIGN_SIZE / 2.0), scale)
    })
}

/// The sign for typing.
pub fn typing(ctx: &Context) {
    ctx.set_cursor_icon(CursorIcon::Text);
}

/// The chosen tool in a box beside the arrow, in this picture. Gone while a button is down or a menu is open.
pub fn tool_box(ctx: &Context, icon: &str) {
    if !ctx.input(|i| i.pointer.any_down()) && !menu::any_open(ctx) {
        ctx.data_mut(|d| d.insert_temp(tool_id(), icon.to_owned()));
    }
}

fn tool_id() -> Id {
    Id::unique("cursor_tool")
}

/// Last in each picture: our own drawing of the sign that was asked for, and the arrow when none was.
pub fn finish(ctx: &Context) {
    let tool = ctx.data_mut(|d| d.remove_temp::<String>(tool_id()));
    let (asked, drawn_already) = ctx.output(|o| (o.cursor_icon, o.cursor_image.is_some()));
    if drawn_already {
        return;
    }
    let (name, degrees) = match asked {
        CursorIcon::Default => {
            let arrow = tool.map_or_else(|| arrow(ctx), |tool| arrow_with(ctx, &tool));
            return ctx.set_cursor_image(Some(arrow));
        }
        CursorIcon::ResizeHorizontal => ("pointer_scale", 0.0),
        CursorIcon::ResizeVertical => ("pointer_scale", 90.0),
        CursorIcon::ResizeNwSe => ("pointer_scale", 45.0),
        CursorIcon::ResizeNeSw => ("pointer_scale", -45.0),
        CursorIcon::ResizeColumn => ("pointer_split", 0.0),
        CursorIcon::ResizeRow => ("pointer_split", 90.0),
        CursorIcon::Grab => ("pointer_hand", 0.0),
        CursorIcon::Grabbing => ("pointer_grab", 0.0),
        CursorIcon::Crosshair => ("pointer_cross", 0.0),
        // The sign for typing, and none at all, are the ones of the system.
        _ => return,
    };
    ctx.set_cursor_image(Some(sign(ctx, name, degrees)));
}

fn arrow(ctx: &Context) -> CustomCursorImage {
    kept(ctx, Id::unique("cursor_arrow"), |scale| {
        let mut sheet = Sheet::new(ARROW_SIZE, scale);
        draw_arrow(&mut sheet);
        sheet.done(ARROW_TIP)
    })
}

fn draw_arrow(sheet: &mut Sheet) {
    let [light, dark] = tokens::POINTER;
    sheet.draw(&icons::outline("pointer"), Some(light), &[Line { wide: 1.5, color: dark }]);
}

fn arrow_with(ctx: &Context, tool: &str) -> CustomCursorImage {
    kept(ctx, Id::unique("cursor_arrow").with(tool), |scale| {
        let [across, down] = tokens::TOOL_BOX_AT.map(|n| ARROW_TIP + f64::from(n));
        let size = f64::from(tokens::TOOL_BOX_SIZE);
        let mut sheet = Sheet::new(across.max(down) + size + 1.0, scale);
        let rect =
            Rect::new(sheet.whole(across), sheet.whole(down), sheet.whole(across + size), sheet.whole(down + size));
        // The edge is whole pixels, and lies inside the box. The dark line around it is seen on light clips.
        let edge = scale.round().max(1.0) / scale;
        let corner = f64::from(tokens::RADIUS_FLOATING.nw);
        let around = |inside: f64| rect.inset(-inside).to_rounded_rect(corner - inside).to_path(0.02);
        sheet.draw(&around(-edge / 2.0), None, &[Line { wide: edge, color: tokens::TOOL_INK }]);
        sheet.draw(&around(edge / 2.0), Some(tokens::TOOL_BOX), &[Line { wide: edge, color: tokens::TOOL_EDGE }]);
        let icon = f64::from(tokens::TOOL_ICON) / icons::BOX;
        let corner = rect.center().to_vec2() - kurbo::Vec2::splat(f64::from(tokens::TOOL_ICON) / 2.0);
        let place = Affine::translate(corner) * Affine::scale(icon);
        for (path, is_filled) in icons::paths(tool) {
            let line = Line { wide: f64::from(icons::LINE) * icon, color: tokens::TEXT };
            let (fill, lines) = if is_filled { (Some(tokens::TEXT), vec![]) } else { (None, vec![line]) };
            sheet.draw(&(place * path), fill, &lines);
        }
        draw_arrow(&mut sheet);
        sheet.done(ARROW_TIP)
    })
}

/// Drawn once for each scale of the screen.
fn kept(ctx: &Context, id: Id, draw: impl FnOnce(f64) -> CustomCursorImage) -> CustomCursorImage {
    let scale = ctx.pixels_per_point();
    let id = id.with(scale.to_bits());
    if let Some(picture) = ctx.data(|d| d.get_temp::<CustomCursorImage>(id)) {
        return picture;
    }
    let picture = draw(f64::from(scale));
    ctx.data_mut(|d| d.insert_temp(id, picture.clone()));
    picture
}

struct Line {
    wide: f64,
    color: Color32,
}

fn drawn(
    path: &BezPath,
    fill: Option<Color32>,
    lines: &[Line],
    (size, tip): (f64, f64),
    scale: f64,
) -> CustomCursorImage {
    let mut sheet = Sheet::new(size, scale);
    sheet.draw(path, fill, lines);
    sheet.done(tip)
}

/// What a sign is drawn on. It is measured in points; `scale` pixels to each.
struct Sheet {
    pixels: u16,
    scale: f64,
    colors: Vec<[f64; 4]>,
}

impl Sheet {
    /// `size` points across and down.
    fn new(size: f64, scale: f64) -> Self {
        let pixels = (size * scale).ceil().max(1.0) as u16;
        Self { pixels, scale, colors: vec![[0.0; 4]; usize::from(pixels) * usize::from(pixels)] }
    }

    /// Over what is there: the inside first, then the lines, the first of them lowest.
    fn draw(&mut self, path: &BezPath, fill: Option<Color32>, lines: &[Line]) {
        let mut flat = BezPath::new();
        kurbo::flatten(path, 0.02, |element| flat.push(element));
        let more = lines.iter().map(|l| l.wide / 2.0).fold(0.0, f64::max) + 1.0;
        let near = flat.bounding_box().inflate(more, more);
        let scale = self.scale;
        for (i, color) in self.colors.iter_mut().enumerate() {
            let (x, y) = (i % usize::from(self.pixels), i / usize::from(self.pixels));
            let at = Point::new((x as f64 + 0.5) / scale, (y as f64 + 0.5) / scale);
            if !near.contains(at) {
                continue;
            }
            let away =
                flat.segments().map(|s| s.nearest(at, 1e-3).distance_sq.sqrt()).fold(f64::INFINITY, f64::min) * scale;
            if let Some(fill) = fill {
                let depth = if flat.contains(at) { away } else { -away };
                over(color, fill, depth + 0.5);
            }
            for line in lines {
                over(color, line.color, line.wide * scale / 2.0 - away + 0.5);
            }
        }
    }

    /// The nearest place that is a whole pixel, so a straight edge there is sharp.
    fn whole(&self, points: f64) -> f64 {
        (points * self.scale).round() / self.scale
    }

    /// `tip`: where on it the pointer hits, the same across and down.
    fn done(self, tip: f64) -> CustomCursorImage {
        let plain = |[r, g, b, a]: [f64; 4]| {
            let whole = |n: f64| if a > 0.0 { (n / a).round() as u8 } else { 0 };
            [whole(r), whole(g), whole(b), (a * 255.0).round() as u8]
        };
        let rgba: Vec<u8> = self.colors.into_iter().flat_map(plain).collect();
        let tip = (tip * self.scale).round() as u16;
        CustomCursorImage { rgba: rgba.into(), size: [self.pixels; 2], hotspot: [tip; 2] }
    }
}

fn over(under: &mut [f64; 4], color: Color32, covered: f64) {
    let part = covered.clamp(0.0, 1.0);
    let [r, g, b, _] = color.to_array().map(f64::from);
    for (n, top) in under.iter_mut().zip([r, g, b, 1.0]) {
        *n = *n * (1.0 - part) + top * part;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_has_the_sign_of_the_way_it_goes() {
        let all = [(0.0, Along::Across), (44.0, Along::Falling), (90.0, Along::Down), (-45.0, Along::Rising)];
        for (degrees, wanted) in all {
            assert_eq!(Along::from_angle(degrees), wanted, "{degrees}");
        }
        assert_eq!(Along::from_angle(179.0), Along::Across);
    }

    #[test]
    fn the_arrow_is_white_with_a_dark_edge() {
        let ctx = Context::default();
        finish(&ctx);
        let picture = ctx.output(|o| o.cursor_image.clone()).unwrap();
        let [w, _] = picture.size.map(usize::from);
        let at = |x: usize, y: usize| picture.rgba[(y * w + x) * 4..][..4].to_vec();
        assert_eq!((at(8, 9), at(19, 19)), (vec![255; 4], vec![0; 4]));
        assert_eq!(picture.hotspot, [2, 2]);
    }

    #[test]
    fn the_tool_is_in_the_picture_of_the_arrow() {
        let ctx = Context::default();
        let shown = || {
            finish(&ctx);
            ctx.output_mut(|o| o.cursor_image.take()).unwrap()
        };
        let alone = shown();
        tool_box(&ctx, "command.tool.razor");
        let razor = shown();
        let at = |x: usize, y: usize| razor.rgba[(y * usize::from(razor.size[0]) + x) * 4..][..4].to_vec();
        assert_eq!((razor.hotspot, at(8, 9)), (alone.hotspot, vec![255; 4]), "the same arrow hits at the same place");
        assert_eq!(at(22, 32), tokens::TOOL_BOX.to_array());
        assert_eq!(
            (at(18, 34), at(45, 34)),
            (tokens::TOOL_EDGE.to_array().to_vec(), tokens::TOOL_EDGE.to_array().to_vec())
        );
        assert_eq!(shown().size, alone.size, "nobody asked for a tool in the next picture");
        tool_box(&ctx, "command.tool.razor");
        assert!(std::sync::Arc::ptr_eq(&shown().rgba, &razor.rgba), "drawn once");
        tool_box(&ctx, "command.tool.razor");
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        assert_eq!(shown().size, [24, 24], "a handle has its own sign, without the box");
    }
}
