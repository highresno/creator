//! The round button at the far right of the top bar. What is new is made up here; `app_update` tests the rest.

use crate::bench::Bench;
use app_update::{Build, Channel, Entry, Fault, Look, Note, Step, Updates};

fn note(commit: &str, words: &str) -> Note {
    Note { commit: commit.repeat(5), words: words.into(), made: 1_700_000_000 }
}

fn look() -> Look {
    let notes = vec![
        note("c3c3c3c3", "Colours can be picked everywhere"),
        note("b2b2b2b2", "Films play with sound"),
        note("a1a1a1a1", "The first one"),
    ];
    let build =
        Build { commit: "c3c3c3c3".repeat(5), file: "a".into(), bytes: 58_000_000, sha256: String::new(), notes };
    Look {
        installed: Some((Channel::Experimental, "a1a1a1a1".repeat(5))),
        checked: Some(1_700_000_000),
        newest: Some(build),
        ..Look::default()
    }
}

fn bench(look: Look) -> Bench {
    let mut bench = Bench::with(&["layer.new_solid"]);
    bench.window().desk.app.updates = Updates::only_showing(look);
    bench.settle();
    bench
}

fn open(bench: &mut Bench) {
    bench.press(1579.0 - 3.0 * app_ui_kit::tokens::WINDOW_BUTTON, 20.0);
    bench.point(1200.0, 860.0);
}

#[test]
fn what_is_new_hangs_under_the_round_button() {
    let mut bench = bench(look());
    assert_eq!(bench.window().shell.messages().len(), 1, "he is told once");
    let closed = bench.picture("updates_new_closed").at(1400, 60);
    open(&mut bench);
    assert_ne!(bench.picture("updates_new").at(1400, 60), closed);
    bench.press(600.0, 860.0);
    bench.point(1200.0, 860.0);
    assert_eq!(bench.picture("updates_closed_again").at(1400, 60), closed);
}

#[test]
fn every_state_can_be_seen() {
    let entry = Entry {
        commit: "a1a1a1a1".repeat(5),
        channel: Channel::Experimental,
        at: 1_700_000_000,
        words: vec!["The first one".into()],
    };
    let mut newest = look().newest.unwrap();
    newest.commit = "a1a1a1a1".repeat(5);
    let states = [
        (
            "downloading",
            Look { step: Step::Downloading { done: 20_000_000, all: 58_000_000 }, taking: look().newest, ..look() },
        ),
        ("fetching", Look { step: Step::Fetching, taking: look().newest, ..look() }),
        ("building", Look { step: Step::Building { parts: 3, seconds: 12 }, taking: look().newest, ..look() }),
        ("not_built", Look { fault: Some(Fault::NotBuilt("c3".into())), finished: look().newest, ..look() }),
        ("went_back", Look { fault: Some(Fault::WentBack("c3c3c3c3".into())), ..look() }),
        ("up_to_date", Look { newest: Some(newest), history: vec![entry], automatic: true, ..look() }),
        ("other_channel", Look { channel: Channel::Stable, ..look() }),
        ("by_itself", Look { automatic: true, ..look() }),
    ];
    for (name, look) in states {
        let mut bench = bench(look);
        if name != "by_itself" {
            open(&mut bench);
        }
        bench.picture(&format!("updates_{name}"));
    }
}

#[test]
fn a_program_that_is_not_handed_out_has_no_button() {
    let mut bench = Bench::open();
    assert!(bench.window().desk.why_not("app.updates").is_some());
}
