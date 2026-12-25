//! A search field in the head of a panel: filters as chips, what he types, how many are found, and what he may mean in
//! a list under it. What the filters are is up to the panel.

use crate::buttons::{Button, tip};
use crate::paint::{frame, text, width};
use crate::text_input::bare;
use crate::tokens::{self, Type};
use crate::{icons, keys, menu};
use egui::{Align, Align2, Id, PointerButton, Pos2, Rect, Sense, Ui, UiBuilder, pos2, vec2};

/// Something offered under the field.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub icon: String,
    pub words: String,
    /// So many are found with it.
    pub count: usize,
}

/// A small button at the right end of the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldButton<'a> {
    pub icon: &'a str,
    pub tip: &'a str,
}

/// What stands in the field now.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub chips: &'a [String],
    pub offers: &'a [Offer],
    pub count: Option<usize>,
    pub buttons: &'a [FieldButton<'a>],
}

/// What he did with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Did {
    Nothing,
    Typed,
    /// Took this chip away.
    TookChip(usize),
    ChoseOffer(usize),
    Pressed(usize),
    /// The right button on a button of the field.
    Menu(usize, Pos2),
    /// Esc with no list open.
    Dropped,
    /// Enter, or he went somewhere else: the words are what he meant.
    Kept,
}

#[derive(Debug, Clone, Default)]
pub struct FilterField {
    lit: Option<usize>,
    /// He sent the list away with Esc.
    closed: bool,
    had_focus: bool,
    /// He pressed an offer: letting go of the button must not take him out of the field.
    stays: bool,
    asked: bool,
}

const CHIP: f32 = 18.0;
const CROSS: f32 = 16.0;
const BUTTON: f32 = 20.0;

impl FilterField {
    /// He is in it.
    pub fn is_open(&self) -> bool {
        self.had_focus
    }

    /// He wants to type in it, from a key.
    pub fn ask(&mut self) {
        self.asked = true;
    }

