use app_project::Value;
use app_project::content::StyledText;
use app_text::{replace, set_style, style_value};

const BIG: Value = Value::Number(300.0);

fn plain(text: &str) -> StyledText {
    StyledText { text: text.to_owned(), runs: Vec::new() }
}

/// `#` for every byte with a size of its own.
fn big(text: &StyledText) -> String {
    let covered: usize = text.runs.iter().map(|r| r.length).sum();
    assert!(text.runs.is_empty() || covered == text.text.len());
    (0..text.text.len()).map(|i| if style_value(text, i, "font_size").is_some() { '#' } else { '.' }).collect()
}

#[test]
fn a_style_goes_on_a_part_and_comes_off_again() {
    let text = set_style(&plain("abcdef"), 1..4, "font_size", Some(&BIG));
    assert_eq!(big(&text), ".###..");
    let text = set_style(&text, 2..6, "text_color", Some(&Value::Color([0.0; 4])));
    assert_eq!((big(&text).as_str(), text.runs.len()), (".###..", 4));
    let text = set_style(&text, 0..3, "font_size", None);
    assert_eq!(big(&text), "...#..");
    let text = set_style(&set_style(&text, 0..6, "font_size", None), 0..6, "text_color", None);
    assert_eq!(text, plain("abcdef"));
}

#[test]
fn new_letters_look_like_the_one_before_them() {
    let text = set_style(&plain("abcdef"), 1..4, "font_size", Some(&BIG));
    assert_eq!(big(&replace(&text, 4..4, "XY")), ".#####..");
    assert_eq!(big(&replace(&text, 1..1, "XY")), "...###..");
    assert_eq!(big(&replace(&text, 0..0, "X")), "..###..");
}

#[test]
fn typing_over_letters_keeps_the_look_of_the_first() {
    let text = set_style(&plain("abcdef"), 1..4, "font_size", Some(&BIG));
    let next = replace(&text, 3..5, "X");
    assert_eq!((next.text.as_str(), big(&next).as_str()), ("abcXf", ".###."));
    assert_eq!(replace(&text, 0..6, "").runs, []);
    assert_eq!(big(&replace(&text, 1..4, "")), "...");
}

#[test]
fn a_place_inside_a_character_never_splits_it() {
    let text = plain("a\u{e9}b");
    assert_eq!(replace(&text, 2..2, "x").text, "ax\u{e9}b");
    assert_eq!(replace(&text, 90..99, "x").text, "a\u{e9}bx");
    assert_eq!(big(&set_style(&text, 0..2, "font_size", Some(&BIG))), "#...");
}
