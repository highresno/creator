use crate::scene::{Scene, assert_near, choice, styled};
use app_geom::draw::{Ink, Mark, Side};
use app_project::Value::{self, Number};
use app_text::set_style;
use kurbo::Shape;

const RED: Value = Value::Color([1.0, 0.0, 0.0, 1.0]);

fn styled_scene(text: &str, range: std::ops::Range<usize>, param: &str, value: &Value) -> Scene {
    let mut scene = Scene::new(text);
    let text = set_style(&scene.text(), range, param, Some(value));
    scene.set("text", styled(text));
    scene
}

#[test]
fn letters_are_drawn_the_right_way_up_on_their_line() {
    let picture = Scene::new("H").picture(10);
    let [letter] = &picture.drawn[..] else { panic!("{:?}", picture.drawn) };
    let ink = letter.place.transform_rect_bbox(letter.outline.bounding_box());
    let line = &picture.layout.lines[0];
    assert_near(ink.y1, line.y, 0.5);
    assert_near(ink.y0, line.y - line.cap_height, 1.0);
    assert!(ink.x0 > 0.0 && ink.x1 < picture.layout.size[0]);
    assert_eq!((letter.mark, &letter.ink), (Mark::Fill, &Ink::Color([1.0; 4])));
}

#[test]
fn a_part_of_the_text_has_its_own_size_and_colour() {
    let picture = styled_scene("AAA", 1..2, "text_color", &RED).picture(10);
    let inks: Vec<_> = picture.drawn.iter().map(|d| d.ink == Ink::Color([1.0, 0.0, 0.0, 1.0])).collect();
    assert_eq!(inks, [false, true, false]);
    let layout = styled_scene("AAA", 1..2, "font_size", &Number(200.0)).layout();
    assert_near(layout.letters[1].advance, layout.letters[0].advance * 2.0, 1e-6);
    let plain = Scene::new("AAA").layout();
    assert_near(layout.lines[0].ascent, plain.lines[0].ascent * 2.0, 1e-6);
}

#[test]
fn a_heavier_axis_makes_wider_letters() {
    let light = Scene::new("mmm").layout().size[0];
    assert!(styled_scene("mmm", 0..3, "axis_wght", &Number(900.0)).layout().size[0] > light * 1.05);
}

#[test]
fn an_outside_stroke_is_behind_all_letters_and_the_others_are_on_top() {
    let mut scene = Scene::new("AB");
    scene.set("stroke_width", Number(4.0));
    let marks = |scene: &Scene| {
        let picture = scene.picture(10);
        let mark = |d: &app_geom::draw::Drawn| match d.mark {
            Mark::Fill => None,
            // How wide it is on the layer.
            Mark::Stroke(pen) => Some((pen.side, (pen.width * d.place.determinant().abs().sqrt()).round())),
        };
        picture.drawn.iter().map(mark).collect::<Vec<_>>()
    };
    let behind = Some((Side::Center, 8.0));
    assert_eq!(marks(&scene), [behind, behind, None, None]);
    scene.set("stroke_side", choice("center"));
    let on = Some((Side::Center, 4.0));
    assert_eq!(marks(&scene), [None, on, None, on]);
    scene.set("stroke_side", choice("inside"));
    let inside = Some((Side::Inside, 4.0));
    assert_eq!(marks(&scene), [None, inside, None, inside]);
}

#[test]
fn capitals_know_which_letters_they_came_from() {
    let mut scene = Scene::new("stra\u{df}e");
    scene.set("letter_case", choice("upper"));
    let layout = scene.layout();
    let sharp = layout.letters.iter().find(|l| l.range == (4..6)).unwrap();
    assert!(sharp.advance > layout.letters[0].advance * 1.8, "two letters S in one");
    assert_eq!(layout.letters.len(), 6);
    let mut capitals = Scene::new("STRASSE");
    assert_near(layout.size[0], capitals.layout().size[0], 1e-6);
    capitals.set("letter_case", choice("lower"));
    assert!(capitals.layout().size[0] < layout.size[0]);
}

