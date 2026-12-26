//! The film as the camera sees it, small in a corner, while he looks at space from outside. He drags it to another corner,
//! and makes it larger by the corner that points into the viewer.

use crate::shell::ShownPicture;
use app_commands::{App, CameraPicture};
use app_ui_kit::cursors::{self, Along};
use app_ui_kit::grip::{Grip, grip};
use app_ui_kit::menu::{self, Row};
use app_ui_kit::paint::{checker, frame, ghost};
use app_ui_kit::{Desk, Pos2, Rect, Sense, Ui, Vec2, keys, pos2, tokens, vec2};

/// The least it is wide, in points, and the most it takes of the viewer each way.
const LEAST: f32 = 120.0;
const MOST: f32 = 0.7;
/// So wide are the buttons at the bottom left with the numbers after them.
const BUTTONS: f32 = 200.0;
/// The part of its corner that makes it larger.
const HANDLE: f32 = 14.0;

#[derive(Default)]
pub struct Film {
    hold: Option<Hold>,
    seen: Option<Seen>,
    /// In the picture before this one.
    before: Option<Seen>,
}

#[derive(Debug, Clone, Copy)]
struct Seen {
    at: Rect,
    /// Pixels on the screen for each pixel of the comp.
    zoom: f64,
}

#[derive(Debug, Clone, Copy)]
enum Hold {
    /// Where it was taken, from its middle, and where the pointer is.
    Moving(Vec2, Pos2),
    /// Where the pointer began, how wide it was then, and what was set.
    Scaling(Pos2, f32, f32),
}

/// As wide as he wants it, as far as there is room.
fn size(room: Rect, wide: f32, shape: f32) -> Vec2 {
    let most = (room.width() * MOST).min(room.height() * MOST * shape);
    let wide = (room.width() * wide).max(LEAST).min(most).round();
    vec2(wide, (wide / shape).round())
}

fn in_corner(room: Rect, set: &CameraPicture, size: Vec2) -> Rect {
    let x = if set.at_right { room.right() - size.x } else { room.left() };
    // Over the buttons at the left, when it reaches them.
    let is_over = x < room.left() + BUTTONS;
    let bottom = if is_over { room.bottom() - tokens::TILE - tokens::SPACE_2 } else { room.bottom() };
    let y = if set.at_bottom { bottom - size.y } else { room.top() };
    Rect::from_min_size(pos2(x, y).round(), size)
}

/// The corner that points into the viewer.
fn handle(rect: Rect, set: &CameraPicture) -> Pos2 {
    let x = if set.at_right { rect.left() } else { rect.right() };
    let y = if set.at_bottom { rect.top() } else { rect.bottom() };
    pos2(x, y)
}

/// The shape of the comp: how many times wider than high.
fn shape(app: &App) -> Option<(f32, f32)> {
    let [w, h] = app.comp()?.size.map(|n| n as f32);
    (w > 0.0 && h > 0.0).then_some((w, w / h))
}

impl Film {
    /// Before the panels are drawn.
    pub fn begin(&mut self) {
        self.before = self.seen.take();
    }

    /// After them. When it is no longer seen, what he was doing with it is taken back.
    pub fn end(&mut self, set: &mut CameraPicture) {
        if self.seen.is_none()
            && let Some(Hold::Scaling(.., before)) = self.hold.take()
        {
            set.wide = before;
        }
    }

    /// Where it is, when the pointer is on it.
    pub fn under_pointer(&self, ui: &Ui) -> Option<Rect> {
        let pointer = ui.ctx().pointer_latest_pos()?;
        self.before.map(|seen| seen.at).filter(|at| at.contains(pointer))
    }

    /// Pixels on the screen for each pixel of the comp. `None` = it is not seen.
    pub fn zoom(&self) -> Option<f64> {
        self.seen.map(|seen| seen.zoom)
    }

