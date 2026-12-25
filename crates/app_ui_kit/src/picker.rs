//! The colour picker. There is one, and it is the same wherever a colour is chosen: a value, a stop of a gradient, a
//! label. Who opens it asks with [`open`] and hears what he chose from [`answer`].
//!
//! Outside it, or Enter, keeps the colour; Esc takes it back. The colours he keeps are in `App::shelf`.

mod area;
mod lines;
mod loupe;
mod swatches;

pub use area::{Track, handle};
pub use loupe::{Probe, SEEN, glass_over, place_on, sample};

use crate::buttons::{Button, Look, tip};
use crate::paint::{hairline, text_in};
use crate::tokens::{self, Type};
use crate::{Desk, keys, menu};
use app_color::Picked;
use app_commands::shelf::same;
use egui::{Align2, Area, Color32, Context, Id, LayerId, Order, Rect, Ui, UiBuilder, pos2, vec2};
use egui::{Pos2, Sense, StrokeKind};
use std::collections::VecDeque;

pub struct Asked<'a> {
    /// Who asks. The same one again while it is open closes it.
    pub id: Id,
    pub title: &'a str,
    /// It opens beside this.
    pub anchor: Rect,
    pub color: [f64; 4],
    /// Something may show through.
    pub alpha: bool,
    /// May be brighter than white.
    pub bright: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    /// He is still picking: this is what it is now.
    Going([f64; 4]),
    Kept,
    /// Back to what it was.
    Dropped,
}

#[derive(Debug, Clone)]
struct Open {
    id: Id,
    title: String,
    anchor: Rect,
    alpha: bool,
    bright: bool,
    first: [f64; 4],
    picked: Picked,
    changed: bool,
    /// The press that opened it must not close it.
    new: bool,
    /// How high it was last time, to find room for it.
    height: f32,
    /// What he types in the field with the whole colour.
    typed: Option<String>,
    /// Text was typed in it in the last picture: Enter and Esc are for that.
    typing: bool,
    /// What it was when he began to drag a number.
    held: Option<(Picked, f64)>,
    /// He wrote the whole colour and pressed Enter: that is the one.
    written: bool,
    naming: Option<swatches::Naming>,
}

impl Open {
    fn change(&mut self, to: Picked) {
        let stops = if self.bright { to.stops } else { 0.0 };
        let alpha = if self.alpha { to.alpha } else { 1.0 };
        let to = Picked { stops, alpha, ..to };
        self.changed |= to != self.picked;
        self.picked = to;
    }
}

fn slot() -> Id {
    Id::unique("the_colour_picker")
}

/// Who asked, and what has not been fetched yet.
type Said = (Option<Id>, VecDeque<Answer>);

fn answers() -> Id {
    Id::unique("the_colour_picker_says")
}

/// The one that this press closed: the click that comes of it does not open it again.
fn closed() -> Id {
    Id::unique("the_colour_picker_closed")
}

pub fn open(ctx: &Context, asked: &Asked<'_>) {
    if ctx.data_mut(|d| d.remove_temp::<Option<Id>>(closed())) == Some(Some(asked.id)) {
        return;
    }
    let picked = Picked::of(asked.color, None);
    let new = Open {
        id: asked.id,
        title: asked.title.to_owned(),
        anchor: asked.anchor,
        alpha: asked.alpha,
        bright: asked.bright,
        first: asked.color,
        picked,
        changed: false,
        new: true,
        height: ctx.data(|d| d.get_temp(slot().with("height"))).unwrap_or(tokens::PICKER_HEIGHT),
        typed: None,
        typing: false,
        held: None,
        written: false,
        naming: None,
    };
    ctx.data_mut(|d| d.insert_temp(slot(), new));
}

/// The next thing he did since this was asked last. Ask until there is nothing more.
pub fn answer(ctx: &Context, id: Id) -> Option<Answer> {
    ctx.data_mut(|d| {
        let said = d.get_temp_mut_or_default::<Said>(answers());
        if said.0 == Some(id) { said.1.pop_front() } else { None }
    })
}

pub fn is_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some()
}

