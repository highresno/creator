//! Every menu and dropdown list. Square, one lighter grey, no check marks: what is chosen is violet.

mod submenu;

use crate::board::on_screen;
use crate::buttons::{Button, badge, tip};
use crate::paint::{self, hairline, text, text_in, width};
use crate::search_box::{self, Hang, Line};
use crate::text_input;
use crate::tokens::{self, Type};
use crate::{Desk, icons, keys, picker};
use egui::{
    Align2, Area, Color32, Context, Frame, Id, LayerId, Margin, Order, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2,
};

use submenu::{Sub, has_keys, submenu_of};

#[derive(Debug, Clone, PartialEq)]
struct Open {
    id: Id,
    at: Pos2,
    /// The width all rows had last time.
    width: f32,
    /// `at` is its right corner, not its left.
    from_right: bool,
    /// The top of the button it hangs under, and how high it was last: with no room below it stands on the button.
    button: Option<f32>,
    tall: f32,
    /// The press that opened it must not close it.
    new: bool,
    /// What he typed to find a row, and the row the arrow keys are on. It is on none before he types or moves, because
    /// some lists try out what they are on.
    typed: String,
    lit: Option<usize>,
    /// The row that is chosen now, where the arrow keys begin.
    current: Option<usize>,
    /// The rows that can be chosen, for the arrow keys in a list without a field.
    open_rows: Vec<usize>,
    /// It is a search window by the pointer, with these words in its empty field.
    window: Option<&'static str>,
    /// Other words for its empty field. Then it hangs on the pointer, with room for a long list under it from the start,
    /// so the field stays where it is while he types.
    hint: Option<&'static str>,
    /// How many pictures have begun since it was drawn.
    waited: u8,
}

/// Opened in one picture it is drawn in that or the next one.
const LONGEST_UNSEEN: u8 = 2;

impl Open {
    fn new(id: Id, at: Pos2, width: f32) -> Self {
        Self {
            id,
            at,
            width,
            from_right: false,
            button: None,
            tall: 0.0,
            new: true,
            typed: String::new(),
            lit: None,
            current: None,
            open_rows: Vec::new(),
            window: None,
            hint: None,
            waited: 0,
        }
    }

    fn under(id: Id, button: Rect, width: f32) -> Self {
        let at = button.left_bottom() + vec2(0.0, tokens::SPACE_1);
        Self { button: Some(button.top()), ..Self::new(id, at, width) }
    }

    /// The arrow keys in a list without a field: from the row that is chosen, past the grey ones. The pointer takes over
    /// as soon as it moves.
    fn step(&mut self, by: i32, is_pointing: bool) {
        if is_pointing {
            self.lit = None;
        }
        if by != 0 {
            self.lit = next_row(self.lit.or(self.current), &self.open_rows, by);
        }
    }

    /// Where it hangs, and by which corner.
    fn place(&self, room: Rect) -> (Pos2, Align2) {
        let above = self.button.map(|top| top - tokens::SPACE_1);
        let above = above.filter(|y| self.at.y + self.tall > room.bottom() && y - self.tall >= room.top());
        let corner = match (self.from_right, above.is_some()) {
            (false, false) => Align2::LEFT_TOP,
            (true, false) => Align2::RIGHT_TOP,
            (false, true) => Align2::LEFT_BOTTOM,
            (true, true) => Align2::RIGHT_BOTTOM,
        };
        (pos2(self.at.x, above.unwrap_or(self.at.y)), corner)
    }
}

/// From this row to the next one that is not grey, or it stays.
fn next_row(from: Option<usize>, open: &[usize], by: i32) -> Option<usize> {
    let mut rows = open.iter().copied();
    let next = if by > 0 {
        rows.find(|r| from.is_none_or(|f| *r > f))
    } else {
        rows.rev().find(|r| from.is_none_or(|f| *r < f))
    };
    next.or(from)
}

/// What was pressed for the menu, or for the submenu that has the keys.
#[derive(Debug, Clone, Copy, Default)]
struct Pressed {
    step: i32,
    enter: bool,
    /// 1 = into the submenu, -1 = out of it.
    side: i32,
}

fn slot() -> Id {
    Id::unique("the_open_menu")
}

