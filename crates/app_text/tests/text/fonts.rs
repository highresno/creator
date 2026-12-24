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
fn a_family_has_ready_made_styles_and_a_plain_one() {
    let fonts = Fonts::new();
    let family = Font::built_in().family;
    assert_eq!(fonts.families(), std::slice::from_ref(&family));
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
    assert_eq!(fonts.families().len(), 1);
}
