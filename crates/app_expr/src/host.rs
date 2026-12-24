//! What the engine can ask the app while an expression runs. Every function here is a word of `h` in `language.js`.

use crate::names::{self, Named, WORD};
use crate::written::fault_text;
use app_project::{
    Address, AnyId, BinId, Comp, CompId, Eval, Family, Fault, GraphId, ItemId, Layer, LayerId, MaskId, Project,
    SmartBinId, Thing, Value,
};
use rquickjs::function::Constructor;
use rquickjs::{Array, Ctx, Exception, Function, IntoJs, Null, Object, Value as Js};
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The last net, for work inside the engine that is not counted in steps. No real expression comes near it.
const LONGEST: Duration = Duration::from_secs(5);

/// What it costs to measure a layer: a text is set with its font for it.
const MEASURE_WORK: u64 = 500;

/// Before the place in `refs` of what is meant.
const REF: char = '\u{2}';

/// One run of one expression.
pub struct Run<'a> {
    pub eval: &'a Eval<'a>,
    pub at: &'a Address,
    pub refs: &'a [Option<Thing>],
    pub frame: f64,
    layer: Option<LayerId>,
    comp: Option<CompId>,
    began: Instant,
    faults: RefCell<Vec<Fault>>,
    /// He can catch an error, but not this one.
    end: RefCell<Option<Fault>>,
    polls: Cell<u32>,
    /// Stopped in the middle of something, not between two steps.
    pub cut_off: Cell<bool>,
}

