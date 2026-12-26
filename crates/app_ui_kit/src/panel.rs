//! The frame around every panel: edge, head with its sign, and room for what is in it.

use crate::buttons::{Button, Look, tip};
use crate::icons::icon;
use crate::paint::{bottom_line, frame, standing_line, text_in, width};
use crate::tokens::{self, Type};
use crate::{carry, keys};
use app_commands::keys::Panel;
use egui::{Align2, Context, CursorIcon, Id, PointerButton, Pos2, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};

/// What is left for the panel to draw in.
#[derive(Debug, Clone, Copy)]
pub struct Inside {
    /// The head, right of the sign.
    pub head: Rect,
    pub body: Rect,
}

/// The parts of an area, from the top.
#[derive(Debug, Clone, Copy)]
pub struct Parts {
    /// The row of tabs, when it has one.
    pub tabs: Option<Rect>,
    pub head: Rect,
    pub body: Rect,
}

/// The ground and the edge of an area. `hot` = the pointer is in it, so keys go to it.
pub fn area(ui: &Ui, rect: Rect, hot: bool, tabbed: bool) -> Parts {
    let painter = ui.painter();
    painter.rect_filled(rect, tokens::RADIUS, tokens::surface());
    frame(painter, rect, tokens::RADIUS, if hot { tokens::BORDER_CONTROL } else { tokens::border() });
    let inner = rect.shrink(tokens::HAIRLINE);
    let (tabs, rest) = inner.split_top_bottom_at_y(inner.top() + if tabbed { tokens::CONTROL } else { 0.0 });
    let head = rest.with_max_y(rest.top() + tokens::CONTROL);
    if tabbed {
        painter.rect_filled(tabs, tokens::RADIUS, tokens::bg());
        bottom_line(painter, tabs, tokens::border());
    }
    bottom_line(painter, head, tokens::border());
    Parts { tabs: tabbed.then_some(tabs), head, body: rest.with_min_y(head.bottom()) }
}

/// The panel's own sign at the left of its head; its menu is behind it. Also gives the room right of it.
pub fn sign(ui: &Ui, panel: Panel, head: Rect) -> (Response, Rect) {
    let (rect, code) = (small_button(head, head.left() + tokens::SPACE_1), panel.code());
    let button = Button::new(sign_of(panel)).look(Look::Sign);
    let response = button.show(ui, ui.scope_id().with(("sign", code)), rect);
    (tip(response, name_of(panel), None), head.with_min_x(rect.right() + 2.0))
}

pub fn name_of(panel: Panel) -> &'static str {
    app_labels::text(match panel {
        Panel::Viewer => "editor.viewer",
        Panel::Timeline => "editor.timeline",
        Panel::Properties => "editor.properties",
        Panel::Nodes => "editor.nodes",
        Panel::Media => "editor.media",
        Panel::Render => "editor.render",
        Panel::Easing => "editor.easing",
        Panel::Assets => "editor.assets",
    })
}

pub fn sign_of(panel: Panel) -> &'static str {
    match panel {
        Panel::Viewer => "panel_viewer",
        Panel::Timeline => "panel_timeline",
        Panel::Properties => "panel_properties",
        Panel::Nodes => "panel_nodes",
        Panel::Media => "panel_media",
        Panel::Render => "panel_render",
        Panel::Easing => "panel_easing",
        Panel::Assets => "panel_assets",
    }
}

/// What he does with the row of tabs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabAsk {
    Show(Panel),
    Close(Panel),
    /// He takes hold of it.
    Drag(Panel),
    /// Where the menu with panels to add is wanted.
    Add(Pos2),
}

/// The tabs of an area, above its head.
pub fn tab_row(ui: &Ui, row: Rect, tabs: &[Panel], shown: Panel) -> Option<TabAsk> {
    let mut ask = None;
    let small = tokens::CONTROL_SMALL;
    let room = (row.width() - small) / tabs.len().max(1) as f32;
    let mut left = row.left() + tokens::SPACE_1;
    for &panel in tabs {
        let (id, current) = (ui.scope_id().with(("tab", panel.code())), panel == shown);
        let words = name_of(panel);
        let own = width(ui.painter(), words, Type::Label) + tokens::ICON + 3.0 * tokens::SPACE_2 + small;
        let rect =
            Rect::from_min_size(pos2(left, row.top()), vec2(own.min(tokens::PANEL_TAB_MAX).min(room), row.height()));
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let over = ui.rect_contains_pointer(rect);
        let painter = ui.painter();
        if current || over {
            let fill = if current { tokens::surface() } else { tokens::surface_raised() };
            painter.rect_filled(rect, tokens::TOP_END, fill);
        }
        let color = if current || over { tokens::TEXT } else { tokens::TEXT_MUTED };
        let inside = rect.shrink2(vec2(tokens::SPACE_2, 0.0));
        icon(painter, sign_of(panel), inside.left_center() + vec2(tokens::ICON / 2.0, 0.0), tokens::ICON, color);
        let room = inside.with_min_x(inside.left() + tokens::ICON + tokens::SPACE_2).with_max_x(rect.right() - small);
        text_in(painter, room, Align2::LEFT_CENTER, words, Type::Label, color);
        if response.clicked() || !current && carry::rests_on(ui, rect) {
            ask = Some(TabAsk::Show(panel));
        } else if response.drag_started_by(PointerButton::Primary) {
            ask = Some(TabAsk::Drag(panel));
        } else if response.middle_clicked() && tabs.len() > 1 {
            ask = Some(TabAsk::Close(panel));
        }
        if tabs.len() > 1 && (current || over) {
            let close = small_button(row, rect.right() - small - 2.0);
            let button = Button::new("close").icon_size(tokens::ICON_CLOSE).show(ui, id.with("close"), close);
            if tip(button, app_labels::text("menu.close_tab"), None).clicked() {
                ask = Some(TabAsk::Close(panel));
            }
        }
        left = rect.right() + tokens::HAIRLINE;
    }
    let plus = small_button(row, left);
    // Several areas may have tabs at the same time.
    let id = ui.scope_id().with(("add_tab", shown.code()));
    let button = Button::new("plus").show(ui, id, plus);
    if tip(button, app_labels::text("menu.add_tab"), None).clicked() {
        ask = Some(TabAsk::Add(plus.left_bottom() + vec2(0.0, tokens::SPACE_1)));
    }
    ask
}

