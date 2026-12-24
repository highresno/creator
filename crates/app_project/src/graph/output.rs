//! What an Output node makes, read from what is wired to it: the comp that gives it its time, how large the picture is,
//! how fast it runs and which part of the comp it holds.

use super::{Flat, IN, Socket, Source, Spot, kind};
use crate::edit::Edit;
use crate::{Address, Comp, CompId, ItemId, ParamSet, Project, Prop, Span, Thing, Value};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;

/// The film an Output makes, except how it is packed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmFacts {
    /// The first comp that is found upstream. The film has its time, its sound and its view of colours.
    pub lead: CompId,
    pub size: [u32; 2],
    pub fps: Fps,
    /// In frames of the lead comp.
    pub range: Span,
}

impl FilmFacts {
    /// How many pictures the film has.
    pub fn frames(&self, lead: &Comp) -> i64 {
        if self.fps == lead.fps {
            return self.range.end.0 - self.range.start.0;
        }
        let seconds = lead.fps.seconds(self.range.end - self.range.start);
        // A hair less, so that what ends right on a frame does not get one more.
        ((seconds * self.fps.per_second() - 1e-6).ceil() as i64).max(1)
    }

    /// The frame of the lead comp that picture `n` of the film shows, with its fraction when the rates differ.
    pub fn comp_frame(&self, lead: &Comp, n: i64) -> f64 {
        let start = self.range.start.0 as f64;
        if self.fps == lead.fps { start + n as f64 } else { start + self.fps.seconds(Frame(n)) * lead.fps.per_second() }
    }
}

/// `23.976` as the fraction it stands for.
fn rate(code: &str) -> Option<Fps> {
    let (num, den) = match code {
        "23.976" => (24000, 1001),
        "29.97" => (30000, 1001),
        "59.94" => (60000, 1001),
        whole => (whole.parse().ok()?, 1),
    };
    Fps::new(num, den).ok()
}

fn choice<'a>(params: &'a ParamSet, key: &str) -> &'a str {
    match params.get(key).map(|p| &p.base) {
        Some(Value::Choice(c)) => c,
        _ => "",
    }
}

fn frame(params: &ParamSet, key: &str) -> i64 {
    params.get(key).and_then(|p| p.base.number()).unwrap_or_default().round() as i64
}

fn canvas(params: &ParamSet) -> Option<[u32; 2]> {
    let Some(Value::Pair(size)) = params.get("canvas_size").map(|p| &p.base) else { return None };
    Some(size.map(|n| n.round().max(1.0) as u32))
}

/// What the pictures on their way to an Output are found to be.
enum Found {
    Comp(CompId),
    Size([u32; 2]),
}

impl Flat<'_> {
    /// The first thing upstream that `wanted` knows, along the first wire of each node.
    fn first_before(
        &self,
        spot: &Spot,
        wanted: &dyn Fn(&Spot) -> Option<Found>,
        seen: &mut BTreeSet<Spot>,
    ) -> Option<Found> {
        let wiring = self.project.wiring(self.graph(spot)?.id)?;
        let sockets = wiring.ports_in(spot.node).into_iter().map(|p| spot.socket(p.key.as_str()));
        let others = wiring.graph.links_into(spot.node).map(|l| l.to.clone());
        let mut asked = BTreeSet::new();
        let sockets: Vec<Socket> = sockets.chain(others).filter(|s| asked.insert(s.clone())).collect();
        sockets.iter().find_map(|socket| {
            let Some(Source::Node(from, _)) = self.into(spot, socket) else { return None };
            if !seen.insert(from.clone()) {
                return None;
            }
            let here = if self.is_off(&from) { None } else { wanted(&from) };
            here.or_else(|| self.first_before(&from, wanted, seen))
        })
    }

    /// The comp a source node shows.
    pub fn comp_at(&self, spot: &Spot) -> Option<CompId> {
        let item = self.item(spot).filter(|i| i.kind.as_str() == kind::COMP)?;
        match item.params.get("comp").map(|p| &p.base) {
            Some(Value::Ref(Some(Thing::Comp(id)))) => Some(*id),
            _ => None,
        }
    }

    /// How large the picture is that comes into a node.
    pub fn canvas_before(&self, spot: &Spot) -> Option<[u32; 2]> {
        let known = |spot: &Spot| {
            if let Some(comp) = self.comp_at(spot) {
                return self.project.comp(comp).map(|c| Found::Size(c.size));
            }
            let item = self.item(spot).filter(|i| i.kind.as_str() == kind::RESIZE)?;
            canvas(&item.params).map(Found::Size)
        };
        match self.first_before(spot, &known, &mut BTreeSet::new())? {
            Found::Size(size) => Some(size),
            Found::Comp(_) => None,
        }
    }

    fn lead_before(&self, spot: &Spot) -> Option<CompId> {
        let known = |spot: &Spot| self.comp_at(spot).map(Found::Comp);
        match self.first_before(spot, &known, &mut BTreeSet::new())? {
            Found::Comp(id) => Some(id),
            Found::Size(_) => None,
        }
    }
}