scoped_tls_hkt::scoped_thread_local!(static RUN: for<'a> &'a Run<'a>);

type JsResult<T> = rquickjs::Result<T>;

impl<'a> Run<'a> {
    pub fn new(eval: &'a Eval<'a>, at: &'a Address, refs: &'a [Option<Thing>], frame: f64) -> Self {
        let layer = eval.layer_of(at.owner);
        let comp = eval.project().comp_of(layer.map_or(at.owner, Thing::Layer)).map(|c| c.id);
        let (faults, end) = (RefCell::default(), RefCell::default());
        let (polls, cut_off) = (Cell::default(), Cell::default());
        Self { eval, at, refs, frame, layer, comp, began: Instant::now(), faults, end, polls, cut_off }
    }

    /// While `inside` goes on, the functions below work for this run.
    pub fn during<T>(&self, inside: impl FnOnce() -> T) -> T {
        RUN.set(self, inside)
    }

    pub fn ended(&self) -> Option<Fault> {
        self.end.borrow().clone()
    }

    /// The fault behind an error with this message, if it is one of ours.
    pub fn fault_of(&self, message: &str) -> Option<Fault> {
        self.faults.borrow().iter().find(|f| fault_text(f) == message).cloned()
    }

    fn project(&self) -> &'a Project {
        self.eval.project()
    }

    fn throw(&self, ctx: &Ctx<'_>, fault: Fault) -> rquickjs::Error {
        if matches!(fault, Fault::Circle | Fault::TooMuch) {
            self.end.borrow_mut().get_or_insert(fault.clone());
        }
        let message = fault_text(&fault);
        let mut faults = self.faults.borrow_mut();
        if !faults.contains(&fault) {
            faults.push(fault);
        }
        // Made the way his own code would: what the engine's errors come from is locked.
        let error = ctx.globals().get::<_, Constructor<'_>>("Error").and_then(|e| e.construct::<_, Js<'_>>((message,)));
        error.map_or_else(|e| e, |error| ctx.throw(error))
    }

    /// More than a value may cost, whatever the count of steps says.
    fn too_much(&self) -> Fault {
        let _ = self.eval.spend(self.eval.work_left().saturating_add(1));
        Fault::TooMuch
    }

    fn step_count(&self, left: f64) -> Result<(), Fault> {
        if let Some(fault) = self.ended() {
            return Err(fault);
        }
        let used = self.eval.work_left() as f64 - left;
        self.eval.spend(used.max(0.0) as u64)
    }

    fn ask(&self, owner: &str, key: &str, frame: f64, left: f64) -> Result<(f64, Value), Fault> {
        self.step_count(left)?;
        let at = Address::new(self.thing(owner)?, key);
        let real = if frame.is_finite() { frame } else { return Err(Fault::code("not_a_number", "")) };
        let value = match at == *self.at {
            true => self.eval.ask_plain(&at, real),
            false => self.eval.ask(self.at.owner, &at, real),
        };
        Ok((self.eval.work_left() as f64, value?))
    }

    fn thing(&self, id: &str) -> Result<Thing, Fault> {
        from_text(id).ok_or_else(|| Fault::code("gone", ""))
    }

    fn find(&self, kind: &str, inside: Option<&str>, wanted: &Wanted) -> Result<Thing, Fault> {
        let project = self.project();
        let list = match (kind, inside.map(|i| self.thing(i)).transpose()?) {
            ("comp", _) => names::comps(project),
            ("graph", _) => names::graphs(project),
            ("layer", Some(Thing::Comp(id))) => {
                let comp = project.comp(id).ok_or_else(|| Fault::code("gone", ""))?;
                if let Wanted::Place(n) = wanted {
                    let found = n.checked_sub(1).and_then(|n| comp.draw_order().into_iter().rev().nth(n));
                    return found.map(|l| Thing::Layer(l.id)).ok_or_else(|| Fault::code("no_layer", &n.to_string()));
                }
                names::layers(project, comp)
            }
            ("mask", Some(Thing::Comp(id))) => project.comp(id).map_or(Vec::new(), |c| names::masks(project, c)),
            (_, Some(holder)) => {
                let family = Family::ALL.into_iter().find(|f| f.code() == kind);
                family.map_or(Vec::new(), |f| names::parts(project, holder, f))
            }
            (_, None) => Vec::new(),
        };
        let missing = |detail: &str| Fault::code(missing(kind), detail);
        match wanted {
            Wanted::Nothing => Err(Fault::code("gone", "")),
            Wanted::Place(n) => {
                n.checked_sub(1).and_then(|n| list.get(n)).map(|n| n.what).ok_or_else(|| missing(&n.to_string()))
            }
            Wanted::Name(name) => match name.strip_prefix(REF) {
                Some(place) => self.meant(place),
                None => names::find(&list, name).map(|n: &Named<Thing>| n.what).ok_or_else(|| missing(&seen(name))),
            },
        }
    }

    /// The name something has now, for a name in the code that is looked up while it runs.
    fn said(&self, what: &str) -> Result<String, Fault> {
        match what.strip_prefix(WORD) {
            Some(word) => Ok(app_labels::text(word).to_owned()),
            None => Ok(names::unique_name(self.project(), self.meant(what.trim_start_matches(REF))?)),
        }
    }

    fn meant(&self, place: &str) -> Result<Thing, Fault> {
        let thing = place.parse::<usize>().ok().and_then(|n| self.refs.get(n).copied().flatten());
        thing.ok_or_else(|| Fault::code("gone", ""))
    }

    /// The code name of a value and what sort of thing it is in the code.
    fn param(&self, owner: &str, wanted: &Wanted) -> Result<(String, &'static str), Fault> {
        let (owner, project) = (self.thing(owner)?, self.project());
        let (key, said) = match wanted {
            Wanted::Name(name) => (names::find_value(project, owner, name), seen(name)),
            Wanted::Place(n) => (names::nth_value(project, owner, *n), n.to_string()),
            Wanted::Nothing => (None, String::new()),
        };
        let key = key.ok_or_else(|| Fault::code("no_value", &said))?;
        let kind = self.sort_of(&Address::new(owner, &key)).ok_or_else(|| Fault::code("not_readable", &said))?;
        Ok((key, kind))
    }

    fn sort_of(&self, at: &Address) -> Option<&'static str> {
        sort_in_code(&self.project().prop(at)?.base)
    }

    /// The frames of the keys, in the rate of the value the code is on.
    fn keys(&self, owner: &str, key: &str) -> Result<Vec<f64>, Fault> {
        let (at, project) = (Address::new(self.thing(owner)?, key), self.project());
        let rate = |thing| project.fps_of(thing);
        let (Some(prop), Some(there), Some(here)) = (project.prop(&at), rate(at.owner), rate(self.at.owner)) else {
            return Ok(Vec::new());
        };
        Ok(prop.keys.iter().map(|k| there.carry(k.frame.0 as f64, here)).collect())
    }

    /// Is it there now, and not turned off?
    fn is_active(&self, comp: &Comp, layer: &Layer) -> bool {
        let here = self.project().fps_of(self.at.owner).unwrap_or(comp.fps);
        layer.span.holds(here.carry(self.frame, comp.fps)) && !comp.is_muted(layer)
    }

    fn fact(&self, id: &str, what: &str) -> Result<Fact, Fault> {
        let (thing, project) = (self.thing(id)?, self.project());
        let comp = project.comp_of(thing).ok_or_else(|| Fault::code("gone", ""))?;
        let fact = match thing {
            Thing::Layer(id) if what == "active" => comp.layer(id).map(|l| Fact::Yes(self.is_active(comp, l))),
            Thing::Layer(id) if matches!(what, "width" | "height") => {
                self.eval.spend(MEASURE_WORK)?;
                let here = project.fps_of(self.at.owner).unwrap_or(comp.fps);
                let size = self.eval.layer_size(id, here.carry(self.frame, comp.fps));
                size.map(|[width, height]| Fact::Number(if what == "width" { width } else { height }))
            }
            Thing::Layer(id) => comp.layer(id).and_then(|l| layer_fact(comp, l, what)),
            _ => comp_fact(comp, what),
        };
        fact.ok_or_else(|| Fault::code("no_value", what))
    }
}

