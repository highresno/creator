//! What is seen while a panel is dragged somewhere: a quiet field where it will land, and the places to let it go.
//! Never violet edges or loud colours: it must not steal attention from the picture.

use crate::icons::icon;
use crate::paint::{frame, text, width};
use crate::tokens::{self, Type};
use egui::{Align2, Color32, Context, LayerId, Order, Painter, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};

/// Over everything in the window, under nothing.
pub fn over_all(ctx: &Context) -> Painter {
    ctx.layer_painter(LayerId::new(Order::Foreground, egui::Id::unique("landing")))
}

/// Something lands here.
pub fn field(painter: &Painter, rect: Rect, sign: &str, words: &str) {
    painter.rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::TEXT, tokens::LANDING));
    frame(painter, rect, tokens::RADIUS, tokens::BORDER_CONTROL);
    card(painter, rect.center(), Align2::CENTER_CENTER, sign, words);
}

/// This area will be gone.
pub fn scrim(painter: &Painter, rect: Rect, sign: &str, words: &str) {
    painter.rect_filled(rect, tokens::RADIUS, tokens::SCRIM);
    card(painter, rect.center(), Align2::CENTER_CENTER, sign, words);
}

/// Where the new edge will be.
pub fn edge(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::TEXT_MUTED, tokens::HOVER_LINE));
}

/// A place to let go.
pub fn target(painter: &Painter, center: Pos2, sign: &str, on: bool) -> Rect {
    let rect = Rect::from_center_size(center, Vec2::splat(tokens::TILE));
    let (fill, line, color) = if on {
        (tokens::surface_overlay(), tokens::BORDER_CONTROL, tokens::TEXT)
    } else {
        (tokens::surface_raised(), tokens::border(), tokens::TEXT_MUTED)
    };
    painter.rect_filled(rect, tokens::RADIUS, fill);
    frame(painter, rect, tokens::RADIUS, line);
    icon(painter, sign, center, tokens::ICON_LARGE, color);
    rect
}

/// What is being carried, beside the pointer.
pub fn carried(painter: &Painter, pointer: Pos2, sign: &str, words: &str) {
    card(painter, pointer + vec2(14.0, 12.0), Align2::LEFT_TOP, sign, words);
}

fn card(painter: &Painter, at: Pos2, align: Align2, sign: &str, words: &str) {
    let wide = width(painter, words, Type::Label) + tokens::ICON + tokens::SPACE_2 + 2.0 * tokens::SPACE_3;
    let rect = align.anchor_size(at, vec2(wide, tokens::CONTROL_SMALL + 2.0));
    painter.rect_filled(rect, tokens::RADIUS, tokens::floating());
    frame(painter, rect, tokens::RADIUS, tokens::BORDER_CONTROL);
    let left = rect.left() + tokens::SPACE_3;
    icon(painter, sign, pos2(left + tokens::ICON / 2.0, rect.center().y), tokens::ICON, tokens::TEXT_MUTED);
    let words_at = pos2(left + tokens::ICON + tokens::SPACE_2, rect.center().y);
    text(painter, words_at, Align2::LEFT_CENTER, words, Type::Label, tokens::TEXT);
}

/// A line of text over everything, in the middle from side to side, and a button after it. Gives where it is, and when he
/// clicks it away: whether that was on the button.
pub fn message(ui: &mut Ui, center: f32, top: f32, (words, button): (&str, Option<&str>)) -> (Rect, Option<bool>) {
    let after = button.map_or(0.0, |b| width(ui.painter(), b, Type::Menu) + 2.0 * tokens::SPACE_2);
    let wide = width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_3 + after;
    let rect = Rect::from_min_size(pos2((center - wide / 2.0).round(), top), vec2(wide, tokens::TILE));
    let response = ui.allocate_rect(rect, Sense::click());
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::floating());
    frame(ui.painter(), rect, tokens::RADIUS, tokens::BORDER_CONTROL);
    let at = pos2(rect.left() + tokens::SPACE_3, rect.center().y);
    text(ui.painter(), at, Align2::LEFT_CENTER, words, Type::Menu, tokens::TEXT);
    let mut pressed = response.clicked().then_some(false);
    if let Some(words) = button {
        let place = Rect::from_center_size(
            pos2(rect.right() - tokens::SPACE_1 - after / 2.0, rect.center().y),
            vec2(after, tokens::CONTROL_SMALL),
        );
        let response = ui.interact(place, response.id.with("button"), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(place, tokens::RADIUS, tokens::surface_overlay());
        }
        text(ui.painter(), place.center(), Align2::CENTER_CENTER, words, Type::Menu, tokens::accent());
        pressed = pressed.or(response.clicked().then_some(true));
    }
    (rect, pressed)
}

/// The corner of a panel can be taken hold of: a thin angle along its edge.
pub fn corner(painter: &Painter, corner: Pos2, to_the_right: bool, down: bool) {
    let size = tokens::AREA_CORNER * 0.6;
    let far = |on: bool| if on { size } else { -size };
    let color: Color32 = tokens::faded(tokens::TEXT_MUTED, tokens::HOVER_LINE);
    let inside = corner + vec2(far(to_the_right).signum(), far(down).signum()) * 2.0;
    let line = crate::paint::hairline(color);
    painter.line_segment([inside, inside + vec2(far(to_the_right), 0.0)], line);
    painter.line_segment([inside, inside + vec2(0.0, far(down))], line);
}
