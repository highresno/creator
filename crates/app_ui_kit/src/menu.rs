//! Every menu and dropdown list. Square, one lighter grey, no check marks: what is chosen is violet.

use crate::paint::{self, hairline, text, width};
use crate::tokens::{self, Type};
use crate::{Desk, icons, keys};
use egui::{Align2, Area, Color32, Context, Frame, Id, Margin, Order, Pos2, Rect, Sense, Ui, pos2, vec2};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Open {
    id: Id,
    at: Pos2,
    /// The width all rows had last time.
    width: f32,
    /// The press that opened it must not close it.
    new: bool,
}

fn slot() -> Id {
    Id::unique("the_open_menu")
}

/// Only one menu is open at a time.
pub fn open(ctx: &Context, id: Id, at: Pos2, width: f32) {
    ctx.data_mut(|d| d.insert_temp(slot(), Open { id, at, width, new: true }));
}

pub fn close(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Open>(slot()));
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some_and(|o| o.id == id)
}

pub(crate) fn any_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some()
}

/// Draws the rows when this menu is open.
pub fn show(ctx: &Context, id: Id, rows: impl FnOnce(&mut Menu<'_>)) {
    let Some(mut state) = ctx.data(|d| d.get_temp::<Open>(slot())).filter(|o| o.id == id) else { return };
    let frame = Frame::NONE
        .fill(tokens::MENU)
        .stroke(hairline(tokens::MENU_BORDER))
        .inner_margin(Margin::same(tokens::SPACE_1 as i8));
    let mut chosen = false;
    let shown =
        Area::new(id.with("menu")).order(Order::Foreground).fixed_pos(state.at).constrain(true).show(ctx, |ui| {
            frame.show(ui, |ui| {
                let mut menu = Menu { ui, width: state.width, widest: 0.0, chosen: false };
                rows(&mut menu);
                chosen = menu.chosen;
                state.width = state.width.max(menu.widest);
            });
        });
    let outside = ctx.input(|i| {
        i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| shown.response.rect.contains(p))
    });
    let gone = chosen || keys::escaped(ctx) || (outside && !state.new);
    // A row may have opened another menu.
    if !is_open(ctx, id) {
        return;
    }
    if gone {
        close(ctx);
    } else {
        state.new = false;
        ctx.data_mut(|d| d.insert_temp(slot(), state));
    }
}

pub struct Menu<'a> {
    ui: &'a mut Ui,
    width: f32,
    widest: f32,
    chosen: bool,
}

/// What a row says and whether it can be chosen.
#[derive(Debug, Clone, Default)]
pub struct Row<'a> {
    pub words: &'a str,
    /// The key that does the same.
    pub key: Option<&'a str>,
    /// It is what is chosen now.
    pub current: bool,
    pub grey: bool,
    /// Values stand to the right, like the field they are for.
    pub to_the_right: bool,
}

/// What the pointer does with a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointed {
    No,
    Over,
    Chosen,
}

impl Menu<'_> {
    pub fn row(&mut self, row: &Row<'_>) -> Pointed {
        let painter = self.ui.painter().clone();
        let key_width = row.key.map_or(0.0, |k| width(&painter, k, Type::NumberSmall) + tokens::SPACE_4);
        self.widest = self.widest.max(width(&painter, row.words, Type::Menu) + key_width + 2.0 * tokens::SPACE_2);
        let size = vec2(self.width.max(self.widest), tokens::CONTROL);
        let (rect, response) = self.ui.allocate_exact_size(size, Sense::click());
        let over = response.hovered() && !row.grey;
        if over {
            painter.rect_filled(rect, tokens::SQUARE, tokens::MENU_HOVER);
        }
        let color = if row.current { tokens::ACCENT } else { tokens::TEXT };
        let color = if row.grey { tokens::faded(color, tokens::DISABLED) } else { color };
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        let (at, align) = if row.to_the_right {
            (inside.right_center(), Align2::RIGHT_CENTER)
        } else {
            (inside.left_center(), Align2::LEFT_CENTER)
        };
        text(&painter, at, align, row.words, Type::Menu, color);
        if let Some(key) = row.key {
            let muted = if row.grey { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) } else { tokens::TEXT_MUTED };
            text(&painter, inside.right_center(), Align2::RIGHT_CENTER, key, Type::NumberSmall, muted);
        }
        if over && response.clicked() {
            self.chosen = true;
            return Pointed::Chosen;
        }
        if over { Pointed::Over } else { Pointed::No }
    }

    /// The row of a command: its name, its key, grey when it can not run.
    pub fn command(&mut self, desk: &mut Desk, id: &str) {
        let (words, grey) = (desk.name_of(id), desk.why_not(id).is_some());
        let row = Row { words: &words, key: app_commands::keys::key_of(id), grey, ..Row::default() };
        if self.row(&row) == Pointed::Chosen {
            desk.run(id);
        }
    }

    pub fn line(&mut self) {
        let size = vec2(self.width, 2.0 * tokens::SPACE_1 + tokens::HAIRLINE);
        let (rect, _) = self.ui.allocate_exact_size(size, Sense::hover());
        let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * tokens::SPACE_2, tokens::HAIRLINE));
        self.ui.painter().rect_filled(line, tokens::SQUARE, tokens::MENU_BORDER);
    }
}

/// A word in a tooltip, as wide as it is.
pub(crate) fn word(ui: &mut Ui, words: &str, look: Type, color: Color32) {
    let galley = ui.painter().layout(words.to_owned(), look.font(), color, tokens::SEARCH_WIDTH);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    paint::put(ui.painter(), rect, galley, look);
}

/// One hit in search: icon, name, and what it is or why it is grey.
pub fn hit(ui: &mut Ui, icon: &str, name: &str, about: &str, (picked, grey): (bool, bool)) -> egui::Response {
    let height = if about.is_empty() { 40.0 } else { tokens::SEARCH_ROW };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let painter = ui.painter();
    if picked {
        painter.rect_filled(rect, tokens::RADIUS, tokens::SURFACE_OVERLAY);
    }
    let shade = |color: Color32| if grey { tokens::faded(color, tokens::DISABLED) } else { color };
    let sign = shade(if picked { tokens::ACCENT } else { tokens::TEXT_MUTED });
    let left = rect.left() + tokens::SPACE_2;
    icons::icon(painter, icon, pos2(left + tokens::ICON / 2.0, rect.center().y), tokens::ICON, sign);
    let words = left + tokens::ICON + tokens::SPACE_3;
    let lines = if about.is_empty() { [0.0, 0.0] } else { [-9.0, 9.0] };
    let [top, bottom] = lines.map(|y| pos2(words, rect.center().y + y));
    text(painter, top, Align2::LEFT_CENTER, name, Type::MenuStrong, shade(tokens::TEXT));
    text(painter, bottom, Align2::LEFT_CENTER, about, Type::Label, tokens::TEXT_MUTED);
    response
}
