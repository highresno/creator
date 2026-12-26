//! The Media panel: files and comps as small pictures or as a list, bins beside them, and what is picked in detail.

mod details;
pub(crate) mod grid;
mod items;
mod list;
mod menus;
mod search;
mod seen;
mod side;
pub(crate) mod thumbs;

pub(crate) use thumbs::kind_icon;

use app_ui_kit::filter_field::FilterField;
use app_ui_kit::panel::{divider, inside};
use app_ui_kit::{Desk, PointerButton, Rect, Ui, Vec2, carry, icons, keys, paint, pos2, tokens, vec2};
use details::Details;
use list::List;
use menus::Menus;
use seen::Seen;

#[derive(Default)]
pub struct Media {
    seen: Seen,
    field: FilterField,
    /// How far down, and how far to the right in the list, he has moved.
    moved: Vec2,
    list: List,
    details: Details,
    menus: Menus,
    pulled: Option<Pulled>,
    boxed: Option<items::Boxed>,
}

/// A column on its way to another width, and how it was before.
struct Pulled {
    side: Side,
    open: bool,
    width: f32,
}

/// The two columns beside the media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Bins,
    Details,
}

impl Side {
    fn widths(self) -> [f32; 2] {
        match self {
            Self::Bins => tokens::MEDIA_BINS,
            Self::Details => tokens::MEDIA_DETAILS,
        }
    }

    /// Whether it is open, and how wide it then is.
    fn state(self, desk: &mut Desk) -> (&mut bool, &mut f32) {
        let view = &mut desk.app.session.media.view;
        match self {
            Self::Bins => (&mut view.bins, &mut view.bins_width),
            Self::Details => (&mut view.details, &mut view.details_width),
        }
    }
}

impl Media {
    pub fn head(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.seen.look(ui, desk);
        self.search(ui, desk, rect.with_min_x(rect.left() + tokens::SPACE_1));
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.seen.look(ui, desk);
        let (left, middle) = split(desk, rect, Side::Bins);
        let (right, middle) = split(desk, middle, Side::Details);
        inside(ui, middle, "media", |ui| self.middle(ui, desk, middle));
        if desk.app.session.media.view.bins {
            inside(ui, left, "bins", |ui| self.side(ui, desk, left.shrink(tokens::SPACE_1)));
        }
        if desk.app.session.media.view.details {
            inside(ui, right, "details", |ui| self.details(ui, desk, right));
        }
        self.edge(ui, desk, rect, left, Side::Bins);
        self.edge(ui, desk, rect, right, Side::Details);
        self.show_menus(ui, desk);
    }

    fn middle(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.background(ui, desk, rect);
        self.move_around(ui, desk, rect);
        if desk.app.session.media.view.list {
            self.show_list(ui, desk, rect);
        } else {
            self.show_grid(ui, desk, rect);
        }
        self.pick_in_box(ui, desk, rect);
        if self.seen.found.is_empty() {
            quiet_icon(ui, rect, "search", tokens::ICON_EMPTY);
        }
        new_comp_field(ui, desk, rect);
    }

    /// The panel is not on screen: a menu that a command opened is.
    pub fn away(&mut self, ui: &mut Ui, desk: &mut Desk) {
        self.show_menus(ui, desk);
    }

    /// The list of colour profiles, from a command.
    pub fn pick_color_profile(&mut self, ui: &Ui) {
        self.menus.colors(ui.ctx());
    }
}

/// Nothing to show here.
fn quiet_icon(ui: &Ui, rect: Rect, icon: &str, size: f32) {
    let color = tokens::faded(tokens::TEXT_MUTED, tokens::EMPTY);
    icons::icon(ui.painter(), icon, rect.center(), size, color);
}

/// The column, or the handle it leaves, and what is left beside it.
fn split(desk: &mut Desk, rect: Rect, side: Side) -> (Rect, Rect) {
    let (open, width) = side.state(desk);
    // The media always keep some room.
    let wide = if *open { width.min(rect.width() / 2.0) } else { tokens::MEDIA_HANDLE };
    match side {
        Side::Bins => rect.split_left_right_at_x(rect.left() + wide),
        Side::Details => {
            let (middle, column) = rect.split_left_right_at_x(rect.right() - wide);
            (column, middle)
        }
    }
}

/// The line of a column that can be pulled. What is closed leaves a handle.
fn pull_line(ui: &Ui, open: bool, column: Rect, side: Side) -> Rect {
    let at = if side == Side::Bins { column.right() } else { column.left() };
    if !open {
        let over = ui.rect_contains_pointer(column);
        let fill = if over { tokens::surface_overlay() } else { tokens::surface_raised() };
        ui.painter().rect_filled(column, tokens::SQUARE, fill);
    }
    let x = if side == Side::Bins { at - tokens::HAIRLINE } else { at };
    paint::standing_line(ui.painter(), x, column.top(), column.bottom(), tokens::border());
    let line = Rect::from_min_max(pos2(at - 1.0, column.top()), pos2(at, column.bottom()));
    if open { line.expand2(vec2(tokens::SPACE_1 / 2.0, 0.0)) } else { column }
}

impl Media {
    /// Pulls a column wider or narrower. Past half of its least width it closes; the handle opens it again.
    fn edge(&mut self, ui: &Ui, desk: &mut Desk, body: Rect, column: Rect, side: Side) {
        let id = ui.scope_id().with(("edge", side == Side::Bins));
        let (open, width) = side.state(desk);
        let hold = pull_line(ui, *open, column, side);
        let held = self.pulled.as_ref().is_some_and(|p| p.side == side);
        let response = divider(ui, id, hold, held);
        if response.drag_started_by(PointerButton::Primary) {
            self.pulled = Some(Pulled { side, open: *open, width: *width });
        }
        let Some(before) = self.pulled.take_if(|p| p.side == side) else { return };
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
            let [least, most] = side.widths();
            let wide = if side == Side::Bins { pointer.x - body.left() } else { body.right() - pointer.x };
            *open = wide >= least / 2.0;
            if *open {
                *width = wide.clamp(least, most);
            }
        }
        self.pulled = Some(before);
    }
}

/// Media let go here become a new comp.
fn new_comp_field(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let size = vec2(2.0 * tokens::TILE, tokens::TILE);
    let place = Rect::from_min_size(rect.right_bottom() - size - vec2(tokens::SPACE_3, tokens::SPACE_3), size);
    if place.width() + 2.0 * tokens::SPACE_3 > rect.width() {
        return;
    }
    let can = |desk: &Desk, things: &[app_project::Thing]| desk.app.for_new_comp(things);
    let things = carry::carried(ui.ctx()).map(|t| can(desk, &t)).unwrap_or_default();
    let over = !things.is_empty() && carry::over(ui, place).is_some();
    ui.painter().rect_filled(place, tokens::RADIUS, tokens::surface());
    if over {
        paint::ghost(ui.painter(), place);
    } else {
        paint::dashed(ui.painter(), place, tokens::BORDER_CONTROL);
    }
    let color = if over { tokens::accent() } else { tokens::TEXT_MUTED };
    icons::icon_in(ui.painter(), "command.media.comp", place, color);
    if over && carry::dropped_on(ui, place).is_some() {
        let done = desk.app.new_comp_of(&desk.app.as_shown(things));
        desk.check(done);
    }
}
