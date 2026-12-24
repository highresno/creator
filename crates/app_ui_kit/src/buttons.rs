//! Buttons, tiles, tabs, switches and tooltips.

use crate::icons::icon;
use crate::paint::{frame, hairline, text, text_in, width};
use crate::tokens::{self, Type};
use crate::{Desk, menu};
use egui::{Align2, Color32, CursorIcon, Id, Rect, Response, Sense, Ui, pos2, vec2};

/// How a button looks when nothing is going on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Only the icon.
    Plain,
    /// A filled square with an edge.
    Tile,
    /// The panel's own sign in its head: as a tile, with a bright icon.
    Sign,
}

pub struct Button<'a> {
    pub icon: &'a str,
    pub look: Look,
    pub on: bool,
    pub icon_size: f32,
    pub color: Color32,
}

impl<'a> Button<'a> {
    pub fn new(icon: &'a str) -> Self {
        Self { icon, look: Look::Plain, on: false, icon_size: tokens::ICON, color: tokens::TEXT_MUTED }
    }

    #[must_use]
    pub fn look(self, look: Look) -> Self {
        let color = if look == Look::Sign { tokens::TEXT } else { self.color };
        Self { look, color, ..self }
    }

    #[must_use]
    pub fn on(self, on: bool) -> Self {
        Self { on, ..self }
    }

    #[must_use]
    pub fn icon_size(self, icon_size: f32) -> Self {
        Self { icon_size, ..self }
    }

    #[must_use]
    pub fn color(self, color: Color32) -> Self {
        Self { color, ..self }
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect) -> Response {
        let response = ui.interact(rect, id, Sense::click());
        let hover = response.hovered() && ui.is_enabled();
        let color = ground(ui, rect, self.look, self.on, hover).unwrap_or(self.color);
        let color = if ui.is_enabled() { color } else { tokens::faded(color, tokens::DISABLED) };
        icon(ui.painter(), self.icon, rect.center(), self.icon_size, color);
        response
    }
}

/// What lies under the icon or the word of a button. Gives the colour for them when it is not their usual one.
fn ground(ui: &Ui, rect: Rect, look: Look, on: bool, hover: bool) -> Option<Color32> {
    let painter = ui.painter();
    let (fill, edge, color) = match (on, look, hover) {
        (true, ..) => (
            Some(tokens::faded(tokens::ACCENT, tokens::TINT)),
            Some(tokens::faded(tokens::ACCENT, tokens::TINT_EDGE)),
            Some(tokens::ACCENT),
        ),
        (_, Look::Plain, false) => (None, None, None),
        (_, Look::Plain, true) => (Some(tokens::surface_overlay()), None, Some(tokens::TEXT)),
        (_, _, true) => (Some(tokens::surface_overlay()), Some(tokens::border()), Some(tokens::TEXT)),
        (_, _, false) => (Some(tokens::surface_raised()), Some(tokens::border()), None),
    };
    if let Some(fill) = fill {
        painter.rect_filled(rect, tokens::RADIUS, fill);
    }
    if let Some(edge) = edge {
        frame(painter, rect, tokens::RADIUS, edge);
    }
    color
}

/// A square button with a word in it, as 1:1.
pub fn text_tile(ui: &Ui, id: Id, rect: Rect, words: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let color = ground(ui, rect, Look::Tile, false, response.hovered()).unwrap_or(tokens::TEXT_MUTED);
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, words, Type::Number, color);
    response
}

