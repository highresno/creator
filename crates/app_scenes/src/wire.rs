//! What is said between the app and the 3D program: JSON with its length in front. The other half is `addon/wire.py`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, Read, Write};
use std::path::PathBuf;

/// Goes up when something here changes in a way an older add-on does not understand.
pub(crate) const VERSION: u32 = 1;
const LONGEST: u32 = 256 << 20;

/// From the 3D program.
#[derive(Debug, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
pub(crate) enum Said {
    Hello {
        version: u32,
        token: String,
        role: Role,
        program: String,
        /// Where the program is on the disk. Only from the one he works in.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    Done {
        id: u64,
        answer: Value,
    },
    Failed {
        id: u64,
        code: String,
        about: String,
    },
    /// Not saved, but there is a copy with the name of the state in the folder it was told.
    Changed {
        file: PathBuf,
        state: String,
    },
    /// What is on the disk is what he sees. `state` = the copy that is the same.
    Saved {
        file: PathBuf,
        state: Option<String>,
    },
    /// He opened another file there.
    Left {
        file: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    /// The one without a window that makes the pictures.
    Maker,
    /// One he works in.
    Open,
}

/// To the 3D program he works in.
#[derive(Debug, Serialize)]
#[serde(tag = "say", rename_all = "snake_case")]
pub(crate) enum Tell<'a> {
    Watch { copies: &'a str, files: Vec<String> },
}

pub(crate) fn send(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let data = serde_json::to_vec(message)?;
    let length = u32::try_from(data.len()).map_err(|_| io::Error::other("too long"))?;
    let mut whole = length.to_le_bytes().to_vec();
    whole.extend(data);
    to.write_all(&whole)
}

/// Waits for the next message. An error when the other side is gone or says something that is not one.
pub(crate) fn receive(from: &mut impl Read) -> io::Result<Said> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length);
    if length > LONGEST {
        return Err(io::Error::other("too long"));
    }
    let mut data = Vec::new();
    from.take(u64::from(length)).read_to_end(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}
