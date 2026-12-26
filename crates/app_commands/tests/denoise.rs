//! Taking noise out of films: which layers it goes on, and its place among the effects.

#![cfg(test)]

use app_commands::{App, Registry};
use app_project::{Family, ItemId, LayerId, LayerKind, MediaFacts, MediaKind, Name, Span, Thing};
use app_time::{Fps, Frame};

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap();
}

fn why_not(app: &App) -> Option<&'static str> {
    Registry::default().why_not("effect.denoise", app).map(|why| why.0)
}

/// Two films and a solid.
fn app() -> (App, [LayerId; 2], LayerId) {
    let mut app = App::default();
    run(&mut app, "comp.new");
    run(&mut app, "layer.new_solid");
    let solid = app.session.active.unwrap();
    let (comp, track) = app.comp().map(|c| (c.id, c.tracks[0].id)).unwrap();
    let fps = Some(Fps::FPS_25);
    let facts = MediaFacts { kind: MediaKind::Video, size: [64, 36], fps, seconds: 4.0, has_sound: false };
    let films = app.store.edit("add", app.place(), |e| {
        let media = e.add_media("a", "/nowhere/a.mov", facts);
        let mut film = |start| {
            let span = Span { start: Frame(start), end: Frame(start + 10) };
            e.add_layer(comp, track, span, LayerKind::Video { media }, Name::Source)
        };
        Ok([film(9000)?, film(9020)?])
    });
    (app, films.unwrap(), solid)
}

fn effects(app: &App, layer: LayerId) -> Vec<(ItemId, String)> {
    let layer = app.store.project().layer(layer).unwrap();
    layer.items.of(Family::Effect).iter().map(|i| (i.id, i.kind.as_str().to_owned())).collect()
}

fn kinds(app: &App, layer: LayerId) -> Vec<String> {
    effects(app, layer).into_iter().map(|(_, kind)| kind).collect()
}

#[test]
fn it_goes_on_films_and_is_grey_without_one() {
    let (mut app, films, solid) = app();
    app.pick([solid]);
    assert_eq!(why_not(&app), Some("no_film_picked"));
    app.pick([films[0], solid, films[1]]);
    assert_eq!(why_not(&app), None);
    run(&mut app, "effect.denoise");
    assert_eq!([films[0], films[1]].map(|film| kinds(&app, film)), [["denoise"], ["denoise"]]);
    assert!(kinds(&app, solid).is_empty());
    run(&mut app, "edit.undo");
    assert!(films.iter().all(|film| kinds(&app, *film).is_empty()));
}

#[test]
fn it_stands_before_all_that_changes_the_picture() {
    let (mut app, [film, _], _) = app();
    app.pick([film]);
    for effect in ["effect.gaussian_blur", "effect.invert", "effect.denoise"] {
        run(&mut app, effect);
    }
    let order = ["denoise", "gaussian_blur", "invert"];
    assert_eq!(kinds(&app, film), order);
    let ids: Vec<_> = effects(&app, film).into_iter().map(|(id, _)| id).collect();
    // Dragged to the end of the list, it goes back by itself.
    app.store.edit("sort", app.place(), |e| e.sort_items(Thing::Layer(film), Family::Effect, &[1, 2, 0])).unwrap();
    assert_eq!(kinds(&app, film), order);
    app.session.parts = [ids[1]].into();

    let up = Registry::default().why_not("part.move_up", &app);
    assert!(up.is_some(), "the next one can not go before it");
}