/// The round button for updates. `new` = there is one. `part` = how much of it has come.
pub fn round(ui: &Ui, id: Id, rect: Rect, sign: &str, (open, new, part): (bool, bool, Option<f32>)) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let (painter, center, radius) = (ui.painter(), rect.center(), rect.width() / 2.0);
    let lit = open || response.hovered();
    painter.circle_filled(center, radius, if lit { tokens::surface_overlay() } else { tokens::surface_raised() });
    let edge = if open { tokens::ACCENT } else { tokens::border() };
    painter.circle_stroke(center, radius - tokens::HAIRLINE / 2.0, hairline(edge));
    icon(painter, sign, center, tokens::ICON_SMALL, if lit { tokens::TEXT } else { tokens::TEXT_MUTED });
    if let Some(part) = part {
        let step = std::f32::consts::TAU * part.clamp(0.02, 1.0) / 48.0;
        let point = |n: u8| center + egui::Vec2::angled(f32::from(n) * step - std::f32::consts::FRAC_PI_2) * radius;
        let ring = egui::Shape::line((0..=48).map(point).collect(), egui::Stroke::new(2.0, tokens::ACCENT));
        painter.add(ring);
    } else if new {
        let dot = rect.right_top() + vec2(-4.0, 4.0);
        painter.circle(dot, 4.0, tokens::ACCENT, egui::Stroke::new(2.0, tokens::bg()));
    }
    response
}

/// A button that runs a command: grey when it can not run, with name, key and reason in its tooltip.
pub fn command_button(ui: &Ui, desk: &mut Desk, button: Button<'_>, id: &str, rect: Rect) -> Response {
    // Only for as long as something is dragged is no reason to blink.
    let why_not = desk.why_not(id).filter(|why| why.0 != "busy");
    let color = if why_not.is_some() { tokens::faded(button.color, tokens::DISABLED) } else { button.color };
    let response = button.color(color).show(ui, ui.scope_id().with(("command", id)), rect);
    let response = tip_of_command(desk, response, id);
    if response.clicked() {
        desk.run(id);
    }
    response
}

/// The name of something, and its key.
pub fn tip(response: Response, words: &str, key: Option<&str>) -> Response {
    response.on_hover_ui(|ui| {
        ui.set_max_width(tokens::SEARCH_WIDTH);
        ui.horizontal(|ui| {
            menu::word(ui, words, Type::Label, tokens::TEXT);
            if let Some(key) = key {
                ui.add_space(tokens::SPACE_2);
                menu::word(ui, key, Type::NumberSmall, tokens::TEXT_MUTED);
            }
        });
    })
}

pub fn tip_of_command(desk: &Desk, response: Response, id: &str) -> Response {
    let words = match desk.why_not(id) {
        Some(why) => format!("{} \u{b7} {}", desk.name_of(id), app_labels::text(&format!("reason.{}", why.0))),
        None => desk.name_of(id),
    };
    tip(response, &words, app_commands::keys::key_of(id))
}

/// How many there are of something, in a small round badge that can be clicked. Ends at `right`.
pub fn count(ui: &Ui, id: Id, right: egui::Pos2, many: usize) -> Response {
    let words = many.to_string();
    let high = tokens::COUNT;
    let wide = (width(ui.painter(), &words, Type::Small) + 10.0).max(high);
    let rect = Rect::from_min_size(pos2(right.x - wide, right.y - high / 2.0), vec2(wide, high));
    let response = ui.interact(rect, id, Sense::click());
    ui.painter().rect_filled(rect, high / 2.0, tokens::faded(tokens::TEXT_MUTED, tokens::COUNT_FILL));
    let color = if response.hovered() { tokens::ACCENT } else { tokens::TEXT };
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, words, Type::Small, color);
    response
}

/// On or off. The ONE switch.
pub fn switch(ui: &Ui, id: Id, center_right: egui::Pos2, on: bool) -> Response {
    let [w, h] = tokens::SWITCH;
    let rect = Rect::from_min_size(pos2(center_right.x - w, center_right.y - h / 2.0), vec2(w, h));
    let response = ui.interact(rect, id, Sense::click());
    let along = ui.ctx().animate_bool(id, on);
    let ground = tokens::mix(tokens::ACCENT, along, tokens::surface_overlay());
    let knob = tokens::mix(tokens::ON_ACCENT, along, tokens::TEXT_MUTED);
    let radius = tokens::SWITCH_KNOB / 2.0;
    let (from, to) = (rect.left() + SWITCH_INSET + radius, rect.right() - SWITCH_INSET - radius);
    ui.painter().rect_filled(rect, h / 2.0, ground);
    ui.painter().circle_filled(pos2(egui::lerp(from..=to, along), rect.center().y), radius, knob);
    response
}

