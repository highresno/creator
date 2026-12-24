//! With the add-on in a program he works in.

use crate::bench::{Bench, at, counted, exact, film, near, seen, viewer, wait};
use app_project::{Place, ScenePass, Store};
use app_render::MediaPictures;
use app_time::Frame;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};

struct Open(Child);

impl Open {
    fn start(bench: &Bench) -> Self {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scenes/open.py");
        let mut command = Command::new(&bench.python);
        command.arg(script).arg(bench.dir.path().join("app")).arg(&bench.file);
        command.env("SCENE_LINK_FOLDER", bench.dir.path().join("signs")).stdin(Stdio::piped()).stdout(Stdio::null());
        Self(command.spawn().unwrap())
    }

    fn tell(&mut self, word: &str) {
        writeln!(self.0.stdin.as_mut().unwrap(), "{word}").unwrap();
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn what_he_has_not_saved_is_seen_at_once_and_a_film_is_never_mixed() {
    let Some(bench) = Bench::new() else { return };
    let link = bench.link();
    let mut store = Store::default();
    let new = crate::bench::count_facts().media(&bench.file, None, ScenePass::Picture);
    store.edit("media.import", Place::default(), |e| Ok(e.add_scenes(vec![new], None, 0))).unwrap();
    link.follow(store.project());
    let item = store.project().media().next().unwrap().clone();
    let window = viewer(&link);
    near(at(&seen(&window, &item, 0).unwrap(), 5, 5), counted(101));

    let before = std::fs::read(&bench.file).unwrap();
    let mut open = Open::start(&bench);
    let shows = |light: i64| {
        wait("the change", || {
            let picture = window.picture(&item, Frame(0))?.unwrap();
            ((at(&picture, 5, 5)[0] - light as f32 / 100.0).abs() < 0.05).then_some(())
        });
    };
    open.tell("brighter 3");
    shows(300);
    assert_eq!(std::fs::read(&bench.file).unwrap(), before, "his file is his");

    // A film that has begun goes on with what it began with, whatever he does meanwhile.
    let film_of_3 = film(&link);
    exact(at(&film_of_3.picture(&item, Frame(1)).unwrap().unwrap(), 5, 5), counted(300));
    open.tell("brighter 5");
    std::thread::sleep(std::time::Duration::from_secs(1));
    exact(at(&film_of_3.picture(&item, Frame(2)).unwrap().unwrap(), 5, 5), counted(300));
    drop(film_of_3);
    shows(500);

    // Saved: the same pictures, not made again.
    let made = |link: &app_scenes::SceneLink| link.round();
    let round = made(&link);
    open.tell("save");
    wait("the saving", || (made(&link) != round).then_some(()));
    shows(500);

    // Closed without saving: what is on the disk counts.
    open.tell("brighter 7");
    shows(700);
    drop(open);
    shows(500);
}
