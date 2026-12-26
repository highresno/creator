//! Buttons, tiles, tabs, switches and tooltips.

use crate::icons::icon;
use crate::paint::{frame, hairline, key_badge, key_size, text, text_in, width};
use crate::tokens::{self, Type};
use crate::{Desk, menu};
use egui::{
    Align2, Color32, CursorIcon, Frame, Id, Margin, Painter, Pos2, Rect, RectAlign, Response, Sense, Tooltip, Ui, pos2,
    vec2,
};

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
    /// After the icon, when it stands for itself in a bar.
    pub words: &'a str,
    pub look: Look,
    pub on: bool,
    pub icon_size: f32,
    pub color: Color32,
}

impl<'a> Button<'a> {
    pub fn new(icon: &'a str) -> Self {
        Self { icon, words: "", look: Look::Plain, on: false, icon_size: tokens::ICON, color: tokens::TEXT_MUTED }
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

    #[must_use]
    pub fn words(self, words: &'a str) -> Self {
        Self { words, ..self }
    }

    /// How wide it is with its words.
    pub fn wide(&self, painter: &Painter) -> f32 {
        2.0 * tokens::SPACE_2 + self.icon_size + WORDS_GAP + width(painter, self.words, Type::Menu)
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect) -> Response {
        let response = ui.interact(rect, id, Sense::click());
        let hover = response.hovered() && ui.is_enabled();
        let color = ground(ui, rect, self.look, self.on, hover).unwrap_or(self.color);
        let color = if ui.is_enabled() { color } else { tokens::faded(color, tokens::DISABLED) };
        if self.words.is_empty() {
            icon(ui.painter(), self.icon, rect.center(), self.icon_size, color);
        } else {
            icon_and_words(ui.painter(), rect, (self.icon, self.icon_size), self.words, color);
        }
        response
    }
}

const WORDS_GAP: f32 = 6.0;

/// Beside each other, from the left. Gives where the words end.
pub fn icon_and_words(painter: &Painter, rect: Rect, (sign, size): (&str, f32), words: &str, color: Color32) -> f32 {
    let left = rect.left() + tokens::SPACE_2;
    icon(painter, sign, pos2(left + size / 2.0, rect.center().y), size, color);
    let place = rect.with_min_x(left + size + WORDS_GAP);
    text_in(painter, place, Align2::LEFT_CENTER, words, Type::Menu, color).right()
}

/// What lies under the icon or the word of a button. Gives the colour for them when it is not their usual one.
fn ground(ui: &Ui, rect: Rect, look: Look, on: bool, hover: bool) -> Option<Color32> {
    let painter = ui.painter();
    let (fill, edge, color) = match (on, look, hover) {
        (true, ..) => (
            Some(tokens::faded(tokens::accent(), tokens::TINT)),
            Some(tokens::faded(tokens::accent(), tokens::TINT_EDGE)),
            Some(tokens::accent()),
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
    let edge = if open { tokens::accent() } else { tokens::border() };
    painter.circle_stroke(center, radius - tokens::HAIRLINE / 2.0, hairline(edge));
    icon(painter, sign, center, tokens::ICON_SMALL, if lit { tokens::TEXT } else { tokens::TEXT_MUTED });
    if let Some(part) = part {
        let step = std::f32::consts::TAU * part.clamp(0.02, 1.0) / 48.0;
        let point = |n: u8| center + egui::Vec2::angled(f32::from(n) * step - std::f32::consts::FRAC_PI_2) * radius;
        let ring = egui::Shape::line((0..=48).map(point).collect(), egui::Stroke::new(2.0, tokens::accent()));
        painter.add(ring);
    } else if new {
        let dot = rect.right_top() + vec2(-4.0, 4.0);
        painter.circle(dot, 4.0, tokens::accent(), egui::Stroke::new(2.0, tokens::bg()));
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
    let mut tooltip = Tooltip::for_enabled(&response).gap(tokens::SPACE_2).width(tokens::SEARCH_WIDTH);
    // Under it, but beside what stands along an edge of the window, so that it covers nothing next to it.
    let (at, window) = (response.rect, response.ctx.content_rect());
    let edge = at.top() > window.top() + tokens::TIP_EDGE;
    let side = match () {
        () if edge && at.left() < window.left() + tokens::TIP_EDGE => RectAlign::RIGHT,
        () if edge && at.right() > window.right() - tokens::TIP_EDGE => RectAlign::LEFT,
        () => RectAlign::BOTTOM,
    };
    let caps = key.map(caps);
    let right = if caps.as_ref().is_some_and(|c| !c.is_empty()) { 6 } else { 10 };
    let margin = Margin { left: 10, right, top: 5, bottom: 5 };
    let frame = Frame::popup(&response.ctx.global_style()).inner_margin(margin);
    tooltip.popup = tooltip.popup.align(side).frame(frame);
    tooltip.show(|ui| {
        ui.horizontal(|ui| {
            menu::word(ui, words, Type::Label, tokens::TEXT);
            let Some(caps) = caps else { return };
            ui.add_space(tokens::SPACE_2);
            for (n, cap) in caps.iter().enumerate() {
                ui.add_space(if n > 0 { KEY_GAP } else { 0.0 });
                let (place, _) = ui.allocate_exact_size(key_size(ui.painter(), cap), Sense::hover());
                key_badge(ui.painter(), place.right_center(), cap);
            }
            if let (true, Some(key)) = (caps.is_empty(), key) {
                menu::word(ui, key, Type::NumberSmall, tokens::TEXT_MUTED);
            }
        });
    });
    response
}

const KEY_GAP: f32 = 3.0;

/// The keys of "Ctrl+Shift+Z" or "F F", each for itself. None when it is more than keys, like "Shift drag corner".
fn caps(key: &str) -> Vec<&str> {
    if key.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '+' || c == ' ')) {
        return Vec::new();
    }
    let words = key.split('+').flat_map(|part| match part.split_once(' ') {
        Some((first, second)) if second.starts_with(|c: char| c.is_ascii_uppercase()) => vec![first, second],
        _ => vec![part],
    });
    words.filter(|w| !w.is_empty()).collect()
}

pub fn tip_of_command(desk: &Desk, response: Response, id: &str) -> Response {
    let words = match desk.why_not(id) {
        Some(why) => format!("{} \u{b7} {}", desk.name_of(id), app_labels::text(&format!("reason.{}", why.0))),
        None => desk.name_of(id),
    };
    tip(response, &words, app_commands::keys::key_of(id))
}

/// How many there are of something, in a small round badge that can be clicked. Ends at `right`.
pub fn count(ui: &Ui, id: Id, right: Pos2, many: usize) -> Response {
    let response = ui.interact(badge_at(ui.painter(), right, many), id, Sense::click());
    badge(ui.painter(), right, many, if response.hovered() { tokens::accent() } else { tokens::TEXT });
    response
}

fn badge_at(painter: &Painter, right: Pos2, many: usize) -> Rect {
    let high = tokens::COUNT;
    let wide = (width(painter, &many.to_string(), Type::Small) + 10.0).max(high);
    Rect::from_min_size(pos2(right.x - wide, right.y - high / 2.0), vec2(wide, high))
}

/// The same where a click is for the whole row.
pub fn badge(painter: &Painter, right: Pos2, many: usize, color: Color32) {
    let rect = badge_at(painter, right, many);
    painter.rect_filled(rect, rect.height() / 2.0, tokens::faded(tokens::TEXT_MUTED, tokens::COUNT_FILL));
    text(painter, rect.center(), Align2::CENTER_CENTER, many, Type::Small, color);
}

/// On or off. The ONE switch.
pub fn switch(ui: &Ui, id: Id, center_right: egui::Pos2, on: bool) -> Response {
    let [w, h] = tokens::SWITCH;
    let rect = Rect::from_min_size(pos2(center_right.x - w, center_right.y - h / 2.0), vec2(w, h));
    let response = ui.interact(rect, id, Sense::click());
    let along = ui.ctx().animate_bool(id, on);
    let ground = tokens::mix(tokens::accent(), along, tokens::surface_overlay());
    let knob = tokens::mix(tokens::on_accent(), along, tokens::TEXT_MUTED);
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
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
        tokens::accent()
    } else if response.hovered() {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
        tokens::TEXT
    } else {
        tokens::TEXT_MUTED
    };
    let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
    text_in(ui.painter(), inside, Align2::CENTER_CENTER, words, Type::Menu, color);
    response
}

/// One of a few words of which one always holds, and what else he sees depends on it: the chosen one is filled.
pub fn chosen_tab(ui: &Ui, id: Id, rect: Rect, words: &str, on: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let color = if on {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::accent());
        tokens::on_accent()
    } else if response.hovered() {
        tokens::TEXT
    } else {
        tokens::TEXT_MUTED
    };
    let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
    text_in(ui.painter(), inside, Align2::CENTER_CENTER, words, Type::Menu, color);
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
        let fill = if response.hovered() { tokens::mix(tokens::TEXT, 0.2, tokens::accent()) } else { tokens::accent() };
        ui.painter().rect_filled(rect, tokens::RADIUS, fill);
        tokens::on_accent()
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
        let violet = |amount| tokens::mix(tokens::accent(), amount, tokens::surface_overlay());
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
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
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
