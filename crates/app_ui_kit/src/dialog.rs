//! A window over the panels: a title he can move it by, a cross, and room for what is in it. Settings and export are
//! such windows. It closes with the cross, Esc, or a click beside it.

use crate::buttons::{Button, tip};
use crate::paint::{bottom_line, frame, text};
use crate::tokens::{self, Type};
use crate::{keys, menu, panel, window_frame};
use egui::{Align2, Area, Context, Id, LayerId, Order, PointerButton, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dialog {
    /// Where he left it. `None` = in the middle.
    pub at: Option<Pos2>,
    held: Option<Held>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    grip: Vec2,
    before: Option<Pos2>,
}

/// A dialog that is opened with a request, and closed by him.
#[derive(Default)]
pub struct Opened {
    pub dialog: Dialog,
    is_open: bool,
}

impl Opened {
    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Draws nothing while it is closed.
    pub fn show(&mut self, ctx: &Context, name: &str, title: &str, size: [f32; 2], draw: impl FnOnce(&mut Ui, Rect)) {
        if self.is_open {
            ((), self.is_open) = self.dialog.show(ctx, name, title, size.into(), draw);
        }
    }
}

impl Dialog {
    /// Gives what `draw` gives, and whether it stays open. `size` is made smaller when the window has less room.
    pub fn show<T>(
        &mut self,
        ctx: &Context,
        name: &str,
        title: &str,
        size: Vec2,
        draw: impl FnOnce(&mut Ui, Rect) -> T,
    ) -> (T, bool) {
        let screen = ctx.content_rect();
        let size = size.min(screen.size() - Vec2::splat(2.0 * tokens::SPACE_4));
        let rect = Rect::from_min_size(place(self.at, size, screen), size);
        let (mut closes, typing) = (false, ctx.text_edit_focused());
        let now = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(open_now(), now));
        let area = Area::new(Id::unique(("dialog", name))).order(Order::Middle).fixed_pos(rect.min).constrain(false);
        let drawn = area.show(ctx, |ui| {
            // What is under it does not see the pointer.
            ui.allocate_rect(rect, Sense::click_and_drag());
            ui.painter().rect_filled(rect, tokens::RADIUS, tokens::floating());
            let (head, body) = rect.split_top_bottom_at_y(rect.top() + tokens::CONTROL);
            closes = self.head(ui, head, title, rect.min);
            let drawn = panel::inside(ui, body.shrink2(vec2(tokens::HAIRLINE, 0.0)), name, |ui| draw(ui, body));
            frame(ui.painter(), rect, tokens::RADIUS, tokens::border());
            drawn
        });
        let moving = self.held.is_some() || is_under(ctx, name);
        let outside =
            ctx.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| rect.contains(p)));
        // An open menu is closed first.
        let free = !moving && !window_frame::is_held(ctx) && !menu::any_open(ctx) && !menu::was_open(ctx);
        let escaped = keys::escaped(ctx) && !typing;
        (drawn.inner, !(closes || (free && (outside || escaped))))
    }

    /// The title and the cross. `true` when the cross was clicked.
    fn head(&mut self, ui: &Ui, head: Rect, title: &str, corner: Pos2) -> bool {
        bottom_line(ui.painter(), head, tokens::border());
        let words = head.left_center() + vec2(tokens::SPACE_3, 0.0);
        text(ui.painter(), words, Align2::LEFT_CENTER, title, Type::Menu, tokens::TEXT);
        let id = ui.scope_id().with("title");
        let bar = ui.interact(head, id, Sense::click_and_drag());
        if bar.drag_started_by(PointerButton::Primary)
            && let Some(pressed) = keys::pressed_at(ui.ctx())
        {
            self.held = Some(Held { grip: pressed - corner, before: self.at });
        }
        if let Some(held) = self.held {
            if keys::cancelled(ui.ctx()) {
                self.at = held.before;
                self.held = None;
            } else if let Some(pointer) = bar.interact_pointer_pos().filter(|_| bar.dragged()) {
                self.at = Some(pointer - held.grip);
            } else {
                self.held = None;
            }
        }
        let cross = panel::small_button(head, head.right() - tokens::SPACE_1 - tokens::CONTROL_SMALL);
        tip(Button::new("close").show(ui, id.with("close"), cross), app_labels::text("menu.close"), None).clicked()
    }
}

