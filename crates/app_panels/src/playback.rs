//! Moves the playhead with the clock while it plays, and starts again at the end.

use app_time::Frame;
use app_ui_kit::{Desk, Ui};

#[derive(Default)]
pub struct Playback {
    /// The clock and the frame when it began, and the frame it has come to.
    began: Option<(f64, Frame, Frame)>,
}

impl Playback {
    pub fn run(&mut self, ui: &Ui, desk: &mut Desk) {
        let Some(comp) = desk.app.comp().filter(|_| desk.app.session.playing) else {
            desk.app.session.playing = false;
            self.began = None;
            return;
        };
        let (range, fps, now) = (comp.range, comp.fps, ui.input(|i| i.time));
        ui.ctx().request_repaint();
        // He moved the playhead while it played: go on from there.
        let going = self.began.filter(|(_, _, at)| *at == desk.app.session.frame);
        let (clock, first, _) = going.unwrap_or_else(|| {
            let at = desk.app.session.frame;
            (now, if range.contains(at) { at } else { range.start }, at)
        });
        let length = (range.end - range.start).0.max(1);
        let gone = (first - range.start) + fps.frame_at((now - clock).max(0.0));
        let at = range.start + Frame(gone.0.rem_euclid(length));
        desk.app.go_to(at);
        self.began = Some((clock, first, desk.app.session.frame));
    }
}
