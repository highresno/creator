//! The menu behind the sign of a panel, and the one of the space between two.

use super::Docking;
use super::layouts::LayoutStep;
use super::places::{AreaAt, DividerAt};
use app_commands::keys::Panel;
use app_ui_kit::menu::{self, Menu, Pointed, Row};
use app_ui_kit::panel::{name_of, sign_of};
use app_ui_kit::{Context, Id, tokens};

/// In the order he finds them in.
const PANELS: [Panel; Panel::ALL.len()] = [
    Panel::Viewer,
    Panel::Properties,
    Panel::Timeline,
    Panel::Media,
    Panel::Assets,
    Panel::Nodes,
    Panel::Render,
    Panel::Easing,
];

/// The menu of a panel. Behind its sign it begins with what can be shown there instead; by the right button it does not.
pub(super) fn area(docking: &mut Docking, ctx: &Context, id: Id, at: &AreaAt) {
    let (which, mut add) = (at.area.panel(), false);
    menu::show(ctx, id.with("sign"), |m| {
        m.heading(app_labels::text("menu.panels"));
        if let Some(panel) = panels(m, &PANELS, Some(which)) {
            docking.layouts.current().change(LayoutStep::ChangePanel, |a| a.show_instead(which, panel));
        }
        m.line();
        add |= rows(docking, m, at);
    });
    menu::show(ctx, id.with("menu"), |m| add |= rows(docking, m, at));
    if let (true, Some(at)) = (add, ctx.pointer_latest_pos()) {
        menu::open(ctx, id.with("add"), at, tokens::MENU_MIN_WIDTH);
    }
    menu::show(ctx, id.with("add"), |m| {
        let others: Vec<_> = PANELS.into_iter().filter(|p| !at.area.tabs.contains(p)).collect();
        if let Some(panel) = panels(m, &others, None) {
            docking.layouts.current().change(LayoutStep::AddTab, |a| a.add_tab(which, panel));
        }
    });
}

fn panels(m: &mut Menu<'_>, all: &[Panel], now: Option<Panel>) -> Option<Panel> {
    let chosen = all.iter().copied().filter(|panel| {
        let row =
            Row { words: name_of(*panel), icon: Some(sign_of(*panel)), current: Some(*panel) == now, ..Row::default() };
        m.row(&row) == Pointed::Chosen
    });
    chosen.last()
}

/// `true` = he wants another panel in a tab here.
fn rows(docking: &mut Docking, m: &mut Menu<'_>, at: &AreaAt) -> bool {
    let which = at.area.panel();
    let full = docking.maximized.is_some();
    let can_split = !full && !docking.layouts.current().now.free().is_empty();
    for (words, across) in [(("menu.split_across", "split_across"), true), (("menu.split_down", "split_down"), false)] {
        if said(m, words, can_split) {
            docking.layouts.current().change(LayoutStep::Split, |a| a.split(which, across, 0.5, false));
        }
    }
    m.line();
    if said(m, if full { ("menu.restore", "restore") } else { ("menu.maximize", "maximize") }, true) {
        docking.maximize(Some(which));
    }
    if at.tree > 0 {
        if said(m, ("menu.dock", "side_right"), !full) {
            docking.layouts.current().change(LayoutStep::DockWindow, |a| a.dock_window(which));
        }
    } else if said(m, ("menu.float", "float"), !full && docking.layouts.current().now.can_leave(which, false)) {
        docking.layouts.current().change(LayoutStep::Float, |a| a.float(which, false, [0.3, 0.2, 0.4, 0.5]).is_some());
    }
    m.line();
    if said(m, (if at.area.tabbed { "menu.remove_tabs" } else { "menu.make_tabs" }, "tabs"), true) {
        docking.layouts.current().change(LayoutStep::Tabs, |a| a.set_tabbed(which, !at.area.tabbed));
    }
    let add = at.area.tabbed && said(m, ("menu.add_tab", "plus"), true);
    if at.area.tabbed && at.area.tabs.len() > 1 && said(m, ("menu.close_tab", "close"), true) {
        docking.layouts.current().change(LayoutStep::CloseTab, |a| a.close_tab(which));
    }
    m.line();
    if said(m, ("menu.close_area", "close"), !full && docking.layouts.current().now.can_leave(which, false)) {
        docking.layouts.current().change(LayoutStep::Close, |a| a.close(which));
    }
    add
}

pub(super) fn divider(docking: &mut Docking, ctx: &Context, id: Id, divider: &DividerAt) {
    menu::show(ctx, id.with("menu"), |m| {
        if said(m, ("menu.swap_sides", "swap"), true) {
            docking.on_split(LayoutStep::SwapSides, divider, |s| {
                std::mem::swap(&mut s.first, &mut s.second);
                s.part = 1.0 - s.part;
            });
        }
        if said(m, ("menu.equal_sizes", if divider.across { "split_across" } else { "split_down" }), true) {
            docking.on_split(LayoutStep::EqualSizes, divider, |s| s.part = 0.5);
        }
    });
}

/// What does the same without the menu stands to the right: `<label>_key`.
fn said(menu: &mut Menu<'_>, (label, icon): (&str, &str), can: bool) -> bool {
    let by_hand = match label {
        "menu.maximize" | "menu.restore" => app_commands::keys::key_of("area.maximize"),
        _ => app_labels::get(&format!("{label}_key")).map(|l| l.text.as_str()),
    };
    let danger = label == "menu.close_area";
    let row =
        Row { words: app_labels::text(label), icon: Some(icon), key: by_hand, grey: !can, danger, ..Row::default() };
    menu.row(&row) == Pointed::Chosen
}
