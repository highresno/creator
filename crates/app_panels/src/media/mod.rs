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

use crate::beside::{Flanked, Pulling, quiet_icon};
use crate::picking_box::Boxed;
use app_project::Thing;
use app_ui_kit::filter_field::FilterField;
use app_ui_kit::{Desk, Rect, Ui, Vec2, carry, icons, paint, tokens, vec2};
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
    pulled: Pulling,
    boxed: Option<Boxed<Thing>>,
}

const PARTS: Flanked<Media> = Flanked {
    names: ["bins", "details"],
    column: |desk, is_left| {
        let view = &mut desk.app.session.media.view;
        if is_left { (&mut view.bins, &mut view.bins_width) } else { (&mut view.details, &mut view.details_width) }
    },
    pulling: |panel| &mut panel.pulled,
    parts: [Media::middle, Media::side, Media::details],
};

impl Media {
    pub fn head(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.seen.look(ui, desk);
        self.search(ui, desk, rect.with_min_x(rect.left() + tokens::SPACE_1));
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.seen.look(ui, desk);
        PARTS.show(self, ui, desk, rect);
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
        takes_assets(ui, desk, rect);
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

/// Comps from his library that are let go here come into the project.
fn takes_assets(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let assets = carry::assets(ui.ctx()).map(|a| desk.app.comps_among(&a)).unwrap_or_default();
    if assets.is_empty() || carry::assets_over(ui, rect).is_none() {
        return;
    }
    paint::ghost(ui.painter(), rect.shrink(tokens::SPACE_1));
    if carry::assets_dropped_on(ui, rect).is_some() {
        let done = desk.app.bring_assets(&assets).map(|_| ());
        desk.check(done);
    }
}

/// Media let go here become a new comp.
fn new_comp_field(ui: &Ui, desk: &mut Desk, rect: Rect) {
    let size = vec2(2.0 * tokens::TILE, tokens::TILE);
    let place = Rect::from_min_size(rect.right_bottom() - size - vec2(tokens::SPACE_3, tokens::SPACE_3), size);
    if place.width() + 2.0 * tokens::SPACE_3 > rect.width() {
        return;
    }
    let can = |desk: &Desk, things: &[Thing]| desk.app.for_new_comp(things);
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
