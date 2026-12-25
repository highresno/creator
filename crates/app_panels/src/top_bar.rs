//! The one line at the top: the app's own menu, the open comps, the layouts.

use crate::comp_menus;
use crate::docking::{Docking, Layouts};
use crate::updates::UpdateButton;
use app_commands::Mode;
use app_labels::text as label;
use app_project::{CompId, Thing};
use app_ui_kit::buttons::{Button, chosen_tab, command_button, tip, word_tab};
use app_ui_kit::icons::{self, icon};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{frame, standing_line, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::window_frame;
use app_ui_kit::{Align, Desk, Id, PointerButton, Pos2, Rect, Response, Sense, Ui, brand, keys, pos2, rename, vec2};

#[derive(Default)]
pub struct TopBar {
    /// The layout he is writing a new name for.
    renames: Option<(usize, String)>,
    pub updates: UpdateButton,
    /// What Edit and Composite take beside the sign of the app.
    modes_width: f32,
}

/// The menus behind the sign of the app, a line between the groups.
const APP_MENUS: [(&str, &[&[&str]]); 2] = [
    (
        "menu.file",
        &[
            &["file.new_project", "file.open_project", "file.save_project_as"],
            &["file.import", "file.export"],
            &["app.settings", "app.updates"],
        ],
    ),
    ("menu.edit", &[&["edit.undo", "edit.redo"], &["edit.deselect"], &["layout.undo", "layout.redo"], &["app.search"]]),
];

const TAB_TOP: f32 = 7.0;
const CLOSE: f32 = 18.0;
/// The open comp never gets less than this.
const TAB_LEAST: f32 = CLOSE + 2.0 * tokens::TAB;
/// What the sign of the app takes.
const SIGN: f32 = 52.0;
/// The layouts leave this much of the bar: the sign, the open comp, the plus, the arrow and a place to take hold of.
const NOT_LAYOUTS: f32 =
    SIGN + TAB_LEAST + 2.0 * (tokens::TAB + tokens::SPACE_1) + tokens::WINDOW_GRIP + tokens::SPACE_6;

impl TopBar {
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, bar: Rect, docking: &mut Docking) {
        app_menu(ui, desk, Rect::from_min_size(bar.min + vec2(8.0, 4.0), vec2(tokens::TILE, tokens::TILE)));
        let bar = window_frame::buttons(ui, bar);
        let bar = self.updates.show(ui, desk, bar);
        self.modes_width = modes(ui, desk, pos2(bar.left() + SIGN, bar.top() + 6.0)) + tokens::SPACE_2;
        let layouts = self.layouts(ui, desk, bar, docking);
        let end = layouts - tokens::SPACE_2 - tokens::WINDOW_GRIP;
        let room = Rect::from_min_max(pos2(bar.left() + SIGN + self.modes_width, bar.top()), pos2(end, bar.bottom()));
        let tabs = self.comps(ui, desk, room);
        // Only where nothing stands: a press that slips off a button must not move the window.
        let empty = window_frame::bar(ui, bar.with_min_x(tabs).with_max_x(layouts));
        comps_menu(ui, desk, &empty);
    }

    /// The open comps, those that fit, and an arrow with the rest. Gives where they end.
    fn comps(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) -> f32 {
        let open = desk.app.open_comps();
        let project = desk.app.store.project();
        let after = tokens::TAB + tokens::SPACE_1;
        // In a narrow window the open comp gets what is left beside the plus and the arrow.
        let most = (room.width() - 2.0 * after).clamp(TAB_LEAST, tokens::TAB_MAX);
        let named = open.iter().filter_map(|id| {
            let name = app_labels::name(&project.comp(*id)?.name, None);
            let wide = (width(ui.painter(), &name, Type::Menu) + 64.0).min(most);
            Some((*id, name, wide))
        });
        let tabs: Vec<_> = named.collect();
        let widths: Vec<f32> = tabs.iter().map(|t| t.2).collect();
        let current = tabs.iter().position(|t| Some(t.0) == desk.app.session.comp);
        let shown = that_fit(&widths, current, room.width() - after);
        let mut left = room.left();
        let stand = shown.iter().filter_map(|n| tabs.get(*n)).map(|(_, _, wide)| {
            let rect = Rect::from_min_size(pos2(left, room.top() + TAB_TOP), vec2(*wide, tokens::TAB));
            left = rect.right() + 2.0;
            rect
        });
        let stand: Vec<_> = stand.collect();
        let list = ui.scope_id().with("comp_tabs");
        let order = reorder::run(ui, list, Along::X, &stand);
        let (carried, still): (Vec<_>, Vec<_>) = (0..shown.len()).partition(|i| order.carried.contains(i));
        for i in still.into_iter().chain(carried) {
            if let (Some((id, _, _)), Some(rect)) = (shown.get(i).and_then(|n| tabs.get(*n)), order.places.get(i)) {
                let response = self.comp(ui, desk, *rect, *id, current == shown.get(i).copied());
                reorder::grab(list, &response, i, &[]);
            }
        }
        if let Some(new) = order.dropped {
            let all = in_all(tabs.len(), &shown, &new);
            desk.app.set_open_comps(all.into_iter().map(|n| tabs[n].0).collect());
        }
        let small = |x: f32| Rect::from_min_size(pos2(x, room.top() + TAB_TOP), vec2(tokens::TAB, tokens::TAB));
        let plus = small(left + 2.0);
        command_button(ui, desk, Button::new("plus_thin").icon_size(tokens::ICON_LARGE), "comp.new", plus);
        if shown.len() == tabs.len() {
            return plus.right();
        }
        let arrow = small(plus.right() + 2.0);
        let hidden = tabs.iter().enumerate().filter(|(n, _)| !shown.contains(n)).map(|(_, t)| (t.0, t.1.as_str()));
        if let Some(comp) = more(ui, "more", arrow, "menu.more_tabs", hidden) {
            desk.app.open_comp(comp);
        }
        arrow.right()
    }

    fn comp(&self, ui: &mut Ui, desk: &mut Desk, rect: Rect, comp: CompId, current: bool) -> Response {
        let id = Id::unique(("comp_tab", comp));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let over = ui.rect_contains_pointer(rect);
        let painter = ui.painter();
        if current || over {
            painter.rect_filled(rect, tokens::RADIUS, tokens::surface_raised());
        }
        if current {
            frame(painter, rect, tokens::RADIUS, tokens::border());
        }
        let color = if current || over { tokens::TEXT } else { tokens::TEXT_MUTED };
        let sign = if current { tokens::accent() } else { color };
        icon(painter, "command.comp.switch", rect.left_center() + vec2(17.0, 0.0), tokens::ICON, sign);
        let words = rect.with_min_x(rect.left() + 33.0).with_max_x(rect.right() - CLOSE - 8.0);
        rename::name(ui, desk, Thing::Comp(comp), words, Type::Menu, color);
        let close = Rect::from_center_size(rect.right_center() - vec2(4.0 + CLOSE / 2.0, 0.0), vec2(CLOSE, CLOSE));
        let mut closes = response.clicked_by(PointerButton::Middle);
        if (current || over) && !rename::is_renaming(ui.ctx(), Thing::Comp(comp)) {
            let button = Button::new("close").icon_size(tokens::ICON_CLOSE).show(ui, id.with("close"), close);
            closes |= tip(button, label("menu.close_tab"), None).clicked();
        }
        if response.clicked() && !current {
            desk.app.open_comp(comp);
        }
        if closes {
            desk.app.close_comps(|c| c == comp);
        }
        if let Some(at) = keys::menu_wanted(&response) {
            desk.app.open_comp(comp);
            menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
        }
        comp_menus::tab(ui.ctx(), desk, id, comp);
        response
    }

    /// His layouts, those that fit, and an arrow with the rest. Gives where they begin.
    fn layouts(&mut self, ui: &mut Ui, desk: &mut Desk, bar: Rect, docking: &mut Docking) -> f32 {
        if std::mem::take(&mut docking.names_new) {
            let n = docking.layouts.current_place();
            self.renames = Some((n, name_of(&docking.layouts, n)));
        }
        let mut right = bar.right() - 8.0;
        // Those of the mode he is in, by their places among all.
        let here = docking.layouts.in_mode();
        let names: Vec<_> = here.iter().map(|n| name_of(&docking.layouts, *n)).collect();
        let room = bar.width() - NOT_LAYOUTS - self.modes_width;
        // A long name is cut in a narrow window, so that there is always room to take hold of it.
        let most = (room - tokens::TAB - tokens::SPACE_1 - 2.0).max(tokens::WINDOW_GRIP);
        let wide = |name: &String| (width(ui.painter(), name, Type::Menu) + 24.0).min(most);
        let widths: Vec<f32> = names.iter().map(wide).collect();
        let open = here.iter().position(|n| *n == docking.layouts.current_place());
        let shown = that_fit(&widths, open, room);
        let mut stand: Vec<_> = shown
            .iter()
            .rev()
            .map(|n| {
                let wide = widths[*n];
                let rect = Rect::from_min_size(pos2(right - wide, bar.top() + 6.0), vec2(wide, tokens::CONTROL));
                right = rect.left() - 2.0;
                rect
            })
            .collect();
        stand.reverse();
        let list = ui.scope_id().with("layouts");
        let order = reorder::run(ui, list, Along::X, &stand);
        let places: Vec<usize> = shown.iter().filter_map(|n| here.get(*n)).copied().collect();
        for (place, (n, rect)) in places.iter().copied().zip(order.places.iter().copied()).enumerate() {
            let words = name_of(&docking.layouts, n);
            if let Some(new) = self.writing(ui, n, rect) {
                docking.layouts.rename(n, &new);
            }
            if self.is_writing(n) {
                continue;
            }
            let id = ui.scope_id().with(("layout", n));
            let response = word_tab(ui, id, rect, &words, n == docking.layouts.current_place());
            reorder::grab(list, &response, place, &[]);
            if response.double_clicked() {
                self.renames = Some((n, words));
                continue;
            }
            if response.clicked() {
                docking.open_layout(n);
            }
            if keys::menu_wanted(&response).is_some() {
                docking.open_layout(n);
                menu::open_by(ui.ctx(), id, rect);
            }
            if layout_menu(ui, desk, id, &words) {
                self.renames = Some((n, words));
            }
        }
        if let Some(new) = order.dropped {
            docking.layouts.reorder(&in_all(docking.layouts.all().len(), &places, &new));
        }
        if shown.len() < names.len() {
            let at = pos2(right - tokens::TAB, bar.top() + TAB_TOP);
            let arrow = Rect::from_min_size(at, vec2(tokens::TAB, tokens::TAB));
            let hidden =
                names.iter().enumerate().filter(|(n, _)| !shown.contains(n)).map(|(n, name)| (here[n], name.as_str()));
            if let Some(n) = more(ui, "more_layouts", arrow, "menu.more_layouts", hidden) {
                docking.open_layout(n);
            }
            right = arrow.left() - 2.0;
        }
        standing_line(ui.painter(), right - 7.0, bar.top() + 6.0, bar.top() + 34.0, tokens::border());
        right - 7.0
    }

    fn is_writing(&self, what: usize) -> bool {
        self.renames.as_ref().is_some_and(|(r, _)| *r == what)
    }

    /// The field over a name while he writes it. Gives the new name once.
    fn writing(&mut self, ui: &mut Ui, what: usize, rect: Rect) -> Option<String> {
        let (_, words) = self.renames.as_mut().filter(|(r, _)| *r == what)?;
        let id = ui.scope_id().with("rename");
        let typing = text_input::over(ui, id, rect, words, Type::Menu, Align::Min);
        if typing == Typing::Going {
            return None;
        }
        let (_, words) = self.renames.take()?;
        (typing == Typing::Done && !words.trim().is_empty()).then(|| words.trim().to_owned())
    }
}