/// Only one menu is open at a time.
pub fn open(ctx: &Context, id: Id, at: Pos2, width: f32) {
    ctx.data_mut(|d| d.insert_temp(slot(), Open::new(id, at, width)));
}

/// Under a button that stands to the right in its panel: they end at the same place.
pub fn open_under(ctx: &Context, id: Id, button: Rect) {
    let under = Open::under(id, button, tokens::MENU_MIN_WIDTH);
    let at = pos2(button.right(), under.at.y);
    ctx.data_mut(|d| d.insert_temp(slot(), Open { from_right: true, at, ..under }));
}

/// Under a button that stands to the left: they begin at the same place.
pub fn open_by(ctx: &Context, id: Id, button: Rect) {
    ctx.data_mut(|d| d.insert_temp(slot(), Open::under(id, button, tokens::MENU_MIN_WIDTH)));
}

/// Right under a field and as wide, also when the field is on a board that is zoomed.
pub fn open_below(ui: &Ui, id: Id, field: Rect) {
    let field = on_screen(ui, field);
    ui.ctx().data_mut(|d| d.insert_temp(slot(), Open::under(id, field, field.width())));
}

/// One that looks like the search window, with words in its field already. `hint` stands there when it is empty.
pub fn open_window(ctx: &Context, id: Id, at: Pos2, hint: &'static str, typed: String) {
    let wide = tokens::SEARCH_WIDTH - 2.0 * tokens::SPACE_1;
    ctx.data_mut(|d| d.insert_temp(slot(), Open { typed, window: Some(hint), ..Open::new(id, at, wide) }));
}

/// By the pointer, to be drawn with [`searched`]: things to add, in submenus until he types. `hint` stands in its field.
pub fn open_to_add(ctx: &Context, id: Id, at: Pos2, hint: &'static str) {
    let room = ctx.content_rect().shrink(tokens::SPACE_2);
    let tall = tokens::CONTROL + tokens::SEARCH_LIST + 4.0 * tokens::SPACE_1;
    let at = pos2(at.x, at.y.min(room.bottom() - tall).max(room.top()));
    ctx.data_mut(|d| d.insert_temp(slot(), Open { hint: Some(hint), ..Open::new(id, at, tokens::ADD_LIST) }));
}

pub fn close(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<Open>(slot()));
}

pub fn is_open(ctx: &Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some_and(|o| o.id == id)
}

pub fn any_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Open>(slot())).is_some()
}

/// One was open when this moment began: what closes it does nothing else.
pub(crate) fn was_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::unique("menu_was_open"))).unwrap_or(false)
}

pub(crate) fn remember_open(ctx: &Context) {
    // What it belongs to is no longer there to draw it. Nothing could close it, and it takes every key.
    let is_gone = ctx.data_mut(|d| {
        let mut open = d.get_temp::<Open>(slot());
        let waited = open.as_mut().map_or(0, |o| {
            o.waited += 1;
            o.waited
        });
        open.filter(|_| waited <= LONGEST_UNSEEN).map(|o| d.insert_temp(slot(), o)).is_none() && waited > 0
    });
    if is_gone {
        close(ctx);
    }
    let open = any_open(ctx);
    ctx.data_mut(|d| d.insert_temp(Id::unique("menu_was_open"), open));
}

