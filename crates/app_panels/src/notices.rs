//! Short messages at the top: something he did not ask for but should know. They go away by themselves or with a click.

use app_commands::Notice;
use app_ui_kit::{Area, Desk, Id, Order, Ui, landing, pos2, tokens};

/// In seconds.
const STAYS: f64 = 5.0;
/// More than this at once is only noise; the log has them all.
const MOST: usize = 4;

#[derive(Default)]
pub struct Notices {
    shown: Vec<(Notice, f64)>,
}

impl Notices {
    pub fn show(&mut self, ui: &Ui, desk: &mut Desk) {
        let (ctx, now) = (ui.ctx(), ui.input(|i| i.time));
        for notice in std::mem::take(&mut desk.app.notices) {
            self.shown.retain(|(old, _)| *old != notice);
            self.shown.push((notice, now));
        }
        self.shown.retain(|(_, since)| now - since < STAYS);
        let too_many = self.shown.len().saturating_sub(MOST);
        self.shown.drain(..too_many);
        let Some((_, first)) = self.shown.first() else { return };
        ctx.request_repaint_after_secs((first + STAYS - now).max(0.0) as f32);
        let screen = ctx.content_rect();
        let mut top = screen.top() + tokens::TOP_BAR + tokens::SPACE_3;
        let mut read = None;
        for (n, (notice, _)) in self.shown.iter().enumerate() {
            let area = Area::new(Id::unique(("notice", n))).order(Order::Foreground);
            let rect = area.fixed_pos(pos2(screen.center().x, top)).show(ctx, |ui| {
                let response = landing::message(ui, screen.center().x, top, &words(notice));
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

fn words(notice: &Notice) -> String {
    let text = app_labels::text(notice.label);
    if notice.about.is_empty() { text.to_owned() } else { format!("{}: {text}", notice.about) }
}
