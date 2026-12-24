//! Works out the numbers, colors and switches that go through a graph.

use super::{Carried, Flat, Flow, IN, PICK, ROUND, Socket, Source, Spot, kind, logic};
use crate::{Address, Eval, ItemId, Moment, ParamKey, Thing, Value};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What only the engine knows, because it has the pictures.
pub trait Pictures {
    /// The average of what can be seen in a picture. `None` = it is not known, and counts as nothing.
    fn average(&self, picture: &Source) -> Option<[f64; 3]>;

    /// A repeat that has been worked out already, with its pictures.
    fn after_repeat(&self, _end: &Spot) -> Option<Ran> {
        None
    }
}

pub struct NoPictures;

impl Pictures for NoPictures {
    fn average(&self, _: &Source) -> Option<[f64; 3]> {
        None
    }
}

/// Values by the lines of a repeat.
pub type Values = BTreeMap<ParamKey, Carried>;

/// A repeat that has gone round.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ran {
    pub values: Values,
    /// The last round, for a look at a node inside it. `None` = it never went round.
    pub last: Option<Round>,
}

/// One time around in a repeat.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    pub number: u32,
    /// What the round before it ended with.
    pub values: Values,
}

pub struct Numbers<'a> {
    pub flat: &'a Flat<'a>,
    eval: &'a Eval<'a>,
    moment: Moment,
    rounds: RefCell<HashMap<Spot, Round>>,
    /// Worked out in the round that is on now.
    known: RefCell<HashMap<(Spot, ParamKey), Option<Carried>>>,
    /// Being worked out, so nothing waits for itself.
    busy: RefCell<BTreeSet<(Spot, ParamKey)>>,
}

impl<'a> Numbers<'a> {
    /// `eval` = the one that is made for the layer the graph is on (`Eval::used_by`).
    pub fn new(flat: &'a Flat<'a>, eval: &'a Eval<'a>, moment: Moment) -> Self {
        let (rounds, known, busy) = Default::default();
        Self { flat, eval, moment, rounds, known, busy }
    }

    pub fn moment(&self) -> Moment {
        self.moment
    }

    /// The same at another moment. A repeat that is going on is in the same round there.
    #[must_use]
    pub fn at(&self, moment: Moment) -> Self {
        Self { rounds: self.rounds.clone(), ..Self::new(self.flat, self.eval, moment) }
    }

    /// What a value is by itself at this moment, whatever is wired to it.
    pub fn own_value(&self, at: &Address) -> Option<Value> {
        self.eval.value(at, self.moment)
    }

