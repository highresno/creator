//! A comp with one layer that has a graph on it.

use app_project::graph::{Flat, IN, NoPictures, Numbers, OUT, Socket};
use app_project::schema::GRAPH;
use app_project::{
    Address, Edit, EditError, Eval, Family, GraphId, ItemId, LayerId, LayerKind, Moment, Name, Place, Span, Store,
    Thing, Value,
};
use app_time::{Fps, Frame};

pub struct Scene {
    pub store: Store,
    pub layer: LayerId,
    pub effect: ItemId,
    pub graph: GraphId,
    pub start: ItemId,
    pub end: ItemId,
}

impl Scene {
    pub fn new() -> Self {
        let mut store = Store::default();
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(Name::own("Main"), [1920, 1080], Fps::FPS_25, Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            let span = Span { start: Frame(0), end: Frame(100) };
            let layer = e.add_layer(comp, track, span, LayerKind::Solid, Name::Source)?;
            let graph = e.new_graph(Name::own("Look"), Fps::FPS_25)?;
            let effect = e.add_item(Thing::Layer(layer), Family::Effect, "effect_nodes")?;
            e.item(effect)?.params.get_mut(GRAPH).unwrap().base = Value::Ref(Some(Thing::Graph(graph)));
            Ok((layer, effect, graph))
        });
        let (layer, effect, graph) = made.unwrap();
        let home = store.project().graph(graph).unwrap().clone();
        let [start, end] = ["in", "out"].map(|k| home.nodes().iter().find(|n| n.kind.as_str() == k).unwrap().id);
        Self { store, layer, effect, graph, start, end }
    }

    pub fn try_edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        self.store.edit("test", Place::default(), change)
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.try_edit(change).unwrap()
    }

    pub fn add(&mut self, kind: &str) -> ItemId {
        let graph = self.graph;
        self.edit(|e| e.add_node(graph, kind, [100.0, 50.0]))
    }

    /// `"key"`, or `"key.0"` for one number of a pair.
    pub fn wire(&mut self, from: (ItemId, &str), to: (ItemId, &str)) {
        self.try_wire(from, to).unwrap();
    }

    pub fn try_wire(&mut self, from: (ItemId, &str), to: (ItemId, &str)) -> Result<(), EditError> {
        let graph = self.graph;
        self.try_edit(|e| e.link(graph, &Socket::new(from.0, from.1), &Socket::new(to.0, to.1)))
    }

    pub fn set(&mut self, owner: ItemId, key: &str, value: Value) {
        self.edit(|e| e.change_value(&Address::new(Thing::Item(owner), key), Frame(0), &value, false));
    }

    pub fn number(&mut self, owner: ItemId, key: &str, value: f64) {
        self.set(owner, key, Value::Number(value));
    }

    pub fn home(&self) -> &app_project::Graph {
        self.store.project().graph(self.graph).unwrap()
    }

    /// What comes out of a node of the graph on the layer, at a frame.
    pub fn out_at(&self, node: ItemId, key: &str, frame: f64) -> f64 {
        let project = self.store.project();
        let eval = Eval::new(project).used_by(self.layer);
        let flat = Flat::new(project, self.effect, &Default::default()).unwrap();
        let comp = project.comp_of(Thing::Layer(self.layer)).unwrap().id;
        let numbers = Numbers::new(&flat, &eval, Moment { comp, frame });
        let source = flat.out_of(&app_project::graph::Spot::new(node), &app_project::ParamKey::new(key));
        numbers.carried(&source, &NoPictures).map_or(f64::NAN, |c| c.number())
    }

    pub fn out(&self, node: ItemId) -> f64 {
        self.out_at(node, OUT, 0.0)
    }

    /// The number that reaches the end of the graph through a value: the end is made a Math node by the test.
    pub fn arrives(&self, node: ItemId, key: &str) -> Option<Value> {
        let project = self.store.project();
        let eval = Eval::new(project).used_by(self.layer);
        let flat = Flat::new(project, self.effect, &Default::default()).unwrap();
        let comp = project.comp_of(Thing::Layer(self.layer)).unwrap().id;
        let numbers = Numbers::new(&flat, &eval, Moment { comp, frame: 0.0 });
        numbers.value(&app_project::graph::Spot::new(node), key, &NoPictures)
    }

    pub fn picture_goes_through(&self) -> bool {
        self.home().link_to(&Socket::new(self.end, IN)).is_some()
    }
}
