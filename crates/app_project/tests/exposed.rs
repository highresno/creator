//! Values of a comp that are set by who shows it.

#![cfg(test)]

use app_project::{
    Address, CompId, Edit, EditError, Eval, LayerId, LayerKind, MediaFacts, MediaKind, Moment, Name, Place, Project,
    SOURCE_FILE, Span, Store, Thing, Value,
};
use app_time::{Fps, Frame};

struct Scene {
    store: Store,
    outer: CompId,
    inner: CompId,
    /// In the inner comp.
    solid: LayerId,
    /// Two that show the inner comp.
    shows: [LayerId; 2],
}

fn add(e: &mut Edit<'_>, comp: CompId, start: i64, kind: LayerKind) -> Result<LayerId, EditError> {
    let track = e.add_track(comp, None)?;
    e.add_layer(comp, track, Span { start: Frame(start), end: Frame(100) }, kind, Name::own("Sign"))
}

impl Scene {
    fn new() -> Self {
        let mut store = Store::default();
        let made = store.edit("test", Place::default(), |e| {
            let outer = e.add_comp(Name::own("Outer"), [400, 400], Fps::new(50, 1).unwrap(), Frame(200));
            let inner = e.add_comp(Name::own("Inner"), [200, 200], Fps::FPS_25, Frame(100));
            let solid = add(e, inner, 0, LayerKind::Solid)?;
            let one = add(e, outer, 0, LayerKind::Comp { comp: inner })?;
            let two = add(e, outer, 20, LayerKind::Comp { comp: inner })?;
            Ok((outer, inner, solid, [one, two]))
        });
        let (outer, inner, solid, shows) = made.unwrap();
        Self { store, outer, inner, solid, shows }
    }

    fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    fn project(&self) -> &Project {
        self.store.project()
    }

    fn key(&mut self, at: &Address, frame: i64, value: f64) {
        self.edit(|e| e.set_key(at, Frame(frame), &Value::Number(value)));
    }

    fn expose(&mut self, param: &str) -> String {
        let at = Address::layer(self.solid, param);
        self.edit(|e| e.expose(&at)).as_str().to_owned()
    }

    fn set(&mut self, at: &Address, value: f64) {
        self.edit(|e| e.change_value(at, Frame(0), &Value::Number(value), false));
    }

    /// The opacity of the solid on a frame of its own comp, seen through these layers from the outside in.
    fn seen(&self, through: &[LayerId], frame: i64) -> f64 {
        let eval = Eval::new(self.project());
        let _way: Vec<_> = through.iter().map(|l| eval.enter(*l)).collect();
        eval.number(Thing::Layer(self.solid), "opacity", Moment::new(self.inner, Frame(frame)))
    }
}

#[test]
fn each_who_shows_a_comp_sets_the_value_and_the_comp_keeps_its_own() {
    let mut s = Scene::new();
    let key = s.expose("opacity");
    let [one, two] = s.shows;
    assert_eq!(s.project().specs(Thing::Layer(one))[0].key, key, "it stands first");
    assert_eq!(s.seen(&[one], 0), 100.0);
    s.set(&Address::layer(one, &key), 40.0);
    assert_eq!([s.seen(&[one], 0), s.seen(&[two], 0), s.seen(&[], 0)], [40.0, 100.0, 100.0]);
    // Who has said nothing follows the comp, the other one does not.
    let inside = Address::layer(s.solid, "opacity");
    s.set(&inside, 70.0);
    assert_eq!([s.seen(&[one], 0), s.seen(&[two], 0), s.seen(&[], 0)], [40.0, 70.0, 70.0]);
    assert!(s.project().is_changed(&Address::layer(one, &key)));
    assert!(!s.project().is_changed(&Address::layer(two, &key)));
    // The range is that of the value.
    s.set(&Address::layer(one, &key), 400.0);
    assert_eq!(s.seen(&[one], 0), 100.0);
}

