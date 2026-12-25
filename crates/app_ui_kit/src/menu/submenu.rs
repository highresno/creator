//! A menu inside a menu: it opens beside its row, with the pointer or with the arrow keys.

use super::{Menu, Pressed, Row, level, next_row, scrolled};
use crate::tokens;
use egui::{Align2, Context, Id, Vec2, pos2};

/// The submenu that is open in a menu, and since when the pointer has been on another row.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sub {
    row: Id,
    left_at: Option<f64>,
    width: f32,
    /// The row in it the arrow keys are on. Then all keys are for it.
    lit: Option<usize>,
    /// The keys came to that row in the last picture.
    is_moved: bool,
    /// The keys went out of it, and the pointer has not moved since.
    is_left: bool,
}

pub(super) fn submenu_of(menu: Id) -> Id {
    menu.with("submenu")
}

/// The keys are for the submenu that is open in this menu.
pub(super) fn has_keys(ctx: &Context, menu: Id) -> bool {
    ctx.data(|d| d.get_temp::<Sub>(submenu_of(menu))).is_some_and(|s| s.lit.is_some())
}

impl Menu<'_> {
    /// A row that opens more rows beside it while the pointer is on it. They share an edge with this menu.
    pub fn submenu(&mut self, row: &Row<'_>, rows: impl FnOnce(&mut Menu<'_>)) {
        let ctx = self.ui.ctx().clone();
        let (slot, key) = (submenu_of(self.id), self.id.with(("row", self.count)));
        let number = self.count;
        let (rect, over, clicked) = self.draw_row(row, true);
        let open = ctx.data(|d| d.get_temp::<Sub>(slot));
        let by_enter = self.lit.is_some_and(|(at, enter)| enter && at == number);
        let goes_in = over && !has_keys(&ctx, self.id) && (self.pressed.side > 0 || by_enter);
        if (over || clicked) && open.is_none_or(|o| o.row != key) && (goes_in || self.may_switch(open)) {
            let width = tokens::MENU_MIN_WIDTH;
            let new = Sub { row: key, left_at: None, width, lit: None, is_moved: false, is_left: false };
            ctx.data_mut(|d| {
                d.insert_temp(slot, new);
                d.remove::<Sub>(submenu_of(key));
            });
        }
        let Some(mut sub) = ctx.data(|d| d.get_temp::<Sub>(slot)).filter(|o| o.row == key) else { return };
        // What was pressed is for this one, for one further in, or for the menu it hangs on.
        let (is_deeper, had_keys) = (has_keys(&ctx, key), sub.lit.is_some());
        let had = sub.lit;
        let pressed = if had_keys { self.pressed } else { Pressed::default() };
        let own = if is_deeper { Pressed::default() } else { pressed };
        if own.side < 0 {
            (sub.lit, sub.is_left) = (None, true);
            self.came_back = Some(number);
        }
        if over {
            sub.left_at = None;
        } else {
            self.ui.painter().rect_filled(rect, tokens::SQUARE, tokens::faded(tokens::menu_hover(), tokens::DISABLED));
        }
        let edge = tokens::SPACE_1 + tokens::HAIRLINE;
        let wide = sub.width + 2.0 * edge;
        let fits = rect.right() + edge + wide <= ctx.content_rect().right() - tokens::SPACE_2;
        let left =
            if fits { rect.right() + edge - tokens::HAIRLINE } else { rect.left() - edge - wide + tokens::HAIRLINE };
        let (mut chosen, mut inner, mut pointed) = (false, Vec::new(), None);
        let area = level(&ctx, key.with("menu"), (pos2(left, rect.top() - edge), Align2::LEFT_TOP), |ui| {
            scrolled(ui, f32::INFINITY, |ui| {
                let mut menu = Menu::new(ui, key, sub.width, sub.lit.map(|at| (at, own.enter)));
                menu.pressed = pressed;
                (menu.follows, menu.is_left) = (sub.is_moved, sub.is_left);
                rows(&mut menu);
                pointed = menu.pointed;
                sub.lit = menu.came_back.or(sub.lit);
                sub.is_moved = goes_in || own.step != 0;
                if goes_in {
                    sub.is_left = false;
                    sub.lit = menu.open_rows.first().copied();
                } else if own.step != 0 {
                    sub.lit = next_row(sub.lit, &menu.open_rows, own.step);
                }
                chosen = menu.chosen;
                sub.width = sub.width.max(menu.widest);
                inner = std::mem::take(&mut menu.places);
            });
        });
        let is_inside =
            ctx.pointer_latest_pos().is_some_and(|p| area.contains(p) || inner.iter().any(|r| r.contains(p)));
        if is_inside && !sub.is_left {
            sub.left_at = None;
        }
        if ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
            sub.is_left = false;
            // The keys go on from where the pointer is.
            sub.lit = if is_inside { pointed.or(sub.lit) } else { None };
            // On its way in here it may have crossed other rows.
            self.pointed = if is_inside { Some(number) } else { self.pointed };
        }
        if sub.lit != had {
            ctx.request_repaint();
        }
        self.places.push(area);
        self.places.append(&mut inner);
        self.chosen |= chosen;
        // Another row may have closed it.
        if ctx.data(|d| d.get_temp::<Sub>(slot)).is_some_and(|o| o.row == key) {
            ctx.data_mut(|d| d.insert_temp(slot, sub));
        }
    }

    /// The pointer is on another row than the one that is open. On its way into the submenu it may cross that row, so
    /// it gets a moment.
    fn may_switch(&self, open: Option<Sub>) -> bool {
        let Some(mut open) = open else { return true };
        let ctx = self.ui.ctx();
        let now = ctx.input(|i| i.time);
        let since = *open.left_at.get_or_insert(now);
        if now - since > tokens::SUBMENU_WAITS {
            return true;
        }
        ctx.data_mut(|d| d.insert_temp(submenu_of(self.id), open));
        ctx.request_repaint();
        false
    }

    pub(super) fn leave_submenu(&self) {
        let slot = submenu_of(self.id);
        let open = self.ui.ctx().data(|d| d.get_temp::<Sub>(slot));
        if open.is_some() && self.may_switch(open) {
            self.ui.ctx().data_mut(|d| d.remove::<Sub>(slot));
        }
    }
}