enum Fact {
    Yes(bool),
    Number(f64),
    Thing(Option<Thing>),
}

fn layer_fact(comp: &Comp, layer: &Arc<Layer>, what: &str) -> Option<Fact> {
    let in_front = || comp.draw_order().iter().rev().position(|l| l.id == layer.id);
    Some(Fact::Number(match what {
        "parent" => return Some(Fact::Thing(layer.parent.map(Thing::Layer))),
        "index" => in_front()? as f64 + 1.0,
        "inPoint" => comp.fps.seconds(layer.span.start),
        // Where its source begins, or would have: cutting off the start does not move it.
        "startTime" => comp.fps.seconds(layer.span.start) - layer.source_start,
        "outPoint" => comp.fps.seconds(layer.span.end),
        _ => return None,
    }))
}

fn comp_fact(comp: &Comp, what: &str) -> Option<Fact> {
    Some(Fact::Number(match what {
        "width" => f64::from(comp.size[0]),
        "height" => f64::from(comp.size[1]),
        "duration" => comp.fps.seconds(comp.range.end - comp.range.start),
        "frameDuration" => 1.0 / comp.fps.per_second(),
        "numLayers" => comp.layers().count() as f64,
        _ => return None,
    }))
}

/// What he wrote in the brackets.
enum Wanted {
    Nothing,
    Place(usize),
    Name(String),
}

impl Wanted {
    fn from_js(js: &Js<'_>) -> Self {
        if let Some(n) = js.as_number() {
            // Below 1 or not a number: a place where nothing is.
            return Self::Place(if n >= 1.0 { n as usize } else { 0 });
        }
        js.as_string().and_then(|s| s.to_string().ok()).map_or(Self::Nothing, Self::Name)
    }
}

/// A name as he knows it, for a message.
fn seen(name: &str) -> String {
    name.strip_prefix(WORD).map_or(name, app_labels::text).to_owned()
}

fn missing(kind: &str) -> &'static str {
    match kind {
        "layer" => "no_layer",
        "comp" => "no_comp",
        "mask" => "no_mask",
        "graph" => "no_graph",
        "effect" => "no_effect",
        "shape" => "no_shape",
        "animator" => "no_animator",
        _ => "no_node",
    }
}

fn to_text(thing: Thing) -> String {
    let letter = match thing {
        Thing::Comp(_) => 'c',
        Thing::Track(_) => 't',
        Thing::Layer(_) => 'l',
        Thing::Item(_) => 'i',
        Thing::Mask(_) => 'm',
        Thing::Graph(_) => 'g',
        Thing::Media(_) => 'f',
        Thing::Marker(_) => 'k',
        Thing::Group(_) => 'a',
        Thing::Bin(_) => 'b',
        Thing::SmartBin(_) => 's',
    };
    format!("{letter}{}", thing.number())
}

