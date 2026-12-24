//! Clips on tracks, over time.

mod ruler;
mod tracks;
mod view;

use app_project::{Comp, LayerId};
use app_time::Frame;
use app_ui_kit::buttons::tip_of_command;
use app_ui_kit::paint::{standing_line, text};
use app_ui_kit::panel::{inside, small_button};
use app_ui_kit::pointer::{Moved, moved};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Desk, Rect, Sense, Ui, pos2, vec2};
use view::View;

#[derive(Default)]
pub struct Timeline {
    view: View,
    /// He has moved it himself: it no longer follows the size of the panel.
    moved: bool,
    /// The clips being moved and how far the pointer has come, in pixels.
    carried: Option<(Vec<LayerId>, f32)>,
}

impl Timeline {
    pub fn fit(&mut self) {
        self.moved = false;
    }

    pub fn head(&mut self, ui: &Ui, desk: &mut Desk, head: Rect) {
        let facts = range_facts(desk.app.comp().map(AsRef::as_ref));
        let mut right = head.right() - 8.0;
        for (i, (label, number)) in facts.iter().enumerate().rev() {
            let rect = Rect::from_min_size(
                pos2(right - 92.0, small_button(head, 0.0).top()),
                vec2(92.0, tokens::CONTROL_SMALL),
            );
            let corners = match i {
                0 => tokens::LEFT_END,
                2 => tokens::RIGHT_END,
                _ => tokens::SQUARE,
            };
            ui.painter().rect_filled(rect, corners, tokens::surface_raised());
            let (left, end) = (rect.left_center() + vec2(8.0, -1.0), rect.right_center() - vec2(8.0, 0.0));
            text(ui.painter(), left, Align2::LEFT_CENTER, label, Type::Label, tokens::TEXT_MUTED);
            text(ui.painter(), end, Align2::RIGHT_CENTER, number, Type::Number, tokens::TEXT);
            right = rect.left() - 2.0;
        }
        self.auto_key(ui, desk, small_button(head, right - 30.0));
    }

    /// Red when on: every change makes a key.
    fn auto_key(&self, ui: &Ui, desk: &mut Desk, rect: Rect) {
        let on = desk.app.session.auto_key;
        let response = ui.interact(rect, ui.scope_id().with("auto_key"), Sense::click());
        let ground = match (on, response.hovered()) {
            (true, _) => Some(tokens::faded(tokens::RECORD, 0.16)),
            (_, true) => Some(tokens::surface_raised()),
            _ => None,
        };
        if let Some(ground) = ground {
            ui.painter().rect_filled(rect, tokens::RADIUS, ground);
        }
        let color = if on { tokens::RECORD } else { tokens::TEXT_MUTED };
        if on {
            ui.painter().circle_filled(rect.center(), 5.5, color);
        } else {
            ui.painter().circle_stroke(rect.center(), 4.75, app_ui_kit::Stroke::new(1.5, color));
        }
        if tip_of_command(desk, response, "time.auto_key").clicked() {
            desk.run("time.auto_key");
        }
    }

    pub fn body(&mut self, ui: &mut Ui, desk: &mut Desk, body: Rect) {
        ui.painter().rect_filled(body, tokens::SQUARE, tokens::bg());
        let Some(comp) = desk.app.comp().cloned() else { return };
        let (top, rows) = body.split_top_bottom_at_y(body.top() + tokens::CONTROL);
        let edge = body.left() + tokens::NAMES_WIDTH;
        let (clock, ruler) = top.split_left_right_at_x(edge);
        let (names, clips) = rows.split_left_right_at_x(edge);
        self.navigate(ui, desk, &comp, clips.union(ruler));
        let room = [clips.width(), clips.height()];
        if self.moved {
            let row = view::row_height(&comp, self.view.scale, room);
            // The lowest track stays where it is.
            self.view.row = row;
        } else {
            self.view.fit(&comp, room);
        }
        inside(ui, names, "names", |ui| tracks::names(ui, desk, &comp, &self.view, names));
        inside(ui, clips, "clips", |ui| self.clips(ui, desk, &comp, clips));
        inside(ui, top, "ruler", |ui| {
            ruler::clock(ui, desk, &comp, clock);
            ruler::show(ui, desk, &comp, &self.view, ruler);
        });
        standing_line(ui.painter(), names.right() - tokens::HAIRLINE, rows.top(), rows.bottom(), tokens::border());
        let seen = ruler.union(clips);
        inside(ui, seen, "lines", |ui| lines(ui, desk, &self.view, seen));
    }

    fn navigate(&mut self, ui: &Ui, desk: &mut Desk, comp: &Comp, place: Rect) {
        match moved(ui, place) {
            Some(Moved::Zoom(times, at)) => {
                let before = self.view.row;
                self.view.zoom(times, at.x - place.left());
                self.view.row =
                    view::row_height(comp, self.view.scale, [place.width(), place.height() - tokens::CONTROL]);
                // What is under the pointer stays there, also up and down.
                let y = at.y - place.top() - tokens::CONTROL;
                self.view.base = y + (self.view.base - y) * self.view.row / before;
                self.moved = true;
            }
            Some(Moved::Pan(by)) => {
                self.view.first -= f64::from(by.x) / self.view.scale;
                self.view.base += by.y;
                self.moved = true;
            }
            Some(Moved::Time(frames)) => crate::viewer::step_time(desk, frames),
            None => {}
        }
    }
}

/// The line at 0 seconds and the playhead.
fn lines(ui: &Ui, desk: &Desk, view: &View, seen: Rect) {
    let x = |frame: Frame| seen.left() + view.x(frame.0 as f64).round();
    let zero = x(Frame(0));
    let mut y = seen.top();
    while y < seen.bottom() && seen.x_range().contains(zero) {
        standing_line(ui.painter(), zero, y, (y + 4.0).min(seen.bottom()), tokens::ZERO_LINE);
        y += 8.0;
    }
    let playhead = x(desk.app.session.frame);
    standing_line(ui.painter(), playhead, seen.top(), seen.bottom(), tokens::ACCENT);
}

/// Start and End as he counts them: End is the last frame that is there.
fn range_facts(comp: Option<&Comp>) -> [(&'static str, String); 3] {
    let numbers = comp.map_or([0, 0, 0], |c| {
        let (start, end) = (c.range.start.0, c.range.end.0);
        [start, end - 1, end - start]
    });
    let labels = ["time.start", "time.end", "time.length"].map(app_labels::text);
    let [a, b, c] = numbers.map(|n| n.to_string());
    let [x, y, z] = labels;
    [(x, a), (y, b), (z, c)]
}