fn name_of(layouts: &Layouts, n: usize) -> String {
    layouts.all().get(n).map(|l| app_labels::name(&l.name, None)).unwrap_or_default()
}

/// Edit and Composite. Gives how much room they take.
fn modes(ui: &Ui, desk: &mut Desk, at: Pos2) -> f32 {
    let words = [label("in_menu.mode.edit"), label("in_menu.mode.composite")];
    let wide = words.map(|w| (width(ui.painter(), w, Type::Menu) + 24.0).min(tokens::MODE_TAB_MAX));
    let whole = Rect::from_min_size(at, vec2(wide.iter().sum(), tokens::CONTROL));
    ui.painter().rect_filled(whole, tokens::RADIUS, tokens::surface());
    frame(ui.painter(), whole, tokens::RADIUS, tokens::border());
    let mut left = whole.left();
    for ((mode, words), wide) in Mode::ALL.into_iter().zip(words).zip(wide) {
        let rect = Rect::from_min_size(pos2(left, whole.top()), vec2(wide, whole.height()));
        left = rect.right();
        let response = chosen_tab(ui, ui.scope_id().with(mode.command()), rect, words, desk.app.mode() == mode);
        if response.clicked() && desk.app.mode() != mode {
            desk.run(mode.command());
        }
    }
    whole.width()
}