fn from_text(id: &str) -> Option<Thing> {
    let (letter, number) = id.split_at_checked(1)?;
    let number = number.parse().ok()?;
    Some(match letter {
        "c" => Thing::Comp(CompId::from_number(number)),
        "b" => Thing::Bin(BinId::from_number(number)),
        "s" => Thing::SmartBin(SmartBinId::from_number(number)),
        "l" => Thing::Layer(LayerId::from_number(number)),
        "i" => Thing::Item(ItemId::from_number(number)),
        "m" => Thing::Mask(MaskId::from_number(number)),
        "g" => Thing::Graph(GraphId::from_number(number)),
        _ => return None,
    })
}

fn to_js<'js>(ctx: &Ctx<'js>, value: &Value) -> JsResult<Js<'js>> {
    match value {
        Value::Bool(b) => b.into_js(ctx),
        Value::Number(n) => n.into_js(ctx),
        Value::Text(t) | Value::Choice(t) => t.as_ref().into_js(ctx),
        Value::StyledText(t) => t.text.as_str().into_js(ctx),
        other => other.numbers().to_vec().into_js(ctx),
    }
}

fn pair<'js>(ctx: &Ctx<'js>, a: impl IntoJs<'js>, b: impl IntoJs<'js>) -> JsResult<Js<'js>> {
    let out = Array::new(ctx.clone())?;
    out.set(0, a)?;
    out.set(1, b)?;
    Ok(out.into_value())
}

/// Does the work for the run that goes on now, and makes an error of a fault.
fn with<'js, T>(ctx: &Ctx<'js>, work: impl FnOnce(&Run<'_>) -> Result<T, Fault>) -> JsResult<T> {
    if !RUN.is_set() {
        return Err(Exception::throw_internal(ctx, "no run"));
    }
    RUN.with(|run| work(run).map_err(|fault| run.throw(ctx, fault)))
}

/// `h` for `language.js`.
pub fn functions<'js>(ctx: &Ctx<'js>) -> JsResult<Object<'js>> {
    let h = Object::new(ctx.clone())?;
    // A closure that hands a borrowed value back to the engine needs its lifetimes written out: small functions do it.
    h.set("ask", Function::new(ctx.clone(), ask)?)?;
    h.set("find", Function::new(ctx.clone(), find)?)?;
    h.set("param", Function::new(ctx.clone(), param)?)?;
    h.set("fact", Function::new(ctx.clone(), fact)?)?;
    let keys = |ctx: Ctx<'js>, owner: String, key: String| with(&ctx, |run| run.keys(&owner, &key));
    h.set("places", names::LAYER_WORDS.iter().map(|(key, word)| vec![*word, *key]).collect::<Vec<_>>())?;
    let said = |ctx: Ctx<'js>, what: String| with(&ctx, |run| run.said(&what));
    h.set("said", Function::new(ctx.clone(), said)?)?;
    h.set("keys", Function::new(ctx.clone(), keys)?)?;
    let name = |ctx: Ctx<'js>, id: String| with(&ctx, |run| Ok(app_labels::thing(run.project(), run.thing(&id)?)));
    h.set("name", Function::new(ctx.clone(), name)?)?;
    let param_name = |ctx: Ctx<'js>, id: String, key: String| {
        with(&ctx, |run| {
            let list = names::values(run.project(), run.thing(&id)?);
            Ok(list.into_iter().find(|n| n.what == key).map_or(key, |n| n.text))
        })
    };
    h.set("param_name", Function::new(ctx.clone(), param_name)?)?;
    let own_kind = |ctx: Ctx<'js>| {
        with(&ctx, |run| run.sort_of(run.at).ok_or_else(|| Fault::code("not_readable", run.at.param.as_str())))
    };
    h.set("own_kind", Function::new(ctx.clone(), own_kind)?)?;
    let own_graph = |ctx: Ctx<'js>| {
        with(&ctx, |run| {
            let holder = if let Thing::Item(id) = run.at.owner { run.project().holder(id) } else { None };
            let graph = holder.filter(|h| matches!(h, Thing::Graph(_)));
            graph.map(to_text).ok_or_else(|| Fault::code("no_own_graph", ""))
        })
    };
    h.set("own_graph", Function::new(ctx.clone(), own_graph)?)?;
    let fail = |ctx: Ctx<'js>, what: String, detail: String| {
        let what = FROM_CODE.iter().find(|w| **w == what).copied().unwrap_or("code");
        with::<()>(&ctx, |_| Err(Fault::code(what, &detail)))
    };
    h.set("fail", Function::new(ctx.clone(), fail)?)?;
    h.set("stop", Function::new(ctx.clone(), |ctx: Ctx<'js>| with::<()>(&ctx, |run| Err(run.too_much())))?)?;
    let spent = |ctx: Ctx<'js>, left: f64| with(&ctx, |run| run.step_count(left));
    h.set("spent", Function::new(ctx.clone(), spent)?)?;
    let clock =
        |ctx: Ctx<'js>| with(&ctx, |run| if run.began.elapsed() > LONGEST { Err(run.too_much()) } else { Ok(()) });
    h.set("clock", Function::new(ctx.clone(), clock)?)?;
    Ok(h)
}

/// The faults `language.js` finds by itself.
const FROM_CODE: &[&str] =
    &["no_value", "not_allowed", "no_key", "no_keys", "no_loop", "no_parent", "no_this_layer", "no_color"];

fn ask<'js>(ctx: Ctx<'js>, owner: String, key: String, frame: f64, left: f64) -> JsResult<Js<'js>> {
    let (left, value) = with(&ctx, |run| run.ask(&owner, &key, frame, left))?;
    pair(&ctx, left, to_js(&ctx, &value)?)
}

