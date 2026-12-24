use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// What something is called. Words the app made up are never saved: only what they stand for is, so a new display
/// name shows up in old projects too. `app_labels::name` turns this into text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Name {
    /// It came with a name of its own: a file, a font.
    Own(String),
    /// He wrote it himself. Made in one place only: `Name::renamed`. The name it had first is kept, so it can come back.
    Renamed { text: String, first: Box<Self> },
    /// "Solid 2": `kind` is a code name.
    Numbered { kind: Arc<str>, number: u32 },
    /// A word from the label table, by its code name: an input called what the value it came from is called.
    Word(Arc<str>),
    /// Follows what it shows: the file, the comp, the text.
    Source,
}

impl Name {
    /// Text that comes from him: typed, or the name of one of his files. Never a word from the app.
    pub fn own(text: &str) -> Self {
        Self::Own(text.to_owned())
    }

    /// The name it had before he gave it one of his own.
    pub fn first(&self) -> &Self {
        match self {
            Self::Renamed { first, .. } => first,
            other => other,
        }
    }

    pub fn is_renamed(&self) -> bool {
        matches!(self, Self::Renamed { .. })
    }

    /// He typed this. Nothing typed = the name it had first.
    #[must_use]
    pub fn renamed(&self, typed: &str) -> Self {
        let first = self.first().clone();
        match typed.trim() {
            "" => first,
            text => Self::Renamed { text: text.to_owned(), first: Box::new(first) },
        }
    }

    /// The rule for every numbered name: the lowest number that is not taken.
    pub fn next<'a>(kind: &str, taken: impl Iterator<Item = &'a Self>) -> Self {
        let number_of = |n: &Self| match n {
            Self::Numbered { kind: k, number } if **k == *kind => Some(*number),
            _ => None,
        };
        let used: BTreeSet<u32> = taken.filter_map(number_of).collect();
        let number = (1..).find(|n| !used.contains(n)).unwrap_or(u32::MAX);
        Self::Numbered { kind: kind.into(), number }
    }
}
