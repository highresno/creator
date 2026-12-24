//! What he drags a colour in: the field with saturation and value, and the tracks. A track is the same for hue, alpha,
//! brightness and every number of a model.

use crate::paint::{checker, hairline};
use crate::tokens;
use app_color::Picked;
use egui::{
    Color32, CornerRadius, CursorIcon, Id, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2,
};
use egui::{StrokeKind, vec2};

/// Where the pointer is in `rect`, 0 to 1 both ways, while the button is down.
fn held(response: &Response) -> Option<[f64; 2]> {
    let at = response.interact_pointer_pos().filter(|_| response.is_pointer_button_down_on())?;
    let part = (at - response.rect.min) / response.rect.size();
    Some([part.x, part.y].map(|n| f64::from(n.clamp(0.0, 1.0))))
}

/// Saturation to the right, value up. `true` = he changed it.
pub fn field(ui: &Ui, id: Id, rect: Rect, picked: &mut Picked) -> bool {
    let response = ui.interact(rect, id, Sense::click_and_drag()).on_hover_and_drag_cursor(CursorIcon::Crosshair);
    let to = held(&response);
    if let Some([x, y]) = to {
        (picked.saturation, picked.value) = (x, 1.0 - y);
    }
    let full = Picked { saturation: 1.0, value: 1.0, ..*picked };
    let painter = ui.painter();
    painter.add(across(rect, &[tokens::AS_IT_IS, tokens::screen(full.screen())]));
    painter.add(down(rect, [Color32::TRANSPARENT, tokens::NO_LIGHT]));
    round(painter, rect, tokens::RADIUS);
    let at = pos2(
        rect.left() + rect.width() * picked.saturation as f32,
        rect.top() + rect.height() * (1.0 - picked.value) as f32,
    );
    handle(painter, at, tokens::screen(picked.screen()));
    to.is_some()
}

pub struct Track<'a> {
    /// The colours along it, the same way apart.
    pub colors: &'a [Color32],
    /// Where the handle is, 0 to 1.
    pub at: f64,
    pub thumb: Color32,
}

impl Track<'_> {
    /// `rect` = where it has room; it stands in the middle of it. Gives where he drags it to.
    pub fn show(&self, ui: &Ui, id: Id, rect: Rect) -> Option<f64> {
        let half = tokens::TRACK_HEIGHT / 2.0;
        let line = Rect::from_center_size(rect.center(), vec2(rect.width(), 2.0 * half));
        let response = ui.interact(line, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let to = held(&response).map(|[x, _]| x);
        let painter = ui.painter();
        if self.colors.iter().any(|c| c.a() < u8::MAX) {
            checker(painter, line);
        }
        painter.add(across(line, self.colors));
        let corners = tokens::RADIUS_TRACK;
        round(painter, line, corners);
        painter.rect_stroke(line, corners, hairline(tokens::BORDER), StrokeKind::Inside);
        let at = to.unwrap_or(self.at).clamp(0.0, 1.0) as f32;
        handle(painter, pos2(line.left() + line.width() * at, line.center().y), self.thumb);
        to
    }
}

/// The colours from left to right.
pub fn across(rect: Rect, colors: &[Color32]) -> Shape {
    let mut mesh = Mesh::default();
    let last = (colors.len().max(2) - 1) as f32;
    for (i, color) in colors.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / last;
        mesh.colored_vertex(pos2(x, rect.top()), *color);
        mesh.colored_vertex(pos2(x, rect.bottom()), *color);
        if i > 0 {
            let first = 2 * i as u32 - 2;
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first + 1, first + 2, first + 3);
        }
    }
    Shape::mesh(mesh)
}

fn down(rect: Rect, [top, bottom]: [Color32; 2]) -> Shape {
    let mut mesh = Mesh::default();
    for (at, color) in
        [(rect.left_top(), top), (rect.right_top(), top), (rect.left_bottom(), bottom), (rect.right_bottom(), bottom)]
    {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    Shape::mesh(mesh)
}

/// Takes the corners off what was drawn in `rect`: a mesh has none of its own.
fn round(painter: &Painter, rect: Rect, corners: CornerRadius) {
    let wide = f32::from(corners.nw) / 2.0;
    painter.rect_stroke(rect, corners, Stroke::new(wide, tokens::FLOATING), StrokeKind::Outside);
}

/// The round handle: a white ring with a dark line around it, so it is seen on any colour.
pub fn handle(painter: &Painter, at: Pos2, color: Color32) {
    let [size, ring] = tokens::HANDLE;
    let radius = size / 2.0;
    painter.circle_filled(at, radius + tokens::HAIRLINE, tokens::HALO);
    painter.circle_filled(at, radius, tokens::AS_IT_IS);
    painter.circle_filled(at, radius - ring, color);
}