#[test]
fn keyframes_outside_are_in_the_time_outside_and_those_in_the_comp_count_until_then() {
    let mut s = Scene::new();
    let inside = Address::layer(s.solid, "opacity");
    s.key(&inside, 0, 0.0);
    s.key(&inside, 50, 100.0);
    let key = s.expose("opacity");
    let [_, two] = s.shows;
    assert_eq!(s.seen(&[two], 25), 50.0, "it moves as in the comp");
    // The second one begins on frame 20, and one frame inside is two outside.
    let outside = Address::layer(two, &key);
    s.key(&outside, 20, 10.0);
    s.key(&outside, 40, 30.0);
    assert_eq!([s.seen(&[two], 0), s.seen(&[two], 5), s.seen(&[two], 10)], [10.0, 20.0, 30.0]);
}

#[test]
fn a_value_goes_through_as_many_comps_as_it_is_set_from() {
    let mut s = Scene::new();
    let key = s.expose("opacity");
    let [one, _] = s.shows;
    let outer = s.outer;
    let (top, over) = s.edit(|e| {
        let top = e.add_comp(Name::own("Top"), [400, 400], Fps::new(50, 1).unwrap(), Frame(200));
        let layer = add(e, top, 0, LayerKind::Comp { comp: outer })?;
        let over = e.expose(&Address::layer(one, &key))?;
        Ok((layer, over))
    });
    s.set(&Address::layer(top, over.as_str()), 25.0);
    assert_eq!([s.seen(&[top, one], 0), s.seen(&[one], 0)], [25.0, 100.0]);
    // What the middle one says is what the top one starts with.
    s.set(&Address::layer(top, over.as_str()), 100.0);
    s.set(&Address::layer(one, &key), 60.0);
    assert_eq!([s.seen(&[top, one], 0), s.seen(&[one], 0)], [60.0, 60.0]);
}

#[test]
fn an_input_goes_with_what_it_stands_for_and_comes_back_with_undo() {
    let mut s = Scene::new();
    let key = s.expose("opacity");
    let (solid, one) = (s.solid, s.shows[0]);
    s.set(&Address::layer(one, &key), 40.0);
    s.edit(|e| e.remove(&[Thing::Layer(solid)], Frame(0)));
    assert!(s.project().comp(s.inner).unwrap().inputs.is_empty());
    assert!(s.project().layer(one).unwrap().params.get(&key).is_none());
    s.store.undo();
    assert_eq!(s.seen(&[one], 0), 40.0);
    let inner = s.inner;
    s.edit(|e| e.remove_exposed(inner, &key));
    assert_eq!(s.seen(&[one], 0), 100.0);
}

#[test]
fn another_file_can_be_put_where_one_is_and_only_there() {
    let mut s = Scene::new();
    let inner = s.inner;
    let facts = |size| MediaFacts { kind: MediaKind::Image, size, fps: None, seconds: 0.0, has_sound: false };
    let (picture, key, other) = s.edit(|e| {
        let media = e.add_media("a.png", "/a.png", facts([100, 100]));
        let other = e.add_media("b.png", "/b.png", facts([50, 100]));
        let picture = add(e, inner, 0, LayerKind::Image { media })?;
        Ok((picture, e.expose(&Address::layer(picture, SOURCE_FILE))?, other))
    });
    let [one, two] = s.shows;
    s.edit(|e| {
        let at = Address::layer(one, key.as_str());
        e.change_value(&at, Frame(0), &Value::Ref(Some(Thing::Media(other))), false)
    });
    let layer = s.project().layer(picture).unwrap().clone();
    let shown = |through| {
        let eval = Eval::new(s.project());
        eval.inside(through, || eval.media_of(&layer))
    };
    assert_eq!([shown(one), shown(two)], [Some(other), layer.kind.media()]);
}

#[test]
fn what_points_into_the_comp_or_is_drawn_by_hand_stays_inside() {
    let mut s = Scene::new();
    let solid = s.solid;
    for param in ["in_space", "nothing"] {
        let made = s.store.edit("test", Place::default(), |e| e.expose(&Address::layer(solid, param)));
        assert!(made.is_err(), "{param}");
    }
}

#[test]
fn what_a_layer_says_can_become_what_all_start_with() {
    let mut s = Scene::new();
    let key = s.expose("opacity");
    let [one, two] = s.shows;
    s.set(&Address::layer(one, &key), 40.0);
    s.edit(|e| e.push_exposed(one));
    assert_eq!([s.seen(&[], 0), s.seen(&[one], 0), s.seen(&[two], 0)], [40.0; 3]);
}
