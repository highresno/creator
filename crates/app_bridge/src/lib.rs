//! Between an AI and the app: MCP on the one side (JSON-RPC, one message on each line), `app_line` on the other. It knows
//! nothing about what the tools do: the app says which there are and answers each use of them. So it hardly ever has to
//! be changed, though the AI keeps its own copy of it.
//!
//! Both ways of MCP are understood: the one from 2026-07-28 where each message stands alone, and the one before it that
//! begins with `initialize`.

mod reach;

pub use reach::start;

use app_line::for_ai::{About, Answer};
use reach::Reach;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

const NOW: &str = "2026-07-28";
/// The newest first.
const BEFORE: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const SAYS_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const SAYS_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const NOT_JSON: i64 = -32700;
const NOT_A_MESSAGE: i64 = -32600;
const NO_SUCH_METHOD: i64 = -32601;
const BAD_PARAMS: i64 = -32602;
const NOT_THAT_VERSION: i64 = -32022;

/// The calls under way, by the id of the message. Canceling one hangs up.
type Calls = Arc<Mutex<HashMap<String, Option<TcpStream>>>>;

/// Until the AI hangs up. `start` starts the app when it is closed.
pub fn serve(
    from: impl BufRead,
    to: impl Write + Send + 'static,
    folder: &Path,
    start: &(impl Fn(&Path) -> std::io::Result<()> + Clone + Send + Sync + 'static),
) {
    let out = Arc::new(Mutex::new(to));
    let calls = Calls::default();
    let reach = Arc::new(Reach::new(folder, start.clone()));
    for line in from.lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            say(&out, &failed(&Value::Null, NOT_JSON, "that is not JSON"));
            continue;
        };
        let Some(id) = message.get("id").filter(|id| id.is_string() || id.is_number()).cloned() else {
            if message.get("method").and_then(Value::as_str) == Some("notifications/cancelled") {
                hang_up(&calls, message.pointer("/params/requestId"));
            }
            continue;
        };
        match answer(&message, &reach.about()) {
            Next::Say(said) => say(&out, &said.map_or_else(|e| e.message(&id), |result| done(&id, &result))),
            Next::Use { tool, args, is_new } => {
                let key = id.to_string();
                lock(&calls).insert(key.clone(), None);
                let (out, calls, reach) = (out.clone(), calls.clone(), reach.clone());
                std::thread::spawn(move || {
                    let line_is_open = |line: &TcpStream| keep_line(&calls, &key, line);
                    let answer = reach.use_tool(&tool, args, &line_is_open);
                    // Nothing more may be said about one that was canceled.
                    if lock(&calls).remove(&key).is_some() {
                        say(&out, &done(&id, &as_result(answer, is_new)));
                    }
                });
            }
        }
    }
}

fn lock<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `false` = it was canceled in the meantime.
fn keep_line(calls: &Calls, key: &str, line: &TcpStream) -> bool {
    let mut calls = lock(calls);
    let Some(place) = calls.get_mut(key) else { return false };
    *place = line.try_clone().ok();
    true
}

fn hang_up(calls: &Calls, id: Option<&Value>) {
    let call = id.and_then(|id| lock(calls).remove(&id.to_string()));
    if let Some(Some(line)) = call {
        // The app sees it and lets go of what was asked.
        let _ = line.shutdown(Shutdown::Both);
    }
}

fn say(out: &Mutex<impl Write>, message: &Value) {
    let mut out = lock(out);
    // When nobody listens any more, the next line that is read says so.
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

#[derive(Debug)]
struct Fault {
    code: i64,
    why: String,
    data: Value,
}

impl Fault {
    fn new(code: i64, why: impl Into<String>) -> Self {
        Self { code, why: why.into(), data: Value::Null }
    }

    fn message(&self, id: &Value) -> Value {
        let mut message = failed(id, self.code, &self.why);
        if !self.data.is_null() {
            message["error"]["data"] = self.data.clone();
        }
        message
    }
}

fn failed(id: &Value, code: i64, why: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": why } })
}

fn done(id: &Value, result: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

#[derive(Debug)]
enum Next {
    Say(Result<Value, Fault>),
    Use { tool: String, args: Value, is_new: bool },
}

/// What the message asks for. `about` = what the app has said about itself, when it has been open once.
fn answer(message: &Value, about: &Option<About>) -> Next {
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return Next::Say(Err(Fault::new(NOT_A_MESSAGE, "no method")));
    };
    let params = message.get("params").unwrap_or(&Value::Null);
    let asked = params.get("_meta").and_then(|m| m.get(SAYS_VERSION)).and_then(Value::as_str);
    if let Some(asked) = asked.filter(|v| *v != NOW) {
        let data = json!({ "supported": [NOW], "requested": asked });
        return Next::Say(Err(Fault { data, ..Fault::new(NOT_THAT_VERSION, "Unsupported protocol version") }));
    }
    let is_new = asked.is_some();
    let instructions = about.as_ref().map_or("", |a| &a.instructions);
    let said = match method {
        "initialize" => {
            let wanted = params.get("protocolVersion").and_then(Value::as_str);
            let version = BEFORE.into_iter().find(|v| Some(*v) == wanted).unwrap_or(BEFORE[0]);
            json!({
                "protocolVersion": version, "capabilities": { "tools": {} },
                "serverInfo": who(about), "instructions": instructions,
            })
        }
        "server/discover" => kept(json!({
            "supportedVersions": [NOW], "capabilities": { "tools": {} },
            "_meta": { SAYS_SERVER: who(about) }, "instructions": instructions,
        })),
        "ping" => json!({}),
        "tools/list" => {
            let tools = json!({ "tools": about.as_ref().map_or(&[][..], |a| &a.tools) });
            if is_new { kept(tools) } else { tools }
        }
        "tools/call" => {
            let Some(tool) = params.get("name").and_then(Value::as_str) else {
                return Next::Say(Err(Fault::new(BAD_PARAMS, "which tool?")));
            };
            let known = |a: &About| a.tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(tool));
            if about.as_ref().is_some_and(|a| !known(a)) {
                return Next::Say(Err(Fault::new(BAD_PARAMS, format!("Unknown tool: {tool}"))));
            }
            let args = params.get("arguments").cloned().unwrap_or_else(|| Value::Object(Map::new()));
            return Next::Use { tool: tool.to_owned(), args, is_new };
        }
        _ => return Next::Say(Err(Fault::new(NO_SUCH_METHOD, format!("Method not found: {method}")))),
    };
    Next::Say(Ok(said))
}

fn who(about: &Option<About>) -> Value {
    let title = about.as_ref().map_or("app", |a| &a.name);
    json!({ "name": "video_app", "title": title, "version": env!("CARGO_PKG_VERSION") })
}

/// The app may have been updated meanwhile, so it is asked again each time.
fn kept(mut result: Value) -> Value {
    result["resultType"] = "complete".into();
    result["ttlMs"] = 0.into();
    result["cacheScope"] = "private".into();
    result
}

fn as_result(answer: Answer, is_new: bool) -> Value {
    let mut result = json!({ "content": answer.content, "isError": answer.is_error });
    if is_new {
        result["resultType"] = "complete".into();
    }
    result
}

#[cfg(test)]
mod tests;
