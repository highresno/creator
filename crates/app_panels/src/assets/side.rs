//! The places to look in: all, favourites, those he used last, and his own folders.

use super::menus::Which;
use super::{Assets, named, takes};
use crate::beside::{self, head, next, small_at};
use app_commands::assets::AssetPlace;
use app_labels::{of, text};
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Desk, Rect, Response, Sense, Ui, carry, keys, paint, rename, scroll, tokens};
use std::sync::Arc;

impl Assets {
    pub(super) fn side(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let ground = ui.interact(ui.max_rect(), ui.scope_id().with("ground"), Sense::click());
        if let Some(at) = keys::menu_wanted(&ground) {
            self.menus.open(ui.ctx(), Which::Empty, at);
        }
        let mut inside = ui.new_child(app_ui_kit::UiBuilder::new().max_rect(room).id_salt("places"));
        inside.shrink_clip_rect(room.expand(tokens::HAIRLINE));
        let mut end = room.top();
        scroll::down(&mut inside, "places", |ui| {
            for place in AssetPlace::BUILT_IN {
                let icon = match place {
                    AssetPlace::Favorites => "favorite",
                    AssetPlace::Recent => "clock",
                    _ => "panel_assets",
                };
                let rect = next(ui);
                self.row(ui, desk, &place, (icon, 0.0), rect);
                if place == AssetPlace::All {
                    takes(ui, desk, rect, None);
                }
            }
            let rect = head(ui, text("assets.folders"));
            let at = small_at(rect.right() - 4.0, rect);
            let look = Button::new("command.asset.new_folder").icon_size(tokens::ICON_SMALL);
            if tip(look.show(ui, ui.scope_id().with("new"), at), text("assets.new_folder"), None).clicked() {
                self.new_folder(ui, desk, None);
            }
            self.folders(ui, desk, None, 0);
            end = ui.cursor().top();
        });
        let empty = room.with_min_y(end.max(room.top()));
        if empty.is_positive() {
            takes(ui, desk, empty, None);
        }
    }

    /// Its name is open for him to write.
    pub(super) fn new_folder(&self, ui: &Ui, desk: &mut Desk, inside: Option<Arc<str>>) {
        let folder = desk.app.new_asset_folder(inside);
        if let Some(folder) = desk.app.library.folder(&folder) {
            rename::start_word(ui.ctx(), named(&folder.number), &folder.name);
        }
    }

    fn folders(&mut self, ui: &mut Ui, desk: &mut Desk, inside: Option<&Arc<str>>, level: usize) {
        let all: Vec<_> = desk.app.library.folders.iter().filter(|f| f.inside.as_ref() == inside).cloned().collect();
        // As deep as there are folders, whatever a file says.
        if level > desk.app.library.folders.len() {
            return;
        }
        for folder in all {
            let place = AssetPlace::Folder(Arc::clone(&folder.number));
            let rect = next(ui);
            let is_open = desk.app.asset_place() == place;
            let icon = if is_open { "bin_open" } else { "bin" };
            let response = self.row(ui, desk, &place, (icon, level as f32 * tokens::MEDIA_INDENT), rect);
            if let Some(at) = keys::menu_wanted(&response) {
                desk.app.session.assets.view.place = place;
                desk.app.session.assets.picked.clear();
                self.menus.open(ui.ctx(), Which::Folder, at);
            }
            carry::take_assets(&response, || (vec![Arc::clone(&folder.number)], "bin".to_owned(), folder.name.clone()));
            takes(ui, desk, rect, Some(&folder.number));
            self.folders(ui, desk, Some(&folder.number), level + 1);
        }
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        place: &AssetPlace,
        (icon, from): (&str, f32),
        rect: Rect,
    ) -> Response {
        let id = match place {
            AssetPlace::Folder(folder) => ui.scope_id().with(("folder", folder)),
            other => ui.scope_id().with(("place", other.code())),
        };
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let look = beside::Place {
            icon,
            from: rect.left() + 5.0 + from,
            right: rect.right(),
            count: desk.app.assets_in(place).len(),
            now: desk.app.asset_place() == *place,
            is_wrong: false,
        };
        let (name, color) = beside::place(ui, rect, response.hovered(), &look);
        if let AssetPlace::Folder(number) = place {
            let words = desk.app.library.folder(number).map(|f| f.name.clone()).unwrap_or_default();
            if let Some(typed) = rename::word(ui, named(number), &words, name, Type::Label, color) {
                desk.app.rename_asset_folder(number, &typed);
            }
        } else {
            let words = of("asset_place", place.code());
            paint::text_in(ui.painter(), name, Align2::LEFT_CENTER, words, Type::Label, color);
        }
        if response.clicked() {
            desk.app.session.assets.view.place = place.clone();
            self.moved = 0.0;
        }
        response
    }
}