    /// `room` = all there is in the head; it takes what it needs. `hint` stands in the empty field.
    pub fn show(&mut self, ui: &mut Ui, room: Rect, words: &mut String, hint: &str, shown: &Shown<'_>) -> Did {
        let id = ui.scope_id().with("filter_field");
        let painter = ui.painter().clone();
        let mut did = Did::Nothing;
        let count = shown.count.map(|n| n.to_string()).unwrap_or_default();
        let counted = if count.is_empty() { 0.0 } else { width(&painter, &count, Type::Number) + tokens::SPACE_2 };
        let gaps = tokens::SPACE_1 * shown.buttons.len() as f32;
        let after = counted + gaps + BUTTON * shown.buttons.len() as f32 + tokens::SPACE_1 / 2.0;
        let before = tokens::SPACE_2 + tokens::ICON + tokens::SPACE_1;
        let chips: Vec<f32> = shown.chips.iter().map(|c| chip_width(&painter, c)).collect();
        let chips_wide: f32 = chips.iter().map(|w| w + tokens::SPACE_1).sum();
        let least = tokens::SEARCH_FIELD_LEAST;
        let wide =
            if chips.is_empty() { tokens::SEARCH_FIELD } else { before + chips_wide + least + after + tokens::SPACE_1 };
        let size = vec2(wide.min(room.width()).max(least), tokens::CONTROL_SMALL);
        let field = Rect::from_min_size(pos2(room.left(), room.center().y - size.y / 2.0), size);
        let field = field.translate(vec2(0.0, -tokens::HAIRLINE / 2.0));

        painter.rect_filled(field, tokens::RADIUS, tokens::bg());
        if std::mem::take(&mut self.asked) {
            ui.ctx().memory_mut(|m| m.request_focus(id));
        }
        let focused = ui.ctx().memory(|m| m.has_focus(id));
        frame(&painter, field, tokens::RADIUS, if focused { tokens::accent() } else { tokens::border() });
        let sign = Rect::from_min_size(field.min + vec2(tokens::SPACE_2, 0.0), vec2(tokens::ICON, size.y));
        icons::icon_in(&painter, "search", sign, tokens::TEXT_MUTED);

        // The chips give way before the words do; the newest stay in sight.
        let chips_room = chips_wide.min(size.x - before - after - least).max(0.0);
        let strip = Rect::from_min_size(field.min + vec2(before, 0.0), vec2(chips_room, size.y));
        if let Some(n) = chip_strip(ui, id, strip, shown.chips, &chips) {
            did = Did::TookChip(n);
        }
        let typing = Rect::from_min_max(pos2(strip.right(), field.top()), pos2(field.right() - after, field.bottom()));
        if words.is_empty() && chips.is_empty() {
            let color = tokens::TEXT_MUTED;
            text(&painter, typing.left_center(), Align2::LEFT_CENTER, hint, Type::Menu, color);
        }
        // A press anywhere in the field is a press in the words.
        if ui.interact(field, id.with("whole"), Sense::click()).clicked() {
            ui.ctx().memory_mut(|m| m.request_focus(id));
        }
        let was_empty = words.is_empty();
        let typed = bare(ui, id, typing, words, Type::Menu, Align::LEFT).accessible_name(hint);

        let mut left = field.right() - after;
        if !count.is_empty() {
            let at = pos2(left + tokens::SPACE_1, field.center().y);
            text(&painter, at, Align2::LEFT_CENTER, &count, Type::Number, tokens::TEXT_MUTED);
        }
        left += counted;
        for (n, button) in shown.buttons.iter().enumerate() {
            left += tokens::SPACE_1;
            let rect = Rect::from_center_size(pos2(left + BUTTON / 2.0, field.center().y), vec2(BUTTON, BUTTON));
            left += BUTTON;
            let look = Button::new(button.icon).icon_size(tokens::ICON_SMALL);
            let response = tip(look.show(ui, id.with(("button", n)), rect), button.tip, None);
            if response.clicked() {
                did = Did::Pressed(n);
            } else if let Some(at) = keys::menu_wanted(&response) {
                did = Did::Menu(n, at);
            }
        }

        if typed.changed() {
            self.stays = false;
            (self.lit, self.closed) = (None, false);
            did = Did::Typed;
        }
        if typed.has_focus() && !self.had_focus {
            (self.lit, self.closed) = (None, false);
        }
        let list = Rect::from_min_size(field.left_bottom() + vec2(0.0, tokens::SPACE_1), vec2(size.x, 0.0));
        // The press that chooses takes the focus away first.
        let open = (typed.has_focus() || typed.lost_focus() || self.had_focus) && !self.closed;
        let pressed_offer = if open { self.offers(ui, id, list, shown.offers) } else { None };
        if let Some(n) = pressed_offer {
            typed.request_focus();
            (self.lit, self.closed, self.stays) = (None, true, true);
            did = Did::ChoseOffer(n);
        } else if typed.lost_focus() && std::mem::take(&mut self.stays) {
            typed.request_focus();
        } else if typed.lost_focus() {
            did = self.left(ui, &typed, shown, did);
        } else if typed.has_focus() && was_empty && !typed.changed() && keys::took_back(ui.ctx()) {
            did = shown.chips.len().checked_sub(1).map_or(did, Did::TookChip);
        }
        self.had_focus = ui.ctx().memory(|m| m.has_focus(id));
        did
    }

    /// Enter and Esc take the focus from a field; what they mean depends on the list.
    fn left(&mut self, ui: &Ui, typed: &egui::Response, shown: &Shown<'_>, did: Did) -> Did {
        let (_, enter) = keys::list_keys(ui.ctx());
        if keys::escaped(ui.ctx()) {
            if !self.closed && !shown.offers.is_empty() {
                self.closed = true;
                typed.request_focus();
                return did;
            }
            return Did::Dropped;
        }
        if enter && let Some(n) = self.lit.take().filter(|n| *n < shown.offers.len() && !self.closed) {
            self.closed = true;
            typed.request_focus();
            return Did::ChoseOffer(n);
        }
        if did == Did::Nothing { Did::Kept } else { did }
    }

