//! An AI works in the open window, all the way: what it writes to the bridge, and what it gets back.

use crate::bench::Bench;
use serde_json::{Value as Json, json};
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

/// The program an AI talks to, in here.
struct Ai {
    says: Sender<Vec<u8>>,
    hears: Receiver<Json>,
    last: u64,
}

struct Ear(Receiver<Vec<u8>>);

impl Read for Ear {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Ok(line) = self.0.recv() else { return Ok(0) };
        into[..line.len()].copy_from_slice(&line);
        Ok(line.len())
    }
}

struct Mouth(Sender<Json>, Vec<u8>);

impl Write for Mouth {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.1.extend(bytes);
        while let Some(end) = self.1.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.1.drain(..=end).collect();
            // The test may have ended.
            _ = self.0.send(serde_json::from_slice(&line).unwrap());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Ai {
    fn new(folder: &Path) -> Self {
        let ((says, ear), (mouth, hears)) = (channel(), channel());
        let folder = folder.to_owned();
        std::thread::spawn(move || {
            let start = |_: &Path| Err(std::io::Error::other("not in a test"));
            app_bridge::serve(
                BufReader::with_capacity(1 << 20, Ear(ear)).by_ref(),
                Mouth(mouth, vec![]),
                &folder,
                &start,
            );
        });
        Self { says, hears, last: 0 }
    }

    fn ask(&mut self, tool: &str, args: &Json) {
        self.last += 1;
        let about = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });
        let params = json!({ "name": tool, "arguments": args, "_meta": about });
        let message = json!({ "jsonrpc": "2.0", "id": self.last, "method": "tools/call", "params": params });
        self.says.send(format!("{message}\n").into_bytes()).unwrap();
    }

    /// The window goes on meanwhile.
    fn answer(&self, bench: &mut Bench) -> Json {
        let began = std::time::Instant::now();
        loop {
            if let Ok(answer) = self.hears.try_recv() {
                assert_eq!(answer["id"], json!(self.last), "{answer}");
                return answer["result"].clone();
            }
            assert!(began.elapsed().as_secs() < 240, "no answer");
            bench.harness.step();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn do_it(&mut self, bench: &mut Bench, tool: &str, args: &Json) -> Json {
        self.ask(tool, args);
        let answer = self.answer(bench);
        let words = answer["content"][0]["text"].as_str().unwrap();
        assert_eq!(answer["isError"], json!(false), "{tool}: {words}");
        serde_json::from_str(words).unwrap_or(answer.clone())
    }
}

fn connected() -> (Bench, Ai, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = Bench::open();
    bench.window().let_ai_in(folder.path().to_owned());
    bench.settle();
    let ai = Ai::new(folder.path());
    (bench, ai, folder)
}

fn titles() -> Json {
    json!([
        { "do": "add_comp", "name": "Titles", "size": [1280, 720], "fps": 25, "length": 50, "as": "c" },
        { "do": "add_layer", "kind": "solid", "values": { "solid_color": "#2040A0" } },
        { "do": "add_layer", "kind": "text", "values": { "text": "God jul", "font_size": 160 } }
    ])
}

#[test]
fn he_asks_and_it_happens_in_the_window() {
    let (mut bench, mut ai, _folder) = connected();
    let request = ai.do_it(&mut bench, "begin", &json!({ "name": "Lag en tittel" }))["request"].clone();
    ai.do_it(&mut bench, "change", &json!({ "request": request, "changes": titles() }));
    // The picture may come a moment after the answer.
    bench.until("the blue ground is seen", |bench| {
        let [r, g, b] = bench.picture("ai_works").at(700, 330);
        b > 120 && r < 90 && g < 110
    });
    ai.ask("look", &json!({ "request": request, "frames": [0, 10], "size": 640 }));
    let looked = ai.answer(&mut bench);
    let kinds: Vec<_> = looked["content"].as_array().unwrap().iter().map(|c| c["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["text", "image", "text", "image"], "{looked}");
    // Every JPEG begins with these bytes.
    assert!(looked["content"][1]["data"].as_str().unwrap().starts_with("/9j/"));
    ai.do_it(&mut bench, "finish", &json!({ "request": request }));
    bench.picture("ai_done");
    let done = app_commands::Notice::done("message.request_done", "Lag en tittel");
    assert_eq!(bench.window().shell.messages(), [done.text()]);
    // The button on the message.
    bench.window().desk.run("edit.undo");
    assert_eq!(bench.window().desk.app.store.project().comps().count(), 0);
}

#[test]
fn it_waits_while_he_holds_something_and_lets_go_when_it_is_turned_off() {
    let (mut bench, mut ai, _folder) = connected();
    let request = ai.do_it(&mut bench, "begin", &json!({ "name": "Test" }))["request"].clone();
    let place = bench.window().desk.app.place();
    bench.window().desk.app.store.begin_drag("his", place).unwrap();
    ai.ask("change", &json!({ "request": request, "changes": titles() }));
    for _ in 0..60 {
        bench.harness.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(ai.hears.try_recv().is_err());
    assert_eq!(bench.window().desk.app.store.project().comps().count(), 0);
    bench.window().desk.app.store.end_drag().unwrap();
    assert_eq!(ai.answer(&mut bench)["isError"], json!(false));
    assert_eq!(bench.window().desk.app.store.project().comps().count(), 1);
    bench.window().desk.app.preferences.ai_may_work = false;
    bench.settle();
    ai.ask("status", &json!({}));
    let refused = ai.answer(&mut bench);
    assert!(refused["isError"] == json!(true) && refused.to_string().contains("turned this off"), "{refused}");
}

#[test]
fn one_that_was_canceled_while_it_waited_is_never_done() {
    let (mut bench, mut ai, _folder) = connected();
    let request = ai.do_it(&mut bench, "begin", &json!({ "name": "Test" }))["request"].clone();
    let place = bench.window().desk.app.place();
    bench.window().desk.app.store.begin_drag("his", place).unwrap();
    ai.ask("change", &json!({ "request": request, "changes": titles() }));
    bench.settle();
    let stop = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": ai.last } });
    ai.says.send(format!("{stop}\n").into_bytes()).unwrap();
    // It is seen within half a second.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    bench.window().desk.app.store.end_drag().unwrap();
    bench.settle();
    assert_eq!(bench.window().desk.app.store.project().comps().count(), 0);
}

#[test]
fn it_makes_a_film_and_says_when_it_is_there() {
    let (mut bench, mut ai, folder) = connected();
    bench.window().desk.app.export.choice.folder = Some(folder.path().to_owned());
    let request = ai.do_it(&mut bench, "begin", &json!({ "name": "Film" }))["request"].clone();
    let small = json!([
        { "do": "add_comp", "name": "Small", "size": [64, 64], "fps": 25, "length": 5 },
        { "do": "add_layer", "kind": "solid" }
    ]);
    ai.do_it(&mut bench, "change", &json!({ "request": request, "changes": small }));
    ai.do_it(&mut bench, "export", &json!({ "do": "start", "request": request }));
    let film = folder.path().join("Small.mov");
    bench.until("the film", |_| film.is_file());
    let state = ai.do_it(&mut bench, "export", &json!({ "do": "state" }));
    assert!(state.to_string().contains("Small.mov"), "{state}");
}

#[test]
fn settings_have_a_page_for_it_that_is_off() {
    let mut bench = Bench::with(&["app.settings"]);
    assert!(!bench.window().desk.app.preferences.ai_may_work);
    bench.press(320.0, 262.0);
    bench.press(1318.0, 170.0);
    bench.picture("settings_ai");
    assert!(bench.window().desk.app.preferences.ai_may_work);
}
