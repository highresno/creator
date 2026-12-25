//! The search window: a field, and what fits under it. What there is to find is up to the panel that opens it.

use crate::paint::{bottom_line, frame, key_badge, text, text_in};
use crate::tokens::{self, Type};
use crate::{icons, keys, scroll, text_input};
use egui::{Align, Align2, Area, Color32, Context, Id, Order, Pos2, Rect, Response, Sense, Ui, pos2, vec2};

/// One thing that can be found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Hit {
    /// What is given back when it is chosen.
    pub code: String,
    pub icon: String,
    pub name: String,
    /// What it is, or why it can not be used now.
    pub about: String,
    /// The key that does the same.
    pub key: Option<&'static str>,
    pub grey: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Looking,
    Closed,
    Chosen(String),
    /// The right button on one.
    Marked(String),
    /// Space in the empty field: he wants to search in something else.
    Again,
}

/// Where the window hangs on the pointer. It is moved so that all of it is on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hang {
    /// The pointer is in the middle of the field.
    Middle(Pos2),
    /// The pointer is on its icon.
    Icon(Pos2),
}

impl Default for Hang {
    fn default() -> Self {
        Self::Middle(Pos2::ZERO)
    }
}

impl Hang {
    fn corner(self, screen: Rect) -> Pos2 {
        let at = match self {
            Self::Middle(at) => at - vec2(tokens::SEARCH_WIDTH / 2.0, 30.0),
            Self::Icon(at) => at - vec2(36.0, 28.0),
        };
        let edge = tokens::SPACE_3;
        let most = screen.right_bottom() - vec2(tokens::SEARCH_WIDTH + edge, tokens::SEARCH_LIST + 100.0);
        at.min(most).max(screen.min + vec2(edge, edge))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchBox {
    pub words: String,
    picked: usize,
    hang: Hang,
    new: bool,
    /// The one he is on, unless it is grey.
    lit: Option<String>,
}

const FIELD: f32 = 44.0;

/// The sheet of a search window. Gives where it is.
pub(crate) fn window(ctx: &Context, id: Id, hang: Hang, inside: impl FnOnce(&mut Ui)) -> Rect {
    let corner = hang.corner(ctx.content_rect());
    let area = Area::new(id).order(Order::Foreground).fixed_pos(corner).constrain(true);
    let shown = area.show(ctx, |ui| {
        let ground = ui.painter().add(egui::Shape::Noop);
        ui.set_width(tokens::SEARCH_WIDTH);
        inside(ui);
        let all = ui.min_rect();
        ui.painter().set(ground, egui::Shape::rect_filled(all, tokens::RADIUS_FLOATING, tokens::floating()));
        frame(ui.painter(), all, tokens::RADIUS_FLOATING, tokens::border());
    });
    shown.response.rect
}

/// The line he types in. `hint` stands there until he does.
pub(crate) fn field(ui: &mut Ui, id: Id, words: &mut String, hint: &str) -> Response {
    let (field, _) = ui.allocate_exact_size(vec2(tokens::SEARCH_WIDTH, FIELD), Sense::hover());
    bottom_line(ui.painter(), field, tokens::border());
    icons::icon_in(ui.painter(), "search", field.with_max_x(field.left() + 40.0), tokens::TEXT_MUTED);
    let place = field.with_min_x(field.left() + 42.0).with_max_x(field.right() - tokens::SPACE_3);
    if words.is_empty() {
        text_in(ui.painter(), place, Align2::LEFT_CENTER, hint, Type::Large, tokens::TEXT_MUTED);
    }
    text_input::bare(ui, id, place, words, Type::Large, Align::LEFT)
}

/// Its rows, or that there are none.
pub(crate) fn list(ui: &mut Ui, rows: impl FnOnce(&mut Ui) -> usize) {
    egui::Frame::NONE.inner_margin(tokens::SPACE_1).show(ui, |ui| {
        ui.set_max_height(tokens::SEARCH_LIST - 2.0 * tokens::SPACE_1);
        scroll::down_to_fit(ui, "hits", |ui| {
            if rows(ui) == 0 {
                let high = tokens::CONTROL_TINY + 2.0 * tokens::SPACE_6;
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
                let words = app_labels::text("search.nothing");
                text(ui.painter(), rect.center(), Align2::CENTER_CENTER, words, Type::Menu, tokens::TEXT_MUTED);
            }
        });
    });
}

/// How one row looks.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Line<'a> {
    pub icon: &'a str,
    pub name: &'a str,
    pub about: &'a str,
    pub key: Option<&'a str>,
    /// The one he is on.
    pub lit: bool,
    /// It is on already.
    pub current: bool,
    pub grey: bool,
    /// Something is wrong with it.
    pub danger: bool,
}

pub(crate) fn line(ui: &mut Ui, row: &Line<'_>) -> Response {
    let height = if row.about.is_empty() { 40.0 } else { tokens::SEARCH_ROW };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let painter = ui.painter();
    if row.lit {
        painter.rect_filled(rect, tokens::RADIUS, tokens::surface_overlay());
    }
    let shade = |color: Color32| if row.grey { tokens::faded(color, tokens::DISABLED) } else { color };
    let sign = shade(if row.lit || row.current { tokens::accent() } else { tokens::TEXT_MUTED });
    let left = rect.left() + tokens::SPACE_2;
    icons::icon(painter, row.icon, pos2(left + tokens::ICON / 2.0, rect.center().y), tokens::ICON, sign);
    let words = rect.with_min_x(left + tokens::ICON + tokens::SPACE_3).with_max_x(rect.right() - tokens::SPACE_2);
    let badge = row.key.map(|key| key_badge(painter, words.right_center(), key));
    let words = badge.map_or(words, |b| words.with_max_x(b.left() - tokens::SPACE_3));
    let lines = if row.about.is_empty() { [0.0, 0.0] } else { [-9.0, 9.0] };
    let [top, bottom] = lines.map(|y| words.translate(vec2(0.0, y)));
    let color = match (row.current, row.danger) {
        (true, _) => tokens::accent(),
        (_, true) => tokens::DANGER,
        _ => tokens::TEXT,
    };
    text_in(painter, top, Align2::LEFT_CENTER, row.name, Type::MenuStrong, shade(color));
    text_in(painter, bottom, Align2::LEFT_CENTER, row.about, Type::Label, tokens::TEXT_MUTED);
    response
}

impl SearchBox {
    pub fn at(hang: Hang) -> Self {
        Self { hang, new: true, ..Self::default() }
    }