    /// What a value of a node is, with what is wired to it.
    pub fn value(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> Option<Value> {
        let item = self.flat.item(spot)?;
        let spec = self.flat.project.node_spec(item, key)?;
        let own = self.eval.value(&Address::new(Thing::Item(item.id), key), self.moment)?;
        let wired = |value: Value, part: Option<u8>| {
            let source = self.flat.into(spot, &Socket { part, ..spot.socket(key) });
            let carried = source.and_then(|s| self.carried(&s, pictures));
            carried.and_then(|c| c.arriving(&spec, &value, part)).unwrap_or(value)
        };
        Some([None, Some(0), Some(1)].into_iter().fold(own, wired))
    }

    pub fn number(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> f64 {
        self.value(spot, key, pictures).and_then(|v| v.number()).unwrap_or(0.0)
    }

    pub fn is_on(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> bool {
        matches!(self.value(spot, key, pictures), Some(Value::Bool(true)))
    }

    pub fn choice(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> std::sync::Arc<str> {
        if let Some(Value::Choice(code)) = self.value(spot, key, pictures) { code } else { "".into() }
    }

    /// What comes through a wire. A picture comes as its average.
    pub fn carried(&self, source: &Source, pictures: &dyn Pictures) -> Option<Carried> {
        if self.flat.flow(source) == Flow::Picture {
            return Some(Carried::Color(pictures.average(source).unwrap_or([0.0; 3])));
        }
        match source {
            Source::Incoming | Source::Nothing => None,
            Source::Input { owner, key } => {
                let at = Address { owner: *owner, param: key.clone() };
                Some(Carried::leaving(&self.eval.value(&at, self.moment)?, &*self.flat.project.spec(&at)?))
            }
            Source::Node(spot, key) => self.worked_out(spot, key, pictures),
        }
    }

    fn worked_out(&self, spot: &Spot, key: &ParamKey, pictures: &dyn Pictures) -> Option<Carried> {
        let at = (spot.clone(), key.clone());
        if let Some(known) = self.known.borrow().get(&at) {
            return known.clone();
        }
        if !self.busy.borrow_mut().insert(at.clone()) {
            return None;
        }
        let going = |start: &Spot| self.rounds.borrow().contains_key(start);
        let found = if let Some((start, end)) = self.flat.repeat_around(spot, &going) {
            // Seen from outside a repeat it is as the last round left it.
            let look = || self.find(spot, key.as_str(), pictures);
            match self.ran(&start, &end, pictures).last {
                Some(last) => self.around(&start, last, look),
                None => look(),
            }
        } else {
            self.find(spot, key.as_str(), pictures)
        };
        self.busy.borrow_mut().remove(&at);
        self.known.borrow_mut().insert(at, found.clone());
        found
    }

    fn find(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> Option<Carried> {
        let item = self.flat.item(spot)?;
        let number = |key: &str| self.number(spot, key, pictures);
        let is_on = |key: &str| self.is_on(spot, key, pictures);
        let choice = |key: &str| self.choice(spot, key, pictures);
        let whole = |on: bool| Carried::Number(f64::from(u8::from(on)));
        if let Some(main) = crate::Project::main_number(item.kind.as_str())
            && self.flat.is_off(spot)
        {
            return Some(Carried::Number(number(main)));
        }
        Some(match item.kind.as_str() {
            "value" => Carried::Number(number("value")),
            "math" => {
                let out = logic::math(&choice("math_operation"), number("math_a"), number("math_b"));
                Carried::Number(if is_on("math_clamp") { out.clamp(0.0, 1.0) } else { out })
            }
            "map_range" => {
                let (from, to) = ([number("from_min"), number("from_max")], [number("to_min"), number("to_max")]);
                let (how, steps) = (choice("range_between"), number("steps"));
                Carried::Number(logic::map_range(number("range_value"), from, to, &how, steps, is_on("clamp")))
            }
            "color" => self.color(spot, "color", pictures),
            "switch" => Carried::Number(number(if is_on("switch_on") { "when_on" } else { "when_off" })),
            "compare" => whole(logic::compare(
                &choice("compare_operation"),
                number("compare_a"),
                number("compare_b"),
                number("compare_slack"),
            )),
            "boolean_math" => whole(logic::logic(&choice("logic_operation"), is_on("logic_a"), is_on("logic_b"))),
            "combine_color" => {
                let color = ["channel_1", "channel_2", "channel_3"].map(number);
                Carried::Color(if &*choice("color_model") == "hsv" { logic::from_hsv(color) } else { color })
            }
            "separate_color" => {
                let color = self.color(spot, "color", pictures).color();
                let [r, g, b] = if &*choice("color_model") == "hsv" { logic::to_hsv(color) } else { color };
                Carried::Number(match key {
                    "r" => r,
                    "g" => g,
                    "b" => b,
                    _ => 1.0,
                })
            }
            "scene_time" => {
                let seconds = self.eval.project().comp(self.moment.comp)?.fps.per_second();
                Carried::Number(if key == "frame" { self.moment.frame.floor() } else { self.moment.frame / seconds })
            }
            "average" => {
                let source = self.flat.into(spot, &spot.socket(IN));
                Carried::Number(source.and_then(|s| self.carried(&s, pictures)).map_or(0.0, |c| c.number()))
            }
            "number_curve" => match self.value(spot, "number_curve", pictures) {
                Some(Value::Curves(curves)) => {
                    let [line, ..] = curves.lines();
                    Carried::Number(line.at(number("curve_value")))
                }
                _ => return None,
            },
            "random" => {
                let [low, high] = ["random_min", "random_max"].map(number);
                Carried::Number(low + (high - low) * logic::chance(self.chance_of(spot, pictures)))
            }
            kind::MENU => {
                let line = Socket::new(spot.node, &choice(PICK));
                let source = self.flat.into(spot, &line);
                let wired = source.and_then(|s| self.carried(&s, pictures));
                wired.unwrap_or_else(|| Carried::Number(number(line.key.as_str())))
            }
            kind::REPEAT_IN => self.in_repeat(spot, key, pictures)?,
            kind::REPEAT_OUT => self.after_repeat(spot, pictures).remove(key)?,
            _ => return None,
        })
    }

    /// What a random number comes from: its id, its seed and, when it is new on every frame, the frame.
    pub fn chance_of(&self, spot: &Spot, pictures: &dyn Pictures) -> [f64; 3] {
        let new = self.is_on(spot, "random_each_frame", pictures);
        let frame = if new { self.moment.frame.floor() + 1.0 } else { 0.0 };
        [self.number(spot, "random_id", pictures), self.number(spot, "random_seed", pictures), frame]
    }

    fn color(&self, spot: &Spot, key: &str, pictures: &dyn Pictures) -> Carried {
        match self.value(spot, key, pictures) {
            Some(Value::Color([r, g, b, _])) => Carried::Color([r, g, b]),
            _ => Carried::Color([0.0; 3]),
        }
    }

    // ---------- repeats ----------

    fn in_repeat(&self, start: &Spot, key: &str, pictures: &dyn Pictures) -> Option<Carried> {
        let round = self.rounds.borrow().get(start).cloned();
        match round {
            Some(round) if key == ROUND => Some(Carried::Number(f64::from(round.number))),
            Some(round) => round.values.get(key).cloned(),
            None if key == ROUND => Some(Carried::Number(0.0)),
            None => self.lines(start, pictures).remove(key),
        }
    }

    /// What the lines of a repeat are at one of its ends.
    pub fn lines(&self, end: &Spot, pictures: &dyn Pictures) -> Values {
        let Some(graph) = self.flat.graph(end) else { return Values::new() };
        let values = graph.list(end.node).iter().filter(|e| e.flow != Flow::Picture);
        let carried = |key: &ParamKey| {
            let spec = self.flat.project.node_spec(self.flat.item(end)?, key.as_str())?;
            Some(Carried::leaving(&self.value(end, key.as_str(), pictures)?, &spec))
        };
        values.filter_map(|e| Some((e.key.clone(), carried(&e.key)?))).collect()
    }

    /// How often it goes around. 0 when either end is off: then what comes in goes out.
    pub fn rounds(&self, start: &Spot, end: &Spot, pictures: &dyn Pictures) -> u32 {
        if self.flat.is_off(start) || self.flat.is_off(end) {
            return 0;
        }
        self.number(start, "repeat_rounds", pictures).round().clamp(0.0, 1000.0) as u32
    }

    pub fn start_of(&self, end: &Spot) -> Option<Spot> {
        self.flat.graph(end)?.mate(end.node).map(|start| end.beside(start))
    }

    fn after_repeat(&self, end: &Spot, pictures: &dyn Pictures) -> Values {
        let Some(start) = self.start_of(end) else { return self.lines(end, pictures) };
        self.ran(&start, end, pictures).values
    }

    fn ran(&self, start: &Spot, end: &Spot, pictures: &dyn Pictures) -> Ran {
        if let Some(ran) = pictures.after_repeat(end) {
            return ran;
        }
        let mut ran = Ran { values: self.lines(start, pictures), last: None };
        for number in 0..self.rounds(start, end, pictures) {
            let round = Round { number, values: ran.values };
            let values = self.around(start, round.clone(), || self.lines(end, pictures));
            ran = Ran { values, last: Some(round) };
        }
        ran
    }

    /// Does something as it is in one round.
    pub fn around<T>(&self, start: &Spot, round: Round, run: impl FnOnce() -> T) -> T {
        let known = self.known.take();
        // What is asked for in a round is not what is being worked out around it.
        let busy = self.busy.take();
        let before = self.rounds.borrow_mut().insert(start.clone(), round);
        let out = run();
        let mut rounds = self.rounds.borrow_mut();
        match before {
            Some(before) => rounds.insert(start.clone(), before),
            None => rounds.remove(start),
        };
        self.known.replace(known);
        self.busy.replace(busy);
        out
    }

    // ---------- for what draws and shows ----------

    /// The number a picture on a value stands for at one pixel: as the value holds it.
    pub fn in_value(&self, spot: &Spot, key: &str, number: f64) -> Option<f64> {
        let spec = self.spec(spot, key)?;
        Some(Carried::number_in(number, &spec))
    }

    pub fn spec(&self, spot: &Spot, key: &str) -> Option<Cow<'static, crate::schema::ParamSpec>> {
        self.flat.project.node_spec(self.flat.item(spot)?, key)
    }

    /// The nodes whose repeat is going on now, for pictures that are kept apart for each round.
    pub fn going_round(&self) -> Vec<(ItemId, u32)> {
        let mut out: Vec<_> = self.rounds.borrow().iter().map(|(s, r)| (s.node, r.number)).collect();
        out.sort_unstable();
        out
    }
}
