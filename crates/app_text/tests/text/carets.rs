use crate::scene::{Scene, assert_near, choice};
use app_project::Value::Number;
use app_text::{caret, index_at, line_range, paragraph_at, word_at};

#[test]
fn the_caret_stands_before_the_letter_and_a_click_finds_it_again() {
    let layout = Scene::new("Hello \u{e9}\u{1f}you\nsecond").layout();
    for (at, _) in layout.text.text.char_indices() {
        let caret = caret(&layout, at);
        let middle = f64::midpoint(caret.top, caret.bottom);
        assert_eq!(index_at(&layout, [caret.x, middle], None), at, "{at}");
    }
    let end = caret(&layout, layout.text.text.len());
    assert_eq!(end.line, 1);
    assert_eq!(index_at(&layout, [1e6, 1e6], None), layout.text.text.len());
    assert_eq!(index_at(&layout, [-1e6, -1e6], None), 0);
}

#[test]
fn a_click_after_a_line_stays_on_that_line() {
    let layout = Scene::new("one\ntwo").layout();
    assert_eq!(index_at(&layout, [1e6, 10.0], None), 3);
    assert_eq!(index_at(&layout, [0.0, 10.0], Some(1)), 4);
}

#[test]
fn an_accent_made_of_two_characters_is_one_place() {
    let layout = Scene::new("ae\u{301}b").layout();
    let places: Vec<usize> = (0..200).map(|x| index_at(&layout, [f64::from(x), 10.0], None)).collect();
    assert!(!places.contains(&2) && places.contains(&1) && places.contains(&4));
}

#[test]
fn home_and_end_stay_on_the_line_also_when_the_box_ended_it() {
    let mut scene = Scene::new("one two three\nfour");
    scene.set("box", choice("auto"));
    scene.set("box_width", Number(420.0));
    let layout = scene.layout();
    assert_eq!([0, 1, 2].map(|i| line_range(&layout, i)), [0..7, 8..13, 14..18]);
    assert_eq!(caret(&layout, 8).line, 1);
    assert_near(caret(&layout, 8).x, 0.0, 1e-9);
}

#[test]
fn a_double_click_takes_the_word_and_a_triple_click_the_paragraph() {
    let text = "Hello world\nagain";
    assert_eq!(word_at(text, 7), 6..11);
    assert_eq!(word_at(text, text.len()), 12..17);
    assert_eq!(word_at("", 0), 0..0);
    assert_eq!(paragraph_at(text, 3), 0..11);
    assert_eq!(paragraph_at(text, 11), 0..11);
    assert_eq!(paragraph_at(text, 12), 12..17);
}

const HEBREW: &str = "\u{5d0}\u{5d1}\u{5d2}";

#[test]
fn text_from_right_to_left_reads_the_right_way_also_among_other_text() {
    let layout = Scene::new(HEBREW).layout();
    let x = |at| caret(&layout, at).x;
    assert!(x(0) > x(2) && x(2) > x(4) && x(4) > x(6));
    assert_near(x(6), 0.0, 1e-9);
    assert_eq!(index_at(&layout, [-10.0, 10.0], None), 6);
    // The first two words keep their places, the Hebrew ones change places.
    let mixed = Scene::new(&format!("ab {HEBREW} {HEBREW}")).layout();
    let start = |at: usize| mixed.letters.iter().find(|l| l.range.start == at).unwrap().x;
    assert!(start(0) < start(1) && start(1) < start(14) && start(14) < start(10) && start(10) < start(3));
}

#[test]
fn text_from_right_to_left_breaks_lines_in_the_order_it_is_typed() {
    let mut scene = Scene::new(&format!("{HEBREW} {HEBREW} {HEBREW}"));
    scene.set("box", choice("auto"));
    scene.set("box_width", Number(450.0));
    let layout = scene.layout();
    let lines: Vec<_> = layout.lines.iter().map(|l| l.range.clone()).collect();
    assert!(lines.len() > 1 && lines[0].start == 0 && lines.last().unwrap().end == 20, "{lines:?}");
    assert!(lines.windows(2).all(|w| w[0].end == w[1].start && !w[0].is_empty()), "{lines:?}");
    // The space at the end hangs outside, on the left.
    let first = &layout.lines[0];
    let on_line = &layout.letters[first.letters.clone()];
    assert!(on_line.last().unwrap().is_space && on_line.last().unwrap().x < 0.0);
    assert!(on_line.iter().filter(|l| !l.is_space).all(|l| l.x >= -1e-9));
}
