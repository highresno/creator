//! What a value is at a moment. The ONE evaluator: fields, viewer, sound, thumbnails and export all ask here, so they
//! can not disagree.

use crate::exposed::{Through, Way};
use crate::schema::REFLECTION;
use crate::{
    Address, CompId, Expression, Layer, LayerId, LayerKind, MediaId, Project, Prop, SOURCE_FILE, Thing, Value,
};
use app_time::Frame;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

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

/// What the values of one layer, effect, shape ... are now. A value that is not there gives nothing: 0, off, no path.
#[derive(Clone, Copy)]
pub struct Values<'a> {
    eval: &'a Eval<'a>,
    owner: Thing,
    moment: Moment,
}

impl Values<'_> {
    pub fn get(&self, param: &str) -> Option<Value> {
        self.eval.value(&Address::new(self.owner, param), self.moment)
    }
    pub fn number(&self, param: &str) -> f64 {
        self.eval.number(self.owner, param, self.moment)
    }
    pub fn pair(&self, param: &str) -> [f64; 2] {
        self.eval.pair(self.owner, param, self.moment)
    }
    /// For what is kept in percent.
    pub fn share(&self, param: &str) -> f64 {
        self.number(param) / 100.0
    }
    pub fn is_on(&self, param: &str) -> bool {
        matches!(self.get(param), Some(Value::Bool(true)))
    }
    pub fn color(&self, param: &str) -> [f64; 4] {
        if let Some(Value::Color(c)) = self.get(param) { c } else { [0.0; 4] }
    }
    /// The code name of what is chosen.
    pub fn choice(&self, param: &str) -> Arc<str> {
        if let Some(Value::Choice(c)) = self.get(param) { c } else { "".into() }
    }
}

/// Runs the code he writes on values. Lives in `app_expr`; without one, expressions do nothing.
pub trait Expressions {
    /// `value` is what base, keys and drivers gave. `frame` counts in the rate of the owner. Ask `eval` for other
    /// values with [`Eval::ask`], and tell it about the work with [`Eval::spend`]. After a `Fault::Circle` or a
    /// `Fault::TooMuch` from either of them the code must stop with the same fault. On a fault the value stays as it was.
    fn run(&self, eval: &Eval<'_>, at: &Address, code: &Expression, value: &Value, frame: f64) -> Result<Value, Fault>;

    /// Left, top, right and bottom of a text, on a frame of its own comp. It takes a font to know.
    fn text_box(&self, _eval: &Eval<'_>, _layer: LayerId, _frame: f64) -> Option<[f64; 4]> {
        None
    }
}

/// What runs expressions, handed to whoever changes the project: then something that moves by code is where he sees it.
#[derive(Clone, Default)]
pub struct Runner(pub Option<std::sync::Arc<dyn Expressions + Send + Sync>>);

impl std::fmt::Debug for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple(stringify!(Runner)).field(&self.0.is_some()).finish()
    }
}

impl Runner {
    pub(crate) fn eval<'a>(&'a self, project: &'a Project) -> Eval<'a> {
        let eval = Eval::new(project);
        match &self.0 {
            Some(runner) => eval.with_expressions(runner.as_ref()),
            None => eval,
        }
    }
}

/// Why an expression has no result. What asked for its value has the same fault.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// It asks for itself, directly or through others.
    Circle,
    /// It never ends, or it is far too heavy.
    TooMuch,
    /// Something in the code: a code name for what is wrong, the word it is about and the line, counted from 1.
    Code { what: &'static str, detail: Arc<str>, line: Option<u32> },
}

impl Fault {
    pub fn code(what: &'static str, detail: &str) -> Self {
        Self::Code { what, detail: detail.into(), line: None }
    }

    /// The code name, for the text he sees: `fault.<name>` in `app_labels`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::TooMuch => "too_much",
            Self::Code { what, .. } => what,
        }
    }
}

/// What one value may cost, with all it asks for. Counted in steps of code and never in time, so a slow machine gives
/// the same picture as a fast one.
const MAX_WORK: u64 = 1_000_000;
const RUN_WORK: u64 = 200;
const ASK_WORK: u64 = 20;
const MAX_DEPTH: usize = MAX_CHAIN * 2;

