//! Which drawing shows, and which one a stroke lands on.

use crate::stroke;
use app_paint::{around, drawing_at, new_drawing, paint};
use app_project::content::BrushStroke;
use app_project::{Address, LayerKind, Name, Place, Prop, Span, Store, Thing};
use app_time::{Fps, Frame};

const START: Frame = Frame(10);

struct Scene {
    store: Store,
    at: Address,
}

impl Scene {
    fn new() -> Self {
        let mut store = Store::default();
        let made = store.edit("setup", Place::default(), |e| {
            let name = Name::next("comp", std::iter::empty());
            let comp = e.add_comp(name.clone(), [100, 100], Fps::FPS_25, Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            e.add_layer(comp, track, Span { start: START, end: Frame(90) }, LayerKind::Paint, name)
        });
        Self { at: Address::new(Thing::Layer(made.unwrap()), "drawing"), store }
    }

    fn paint(&mut self, frame: i64, auto_key: bool) {
        self.put(frame, auto_key, stroke(&[[0.0, 0.0, 1.0]]));
    }

    fn put(&mut self, frame: i64, auto_key: bool, stroke: BrushStroke) {
        let at = self.at.clone();
        self.store.edit("paint", Place::default(), |e| paint(e, &at, Frame(frame), START, stroke, auto_key)).unwrap();
    }

    fn prop(&self) -> &Prop {
        self.store.project().prop(&self.at).unwrap()
    }

    /// How many strokes show on these frames. -1 = no drawing.
    fn strokes<const N: usize>(&self, frames: [i64; N]) -> [i64; N] {
        frames.map(|f| drawing_at(self.prop(), Frame(f)).map_or(-1, |d| d.strokes.len() as i64))
    }
}

#[test]
fn without_auto_key_everything_lands_on_one_drawing() {
    let mut scene = Scene::new();
    scene.paint(20, false);
    scene.paint(50, false);
    assert_eq!((scene.strokes([0, 20, 80]), scene.prop().keys.len()), ([2, 2, 2], 0));
}

#[test]
fn with_auto_key_every_frame_gets_its_own_drawing() {
    let mut scene = Scene::new();
    scene.paint(20, true);
    scene.paint(20, true);
    scene.paint(30, true);
    assert_eq!(scene.strokes([10, 20, 29, 30, 80]), [-1, 2, 2, 1, 1]);
    // Off again: on what shows, also between two drawings.
    scene.paint(25, false);
    assert_eq!(scene.strokes([20, 30]), [3, 1]);
    // Before the first drawing there is nothing to paint on, so it starts one.
    scene.paint(15, false);
    assert_eq!(scene.strokes([10, 15, 20]), [-1, 1, 3]);
}

#[test]
fn what_was_painted_before_stays_until_the_new_drawing() {
    let mut scene = Scene::new();
    scene.paint(20, false);
    scene.paint(40, true);
    assert_eq!(scene.strokes([10, 39, 40]), [1, 1, 1]);
    assert_eq!(scene.prop().keys[0].frame, START);
}

#[test]
fn the_eraser_works_on_a_copy() {
    let mut scene = Scene::new();
    scene.paint(20, true);
    scene.put(30, true, BrushStroke { erase: true, ..stroke(&[[0.0, 0.0, 1.0]]) });
    assert_eq!(scene.strokes([20, 30]), [1, 2]);
}

#[test]
fn a_drawing_can_be_empty_or_a_copy_and_its_neighbours_are_known() {
    let mut scene = Scene::new();
    scene.paint(20, false);
    let at = scene.at.clone();
    let copy = drawing_at(scene.prop(), Frame(20)).unwrap();
    let mut add = |frame, drawing| {
        scene.store.edit("add", Place::default(), |e| new_drawing(e, &at, Frame(frame), START, drawing)).unwrap();
    };
    add(30, Default::default());
    add(40, copy);
    assert_eq!(scene.strokes([10, 30, 40]), [1, 0, 1]);
    let near = |frame| around(scene.prop(), Frame(frame)).map(|d| d.map(|d| d.strokes.len()));
    assert_eq!(
        [near(5), near(12), near(35), near(50)],
        [[None, Some(1)], [None, Some(0)], [Some(1), Some(1)], [Some(0), None]]
    );
}
