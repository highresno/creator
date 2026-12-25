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

    /// It is called this, by a file or by him. Never of words from the app.
    pub fn is_called(&self, words: &str) -> bool {
        matches!(self, Self::Own(text) | Self::Renamed { text, .. } if text == words)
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

    /// What a copy is called that stands beside these. A number of its own; one he named himself gets one behind it, and
    /// what follows a file or a text goes on doing so.
    #[must_use]
    pub fn of_copy<'a>(&self, taken: impl Iterator<Item = &'a Self>) -> Self {
        match self {
            Self::Numbered { kind, .. } => Self::next(kind, taken),
            Self::Renamed { text, first } => {
                let taken: BTreeSet<&str> = taken
                    .filter_map(|n| match n {
                        Self::Renamed { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect();
                if !taken.contains(text.as_str()) {
                    return self.clone();
                }
                let stem = text.trim_end_matches(|c: char| c.is_ascii_digit());
                let stem = if stem.ends_with(' ') { stem.trim_end() } else { text };
                let free = (2_u32..).map(|n| format!("{stem} {n}")).find(|t| !taken.contains(t.as_str()));
                Self::Renamed { text: free.unwrap_or_else(|| text.clone()), first: first.clone() }
            }
            _ => self.clone(),
        }
    }
}
