//! Keeping order in the library: folders, favorites, names, and what he no longer wants.

use super::library::AssetFolder;
use super::view::AssetPlace;
use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Reason, ViewRequest};
use app_project::{EditError, Place, Store};
use std::sync::Arc;

pub(super) fn commands() -> Vec<Command> {
    let on = |id: &str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, run)
    };
    vec![
        on("asset.new_folder", in_panel, |app| {
            let inside = match app.asset_place() {
                AssetPlace::Folder(folder) => Some(folder),
                _ => None,
            };
            app.new_asset_folder(inside);
            app.requests.push(ViewRequest::RenameAsset);
            Ok(())
        }),
        on("asset.favorite", some_picked, |app| {
            let picked = app.picked_assets();
            let is_all = picked.iter().all(|n| app.library.get(n).is_some_and(|k| k.about.favorite));
            app.set_favorites(&picked, !is_all);
            Ok(())
        }),
        on("asset.rename", one_to_name, |app| {
            app.requests.push(ViewRequest::RenameAsset);
            Ok(())
        }),
        on("asset.delete", some_picked, |app| {
            let picked = app.picked_assets();
            app.delete_assets(&picked);
            Ok(())
        }),
        on(
            "asset.restore",
            |app| when(!app.session.assets.deleted.is_empty(), "nothing_to_undo"),
            |app| {
                for (number, kept) in std::mem::take(&mut app.session.assets.deleted) {
                    app.library.put(number, kept);
                }
                Ok(())
            },
        ),
    ]
}

fn in_panel(app: &App) -> Result<(), Reason> {
    when(!app.layout.is_away(Panel::Assets), "no_assets_panel")
}

pub(super) fn some_picked(app: &App) -> Result<(), Reason> {
    in_panel(app)?;
    when(!app.picked_assets().is_empty(), "no_asset_selected")
}

fn one_to_name(app: &App) -> Result<(), Reason> {
    in_panel(app)?;
    let is_one = app.picked_assets().len() == 1;
    let is_folder = app.session.assets.picked.is_empty() && matches!(app.asset_place(), AssetPlace::Folder(_));
    when(is_one || is_folder, "pick_one_asset")
}

impl App {
    /// It is where he looks from now on. Its name is the first that is free.
    pub fn new_asset_folder(&mut self, inside: Option<Arc<str>>) -> Arc<str> {
        let word = app_labels::text("name.folder");
        let is_taken = |name: &String| self.library.folders.iter().any(|f| f.name == *name);
        let mut names = (1..).map(|n| if n == 1 { word.to_owned() } else { format!("{word} {n}") });
        let name = names.find(|n| !is_taken(n)).unwrap_or_default();
        let number = self.library.free_number();
        self.library.folders.push(AssetFolder { number: Arc::clone(&number), name, inside });
        self.session.assets.view.place = AssetPlace::Folder(Arc::clone(&number));
        self.session.assets.picked.clear();
        number
    }

    pub fn rename_asset_folder(&mut self, number: &str, name: &str) {
        let name = name.trim();
        if let Some(folder) = self.library.folders.iter_mut().find(|f| *f.number == *number && !name.is_empty()) {
            name.clone_into(&mut folder.name);
        }
    }

    /// What lay in it lies where it lay.
    pub fn remove_asset_folder(&mut self, number: &str) {
        let Some(at) = self.library.folders.iter().position(|f| *f.number == *number) else { return };
        let gone = self.library.folders.remove(at);
        for folder in &mut self.library.folders {
            if folder.inside.as_ref() == Some(&gone.number) {
                folder.inside.clone_from(&gone.inside);
            }
        }
        let inner: Vec<_> =
            self.library.iter().filter(|(_, k)| k.about.folder.as_ref() == Some(&gone.number)).collect();
        let inner: Vec<Arc<str>> = inner.into_iter().map(|(n, _)| Arc::clone(n)).collect();
        self.move_assets(&inner, gone.inside.as_ref());
    }

    /// Assets and folders, into a folder or out of all of them.
    pub fn move_assets(&mut self, numbers: &[Arc<str>], folder: Option<&Arc<str>>) {
        for number in numbers.iter().filter(|n| self.can_move_asset(n, folder)).cloned().collect::<Vec<_>>() {
            if let Some(about) = self.library.about(&number) {
                about.folder = folder.cloned();
            } else if let Some(moved) = self.library.folders.iter_mut().find(|f| f.number == number) {
                moved.inside = folder.cloned();
            }
        }
    }

    /// A folder can not go into itself, or into one that lies in it.
    pub fn can_move_asset(&self, number: &str, folder: Option<&Arc<str>>) -> bool {
        folder.is_none_or(|to| !self.library.folders_in(number).contains(to))
    }

    pub fn set_favorites(&mut self, numbers: &[Arc<str>], favorite: bool) {
        for number in numbers {
            if let Some(about) = self.library.about(number) {
                about.favorite = favorite;
            }
        }
    }

    /// Projects that use them go on as before: they have what they need themselves.
    pub fn delete_assets(&mut self, numbers: &[Arc<str>]) {
        let there = |n: &Arc<str>| self.library.get(n).map(|k| (Arc::clone(n), k.clone()));
        let gone: Vec<_> = numbers.iter().filter_map(there).collect();
        if gone.is_empty() {
            return;
        }
        gone.iter().for_each(|(number, _)| self.library.remove(number));
        let names: Vec<String> = gone.iter().map(|(_, k)| k.name()).collect();
        let notice = Notice::of_all("message.asset_deleted", "message.assets_deleted", &names);
        self.notices.push(notice.with_undo("asset.restore"));
        self.session.assets.deleted = gone;
    }

    /// Another name in the library is no new version of it.
    pub fn rename_asset(&mut self, number: &str, name: &str) -> Result<(), EditError> {
        let Some((number, kept)) = self.library.entry(number) else { return Ok(()) };
        if name.trim().is_empty() || name.trim() == kept.name() {
            return Ok(());
        }
        let (number, mut kept) = (Arc::clone(number), kept.clone());
        let mut store = Store::open((*kept.project).clone())?;
        store.edit("asset.rename", Place::default(), |e| e.rename(kept.thing, name))?;
        kept.project = Arc::clone(store.project());
        self.library.put(number, kept);
        Ok(())
    }
}
