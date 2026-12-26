//! The points of a camera track over the film, and the menu of what is done with them.

use super::overlay::Overlay;
use app_commands::{App, POOR, RoomDot};
use app_ui_kit::menu::{self, Row};
use app_ui_kit::{Desk, Id, Pos2, Stroke, Ui, Vec2, tokens};

/// Half as wide as a point far away is, and one close by.
const SMALL: f32 = 1.5;
const LARGE: f32 = 4.0;
/// The ring around one that is on the floor.
const RING: f32 = 3.0;

const MENU: &[&str] = &[
    "survey.put_empty",
    "survey.put_solid",
    "survey.put_text",
    "",
    "survey.floor",
    "survey.distance",
    "",
    "survey.camera",
    "survey.solve",
    "",
    "survey.restore_points",
    "survey.delete_points",
];

pub fn open_menu(ui: &Ui, at: Pos2) {
    menu::open(ui.ctx(), menu_id(), at, tokens::MENU_MIN_WIDTH);
}

fn menu_id() -> Id {
    Id::unique("viewer_room_menu")
}

pub fn show_menu(ui: &Ui, desk: &mut Desk) {
    menu::show(ui.ctx(), menu_id(), |menu| {
        for row in MENU {
            match *row {
                "" => menu.line(),
                row => menu.command_row(desk, row, &Row { danger: row == "survey.delete_points", ..Row::default() }),
            }
        }
    });
}

impl Overlay<'_> {
    pub fn room(&self, app: &App) {
        let mut dots = app.room_dots();
        // What he has picked lies over the others.
        dots.sort_by_key(|dot| dot.is_picked);
        let ends: Vec<_> = dots.iter().filter(|dot| dot.is_measured).map(|dot| self.stage.to_screen(dot.at)).collect();
        if let [a, b] = ends.as_slice() {
            self.painter.line_segment([*a, *b], Stroke::new(tokens::HAIRLINE + 2.0, tokens::HALO));
            self.painter.line_segment([*a, *b], Stroke::new(tokens::HAIRLINE, tokens::TEXT));
        }
        dots.iter().for_each(|dot| self.dot(dot));
    }

    fn dot(&self, dot: &RoomDot) {
        let at = self.stage.to_screen(dot.at);
        if !self.stage.open.contains(at) {
            return;
        }
        let color = match dot {
            _ if dot.is_picked => tokens::accent(),
            _ if dot.error > POOR => tokens::DANGER,
            _ => tokens::TEXT,
        };
        let size = SMALL + (LARGE - SMALL) * dot.near;
        if dot.is_own {
            // His own are crosses, so he sees exactly where.
            for along in [Vec2::X, Vec2::Y].map(|v| v * LARGE * 2.0) {
                self.painter.line_segment([at - along, at + along], Stroke::new(tokens::HAIRLINE + 2.0, tokens::HALO));
                self.painter.line_segment([at - along, at + along], Stroke::new(tokens::HAIRLINE, color));
            }
        } else {
            self.painter.circle_filled(at, size + tokens::HAIRLINE, tokens::HALO);
            self.painter.circle_filled(at, size, color);
        }
        if dot.is_floor || dot.is_picked {
            self.painter.circle_stroke(at, size + RING, Stroke::new(tokens::HAIRLINE, color));
        }
    }
}