/// Draws the rows when this menu is open.
pub fn show(ctx: &Context, id: Id, rows: impl FnOnce(&mut Menu<'_>)) {
    draw(ctx, id, false, |menu, _| rows(menu));
}

/// The same with a field on top. The rows are given what he typed and show only what fits (`app_labels::find`); the
/// arrow keys and Enter work too.
pub fn searched(ctx: &Context, id: Id, rows: impl FnOnce(&mut Menu<'_>, &str)) {
    draw(ctx, id, true, rows);
}

fn draw(ctx: &Context, id: Id, search: bool, rows: impl FnOnce(&mut Menu<'_>, &str)) {
    let Some(mut state) = ctx.data(|d| d.get_temp::<Open>(slot())).filter(|o| o.id == id) else { return };
    state.waited = 0;
    let (mut chosen, mut own, mut rows) = (false, Vec::new(), Some(rows));
    // In a field of a menu the keys are for the field.
    let is_free = search || !ctx.egui_wants_keyboard_input();
    let (step, enter) = if is_free { keys::list_keys(ctx) } else { (0, false) };
    // With words in the field these move in the words.
    let is_empty = state.typed.trim().is_empty();
    let side = if is_free && is_empty { keys::side_keys(ctx) } else { 0 };
    if state.new || !is_empty {
        ctx.data_mut(|d| d.remove::<Sub>(submenu_of(id)));
    }
    let pressed = Pressed { step, enter, side };
    let is_deeper = has_keys(ctx, id);
    let Pressed { step, enter, .. } = if is_deeper { Pressed::default() } else { pressed };
    if !search {
        state.step(step, ctx.input(|i| i.pointer.delta() != Vec2::ZERO));
    } else if step != 0 || state.window.is_some() {
        state.lit = Some(state.lit.or(state.current).map_or(0, |at| at.saturating_add_signed(step as isize)));
    }
    let is_moved = step != 0 || state.new;
    let mut draw_rows = |ui: &mut Ui, state: &mut Open, field: Option<Rect>, is_typed: bool| {
        let (typed, lit) = (state.typed.clone(), state.lit.map(|at| (at, enter)));
        let mut menu = Menu::new(ui, id, state.width, lit);
        menu.field = field;
        menu.pressed = pressed;
        menu.follows = is_moved || is_typed;
        if let Some(rows) = rows.take() {
            rows(&mut menu, &typed);
        }
        chosen = menu.chosen;
        state.width = state.width.max(menu.widest);
        state.current = menu.current;
        let pointed = menu.pointed.filter(|_| search);
        state.lit = menu.came_back.or(pointed).or(state.lit.map(|at| at.min(menu.count.saturating_sub(1))));
        state.open_rows = std::mem::take(&mut menu.open_rows);
        own = std::mem::take(&mut menu.places);
        menu.count
    };
    let area = if let Some(hint) = state.window {
        search_box::window(ctx, id.with("menu"), Hang::Icon(state.at), |ui| {
            let typing = search_box::field(ui, id.with("search"), &mut state.typed, hint);
            if !typing.has_focus() {
                typing.request_focus();
            }
            if typing.changed() {
                state.lit = Some(0);
            }
            search_box::list(ui, |ui| draw_rows(ui, &mut state, Some(typing.rect), typing.changed()));
        })
    } else {
        let place = state.place(ctx.content_rect().shrink(tokens::SPACE_2));
        level(ctx, id.with("menu"), place, |ui| {
            let mut is_typed = false;
            if search {
                state.width = state.width.max(tokens::MENU_MIN_WIDTH);
                let size = vec2(state.width, tokens::CONTROL);
                let (field, _) = ui.allocate_exact_size(size, Sense::hover());
                let hint = state.hint.unwrap_or_else(|| app_labels::text("search.field"));
                is_typed = text_input::search(ui, id.with("search"), field, &mut state.typed, hint);
                if is_typed {
                    state.lit = (!state.typed.is_empty()).then_some(0);
                }
                ui.add_space(tokens::SPACE_1);
            }
            let tallest = state.hint.map_or(f32::INFINITY, |_| tokens::SEARCH_LIST);
            scrolled(ui, tallest, |ui| _ = draw_rows(ui, &mut state, None, is_typed));
        })
    };
    state.tall = area.height();
    own.push(area);
    let outside = ctx.input(|i| {
        i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| own.iter().any(|r| r.contains(p)))
    });
    // A colour that is picked for one of its rows: outside it and Esc are for the picker.
    let asked = (outside && !state.new) || keys::escaped(ctx);
    // With Shift he chooses several from a list he searches in.
    let done = chosen && !(search && keys::fine(ctx));
    if chosen && !done {
        state.typed.clear();
    }
    let gone = done || (asked && !picker::is_open(ctx));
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

/// Rows that come by themselves while he types: they are open as long as the panel draws them.
pub(crate) fn sheet(ctx: &Context, id: Id, at: Pos2, rows: impl FnOnce(&mut Menu<'_>)) {
    let width = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
    level(ctx, id, (at, Align2::LEFT_TOP), |ui| {
        let mut menu = Menu::new(ui, id, width, None);
        rows(&mut menu);
        let widest = menu.widest;
        ui.ctx().data_mut(|d| d.insert_temp(id, widest));
    });
}

/// The sheet a menu, a submenu or a list under a field lies on. Gives where it is.
pub(crate) fn level(ctx: &Context, id: Id, (at, corner): (Pos2, Align2), inside: impl FnOnce(&mut Ui)) -> Rect {
    let frame = Frame::NONE
        .fill(tokens::menu())
        .stroke(hairline(tokens::menu_border()))
        .inner_margin(Margin::same(tokens::SPACE_1 as i8));
    let room = ctx.content_rect().shrink(tokens::SPACE_2);
    // Over the thing it was opened from, also when that was touched last.
    ctx.move_to_top(LayerId::new(Order::Foreground, id));
    let area = Area::new(id).order(Order::Foreground).pivot(corner).fixed_pos(at).constrain_to(room);
    // Without it egui stops at 400 points.
    let area = area.default_height(room.height());
    area.show(ctx, |ui| frame.show(ui, inside)).response.rect
}

/// A long list is no taller than this, or than most of the window.
fn scrolled(ui: &mut Ui, tallest: f32, inside: impl FnOnce(&mut Ui)) {
    let tallest = tallest.min(ui.ctx().content_rect().height() * tokens::MENU_TALLEST);
    crate::scroll::list(ui, "rows", tallest, inside);
}

pub struct Menu<'a> {
    ui: &'a mut Ui,
    id: Id,
    width: f32,
    widest: f32,
    chosen: bool,
    count: usize,
    /// The row the arrow keys are on, and whether Enter was pressed.
    lit: Option<(usize, bool)>,
    /// What was pressed: for this one, or for its open submenu.
    pressed: Pressed,
    /// The row the keys are on was just reached, so it is brought into sight. Else the wheel moves the list.
    follows: bool,
    /// The pointer rests here, but the keys have left for the menu before: nothing is lit.
    is_left: bool,
    /// The row whose submenu the keys came out of.
    came_back: Option<usize>,
    /// The row the pointer moved to.
    pointed: Option<usize>,
    /// The first that is chosen now.
    current: Option<usize>,
    /// Those that are not grey.
    open_rows: Vec<usize>,
    /// Where its open submenus are.
    places: Vec<Rect>,
    /// What he types in, when its rows are those of the search window.
    field: Option<Rect>,
}

/// How wide the cross at the end of a row is to hit.
const CROSS: f32 = 24.0;

/// What a row says and whether it can be chosen.
#[derive(Debug, Clone, Default)]
pub struct Row<'a> {
    pub words: &'a str,
    pub icon: Option<&'a str>,
    /// A small square of this colour before the words.
    pub swatch: Option<Color32>,
    /// These colours beside each other before the words.
    pub strip: &'a [Color32],
    /// A line of small words under it: which value, from where.
    pub caption: &'a str,
    /// To the right in quiet words: where it belongs, or what it will be.
    pub about: &'a str,
    /// To the right: the key that does the same, or how many use it.
    pub key: Option<&'a str>,
    /// It is what is chosen now.
    pub current: bool,
    pub grey: bool,
    /// Takes something away.
    pub danger: bool,
    /// Values stand to the right, like the field they are for.
    pub to_the_right: bool,
    /// The words are code or numbers.
    pub code: bool,
    /// One of several he may turn on: the menu stays open.
    pub stays: bool,
    /// How many use it, when there are any.
    pub users: usize,
    /// It can be taken away: a cross at its end.
    pub cross: bool,
}

/// What the pointer does with a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointed {
    No,
    Over,
    Chosen,
    /// The cross at its end.
    Crossed,
}

/// What he chose among the label colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    None,
    Of(&'static str),
    /// Any colour: the picker is to open.
    Own,
}

impl<'a> Menu<'a> {
    fn new(ui: &'a mut Ui, id: Id, width: f32, lit: Option<(usize, bool)>) -> Self {
        Self {
            ui,
            id,
            width,
            widest: 0.0,
            chosen: false,
            count: 0,
            lit,
            pressed: Pressed::default(),
            follows: false,
            is_left: false,
            came_back: None,
            pointed: None,
            current: None,
            open_rows: Vec::new(),
            places: Vec::new(),
            field: None,
        }
    }

    pub fn row(&mut self, row: &Row<'_>) -> Pointed {
        let (rect, over, clicked) = self.draw_row(row, false);
        if over {
            self.leave_submenu();
        }
        if row.cross {
            let at = Rect::from_center_size(rect.right_center() - vec2(CROSS / 2.0, 0.0), Vec2::splat(CROSS));
            let response = self.ui.interact(at, self.id.with(("cross", self.count)), Sense::click());
            let color = if response.hovered() { tokens::DANGER } else { tokens::TEXT_MUTED };
            icons::icon(self.ui.painter(), "close", at.center(), tokens::ICON_CLOSE, color);
            if response.clicked() {
                return Pointed::Crossed;
            }
        }
        if clicked {
            self.chosen |= !row.stays;
            return Pointed::Chosen;
        }
        if over { Pointed::Over } else { Pointed::No }
    }

    /// The same for a row of the search window.
    fn window_row(&mut self, row: &Row<'_>) -> (Rect, bool, bool) {
        let (number, lit) = (self.count, self.lit.is_some_and(|(at, _)| at == self.count));
        self.count += 1;
        let look = Line {
            icon: row.icon.unwrap_or_default(),
            name: row.words,
            about: row.caption,
            key: row.key,
            lit,
            current: row.current,
            grey: row.grey,
            danger: row.danger,
        };
        let response = search_box::line(self.ui, &look);
        if response.hovered() && self.ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.pointed = Some(number);
        }
        if lit && self.follows {
            self.ui.scroll_to_rect(response.rect, None);
        }
        let entered = lit && self.lit.is_some_and(|(_, enter)| enter);
        (response.rect, lit && !row.grey, !row.grey && (response.clicked() || entered))
    }

    /// Where the row is, whether it is pointed at, and whether it was chosen.
    fn draw_row(&mut self, row: &Row<'_>, more: bool) -> (Rect, bool, bool) {
        if self.field.is_some() {
            return self.window_row(row);
        }
        let painter = self.ui.painter().clone();
        let before = if row.icon.is_some() { tokens::ICON + tokens::SPACE_2 } else { 0.0 };
        let before = before + if row.swatch.is_some() { tokens::LABEL_SWATCH + tokens::SPACE_2 } else { 0.0 };
        let before = before + if row.strip.is_empty() { 0.0 } else { tokens::STRIP[0] + tokens::SPACE_2 };
        let after = row.key.map_or(0.0, |k| width(&painter, k, Type::NumberSmall) + tokens::SPACE_2);
        let about = if row.about.is_empty() { 0.0 } else { width(&painter, row.about, Type::Label) + tokens::SPACE_4 };
        let after = after + about;
        let end = if row.cross { CROSS } else { 0.0 };
        let counted = if row.users > 0 { tokens::COUNT + tokens::SPACE_2 } else { 0.0 };
        let after = after + end + counted;
        let after = after + if more { tokens::ICON + tokens::SPACE_2 } else { 0.0 };
        let look = if row.code { Type::Code } else { Type::Menu };
        let words = width(&painter, row.words, look).max(width(&painter, row.caption, Type::Small));
        self.widest = self.widest.max((words + before + after + 2.0 * tokens::SPACE_2).min(tokens::MENU_WIDEST));
        let height = if row.caption.is_empty() { tokens::CONTROL } else { tokens::MENU_TWO_LINES };
        let size = vec2(self.width.max(self.widest), height);
        let (rect, response) = self.ui.allocate_exact_size(size, Sense::click());
        let number = self.count;
        self.count += 1;
        if row.current {
            self.current.get_or_insert(number);
        }
        if !row.grey {
            self.open_rows.push(number);
        }
        let by_keys = self.lit.is_some_and(|(at, _)| at == number);
        if response.hovered() && self.ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
            self.pointed = Some(number);
        }
        let over = (if self.lit.is_some() { by_keys } else { response.hovered() && !self.is_left }) && !row.grey;
        if over {
            painter.rect_filled(rect, tokens::SQUARE, tokens::menu_hover());
        }
        if by_keys && self.follows {
            self.ui.scroll_to_rect(rect, None);
        }
        // What takes away warns only when it can.
        let color = match (row.current, row.danger && !row.grey) {
            (true, _) => tokens::accent(),
            (_, true) => tokens::DANGER,
            _ => tokens::TEXT,
        };
        let shade = |c: Color32| if row.grey { tokens::faded(c, tokens::DISABLED) } else { c };
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        let left = signs(&painter, row, inside, shade, color);
        let align = if row.to_the_right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let words = Rect::from_min_max(pos2(left, inside.top()), pos2(inside.right() - after, inside.bottom()));
        let first = if row.caption.is_empty() { words } else { words.with_max_y(rect.top() + 23.0) };
        text_in(&painter, first, align, row.words, look, shade(color));
        if !row.caption.is_empty() {
            let second = words.with_min_y(rect.top() + 22.0).with_max_y(rect.bottom() - tokens::SPACE_1);
            text_in(&painter, second, align, row.caption, Type::Small, shade(tokens::TEXT_MUTED));
        }
        if !row.about.is_empty() {
            let color = shade(tokens::TEXT_MUTED);
            text(&painter, inside.right_center(), Align2::RIGHT_CENTER, row.about, Type::Label, color);
        }
        if row.users > 0 {
            badge(&painter, inside.right_center() - vec2(end, 0.0), row.users, shade(tokens::TEXT));
        }
        if let Some(key) = row.key {
            text(&painter, inside.right_center(), Align2::RIGHT_CENTER, key, Type::NumberSmall, tokens::TEXT_MUTED);
        }
        if more {
            let at = inside.right_center() - vec2(tokens::ICON / 2.0, 0.0);
            icons::icon(&painter, "chevron_right", at, tokens::ICON, shade(tokens::TEXT_MUTED));
        }
        let entered = by_keys && self.lit.is_some_and(|(_, enter)| enter);
        (rect, over, !row.grey && (response.clicked() || entered))
    }

    /// Words with a field to the right, as wide as `field`. Gives the row and where the field stands.
    pub fn with_field(&mut self, words: &str, field: f32) -> (&mut Ui, Rect, Rect) {
        let painter = self.ui.painter().clone();
        let least = width(&painter, words, Type::Menu) + field + 3.0 * tokens::SPACE_2;
        self.widest = self.widest.max(least);
        let size = vec2(self.width.max(self.widest), tokens::CONTROL);
        let (row, _) = self.ui.allocate_exact_size(size, Sense::hover());
        let inside = row.shrink2(vec2(tokens::SPACE_2, 0.0));
        text(&painter, inside.left_center(), Align2::LEFT_CENTER, words, Type::Menu, tokens::TEXT);
        (self.ui, row, inside.with_min_x(inside.right() - field))
    }

    /// The row of a command: its name, its key, grey when it can not run.
    pub fn command(&mut self, desk: &mut Desk, id: &str) {
        self.command_row(desk, id, &Row::default());
    }

    /// The same with the icon of the command.
    pub fn command_with_icon(&mut self, desk: &mut Desk, id: &str) {
        let icon = format!("command.{id}");
        self.command_row(desk, id, &Row { icon: Some(&icon), ..Row::default() });
    }

    /// The same with an icon of its own, a caption or a warning colour. `words` in `look` say more exactly what it does now. A menu
    /// about one thing need not name it again: the short words are `in_menu.<command>` in the labels.
    pub fn command_row(&mut self, desk: &mut Desk, id: &str, look: &Row<'_>) {
        let short = app_labels::get(&format!("in_menu.{id}")).map(|l| l.text.clone());
        let (name, grey) = (short.unwrap_or_else(|| desk.name_of(id)), desk.why_not(id).is_some());
        let words = if look.words.is_empty() { &name } else { look.words };
        let row = Row { words, key: app_commands::keys::key_of(id), grey, ..look.clone() };
        if self.row(&row) == Pointed::Chosen {
            desk.run(id);
        }
    }

    /// A row for something small that is no command. `label` = where its words are.
    pub fn pressed(&mut self, label: &str, icon: &str, danger: bool) -> bool {
        let words = app_labels::text(label);
        self.row(&Row { words, icon: Some(icon), danger, ..Row::default() }) == Pointed::Chosen
    }

    pub fn copy_text(&self, text: String) {
        self.ui.ctx().copy_text(text);
    }

    /// Small things he can take away again, and a button after them. Gives the one he took away, or `Err` for the button.
    pub fn chips(&mut self, words: &[String], button: Option<(&str, &str, bool)>) -> Option<Result<usize, ()>> {
        if let (true, Some(field), Some(button)) = (words.is_empty(), self.field, button) {
            // Alone it stands in the field, not on a line of its own.
            let place = Rect::from_center_size(
                field.right_center() - vec2(tokens::CONTROL_SMALL / 2.0, 0.0),
                Vec2::splat(tokens::CONTROL_SMALL),
            );
            let inside = self.ui.clip_rect();
            self.ui.set_clip_rect(field);
            let pressed = self.after_chips(button, place);
            self.ui.set_clip_rect(inside);
            return pressed.then_some(Err(()));
        }
        let mut out = None;
        let (high, gap) = (tokens::CONTROL_TINY, tokens::SPACE_1);
        let after = if button.is_some() { tokens::CONTROL_SMALL + gap } else { 0.0 };
        let room = self.width.max(tokens::MENU_MIN_WIDTH) - after;
        let painter = self.ui.painter().clone();
        let (mut at, mut places) = (Vec2::ZERO, Vec::new());
        for word in words {
            let wide = (width(&painter, word, Type::Small) + high + tokens::SPACE_2).min(room);
            if at.x > 0.0 && at.x + wide > room {
                at = vec2(0.0, at.y + high + gap);
            }
            places.push(Rect::from_min_size(at.to_pos2(), vec2(wide, high)));
            at.x += wide + gap;
        }
        let whole = vec2(room + after, (at.y + high).max(tokens::CONTROL_SMALL) + gap);
        let (rect, _) = self.ui.allocate_exact_size(whole, Sense::hover());
        for (i, (word, place)) in words.iter().zip(places).enumerate() {
            let place = place.translate(rect.min.to_vec2());
            painter.rect_filled(place, tokens::RADIUS, tokens::menu_hover());
            let inside = place.with_min_x(place.left() + tokens::SPACE_2).with_max_x(place.right() - high);
            text_in(&painter, inside, Align2::LEFT_CENTER, word, Type::Small, tokens::TEXT);
            let cross = place.with_min_x(place.right() - high);
            let look = Button::new("close").icon_size(tokens::ICON_CLOSE);
            if look.show(self.ui, self.id.with(("chip", i)), cross).clicked() {
                out = Some(Ok(i));
            }
        }
        if let Some(button) = button {
            let size = Vec2::splat(tokens::CONTROL_SMALL);
            if self.after_chips(button, Rect::from_min_size(pos2(rect.right() - size.x, rect.top()), size)) {
                out = Some(Err(()));
            }
        }
        out
    }

    fn after_chips(&mut self, (icon, words, grey): (&str, &str, bool), place: Rect) -> bool {
        let color = if grey { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) } else { tokens::TEXT_MUTED };
        let response = Button::new(icon).color(color).show(self.ui, self.id.with("after_chips"), place);
        let pressed = tip(response, words, None).clicked() && !grey;
        self.chosen |= pressed;
        pressed
    }

    pub fn line(&mut self) {
        let size = vec2(self.width, 2.0 * tokens::SPACE_1 + tokens::HAIRLINE);
        let (rect, _) = self.ui.allocate_exact_size(size, Sense::hover());
        let line = Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * tokens::SPACE_2, tokens::HAIRLINE));
        self.ui.painter().rect_filled(line, tokens::SQUARE, tokens::menu_border());
    }

    /// What the rows under it are.
    pub fn heading(&mut self, words: &str) {
        let (rect, _) = self.ui.allocate_exact_size(vec2(self.width, tokens::CONTROL_SMALL), Sense::hover());
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        text_in(self.ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Small, tokens::TEXT_MUTED);
    }

    /// The label colours, for a clip, a track, a marker, a node.
    pub fn labels(&mut self, current: Option<&str>) -> Option<Label> {
        let none = Row { words: app_labels::text("label.none"), current: current.is_none(), ..Row::default() };
        let mut chosen = (self.row(&none) == Pointed::Chosen).then_some(Label::None);
        for (code, color) in tokens::LABELS {
            let key = format!("label.{code}");
            let row = Row {
                words: app_labels::text(&key),
                swatch: Some(color),
                current: current == Some(code),
                ..Row::default()
            };
            if self.row(&row) == Pointed::Chosen {
                chosen = Some(Label::Of(code));
            }
        }
        let own = current.filter(|c| c.starts_with('#'));
        let words = app_labels::text("label.own");
        let row = Row { words, swatch: own.and_then(tokens::label), current: own.is_some(), ..Row::default() };
        self.line();
        if self.row(&row) == Pointed::Chosen {
            chosen = Some(Label::Own);
        }
        chosen
    }
}