#[test]
fn small_capitals_and_raised_letters_are_smaller() {
    let height = |param: &str, code: &str| {
        let mut scene = Scene::new("x");
        scene.set(param, choice(code));
        let picture = scene.picture(10);
        let drawn = &picture.drawn[0];
        let ink = drawn.place.transform_rect_bbox(drawn.outline.bounding_box());
        [ink.height(), picture.layout.lines[0].y - ink.y1]
    };
    let [big, small] = [height("letter_case", "upper"), height("letter_case", "small")];
    assert!(small[0] < big[0] * 0.9 && small[0] > big[0] * 0.6);
    let [normal, up, down] = ["normal", "super", "sub"].map(|code| height("script", code));
    assert_near(up[0], normal[0] * 0.6, 0.1);
    assert_near(up[1], 34.0, 1.0);
    assert_near(down[1], -16.0, 1.0);
}

#[test]
fn baseline_moves_letters_up_without_moving_the_line() {
    let mut scene = Scene::new("x");
    let at = |scene: &Scene| scene.picture(10).drawn[0].place.translation().y;
    let before = (at(&scene), scene.layout().lines[0].y);
    scene.set("baseline", Number(12.0));
    assert_near(at(&scene), before.0 - 12.0, 1e-9);
    assert_eq!(scene.layout().lines[0].y, before.1);
}

#[test]
fn kerning_and_font_features_can_be_turned_off_and_on() {
    let mut scene = Scene::new("AVAVAV");
    let kerned = scene.layout().size[0];
    scene.set("kerning", Value::Bool(false));
    assert!(scene.layout().size[0] > kerned + 1.0);
    // One the font does not have changes nothing.
    let plain = scene.layout().size[0];
    scene.set("features", Value::Tags(["zzzz".into()].into()));
    assert_eq!(scene.layout().size[0], plain);
}

/// `files/color.ttf` has two signs: a yellow square with a gradient over its right half, and one from an older kind of
/// font file with the colour of the text over its left half.
#[test]
fn a_sign_with_colours_of_its_own_keeps_them_and_moves_like_a_letter() {
    let mut scene = Scene::new("\u{1f600}\u{1f601}");
    assert!(scene.fonts.add_file(include_bytes!("../files/color.ttf").to_vec()).len() == 1);
    scene.set("text_color", RED);
    scene.set("stroke_width", Number(4.0));
    let picture = scene.picture(10);
    let boxes: Vec<_> = picture.drawn.iter().map(|d| d.place.transform_rect_bbox(d.outline.bounding_box())).collect();
    let sides: Vec<_> = boxes.iter().map(|b| [b.x0.round(), b.x1.round()]).collect();
    assert_eq!(sides, [[0.0, 100.0], [50.0, 100.0], [100.0, 200.0], [100.0, 150.0]], "and no line around them");
    let inks: Vec<_> = picture.drawn.iter().map(|d| d.ink.clone()).collect();
    let yellow = Ink::Color([1.0, 0.8, 0.0, 1.0]);
    assert_eq!([&inks[0], &inks[2], &inks[3]], [&yellow, &yellow, &Ink::Color([1.0, 0.0, 0.0, 1.0])]);
    // The gradient goes up with the letter: blue at the line it stands on, red and faint at the top.
    let Ink::Linear { from, to, stops } = &inks[1] else { panic!("{:?}", inks[1]) };
    let [low, high] = [from, to].map(|p| (picture.drawn[1].place * kurbo::Point::from((p[0], p[1]))).y);
    assert_near(low - high, 100.0, 1e-6);
    assert_near(low, picture.layout.lines[0].y, 1e-6);
    let found: Vec<_> = stops.iter().map(|s| (s.at, s.color[2], (s.color[3] * 10.0).round())).collect();
    assert_eq!(found, [(0.0, 1.0, 10.0), (1.0, 0.0, 5.0)]);
}