/// A value on a frame, for a value in a shared graph the layer it is worked out for, and what its comp is seen through.
type Wanted = (Address, u64, Option<LayerId>, Way);

/// What is known about a value. Whatever is asked for first, the answer is the same: a circle fails for all in it and
/// all that ask for them, and the cost of a remembered value counts as if it was worked out again.
#[derive(Debug, Clone)]
struct Answer {
    /// `None` = it can not be told from here: the ones that asked must first find out about themselves.
    value: Option<Value>,
    fault: Option<Fault>,
    work: u64,
    depth: usize,
}

/// Answers that are kept from one [`Eval`] to the next. Only for the same project, with the same runner.
#[derive(Clone, Default)]
pub struct Memory(Rc<RefCell<HashMap<Wanted, Answer>>>);

/// So many times [`MAX_DEPTH`] a chain that is too long is followed down. One that goes back in time has no end.
const MOST_ROUNDS: usize = 8;

/// Answers a memory holds at most. Then it starts again.
const MOST_KNOWN: usize = 100_000;

struct Busy {
    wanted: Wanted,
    /// Its value without the expression, when that is known.
    plain: Option<Value>,
}

/// Where an [`Eval`] was before it went into a comp.
#[must_use]
pub struct Outside(Way);

/// One picture's worth of answers. Make a new one for each picture; it remembers what it has worked out.
pub struct Eval<'a> {
    project: &'a Project,
    expressions: Option<&'a dyn Expressions>,
    /// The layer a shared graph is worked out for now.
    using: Cell<Option<LayerId>>,
    /// The layers the comp being worked out is seen through.
    through: RefCell<Way>,
    known: Memory,
    /// Values being worked out now, each asked for by the one before it.
    busy: RefCell<Vec<Busy>>,
    /// Since the first of the busy ones began.
    work: Cell<u64>,
    /// How many were busy at most.
    deepest: Cell<usize>,
    /// The first one that was too far down a chain.
    too_deep: RefCell<Option<Wanted>>,
}

impl<'a> Eval<'a> {
    pub fn new(project: &'a Project) -> Self {
        Self {
            project,
            expressions: None,
            using: Cell::default(),
            through: RefCell::default(),
            known: Memory::default(),
            busy: RefCell::default(),
            work: Cell::default(),
            deepest: Cell::default(),
            too_deep: RefCell::default(),
        }
    }

    /// Goes on with what is already known. The memory must be of the same project and the same runner.
    #[must_use]
    pub fn remembering(mut self, memory: &Memory) -> Self {
        self.known = memory.clone();
        self
    }

    #[must_use]
    pub fn with_expressions(mut self, expressions: &'a dyn Expressions) -> Self {
        self.expressions = Some(expressions);
        self
    }

    /// For a graph that is used by this layer: `thisLayer` in its expressions.
    #[must_use]
    pub fn used_by(&self, layer: LayerId) -> Self {
        let through = RefCell::new(self.through.borrow().clone());
        Self { expressions: self.expressions, using: Cell::new(Some(layer)), through, ..Self::new(self.project) }
    }

    /// Does this inside the comp a layer shows: values there are what that layer says they are.
    pub fn inside<T>(&self, layer: LayerId, work: impl FnOnce() -> T) -> T {
        let outside = self.enter(layer);
        let made = work();
        self.leave(outside);
        made
    }

    /// The same for who can not say it as one piece of work: give what comes back to [`Eval::leave`].
    pub fn enter(&self, layer: LayerId) -> Outside {
        let out = self.through.borrow().clone();
        Outside(self.through.replace(Some(Arc::new(Through { layer, out }))))
    }

    pub fn leave(&self, outside: Outside) {
        self.through.replace(outside.0);
    }

    /// The file a layer shows: its own, or the one that who shows its comp has put there.
    pub fn media_of(&self, layer: &Layer) -> Option<MediaId> {
        let own = layer.kind.media();
        let at = Address::layer(layer.id, SOURCE_FILE);
        match own.and_then(|_| self.said_outside(&at, 0.0)).and_then(|answer| answer.value) {
            Some(Value::Ref(Some(Thing::Media(media)))) if self.project.media_item(media).is_some() => Some(media),
            _ => own,
        }
    }

