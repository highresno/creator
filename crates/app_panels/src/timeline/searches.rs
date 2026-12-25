//! Finding values: the list he searches in, and the searches he keeps as buttons in the head of the panel.

use app_commands::value_rows::OpenRows;
use app_commands::value_search::{Found, SavedSearch, SearchState};
use app_project::{LayerId, StoreId, Thing};
use app_ui_kit::buttons::{Button, tip, tip_of_command};
use app_ui_kit::icons::{of_command, of_layer};
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::paint::{frame, text_in, width};
use app_ui_kit::panel::small_button;
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Align2, Context, Desk, Id, Pos2, Rect, Sense, Ui, keys, vec2};
use std::collections::BTreeMap;

fn popup() -> Id {
    Id::unique("value_search")
}

fn sorted() -> Id {
    Id::unique("saved_searches")
}

fn menu_id() -> Id {
    Id::unique("saved_search_menu")
}

fn more_id() -> Id {
    Id::unique("more_searches")
}

#[derive(Debug, Default)]
pub struct Searches {
    /// The one he changes in the list, else it makes a new one.
    editing: Option<usize>,
    /// How they stand, and all that decides it: worked out again when something of it is new.
    states: (Option<Known>, Vec<SearchState>),
    /// What was open before he clicked one: the first of two clicks has run it.
    before: BTreeMap<LayerId, OpenRows>,
    /// The one that gets another name, and what he has typed.
    renaming: Option<(usize, String)>,
    /// What a click on a layer in the list asks for: show it.
    pub show_picked: bool,
}

#[derive(Debug, PartialEq)]
struct Known {
    store: StoreId,
    revision: u64,
    layers: Vec<LayerId>,
    rows: BTreeMap<LayerId, OpenRows>,
    searches: Vec<SavedSearch>,
}

impl Searches {
    fn look(&mut self, desk: &Desk) {
        if desk.app.searches.is_empty() {
            return;
        }
        let now = Some(Known {
            store: desk.app.store.id(),
            revision: desk.app.store.revision(),
            layers: desk.app.searched_layers().iter().map(|l| l.id).collect(),
            rows: desk.app.session.timeline.rows.clone(),
            searches: desk.app.searches.clone(),
        });
        if self.states.0 != now {
            self.states = (now, desk.app.search_states());
        }
    }

    fn state(&self, i: usize) -> SearchState {
        self.states.1.get(i).copied().unwrap_or(SearchState::Missing)
    }

    pub fn is_open(ctx: &Context) -> bool {
        menu::is_open(ctx, popup())
    }

    pub fn open(&mut self, ctx: &Context, at: Pos2) {
        self.editing = None;
        let hint = app_labels::text("search.values");
        menu::open_window(ctx, popup(), at, hint, String::new());
    }