    /// `is_busy` = something goes on in the viewer, or a click has just ended it, so a press here is not for this.
    /// `true` = he has taken back what he did here, and letting go of the button is not a click.
    pub fn show(&mut self, ui: &Ui, desk: &mut Desk, room: Rect, film: Option<ShownPicture>, is_busy: bool) -> bool {
        let set = desk.app.session.view.camera_picture;
        let Some((comp_wide, shape)) = shape(&desk.app).filter(|_| set.is_on && room.is_positive()) else {
            return false;
        };
        let mut is_cancelled = false;
        let home = in_corner(room, &set, size(room, set.wide, shape));
        let id = ui.scope_id().with("film");
        let sense = if is_busy { Sense::click() } else { Sense::click_and_drag() };
        let whole = ui.interact(home, id, sense);
        let corner = handle(home, &set);
        let reach = Rect::from_center_size(corner, Vec2::splat(2.0 * HANDLE)).intersect(home.expand(HANDLE / 2.0));
        let edge = ui.interact(reach, id.with("handle"), sense);
        if !is_busy {
            let grips = [grip(&edge), grip(&whole)];
            self.scale(desk, room, shape, grips[0], home);
            self.carry(desk, room, grips[1], home);
            is_cancelled = grips.contains(&Grip::Cancelled);
            if edge.hovered() || matches!(self.hold, Some(Hold::Scaling(..))) {
                cursors::scale(ui.ctx(), if set.at_right == set.at_bottom { Along::Falling } else { Along::Rising });
            }
            if whole.double_clicked() {
                desk.app.look_through_camera();
            } else if whole.clicked() {
                desk.app.pick_filming_camera(keys::adds_to_pick(ui.ctx()));
            }
            if let Some(at) = keys::menu_wanted(&whole) {
                menu::open(ui.ctx(), id, at, tokens::MENU_MIN_WIDTH);
            }
        }
        menu::show(ui.ctx(), id, |m| {
            m.command_row(desk, "view.camera_picture", &Row { current: true, ..Row::default() });
        });
        // As he has just made it.
        let set = desk.app.session.view.camera_picture;
        let home = in_corner(room, &set, size(room, set.wide, shape));
        let mut at = home;
        if let Some(Hold::Moving(by, pointer)) = self.hold {
            at = Rect::from_center_size(pointer - by, home.size());
            ghost(ui.painter(), in_corner(room, &nearest(set, room, at.center()), home.size()));
        }
        let zoom = f64::from(at.width() * ui.ctx().pixels_per_point() / comp_wide);
        self.seen = Some(Seen { at, zoom });
        checker(ui.painter(), at);
        if let Some(film) = film {
            let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(film.texture, at, all, tokens::AS_IT_IS);
        }
        let camera = desk.app.filming_camera();
        let is_picked = camera.is_some_and(|c| desk.app.session.picked.contains(&c));
        let color = if is_picked { tokens::accent() } else { tokens::BORDER_CONTROL };
        frame(ui.painter(), at, tokens::SQUARE, color);
        is_cancelled
    }

    fn carry(&mut self, desk: &mut Desk, room: Rect, grip: Grip, home: Rect) {
        match (grip, self.hold) {
            (Grip::Pressed(at), _) => self.hold = Some(Hold::Moving(at - home.center(), at)),
            (Grip::Moved(at), Some(Hold::Moving(by, _))) => self.hold = Some(Hold::Moving(by, at)),
            (Grip::LetGo, Some(Hold::Moving(by, at))) => {
                let set = &mut desk.app.session.view.camera_picture;
                *set = nearest(*set, room, at - by);
                self.hold = None;
            }
            (Grip::Cancelled, Some(Hold::Moving(..))) => self.hold = None,
            _ => {}
        }
    }

    fn scale(&mut self, desk: &mut Desk, room: Rect, shape: f32, grip: Grip, home: Rect) {
        let set = &mut desk.app.session.view.camera_picture;
        match (grip, self.hold) {
            (Grip::Pressed(at), _) => self.hold = Some(Hold::Scaling(at, home.width(), set.wide)),
            (Grip::Moved(at), Some(Hold::Scaling(from, wide, _))) => {
                let by = at - from;
                let x = if set.at_right { -by.x } else { by.x };
                let y = if set.at_bottom { -by.y } else { by.y };
                // As far as the pointer has gone along the line between its corners.
                let wider = (x * shape + y) * shape / (shape * shape + 1.0);
                set.wide = size(room, (wide + wider) / room.width(), shape).x / room.width();
            }
            (Grip::LetGo, Some(Hold::Scaling(..))) => self.hold = None,
            (Grip::Cancelled, Some(Hold::Scaling(.., before))) => {
                set.wide = before;
                self.hold = None;
            }
            _ => {}
        }
    }
}

/// In the corner that is nearest to its middle.
fn nearest(set: CameraPicture, room: Rect, middle: Pos2) -> CameraPicture {
    CameraPicture { at_right: middle.x > room.center().x, at_bottom: middle.y > room.center().y, ..set }
}
