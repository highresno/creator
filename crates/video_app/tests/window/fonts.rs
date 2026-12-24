//! The font of a text in Properties, and values that point at something.

use crate::bench::Bench;
use app_commands::Letters;
use app_project::{Address, Name, Thing, Value};
use egui::{Key, Modifiers};

const FONT: [f32; 2] = [1540.0, 174.0];
const STYLE: [f32; 2] = [1540.0, 208.0];

fn text() -> Bench {
    let mut bench = Bench::with(&["text.new"]);
    bench.press(1300.0, 189.0);
    bench
}

fn at(bench: &mut Bench, param: &str) -> Address {
    Address::layer(bench.window().desk.app.session.active.unwrap(), param)
}

fn weight(bench: &mut Bench) -> Option<f64> {
    let at = at(bench, "axis_wght");
    bench.window().desk.app.value_now(&at)?.number()
}

#[test]
fn a_style_sets_the_axes_of_its_font_and_is_shown_before_it_is_chosen() {
    let mut bench = text();
    bench.picture("text_values");
    bench.press(STYLE[0], STYLE[1]);
    bench.write("bold");
    bench.picture("styles");
    bench.key(Modifiers::NONE, Key::Enter);
    assert!(weight(&mut bench) >= Some(700.0), "{:?}", weight(&mut bench));
    bench.key(Modifiers::CTRL, Key::Z);
    assert_eq!(weight(&mut bench), Some(400.0));
}

#[test]
fn the_list_of_fonts_changes_nothing_until_he_clicks() {
    let mut bench = text();
    bench.press(FONT[0], FONT[1]);
    bench.picture("fonts");
    bench.key(Modifiers::NONE, Key::Escape);
    let font = at(&mut bench, "font");
    let app = &bench.window().desk.app;
    assert!(app.is_as_new(&font) && !app.store.is_dragging());
}

#[test]
fn a_font_that_is_not_here_keeps_its_name() {
    let mut bench = text();
    let font = at(&mut bench, "font");
    let gone = |was: &Value| match was {
        Value::Font(font) => {
            let mut font = (**font).clone();
            (font.family, font.key) = ("Nowhere Sans".to_owned(), "NowhereSans".to_owned());
            Value::Font(font.into())
        }
        other => other.clone(),
    };
    bench.window().desk.app.set_value(&font, gone).unwrap();
    bench.point(FONT[0], FONT[1]);
    for _ in 0..4 {
        bench.settle();
    }
    bench.picture("font_missing");
}

#[test]
fn marked_letters_get_their_own_values() {
    let mut bench = text();
    let (words, size) = (at(&mut bench, "text"), at(&mut bench, "font_size"));
    let Thing::Layer(layer) = words.owner else { panic!("no layer") };
    let typed = app_project::content::StyledText { text: "One two".to_owned(), runs: Vec::new() };
    let app = &mut bench.window().desk.app;
    app.set_value(&words, |_| Value::StyledText(typed.clone().into())).unwrap();
    app.session.letters = Some(Letters { layer, range: 4..7 });
    bench.settle();
    bench.press(1540.0, 242.0);
    bench.write("90");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.picture("letters");
    let app = &mut bench.window().desk.app;
    assert_eq!(app.value_now(&size), Some(Value::Number(90.0)));
    app.session.letters = None;
    assert_eq!(app.value_now(&size), Some(Value::Number(216.0)));
}

#[test]
fn a_mask_is_chosen_from_a_list_of_those_in_the_comp() {
    let mut bench = Bench::with(&["layer.new_solid", "effect.gaussian_blur"]);
    let app = &mut bench.window().desk.app;
    let (comp, layer) = (app.session.comp.unwrap(), app.session.active.unwrap());
    let blur = app.store.project().layer(layer).unwrap().items.all().next().unwrap().1.id;
    let place = app.place();
    let made = app.store.edit("mask", place, |e| e.add_mask(comp, Name::own("Sky"), None)).unwrap();
    bench.settle();
    bench.press(1540.0, 473.0);
    bench.write("sky");
    bench.picture("masks");
    bench.key(Modifiers::NONE, Key::Enter);
    let mask = Address::new(Thing::Item(blur), "mask");
    assert_eq!(bench.window().desk.app.value_now(&mask), Some(Value::Ref(Some(Thing::Mask(made)))));
    bench.picture("mask_field");
}