fn open_now() -> Id {
    Id::unique("a_dialog_is_open")
}

/// Is one of them open, in this picture or the one before?
pub(crate) fn any_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(open_now())).is_some_and(|at| at + 1 >= ctx.cumulative_pass_nr())
}

/// Before a dialog that has to be answered: it lies over everything, and what is under it is dark and hears nothing.
/// `name` = that of the dialog.
pub fn veil(ctx: &Context, name: &'static str) {
    let id = Id::unique(("veil", name));
    let whole = ctx.content_rect();
    let area = Area::new(id).order(Order::Middle).fixed_pos(whole.min).constrain(false);
    area.show(ctx, |ui| {
        ui.allocate_rect(whole, Sense::click_and_drag());
        ui.painter().rect_filled(whole, tokens::SQUARE, tokens::SCRIM);
    });
    for layer in [id, Id::unique(("dialog", name))] {
        ctx.move_to_top(LayerId::new(Order::Middle, layer));
    }
    let now = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(veil_now(), (name, now)));
}

fn veil_now() -> Id {
    Id::unique("the_veil")
}

/// Another dialog has a veil under it, so this one can not be meant.
fn is_under(ctx: &Context, name: &str) -> bool {
    let veil = ctx.data(|d| d.get_temp::<(&'static str, u64)>(veil_now()));
    veil.is_some_and(|(over, at)| over != name && at + 1 >= ctx.cumulative_pass_nr())
}

/// Something that hangs under the button it belongs to, no higher than what is in it. `corner` = its upper right corner.
/// Gives whether it stays open.
pub fn under(ctx: &Context, name: &str, corner: Pos2, width: f32, draw: impl FnOnce(&mut Ui)) -> bool {
    let typing = ctx.text_edit_focused();
    let area = Area::new(Id::unique(("under", name))).order(Order::Foreground);
    let shown = area.fixed_pos(corner - vec2(width, 0.0)).show(ctx, |ui| {
        let ground = ui.painter().add(egui::Shape::Noop);
        ui.set_width(width);
        draw(ui);
        let rect = ui.min_rect();
        let fill = egui::Shape::rect_filled(rect, tokens::RADIUS, tokens::floating());
        ui.painter().set(ground, fill);
        frame(ui.painter(), rect, tokens::RADIUS, tokens::BORDER_CONTROL);
    });
    let rect = shown.response.rect;
    let beside = ctx.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| rect.contains(p)));
    !(beside || (keys::escaped(ctx) && !typing))
}

/// Some of the title always stays on screen, so he can get hold of it.
fn place(at: Option<Pos2>, size: Vec2, screen: Rect) -> Pos2 {
    let at = at.unwrap_or(screen.center() - size / 2.0);
    let left = at.x.clamp(screen.left() + tokens::DIALOG_GRIP - size.x, screen.right() - tokens::DIALOG_GRIP);
    let top = at.y.clamp(screen.top(), (screen.bottom() - tokens::CONTROL).max(screen.top()));
    pos2(left.round(), top.round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_can_always_be_reached() {
        let (screen, size) = (Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)), vec2(1100.0, 660.0));
        assert_eq!(place(None, size, screen), pos2(250.0, 120.0));
        for at in [pos2(-5000.0, -50.0), pos2(9000.0, 9000.0)] {
            let title = Rect::from_min_size(place(Some(at), size, screen), vec2(size.x, tokens::CONTROL));
            let seen = title.intersect(screen);
            assert!(seen.width() >= tokens::DIALOG_GRIP && seen.height() >= tokens::CONTROL, "{seen}");
        }
    }
}
