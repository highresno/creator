//! What is the same of a cutout wherever it is seen: how far it is, in words, and its padlock.

use app_commands::{CutoutStage, CutoutState};
use app_labels::text as label;
use app_project::ItemId;
use app_ui_kit::buttons::{Button, tip};
use app_ui_kit::{Desk, Rect, Ui, tokens};

/// On the row of an effect that is a cutout to him. `false` = it is another effect, and nothing is there.
pub(crate) fn padlock(ui: &Ui, desk: &mut Desk, effect: ItemId, rect: Rect) -> bool {
    let project = desk.app.store.project();
    let Some(cutout) = project.item(effect).and_then(|e| project.cutout_of(e)).map(|i| i.id) else { return false };
    let locked = desk.app.is_cutout_locked(cutout);
    let (sign, color) = if locked { ("locked", tokens::accent()) } else { ("unlocked", tokens::TEXT_MUTED) };
    let words = label(if locked { "cutout.unlock" } else { "cutout.lock" });
    let button = Button::new(sign).icon_size(tokens::ICON_SMALL).color(color);
    if tip(button.show(ui, ui.scope_id().with(("padlock", effect)), rect), words, None).clicked() {
        let done = desk.app.switch_cutout_lock(effect);
        desk.check(done);
    }
    true
}

/// The words, how much of it is done, and whether something is wrong.
pub(crate) fn words(state: &CutoutState) -> (String, Option<f32>, bool) {
    match state {
        CutoutState::Ready => (label("cutout.ready").to_owned(), None, false),
        CutoutState::Failed(why) => (label(why.code()).to_owned(), None, true),
        CutoutState::Working { stage, done, all } => {
            let part = *done as f32 / (*all).max(1) as f32;
            let count = format!("{done} / {all}");
            let before = match stage {
                CutoutStage::Making => return (count, Some(part), false),
                CutoutStage::Fetching(percent) => {
                    let words = format!("{} \u{b7} {percent}%", label("cutout.fetching"));
                    return (words, Some(f32::from(*percent) / 100.0), false);
                }
                CutoutStage::Waiting => label("cutout.waiting"),
                CutoutStage::Loading => label("cutout.loading"),
            };
            (format!("{before} \u{b7} {count}"), Some(part), false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_sees_how_far_it_is() {
        let working = |stage, done| words(&CutoutState::Working { stage, done, all: 120 });
        assert_eq!(working(CutoutStage::Making, 30), ("30 / 120".to_owned(), Some(0.25), false));
        let (told, part, is_wrong) = working(CutoutStage::Fetching(40), 0);
        assert!(told.contains("40%") && part == Some(0.4) && !is_wrong);
        assert!(working(CutoutStage::Loading, 3).0.contains("3 / 120"));
        assert_eq!(words(&CutoutState::Ready).1, None);
    }
}