    pub fn project(&self) -> &'a Project {
        self.project
    }

    pub fn using(&self) -> Option<LayerId> {
        self.using.get()
    }

    /// The layer a thing belongs to; for a part of a shared graph the layer it is worked out for now.
    pub fn layer_of(&self, thing: Thing) -> Option<LayerId> {
        match thing {
            Thing::Layer(id) => Some(id),
            Thing::Item(id) => self.layer_of(self.project.holder(id)?),
            Thing::Graph(_) => self.using.get(),
            _ => None,
        }
    }

    /// The value at a moment, whatever comp or graph it is in: time is converted when the rates differ.
    pub fn value(&self, at: &Address, moment: Moment) -> Option<Value> {
        self.shown(at, self.own_frame(at.owner, moment)?)
    }

    /// Why the expression on a value, or on one it asks for, gives nothing. `None` = all is well.
    pub fn fault(&self, at: &Address, moment: Moment) -> Option<Fault> {
        self.answer(at, self.own_frame(at.owner, moment)?)?.fault
    }

    /// The same, on a frame of its own comp or graph.
    pub fn on_frame(&self, at: &Address, frame: Frame) -> Option<Value> {
        self.shown(at, frame.0 as f64)
    }

    // ---------- for the code that runs expressions ----------

    /// A value for the expression on something of `here`. `frame` counts in the rate of `here`.
    pub fn ask(&self, here: Thing, at: &Address, frame: f64) -> Result<Value, Fault> {
        self.spend(ASK_WORK)?;
        let answer = self.seen_from(here, at, frame).ok_or_else(|| Fault::code("no_value", at.param.as_str()))?;
        match answer.fault {
            Some(fault) => Err(fault),
            None => answer.value.ok_or(Fault::Circle),
        }
    }

    /// The value from base, keys and drivers only: what an expression sees when it asks for its own value.
    pub fn ask_plain(&self, at: &Address, frame: f64) -> Result<Value, Fault> {
        self.spend(ASK_WORK)?;
        let prop = self.project.prop(at).ok_or_else(|| Fault::code("no_value", at.param.as_str()))?;
        let answer = self.driven(at, prop, frame);
        match answer.fault {
            Some(fault) => Err(fault),
            None => answer.value.ok_or(Fault::Circle),
        }
    }

    /// Counts steps of code.
    pub fn spend(&self, work: u64) -> Result<(), Fault> {
        self.work.set(self.work.get().saturating_add(work));
        if self.is_over() { Err(Fault::TooMuch) } else { Ok(()) }
    }

    /// How large a layer is by itself, on a frame of its own comp.
    pub fn layer_size(&self, layer: LayerId, frame: f64) -> Option<[f64; 2]> {
        self.layer_box(layer, frame).map(|[left, top, right, bottom]| [right - left, bottom - top])
    }

    /// Left, top, right and bottom of its own picture. Only letters may begin somewhere else than at 0, 0.
    pub(crate) fn layer_box(&self, layer: LayerId, frame: f64) -> Option<[f64; 4]> {
        let comp = self.project.comp_of(Thing::Layer(layer))?;
        let own = comp.layer(layer)?;
        if own.kind == LayerKind::Text {
            return self.expressions?.text_box(self, layer, frame);
        }
        let [w, h] = self.project.layer_size(comp, own);
        Some([0.0, 0.0, w, h])
    }

    /// How many steps are left.
    pub fn work_left(&self) -> u64 {
        MAX_WORK.saturating_sub(self.work.get())
    }

    /// For values that are always numbers. 0 when the value is not there.
    pub fn number(&self, owner: Thing, param: &str, moment: Moment) -> f64 {
        self.value(&Address::new(owner, param), moment).and_then(|v| v.number()).unwrap_or(0.0)
    }

    pub fn pair(&self, owner: Thing, param: &str, moment: Moment) -> [f64; 2] {
        self.value(&Address::new(owner, param), moment).and_then(|v| v.pair()).unwrap_or([0.0; 2])
    }

    /// All values of one thing at one moment, for code that needs many of them.
    pub fn values(&'a self, owner: Thing, moment: Moment) -> Values<'a> {
        Values { eval: self, owner, moment }
    }

    /// `moment` as a frame of the comp or graph the thing is in.
    pub fn own_frame(&self, owner: Thing, moment: Moment) -> Option<f64> {
        if self.project.comp_of(owner).is_some_and(|c| c.id == moment.comp) {
            return Some(moment.frame);
        }
        let there = self.project.fps_of(owner)?;
        let here = self.project.comp(moment.comp)?.fps;
        Some(here.carry(moment.frame, there))
    }

    fn shown(&self, at: &Address, frame: f64) -> Option<Value> {
        // Most reflections have no values of their own yet.
        if at.param.as_str().starts_with(REFLECTION) && self.project.prop(at).is_none() {
            return self.project.default_of(at);
        }
        self.answer(at, frame)?.value.or_else(|| self.project.prop(at).map(|p| p.keyed_value(frame)))
    }

    fn is_over(&self) -> bool {
        self.work.get() > MAX_WORK || self.deepest.get() > MAX_DEPTH
    }

    /// In a chain that is too long, those far down are not too deep themselves. They are worked out on their own right
    /// away: else each of the others would go all the way down again to find out the same.
    fn answer(&self, at: &Address, frame: f64) -> Option<Answer> {
        let answer = self.first_answer(at, frame);
        for _ in 0..MOST_ROUNDS {
            if !self.busy.borrow().is_empty() {
                break;
            }
            let Some((at, frame, using, through)) = self.too_deep.take() else { break };
            let before = self.using.replace(using);
            let outside = self.through.replace(through);
            self.first_answer(&at, f64::from_bits(frame));
            self.through.replace(outside);
            self.using.set(before);
        }
        if self.busy.borrow().is_empty() {
            self.too_deep.take();
        }
        answer
    }

    /// A value in a comp is what the layer it is seen through says, when that says anything. What a comp asks of another
    /// one is not seen through the same layers.
    fn first_answer(&self, at: &Address, frame: f64) -> Option<Answer> {
        if self.through.borrow().is_none() {
            return self.own_answer(at, frame);
        }
        let outside = self.through.borrow().clone();
        let seen = self.way_to(at.owner, &outside);
        self.through.replace(seen);
        let answer = self.said_outside(at, frame).or_else(|| self.own_answer(at, frame));
        self.through.replace(outside);
        answer
    }

    /// The part of the way that leads to the comp a thing is in. What belongs to no comp, a graph, is where it is used.
    fn way_to(&self, owner: Thing, way: &Way) -> Way {
        let mut way = way.clone();
        let Some(comp) = self.project.comp_of(owner) else { return way };
        while let Some(step) = &way {
            if self.project.layer(step.layer).is_some_and(|l| l.shown_comp() == Some(comp.id)) {
                break;
            }
            way = step.out.clone();
        }
        way
    }

    /// `frame` counts in the comp, and the layer that shows it has its keyframes in the time of the comp it is in.
    fn said_outside(&self, at: &Address, frame: f64) -> Option<Answer> {
        let step = self.through.borrow().clone()?;
        let layer = self.project.layer(step.layer)?;
        let (there, is_own) = self.project.said_outside(layer, at)?;
        let (inner, outer) = (self.project.comp_of(at.owner)?, self.project.comp_of(there.owner)?);
        let then = layer.frame_showing(inner.source_time_of(frame), outer.fps);
        let inside = self.through.replace(step.out.clone());
        // One further out may say something about a value this one leaves as it is.
        let answer = if is_own { self.first_answer(&there, then) } else { self.said_outside(&there, then) };
        self.through.replace(inside);
        let answer = answer?;
        let value = answer.value.as_ref().map(|v| self.fitted(at, v).unwrap_or_else(|| v.clone()));
        Some(Answer { value, ..answer })
    }

    fn own_answer(&self, at: &Address, frame: f64) -> Option<Answer> {
        let prop = self.project.prop(at)?;
        let code = prop.expression.as_ref().filter(|e| e.enabled).zip(self.expressions);
        if prop.drivers.is_empty() && code.is_none() {
            return Some(Answer { value: Some(prop.keyed_value(frame)), fault: None, work: 0, depth: 0 });
        }
        let using = if self.project.comp_of(at.owner).is_none() { self.using.get() } else { None };
        let wanted = (at.clone(), frame.to_bits(), using, self.through.borrow().clone());
        let level = self.busy.borrow().len();
        if level == 0 {
            self.work.set(0);
            self.deepest.set(0);
        }
        let known = self.known.0.borrow().get(&wanted).cloned();
        if let Some(answer) = known {
            self.work.set(self.work.get().saturating_add(answer.work));
            self.deepest.set(self.deepest.get().max(level + answer.depth));
            return Some(if level > 0 && self.is_over() { Answer::unknown(Fault::TooMuch) } else { answer });
        }
        if let Some(open) = self.busy.borrow().iter().find(|b| b.wanted == wanted) {
            return Some(Answer { value: open.plain.clone(), ..Answer::unknown(Fault::Circle) });
        }
        if level == MAX_DEPTH {
            self.too_deep.borrow_mut().get_or_insert_with(|| wanted.clone());
        }
        let (work, deepest) = (self.work.get(), self.deepest.replace(level + 1));
        self.busy.borrow_mut().push(Busy { wanted: wanted.clone(), plain: None });
        let mut answer = self.worked_out(at, prop, code, frame);
        self.busy.borrow_mut().pop();
        answer.work = self.work.get() - work;
        answer.depth = self.deepest.get() - level;
        self.deepest.set(deepest.max(self.deepest.get()));
        if answer.fault == Some(Fault::TooMuch) && answer.value.is_none() {
            // Too much for this value itself, or only for the one that asked?
            if answer.work <= MAX_WORK && answer.depth <= MAX_DEPTH {
                return Some(answer);
            }
            answer.value = Some(prop.keyed_value(frame));
        }
        if answer.value.is_some() {
            let mut known = self.known.0.borrow_mut();
            if known.len() >= MOST_KNOWN {
                known.clear();
            }
            known.insert(wanted, answer.clone());
        }
        Some(answer)
    }

    fn worked_out(
        &self,
        at: &Address,
        prop: &Prop,
        code: Option<(&Expression, &dyn Expressions)>,
        frame: f64,
    ) -> Answer {
        if self.is_over() {
            return Answer::unknown(Fault::TooMuch);
        }
        let plain = self.driven(at, prop, frame);
        let (Some((code, runner)), None, Some(value)) = (code, &plain.fault, &plain.value) else { return plain };
        if let Some(own) = self.busy.borrow_mut().last_mut() {
            own.plain = Some(value.clone());
        }
        let made = self.spend(RUN_WORK).and_then(|()| runner.run(self, at, code, value, frame));
        let made = made.and_then(|v| self.fitted(at, &v).ok_or_else(|| Fault::code("wrong_kind", at.param.as_str())));
        match made {
            // Whatever the code made of it, too much is too much.
            _ if self.is_over() => Answer::unknown(Fault::TooMuch),
            Ok(value) => Answer { value: Some(value), ..plain },
            Err(fault) => Answer { fault: Some(fault), ..plain },
        }
    }

    fn driven(&self, at: &Address, prop: &Prop, frame: f64) -> Answer {
        let own = prop.keyed_value(frame);
        let (mut value, mut fault) = (own.clone(), None);
        for driver in &prop.drivers {
            let Some(source) = self.seen_from(at.owner, &driver.source, frame) else { continue };
            let Some(from) = source.value else { return source };
            fault = fault.or(source.fault);
            value = driver.put(&value, from);
        }
        // A source may go where this value can not: rotation goes past 100, opacity does not.
        Answer { value: self.fitted(at, &value).or(Some(own)), fault, work: 0, depth: 0 }
    }

    /// `frame` counts in the rate of `here`.
    fn seen_from(&self, here: Thing, at: &Address, frame: f64) -> Option<Answer> {
        let (from, to) = (self.project.fps_of(here)?, self.project.fps_of(at.owner)?);
        let frame = from.carry(frame, to);
        let before = self.using.replace(self.layer_of(here));
        let answer = self.answer(at, frame);
        self.using.set(before);
        answer
    }

    fn fitted(&self, at: &Address, value: &Value) -> Option<Value> {
        self.project.spec(at).map_or_else(|| Some(value.clone()), |spec| spec.accept(value))
    }
}

impl Answer {
    fn unknown(fault: Fault) -> Self {
        Self { value: None, fault: Some(fault), work: 0, depth: 0 }
    }
}