fn find<'js>(ctx: Ctx<'js>, kind: String, inside: Option<String>, wanted: Js<'js>) -> JsResult<String> {
    with(&ctx, |run| run.find(&kind, inside.as_deref(), &Wanted::from_js(&wanted)).map(to_text))
}

fn param<'js>(ctx: Ctx<'js>, owner: String, wanted: Js<'js>) -> JsResult<Js<'js>> {
    let (key, kind) = with(&ctx, |run| run.param(&owner, &Wanted::from_js(&wanted)))?;
    pair(&ctx, key, kind)
}

fn fact<'js>(ctx: Ctx<'js>, id: String, what: String) -> JsResult<Js<'js>> {
    match with(&ctx, |run| run.fact(&id, &what))? {
        Fact::Yes(yes) => yes.into_js(&ctx),
        Fact::Number(n) => n.into_js(&ctx),
        Fact::Thing(Some(thing)) => to_text(thing).into_js(&ctx),
        Fact::Thing(None) => Null.into_js(&ctx),
    }
}

/// What `start` in `language.js` takes.
pub fn info<'js>(ctx: &Ctx<'js>, run: &Run<'_>) -> JsResult<Js<'js>> {
    let owner = to_text(run.at.owner);
    let fps = run.project().fps_of(run.at.owner).map_or(25.0, |f| f.per_second());
    let out = Array::new(ctx.clone())?;
    out.set(0, run.eval.work_left() as f64)?;
    out.set(1, pair(ctx, owner.as_str(), run.at.param.as_str())?)?;
    out.set(2, run.layer.map_or_else(|| Null.into_js(ctx), |l| to_text(Thing::Layer(l)).into_js(ctx))?)?;
    out.set(3, run.comp.map_or_else(|| Null.into_js(ctx), |c| to_text(Thing::Comp(c)).into_js(ctx))?)?;
    out.set(4, fps)?;
    out.set(5, run.frame)?;
    let seed = run.eval.project().prop(run.at).and_then(|p| p.expression.as_ref()?.seed);
    out.set(6, format!("{}{}", seed.map_or(owner, to_text), run.at.param.as_str()))?;
    Ok(out.into_value())
}

/// The engine asks now and then whether to go on: once in 10 000 jumps, and inside a search with a pattern.
pub fn should_stop() -> bool {
    const MOST: u32 = 1_000;
    if !RUN.is_set() {
        return false;
    }
    RUN.with(|run| {
        run.polls.set(run.polls.get() + 1);
        let stop = run.polls.get() > MOST || run.began.elapsed() > LONGEST;
        if stop {
            run.cut_off.set(true);
            let fault = run.too_much();
            run.end.borrow_mut().get_or_insert(fault);
        }
        stop
    })
}

/// What a value is in the code. `None` = code can not read it: outlines, curves, and what points at a layer or a mask.
pub(crate) fn sort_in_code(value: &Value) -> Option<&'static str> {
    Some(match value {
        Value::Bool(_) | Value::Number(_) => "number",
        Value::Pair(_) | Value::Color(_) => "list",
        Value::Text(_) | Value::Choice(_) | Value::StyledText(_) => "text",
        _ => return None,
    })
}
