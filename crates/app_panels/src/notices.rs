//! Short messages at the top: something he did not ask for but should know. They go away by themselves or with a click.

use app_commands::Notice;
use app_ui_kit::{Area, Desk, Id, Order, Ui, landing, pos2, tokens};

/// In seconds.
const STAYS: f64 = 5.0;
/// What he did himself is soon read, and only the last of it is of use.
const STAYS_BRIEF: f64 = 1.8;
const BRIEF: [&str; 2] = ["message.undid", "message.redid"];
/// More than this at once is only noise; the log has them all.
const MOST: usize = 4;

#[derive(Default)]
pub struct Notices {
    shown: Vec<(Notice, f64)>,
}

fn is_brief(notice: &Notice) -> bool {
    BRIEF.contains(&notice.label)
}

fn end((notice, since): &(Notice, f64)) -> f64 {
    since + if is_brief(notice) { STAYS_BRIEF } else { STAYS }
}

impl Notices {
    /// What he can read now.
    pub fn texts(&self) -> Vec<String> {
        self.shown.iter().map(|(notice, _)| notice.text()).collect()
    }

    pub fn show(&mut self, ui: &Ui, desk: &mut Desk) {
        let (ctx, now) = (ui.ctx(), ui.input(|i| i.time));
        for notice in std::mem::take(&mut desk.app.notices) {
            self.shown.retain(|(old, _)| *old != notice && !(is_brief(old) && is_brief(&notice)));
            self.shown.push((notice, now));
        }
        self.shown.retain(|shown| now < end(shown));
        let too_many = self.shown.len().saturating_sub(MOST);
        self.shown.drain(..too_many);
        let Some(next) = self.shown.iter().map(end).min_by(f64::total_cmp) else { return };
        ctx.request_repaint_after_secs((next - now) as f32);
        let screen = ctx.content_rect();
        let mut top = screen.top() + tokens::TOP_BAR + tokens::SPACE_3;
        let mut read = None;
        for (n, (notice, _)) in self.shown.iter().enumerate() {
            let area = Area::new(Id::unique(("notice", n))).order(Order::Foreground);
            let rect = area.fixed_pos(pos2(screen.center().x, top)).show(ctx, |ui| {
                let response = landing::message(ui, screen.center().x, top, &notice.text());
                if response.clicked() {
                    read = Some(n);
                }
                response.rect
            });
            top = rect.inner.bottom() + tokens::SPACE_1;
        }
        if let Some(n) = read {
            self.shown.remove(n);
        }
    }
}
