use crate::scene::Scene;
use app_project::Value;
use app_project::content::{Font, FontAxis};
use app_text::Fonts;
use std::sync::Arc;

#[test]
fn the_project_file_knows_the_built_in_font_as_it_is() {
    let fonts = Fonts::new();
    let font = Font::built_in();
    assert!(!fonts.is_missing(&font));
    assert_eq!(fonts.face(&font).unwrap().font, font);
}

#[test]
fn a_font_that_is_not_here_is_shown_with_the_built_in_one() {
    let fonts = Fonts::new();
    let gone =
        Font { family: "Gone".into(), style: "Bold".into(), key: "Gone-Bold".into(), axes: Vec::<FontAxis>::new() };
    assert!(fonts.is_missing(&gone));
    assert_eq!(fonts.face(&gone).unwrap().font.key, Font::built_in().key);
    let mut scene = Scene::new("Hello");
    let known = scene.layout().size;
    scene.set("font", Value::Font(Arc::new(gone)));
    assert_eq!(scene.layout().size, known);
}

#[test]
fn a_letter_the_built_in_font_lacks_is_not_taken_from_the_one_for_new_texts() {
    let fonts = Fonts::new();
    let new = fonts.for_new_text().unwrap();
    assert_eq!((new.family.as_str(), fonts.is_missing(&new)), ("Magnus Sans", false));
    let mut scene = Scene::new("\u{2318}");
    let missing = scene.layout().size;
    scene.set("font", Value::Font(new));
    assert_ne!(scene.layout().size, missing);
}

#[test]
fn a_family_has_ready_made_styles_and_a_plain_one() {
    let fonts = Fonts::new();
    let family = Font::built_in().family;
    assert_eq!(fonts.families(), [family.as_str(), "Magnus Sans"]);
    let styles = fonts.styles(&family);
    assert!(styles.iter().any(|s| s.name == "Bold"));
    let bold = styles.iter().find(|s| s.name == "Bold").unwrap();
    let face = fonts.face(&bold.font).unwrap();
    let weight = |axis: &FontAxis| bold.axes.iter().find(|(tag, _)| *tag == axis.tag).map(|(_, n)| *n);
    assert_eq!(face.style_name(weight), Some("Bold"));
    assert_eq!(fonts.plain_style(&family).unwrap().name, "Regular");
}

#[test]
fn a_file_that_is_no_font_adds_nothing() {
    let mut fonts = Fonts::new();
    assert!(fonts.add_file(b"not a font".to_vec()).is_empty());
    assert_eq!(fonts.families().len(), 2);
}

/// `files/joined.ttf` has one Arabic letter: 1000 wide alone, 300 first in a word, 200 in the middle and 600 last.
#[test]
fn letters_from_another_font_are_joined_to_each_other() {
    let mut scene = Scene::new("\u{628}\u{628}\u{628} \u{628}");
    assert!(scene.fonts.add_file(include_bytes!("../files/joined.ttf").to_vec()).len() == 1);
    let layout = scene.layout();
    let wide: Vec<_> = layout.letters.iter().filter(|l| !l.is_space).map(|l| l.advance).collect();
    let alone = wide[3];
    assert_eq!(wide.iter().map(|w| (w / alone * 10.0).round()).collect::<Vec<_>>(), [3.0, 2.0, 6.0, 10.0]);
    assert_eq!(layout.letters.iter().map(|l| l.range.clone()).collect::<Vec<_>>(), [0..2, 2..4, 4..6, 6..7, 7..9]);
}
