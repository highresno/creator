use super::*;
use app_line::{Door, for_ai, send};
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

struct Out(Sender<Value>, Vec<u8>);

impl Write for Out {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.1.extend(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        assert_eq!(self.1.iter().filter(|b| **b == b'\n').count(), 1, "one message on each line");
        self.0.send(serde_json::from_slice(&self.1).unwrap()).unwrap();
        self.1.clear();
        Ok(())
    }
}

fn about(folder: &Path, is_on: bool) {
    let tools = vec![json!({ "name": "look", "inputSchema": { "type": "object" } })];
    let (program, name) = (PathBuf::from("app"), "App".to_owned());
    About { program, is_on, name, tools, instructions: "how".to_owned() }.write(folder).unwrap();
}

/// An app that says which tool was used, and never answers when it is asked to wait.
fn app(folder: &Path, gone: Sender<()>) -> Door {
    let gone = Mutex::new(gone);
    let answer = move |word: &str, mut caller: TcpStream| {
        let ask = for_ai::hear(word, &mut caller)?;
        if ask.args["wait"] == true {
            caller.set_read_timeout(None)?;
            let _ = caller.read(&mut [0]);
            gone.lock().unwrap().send(()).unwrap();
            return Ok(());
        }
        send(&mut caller, &Answer::text(ask.tool))
    };
    Door::open("a test", Some(for_ai::sign_in(folder)), answer).unwrap()
}

fn talk(
    folder: &Path,
    messages: &[Value],
    start: impl Fn(&Path) -> std::io::Result<()> + Clone + Send + Sync + 'static,
) -> Receiver<Value> {
    let lines: Vec<String> = messages.iter().map(Value::to_string).collect();
    let (to, said) = channel();
    serve(Cursor::new(lines.join("\n")), Out(to, Vec::new()), folder, &start);
    said
}

fn never(_: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("not in this test"))
}

fn next(said: &Receiver<Value>) -> Value {
    said.recv_timeout(Duration::from_secs(20)).unwrap()
}

fn ask(id: u32, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn an_older_ai_begins_with_a_greeting() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), true);
    let _app = app(folder.path(), channel().0);
    let greeting = |version: &str| ask(1, "initialize", json!({ "protocolVersion": version, "capabilities": {} }));
    let said = talk(
        folder.path(),
        &[
            greeting("2025-06-18"),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            ask(2, "tools/list", json!({})),
            ask(3, "ping", json!({})),
            greeting("1999-01-01"),
            ask(4, "tools/call", json!({ "name": "look" })),
        ],
        never,
    );
    let hello = next(&said);
    assert_eq!((&hello["id"], &hello["result"]["protocolVersion"]), (&json!(1), &json!("2025-06-18")));
    assert_eq!(hello["result"]["instructions"], "how");
    assert_eq!(next(&said)["result"], json!({ "tools": [{ "name": "look", "inputSchema": { "type": "object" } }] }));
    assert_eq!(next(&said)["result"], json!({}));
    assert_eq!(next(&said)["result"]["protocolVersion"], BEFORE[0]);
    let used = json!({ "content": [{ "type": "text", "text": "look" }], "isError": false });
    assert_eq!(next(&said)["result"], used);
}

#[test]
fn a_new_ai_says_its_version_each_time() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), true);
    let _app = app(folder.path(), channel().0);
    let meta = |version: &str| json!({ SAYS_VERSION: version, "io.modelcontextprotocol/clientCapabilities": {} });
    let said = talk(
        folder.path(),
        &[
            ask(1, "server/discover", json!({ "_meta": meta(NOW) })),
            ask(2, "tools/list", json!({ "_meta": meta(NOW) })),
            ask(3, "tools/list", json!({ "_meta": meta("2030-01-01") })),
            ask(4, "tools/call", json!({ "name": "look", "arguments": {}, "_meta": meta(NOW) })),
        ],
        never,
    );
    let found = next(&said)["result"].clone();
    assert_eq!((&found["supportedVersions"], &found["resultType"]), (&json!([NOW]), &json!("complete")));
    assert!(found["ttlMs"].is_number() && found["cacheScope"].is_string() && found["_meta"][SAYS_SERVER].is_object());
    assert_eq!(next(&said)["result"]["resultType"], "complete");
    let error = next(&said)["error"].clone();
    assert_eq!((&error["code"], &error["data"]["supported"]), (&json!(NOT_THAT_VERSION), &json!([NOW])));
    assert_eq!(next(&said)["result"]["resultType"], "complete");
}

#[test]
fn nonsense_gets_an_error_and_the_next_one_an_answer() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), true);
    let (to, said) = channel();
    let lines = "{broken\n\n{\"id\":1}\n{\"id\":2,\"method\":\"no/such\"}\n{\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"no\"}}\n{\"id\":\"x\",\"method\":\"ping\"}";
    serve(Cursor::new(lines), Out(to, Vec::new()), folder.path(), &never);
    let codes = [NOT_JSON, NOT_A_MESSAGE, NO_SUCH_METHOD, BAD_PARAMS];
    codes.into_iter().for_each(|code| assert_eq!(next(&said)["error"]["code"], code));
    assert_eq!(next(&said)["id"], "x");
}

#[test]
fn turned_off_says_so_and_starts_nothing() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), false);
    let said = talk(folder.path(), &[ask(1, "tools/call", json!({ "name": "look" }))], |_: &Path| panic!("started"));
    let result = next(&said)["result"].clone();
    assert!(result["isError"] == true && result["content"][0]["text"].as_str().unwrap().contains("turned this off"));
}

#[test]
fn a_closed_app_is_started_once_for_several_calls() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), true);
    let (home, open, starts) = (folder.path().to_owned(), Arc::new(Mutex::new(None)), Arc::new(AtomicUsize::new(0)));
    let (door, count) = (open.clone(), starts.clone());
    let start = move |_: &Path| {
        count.fetch_add(1, Ordering::Relaxed);
        *door.lock().unwrap() = Some(app(&home, channel().0));
        Ok(())
    };
    let calls: Vec<Value> = (0..3).map(|id| ask(id, "tools/call", json!({ "name": "look" }))).collect();
    let said = talk(folder.path(), &calls, start);
    (0..3).for_each(|_| assert_eq!(next(&said)["result"]["isError"], false));
    assert_eq!(starts.load(Ordering::Relaxed), 1);
}

#[test]
fn a_canceled_call_hangs_up_and_says_nothing_more() {
    let folder = tempfile::tempdir().unwrap();
    about(folder.path(), true);
    let (gone, is_gone) = channel();
    let _app = app(folder.path(), gone);
    let said = talk(
        folder.path(),
        &[
            ask(7, "tools/call", json!({ "name": "look", "arguments": { "wait": true } })),
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 7 } }),
            ask(8, "ping", json!({})),
        ],
        never,
    );
    assert_eq!(next(&said)["id"], 8);
    // Canceled before the line was open or after: either way nothing is left hanging.
    let _ = is_gone.recv_timeout(Duration::from_secs(5));
    assert!(said.recv_timeout(Duration::from_millis(300)).is_err());
}
