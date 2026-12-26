//! What stands beside what matters most in a panel: a column that is pulled wider or narrower and closes to a handle,
//! the rows of places to look in, and the rows that say what is known about something. Media and Assets have the same.

use app_ui_kit::buttons::tip;
use app_ui_kit::panel::{divider, inside};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Color32, Desk, PointerButton, Pos2, Rect, Sense, Ui, icons, keys, paint, pos2, tokens, vec2};

/// Which of the two, whether it is open, and how wide it then is.
struct Column<'a> {
    is_left: bool,
    /// The least and the most.
    widths: [f32; 2],
    open: &'a mut bool,
    width: &'a mut f32,
}

/// How a column was before he took hold of it.
struct Pulled {
    is_left: bool,
    open: bool,
    width: f32,
}

#[derive(Default)]
pub struct Pulling(Option<Pulled>);

/// Nothing to show here.
pub fn quiet_icon(ui: &Ui, rect: Rect, icon: &str, size: f32) {
    let color = tokens::faded(tokens::TEXT_MUTED, tokens::EMPTY);
    icons::icon(ui.painter(), icon, rect.center(), size, color);
}

impl Column<'_> {
    /// The column, or the handle it leaves, and what is left beside it.
    fn split(&self, rect: Rect) -> (Rect, Rect) {
        // What matters most always keeps some room.
        let wide = if *self.open { self.width.min(rect.width() / 2.0) } else { tokens::MEDIA_HANDLE };
        if self.is_left {
            return rect.split_left_right_at_x(rect.left() + wide);
        }
        let (middle, column) = rect.split_left_right_at_x(rect.right() - wide);
        (column, middle)
    }

    /// The line that can be pulled. What is closed leaves a handle.
    fn line(&self, ui: &Ui, column: Rect) -> Rect {
        let at = if self.is_left { column.right() } else { column.left() };
        if !*self.open {
            let over = ui.rect_contains_pointer(column);
            let fill = if over { tokens::surface_overlay() } else { tokens::surface_raised() };
            ui.painter().rect_filled(column, tokens::SQUARE, fill);
        }
        let x = if self.is_left { at - tokens::HAIRLINE } else { at };
        paint::standing_line(ui.painter(), x, column.top(), column.bottom(), tokens::border());
        let line = Rect::from_min_max(pos2(at - 1.0, column.top()), pos2(at, column.bottom()));
        if *self.open { line.expand2(vec2(tokens::SPACE_1 / 2.0, 0.0)) } else { column }
    }
}

impl Pulling {
    /// Pulls a column wider or narrower. Past half of its least width it closes; the handle opens it again. `body` = the
    /// whole panel, `at` = where the column is now.
    fn edge(&mut self, ui: &Ui, column: Column<'_>, body: Rect, at: Rect) {
        let id = ui.scope_id().with(("edge", column.is_left));
        let hold = column.line(ui, at);
        let held = self.0.as_ref().is_some_and(|p| p.is_left == column.is_left);
        let response = divider(ui, id, hold, held);
        let Column { is_left, widths: [least, most], open, width } = column;
        if response.drag_started_by(PointerButton::Primary) {
            self.0 = Some(Pulled { is_left, open: *open, width: *width });
        }
        let Some(before) = self.0.take_if(|p| p.is_left == is_left) else { return };
        if keys::cancelled(ui.ctx()) {
            (*open, *width) = (before.open, before.width);
            return;
        }
        if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
            if !*open {
                // Opened again it is as wide as he last had it.
                *width = before.width;
            }
            return;
        }
        if let Some(pointer) = ui.ctx().pointer_latest_pos() {
            let wide = if is_left { pointer.x - body.left() } else { body.right() - pointer.x };
            *open = wide >= least / 2.0;
            if *open {
                *width = wide.clamp(least, most);
            }
        }
        self.0 = Some(before);
    }
}

/// A panel with a column on both sides of what matters most.
pub struct Flanked<T> {
    /// What the two are called, from the left.
    pub names: [&'static str; 2],
    /// Whether the left or the right one is open, and how wide.
    pub column: fn(&mut Desk, bool) -> (&mut bool, &mut f32),
    pub pulling: fn(&mut T) -> &mut Pulling,
    /// What is in the middle, to the left and to the right.
    pub parts: [fn(&mut T, &mut Ui, &mut Desk, Rect); 3],
}

impl<T> Flanked<T> {
    fn column<'a>(&self, desk: &'a mut Desk, is_left: bool) -> Column<'a> {
        let widths = if is_left { tokens::MEDIA_BINS } else { tokens::MEDIA_DETAILS };
        let (open, width) = (self.column)(desk, is_left);
        Column { is_left, widths, open, width }
    }

    pub fn show(&self, panel: &mut T, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        let (left, middle) = self.column(desk, true).split(rect);
        let (right, middle) = self.column(desk, false).split(middle);
        let [draw_middle, draw_left, draw_right] = self.parts;
        inside(ui, middle, "middle", |ui| draw_middle(panel, ui, desk, middle));
        if *self.column(desk, true).open {
            inside(ui, left, self.names[0], |ui| draw_left(panel, ui, desk, left.shrink(tokens::SPACE_1)));
        }
        if *self.column(desk, false).open {
            inside(ui, right, self.names[1], |ui| draw_right(panel, ui, desk, right));
        }
        let pulling = (self.pulling)(panel);
        pulling.edge(ui, self.column(desk, true), rect, left);
        pulling.edge(ui, self.column(desk, false), rect, right);
    }
}

