//! The Assets panel: his library as small pictures, folders beside them, and what is picked in detail.

mod details;
mod grid;
mod menus;
mod picture;
pub(crate) mod save;
mod side;

pub(crate) use picture::kind_icon;

use crate::beside::{Flanked, Pulling};
use crate::picking_box::Boxed;
use crate::play_through::PlayThrough;
use app_commands::assets::AssetPlace;
use app_labels::{filled, text};
use app_ui_kit::buttons::{chosen_tab, word_button};
use app_ui_kit::filter_field::{Did, FieldButton, FilterField, Shown};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Context, Desk, Id, Rect, Ui, carry, paint, rename, tokens, vec2};
use menus::Menus;
use std::sync::Arc;

#[derive(Default)]
pub struct Assets {
    /// As they stand now.
    seen: Vec<Arc<str>>,
    field: FilterField,
    /// How far down he has moved.
    moved: f32,
    preview: PlayThrough,
    /// The one the preview is of.
    previewed: Option<Arc<str>>,
    menus: Menus,
    pulled: Pulling,
    boxed: Option<Boxed<Arc<str>>>,
    /// To be brought into view.
    reveal: Option<Arc<str>>,
}

const PARTS: Flanked<Assets> = Flanked {
    names: ["folders", "details"],
    column: |desk, is_left| {
        let view = &mut desk.app.session.assets.view;
        if is_left { (&mut view.side, &mut view.side_width) } else { (&mut view.details, &mut view.details_width) }
    },
    pulling: |panel| &mut panel.pulled,
    parts: [Assets::middle, Assets::side, Assets::details],
};

/// What a name in the library is known by while he changes it.
fn named(number: &str) -> Id {
    Id::unique(("asset", number))
}

/// The folder with all it lies in: `Titles / Lower thirds`.
pub(crate) fn folder_path(desk: &Desk, number: &str) -> String {
    let library = &desk.app.library;
    let up = |f: &&app_commands::assets::AssetFolder| f.inside.as_ref().and_then(|n| library.folder(n));
    let way = std::iter::successors(library.folder(number), up).take(library.folders.len());
    let mut names: Vec<&str> = way.map(|f| f.name.as_str()).collect();
    names.reverse();
    names.join(" / ")
}

impl Assets {
    pub fn head(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        let room = switch(ui, desk, rect);
        let room = newer(ui, desk, room);
        let room = room.with_min_x(room.left() + tokens::SPACE_1).with_max_x(room.right() - tokens::SPACE_2);
        let mut typed = desk.app.session.assets.words.clone();
        let clear = FieldButton { icon: "close", tip: app_labels::of("media", "clear_search") };
        let is_empty = typed.is_empty();
        let shown = Shown {
            chips: &[],
            offers: &[],
            count: (!is_empty).then(|| desk.app.shown_assets().len()),
            buttons: if is_empty { &[] } else { &[clear] },
        };
        match self.field.show(ui, room, &mut typed, text("assets.search"), &shown) {
            Did::Typed => desk.app.session.assets.words = typed,
            Did::Pressed(_) | Did::Dropped => desk.app.session.assets.words.clear(),
            _ => {}
        }
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, rect: Rect) {
        self.seen = desk.app.shown_assets();
        PARTS.show(self, ui, desk, rect);
        self.show_menus(ui, desk);
    }

    /// A command wants a new name for the picked asset, or for the folder he looks in.
    pub fn rename(&mut self, ctx: &Context, desk: &mut Desk) {
        let place = desk.app.asset_place();
        let now = match (desk.app.picked_assets().as_slice(), place) {
            ([one], _) => desk.app.library.get(one).map(|k| (Arc::clone(one), k.name())),
            ([], AssetPlace::Folder(folder)) => {
                desk.app.session.assets.view.side = true;
                desk.app.library.folder(&folder).map(|f| (Arc::clone(&f.number), f.name.clone()))
            }
            _ => None,
        };
        if let Some((number, name)) = now {
            rename::start_word(ctx, named(&number), &name);
            self.reveal = Some(number);
        }
    }
}

/// How he takes what is here: as it is in the library, or as his own. Gives the room that is left.
fn switch(ui: &Ui, desk: &mut Desk, rect: Rect) -> Rect {
    let is_linked = desk.app.session.assets.view.linked;
    let wide = |words: &str| paint::width(ui.painter(), words, Type::Menu) + 2.0 * tokens::SPACE_3;
    let mut room = rect;
    for (key, linked) in [("assets.own_copy", false), ("assets.linked", true)] {
        let size = vec2(wide(text(key)), tokens::CONTROL_SMALL);
        let at = Align2::RIGHT_CENTER.align_size_within_rect(size, room);
        if chosen_tab(ui, ui.scope_id().with(key), at, text(key), linked == is_linked).clicked() {
            desk.app.session.assets.view.linked = linked;
        }
        room = room.with_max_x(at.left() - tokens::SPACE_1 / 2.0);
    }
    room
}

/// How many in the project have a newer version here, and one press for all of them.
fn newer(ui: &Ui, desk: &mut Desk, room: Rect) -> Rect {
    let count = desk.app.outdated().len();
    if count == 0 {
        return room;
    }
    let words = filled("assets.update_in_project", &count.to_string());
    let wide = paint::width(ui.painter(), &words, Type::LabelStrong) + 2.0 * tokens::SPACE_2;
    let room = room.with_max_x(room.right() - tokens::SPACE_1);
    let at = Align2::RIGHT_CENTER.align_size_within_rect(vec2(wide, tokens::CONTROL_SMALL), room);
    if word_button(ui, ui.scope_id().with("newer"), at, &words, true).clicked() {
        desk.run("asset.update_all");
    }
    room.with_max_x(at.left() - tokens::SPACE_1)
}

/// What goes along with the pointer: the sign says whether it will be linked or his own.
pub(crate) fn on_their_way(desk: &Desk, numbers: Vec<Arc<str>>) -> (Vec<Arc<str>>, String, String) {
    let sign = if desk.app.session.assets.view.linked { "link" } else { "own_copy" };
    let words = match numbers.as_slice() {
        [one] => desk.app.library.get(one).map(app_commands::assets::Kept::name).unwrap_or_default(),
        all => format!("{} {}", all.len(), text("assets.items")),
    };
    (numbers, sign.to_owned(), words)
}

/// Assets or folders let go over `rect` go into this folder, or out of all of them.
fn takes(ui: &Ui, desk: &mut Desk, rect: Rect, folder: Option<&Arc<str>>) {
    let can = |desk: &Desk, all: &[Arc<str>]| all.iter().all(|n| desk.app.can_move_asset(n, folder));
    if carry::assets(ui.ctx()).is_some_and(|all| can(desk, &all)) && carry::assets_over(ui, rect).is_some() {
        crate::beside::lit(ui, rect);
        if let Some(all) = carry::assets_dropped_on(ui, rect) {
            desk.app.move_assets(&all, folder);
        }
    }
}
