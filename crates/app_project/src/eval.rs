//! What a value is at a moment. The ONE evaluator: fields, viewer, sound, thumbnails and export all ask here, so they
//! can not disagree.

use crate::{Address, CompId, Expression, LayerId, Project, Prop, Thing, Value};
use app_geom::Mat3;
use app_time::Frame;
use std::cell::RefCell;
use std::collections::HashMap;

/// The longest chain of values that follow each other.
pub(crate) const MAX_CHAIN: usize = 64;

/// A point in time of a comp. Fractions of a frame are allowed: motion blur and sound need them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    pub comp: CompId,
    pub frame: f64,
}

impl Moment {
    pub fn new(comp: CompId, frame: Frame) -> Self {
        Self { comp, frame: frame.0 as f64 }
    }
}

/// Runs the code he writes on values. Lives in `app_expr`; without one, expressions do nothing.
pub trait Expressions {
    /// `value` is what base, keys and drivers gave. `frame` counts in the rate of the owner. Ask `eval` for other
    /// values. `None` = the code failed; the value stays as it was.
    fn run(&self, eval: &Eval<'_>, at: &Address, code: &Expression, value: &Value, frame: f64) -> Option<Value>;
}

/// One picture's worth of answers. Make a new one for each picture; it remembers what it has worked out.
pub struct Eval<'a> {
    project: &'a Project,
    expressions: Option<&'a dyn Expressions>,
    /// The layer a shared graph is worked out for now.
    using: Option<LayerId>,
    known: RefCell<HashMap<(Address, u64), Value>>,
    /// Values being worked out now: an expression that asks for itself gets the value without the expression.
    busy: RefCell<Vec<Address>>,
}

impl<'a> Eval<'a> {
    pub fn new(project: &'a Project) -> Self {
        Self { project, expressions: None, using: None, known: RefCell::default(), busy: RefCell::default() }
    }

    #[must_use]
    pub fn with_expressions(mut self, expressions: &'a dyn Expressions) -> Self {
        self.expressions = Some(expressions);
        self
    }

    /// For a graph that is used by this layer: `thisLayer` in its expressions.
    #[must_use]
    pub fn used_by(&self, layer: LayerId) -> Self {
        Self { using: Some(layer), known: RefCell::default(), busy: RefCell::default(), ..*self }
    }

    pub fn project(&self) -> &'a Project {
        self.project
    }

    pub fn using(&self) -> Option<LayerId> {
        self.using
    }

    /// The value at a moment, whatever comp or graph it is in: time is converted when the rates differ.
    pub fn value(&self, at: &Address, moment: Moment) -> Option<Value> {
        self.at_frame(at, self.own_frame(at.owner, moment)?)
    }

    /// The same, on a frame of its own comp or graph.
    pub fn on_frame(&self, at: &Address, frame: Frame) -> Option<Value> {
        self.at_frame(at, frame.0 as f64)
    }

    /// For values that are always numbers. 0 when the value is not there.
    pub fn number(&self, owner: Thing, param: &str, moment: Moment) -> f64 {
        self.value(&Address::new(owner, param), moment).and_then(|v| v.number()).unwrap_or(0.0)
    }

    pub fn pair(&self, owner: Thing, param: &str, moment: Moment) -> [f64; 2] {
        self.value(&Address::new(owner, param), moment).and_then(|v| v.pair()).unwrap_or([0.0; 2])
    }

    /// From the layer's own picture to the comp, parents included. The ONE matrix for the picture, the handles in the
    /// viewer and what the pointer hits.
    pub fn layer_matrix(&self, layer: LayerId, moment: Moment) -> Mat3 {
        let mut matrix = Mat3::IDENTITY;
        let mut next = Some(layer);
        for _ in 0..=MAX_CHAIN {
            let Some(id) = next else { break };
            matrix = self.own_matrix(id, moment).after(&matrix);
            next = self.project.layer(id).and_then(|l| l.parent);
        }
        matrix
    }

    fn own_matrix(&self, layer: LayerId, moment: Moment) -> Mat3 {
        let owner = Thing::Layer(layer);
        if self.project.params(owner).is_none_or(|p| p.get("position").is_none()) {
            return Mat3::IDENTITY; // sound has no place
        }
        let pair = |param| self.pair(owner, param, moment);
        let ([ax, ay], scale) = (pair("anchor"), pair("scale").map(|s| s / 100.0));
        Mat3::moved(pair("position"))
            .after(&Mat3::rotated(self.number(owner, "rotation", moment)))
            .after(&Mat3::scaled(scale))
            .after(&Mat3::moved([-ax, -ay]))
    }

    /// `moment` as a frame of the comp or graph the thing is in.
    pub fn own_frame(&self, owner: Thing, moment: Moment) -> Option<f64> {
        if self.project.comp_of(owner).is_some_and(|c| c.id == moment.comp) {
            return Some(moment.frame);
        }
        let there = self.project.fps_of(owner)?;
        let here = self.project.comp(moment.comp)?.fps;
        Some(if there == here { moment.frame } else { moment.frame / here.per_second() * there.per_second() })
    }

    fn at_frame(&self, at: &Address, frame: f64) -> Option<Value> {
        let prop = self.project.prop(at)?;
        let code = prop.expression.as_ref().filter(|e| e.enabled).zip(self.expressions);
        if prop.drivers.is_empty() && code.is_none() {
            return Some(prop.keyed_value(frame));
        }
        let known = (at.clone(), frame.to_bits());
        if let Some(value) = self.known.borrow().get(&known) {
            return Some(value.clone());
        }
        let going_round = self.busy.borrow().contains(at) || self.busy.borrow().len() > MAX_CHAIN * 2;
        if going_round {
            return Some(prop.keyed_value(frame));
        }
        self.busy.borrow_mut().push(at.clone());
        let mut value = self.driven(at, prop, frame);
        if let Some((code, runner)) = code {
            let made = runner.run(self, at, code, &value, frame);
            value = made.and_then(|v| self.fitted(at, &v)).unwrap_or(value);
        }
        self.busy.borrow_mut().pop();
        self.known.borrow_mut().insert(known, value.clone());
        Some(value)
    }

    fn driven(&self, at: &Address, prop: &Prop, frame: f64) -> Value {
        let own = prop.keyed_value(frame);
        let driven = prop.drivers.iter().fold(own.clone(), |value, driver| {
            let Some(source) = self.source_value(at, &driver.source, frame) else { return value };
            let Some(to) = driver.component else { return if source.same_kind(&value) { source } else { value } };
            let from = usize::from(driver.source_component.unwrap_or(0));
            let Some(number) = source.numbers().get(from).copied() else { return value };
            value.map(|i, n| if i == usize::from(to) { number } else { n })
        });
        // A source may go where this value can not: rotation goes past 100, opacity does not.
        self.fitted(at, &driven).unwrap_or(own)
    }

    fn source_value(&self, at: &Address, source: &Address, frame: f64) -> Option<Value> {
        let (here, there) = (self.project.fps_of(at.owner)?, self.project.fps_of(source.owner)?);
        let frame = if here == there { frame } else { frame / here.per_second() * there.per_second() };
        self.at_frame(source, frame)
    }

    fn fitted(&self, at: &Address, value: &Value) -> Option<Value> {
        self.project.spec(at).map_or_else(|| Some(value.clone()), |spec| spec.accept(value))
    }
}
