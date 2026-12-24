//! What nobody thought of: commands, clicks, drags and keys in any order, the same ones each time. The app must stand,
//! what he has must be a project that can be saved and opened, and undo must bring all of it back.

use crate::bench::Bench;
use app_commands::Registry;
use egui::{Key, Modifiers, PointerButton, pos2};

/// Numbers that look like any, but are the same each time.
struct Any(u64);

impl Any {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((n ^ (n >> 31)) % end.max(1) as u64) as usize
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

const KEYS: [Key; 20] = [
    Key::A,
    Key::C,
    Key::D,
    Key::F,
    Key::G,
    Key::I,
    Key::K,
    Key::M,
    Key::N,
    Key::P,
    Key::R,
    Key::S,
    Key::T,
    Key::V,
    Key::X,
    Key::Space,
    Key::Enter,
    Key::Escape,
    Key::Tab,
    Key::Backspace,
];
const HELD: [Modifiers; 4] = [Modifiers::NONE, Modifiers::NONE, Modifiers::CTRL, Modifiers::SHIFT];

const SOMETHING: [&str; 8] = [
    "layer.new_vector",
    "layer.new_text",
    "effect.glow",
    "layer.new_solid",
    "effect.effect_nodes",
    "layer.new_adjustment",
    "layer.new_camera",
    "key.position",
];

/// These ask the system for a window of its own, or a file.
fn can_run(id: &str) -> bool {
    !id.starts_with("file.") && !id.starts_with("app.") && !id.starts_with("scene")
}

fn play(seed: u64, steps: usize) {
    let mut any = Any(seed);
    let mut bench = Bench::open();
    assert!(bench.window().desk.app.store.next_undo().is_none());
    let start = bench.window().desk.app.store.project().clone();
    // Half of them start with something of everything.
    if seed % 2 == 1 {
        for id in SOMETHING {
            bench.window().desk.run(id);
            bench.harness.step();
        }
    }
    let ids: Vec<String> = Registry::default().iter().map(|c| c.id.clone()).filter(|id| can_run(id)).collect();
    for step in 0..steps {
        let at = |any: &mut Any| pos2(any.below(1600) as f32, any.below(900) as f32);
        let did = match any.below(11) {
            0..=5 => {
                // Of those that can run now, or most of them would do nothing.
                let desk = &bench.window().desk;
                let can: Vec<_> = ids.iter().filter(|id| desk.why_not(id).is_none()).cloned().collect();
                // None while something hangs on the pointer.
                let id = if can.is_empty() { "nothing".to_owned() } else { any.of(&can).clone() };
                bench.window().desk.run(&id);
                id
            }
            6 => {
                let (button, at) = (*any.of(&[PointerButton::Primary, PointerButton::Secondary]), at(&mut any));
                bench.button(button, at, true);
                bench.button(button, at, false);
                format!("{button:?} {at:?}")
            }
            7 => {
                let (from, to) = (at(&mut any), at(&mut any));
                bench.carry(from.into(), to.into());
                bench.button(PointerButton::Primary, to, false);
                format!("{from:?} to {to:?}")
            }
            8 => {
                let (at, held) = (at(&mut any), *any.of(&HELD));
                bench.point(at.x, at.y);
                bench.turn(any.below(7) as f32 - 3.0, held);
                format!("wheel {at:?} {held:?}")
            }
            _ => {
                let (key, held) = (*any.of(&KEYS), *any.of(&HELD));
                bench.harness.key_press_modifiers(held, key);
                format!("{held:?} {key:?}")
            }
        };
        println!("{step} {did}");
        bench.harness.step();
        let app = &mut bench.window().desk.app;
        if !app.store.is_dragging() && step % 20 == 0 {
            // What is held between keys is never in a file.
            app.store.playhead_moved();
            let project = app.store.project();
            let again = app_format::read(&app_format::write(project).unwrap()).unwrap();
            assert!(again.store.repaired().is_empty(), "{step}: {:?}", again.store.repaired());
            assert!(again.store.project().same_content(project), "{step}: it is not the same when it is opened again");
        }
    }
    bench.window().desk.app.session.playing = false;
    bench.button(PointerButton::Primary, pos2(2.0, 2.0), false);
    let app = &mut bench.window().desk.app;
    if app.store.is_dragging() {
        app.store.cancel_drag().unwrap();
    }
    let mut back = 0;
    while app.store.undo().is_some() {
        back += 1;
    }
    assert!(back > 20, "only {back} steps changed anything, so this tried nothing");
    assert!(app.store.project().same_content(&start), "undo did not bring all of it back");
    bench.settle();
}

#[test]
fn the_app_stands_whatever_he_does() {
    // More of it: ANYTHING=100 tries as many other orders.
    let more = std::env::var("ANYTHING").ok().and_then(|n| n.parse().ok()).unwrap_or(2);
    for seed in 0..more {
        println!("---------- {seed}");
        play(seed, 400);
    }
}
