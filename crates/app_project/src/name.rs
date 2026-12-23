use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// What a layer or comp is called. Words the app made up are never saved: only what they stand for is, so a new
/// display name shows up in old projects too. `app_labels` turns this into text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Name {
    /// He wrote it himself.
    Own(String),
    /// "Solid 2": `kind` is a code name.
    Numbered { kind: Arc<str>, number: u32 },
    /// Follows the media or comp it shows.
    Source,
}

impl Name {
    pub fn own(text: &str) -> Self {
        Self::Own(text.to_owned())
    }

    /// The rule for every numbered name: the lowest number that is not taken.
    pub fn next<'a>(kind: &str, taken: impl Iterator<Item = &'a Self>) -> Self {
        let used: BTreeSet<u32> = taken
            .filter_map(|n| {
                if let Self::Numbered { kind: k, number } = n { (**k == *kind).then_some(*number) } else { None }
            })
            .collect();
        let number = (1..).find(|n| !used.contains(n)).unwrap_or(u32::MAX);
        Self::Numbered { kind: kind.into(), number }
    }
}
