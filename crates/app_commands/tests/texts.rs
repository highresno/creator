//! New texts, and what moves their letters.

#![cfg(test)]

use app_commands::{App, Registry, Typed};
use app_project::{Family, Thing};

/// A new text he has written in. One he writes nothing in goes away again.
fn written(registry: &Registry) -> App {
    let mut app = App::default();
    registry.run("text.new", &mut app).unwrap();
    app.type_in(Typed::Write("Words".to_owned())).unwrap();
    app.end_typing().unwrap();
    app
}

#[test]
fn a_text_in_another_project_is_measured_anew() {
    let registry = Registry::default();
    let mut app = written(&registry);
    let first = app.layer_box(app.session.active.unwrap()).unwrap();
    let revision = app.store.revision();
    app.take_project(app_project::Store::default());
    registry.run("text.new", &mut app).unwrap();
    app.type_in(Typed::Write("Many more words".to_owned())).unwrap();
    app.end_typing().unwrap();
    assert_eq!(app.store.revision(), revision, "else this shows nothing");
    let other = app.layer_box(app.session.active.unwrap()).unwrap();
    assert!(other[2] - other[0] > first[2] - first[0]);
}

#[test]
fn a_new_text_stands_in_the_middle_of_the_comp() {
    let app = written(&Registry::default());
    let (eval, now) = (app.eval(), app.now().unwrap());
    let layer = app.session.active.unwrap();
    let picture = app_text::text_picture(&eval, &app.fonts, layer, now, false).unwrap();
    let box_ = picture.bounds();
    let [x, y] = eval.layer_matrix(layer, now).point([box_.center().x, box_.center().y]);
    assert!((x - 1920.0).abs() < 1.0 && (y - 1080.0).abs() < 1.0, "{x} {y}");
    let value = |param| eval.number(Thing::Layer(layer), param, now);
    assert_eq!((value("font_size"), value("axis_opsz")), (216.0, 144.0), "as far as the font goes");
}

#[test]
fn a_new_text_gets_the_optical_size_of_its_letters() {
    let registry = Registry::default();
    let mut app = App::default();
    registry.run("comp.new", &mut app).unwrap();
    let (place, comp) = (app.place(), app.session.comp.unwrap());
    app.store.edit("size", place, |e| e.comp(comp).map(|c| c.size = [1000, 1000])).unwrap();
    registry.run("text.new", &mut app).unwrap();
    let (eval, now) = (app.eval(), app.now().unwrap());
    let value = |param| eval.number(Thing::Layer(app.session.active.unwrap()), param, now);
    assert_eq!((value("font_size"), value("axis_opsz")), (100.0, 100.0));
}

#[test]
fn animating_goes_on_the_picked_animator_and_a_new_one_becomes_the_picked() {
    let registry = Registry::default();
    let animators = |app: &App| app.selected()[0].items.of(Family::Animator).len();
    let mut app = written(&registry);
    registry.run("text.animate_op", &mut app).unwrap();
    let first = app.session.parts.clone();
    registry.run("text.animate_pos", &mut app).unwrap();
    assert_eq!((animators(&app), &app.session.parts), (1, &first));
    registry.run("text.animate_pos", &mut app).unwrap();
    assert_eq!(animators(&app), 2);
    assert!(app.session.parts.is_disjoint(&first) && app.session.parts.len() == 1);
}
