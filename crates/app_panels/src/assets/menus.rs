//! The menus of the Assets panel.

use super::{Assets, folder_path};
use app_commands::assets::AssetPlace;
use app_labels::text;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, Ui, tokens};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which {
    /// Of the picked assets.
    Items,
    /// Between them, and under the folders.
    Empty,
    /// Of the folder he looks in.
    Folder,
}

#[derive(Default)]
pub struct Menus(Option<Which>);

fn id() -> Id {
    Id::unique("assets_menu")
}

impl Menus {
    pub fn open(&mut self, ctx: &Context, which: Which, at: Pos2) {
        self.0 = Some(which);
        menu::open(ctx, id(), at, tokens::MENU_MIN_WIDTH);
    }
}

fn choose(m: &mut Menu<'_>, words: &str, icon: &str, danger: bool) -> bool {
    m.row(&Row { words, icon: Some(icon), danger, ..Row::default() }) == Pointed::Chosen
}

impl Assets {
    pub(super) fn show_menus(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(which) = self.menus.0 else { return };
        let ctx = ui.ctx().clone();
        let mut new_in = None;
        menu::show(&ctx, id(), |m| {
            let folder = match desk.app.asset_place() {
                AssetPlace::Folder(folder) => Some(folder),
                _ => None,
            };
            match which {
                Which::Items => items(m, desk),
                Which::Empty => {
                    if choose(m, text("assets.new_folder"), "command.asset.new_folder", false) {
                        new_in = Some(None);
                    }
                    if desk.why_not("asset.restore").is_none() {
                        m.command_with_icon(desk, "asset.restore");
                    }
                }
                Which::Folder => {
                    let Some(folder) = folder else { return };
                    if choose(m, text("assets.new_folder"), "command.asset.new_folder", false) {
                        new_in = Some(Some(folder.clone()));
                    }
                    m.command_with_icon(desk, "asset.rename");
                    m.line();
                    if choose(m, text("assets.delete_folder"), "command.asset.delete", true) {
                        desk.app.remove_asset_folder(&folder);
                    }
                }
            }
        });
        if let Some(inside) = new_in {
            self.new_folder(ui, desk, inside);
        }
        if !menu::is_open(&ctx, id()) {
            self.menus.0 = None;
        }
    }
}

fn items(m: &mut Menu<'_>, desk: &mut Desk) {
    let picked = desk.app.picked_assets();
    let abouts: Vec<_> = picked.iter().filter_map(|n| desk.app.library.get(n)).map(|k| k.about.clone()).collect();
    m.command_with_icon(desk, "asset.insert");
    if picked.len() == 1 {
        m.command_with_icon(desk, "asset.edit");
    }
    m.line();
    let is_favorite = abouts.iter().all(|a| a.favorite);
    if choose(m, text(if is_favorite { "media.no_favorite" } else { "media.favorite" }), "favorite", false) {
        desk.run("asset.favorite");
    }
    if picked.len() == 1 {
        m.command_with_icon(desk, "asset.rename");
    }
    let folders = all_folders(desk);
    m.submenu(&Row { words: text("assets.move_to"), icon: Some("bin"), ..Row::default() }, |m| {
        let mut to = |m: &mut Menu<'_>, words: &str, folder: Option<Arc<str>>, icon| {
            let current = abouts.iter().all(|a| a.folder == folder);
            if m.row(&Row { words, current, icon, ..Row::default() }) == Pointed::Chosen {
                desk.app.move_assets(&picked, folder.as_ref());
            }
        };
        to(m, text("assets.no_folder"), None, Some("panel_assets"));
        m.line();
        for (words, folder) in folders {
            to(m, &words, Some(folder), None);
        }
    });
    m.line();
    let words = match picked.len() {
        1 => text("in_menu.asset.delete").to_owned(),
        n => app_labels::filled("assets.delete_several", &n.to_string()),
    };
    let icon = Some("command.asset.delete");
    m.command_row(desk, "asset.delete", &Row { words: &words, icon, danger: true, ..Row::default() });
}

/// Every folder with where it lies, in the order of those words.
pub(super) fn all_folders(desk: &Desk) -> Vec<(String, Arc<str>)> {
    let all = desk.app.library.folders.iter();
    let mut all: Vec<_> = all.map(|f| (folder_path(desk, &f.number), Arc::clone(&f.number))).collect();
    all.sort();
    all
}