    /// The button for the list, and one for each search he keeps. Those without room are in a list behind an arrow.
    pub fn buttons(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        self.look(desk);
        let first = small_button(room, room.left());
        let grey = desk.why_not("timeline.search_values").is_some();
        let color = if grey { tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED) } else { tokens::TEXT_MUTED };
        let button = Button::new("search").color(color).show(ui, ui.scope_id().with("search"), first);
        if tip_of_command(desk, button, "timeline.search_values").clicked() && !grey {
            self.open(ui.ctx(), first.left_bottom() + vec2(0.0, tokens::SPACE_1));
        }
        let wide = |s: &SavedSearch| {
            (width(ui.painter(), &s.title(), Type::LabelStrong).ceil() + 2.0 * tokens::SPACE_2 + 2.0)
                .min(tokens::SEARCH_BUTTON_MAX)
        };
        let (mut left, mut places) = (first.right() + 2.0, Vec::new());
        for search in &desk.app.searches {
            let rect = small_button(room, left).with_max_x(left + wide(search));
            left = rect.right() + 2.0;
            places.push(rect);
        }
        let arrow = tokens::CONTROL_SMALL + 2.0;
        let all_fit = places.last().is_none_or(|r| r.right() <= room.right());
        let edge = if all_fit { room.right() } else { room.right() - arrow };
        let shown = places.iter().take_while(|r| r.right() <= edge).count();
        places.truncate(shown);
        let order = reorder::run(ui, sorted(), Along::X, &places);
        for front in [false, true] {
            for (i, rect) in order.places.iter().enumerate().filter(|(i, _)| order.carried.contains(i) == front) {
                self.button(ui, desk, i, *rect);
            }
        }
        if let Some(order) = order.dropped {
            let rest = desk.app.searches.split_off(shown);
            let old = std::mem::take(&mut desk.app.searches);
            desk.app.searches = order.iter().filter_map(|i| old.get(*i).cloned()).chain(rest).collect();
        }
        if !all_fit {
            let left = places.last().map_or(first.right(), |r| r.right()) + 2.0;
            self.hidden(ui, desk, shown, small_button(room, left));
        }
        self.menu(ui, desk);
    }

    fn button(&mut self, ui: &mut Ui, desk: &mut Desk, i: usize, rect: Rect) {
        let Some(search) = desk.app.searches.get(i).cloned() else { return };
        if let Some((_, typed)) = self.renaming.as_mut().filter(|(at, _)| *at == i) {
            let id = ui.scope_id().with("rename_search");
            let field = rect.with_max_x(rect.right().max(rect.left() + tokens::RENAME_LEAST));
            match text_input::over(ui, id, field, typed, Type::LabelStrong, Align::LEFT) {
                Typing::Going => {}
                Typing::Done => {
                    let name = Some(typed.trim().to_owned()).filter(|n| !n.is_empty() && *n != search.text());
                    self.renaming = None;
                    desk.app.searches.get_mut(i).into_iter().for_each(|s| s.name.clone_from(&name));
                }
                Typing::Dropped => self.renaming = None,
            }
            return;
        }
        let state = self.state(i);
        let response = ui.interact(rect, ui.scope_id().with(("search", i)), Sense::click_and_drag());
        let (ground, color) = match (state, response.hovered()) {
            (SearchState::Open, _) => (Some(tokens::faded(tokens::accent(), tokens::TINT)), tokens::accent()),
            (SearchState::Missing, _) => (None, tokens::faded(tokens::TEXT_MUTED, tokens::DISABLED)),
            (_, true) => (Some(tokens::surface_raised()), tokens::TEXT),
            _ => (None, tokens::TEXT_MUTED),
        };
        if let Some(ground) = ground {
            ui.painter().rect_filled(rect, tokens::RADIUS, ground);
        }
        if state == SearchState::Open {
            frame(ui.painter(), rect, tokens::RADIUS, tokens::faded(tokens::accent(), tokens::TINT_EDGE));
        }
        let words = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        text_in(ui.painter(), words, Align2::LEFT_CENTER, &search.title(), Type::LabelStrong, color);
        reorder::grab(sorted(), &response, i, &[]);
        let missing = app_labels::text("timeline.search_missing").to_owned();
        let response = tip(response, &if state == SearchState::Missing { missing } else { search.text() }, None);
        if response.double_clicked() {
            desk.app.session.timeline.rows = std::mem::take(&mut self.before);
            self.renaming = Some((i, search.title()));
        } else if response.clicked() {
            self.before = desk.app.session.timeline.rows.clone();
            desk.app.run_search(&search, keys::fine(ui.ctx()));
        }
        if let Some(at) = keys::menu_wanted(&response) {
            ui.ctx().data_mut(|d| d.insert_temp(menu_id(), i));
            menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
        }
    }

    fn menu(&mut self, ui: &Ui, desk: &mut Desk) {
        let mut edit = None;
        menu::show(ui.ctx(), menu_id(), |m| {
            let i = ui.ctx().data(|d| d.get_temp::<usize>(menu_id())).unwrap_or(0);
            let mut row = |words: &str, danger| {
                m.row(&Row { words: app_labels::text(words), danger, ..Row::default() }) == Pointed::Chosen
            };
            if row("timeline.edit_search", false) {
                edit = Some(i);
            }
            if row("menu.rename", false) {
                self.renaming = desk.app.searches.get(i).map(|s| (i, s.title()));
            }
            if row("timeline.delete_search", true) && i < desk.app.searches.len() {
                desk.app.searches.remove(i);
            }
        });
        // The field then holds this search and nothing else that happened to be open.
        if let Some(search) = edit.and_then(|i| desk.app.searches.get(i).cloned()) {
            if desk.app.search_state(&search) == SearchState::Open {
                desk.app.run_search(&search, false);
            }
            desk.app.run_search(&search, false);
            self.editing = edit;
            let at = ui.ctx().pointer_latest_pos().unwrap_or_default();
            menu::open_window(ui.ctx(), popup(), at, app_labels::text("search.values"), search.typed);
        }
    }

    /// After all panels: the list of values.
    pub fn list(&mut self, ui: &Ui, desk: &mut Desk) {
        if !Self::is_open(ui.ctx()) {
            return;
        }
        menu::searched(ui.ctx(), popup(), |m, typed| {
            self.chips(m, desk, typed);
            let layers = desk.app.searched_layers().len();
            let mut hits: Vec<_> = desk.app.values_to_find().into_iter().map(|f| (score(&f, typed), f)).collect();
            hits.retain(|(score, _)| score.is_some());
            hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            let mut chosen = None;
            for (_, found) in &hits {
                let (sign, caption) = (sign(found), caption(desk, found, layers));
                let current = desk.app.is_found_open(found);
                let row = Row {
                    words: &found.name,
                    icon: Some(&sign),
                    caption: &caption,
                    current,
                    danger: found.has_fault(),
                    ..Row::default()
                };
                if m.row(&row) == Pointed::Chosen {
                    chosen = Some(found);
                }
            }
            if let Some(found) = chosen {
                desk.app.toggle_found(found);
            }
            self.saved(m, desk, typed);
            if desk.app.selected().is_empty() {
                self.layers(ui, m, desk, typed);
            }
        });
    }

    /// What is open now, to close again, and a button that keeps it.
    fn chips(&mut self, m: &mut Menu<'_>, desk: &mut Desk, typed: &str) {
        let open = desk.app.open_values();
        let search = desk.app.search_of_open(typed);
        if open.is_empty() && typed.trim().is_empty() {
            return;
        }
        let words: Vec<_> = open.iter().map(|f| f.wanted.text()).collect();
        let new = desk.app.is_new_search(&search);
        let tip = match (new, self.editing) {
            (false, _) => "timeline.already_saved",
            (true, Some(_)) => "timeline.update_search",
            (true, None) => "timeline.save_open",
        };
        match m.chips(&words, Some(("bookmark", app_labels::text(tip), !new))) {
            Some(Ok(i)) => open.get(i).into_iter().for_each(|f| desk.app.close_found(f)),
            Some(Err(())) => {
                if desk.app.search_state(&search) != SearchState::Open {
                    desk.app.run_search(&search, true);
                }
                match self.editing.take().and_then(|i| desk.app.searches.get_mut(i)) {
                    Some(old) => *old = SavedSearch { name: old.name.take(), ..search },
                    None => desk.app.keep_search(search),
                }
            }
            None => {}
        }
    }

    fn saved(&mut self, m: &mut Menu<'_>, desk: &mut Desk, typed: &str) {
        self.look(desk);
        let mut chosen = None;
        for (i, search) in desk.app.searches.iter().enumerate() {
            let (title, about) = (search.title(), search.text());
            if app_labels::find::score_words(&title, &[about.as_str()], typed).is_none() && !typed.is_empty() {
                continue;
            }
            let state = self.state(i);
            let caption = app_labels::text("timeline.saved_search");
            let row = Row {
                words: &title,
                icon: Some("bookmark"),
                caption,
                current: state == SearchState::Open,
                grey: state == SearchState::Missing,
                ..Row::default()
            };
            if m.row(&row) == Pointed::Chosen {
                chosen = Some(search.clone());
            }
        }
        if let Some(search) = chosen {
            desk.app.run_search(&search, false);
        }
    }

    /// With nothing picked he can also go to a layer.
    fn layers(&mut self, ui: &Ui, m: &mut Menu<'_>, desk: &mut Desk, typed: &str) {
        let mut chosen = None;
        for layer in desk.app.searched_layers().iter().rev() {
            let name = app_labels::thing(desk.app.store.project(), Thing::Layer(layer.id));
            if app_labels::find::fits(&name, typed).is_none() {
                continue;
            }
            let (sign, caption) = (
                format!("command.{}", of_layer(&layer.kind).trim_start_matches("command.")),
                app_labels::text("timeline.layer"),
            );
            if m.row(&Row { words: &name, icon: Some(&sign), caption, ..Row::default() }) == Pointed::Chosen {
                chosen = Some(layer.id);
            }
        }
        if chosen.is_some() {
            desk.app.pick_one(chosen, keys::fine(ui.ctx()));
            self.show_picked = true;
        }
    }

    /// The searches there is no room for.
    fn hidden(&self, ui: &Ui, desk: &mut Desk, first: usize, rect: Rect) {
        let on = self.states.1.iter().skip(first).any(|s| *s == SearchState::Open);
        let button = Button::new("chevron_down").color(if on { tokens::accent() } else { tokens::TEXT_MUTED });
        let response = button.show(ui, ui.scope_id().with("more"), rect);
        if tip(response, app_labels::text("timeline.more_searches"), None).clicked() {
            menu::open_by(ui.ctx(), more_id(), rect);
        }
        menu::show(ui.ctx(), more_id(), |m| {
            let mut chosen = None;
            for (i, search) in desk.app.searches.iter().enumerate().skip(first) {
                let (words, state) = (search.title(), self.state(i));
                let (current, grey) = (state == SearchState::Open, state == SearchState::Missing);
                if m.row(&Row { words: &words, current, grey, ..Row::default() }) == Pointed::Chosen {
                    chosen = Some(search.clone());
                }
            }
            if let Some(search) = chosen {
                desk.app.run_search(&search, keys::fine(ui.ctx()));
            }
        });
    }
}

