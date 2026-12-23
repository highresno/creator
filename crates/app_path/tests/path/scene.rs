use app_path::{Form, NewShape, VectorPicture, add_shape, vector_picture};
use app_project::content::{Contour, Path, PathPoint};
use app_project::{Address, Eval, ItemId, LayerId, LayerKind, Moment, Name, Place, Span, Store, Thing, Value};
use app_time::{Fps, Frame};
use kurbo::Shape;

/// A comp with one vector layer.
pub struct Scene {
    pub store: Store,
    pub layer: LayerId,
}

impl Scene {
    pub fn new() -> Self {
        let mut store = Store::default();
        let name = |kind| Name::next(kind, std::iter::empty());
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(name("comp"), [1000, 1000], Fps::FPS_25, Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            e.add_layer(comp, track, Span { start: Frame(0), end: Frame(100) }, LayerKind::Vector, name("vector"))
        });
        Self { layer: made.unwrap(), store }
    }

    pub fn edit<T>(
        &mut self,
        change: impl FnOnce(&mut app_project::Edit<'_>) -> Result<T, app_project::EditError>,
    ) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    pub fn add(&mut self, form: Form, position: [f64; 2], size: [f64; 2]) -> ItemId {
        self.add_new(NewShape { form, position, size, path: Path::default(), look: Vec::new() })
    }

    pub fn add_new(&mut self, new: NewShape) -> ItemId {
        let layer = Thing::Layer(self.layer);
        self.edit(|e| add_shape(e, layer, new))
    }

    pub fn set(&mut self, shape: ItemId, param: &str, value: Value) {
        self.edit(|e| e.change_value(&at(shape, param), Frame(0), &value, false));
    }

    pub fn key(&mut self, shape: ItemId, param: &str, frame: i64, value: Value) {
        self.edit(|e| e.change_value(&at(shape, param), Frame(frame), &value, true));
    }

    pub fn moment(&self, frame: i64) -> Moment {
        Moment::new(self.store.project().comps().next().unwrap().id, Frame(frame))
    }

    pub fn picture(&self, frame: i64) -> VectorPicture {
        vector_picture(&Eval::new(self.store.project()), Thing::Layer(self.layer), self.moment(frame), 0.05)
    }

    pub fn value(&self, shape: ItemId, param: &str, frame: i64) -> Value {
        self.store.project().value(&at(shape, param), Frame(frame)).unwrap()
    }
}

pub fn at(shape: ItemId, param: &str) -> Address {
    Address::new(Thing::Item(shape), param)
}

pub fn corner(x: f64, y: f64) -> PathPoint {
    PathPoint { at: [x, y], ..PathPoint::default() }
}

pub fn line(closed: bool, points: &[[f64; 2]]) -> Path {
    Path { contours: vec![Contour { closed, points: points.iter().map(|[x, y]| corner(*x, *y)).collect() }] }
}

/// How big the area is. Holes count minus.
pub fn area(path: &kurbo::BezPath) -> f64 {
    path.area().abs()
}

pub fn assert_near(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} is not {b}");
}
