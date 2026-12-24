//! While only some layers are shown: the view of just them, a dashed frame, and the button that ends it.

use super::view::View;
use crate::corner;
use app_project::LayerId;
use app_ui_kit::buttons::{Button, tip_of_command};
use app_ui_kit::paint::solo_frame;
use app_ui_kit::{Desk, Rect, Ui};
use std::collections::BTreeSet;

/// Where he looked before, to go back to.
#[derive(Debug, Default)]
pub struct Before {
    layers: BTreeSet<LayerId>,
    view: Option<(View, bool)>,
}

pub enum Turned {
    /// Others are alone now: they are to be seen.
    On,
    Off(View, bool),
}

impl Before {
    pub fn turned(&mut self, now: &BTreeSet<LayerId>, view: View, moved: bool) -> Option<Turned> {
        if self.layers == *now {
            return None;
        }
        self.layers.clone_from(now);
        if now.is_empty() {
            return self.view.take().map(|(view, moved)| Turned::Off(view, moved));
        }
        self.view.get_or_insert((view, moved));
        Some(Turned::On)
    }
}

/// `whole` = the panel, `room` = the part the button stands in the corner of.
pub fn show(ui: &Ui, desk: &mut Desk, whole: Rect, room: Rect) {
    if !desk.app.is_solo() {
        return;
    }
    solo_frame(ui.painter(), whole);
    let words = corner::solo_words(desk.app.session.timeline.solo.layers.len());
    let (more, end) = corner::show(ui, room, &words, Some("command.layer.solo"), 1, 0);
    if tip_of_command(desk, end, "km.solo_end").clicked() {
        desk.app.solo(BTreeSet::new());
    }
    for viewer in more {
        let on = !desk.app.session.timeline.solo.only_timeline;
        let button = Button::new("command.layer.solo_viewer").on(on);
        let response = button.show(ui, ui.scope_id().with("solo_viewer"), viewer);
        if tip_of_command(desk, response, "layer.solo_viewer").clicked() {
            desk.run("layer.solo_viewer");
        }
    }
}