const SWITCH_INSET: f32 = 3.0;

/// A word he can click, as the layouts in the top bar.
pub fn word_tab(ui: &Ui, id: Id, rect: Rect, words: &str, on: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let color = if on {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::ACCENT, tokens::TINT));
        tokens::ACCENT
    } else if response.hovered() {
        tokens::TEXT
    } else {
        tokens::TEXT_MUTED
    };
    text(ui.painter(), rect.center(), Align2::CENTER_CENTER, words, Type::Menu, color);
    response
}

/// One of several words, the chosen one on a lighter ground: pages and views.
pub fn nav_row(ui: &Ui, id: Id, rect: Rect, words: &str, on: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let lit = on || response.hovered();
    if lit {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
    }
    let color = if lit { tokens::TEXT } else { tokens::TEXT_MUTED };
    let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
    text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Menu, color);
    response
}

/// A button with words. `strong` = the one thing he came for.
pub fn word_button(ui: &Ui, id: Id, rect: Rect, words: &str, strong: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let color = if strong {
        let fill = if response.hovered() { tokens::mix(tokens::TEXT, 0.2, tokens::ACCENT) } else { tokens::ACCENT };
        ui.painter().rect_filled(rect, tokens::RADIUS, fill);
        tokens::ON_ACCENT
    } else {
        ground(ui, rect, Look::Tile, false, response.hovered()).unwrap_or(tokens::TEXT)
    };
    text_in(ui.painter(), rect, Align2::CENTER_CENTER, words, Type::MenuStrong, color);
    response
}

/// A key on a drawn keyboard. Violet when it does something.
pub fn key_cap(ui: &Ui, id: Id, rect: Rect, words: &str, used: bool, current: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let (fill, edge, color) = if used {
        let violet = |amount| tokens::mix(tokens::ACCENT, amount, tokens::surface_overlay());
        (violet(0.22), violet(0.6), tokens::TEXT)
    } else {
        (tokens::surface_overlay(), tokens::border(), tokens::TEXT_MUTED)
    };
    let edge = if response.hovered() { tokens::BORDER_CONTROL } else { edge };
    ui.painter().rect_filled(rect, tokens::RADIUS, fill);
    frame(ui.painter(), rect, tokens::RADIUS, edge);
    if current {
        frame(ui.painter(), rect.expand(1.0), tokens::RADIUS, tokens::TEXT);
    }
    text_in(ui.painter(), rect.shrink(1.0), Align2::CENTER_CENTER, words, Type::Ruler, color);
    response
}

/// What is chosen, with an arrow that says there is more. Values stand to the right.
pub fn dropdown(ui: &Ui, id: Id, rect: Rect, chosen: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click()).on_hover_cursor(CursorIcon::Default);
    if response.hovered() {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_overlay());
    }
    let arrow = pos2(rect.right() - tokens::ICON / 2.0, rect.center().y);
    icon(ui.painter(), "chevron_down", arrow, tokens::ICON, tokens::TEXT_MUTED);
    let words = rect.with_max_x(rect.right() - tokens::ICON - tokens::SPACE_1);
    text_in(ui.painter(), words, Align2::RIGHT_CENTER, chosen, Type::LabelStrong, tokens::TEXT);
    response
}

/// What is chosen, with no arrow: for a line of small text. As wide as its words, to the right in `room`.
pub fn small_dropdown(ui: &Ui, id: Id, room: Rect, chosen: &str) -> Response {
    let wide = width(ui.painter(), chosen, Type::LabelStrong) + 2.0 * tokens::SPACE_1;
    let rect = room.with_min_x((room.right() - wide).max(room.left()));
    let response = ui.interact(rect, id, Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_overlay());
    }
    let words = rect.shrink2(vec2(tokens::SPACE_1, 0.0));
    text_in(ui.painter(), words, Align2::RIGHT_CENTER, chosen, Type::LabelStrong, tokens::TEXT);
    response
}
