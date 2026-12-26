//! Comps that go between a project and his library, with all they are made of.

#![cfg(test)]

use app_project::graph::AssetLink;
use app_project::{
    Address, CompId, Driver, Edit, EditError, Eval, Expression, LayerId, LayerKind, MediaFacts, MediaKind, Moment,
    Name, Place, Project, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};

fn edit<T>(store: &mut Store, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
    store.edit("test", Place::default(), change).unwrap()
}

fn add(e: &mut Edit<'_>, comp: CompId, kind: LayerKind) -> Result<LayerId, EditError> {
    let track = e.add_track(comp, None)?;
    e.add_layer(comp, track, Span { start: Frame(0), end: Frame(50) }, kind, Name::own("Sign"))
}

fn link(version: &str) -> AssetLink {
    AssetLink { number: "a".into(), linked: true, version: version.into() }
}

fn follow(source: Address) -> Driver {
    Driver { component: None, source, source_component: None }
}

struct Made {
    store: Store,
    title: CompId,
    solid: LayerId,
    key: String,
}

/// A title with a picture, a comp in it, a value that follows another, and one that is exposed.
fn title() -> Made {
    let mut store = Store::default();
    let facts = MediaFacts { kind: MediaKind::Image, size: [100, 100], fps: None, seconds: 0.0, has_sound: false };
    let (title, solid, key) = edit(&mut store, |e| {
        e.add_comp(Name::own("Not this"), [100, 100], Fps::FPS_25, Frame(50));
        let inner = e.add_comp(Name::own("Logo"), [100, 100], Fps::FPS_25, Frame(50));
        let logo = e.add_media("logo.png", "C:/logo.png", facts);
        add(e, inner, LayerKind::Image { media: logo })?;
        let title = e.add_comp(Name::own("Title"), [200, 200], Fps::FPS_25, Frame(50));
        let shows = add(e, title, LayerKind::Comp { comp: inner })?;
        let solid = add(e, title, LayerKind::Solid)?;
        e.set_key(&Address::layer(solid, "opacity"), Frame(0), &Value::Number(0.0))?;
        e.set_key(&Address::layer(solid, "opacity"), Frame(10), &Value::Number(80.0))?;
        let source = Address::layer(solid, "opacity");
        e.prop(&Address::layer(shows, "opacity"))?.drivers = vec![follow(source)];
        e.layer(shows)?.parent = Some(solid);
        let key = e.expose(&Address::layer(solid, "rotation"))?;
        Ok((title, solid, key.as_str().to_owned()))
    });
    Made { store, title, solid, key }
}

fn comp(thing: Thing) -> CompId {
    let Thing::Comp(id) = thing else { panic!("a comp") };
    id
}

fn number(project: &Project, layer: LayerId, param: &str, frame: i64) -> f64 {
    let home = project.comp_of(Thing::Layer(layer)).unwrap().id;
    Eval::new(project).number(Thing::Layer(layer), param, Moment::new(home, Frame(frame)))
}

#[test]
fn a_comp_goes_to_another_project_with_what_it_is_made_of_and_nothing_else() {
    let made = title();
    let from = made.store.project();
    let mut other = title().store;
    let (comps, files) = (other.project().comps().count(), other.project().media().count());
    let came = comp(edit(&mut other, |e| e.bring(from, Thing::Comp(made.title))));
    let project = other.project();
    assert_eq!(project.comps().count(), comps + 2);
    assert_eq!(project.media().count(), files, "the file is there already");
    let home = project.comp(came).unwrap();
    let shows = home.layers().find(|l| l.shown_comp().is_some()).unwrap();
    let solid = home.layers().find(|l| l.kind == LayerKind::Solid).unwrap();
    assert_eq!(shows.parent, Some(solid.id));
    assert_eq!([0, 5, 10].map(|f| number(project, shows.id, "opacity", f)), [0.0, 40.0, 80.0]);
    assert_eq!(home.inputs[0].of, Address::layer(solid.id, "rotation"));
    assert_eq!(home.inputs[0].key.as_str(), made.key);
    // And back again it is the same.
    let mut empty = [Store::default(), Store::default()];
    let first = comp(edit(&mut empty[0], |e| e.bring(from, Thing::Comp(made.title))));
    let second = comp(edit(&mut empty[1], |e| e.bring(project, Thing::Comp(came))));
    assert_eq!(empty[0].project().comp(first), empty[1].project().comp(second));
}