/// Icons under each other at the side of a panel, each a page of it. They are commands, which open the page. The strip is
/// [`tokens::ICON_TABS`] wide.
pub fn icon_tabs(ui: &Ui, desk: &mut crate::Desk, strip: Rect, tabs: &[&str], shown: &str) {
    standing_line(ui.painter(), strip.left(), strip.top(), strip.bottom(), tokens::border());
    let size = tokens::CONTROL_SMALL;
    let mut at = strip.left_top() + vec2(tokens::SPACE_1, tokens::SPACE_1);
    for tab in tabs {
        let sign = crate::icons::of_command(tab);
        let button = Button::new(&sign).on(*tab == shown);
        let place = Rect::from_min_size(at, vec2(size, size));
        if *tab == shown {
            tip(button.show(ui, ui.scope_id().with(("command", tab)), place), &desk.name_of(tab), None);
        } else {
            crate::buttons::command_button(ui, desk, button, tab, place);
        }
        at.y += size + tokens::SPACE_1;
    }
}

/// A button of 24 in a head, from `left`.
pub fn small_button(head: Rect, left: f32) -> Rect {
    let size = tokens::CONTROL_SMALL;
    Rect::from_min_size(pos2(left, head.center().y - tokens::HAIRLINE / 2.0 - size / 2.0), vec2(size, size))
}

/// Something of its own inside `rect`: nothing is drawn outside it.
pub fn inside<T>(ui: &mut Ui, rect: Rect, name: &str, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(name));
    child.shrink_clip_rect(rect);
    draw(&mut child)
}

/// The space between two panels, that he can take hold of. It is easier to hit than it looks. `held` = it, or one on
/// the same line, is being dragged.
pub fn divider(ui: &Ui, id: Id, rect: Rect, held: bool) -> Response {
    let standing = rect.height() > rect.width();
    let wider = if standing { vec2(tokens::SPACE_1 / 2.0, 0.0) } else { vec2(0.0, tokens::SPACE_1 / 2.0) };
    let cursor = if standing { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical };
    let response = ui.interact(rect.expand2(wider), id, Sense::click_and_drag()).on_hover_and_drag_cursor(cursor);
    if held || response.hovered() {
        // A thin one is seen as thin as it is.
        let slim = ((rect.width().min(rect.height()) - tokens::HAIRLINE) / 2.0).clamp(0.0, 1.0);
        let length = if standing { vec2(slim, tokens::SPACE_2) } else { vec2(tokens::SPACE_2, slim) };
        let color = if held { tokens::TEXT_MUTED } else { tokens::faded(tokens::BORDER_CONTROL, tokens::HOVER_LINE) };
        ui.painter().rect_filled(rect.shrink2(length), tokens::RADIUS_SMALL, color);
    }
    response
}

/// How wide what stands beside a [`divider`] is while he drags it. `grows` = 1 when it is wider the further right the
/// pointer is, -1 the other way. Esc or the right button gives it back as wide as it was.
pub fn pulled(response: &Response, now: f32, grows: f32) -> f32 {
    pulled_along(response, now, |at| at.x * grows)
}

/// The same for how high what stands over a [`divider`] is.
pub fn pulled_down(response: &Response, now: f32) -> f32 {
    pulled_along(response, now, |at| at.y)
}

fn pulled_along(response: &Response, now: f32, along: impl Fn(egui::Vec2) -> f32) -> f32 {
    let (ctx, slot) = (&response.ctx, response.id.with("pulled"));
    let at = ctx.pointer_latest_pos().map_or(0.0, |at| along(at.to_vec2()));
    if response.drag_started_by(PointerButton::Primary) {
        let from = at - along(response.total_drag_delta().unwrap_or_default());
        ctx.data_mut(|d| d.insert_temp(slot, (now, from)));
    }
    let Some((before, from)) = ctx.data(|d| d.get_temp::<(f32, f32)>(slot)) else { return now };
    let cancelled = keys::cancelled(ctx);
    if cancelled || !response.dragged() {
        ctx.data_mut(|d| d.remove::<(f32, f32)>(slot));
        return if cancelled { before } else { now };
    }
    before + at - from
}

/// The ground under what floats in a window.
pub fn window(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, tokens::RADIUS, tokens::bg());
    frame(ui.painter(), rect, tokens::RADIUS, tokens::BORDER_CONTROL);
}

/// At the start of each picture.
pub fn begin(ctx: &Context, desk: &mut crate::Desk) {
    keys::forget_right_button(ctx);
    crate::menu::remember_open(ctx);
    // Tab moves egui's focus from button to button. Only a field he types in may have it, or keys would stop working.
    if !ctx.text_edit_focused()
        && let Some(id) = ctx.memory(|m| m.focused())
    {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    desk.pointed_before = desk.app.session.pointed.clone();
    desk.pulling = std::mem::take(&mut desk.pulled);
    // A command from a menu or a search is about what the pointer was on before.
    if desk.pulling || (!crate::menu::any_open(ctx) && !ctx.egui_wants_keyboard_input()) {
        desk.app.session.pointed = Default::default();
    }
}
