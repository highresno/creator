//! Two layers in a comp: `box_`, a solid with a blur, and `over`, above it.

use app_expr::Scripts;
use app_labels::text;
use app_project::{
    Address, CompId, Edit, EditError, Eval, Family, Fault, ItemId, LayerId, LayerKind, Moment, Name, Place, Span,
    Store, Thing, TrackId, Value,
};
use app_time::{Fps, Frame};

pub struct Scene {
    pub store: Store,
    pub comp: CompId,
    pub tracks: [TrackId; 2],
    pub box_: LayerId,
    pub over: LayerId,
    pub blur: ItemId,
}

impl Scene {
    pub fn new() -> Self {
        let mut store = Store::default();
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(250));
            let low = e.comp(comp)?.tracks[0].id;
            let high = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(250) };
            let box_ = e.add_layer(comp, low, span, LayerKind::Solid, Name::own("Box"))?;
            let over = e.add_layer(comp, high, span, LayerKind::Solid, Name::own("Over"))?;
            let blur = e.add_item(Thing::Layer(box_), Family::Effect, "gaussian_blur")?;
            Ok((comp, [low, high], box_, over, blur))
        });
        let (comp, tracks, box_, over, blur) = made.unwrap();
        Self { store, comp, tracks, box_, over, blur }
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    pub fn eval(&self) -> Eval<'_> {
        Eval::new(self.store.project()).with_expressions(&Scripts)
    }

    pub fn at(&self, layer: LayerId, param: &str) -> Address {
        Address::layer(layer, param)
    }

    pub fn write(&mut self, at: &Address, code: &str) {
        self.edit(|e| app_expr::set(e, at, code, None));
    }

    pub fn saved(&self, at: &Address) -> String {
        self.store.project().prop(at).unwrap().expression.as_ref().map_or(String::new(), |e| e.source.clone())
    }

    pub fn seen(&self, at: &Address) -> String {
        let project = self.store.project();
        project.prop(at).unwrap().expression.as_ref().map_or(String::new(), |e| app_expr::shown(project, e))
    }

    pub fn value(&self, at: &Address, frame: i64) -> Value {
        self.eval().on_frame(at, Frame(frame)).unwrap()
    }

    pub fn fault(&self, at: &Address, frame: i64) -> Option<Fault> {
        self.eval().fault(at, Moment::new(self.comp, Frame(frame)))
    }

    /// The numbers `code` gives for this value. Fails with the fault when it has one.
    pub fn try_run(&mut self, at: &Address, code: &str, frame: i64) -> Result<Vec<f64>, String> {
        self.write(at, code);
        match self.fault(at, frame) {
            Some(fault) => Err(fault.name().to_owned()),
            None => Ok(self.value(at, frame).numbers().to_vec()),
        }
    }

    pub fn run(&mut self, param: &str, code: &str, frame: i64) -> Vec<f64> {
        let at = self.at(self.box_, param);
        self.try_run(&at, code, frame).unwrap_or_else(|_| panic!("{code}: {:?}", self.fault(&at, frame)))
    }

    /// What is wrong with this code on the rotation of the box.
    pub fn wrong(&mut self, code: &str) -> String {
        let at = self.at(self.box_, "rotation");
        self.try_run(&at, code, 25).expect_err(code)
    }

    pub fn key(&mut self, at: &Address, frame: i64, value: Value) {
        self.edit(|e| e.change_value(at, Frame(frame), &value, true));
    }
}

pub fn quoted(key: &str) -> String {
    format!("\"{}\"", text(key))
}

pub fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}