#[test]
fn what_follows_something_outside_keeps_the_movement_it_had() {
    let mut made = title();
    let (title, solid) = (made.title, made.solid);
    let outside = edit(&mut made.store, |e| {
        let outer = e.add_comp(Name::own("Outer"), [100, 100], Fps::FPS_25, Frame(50));
        let layer = add(e, outer, LayerKind::Solid)?;
        let source = Address::layer(layer, "rotation");
        e.set_key(&source, Frame(0), &Value::Number(0.0))?;
        e.set_key(&source, Frame(20), &Value::Number(90.0))?;
        e.prop(&Address::layer(solid, "rotation"))?.drivers = vec![follow(source)];
        let mut code = Expression::new("1", vec![Some(Thing::Layer(layer))]);
        code.enabled = false;
        e.prop(&Address::layer(solid, "opacity"))?.expression = Some(code);
        Ok(layer)
    });
    let out = made.store.project().reaching_out(Thing::Comp(title));
    assert_eq!(out.len(), 2, "{out:?}");
    assert!(
        out.iter().all(|at| at.owner == Thing::Layer(solid)) && !out.iter().any(|at| at.owner == Thing::Layer(outside))
    );
    edit(&mut made.store, |e| e.cut_loose(Thing::Comp(title)));
    let project = made.store.project();
    assert_eq!([0, 10, 20].map(|f| number(project, solid, "rotation", f)), [0.0, 45.0, 90.0]);
    assert!(project.prop(&Address::layer(solid, "rotation")).unwrap().drivers.is_empty());
}

#[test]
fn a_linked_comp_is_locked_and_a_new_version_keeps_his_values() {
    let mut made = title();
    let kept = made.store.project().clone();
    let mut s = Store::default();
    let (linked, shows) = edit(&mut s, |e| {
        let linked = comp(e.bring_asset(&kept, Thing::Comp(made.title), link("1"))?);
        let again = comp(e.bring_asset(&kept, Thing::Comp(made.title), link("1"))?);
        assert_eq!(linked, again, "one version is there once");
        let outer = e.add_comp(Name::own("Outer"), [400, 400], Fps::FPS_25, Frame(50));
        let shows = [(); 2].map(|()| add(e, outer, LayerKind::Comp { comp: linked }).unwrap());
        Ok((linked, shows))
    });
    let own =
        |project: &Project| project.comp(linked).unwrap().layers().find(|l| l.kind == LayerKind::Solid).unwrap().id;
    let solid = own(s.project());
    let turn =
        |e: &mut Edit<'_>| e.change_value(&Address::layer(solid, "scale"), Frame(0), &Value::Pair([1.0, 1.0]), false);
    assert_eq!(s.edit("test", Place::default(), turn), Err(EditError::Linked));
    let at = Address::layer(shows[0], &made.key);
    edit(&mut s, |e| e.change_value(&at, Frame(0), &Value::Number(33.0), false));

    let (title, first) = (made.title, made.solid);
    edit(&mut made.store, |e| {
        e.prop(&Address::layer(first, "rotation"))?.base = Value::Number(5.0);
        add(e, title, LayerKind::Text)
    });
    let newer = made.store.project().clone();
    let comps = s.project().comps().count();
    edit(&mut s, |e| e.update_asset(Thing::Comp(linked), &newer, Thing::Comp(title), link("2")));
    let project = s.project();
    assert_eq!(project.comps().count(), comps, "what lay in the old one is gone");
    let home = project.comp(linked).unwrap();
    assert!(home.layers().any(|l| l.kind == LayerKind::Text) && home.asset == Some(link("2")));
    let says = shows.map(|l| project.layer(l).unwrap().params.get(&made.key).unwrap().base.clone());
    assert_eq!(says, [Value::Number(33.0), Value::Number(5.0)], "his own stays, the other follows");

    edit(&mut s, |e| e.link_asset(Thing::Comp(linked), false));
    let solid = own(s.project());
    edit(&mut s, |e| e.change_value(&Address::layer(solid, "scale"), Frame(0), &Value::Pair([1.0, 1.0]), false));
}
