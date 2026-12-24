//! The menus of the viewer: on a layer, beside all layers, and which value gets a keyframe.

use super::stage::Stage;
use crate::layer_menus;
use app_commands::ViewRequest;
use app_ui_kit::menu::{self, Pointed, Row};
use app_ui_kit::{Desk, Id, Pos2, Response, Ui, keys, tokens};

fn on_layer() -> Id {
    Id::unique("viewer_layer_menu")
}

fn on_nothing() -> Id {
    Id::unique("viewer_menu")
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
    if let Some(hit) = hit.filter(|h| !desk.app.session.picked.contains(h)) {
        desk.app.pick_one(Some(hit), false);
    }
    menu::open(ui.ctx(), if hit.is_some() { on_layer() } else { on_nothing() }, at, tokens::MENU_MIN_WIDTH);
}

pub fn show(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), on_layer(), |m| layer_menus::rows(m, desk, "view.frame_selected"));
    menu::show(ui.ctx(), on_nothing(), |m| {
        for id in ["view.frame_comp", "view.frame_all", "view.actual_pixels"] {
            m.command(desk, id);
        }
        m.line();
        let view = &desk.app.session.view;
        let on = [
            ("view.rulers", view.rulers),
            ("rguide.show", view.ruler_guides),
            ("view.pixel_grid", view.pixel_grid),
            ("view.dots", view.dots),
            ("view.clean", view.clean),
        ];
        for (id, on) in on {
            m.command_row(desk, id, &Row { current: on, ..Row::default() });
        }
    });
    menu::show(ui.ctx(), key_menu(), |m| {
        for value in ["position", "scale", "rotation", "opacity"] {
            let (id, name) = (format!("key.{value}"), format!("param.{value}"));
            let row = Row { words: app_labels::text(&name), grey: desk.why_not(&id).is_some(), ..Row::default() };
            if m.row(&row) == Pointed::Chosen {
                desk.run(&id);
            }
        }
    });
}

/// What the commands ask of the menus. `false` = it is for somebody else.
pub fn asked(ui: &Ui, request: ViewRequest, body: app_ui_kit::Rect) -> bool {
    if request != ViewRequest::OpenKeyMenu {
        return false;
    }
    let pointer = ui.ctx().pointer_latest_pos().filter(|p| body.contains(*p));
    open_key_menu(ui, pointer.unwrap_or(body.center()));
    true
}
