//! With something small in place of the 3D program, so this is tested on every computer with Python.

#![cfg(unix)]

use crate::bench::{count_facts, film, seen, viewer};
use app_project::{MediaItem, Place, ScenePass, Store};
use app_render::MediaPictures;
use app_scenes::{SceneLink, SceneProgram, SceneSetup};
use app_time::Frame;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

/// Calls in with the word it got, waits for the first ask, and does `then`.
fn link(dir: &Path, word: &str, then: &str) -> (Arc<SceneLink>, Arc<MediaItem>) {
    let program = dir.join("program");
    let text = format!(
        r#"#!/usr/bin/env python3
import json, os, socket, struct
port, token = os.environ["SCENE_LINK"].split(":")
open({tried:?}, "a").write("x")
line = socket.create_connection(("127.0.0.1", int(port)))
def send(what):
    data = json.dumps(what).encode()
    line.sendall(struct.pack("<I", len(data)) + data)
send({{"say": "hello", "version": 1, "token": {word}, "role": "maker", "program": "stand-in", "path": None}})
size = line.recv(4)
{then}
"#,
        tried = dir.join("tried").display().to_string(),
    );
    std::fs::write(&program, text).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let file = dir.join("scenes.blend");
    std::fs::write(&file, "a scene").unwrap();
    let setup = SceneSetup {
        folder: dir.join("app"),
        signs: None,
        program: Some(SceneProgram::at(&program)),
        most_bytes: 1 << 20,
    };
    let mut store = Store::default();
    let new = count_facts().media(&file, None, ScenePass::Picture);
    let id = store.edit("media.import", Place::default(), |e| Ok(e.add_scenes(vec![new], None, 0)[0])).unwrap();
    (Arc::new(SceneLink::start(setup).unwrap()), store.project().media_item(id).unwrap().clone())
}

fn tried(dir: &Path) -> usize {
    std::fs::read(dir.join("tried")).unwrap().len()
}

#[test]
fn what_breaks_it_down_twice_is_not_tried_for_ever() {
    let dir = tempfile::tempdir().unwrap();
    let (link, item) = link(dir.path(), "token", "os._exit(11)");
    let window = viewer(&link);
    assert_eq!(seen(&window, &item, 0).unwrap_err().code(), "error.scene.crashed");
    assert_eq!(tried(dir.path()), 2);
    assert_eq!(seen(&window, &item, 0).unwrap_err().code(), "error.scene.crashed");
    assert_eq!(tried(dir.path()), 2, "it is not started again and again");
    link.retry();
    assert!(window.picture(&item, Frame(0)).is_none(), "until he asks for it");
    assert_eq!(film(&link).picture(&item, Frame(0)).unwrap().unwrap_err().code(), "error.scene.crashed");
}

#[test]
fn who_does_not_know_the_word_is_not_let_in() {
    let dir = tempfile::tempdir().unwrap();
    let (link, item) = link(dir.path(), "'guessed'", "assert len(size) == 0\nos._exit(0)");
    assert_eq!(seen(&viewer(&link), &item, 0).unwrap_err().code(), "error.scene.not_started");
}