/// As `#RRGGBB`, for what keeps a colour as a word, such as a label.
pub fn written(color: [f64; 4]) -> String {
    app_color::hex(Picked::of(color, None))
}

pub fn is_open_for(ctx: &Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some_and(|o| o.id == id)
}

fn say(ctx: &Context, id: Id, answer: Answer) {
    ctx.data_mut(|d| {
        let said = d.get_temp_mut_or_default::<Said>(answers());
        if said.0 != Some(id) {
            *said = (Some(id), VecDeque::new());
        }
        // Of the colours on the way only the last one matters.
        if matches!((said.1.back(), answer), (Some(Answer::Going(_)), Answer::Going(_))) {
            said.1.pop_back();
        }
        said.1.push_back(answer);
    });
    ctx.request_repaint();
}

/// After all panels, once in each picture.
pub fn show(ui: &Ui, desk: &mut Desk) {
    let ctx = ui.ctx();
    if !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
        ctx.data_mut(|d| d.remove::<Option<Id>>(closed()));
    }
    let Some(mut now) = ctx.data(|d| d.get_temp::<Open>(slot())) else { return };
    // A press beside an open menu closes only that.
    let menu = menu::any_open(ctx);
    let wide = tokens::PICKER[usize::from(desk.app.shelf.advanced)];
    let at = place(ctx.content_rect(), now.anchor, vec2(wide, now.height));
    let id = slot().with("area");
    if now.new {
        ctx.move_to_top(LayerId::new(Order::Foreground, id));
    }
    now.changed = false;
    let from_picture = loupe::taken(ctx);
    if let Some(color) = from_picture.color {
        now.change(Picked { alpha: now.picked.alpha, ..Picked::of(color, Some(now.picked)) });
    }
    let area = Area::new(id).order(Order::Foreground).fixed_pos(at).constrain(false);
    let whole = Rect::from_min_size(at, vec2(wide, now.height));
    area.show(ctx, |ui| {
        ui.allocate_rect(whole, Sense::click_and_drag());
        ui.painter().rect_filled(whole, tokens::RADIUS_FLOATING, tokens::floating());
        ui.painter().rect_stroke(whole, tokens::RADIUS_FLOATING, hairline(tokens::border()), StrokeKind::Inside);
        let inside = whole.shrink(tokens::SPACE_3 + tokens::HAIRLINE);
        let mut child = ui.new_child(UiBuilder::new().max_rect(inside).id_salt("inside"));
        let bottom = body(&mut child, desk, &mut now, inside);
        now.height = bottom - at.y + tokens::SPACE_3 + tokens::HAIRLINE;
    });
    ctx.data_mut(|d| d.insert_temp(slot().with("height"), now.height));
    if now.changed {
        say(ctx, now.id, Answer::Going(now.picked.color()));
    }
    let typing = ctx.text_edit_focused();
    let busy = menu || typing || now.typing;
    now.typing = typing;
    let outside =
        ctx.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| whole.contains(p)));
    let outside = outside && !menu && !now.new && !from_picture.over;
    now.new = false;
    if outside || now.written || (!busy && keys::entered(ctx)) {
        close(ctx, desk, &now, Answer::Kept);
        if outside {
            ctx.data_mut(|d| d.insert_temp(closed(), Some(now.id)));
        }
    } else if !busy && keys::escaped(ctx) {
        close(ctx, desk, &now, Answer::Dropped);
    } else {
        ctx.data_mut(|d| d.insert_temp(slot(), now));
    }
}

fn close(ctx: &Context, desk: &mut Desk, now: &Open, answer: Answer) {
    let color = now.picked.color();
    if answer == Answer::Kept && !same(&color, &now.first) {
        desk.app.shelf.used(color);
    }
    ctx.data_mut(|d| d.remove::<Open>(slot()));
    say(ctx, now.id, answer);
}

/// To the right of what it is for, else to the left, and all of it inside the window.
fn place(window: Rect, anchor: Rect, size: egui::Vec2) -> Pos2 {
    let gap = tokens::SPACE_2;
    let (least, most) = (window.min + vec2(gap, gap), window.max - size - vec2(gap, gap));
    let right = anchor.right() + gap;
    let left = anchor.left() - size.x - gap;
    let x = if right <= most.x {
        right
    } else if left >= least.x {
        left
    } else {
        anchor.left().min(most.x).max(least.x)
    };
    pos2(x, (anchor.top() - tokens::SPACE_3).min(most.y).max(least.y)).round()
}

