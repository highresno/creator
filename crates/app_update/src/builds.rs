//! What there is to fetch. `.github/workflows/windows.yml` writes the description beside every build.

use serde::{Deserialize, Serialize};

/// The branch a build comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Stable,
    #[default]
    Experimental,
}

impl Channel {
    pub const ALL: [Self; 2] = [Self::Stable, Self::Experimental];

    pub fn code(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Experimental => "experimental",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == code)
    }
}

/// One change, in the words of its commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub commit: String,
    pub words: String,
    /// Seconds since 1970.
    pub made: u64,
}

/// The newest build of a channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub commit: String,
    /// The name of the program beside the description.
    pub file: String,
    pub bytes: u64,
    /// In hexadecimal.
    pub sha256: String,
    /// The changes in it, the newest first. Not all there ever were.
    pub notes: Vec<Note>,
}

impl Build {
    /// Read from the net: only a plain name of a file is taken.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let build: Self = serde_json::from_str(text).ok()?;
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        (plain(&build.file) && plain(&build.commit) && !build.file.starts_with('.')).then_some(build)
    }

    /// What is new in it for someone who has `commit`.
    pub fn since(&self, commit: &str) -> &[Note] {
        let old = self.notes.iter().position(|n| n.commit == commit).unwrap_or(self.notes.len());
        &self.notes[..old]
    }
}

/// The channel and commit this program was built from. `None` when it was not built to be handed out.
pub fn own_build() -> Option<(Channel, &'static str)> {
    Some((Channel::from_code(option_env!("APP_CHANNEL")?)?, option_env!("APP_COMMIT")?))
}

/// The name of a quick build: one that a thread puts on his PC before the tests have run (`cargo xtask quick <name>`).
/// It lies beside the app, works on a copy of his project, and never updates itself.
pub fn quick_build() -> Option<&'static str> {
    option_env!("APP_QUICK")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(file: &str) -> String {
        let note = |c: &str| Note { commit: c.into(), words: format!("change {c}"), made: 1 };
        let notes = ["c3", "c2", "c1"].map(note).to_vec();
        let build = Build { commit: "c3".into(), file: file.into(), bytes: 1, sha256: String::new(), notes };
        serde_json::to_string(&build).unwrap()
    }

    #[test]
    fn only_what_is_new_is_told() {
        let build = Build::read(&build("video_app-c3.exe")).unwrap();
        assert_eq!(build.since("c1").len(), 2);
        assert!(build.since("c3").is_empty());
        assert_eq!(build.since("long ago").len(), 3);
    }

    #[test]
    fn a_name_that_leads_somewhere_else_is_refused() {
        for bad in ["../evil.exe", "C:\\evil.exe", "a/b", "", "..", "-o x"] {
            assert!(Build::read(&build(bad)).is_none(), "{bad}");
        }
        assert!(Build::read("<html>").is_none());
    }
}
