use crate::scene::{Scene, assert_near, choice, rows};
use app_project::Value::{self, Number};
use app_text::Layout;

fn boxed(text: &str, kind: &str, width: f64, height: f64) -> Scene {
    let mut scene = Scene::new(text);
    scene.set("box", choice(kind));
    scene.set("box_width", Number(width));
    scene.set("box_height", Number(height));
    scene
}

/// Where the ink of a line starts and ends.
fn ends(layout: &Layout, line: usize) -> [f64; 2] {
    let on_line = &layout.letters[layout.lines[line].letters.clone()];
    let last = on_line.iter().rfind(|l| !l.is_space && !l.is_break).unwrap();
    [on_line[0].x, last.x + last.advance]
}

#[test]
fn text_without_a_box_ends_lines_only_at_enter() {
    let layout = Scene::new("One two three\nfour\n").layout();
    assert_eq!(rows(&layout), ["One two three\n", "four\n", ""]);
    let [a, b, c] = [0, 1, 2].map(|i| layout.lines[i].y);
    assert_near(b - a, 110.0, 1e-9);
    assert_near(c - b, 110.0, 1e-9);
    assert_near(a, layout.lines[0].ascent, 1e-9);
    assert_near(layout.size[1], c + layout.lines[2].descent, 1e-9);
}

#[test]
fn typing_never_moves_the_line_a_text_is_aligned_to() {
    for (align, share) in [("left", 0.0), ("center", 0.5), ("right", 1.0)] {
        for text in ["Hi", "Hi there"] {
            let mut scene = Scene::new(text);
            scene.set("align", choice(align));
            let layout = scene.layout();
            let [start, end] = ends(&layout, 0);
            assert_near(start + (end - start) * share, 0.0, 1e-6);
        }
    }
}

#[test]
fn a_box_breaks_lines_between_words_and_spaces_hang_outside() {
    let layout = boxed("one two   three", "auto", 420.0, 0.0).layout();
    assert_eq!(rows(&layout), ["one two   ", "three"]);
    assert!(ends(&layout, 0)[1] <= 420.0);
    assert_near(layout.size[0], 420.0, 1e-9);
}

#[test]
fn a_word_wider_than_the_box_breaks_where_it_must() {
    let layout = boxed("extraordinary", "auto", 200.0, 0.0).layout();
    assert!(layout.lines.len() > 1);
    (0..layout.lines.len()).for_each(|i| assert!(ends(&layout, i)[1] <= 200.01));
    assert_eq!(rows(&layout).concat(), "extraordinary");
}

#[test]
fn shrinking_text_keeps_its_words_whole_and_fits() {
    let layout = boxed("extraordinary day", "shrink", 300.0, 200.0).layout();
    assert_eq!(rows(&layout), ["extraordinary ", "day"]);
    assert!(layout.shrink < 1.0 && layout.shrink > 0.3, "{}", layout.shrink);
    assert!(ends(&layout, 0)[1] <= 300.5);
    assert!(boxed("day", "shrink", 300.0, 200.0).layout().shrink == 1.0);
}

#[test]
fn shrinking_text_also_fits_a_low_box_and_its_letter_spacing_shrinks_along() {
    let mut scene = boxed("one two three four five six", "shrink", 900.0, 90.0);
    let low = scene.layout();
    assert!(low.shrink < 0.9 && low.size[1] <= 90.0, "{} {:?}", low.shrink, low.size);
    scene.set("tracking", Number(200.0));
    let layout = scene.layout();
    scene.set("box", choice("auto"));
    assert!(layout.shrink < 1.0);
    assert_near(layout.letters[0].advance, scene.layout().letters[0].advance * layout.shrink, 1e-6);
}

#[test]
fn a_box_with_a_height_puts_the_text_at_the_top_middle_or_bottom() {
    let first = |place: &str| {
        let mut scene = boxed("Hi", "fixed", 500.0, 400.0);
        scene.set("box_align", choice(place));
        let layout = scene.layout();
        assert_near(layout.size[1], 400.0, 1e-9);
        [layout.lines[0].y - layout.lines[0].ascent, 400.0 - layout.lines[0].y - layout.lines[0].descent]
    };
    assert_near(first("top")[0], 0.0, 1e-9);
    assert_near(first("middle")[0], first("middle")[1], 1e-9);
    assert_near(first("bottom")[1], 0.0, 1e-9);
}

#[test]
fn justified_lines_reach_both_sides_except_the_last_of_a_paragraph() {
    let mut scene = boxed("one two three four five six", "auto", 480.0, 0.0);
    scene.set("align", choice("justify"));
    let layout = scene.layout();
    let last = layout.lines.len() - 1;
    (0..last).for_each(|i| assert_near(ends(&layout, i)[1], 480.0, 0.01));
    assert!(ends(&layout, last)[1] < 470.0);
}

#[test]
fn only_the_first_line_of_a_paragraph_is_indented_and_has_space_above() {
    let mut scene = boxed("one two three\nfour", "auto", 420.0, 0.0);
    scene.set("indent", Number(40.0));
    scene.set("paragraph_spacing", Number(30.0));
    let layout = scene.layout();
    assert_eq!(rows(&layout), ["one two ", "three\n", "four"]);
    assert_eq!([0, 1, 2].map(|i| layout.lines[i].x), [40.0, 0.0, 40.0]);
    assert_near(layout.lines[1].y - layout.lines[0].y, 110.0, 1e-9);
    assert_near(layout.lines[2].y - layout.lines[1].y, 140.0, 1e-9);
}

#[test]
fn tracking_goes_between_letters_not_after_the_last() {
    let mut scene = Scene::new("abc");
    scene.set("ligatures", Value::Bool(false));
    let plain = scene.layout().size[0];
    scene.set("tracking", Number(100.0));
    assert_near(scene.layout().size[0], plain + 20.0, 1e-6);
}

#[test]
fn word_spacing_only_widens_spaces() {
    let mut scene = Scene::new("a b c");
    let plain = scene.layout().size[0];
    scene.set("word_spacing", Number(50.0));
    assert_near(scene.layout().size[0], plain + 100.0, 1e-6);
}

#[test]
fn an_empty_text_has_a_line_for_the_caret() {
    let layout = Scene::new("").layout();
    assert_eq!(layout.lines.len(), 1);
    assert!(layout.lines[0].ascent > 50.0 && layout.size[1] > 50.0);
}