/// The icon, the colour and the strip of colours before the words. Gives where the words begin.
fn signs(
    painter: &egui::Painter,
    row: &Row<'_>,
    inside: Rect,
    shade: impl Fn(Color32) -> Color32,
    color: Color32,
) -> f32 {
    let mut left = inside.left();
    if let Some(icon) = row.icon {
        let at = pos2(left + tokens::ICON / 2.0, inside.center().y);
        icons::icon(painter, icon, at, tokens::ICON, shade(color));
        left += tokens::ICON + tokens::SPACE_2;
    }
    if let Some(swatch) = row.swatch {
        let size = Vec2::splat(tokens::LABEL_SWATCH);
        let square = Rect::from_center_size(pos2(left + size.x / 2.0, inside.center().y), size);
        painter.rect_filled(square, tokens::RADIUS_SMALL, shade(swatch));
        left += size.x + tokens::SPACE_2;
    }
    if !row.strip.is_empty() {
        let [w, h] = tokens::STRIP;
        let strip = Rect::from_center_size(pos2(left + w / 2.0, inside.center().y), vec2(w, h));
        let part = w / row.strip.len() as f32;
        for (i, color) in row.strip.iter().enumerate() {
            let one = Rect::from_min_size(strip.min + vec2(part * i as f32, 0.0), vec2(part, h));
            painter.rect_filled(one, tokens::SQUARE, *color);
        }
        left += w + tokens::SPACE_2;
    }
    left
}

