//! The menu behind the sign of a panel, and the one of the space between two.

use super::Docking;
use super::places::{AreaAt, DividerAt};
use app_commands::keys::Panel;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::panel::name_of;
use app_ui_kit::{Context, Id, tokens};

pub(super) fn area(docking: &mut Docking, ctx: &Context, id: Id, at: &AreaAt) {
    let which = at.area.panel();
    let mut add_a_tab = false;
    menu::show(ctx, id.with("menu"), |m| {
        for panel in Panel::ALL {
            let row = Row { words: name_of(panel), current: panel == which, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                docking.layouts.current().change(|a| a.show_instead(which, panel));
            }
        }
        m.line();
        let full = docking.maximized.is_some();
        let can_split = !full && !docking.layouts.current().now.free().is_empty();
        for (words, across) in [("menu.split_across", true), ("menu.split_down", false)] {
            if said(m, words, can_split) {
                docking.layouts.current().change(|a| a.split(which, across, 0.5, false));
            }
        }
        m.line();
        if said(m, if full { "menu.restore" } else { "menu.maximize" }, true) {
            docking.maximize(Some(which));
        }
        if at.tree > 0 {
            if said(m, "menu.dock", !full) {
                docking.layouts.current().change(|a| a.dock_window(which));
            }
        } else if said(m, "menu.float", !full && docking.layouts.current().now.can_leave(which, false)) {
            docking.layouts.current().change(|a| a.float(which, false, [0.3, 0.2, 0.4, 0.5]).is_some());
        }
        m.line();
        if said(m, if at.area.tabbed { "menu.remove_tabs" } else { "menu.make_tabs" }, true) {
            docking.layouts.current().change(|a| a.set_tabbed(which, !at.area.tabbed));
        }
        if at.area.tabbed && said(m, "menu.add_tab", true) {
            add_a_tab = true;
        }
        if at.area.tabbed && at.area.tabs.len() > 1 && said(m, "menu.close_tab", true) {
            docking.layouts.current().change(|a| a.close_tab(which));
        }
        m.line();
        if said(m, "menu.close_area", !full && docking.layouts.current().now.can_leave(which, false)) {
            docking.layouts.current().change(|a| a.close(which));
        }
    });
    if let (true, Some(at)) = (add_a_tab, ctx.pointer_latest_pos()) {
        menu::open(ctx, id.with("add"), at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ctx, id.with("add"), |m| {
        for panel in Panel::ALL.into_iter().filter(|p| !at.area.tabs.contains(p)) {
            if m.row(&Row { words: name_of(panel), ..Row::default() }) == Pointed::Chosen {
                docking.layouts.current().change(|a| a.add_tab(which, panel));
            }
        }
    });
}

pub(super) fn divider(docking: &mut Docking, ctx: &Context, id: Id, divider: &DividerAt) {
    menu::show(ctx, id.with("menu"), |m| {
        if said(m, "menu.swap_sides", true) {
            docking.on_split(divider, |s| {
                std::mem::swap(&mut s.first, &mut s.second);
                s.part = 1.0 - s.part;
            });
        }
        if said(m, "menu.equal_sizes", true) {
            docking.on_split(divider, |s| s.part = 0.5);
        }
    });
}

fn said(menu: &mut Menu<'_>, label: &str, can: bool) -> bool {
    menu.row(&Row { words: app_labels::text(label), grey: !can, ..Row::default() }) == Pointed::Chosen
}
