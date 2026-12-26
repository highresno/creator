//! The menus of the Media panel.

use super::Media;
use super::side::picked_with;
use app_commands::media::{Column, profile_label};
use app_commands::{Entry, MediaPlace, MediaView};
use app_labels::{get, of, text};
use app_project::{EntryKind, MediaId, MediaItem, ScenePass, SceneSource, Thing};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::{Context, Desk, Id, Pos2, Ui, tokens, vec2};

/// Which menu is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which {
    /// Of the picked files and comps.
    Items,
    /// Between them.
    Empty,
    Columns,
    /// The places that are always there.
    Views,
    /// Under the bins.
    Side,
    /// Of a bin or a smart bin.
    Place(MediaPlace),
    Colors,
    Save,
}

#[derive(Default)]
pub struct Menus {
    open: Option<Which>,
}

fn id() -> Id {
    Id::unique("media_menu")
}

impl Menus {
    pub fn open(&mut self, ctx: &Context, which: Which, at: Pos2) {
        self.open = Some(which);
        menu::open(ctx, id(), at, tokens::MENU_MIN_WIDTH);
    }

    pub fn colors(&mut self, ctx: &Context) {
        let at = ctx.pointer_latest_pos().unwrap_or(ctx.content_rect().center());
        self.open(ctx, Which::Colors, at);
    }
}

fn choose(m: &mut Menu<'_>, words: &str, icon: &str) -> bool {
    m.row(&Row { words, icon: Some(icon), ..Row::default() }) == Pointed::Chosen
}

/// Something that is on or off; the menu stays open for the next.
fn turn(m: &mut Menu<'_>, words: &str, on: &mut bool) {
    if m.row(&Row { words, current: *on, stays: true, ..Row::default() }) == Pointed::Chosen {
        *on = !*on;
    }
}

/// What a command is called where it is clear that it is about media.
fn short(id: &str) -> &'static str {
    get(&format!("in_menu.{id}")).map_or("", |l| &l.text)
}

impl Media {
    pub(super) fn show_menus(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let Some(which) = self.menus.open else { return };
        let ctx = ui.ctx().clone();
        let seen = &self.seen;
        let mut views_at = None;
        menu::show(&ctx, id(), |m| match which {
            Which::Items => items(m, desk, &seen.all),
            Which::Empty => empty(m, desk),
            Which::Columns => columns(m, &mut desk.app.session.media.view),
            Which::Views => {
                m.heading(text("media.views"));
                for place in MediaPlace::BUILT_IN.into_iter().filter(|p| *p != MediaPlace::All) {
                    view(m, desk, place, seen.count(place));
                }
            }
            Which::Side => {
                new_bin(m, desk);
                if choose(m, text("media.views"), "panel_media") {
                    views_at = ctx.pointer_latest_pos();
                }
            }
            Which::Place(place) => of_place(m, desk, place),
            Which::Colors => colors(m, desk),
            Which::Save => {
                if desk.app.searched_smart_bin().is_some() {
                    m.command_with_icon(desk, "media.save_smart_bin");
                }
                m.command_with_icon(desk, "media.save_smart_bin_new");
            }
        });
        if let Some(at) = views_at {
            self.menus.open(&ctx, Which::Views, at + vec2(0.0, tokens::SPACE_1));
        } else if !menu::is_open(&ctx, id()) {
            self.menus.open = None;
        }
    }
}