pub const SMALL: f32 = 20.0;

/// Room for a small button in a row, from `right` and to the left.
pub fn small_at(right: f32, row: Rect) -> Rect {
    Rect::from_center_size(pos2(right - SMALL / 2.0, row.center().y), vec2(SMALL, SMALL))
}

/// Room for the next row.
pub fn next(ui: &mut Ui) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), tokens::MEDIA_ROW), Sense::hover()).0
}

pub fn head(ui: &mut Ui, words: &str) -> Rect {
    ui.add_space(tokens::SPACE_2);
    let rect = next(ui);
    let inside = rect.with_min_x(rect.left() + tokens::SPACE_2);
    paint::text_in(ui.painter(), inside, Align2::LEFT_CENTER, words, Type::Small, tokens::TEXT_MUTED);
    rect
}

/// It will land here.
pub fn lit(ui: &Ui, rect: Rect) {
    lit_with(ui, rect, 1.0);
}

fn lit_with(ui: &Ui, rect: Rect, edge: f32) {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT));
    paint::frame(ui.painter(), rect, tokens::RADIUS, tokens::faded(tokens::accent(), edge));
}

/// A place to look in.
pub struct Place<'a> {
    pub icon: &'a str,
    /// The left edge of the icon.
    pub from: f32,
    /// Where the room for the number ends.
    pub right: f32,
    pub count: usize,
    /// He looks here now.
    pub now: bool,
    /// Something is wrong there.
    pub is_wrong: bool,
}

/// Its ground, sign and number. Gives the room for its name, and the colour of that.
pub fn place(ui: &Ui, rect: Rect, is_over: bool, place: &Place<'_>) -> (Rect, Color32) {
    if place.now {
        lit_with(ui, rect, tokens::TINT_EDGE);
    } else if is_over {
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
    }
    let (sign, words) = match (place.is_wrong, place.now) {
        (true, _) => (tokens::DANGER, tokens::DANGER),
        (_, true) => (tokens::accent(), tokens::TEXT),
        _ => (tokens::TEXT_MUTED, tokens::TEXT),
    };
    let icon = pos2(place.from + tokens::ICON / 2.0, rect.center().y);
    icons::icon(ui.painter(), place.icon, icon, tokens::ICON, sign);
    let end = pos2(place.right - tokens::SPACE_2 - tokens::HAIRLINE, rect.center().y);
    let count = place.count.to_string();
    let count = paint::text(ui.painter(), end, Align2::RIGHT_CENTER, count, Type::Number, tokens::TEXT_MUTED);
    let least = pos2(place.from + tokens::ICON + tokens::SPACE_2, rect.top());
    (Rect::from_min_max(least, pos2(count.left() - tokens::SPACE_2, rect.bottom())), words)
}

/// The arrow of a row that has more in it. Gives whether he pressed it.
pub fn turn(ui: &Ui, id: app_ui_kit::Id, at: Pos2, height: f32, open: bool) -> bool {
    let at = Rect::from_min_size(at, vec2(tokens::MEDIA_INDENT, height));
    let turn = ui.interact(at.expand2(vec2(4.0, 0.0)), id, Sense::click());
    let icon = if open { "chevron_down" } else { "chevron_right" };
    icons::icon(ui.painter(), icon, at.center(), tokens::ICON_CLOSE, tokens::TEXT_MUTED);
    turn.clicked()
}

pub fn room(ui: &mut Ui, height: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover()).0
}

/// A row with a line over it.
pub fn ruled(ui: &mut Ui, height: f32) -> Rect {
    let rect = room(ui, height);
    paint::bottom_line(ui.painter(), rect.with_max_y(rect.top() + tokens::HAIRLINE), tokens::border());
    rect
}

/// A row with a name to the left. Gives the row and the room for what it says.
pub fn keyed(ui: &mut Ui, name: &str, color: Color32) -> (Rect, Rect) {
    let rect = ruled(ui, tokens::MEDIA_ROW);
    let inside = rect.shrink2(vec2(tokens::SPACE_3, 0.0));
    let key = inside.with_max_x(inside.left() + tokens::MEDIA_KEYS);
    paint::text_in(ui.painter(), key, Align2::LEFT_CENTER, name, Type::Label, color);
    (rect, inside.with_min_x(key.right() + tokens::SPACE_2))
}

/// Nothing to say = no row.
pub fn line(ui: &mut Ui, name: &str, words: &str, look: Type) {
    if !words.is_empty() {
        let (rect, value) = keyed(ui, name, tokens::TEXT_MUTED);
        paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, words, look, tokens::TEXT);
        if paint::width(ui.painter(), words, look) > value.width() {
            tip(ui.interact(rect, ui.scope_id().with(("line", name)), Sense::hover()), words, None);
        }
    }
}

/// The path of a file, as much of its end as there is room for.
pub fn path_line(ui: &mut Ui, name: &str, path: &str) {
    let (rect, value) = keyed(ui, name, tokens::TEXT_MUTED);
    let short = paint::end_of(ui.painter(), path, value.width(), Type::Label);
    paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, &short, Type::Label, tokens::TEXT);
    tip(ui.interact(rect, ui.scope_id().with(("path", path)), Sense::hover()), path, None);
}
