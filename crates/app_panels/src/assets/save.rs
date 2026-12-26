//! The small window for keeping something in the library: its name and its folder, and Enter keeps it.

use super::menus::all_folders;
use app_commands::assets::SaveAs;
use app_commands::assets::library::Source;
use app_labels::text;
use app_project::Thing;
use app_ui_kit::buttons::{dropdown, word_button};
use app_ui_kit::dialog::Opened;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align, Align2, Context, Desk, Id, Rect, Ui, keys, paint, rows, text_input, tokens, vec2};
use std::sync::Arc;

const SIZE: [f32; 2] = [380.0, 146.0];
const BUTTON: f32 = 104.0;

#[derive(Default)]
pub struct SaveAssetWindow {
    pub window: Opened,
    sources: Vec<Source>,
    how: SaveAs,
    name: String,
    /// The name of a folder he makes now.
    new_folder: Option<String>,
    /// A field that gets the keyboard.
    wants: Option<&'static str>,
}

/// What he pressed.
#[derive(Clone, Copy, PartialEq)]
enum Pressed {
    New,
    Update,
}

fn folders_menu() -> Id {
    Id::unique("save_asset_folders")
}

impl SaveAssetWindow {
    /// `what` = this, else what he is on.
    pub fn open(&mut self, desk: &Desk, what: Option<Thing>) {
        let meant = what.map(|thing| Ok(vec![Source::Thing(thing)]));
        let Ok(sources) = meant.unwrap_or_else(|| desk.app.to_save()) else { return };
        self.name = if let [one] = sources.as_slice() { desk.app.asset_name(one) } else { String::new() };
        // What is from the library stays in its folder; else the one he used last.
        let library = &desk.app.library;
        let before = sources.first().and_then(|s| desk.app.asset_before(s, &self.name)).and_then(|n| library.get(n));
        let last = desk.app.session.assets.view.save_in.clone().filter(|f| library.folder(f).is_some());
        let folder = before.map_or(last, |kept| kept.about.folder.clone());
        self.how = SaveAs { folder, ..SaveAs::default() };
        (self.sources, self.new_folder, self.wants) = (sources, None, Some("name"));
        self.window.open();
    }

    pub fn show(&mut self, ctx: &Context, desk: &mut Desk) {
        let mut window = std::mem::take(&mut self.window);
        let mut pressed = None;
        window.show(ctx, "save_asset", &desk.name_of("asset.save"), SIZE, |ui, body| {
            pressed = self.inside(ui, desk, body);
        });
        if let Some(pressed) = pressed {
            self.keep(desk, pressed);
            window.close();
        }
        self.window = window;
        self.folders(ctx, desk);
    }

    /// What this would be the next version of.
    fn can_update(&self, desk: &Desk) -> bool {
        let name = |source| if self.sources.len() == 1 { self.name.clone() } else { desk.app.asset_name(source) };
        self.sources.iter().any(|s| desk.app.asset_before(s, &name(s)).is_some())
    }