impl Menu<'_> {
    /// The label colours in one row, for media: he picks them often. `Some(None)` = he chose no colour.
    pub fn label_row(&mut self, current: Option<&str>) -> Option<Option<&'static str>> {
        let all = std::iter::once(None).chain(tokens::LABELS.iter().map(|(code, color)| Some((*code, *color))));
        let size = vec2(self.width, tokens::LABEL_TILE + 2.0 * tokens::SPACE_1);
        let (row, _) = self.ui.allocate_exact_size(size, Sense::hover());
        let mut chosen = None;
        // As far apart as there is room for.
        let room = self.width - 2.0 * tokens::SPACE_2 - tokens::LABEL_TILE;
        let step = (room / tokens::LABELS.len() as f32).floor().min(tokens::LABEL_TILE + tokens::SPACE_1);
        for (n, label) in all.enumerate() {
            let left = row.left() + tokens::SPACE_2 + n as f32 * step;
            let tile = Rect::from_min_size(pos2(left, row.top() + tokens::SPACE_1), Vec2::splat(tokens::LABEL_TILE));
            let response = self.ui.interact(tile, self.id.with(("label", n)), Sense::click());
            let painter = self.ui.painter();
            painter.rect_filled(tile, tokens::RADIUS_SMALL, label.map_or(tokens::surface_raised(), |l| l.1));
            if label.is_none() {
                paint::frame(painter, tile, tokens::RADIUS_SMALL, tokens::BORDER_CONTROL);
            }
            if response.hovered() || current == label.map(|l| l.0) {
                let line = egui::Stroke::new(tokens::MARKED, tokens::TEXT);
                painter.rect_stroke(tile.expand(1.0), tokens::RADIUS, line, egui::StrokeKind::Outside);
            }
            if response.clicked() {
                self.chosen = true;
                chosen = Some(label.map(|l| l.0));
            }
        }
        chosen
    }
}

/// A word in a tooltip, as wide as it is.
pub(crate) fn word(ui: &mut Ui, words: &str, look: Type, color: Color32) {
    let galley = ui.painter().layout(words.to_owned(), look.font(), color, tokens::SEARCH_WIDTH);
    let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    paint::put(ui.painter(), rect, galley, look);
}