/// The menu on a layout, which is the one in front. Says whether he wants to write a new name.
fn layout_menu(ui: &Ui, desk: &mut Desk, id: Id, name: &str) -> bool {
    let mut renames = false;
    menu::show(ui.ctx(), id, |m| {
        let save = label("in_menu.layout.save").replace("{name}", name);
        for (command, words) in [
            ("layout.save", save.as_str()),
            ("layout.revert", label("in_menu.layout.revert")),
            ("layout.save_as_new", label("in_menu.layout.save_as_new")),
        ] {
            let icon = icons::of_command(command);
            m.command_row(desk, command, &Row { words, icon: Some(&icon), ..Row::default() });
        }
        m.line();
        let row = Row { words: label("in_menu.layout.rename"), icon: Some("rename"), ..Row::default() };
        renames = m.row(&row) == Pointed::Chosen;
        let icon = icons::of_command("layout.delete");
        let words = label("in_menu.layout.delete");
        m.command_row(desk, "layout.delete", &Row { words, icon: Some(&icon), danger: true, ..Row::default() });
    });
    renames
}

fn app_menu(ui: &mut Ui, desk: &mut Desk, rect: Rect) {
    let id = ui.scope_id().with("app_menu");
    let response = tip(ui.interact(rect, id, Sense::click()), label("app.name"), None);
    brand(ui.painter(), rect);
    if response.hovered() || menu::is_open(ui.ctx(), id) {
        frame(ui.painter(), rect.expand(tokens::HAIRLINE), tokens::RADIUS, tokens::BORDER_CONTROL);
    }
    if response.clicked() {
        menu::open_by(ui.ctx(), id, rect);
    }
    menu::show(ui.ctx(), id, |m| {
        for (words, groups) in APP_MENUS {
            m.submenu(&Row { words: label(words), ..Row::default() }, |m| {
                for (n, group) in groups.iter().enumerate() {
                    if n > 0 {
                        m.line();
                    }
                    group.iter().for_each(|c| m.command(desk, c));
                }
            });
        }
    });
}