    /// The code of the one he is on, when it can be chosen.
    pub fn lit(&self) -> Option<&str> {
        self.lit.as_deref()
    }

    pub fn show(&mut self, ctx: &Context, hint: &str, hits: impl Fn(&str) -> Vec<Hit>) -> Found {
        let mut found = Found::Looking;
        if !self.new && self.words.is_empty() && keys::space_again(ctx) {
            found = Found::Again;
        }
        let (step, enter) = keys::list_keys(ctx);
        let id = Id::unique("search_box");
        let hang = self.hang;
        let shown = window(ctx, id, hang, |ui| {
            let typing = field(ui, id.with("field"), &mut self.words, hint);
            if self.new || typing.lost_focus() {
                typing.request_focus();
            }
            if typing.changed() {
                self.picked = 0;
            }
            let hits = hits(&self.words);
            let last = hits.len().saturating_sub(1);
            self.picked = self.picked.saturating_add_signed(step as isize).min(last);
            list(ui, |ui| {
                for (i, hit) in hits.iter().enumerate() {
                    let Hit { icon, name, about, key, grey, .. } = hit;
                    let lit = i == self.picked;
                    let row = line(
                        ui,
                        &Line { icon, name, about, key: *key, lit, current: false, grey: *grey, danger: false },
                    );
                    if row.hovered() && ui.input(|i| i.pointer.is_moving()) {
                        self.picked = i;
                    }
                    if step != 0 && i == self.picked {
                        row.scroll_to_me(None);
                    }
                    if row.secondary_clicked() {
                        found = Found::Marked(hit.code.clone());
                    }
                    if !hit.grey && (row.clicked() || (enter && i == self.picked)) {
                        found = Found::Chosen(hit.code.clone());
                    }
                }
                hits.len()
            });
            self.lit = hits.get(self.picked).filter(|h| !h.grey).map(|h| h.code.clone());
        });
        let outside =
            ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.contains(p)));
        if found == Found::Looking && (keys::escaped(ctx) || (outside && !self.new)) {
            found = Found::Closed;
        }
        self.new = false;
        found
    }
}
