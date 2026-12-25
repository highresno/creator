//! Short messages at the top: something he did not ask for but should know. They go away by themselves or with a click.

use app_commands::Notice;
use app_ui_kit::{Area, Desk, Id, Order, Ui, landing, pos2, tokens};

/// In seconds.
const STAYS: f64 = 5.0;
/// What he did himself is soon read.
const STAYS_OWN: f64 = 1.8;
/// Time to reach the button.
const STAYS_UNDO: f64 = 4.2;
/// More than this at once is only noise; the log has them all.
const MOST: usize = 4;

#[derive(Default)]
pub struct Notices {
    shown: Vec<Shown>,
}

struct Shown {
    notice: Notice,
    since: f64,
    /// The project as it was then.
    revision: u64,
}

impl Shown {
    fn end(&self) -> f64 {
        let stays = match self.notice {
            Notice { undo: Some(_), .. } => STAYS_UNDO,
            Notice { is_own: true, .. } => STAYS_OWN,
            _ => STAYS,
        };
        self.since + stays
    }

    /// The button takes back the last thing he did, so it must still be what the words say.
    fn is_true(&self, revision: u64) -> bool {
        self.notice.undo != Some("edit.undo") || self.revision == revision
    }
}

impl Notices {
    /// What he can read now.
    pub fn texts(&self) -> Vec<String> {
        self.shown.iter().map(|shown| shown.notice.text()).collect()
    }

    pub fn show(&mut self, ui: &Ui, desk: &mut Desk) {
        let (ctx, now) = (ui.ctx(), ui.input(|i| i.time));
        let revision = desk.app.store.revision();
        for notice in std::mem::take(&mut desk.app.notices) {
            self.shown.retain(|Shown { notice: old, .. }| *old != notice && !(old.is_own && notice.is_own));
            self.shown.push(Shown { notice, since: now, revision });
        }
        self.shown.retain(|shown| now < shown.end() && shown.is_true(revision));
        let too_many = self.shown.len().saturating_sub(MOST);
        self.shown.drain(..too_many);
        if let Some(next) = self.shown.iter().map(Shown::end).min_by(f64::total_cmp) {
            ctx.request_repaint_after_secs((next - now) as f32);
        }
        let screen = ctx.content_rect();
        let mut top = screen.top() + tokens::TOP_BAR + tokens::SPACE_3;
        // They stay for as long as they are true, and are no buttons.
        let ai_works = desk.app.ai_works_on.as_ref().map(|name| Notice::new("message.ai_works_on", &**name));
        for (n, notice) in desk.app.warning.map(|w| Notice::new(w, "")).into_iter().chain(ai_works).enumerate() {
            let area = Area::new(Id::unique(("standing", n))).order(Order::Foreground).interactable(false);
            let line = area.fixed_pos(pos2(screen.center().x, top));
            let line = line.show(ctx, |ui| landing::message(ui, screen.center().x, top, (&notice.text(), None)).0);
            top = line.inner.bottom() + tokens::SPACE_1;
        }
        let mut read = None;
        for (n, Shown { notice, .. }) in self.shown.iter().enumerate() {
            let area = Area::new(Id::unique(("notice", n))).order(Order::Foreground);
            let rect = area.fixed_pos(pos2(screen.center().x, top)).show(ctx, |ui| {
                let button = notice.undo.map(|_| app_labels::text("command.edit.undo"));
                let (rect, pressed) = landing::message(ui, screen.center().x, top, (&notice.text(), button));
                if let Some(on_button) = pressed {
                    read = Some((n, notice.undo.filter(|_| on_button)));
                }
                rect
            });
            top = rect.inner.bottom() + tokens::SPACE_1;
        }
        if let Some((n, undo)) = read {
            self.shown.remove(n);
            if let Some(command) = undo {
                desk.run(command);
            }
        }
    }
}