fn score(found: &Found, typed: &str) -> Option<u32> {
    // A value with code has a line of its own too. This one is for who looks for code.
    if found.is_code() && found.wanted.value.is_some() {
        let by_name = typed.trim().is_empty() || app_labels::find::fits(&found.name, typed).is_some();
        return app_labels::find::fits(&format!("{} {}", found.group, found.name), typed).filter(|_| !by_name);
    }
    let whole = format!("{} {}", found.group, found.name);
    let also = if found.wanted.value.is_none() { Vec::new() } else { vec![whole.as_str()] };
    app_labels::find::score_words(&found.name, &also, typed)
}

/// What it is of, and which layers have it when not all of them do.
fn caption(desk: &Desk, found: &Found, layers: usize) -> String {
    let first = match found.wanted.value {
        None => app_labels::text("timeline.all_values").to_owned(),
        Some(_) => found.group.clone(),
    };
    let mut on: Vec<_> = found.at.iter().map(|s| s.layer).collect();
    on.dedup();
    let some = match on.len() {
        n if n == layers => return first,
        n if n > 3 => app_labels::text("timeline.some_layers").replacen("{}", &n.to_string(), 1).replacen(
            "{}",
            &layers.to_string(),
            1,
        ),
        _ => {
            let project = desk.app.store.project();
            on.iter().map(|l| app_labels::thing(project, Thing::Layer(*l))).collect::<Vec<_>>().join(", ")
        }
    };
    format!("{first} \u{b7} {some}")
}

/// An effect has its own, the values of a layer that of the command they belong to.
fn sign(found: &Found) -> String {
    if found.is_code() {
        return of_command("value.expression");
    }
    let code = match (&*found.wanted.group, found.wanted.value.as_ref().map(|v| v.as_str())) {
        // What a kind of layer has of its own.
        (group, _) if group.starts_with("name.") => {
            return of_command(&group.replacen("name.", "media.", 1));
        }
        (group, _) if !group.starts_with("section.") && !group.starts_with("media.") => group,
        ("section.sound", _) | (_, Some("volume")) => "layer.sound",
        (_, Some("blend")) => "nodes.add_blend",
        (_, Some("opacity")) => "text.animate_op",
        (_, Some("anchor")) => "layer.center_anchor",
        (_, Some("scale")) => "layer.reset_scale",
        (_, Some("rotation")) => "layer.reset_rotation",
        _ => "layer.reset_position",
    };
    of_command(code)
}
