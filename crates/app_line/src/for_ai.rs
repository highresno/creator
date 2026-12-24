//! What the app and the bridge for an AI both must know: which files lie in the folder they share, and what is said.

use crate::{receive, send};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io;
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Goes up when an older bridge would not understand what is said.
pub const VERSION: u32 = 1;

/// Where the app is, while it runs and an AI may work in it.
const SIGN: &str = "line.json";
/// What the bridge must know when the app is closed.
const ABOUT: &str = "about.json";

pub fn sign_in(folder: &Path) -> PathBuf {
    folder.join(SIGN)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct About {
    /// To start when the app is closed.
    pub program: PathBuf,
    /// He lets an AI work in the app.
    pub is_on: bool,
    /// What the app is called on screen.
    pub name: String,
    /// The tools as MCP describes them.
    pub tools: Vec<Value>,
    /// How to use them.
    pub instructions: String,
}

impl About {
    pub fn read(folder: &Path) -> io::Result<Self> {
        Ok(serde_json::from_slice(&std::fs::read(folder.join(ABOUT))?)?)
    }

    /// Whole or not at all: a bridge may be reading it.
    pub fn write(&self, folder: &Path) -> io::Result<()> {
        std::fs::create_dir_all(folder)?;
        let half = folder.join(format!("{ABOUT}.{}", std::process::id()));
        std::fs::write(&half, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(half, folder.join(ABOUT))
    }
}

/// One use of a tool. Each has a call of its own, so nothing has to be put right when the app was closed in between.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ask {
    pub version: u32,
    pub token: String,
    pub tool: String,
    pub args: Value,
}

/// The answer, in the form MCP gives it to the AI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub content: Vec<Value>,
    pub is_error: bool,
}

impl Answer {
    pub fn text(words: impl Into<String>) -> Self {
        Self { content: vec![serde_json::json!({ "type": "text", "text": words.into() })], is_error: false }
    }

    /// It did not go, and why, in words the AI can act on.
    pub fn error(why: impl Into<String>) -> Self {
        Self { is_error: true, ..Self::text(why) }
    }
}

#[derive(Deserialize)]
struct Sign {
    port: u16,
    token: String,
}

/// Calls the app that runs. An error = there is none.
pub fn call(folder: &Path, tool: &str, args: Value) -> io::Result<TcpStream> {
    let sign: Sign = serde_json::from_slice(&std::fs::read(folder.join(SIGN))?)?;
    let mut line = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, sign.port).into(), Duration::from_secs(2))?;
    line.set_nodelay(true)?;
    send(&mut line, &Ask { version: VERSION, token: sign.token, tool: tool.to_owned(), args })?;
    Ok(line)
}

pub fn answer(line: &mut TcpStream) -> io::Result<Answer> {
    receive(line)
}

/// What a caller asks for, when it knows the word.
pub fn hear(word: &str, caller: &mut TcpStream) -> io::Result<Ask> {
    caller.set_nodelay(true)?;
    caller.set_read_timeout(Some(Duration::from_secs(5)))?;
    let ask: Ask = receive(caller)?;
    if ask.token != word {
        return Err(io::Error::other("a wrong word"));
    }
    if ask.version != VERSION {
        send(caller, &Answer::error("The bridge is of another version than the app. Connect again in Settings."))?;
        return Err(io::Error::other("another version"));
    }
    Ok(ask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Door;

    fn door(folder: &Path) -> Door {
        let answer = |word: &str, mut caller: TcpStream| {
            let ask = hear(word, &mut caller)?;
            send(&mut caller, &Answer::text(ask.tool))
        };
        Door::open("a test", Some(sign_in(folder)), answer).unwrap()
    }

    #[test]
    fn one_who_knows_the_word_is_answered_and_others_are_not() {
        let folder = tempfile::tempdir().unwrap();
        assert!(call(folder.path(), "look", Value::Null).is_err(), "nobody is there");
        let open = door(folder.path());
        let mut line = call(folder.path(), "look", Value::Null).unwrap();
        assert_eq!(answer(&mut line).unwrap(), Answer::text("look"));
        let sign = std::fs::read_to_string(sign_in(folder.path())).unwrap();
        let mut wrong: Value = serde_json::from_str(&sign).unwrap();
        wrong["token"] = "guess".into();
        std::fs::write(sign_in(folder.path()), wrong.to_string()).unwrap();
        let mut line = call(folder.path(), "look", Value::Null).unwrap();
        assert!(answer(&mut line).is_err());
        drop(open);
        assert!(!sign_in(folder.path()).exists());
    }
}
