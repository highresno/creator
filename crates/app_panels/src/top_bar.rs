//! The one line at the top: the app's own menu, the open comps, the layouts.

use crate::comp_menus;
use crate::docking::{Docking, Layouts};
use crate::updates::UpdateButton;
use app_labels::text as label;
use app_project::{CompId, Thing};
use app_ui_kit::buttons::{Button, command_button, tip, word_tab};
use app_ui_kit::icons::{self, icon};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::{frame, standing_line, width};
use app_ui_kit::reorder::{self, Along};
use app_ui_kit::text_input::{self, Typing};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align, Desk, Id, PointerButton, Rect, Response, Sense, Ui, brand, keys, pos2, rename, vec2};

#[derive(Default)]
pub struct TopBar {
    /// The layout he is writing a new name for.
    renames: Option<(usize, String)>,
    pub updates: UpdateButton,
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

impl TopBar {
    pub fn show(&mut self, ui: &mut Ui, desk: &mut Desk, bar: Rect, docking: &mut Docking) {
        app_menu(ui, desk, Rect::from_min_size(bar.min + vec2(8.0, 4.0), vec2(tokens::TILE, tokens::TILE)));
        let bar = self.updates.show(ui, desk, bar);
        let layouts = self.layouts(ui, desk, bar, docking);
        self.comps(ui, desk, Rect::from_min_max(pos2(bar.left() + 52.0, bar.top()), pos2(layouts - 8.0, bar.bottom())));
    }

    /// The open comps, those that fit, and an arrow with the rest.
    fn comps(&mut self, ui: &mut Ui, desk: &mut Desk, room: Rect) {
        let open = desk.app.open_comps();
        let project = desk.app.store.project();
        let named = open.iter().filter_map(|id| {
            let name = app_labels::name(&project.comp(*id)?.name, None);
            let wide = (width(ui.painter(), &name, Type::Menu) + 64.0).min(tokens::TAB_MAX);
            Some((*id, name, wide))
        });
        let tabs: Vec<_> = named.collect();
        let bar = ui.interact(room, ui.scope_id().with("comps"), Sense::click());
        if let Some(at) = keys::menu_wanted(&bar) {
            menu::open(ui.ctx(), bar.id, at, tokens::MENU_MIN_WIDTH);
        }
        menu::show(ui.ctx(), bar.id, |m| {
            m.command(desk, "comp.new");
            m.command(desk, "comp.switch");
            m.line();
            m.command(desk, "comp.close_all");
        });
        let after = tokens::TAB + tokens::SPACE_1;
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
            // Those there is no room for keep their places.
            let mut all: Vec<_> = tabs.iter().map(|t| t.0).collect();
            for (place, from) in shown.iter().zip(new) {
                all[*place] = tabs[shown[from]].0;
            }
            desk.app.set_open_comps(all);
        }
        let small = |x: f32| Rect::from_min_size(pos2(x, room.top() + TAB_TOP), vec2(tokens::TAB, tokens::TAB));
        let plus = small(left + 2.0);
        command_button(ui, desk, Button::new("plus_thin").icon_size(tokens::ICON_LARGE), "comp.new", plus);
        if shown.len() == tabs.len() {
            return;
        }
        let id = ui.scope_id().with("more");
        let more = small(plus.right() + 2.0);
        let button = Button::new("chevron_down").on(menu::is_open(ui.ctx(), id)).show(ui, id, more);
        if tip(button, label("menu.more_tabs"), None).clicked() {
            menu::open_by(ui.ctx(), id, more);
        }
        menu::show(ui.ctx(), id, |m| {
            for (_, (id, name, _)) in tabs.iter().enumerate().filter(|(n, _)| !shown.contains(n)) {
                if m.row(&Row { words: name, ..Row::default() }) == Pointed::Chosen {
                    desk.app.open_comp(*id);
                }
            }
        });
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
        let sign = if current { tokens::ACCENT } else { color };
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

    /// His layouts at the far right. Gives where they begin.
    fn layouts(&mut self, ui: &mut Ui, desk: &mut Desk, bar: Rect, docking: &mut Docking) -> f32 {
        if std::mem::take(&mut docking.names_new) {
            let n = docking.layouts.current_place();
            self.renames = Some((n, name_of(&docking.layouts, n)));
        }
        let mut right = bar.right() - 8.0;
        let count = docking.layouts.all().len();
        let mut stand: Vec<_> = (0..count)
            .rev()
            .map(|n| {
                let wide = width(ui.painter(), &name_of(&docking.layouts, n), Type::Menu) + 24.0;
                let rect = Rect::from_min_size(pos2(right - wide, bar.top() + 6.0), vec2(wide, tokens::CONTROL));
                right = rect.left() - 2.0;
                rect
            })
            .collect();
        stand.reverse();
        let list = ui.scope_id().with("layouts");
        let order = reorder::run(ui, list, Along::X, &stand);
        for (n, rect) in order.places.iter().copied().enumerate() {
            let words = name_of(&docking.layouts, n);
            if let Some(new) = self.writing(ui, n, rect) {
                docking.layouts.rename(n, &new);
            }
            if self.is_writing(n) {
                continue;
            }
            let id = ui.scope_id().with(("layout", n));
            let response = word_tab(ui, id, rect, &words, n == docking.layouts.current_place());
            reorder::grab(list, &response, n, &[]);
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
            docking.layouts.reorder(&new);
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
    use super::that_fit;

    #[test]
    fn the_open_comp_is_always_seen() {
        let widths = [98.0; 6];
        assert_eq!(that_fit(&widths, Some(5), 600.0).len(), 6);
        assert_eq!(that_fit(&widths, Some(5), 310.0), [0, 5]);
        assert_eq!(that_fit(&widths, None, 310.0), [0, 1]);
        assert_eq!(that_fit(&widths, Some(4), 50.0), [4]);
    }
}
