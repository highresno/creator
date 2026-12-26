//! The menus of the viewer: on a layer, how the colours are shown, and which value gets a keyframe.

use super::stage::Stage;
use crate::layer_menus;
use app_commands::ViewRequest;
use app_project::{Address, ColorView};
use app_ui_kit::buttons::{nav_row, tip};
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::paint::width;
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Desk, Id, Pos2, Rect, Response, Ui, keys, vec2};

fn on_layer() -> Id {
    Id::unique("viewer_layer_menu")
}

fn color_views() -> Id {
    Id::unique("color_views")
}

fn key_menu() -> Id {
    Id::unique("viewer_key_menu")
}

pub fn open_key_menu(ui: &Ui, at: Pos2) {
    menu::open(ui.ctx(), key_menu(), at, tokens::MENU_MIN_WIDTH);
}

/// The right button on a layer picks it when it was not, so what the menu does is done to what he pointed at.
pub fn wanted(ui: &Ui, desk: &mut Desk, stage: &Stage, response: &Response) {
    let Some(at) = keys::menu_wanted(response) else { return };
    let hit = super::layer_under(&desk.app, stage, at);
    match hit {
        Some(hit) if desk.app.session.picked.contains(&hit) => desk.app.session.active = Some(hit),
        Some(hit) => desk.app.pick_one(Some(hit), false),
        None => {}
    }
    menu::open(ui.ctx(), if hit.is_some() { on_layer() } else { color_views() }, at, tokens::MENU_MIN_WIDTH);
}

pub fn show(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), on_layer(), |m| {
        let more = [layer_menus::SWITCHES, layer_menus::PLACES];
        layer_menus::rows(m, desk, true, &["view.frame_selected", "view.transform"], more);
    });
    menu::show(ui.ctx(), color_views(), |m| {
        let Some(now) = desk.app.comp().map(|c| c.color_view) else { return };
        for view in ColorView::ALL {
            let row = Row { words: &color_view(view), current: view == now, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                let done = desk.app.set_color_view(view);
                desk.check(done);
            }
        }
    });
    menu::show(ui.ctx(), key_menu(), |m| {
        let app = &desk.app;
        let keyed = ["position", "scale", "rotation", "opacity"].map(|value| {
            let all = app.target_values(value);
            let here =
                |at: &Address| app.store.project().prop(at).is_some_and(|p| p.key_at(app.session.frame).is_some());
            (value, !all.is_empty() && all.iter().all(here))
        });
        for (value, current) in keyed {
            let (id, name) = (format!("key.{value}"), format!("param.{value}"));
            let row =
                Row { words: app_labels::text(&name), grey: desk.why_not(&id).is_some(), current, ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                desk.run(&id);
            }
        }
    });
}

fn color_view(view: ColorView) -> String {
    app_labels::text(&format!("color_view.{}", view.code())).to_owned()
}

/// In the head, only when colours are not shown as they were picked. `right` = where it ends.
pub fn color_view_button(ui: &Ui, desk: &Desk, right: Pos2) {
    let Some(view) = desk.app.comp().map(|c| c.color_view).filter(|v| *v != ColorView::Standard) else { return };
    let words = color_view(view);
    let wide = width(ui.painter(), &words, Type::Menu) + 2.0 * tokens::SPACE_2;
    let half = vec2(0.0, tokens::CONTROL_SMALL / 2.0);
    let rect = Rect::from_min_max(right - vec2(wide, 0.0) - half, right + half);
    let response = nav_row(ui, ui.scope_id().with("color_view"), rect, &words, false);
    if tip(response, app_labels::text("viewer.color_view"), None).clicked() {
        menu::open_by(ui.ctx(), color_views(), rect);
    }
}

/// What the commands ask of the menus. `false` = it is for somebody else.
pub fn asked(ui: &Ui, request: ViewRequest, body: app_ui_kit::Rect) -> bool {
    let pointer = ui.ctx().pointer_latest_pos().filter(|p| body.contains(*p));
    let at = pointer.unwrap_or(body.center());
    match request {
        ViewRequest::OpenKeyMenu => open_key_menu(ui, at),
        ViewRequest::PickColorView => menu::open(ui.ctx(), color_views(), at, tokens::MENU_MIN_WIDTH),
        _ => return false,
    }
    true
}
