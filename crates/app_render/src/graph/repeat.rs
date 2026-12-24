//! A repeat: what is between its two ends is drawn again and again, each round with what the last one ended with.

use super::kept::{Lines, Rounds, Written, key_of};
use super::{Exact, Level, Made, Walk};
use app_project::graph::{Flow, ROUND, Round, Spot, kind};
use app_project::{Address, Item, ParamKey, Thing};
use std::rc::Rc;

impl Walk<'_, '_> {
    pub(super) fn line_in(&self, start: &Spot, key: &ParamKey) -> Option<Made> {
        let levels = self.levels.borrow();
        let here = levels.iter().rev().find(|l| l.start.as_ref() == Some(start));
        if let Some(level) = here {
            return level.lines.get(key).cloned().flatten();
        }
        drop(levels);
        if key.as_str() == ROUND { None } else { self.into(start, key.as_str()) }
    }

    pub(super) fn line_out(&self, end: &Spot, key: &ParamKey) -> Option<Made> {
        let Some(start) = self.numbers.start_of(end) else { return self.into(end, key.as_str()) };
        self.rounds(&start, end).lines.get(key).cloned().flatten()
    }

    /// Does something as it is in one round.
    pub(super) fn in_round<T>(&self, start: &Spot, round: Round, lines: Lines, run: impl FnOnce() -> T) -> T {
        let level = Level { start: Some(start.clone()), lines, ..Level::default() };
        self.levels.borrow_mut().push(level);
        let out = self.numbers.around(start, round, run);
        self.levels.borrow_mut().pop();
        out
    }

    fn pictures_at(&self, end: &Spot) -> Lines {
        let list = self.flat.graph(end).map_or(&[][..], |g| g.list(end.node));
        let pictures = list.iter().filter(|e| e.flow == Flow::Picture);
        pictures.map(|e| (e.key.clone(), self.into(end, e.key.as_str()))).collect()
    }

    /// Everything a repeat gives.
    pub(super) fn rounds(&self, start: &Spot, end: &Spot) -> Rc<Rounds> {
        let holds = |l: &Level| l.start.as_ref().is_some_and(|s| self.flat.is_in_repeat(s, end));
        let level = self.levels.borrow().iter().rposition(holds).unwrap_or(0);
        if let Some(known) = self.levels.borrow().get(level).and_then(|l| l.ran.get(start)) {
            return known.clone();
        }
        let ran = Rc::new(self.go_round(start, end));
        if let Some(level) = self.levels.borrow_mut().get_mut(level) {
            level.ran.insert(start.clone(), ran.clone());
        }
        ran
    }

    fn go_round(&self, start: &Spot, end: &Spot) -> Rounds {
        let mut now = Rounds { lines: self.pictures_at(start), ..Rounds::default() };
        now.ran.values = self.numbers.lines(start, self);
        let times = self.numbers.rounds(start, end, self);
        let key = key_of(&(times, self.key_of_lines(&now), self.key_of_body(start, end)));
        let is_outside = self.levels.borrow().len() == 1;
        if is_outside && let Some(known) = self.stage.borrow_mut().graphs.rounds(key) {
            return known;
        }
        for number in 0..times {
            let round = Round { number, values: std::mem::take(&mut now.ran.values) };
            let last = std::mem::take(&mut now.lines);
            let (lines, values) = self.in_round(start, round.clone(), last.clone(), || {
                (self.pictures_at(end), self.numbers.lines(end, self))
            });
            now = Rounds { lines, last, ran: app_project::graph::Ran { values, last: Some(round) } };
        }
        // The next picture may need them, and in this one they are not to be drawn over.
        if is_outside {
            self.stage.borrow_mut().graphs.keep_rounds(key, now.clone());
        }
        now
    }

    fn key_of_lines(&self, rounds: &Rounds) -> u64 {
        let mut pictures: Vec<_> = rounds.lines.iter().map(|(key, made)| (key, made.as_ref().map(|m| m.key))).collect();
        pictures.sort_unstable();
        key_of(&(pictures, Written(&rounds.ran.values)))
    }

    /// Everything the nodes between the ends depend on: their values and wires, and what comes in from outside.
    fn key_of_body(&self, start: &Spot, end: &Spot) -> u64 {
        let Some(graph) = self.flat.graph(start) else { return 0 };
        let body = self.flat.repeated(start);
        let is_inside = |node| body.contains(&node) || node == start.node;
        let nodes = graph.nodes().iter().filter(|n| body.contains(&n.id) || n.id == end.node);
        let mut keys: Vec<u64> = nodes.map(|n| self.key_of_node(&start.beside(n.id), n)).collect();
        for link in graph.links.iter().filter(|l| body.contains(&l.to.node) || l.to.node == end.node) {
            let outside = || {
                let source = self.flat.out_of(&start.beside(link.from.node), &link.from.key);
                if self.flat.flow(&source) == Flow::Picture {
                    self.picture(&source).map_or(0, |m| m.key)
                } else {
                    key_of(&Written(&self.numbers.carried(&source, self)))
                }
            };
            let from = if is_inside(link.from.node) { 0 } else { outside() };
            keys.push(key_of(&(Written(link), from)));
        }
        key_of(&(keys, Exact(&[self.numbers.moment().frame])))
    }

    /// Its own values as they are now, and all that is in it when it is a group.
    fn key_of_node(&self, spot: &Spot, item: &Item) -> u64 {
        let owner = Thing::Item(item.id);
        let moment = self.numbers.moment();
        let specs = self.project().specs(owner);
        let eval = self.stage.borrow().eval.used_by(self.site.layer.id);
        let values: Vec<_> = specs.iter().map(|s| eval.value(&Address::new(owner, &s.key), moment)).collect();
        let inner = if item.kind.as_str() == kind::GROUP { self.project().graph_of(item) } else { None };
        let inner = inner.and_then(|g| self.project().graph(g));
        let nodes: Vec<u64> =
            inner.into_iter().flat_map(|g| g.nodes().iter().map(|n| self.key_of_node(&spot.inside(n.id), n))).collect();
        let links = inner.map(|g| key_of(&Written(&g.links)));
        key_of(&(item.id, item.kind.as_str(), self.flat.is_off(spot), Written(&values), nodes, links))
    }
}