impl Project {
    /// `None` when no comp is wired to the Output: then there is nothing to make a film of.
    pub fn film_facts(&self, output: ItemId) -> Option<FilmFacts> {
        let flat = Flat::of_output(self, output)?;
        let spot = Spot::new(output);
        Flat::into(&flat, &spot, &spot.socket(IN))?;
        let lead = self.comp(flat.lead_before(&spot)?)?;
        let params = &self.item(output)?.params;
        let own = |key| choice(params, key) == "own";
        let size = if own("film_size") { canvas(params) } else { flat.canvas_before(&spot) };
        let range = if own("film_range") {
            Span { start: Frame(frame(params, "range_first")), end: Frame(frame(params, "range_last") + 1) }
        } else {
            lead.range
        };
        let fps = rate(choice(params, "film_rate")).unwrap_or(lead.fps);
        Some(FilmFacts { lead: lead.id, size: size.unwrap_or(lead.size), fps, range })
    }

    /// The Outputs of a graph that makes files, from the top of the canvas down.
    pub fn film_outputs(&self, graph: crate::GraphId) -> Vec<ItemId> {
        let Some(graph) = self.graph(graph) else { return Vec::new() };
        let mut all: Vec<ItemId> =
            graph.nodes().iter().filter(|n| n.kind.as_str() == kind::FILE).map(|n| n.id).collect();
        let place = |id: &ItemId| graph.place(*id);
        all.sort_by(|a, b| place(a)[1].total_cmp(&place(b)[1]).then(place(a)[0].total_cmp(&place(b)[0])));
        all
    }
}

impl Edit<'_> {
    /// When an Output stops following its comp, its own values begin as what they were.
    pub(crate) fn begin_with_the_comp(&mut self, at: &Address, was: &Value, now: &Value) {
        let Thing::Item(output) = at.owner else { return };
        if was == now || *now != Value::choice("own") {
            return;
        }
        // The choice itself is set already, so what the comp says is asked for with the old one.
        let Ok(params) = self.item(output).map(|i| &mut i.params) else { return };
        params.insert(at.param.as_str(), Prop::fixed(was.clone()));
        let facts = self.project().film_facts(output);
        let Ok(params) = self.item(output).map(|i| &mut i.params) else { return };
        params.insert(at.param.as_str(), Prop::fixed(now.clone()));
        let Some(facts) = facts else { return };
        match at.param.as_str() {
            "film_size" => params.insert("canvas_size", Prop::fixed(Value::Pair(facts.size.map(f64::from)))),
            "film_range" => {
                params.insert("range_first", Prop::fixed(Value::Number(facts.range.start.0 as f64)));
                params.insert("range_last", Prop::fixed(Value::Number((facts.range.end.0 - 1) as f64)));
            }
            _ => {}
        }
    }
}