fn items(m: &mut Menu<'_>, desk: &mut Desk, all: &[Entry]) {
    let things = desk.app.picked_media();
    let picked: Vec<_> = all.iter().filter(|e| things.contains(&e.thing)).collect();
    let Some(first) = picked.first() else { return };
    let all_favorites = picked.iter().all(|e| e.filing.favorite);
    if choose(m, text(if all_favorites { "media.no_favorite" } else { "media.favorite" }), "favorite") {
        desk.run("media.favorite");
    }
    let same = picked.iter().all(|e| e.filing.label == first.filing.label);
    // Nothing is marked when they are not alike.
    let label = if same { first.filing.label.as_deref() } else { Some("") };
    if let Some(label) = m.label_row(label) {
        let done = desk.app.label_media(label);
        desk.check(done);
    }
    m.line();
    m.command_with_icon(desk, "media.rename");
    if things.len() > 1 && choose(m, desk.name_of("name.number").as_str(), "command.name.number") {
        let done = desk.app.number_names(&desk.app.as_shown(things.clone()));
        desk.check(done);
    }
    if desk.why_not("media.make_sequence").is_none() {
        m.command_with_icon(desk, "media.make_sequence");
    }
    m.command_with_icon(desk, "media.show_in_bin");
    m.submenu(&Row { words: text("media.move_to_bin"), icon: Some("bin"), ..Row::default() }, |m| {
        let project = desk.app.store.project().clone();
        let own = |words: &str, bin, m: &mut Menu<'_>, desk: &mut Desk, icon: Option<&str>| {
            let current = picked.iter().all(|e| e.filing.bin == bin);
            if m.row(&Row { words, current, icon, ..Row::default() }) == Pointed::Chosen {
                let done = desk.app.move_to_bin(&things, bin);
                desk.check(done);
            }
        };
        own(text("media_place.no_bin"), None, m, desk, Some("media_place.no_bin"));
        if project.bins().next().is_some() {
            m.line();
        }
        for bin in project.bins() {
            own(&app_labels::media::bin_path(&project, bin.id), Some(bin.id), m, desk, None);
        }
    });
    if !desk.app.picked_pictures().is_empty() {
        let row =
            Row { words: short("media.color_profile"), icon: Some("command.media.color_profile"), ..Row::default() };
        m.submenu(&row, |m| colors(m, desk));
    }
    if let [Entry { item: Some(item), thing: Thing::Media(id), .. }] = picked.as_slice()
        && item.scene.is_some()
    {
        scene(m, desk, (*id, item));
    }
    if picked.iter().any(|e| e.kind == EntryKind::Comp) {
        m.line();
        for id in ["asset.save", "asset.make_own", "asset.update", "asset.edit"] {
            if id == "asset.save" || desk.why_not(id).is_none() {
                m.command_with_icon(desk, id);
            }
        }
    }
    m.line();
    if picked.iter().any(|e| e.kind != EntryKind::Comp) {
        if things.len() == 1 {
            for id in ["media.show_in_folder", "media.relink", "media.replace"] {
                m.command_with_icon(desk, id);
            }
        }
        m.command_with_icon(desk, "media.reload");
        m.line();
    }
    let words = match things.len() {
        1 => text("media.remove").to_owned(),
        n => text("media.remove_several").replace("{}", &n.to_string()),
    };
    delete(m, desk, &words, &things);
}

/// The same scene once more, by another camera or as another pass.
fn scene(m: &mut Menu<'_>, desk: &mut Desk, (id, item): (MediaId, &MediaItem)) {
    let Some(source) = &item.scene else { return };
    let add = |desk: &mut Desk, change: &dyn Fn(&mut SceneSource)| {
        let done = desk.app.add_scene_view(id, change);
        desk.check(done);
    };
    let row = Row { words: text("media.scene_camera"), icon: Some("command.media.camera"), ..Row::default() };
    m.submenu(&row, |m| {
        let named = desk.app.scene_cameras(item).into_iter().map(Some);
        for camera in std::iter::once(None).chain(named) {
            let words = camera.as_deref().unwrap_or(text("media.scene_own_camera"));
            let current = source.camera == camera;
            if m.row(&Row { words, current, ..Row::default() }) == Pointed::Chosen {
                add(desk, &|s| s.camera.clone_from(&camera));
            }
        }
    });
    let row = Row { words: text("media.scene_pass"), icon: Some("command.media.color_profile"), ..Row::default() };
    m.submenu(&row, |m| {
        for pass in ScenePass::ALL {
            let (words, current) = (of("scene_pass", pass.code()), pass == source.pass);
            if m.row(&Row { words, current, ..Row::default() }) == Pointed::Chosen {
                add(desk, &|s| s.pass = pass);
            }
        }
    });
}

/// Red, and grey when a layer that shows it is locked.
fn delete(m: &mut Menu<'_>, desk: &mut Desk, words: &str, things: &[Thing]) {
    let grey = desk.app.can_remove(things).is_err();
    let row = Row { words, icon: Some("command.media.delete"), danger: true, grey, ..Row::default() };
    if m.row(&row) == Pointed::Chosen {
        let done = desk.app.remove_media(things);
        desk.check(done);
    }
}

/// Beside the others, not in the one he looks in.
fn new_bin(m: &mut Menu<'_>, desk: &mut Desk) {
    if choose(m, short("media.new_bin"), "command.media.new_bin") {
        let done = desk.app.new_bin(None);
        desk.check(done);
    }
}

fn empty(m: &mut Menu<'_>, desk: &mut Desk) {
    m.command_with_icon(desk, "file.import");
    new_bin(m, desk);
    m.command_with_icon(desk, "media.select_all");
    m.line();
    let view = &mut desk.app.session.media.view;
    m.submenu(&Row { words: text("media.sort_by"), icon: Some("sort"), ..Row::default() }, |m| {
        for column in SORTS {
            let current = view.sort == column;
            let words = of("media_column", column.code());
            let icon = if current { Some(if view.down { "chevron_down" } else { "sort_up" }) } else { None };
            if m.row(&Row { words, icon, current, stays: true, ..Row::default() }) == Pointed::Chosen {
                view.sort_by(column);
            }
        }
    });
    let names = if view.source_names { "media.show_set_names" } else { "media.show_source_names" };
    if choose(m, text(names), "command.media.rename") {
        view.source_names = !view.source_names;
    }
    m.line();
    turn(m, text("media.row_colors"), &mut desk.app.preferences.media_row_colors);
    turn(m, text("media.info_line"), &mut desk.app.session.media.view.info_line);
}

