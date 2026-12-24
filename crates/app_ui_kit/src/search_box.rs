//! The search window: a field, and what fits under it. What there is to find is up to the panel that opens it.

use crate::paint::{bottom_line, frame};
use crate::tokens::{self, Type};
use crate::{icons, keys, menu, scroll, text_input};
use egui::{Align, Area, Context, Id, Order, Pos2, Sense, vec2};

/// One thing that can be found.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// What is given back when it is chosen.
    pub code: String,
    pub icon: String,
    pub name: String,
    /// What it is, or why it can not be used now.
    pub about: String,
    pub grey: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Looking,
    Closed,
    Chosen(String),
    /// The right button on one.
    Marked(String),
}

#[derive(Debug, Clone, Default)]
pub struct SearchBox {
    pub words: String,
    picked: usize,
    at: Pos2,
    new: bool,
}

const FIELD: f32 = 44.0;

impl SearchBox {
    /// Opens with its corner by the pointer, moved so that all of it is on screen.
    pub fn at(at: Pos2) -> Self {
        Self { at, new: true, ..Self::default() }
    }

    pub fn show(&mut self, ctx: &Context, hits: impl Fn(&str) -> Vec<Hit>) -> Found {
        let mut found = Found::Looking;
        let (step, enter) = keys::list_keys(ctx);
        let id = Id::unique("search_box");
        let area = Area::new(id).order(Order::Foreground).fixed_pos(self.at).constrain(true);
        let shown = area.show(ctx, |ui| {
            let ground = ui.painter().add(egui::Shape::Noop);
            ui.set_width(tokens::SEARCH_WIDTH);
            let (field, _) = ui.allocate_exact_size(vec2(tokens::SEARCH_WIDTH, FIELD), Sense::hover());
            bottom_line(ui.painter(), field, tokens::border());
            icons::icon_in(ui.painter(), "search", field.with_max_x(field.left() + 40.0), tokens::TEXT_MUTED);
            let place = field.with_min_x(field.left() + 42.0).with_max_x(field.right() - tokens::SPACE_3);
            let typing = text_input::bare(ui, id.with("field"), place, &mut self.words, Type::Large, Align::LEFT);
            if self.new || typing.lost_focus() {
                typing.request_focus();
            }
            if typing.changed() {
                self.picked = 0;
            }
            let hits = hits(&self.words);
            let last = hits.len().saturating_sub(1);
            self.picked = self.picked.saturating_add_signed(step as isize).min(last);
            egui::Frame::NONE.inner_margin(tokens::SPACE_1).show(ui, |ui| {
                ui.set_max_height(tokens::SEARCH_LIST);
                scroll::down_to_fit(ui, "hits", |ui| {
                    for (i, hit) in hits.iter().enumerate() {
                        let row = menu::hit(ui, &hit.icon, &hit.name, &hit.about, (i == self.picked, hit.grey));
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
                });
            });
            let all = ui.min_rect();
            ui.painter().set(ground, egui::Shape::rect_filled(all, tokens::RADIUS, tokens::floating()));
            frame(ui.painter(), all, tokens::RADIUS, tokens::border());
        });
        let outside = ctx.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.response.rect.contains(p))
        });
        if found == Found::Looking && (keys::escaped(ctx) || (outside && !self.new)) {
            found = Found::Closed;
        }
        self.new = false;
        found
    }
}
