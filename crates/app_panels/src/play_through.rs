//! A picture of something with time in it, large in the details of a panel: he goes through it with the pointer, or
//! plays it.

use crate::beside::room;
use app_time::{Fps, Frame, format_timecode};
use app_ui_kit::buttons::Button;
use app_ui_kit::tokens::Type;
use app_ui_kit::{Align2, Rect, Sense, Ui, paint, pos2, tokens, vec2};

#[derive(Default)]
pub struct PlayThrough {
    /// How far through it he is, 0 to 1.
    along: f32,
    playing: bool,
}

impl PlayThrough {
    /// `time` = how many seconds, and its rate. `None` = it stands still. `draw` is told how far along it is.
    pub fn show(&mut self, ui: &mut Ui, time: Option<(f64, Fps)>, draw: impl FnOnce(&Ui, Rect, Option<f32>)) {
        let wide = ui.available_width() - 2.0 * tokens::SPACE_2;
        let height = (wide * 9.0 / 16.0).round();
        let whole = room(ui, tokens::SPACE_2 + height);
        let picture = Rect::from_min_size(whole.min + vec2(tokens::SPACE_2, tokens::SPACE_2), vec2(wide, height));
        let over = ui.interact(picture, ui.scope_id().with("preview"), Sense::click_and_drag());
        let pointer = over.interact_pointer_pos().or(over.hover_pos()).filter(|_| time.is_some() && !self.playing);
        if let Some(at) = pointer {
            self.along = ((at.x - picture.left()) / picture.width()).clamp(0.0, 1.0);
        }
        if let Some((seconds, _)) = time.filter(|_| self.playing) {
            let far = ui.input(|i| i.stable_dt) / seconds as f32;
            self.along = if self.along + far >= 1.0 { 0.0 } else { self.along + far };
            ui.ctx().request_repaint();
        }
        let shown = time.is_some() && (self.playing || self.along > 0.0);
        draw(ui, picture, shown.then_some(self.along));
        paint::frame(ui.painter(), picture, tokens::RADIUS, tokens::border());
        let Some((seconds, fps)) = time else { return };
        let bar = room(ui, tokens::CONTROL).shrink2(vec2(tokens::SPACE_2, 0.0));
        let small = vec2(tokens::CONTROL_SMALL, tokens::CONTROL_SMALL);
        let play = Align2::LEFT_CENTER.align_size_within_rect(small, bar);
        let icon = if self.playing { "pause" } else { "play" };
        if Button::new(icon).show(ui, ui.scope_id().with("play"), play).clicked() {
            self.playing = !self.playing;
        }
        let end = fps.frame_at(seconds);
        let now = Frame((f64::from(self.along) * end.0 as f64).floor() as i64);
        let at = pos2(play.right() + tokens::SPACE_2, bar.center().y);
        paint::text(ui.painter(), at, Align2::LEFT_CENTER, format_timecode(now, fps), Type::Number, tokens::TEXT);
        let (at, words) = (bar.right_center(), format_timecode(end, fps));
        paint::text(ui.painter(), at, Align2::RIGHT_CENTER, words, Type::Number, tokens::TEXT_MUTED);
    }
}