const SORTS: [Column; 7] =
    [Column::Name, Column::Added, Column::Length, Column::Kind, Column::Size, Column::Format, Column::Used];

fn columns(m: &mut Menu<'_>, view: &mut MediaView) {
    m.heading(text("media.columns"));
    let now = view.shown_columns();
    let more = Column::ALL.into_iter().filter(|c| !now.contains(c));
    for column in now.iter().copied().chain(more).filter(|c| *c != Column::Name) {
        let mut on = now.contains(&column);
        turn(m, of("media_column", column.code()), &mut on);
        if on != now.contains(&column) {
            view.columns.clone_from(&now);
            if on {
                view.columns.push(column);
            } else {
                view.columns.retain(|c| *c != column);
            }
        }
    }
    m.line();
    if m.row(&Row { words: text("media.reset_columns"), ..Row::default() }) == Pointed::Chosen {
        view.columns = MediaView::USUAL.to_vec();
    }
}

fn view(m: &mut Menu<'_>, desk: &mut Desk, place: MediaPlace, seen: usize) {
    let shown = desk.app.session.media.view.places.contains(&place);
    let (words, count) = (of("media_place", place.code()), seen.to_string());
    let row = Row { words, key: (seen > 0).then_some(&*count), current: shown, stays: true, ..Row::default() };
    if m.row(&row) != Pointed::Chosen {
        return;
    }
    if shown {
        desk.app.session.media.view.places.retain(|p| *p != place);
        // He does not stay in a place that is gone.
        if desk.app.media_places().contains(&place) {
            desk.app.pick_place(MediaPlace::All, false);
        }
    } else {
        desk.app.session.media.view.places.push(place);
    }
}

fn of_place(m: &mut Menu<'_>, desk: &mut Desk, place: MediaPlace) {
    let Some(thing) = place.thing() else { return };
    if let Thing::Bin(bin) = thing
        && choose(m, text("media.new_bin_inside"), "command.media.new_bin")
    {
        let done = desk.app.new_bin(Some(bin));
        desk.check(done);
    }
    let all = picked_with(desk, thing);
    if choose(m, short("media.rename"), "command.media.rename") {
        desk.app.requests.push(app_commands::ViewRequest::Rename(thing));
    }
    if all.len() > 1 && choose(m, desk.name_of("name.number").as_str(), "command.name.number") {
        let done = desk.app.number_names(&desk.app.as_shown(all.clone()));
        desk.check(done);
    }
    m.line();
    let words = match (thing, all.len()) {
        (_, 2..) => text("media.delete_bins").replace("{}", &all.len().to_string()),
        (Thing::SmartBin(_), _) => text("media.delete_smart_bin").to_owned(),
        _ => text("media.delete_bin").to_owned(),
    };
    delete(m, desk, &words, &all);
}

/// What the picked pictures are read with: what the file says, or one he picks.
fn colors(m: &mut Menu<'_>, desk: &mut Desk) {
    let project = desk.app.store.project().clone();
    let picked: Vec<_> =
        desk.app.picked_pictures().into_iter().filter_map(|id| project.media_item(id).cloned()).collect();
    let Some(first) = picked.first() else { return };
    let own = first.color.picked.as_deref().filter(|_| picked.iter().all(|i| i.color.picked == first.color.picked));
    let none_picked = picked.iter().all(|i| i.color.picked.is_none());
    let auto = |i: &app_project::MediaItem| i.usual_color().code;
    let mut words = text("media.color_auto").to_owned();
    if picked.iter().all(|i| auto(i) == auto(first)) {
        words = format!("{words} \u{b7} {}", profile_label(auto(first)));
    }
    let mut chosen = None;
    if m.row(&Row { words: &words, current: none_picked, ..Row::default() }) == Pointed::Chosen {
        chosen = Some(None);
    }
    let mut group = None;
    for profile in app_color::profiles() {
        if group != Some(profile.group) {
            m.line();
            group = Some(profile.group);
        }
        let row = Row { words: profile_label(profile.code), current: own == Some(profile.code), ..Row::default() };
        if m.row(&row) == Pointed::Chosen {
            chosen = Some(Some(profile.code));
        }
    }
    if let Some(profile) = chosen {
        let done = desk.app.pick_color_profile(profile);
        desk.check(done);
    }
    let bright: Vec<_> = picked.iter().filter(|i| i.color().0.is_bright()).collect();
    if bright.is_empty() {
        return;
    }
    m.line();
    let was = bright.iter().all(|i| i.color.soft_highlights);
    let mut soft = was;
    turn(m, text("media.soft_highlights"), &mut soft);
    if soft != was {
        let done = desk.app.soften_highlights(soft);
        desk.check(done);
    }
}