    fn inside(&mut self, ui: &mut Ui, desk: &Desk, body: Rect) -> Option<Pressed> {
        let room = body.shrink(tokens::SPACE_2);
        let first = room.with_max_y(room.top() + tokens::CONTROL);
        let second = first.translate(vec2(0.0, tokens::CONTROL + tokens::SPACE_1));
        let value = rows::plain(ui, first, text("assets.name"));
        let half = |value: Rect| value.with_min_x(first.left() + first.width() * 0.3);
        let mut entered = false;
        if let [_] = self.sources.as_slice() {
            entered |= self.field(ui, "name", half(value));
        } else {
            let words = format!("{} {}", self.sources.len(), text("assets.items"));
            paint::text_in(ui.painter(), value, Align2::RIGHT_CENTER, &words, Type::Number, tokens::TEXT);
        }
        let value = rows::plain(ui, second, text("assets.folder"));
        if self.new_folder.is_some() {
            entered |= self.field(ui, "folder", half(value));
        } else {
            let folder = self.how.folder.as_ref().map(|f| super::folder_path(desk, f));
            let words = folder.unwrap_or_else(|| text("assets.no_folder").to_owned());
            let wide = paint::width(ui.painter(), &words, Type::LabelStrong) + tokens::ICON + tokens::SPACE_2;
            let place = value.with_min_x((value.right() - wide).max(half(value).left()));
            if dropdown(ui, ui.scope_id().with("folder"), place, &words).clicked() {
                menu::open_under(ui.ctx(), folders_menu(), place);
            }
        }
        // With several there is no field: Enter keeps them all the same.
        entered |= !menu::any_open(ui.ctx()) && !ui.ctx().text_edit_focused() && keys::list_keys(ui.ctx()).1;

        // An asset he opened to change becomes the next version of itself; anything else something new.
        let edited = &desk.app.session.assets.edited;
        let is_edited = self.sources.iter().all(|s| matches!(s, Source::Thing(t) if edited.contains(t)));
        let can_update = self.can_update(desk);
        let strong = if can_update && is_edited { Pressed::Update } else { Pressed::New };
        let foot = room.with_min_y(room.bottom() - tokens::CONTROL);
        let mut pressed = entered.then_some(strong);
        let new = if can_update { "assets.save_new" } else { "assets.save" };
        let buttons = [(Pressed::Update, "assets.update"), (Pressed::New, new)];
        let mut right = foot.right();
        let shown = buttons.into_iter().filter(|(which, _)| can_update || *which == Pressed::New);
        let (strong_ones, others): (Vec<_>, Vec<_>) = shown.partition(|(which, _)| *which == strong);
        for (which, words) in strong_ones.into_iter().chain(others) {
            let at = Rect::from_min_max(foot.min, foot.max).with_max_x(right).with_min_x(right - BUTTON);
            if word_button(ui, ui.scope_id().with(words), at, text(words), which == strong).clicked() {
                pressed = Some(which);
            }
            right = at.left() - tokens::SPACE_1;
        }
        pressed
    }

    /// Gives whether he pressed Enter in it.
    fn field(&mut self, ui: &mut Ui, which: &'static str, rect: Rect) -> bool {
        let words = if which == "name" { &mut self.name } else { self.new_folder.get_or_insert_default() };
        let id = ui.scope_id().with(which);
        let rect = rect.shrink2(vec2(0.0, 2.0));
        ui.painter().rect_filled(rect, tokens::RADIUS, tokens::surface());
        let is_first = self.wants.take_if(|w| *w == which).is_some();
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        let response = text_input::bare(ui, id, inside, words, Type::Label, Align::RIGHT);
        if is_first {
            response.request_focus();
            text_input::mark_all(ui, id, words.chars().count());
        }
        let edge = if response.has_focus() { tokens::accent() } else { tokens::BORDER_CONTROL };
        paint::frame(ui.painter(), rect, tokens::RADIUS, edge);
        response.lost_focus() && keys::list_keys(ui.ctx()).1
    }

    fn folders(&mut self, ctx: &Context, desk: &Desk) {
        menu::show(ctx, folders_menu(), |m| {
            let mut row =
                |words: &str, icon, current| m.row(&Row { words, icon, current, ..Row::default() }) == Pointed::Chosen;
            if row(text("assets.new_folder"), Some("command.asset.new_folder"), false) {
                (self.new_folder, self.wants) = (Some(text("name.folder").to_owned()), Some("folder"));
            }
            if row(text("assets.no_folder"), Some("panel_assets"), self.how.folder.is_none()) {
                self.how.folder = None;
            }
            for (words, folder) in all_folders(desk) {
                if row(&words, Some("bin"), self.how.folder.as_ref() == Some(&folder)) {
                    self.how.folder = Some(folder);
                }
            }
        });
    }

    fn keep(&mut self, desk: &mut Desk, pressed: Pressed) {
        if let Some(name) = self.new_folder.take().filter(|n| !n.trim().is_empty()) {
            let was = desk.app.session.assets.view.place.clone();
            let folder: Arc<str> = desk.app.new_asset_folder(None);
            desk.app.rename_asset_folder(&folder, &name);
            desk.app.session.assets.view.place = was;
            self.how.folder = Some(folder);
        }
        let project = desk.app.store.project();
        // Something he was in may be gone by now.
        let is_there = |s: &Source| match s {
            Source::Thing(Thing::Comp(comp)) => project.comp(*comp).is_some(),
            Source::Thing(Thing::Graph(graph)) => project.graph(*graph).is_some(),
            _ => true,
        };
        self.sources.retain(is_there);
        self.how.name = (self.sources.len() == 1).then(|| self.name.clone());
        self.how.over = pressed == Pressed::Update;
        let done = desk.app.save_assets(&self.sources, &self.how);
        desk.check(done);
    }
}