/// Rows under each other, all as wide as the picker.
struct Rows {
    left: f32,
    right: f32,
    y: f32,
}

impl Rows {
    fn next(&mut self, height: f32) -> Rect {
        let rect = Rect::from_min_max(pos2(self.left, self.y), pos2(self.right, self.y + height));
        self.y = rect.bottom() + tokens::SPACE_2;
        rect
    }

    /// A new section, with a line over it.
    fn line(&mut self, ui: &Ui) {
        let rect = self.next(tokens::HAIRLINE);
        ui.painter().rect_filled(rect, tokens::SQUARE, tokens::border());
    }
}

/// Gives where it ends.
fn body(ui: &mut Ui, desk: &mut Desk, now: &mut Open, inside: Rect) -> f32 {
    let shelf = &mut desk.app.shelf;
    let mut rows = Rows { left: inside.left(), right: inside.right(), y: inside.top() };
    let head = rows.next(tokens::TILE);
    text_in(ui.painter(), head, Align2::LEFT_CENTER, &now.title, Type::MenuStrong, tokens::TEXT);
    let tile = head.with_min_x(head.right() - tokens::TILE);
    let more = Button::new("panel_properties").look(Look::Tile).on(shelf.advanced);
    let more = more.show(ui, ui.scope_id().with("advanced"), tile);
    if tip(more, app_labels::text("picker.advanced"), None).clicked() {
        shelf.advanced = !shelf.advanced;
    }
    let mut picked = now.picked;
    if area::field(ui, ui.scope_id().with("field"), rows.next(tokens::PICKER_FIELD), &mut picked) {
        now.change(picked);
    }
    let hue = |part: f64| tokens::screen(Picked { hue: part * 360.0, saturation: 1.0, value: 1.0, ..picked }.screen());
    let colors: Vec<Color32> = (0..=6u8).map(|sixth| hue(f64::from(sixth) / 6.0)).collect();
    let at = picked.hue / 360.0;
    let track = Track { colors: &colors, at, thumb: hue(at) };
    if let Some(to) = track.show(ui, ui.scope_id().with("hue"), rows.next(tokens::TRACK_HEIGHT)) {
        now.change(Picked { hue: (to * 360.0).min(359.99), ..now.picked });
    }
    if shelf.advanced {
        rows.line(ui);
        lines::models(ui, shelf, rows.next(tokens::CONTROL_SMALL));
        lines::channels(ui, now, shelf.model, || rows.next(tokens::CONTROL));
        if now.alpha || now.bright {
            rows.line(ui);
        }
        if now.alpha {
            lines::alpha(ui, now, rows.next(tokens::CONTROL));
        }
        if now.bright {
            lines::brightness(ui, now, rows.next(tokens::CONTROL));
        }
    }
    lines::written(ui, shelf, now, rows.next(tokens::TILE));
    if shelf.advanced {
        lines::compare(ui, now, rows.next(tokens::PICKER_COMPARE));
    }
    rows.line(ui);
    if !shelf.recent.is_empty() {
        swatches::recent(ui, shelf, now, &mut rows);
        rows.line(ui);
    }
    swatches::folder(ui, desk, now, &mut rows);
    rows.y - tokens::SPACE_2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stands_beside_what_it_is_for_and_inside_the_window() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
        let at = |x: f32, y: f32| place(window, Rect::from_min_size(pos2(x, y), vec2(28.0, 16.0)), vec2(272.0, 414.0));
        assert_eq!(at(100.0, 200.0), pos2(136.0, 188.0));
        assert_eq!(at(1550.0, 230.0), pos2(1270.0, 218.0), "no room to the right");
        assert_eq!(at(100.0, 880.0).y, 478.0, "it ends over the edge of the window");
        assert_eq!(at(100.0, 0.0).y, 8.0);
    }
}
