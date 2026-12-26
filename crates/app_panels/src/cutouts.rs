//! How far a cutout is, in words: the same in Properties and over the picture.

use app_commands::{CutoutStage, CutoutState};
use app_labels::text as label;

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