/// The menu where nothing stands on the bar.
fn comps_menu(ui: &Ui, desk: &mut Desk, empty: &Response) {
    if let Some(at) = keys::menu_wanted(empty) {
        menu::open(ui.ctx(), empty.id, at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ui.ctx(), empty.id, |m| {
        m.command(desk, "comp.new");
        m.command(desk, "comp.switch");
        m.line();
        m.command(desk, "comp.close_all");
    });
}

/// An arrow with those there was no room for. Gives the one he chose.
fn more<'a, T>(ui: &Ui, name: &str, rect: Rect, words: &str, hidden: impl Iterator<Item = (T, &'a str)>) -> Option<T> {
    let id = ui.scope_id().with(name);
    let button = Button::new("chevron_down").on(menu::is_open(ui.ctx(), id)).show(ui, id, rect);
    if tip(button, label(words), None).clicked() {
        menu::open_by(ui.ctx(), id, rect);
    }
    let mut chosen = None;
    menu::show(ui.ctx(), id, |m| {
        for (what, words) in hidden {
            if m.row(&Row { words, ..Row::default() }) == Pointed::Chosen {
                chosen = Some(what);
            }
        }
    });
    chosen
}

/// The new order of all, when those that are shown were sorted. Those there is no room for keep their places.
fn in_all(count: usize, shown: &[usize], new: &[usize]) -> Vec<usize> {
    let mut all: Vec<usize> = (0..count).collect();
    for (place, from) in shown.iter().zip(new) {
        all[*place] = shown[*from];
    }
    all
}

/// Which tabs there is room for, in their order. The open comp is always among them.
fn that_fit(widths: &[f32], current: Option<usize>, room: f32) -> Vec<usize> {
    let all: f32 = widths.iter().map(|w| w + 2.0).sum();
    let mut left = if all <= room { room } else { room - tokens::TAB - tokens::SPACE_1 };
    left -= current.map_or(0.0, |n| widths[n] + 2.0);
    let mut out: Vec<usize> = current.into_iter().collect();
    for (n, wide) in widths.iter().enumerate().filter(|(n, _)| Some(*n) != current) {
        left -= wide + 2.0;
        if left < 0.0 {
            break;
        }
        out.push(n);
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::{in_all, that_fit};

    #[test]
    fn the_open_comp_is_always_seen() {
        let widths = [98.0; 6];
        assert_eq!(that_fit(&widths, Some(5), 600.0).len(), 6);
        assert_eq!(that_fit(&widths, Some(5), 310.0), [0, 5]);
        assert_eq!(that_fit(&widths, None, 310.0), [0, 1]);
        assert_eq!(that_fit(&widths, Some(4), 50.0), [4]);
    }

    #[test]
    fn what_is_hidden_keeps_its_place() {
        assert_eq!(in_all(5, &[0, 2, 4], &[2, 0, 1]), [4, 1, 0, 3, 2]);
    }
}