    fn offers(&mut self, ui: &Ui, id: Id, at: Rect, offers: &[Offer]) -> Option<usize> {
        if offers.is_empty() {
            return None;
        }
        let (step, _) = keys::list_keys(ui.ctx());
        let last = offers.len() - 1;
        self.lit = match (self.lit, step) {
            (lit, 0) => lit.filter(|n| *n <= last),
            (None, 1..) => Some(0),
            (None | Some(0), _) if step < 0 => Some(last),
            (Some(n), _) => Some(n.saturating_add_signed(step as isize)).map(|n| if n > last { 0 } else { n }),
            (None, _) => None,
        };
        let mut chosen = None;
        menu::level(ui.ctx(), id.with("offers"), (at.min, Align2::LEFT_TOP), |ui| {
            for (n, offer) in offers.iter().enumerate() {
                let inner = at.width() - 2.0 * (tokens::SPACE_1 + tokens::HAIRLINE);
                let (rect, row) = ui.allocate_exact_size(vec2(inner, tokens::CONTROL), Sense::click());
                if self.lit == Some(n) || row.hovered() {
                    ui.painter().rect_filled(rect, tokens::SQUARE, tokens::menu_hover());
                }
                let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
                let sign = inside.with_max_x(inside.left() + tokens::ICON);
                icons::icon_in(ui.painter(), &offer.icon, sign, tokens::TEXT);
                let words = pos2(sign.right() + tokens::SPACE_2, rect.center().y);
                text(ui.painter(), words, Align2::LEFT_CENTER, &offer.words, Type::Menu, tokens::TEXT);
                let color = tokens::TEXT_MUTED;
                text(ui.painter(), inside.right_center(), Align2::RIGHT_CENTER, offer.count, Type::Number, color);
                // At once when it goes down: letting go would come after the field has closed the list.
                let down = ui.input(|i| i.pointer.button_pressed(PointerButton::Primary));
                if down && row.contains_pointer() {
                    chosen = Some(n);
                }
            }
        });
        chosen
    }
}

fn chip_width(painter: &egui::Painter, words: &str) -> f32 {
    tokens::SPACE_1 + width(painter, words, Type::LabelStrong) + CROSS
}

/// Gives the chip whose cross was pressed.
fn chip_strip(ui: &mut Ui, id: Id, strip: Rect, chips: &[String], widths: &[f32]) -> Option<usize> {
    if chips.is_empty() || !strip.is_positive() {
        return None;
    }
    let mut inside = ui.new_child(UiBuilder::new().max_rect(strip).id_salt(id.with("chips")));
    inside.shrink_clip_rect(strip);
    let all: f32 = widths.iter().map(|w| w + tokens::SPACE_1).sum();
    let mut left = strip.left() - (all - strip.width()).max(0.0);
    let mut taken = None;
    for (n, (words, wide)) in chips.iter().zip(widths).enumerate() {
        let rect = Rect::from_center_size(pos2(left + wide / 2.0, strip.center().y), vec2(*wide, CHIP));
        inside.painter().rect_filled(rect, tokens::RADIUS_SMALL, tokens::faded(tokens::accent(), tokens::TINT));
        let at = pos2(rect.left() + tokens::SPACE_1, rect.center().y);
        text(inside.painter(), at, Align2::LEFT_CENTER, words, Type::LabelStrong, tokens::accent());
        let cross = rect.with_min_x(rect.right() - CROSS);
        let button = inside.interact(cross, id.with(("chip", n)), Sense::click());
        let shade = if button.hovered() { 1.0 } else { tokens::HOVER_LINE };
        let color = tokens::faded(tokens::accent(), shade);
        icons::icon(inside.painter(), "close", cross.center(), tokens::ICON_CROSS, color);
        if button.clicked() {
            taken = Some(n);
        }
        left += wide + tokens::SPACE_1;
    }
    taken
}
