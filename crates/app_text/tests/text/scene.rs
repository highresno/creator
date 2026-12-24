use app_project::content::StyledText;
use app_project::{Address, Eval, Family, ItemId, LayerId, LayerKind, Moment, Name, Place, Span, Store, Thing, Value};
use app_project::{Edit, EditError};
use app_text::{Fonts, Layout, TextPicture, add_change, layout, text_picture, text_values};
use app_time::{Fps, Frame};
use std::sync::Arc;

/// A comp with one text layer from frame 10 to 60.
pub struct Scene {
    pub store: Store,
    pub layer: LayerId,
    pub fonts: Fonts,
}

impl Scene {
    pub fn new(text: &str) -> Self {
        let mut store = Store::default();
        let name = |kind| Name::next(kind, std::iter::empty());
        let made = store.edit("setup", Place::default(), |e| {
            let comp = e.add_comp(name("comp"), [1000, 1000], Fps::FPS_25, Frame(100));
            let track = e.comp(comp)?.tracks[0].id;
            e.add_layer(comp, track, Span { start: Frame(10), end: Frame(60) }, LayerKind::Text, name("text"))
        });
        let mut scene = Self { layer: made.unwrap(), store, fonts: Fonts::new() };
        scene.set("text", styled(StyledText { text: text.to_owned(), runs: Vec::new() }));
        scene.set("font_size", Value::Number(100.0));
        scene
    }

    fn put(&mut self, owner: Thing, param: &str, value: Value) {
        let at = Address::new(owner, param);
        self.edit(|e| e.change_value(&at, Frame(10), &value, false));
    }

    pub fn set(&mut self, param: &str, value: Value) {
        self.put(Thing::Layer(self.layer), param, value);
    }

    pub fn text(&self) -> Arc<StyledText> {
        let at = Address::new(Thing::Layer(self.layer), "text");
        match self.store.project().value(&at, Frame(10)).unwrap() {
            Value::StyledText(text) => text,
            other => panic!("{other:?}"),
        }
    }

    pub fn animator(&mut self, values: &[(&str, Value)]) -> ItemId {
        let owner = Thing::Layer(self.layer);
        let made = self.store.edit("test", Place::default(), |e| e.add_item(owner, Family::Animator, "letters"));
        let item = made.unwrap();
        values.iter().for_each(|(param, value)| self.put(Thing::Item(item), param, value.clone()));
        item
    }

    pub fn set_item(&mut self, item: ItemId, param: &str, value: Value) {
        self.put(Thing::Item(item), param, value);
    }

    pub fn turn_off(&mut self, item: ItemId) {
        self.edit(|e| {
            e.item(item)?.enabled = false;
            Ok(())
        });
    }

    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Edit<'_>) -> Result<T, EditError>) -> T {
        self.store.edit("test", Place::default(), change).unwrap()
    }

    pub fn add_change(&mut self, animator: Option<ItemId>, what: &str) -> ItemId {
        let layer = self.layer;
        self.edit(|e| add_change(e, layer, animator, what, Frame(10)))
    }

    fn moment(&self, frame: i64) -> Moment {
        Moment::new(self.store.project().comps().next().unwrap().id, Frame(frame))
    }

    pub fn layout(&self) -> Layout {
        let eval = Eval::new(self.store.project());
        layout(&text_values(&eval, &self.fonts, self.layer, self.moment(10)).unwrap(), &self.fonts, false)
    }

    pub fn picture(&self, frame: i64) -> TextPicture {
        let eval = Eval::new(self.store.project());
        text_picture(&eval, &self.fonts, self.layer, self.moment(frame), false).unwrap()
    }
}

pub fn styled(text: StyledText) -> Value {
    Value::StyledText(Arc::new(text))
}

pub fn choice(code: &str) -> Value {
    Value::Choice(code.into())
}

pub fn assert_near(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} is not {b}");
}

/// The text on every line.
pub fn rows(layout: &Layout) -> Vec<&str> {
    layout.lines.iter().map(|l| &layout.text.text[l.range.clone()]).collect()
}
