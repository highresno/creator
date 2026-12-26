//! What an Output folder gets, read from what is wired to it: the comp or file that gives the film its time, how large
//! the picture is, how fast it runs, which part it holds and how it is packed.

use super::{Flat, Socket, Source, Spot, kind};
use crate::edit::Edit;
use crate::{Address, CompId, GraphId, ItemId, MediaId, ParamKey, Project, Prop, Span, Thing, Value};
use app_time::{Fps, Frame};
use std::collections::BTreeSet;
use std::sync::Arc;

/// One film: an Output folder, in the groups it lies in, and the line of the source it is made of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilmId {
    pub output: Spot,
    /// Of the first source upstream.
    pub line: ParamKey,
}

/// What the film has its time, its sound and its view of colours from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lead {
    Comp(CompId),
    /// A file. The app makes a comp of it before the film is made: see `Project::with_files_as_comps`.
    Media(MediaId),
}

impl Lead {
    pub fn thing(self) -> Thing {
        match self {
            Self::Comp(id) => Thing::Comp(id),
            Self::Media(id) => Thing::Media(id),
        }
    }

    pub fn comp(self) -> Option<CompId> {
        if let Self::Comp(id) = self { Some(id) } else { None }
    }
}

/// The film an Output gets.
#[derive(Debug, Clone, PartialEq)]
pub struct FilmFacts {
    pub lead: Lead,
    /// The rate of the lead.
    pub lead_fps: Fps,
    pub size: [u32; 2],
    pub fps: Fps,
    /// In frames of the lead.
    pub range: Span,
    /// The code name of one of `schema::FILM_KINDS`.
    pub kind: Arc<str>,
    /// The node that packs it.
    pub encode: Spot,
    /// Everything it comes through, from what stands before the Output and back to the source.
    pub way: Vec<Spot>,
}

impl FilmFacts {
    pub fn timing(&self) -> Timing {
        Timing { lead_fps: self.lead_fps, fps: self.fps, range: self.range }
    }
}

/// Which pictures a film has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timing {
    /// The rate of the comp or file it is made of.
    pub lead_fps: Fps,
    pub fps: Fps,
    /// In frames of the lead.
    pub range: Span,
}

impl Timing {
    /// How many pictures the film has.
    pub fn frames(&self) -> i64 {
        if self.fps == self.lead_fps {
            return self.range.end.0 - self.range.start.0;
        }
        let seconds = self.lead_fps.seconds(self.range.end - self.range.start);
        // A hair less, so that what ends right on a frame does not get one more.
        ((seconds * self.fps.per_second() - 1e-6).ceil() as i64).max(1)
    }

    /// The frame of the lead that picture `n` of the film shows, with its fraction when the rates differ.
    pub fn lead_frame(&self, n: i64) -> f64 {
        self.range.start.0 as f64 + self.fps.carry(n as f64, self.lead_fps)
    }
}

/// How large and how long the comp or file is that a film is made of.
struct LeadFacts {
    size: [u32; 2],
    fps: Fps,
    range: Span,
}

/// What does not fit in a film with half as many colours as pixels.
const NEEDS_EVEN: &[&str] = &["h264", "hevc", "av1"];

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

/// The shape of a crop, as width for a height of 1. `None` = he has given it a size.
fn crop_shape(code: &str) -> Option<f64> {
    let (w, h) = code.split_once('_')?;
    Some(w.parse::<f64>().ok()? / h.parse::<f64>().ok()?)
}

/// The largest frame of this shape in a picture, with whole pairs of pixels.
fn largest([w, h]: [u32; 2], shape: f64) -> [u32; 2] {
    let (w, h) = (f64::from(w), f64::from(h));
    let size = if w / h > shape { [h * shape, h] } else { [w, w / shape] };
    size.map(|n| ((n / 2.0).round() * 2.0).max(2.0) as u32)
}

impl Flat<'_> {
    /// What a value that decides how a film is made is in the end: its own, or what who uses the group has set.
    pub fn setting(&self, spot: &Spot, key: &str) -> Option<Value> {
        let item = self.item(spot)?;
        let own = item.params.get(key)?.base.clone();
        let given = |part: Option<u8>| match self.into(spot, &Socket { part, ..spot.socket(key) })? {
            Source::Input { owner, key } => Some(self.project.params(owner)?.get(key.as_str())?.base.clone()),
            _ => None,
        };
        if let Value::Pair([x, y]) = own {
            let number = |part, own| given(Some(part)).and_then(|v| v.number()).unwrap_or(own);
            let pair = Value::Pair([number(0, x), number(1, y)]);
            return self.project.node_spec(item, key)?.accept(&pair);
        }
        let Some(given) = given(None) else { return Some(own) };
        self.project.node_spec(item, key)?.accept(&given).or(Some(own))
    }

    pub fn code(&self, spot: &Spot, key: &str) -> Arc<str> {
        if let Some(Value::Choice(code)) = self.setting(spot, key) { code } else { Arc::default() }
    }

    pub fn is_on(&self, spot: &Spot, key: &str) -> bool {
        self.setting(spot, key) == Some(Value::Bool(true))
    }

    fn number(&self, spot: &Spot, key: &str) -> f64 {
        self.setting(spot, key).and_then(|v| v.number()).unwrap_or_default()
    }

    pub(super) fn canvas(&self, spot: &Spot) -> Option<[u32; 2]> {
        let Some(Value::Pair(size)) = self.setting(spot, "canvas_size") else { return None };
        Some(size.map(|n| n.round().max(1.0) as u32))
    }

    fn is_kind(&self, spot: &Spot, kind: &str) -> bool {
        self.item(spot).is_some_and(|i| i.kind.as_str() == kind)
    }

    /// The nodes from what is wired to this one and back to the first source that shows something, along the first wire
    /// of each node. `None` = there is no such source.
    pub fn way_to(&self, spot: &Spot) -> Option<Vec<Spot>> {
        let mut way = Vec::new();
        self.find_way(spot, &mut BTreeSet::new(), &mut way).then_some(way)
    }

    /// Every node whose picture or value goes into this one, over any number of others.
    pub fn all_before(&self, spot: &Spot) -> BTreeSet<Spot> {
        let (mut found, mut next) = (BTreeSet::new(), vec![spot.clone()]);
        while let Some(spot) = next.pop() {
            let sockets = self.sockets_of(&spot);
            for source in sockets.iter().filter_map(|s| self.into(&spot, s)) {
                if let Source::Node(from, _) = source
                    && found.insert(from.clone())
                {
                    next.push(from);
                }
            }
        }
        found
    }

    /// The sockets on the left side that a wire can go to, and those that have one, from the top.
    fn sockets_of(&self, spot: &Spot) -> Vec<Socket> {
        let Some(wiring) = self.graph(spot).and_then(|g| self.project.wiring(g.id)) else { return Vec::new() };
        let sockets = wiring.ports_in(spot.node).into_iter().map(|p| spot.socket(p.key.as_str()));
        let others = wiring.graph.links_into(spot.node).map(|l| l.to.clone());
        let mut asked = BTreeSet::new();
        sockets.chain(others).filter(|s| asked.insert(s.clone())).collect()
    }

    fn find_way(&self, spot: &Spot, seen: &mut BTreeSet<Spot>, way: &mut Vec<Spot>) -> bool {
        self.sockets_of(spot).iter().any(|socket| {
            let Some(Source::Node(from, _)) = self.into(spot, socket) else { return false };
            if !seen.insert(from.clone()) {
                return false;
            }
            way.push(from.clone());
            let is_source = !self.is_off(&from) && self.shows_something(&from);
            let found = is_source || self.find_way(&from, seen, way);
            if !found {
                way.pop();
            }
            found
        })
    }

    fn shows_something(&self, spot: &Spot) -> bool {
        if self.any_line {
            let Some((item, graph)) = self.item(spot).zip(self.graph(spot)) else { return false };
            let shows = |l: &super::Entry| super::sources::shown_by(item, &l.key).is_some();
            return kind::is_source(item.kind.as_str()) && graph.list(spot.node).iter().any(shows);
        }
        self.comp_at(spot).is_some() || self.media_at(spot).is_some()
    }

    fn lead_at(&self, spot: &Spot) -> Option<Lead> {
        self.comp_at(spot).map(Lead::Comp).or_else(|| self.media_at(spot).map(Lead::Media))
    }

    /// How large the picture is that a source begins with.
    pub(super) fn lead_size(&self, source: &Spot) -> Option<[u32; 2]> {
        Some(self.project.lead_facts(self.lead_at(source)?)?.size)
    }

    /// The picture when it has come through these nodes.
    fn size_after(&self, way: &[Spot]) -> Option<[u32; 2]> {
        let source = self.lead_size(way.last()?)?;
        let on = way.iter().rev().filter(|s| !self.is_off(s));
        Some(on.fold(source, |size, spot| match self.item(spot).map(|i| i.kind.as_str()) {
            Some(kind::RESIZE) => self.canvas(spot).unwrap_or(size),
            Some(kind::CROP) => self.crop_size(spot, size),
            _ => size,
        }))
    }

    /// How large the picture is that comes into a node.
    pub fn canvas_before(&self, spot: &Spot) -> Option<[u32; 2]> {
        self.size_after(&self.way_to(spot)?)
    }

    fn crop_size(&self, crop: &Spot, picture: [u32; 2]) -> [u32; 2] {
        let own = || self.canvas(crop).map(|[w, h]| [w.min(picture[0]), h.min(picture[1])]);
        match crop_shape(&self.code(crop, "crop_shape")) {
            Some(shape) => largest(picture, shape),
            None => own().unwrap_or(picture),
        }
    }

    /// The frame of a Crop node in the picture that comes into it: its left and top corner, and its size.
    pub fn crop_frame(&self, crop: &Spot) -> Option<([f64; 2], [u32; 2])> {
        let way = self.way_to(crop)?;
        let picture = self.size_after(&way)?;
        let size = self.crop_size(crop, picture);
        let shared = if let Some(Value::Pair(at)) = self.setting(crop, "crop_at") { at } else { [50.0; 2] };
        let at = way.last().and_then(|s| self.own_frame(s)).unwrap_or(shared);
        let corner = |i: usize| {
            let axis = |of: [u32; 2]| of.get(i).copied().map_or(0.0, f64::from);
            // On whole pixels: a crop never makes a picture softer.
            ((axis(picture) - axis(size)) * at.get(i).copied().unwrap_or(50.0) / 100.0).round()
        };
        Some(([corner(0), corner(1)], size))
    }
}

impl Project {
    fn lead_facts(&self, lead: Lead) -> Option<LeadFacts> {
        match lead {
            Lead::Comp(id) => self.comp(id).map(|c| LeadFacts { size: c.size, fps: c.fps, range: c.range }),
            Lead::Media(id) => {
                let facts = &self.media_item(id)?.facts;
                let fps = facts.fps?;
                let length = Frame(((facts.seconds * fps.per_second()).round() as i64).max(1));
                Some(LeadFacts { size: facts.size, fps, range: Span { start: Frame(0), end: length } })
            }
        }
    }

    /// `None` when nothing is wired to the Output, or it is not packed: then there is nothing to make a film of.
    pub fn film_facts(&self, film: &FilmId) -> Option<FilmFacts> {
        let flat = Flat::of_film(self, film)?;
        let way = flat.way_to(&film.output)?;
        let source = way.last()?;
        if flat.line_at(source)?.key != film.line {
            return None;
        }
        let lead = flat.lead_at(source)?;
        let known = self.lead_facts(lead)?;
        let encode = way.iter().find(|s| flat.is_kind(s, kind::ENCODE) && !flat.is_off(s))?.clone();
        let range = if &*flat.code(&encode, "film_range") == "own" {
            let frame = |key: &str| Frame(flat.number(&encode, key).round() as i64);
            Span { start: frame("range_first"), end: Frame(frame("range_last").0 + 1) }
        } else {
            known.range
        };
        let fps = rate(&flat.code(&encode, "film_rate")).unwrap_or(known.fps);
        let kind = flat.code(&encode, "film_kind");
        let size = flat.size_after(&way)?;
        let size = if NEEDS_EVEN.contains(&&*kind) { size.map(|n| (n & !1).max(2)) } else { size };
        Some(FilmFacts { lead, lead_fps: known.fps, size, fps, range, kind, encode, way })
    }

    /// The films of a graph that makes files, also in its groups: for each Output folder from the top of the canvas
    /// down, one for each line of its source.
    pub fn films(&self, root: GraphId) -> Vec<FilmId> {
        let mut outputs = Vec::new();
        self.outputs_in(root, &[], &mut outputs);
        outputs.into_iter().flat_map(|output| self.films_of(root, &output)).collect()
    }

    /// The films of one Output folder.
    pub fn films_of(&self, root: GraphId, output: &Spot) -> Vec<FilmId> {
        let films = || {
            let mut flat = Flat::of_line(self, root, output, 0)?;
            flat.any_line = true;
            let source = flat.way_to(output)?.pop()?;
            let (item, lines) = (flat.item(&source)?, flat.graph(&source)?.list(source.node));
            let shown = lines.iter().filter(|l| super::sources::shown_by(item, &l.key).is_some());
            Some(shown.map(|l| FilmId { output: output.clone(), line: l.key.clone() }).collect())
        };
        films().unwrap_or_default()
    }

    fn outputs_in(&self, graph: GraphId, path: &[ItemId], found: &mut Vec<Spot>) {
        const DEEPEST: usize = 64;
        let Some(home) = self.graph(graph).filter(|g| g.makes_files && path.len() < DEEPEST) else { return };
        let mut all: Vec<_> =
            home.nodes().iter().filter(|n| matches!(n.kind.as_str(), kind::FILE | kind::GROUP)).collect();
        all.sort_by(|a, b| {
            let [[ax, ay], [bx, by]] = [home.place(a.id), home.place(b.id)];
            ay.total_cmp(&by).then(ax.total_cmp(&bx))
        });
        for node in all {
            if node.kind.as_str() == kind::FILE {
                found.push(Spot { path: path.into(), node: node.id });
            } else if let Some(inner) = self.graph_of(node) {
                let path: Vec<ItemId> = path.iter().copied().chain([node.id]).collect();
                self.outputs_in(inner, &path, found);
            }
        }
    }

    /// Is the Output on, and every group it lies in?
    pub fn is_output_on(&self, output: &Spot) -> bool {
        output.path.iter().chain([&output.node]).all(|n| self.item(*n).is_some_and(|i| i.enabled))
    }
}

impl Edit<'_> {
    /// When a film stops following its comp, its own values begin as what they were.
    pub(crate) fn begin_with_the_comp(&mut self, at: &Address, was: &Value, now: &Value) {
        let Thing::Item(node) = at.owner else { return };
        if was == now || *now != Value::choice("own") {
            return;
        }
        // The choice itself is set already, so what the comp says is asked for with the old one.
        let Ok(params) = self.item(node).map(|i| &mut i.params) else { return };
        params.insert(at.param.as_str(), Prop::fixed(was.clone()));
        let project = self.project();
        let film = self.first_film_through(node);
        let facts = film.as_ref().and_then(|(film, spot)| Some((project.film_facts(film)?, film, spot)));
        let range = facts.as_ref().map(|(facts, ..)| facts.range);
        let size = facts.and_then(|(_, film, spot)| Some(Flat::of_film(project, film)?.crop_frame(spot)?.1));
        let Ok(params) = self.item(node).map(|i| &mut i.params) else { return };
        params.insert(at.param.as_str(), Prop::fixed(now.clone()));
        match (at.param.as_str(), range, size) {
            ("crop_shape", _, Some(size)) => {
                params.insert("canvas_size", Prop::fixed(Value::Pair(size.map(f64::from))))
            }
            ("film_range", Some(range), _) => {
                params.insert("range_first", Prop::fixed(Value::Number(range.start.0 as f64)));
                params.insert("range_last", Prop::fixed(Value::Number((range.end.0 - 1) as f64)));
            }
            _ => {}
        }
    }

    fn first_film_through(&self, node: ItemId) -> Option<(FilmId, Spot)> {
        let project = self.project();
        project.graphs().filter(|g| g.makes_files && !g.is_group()).find_map(|g| project.film_through(g.id, node))
    }
}

impl Project {
    /// The first film of a graph that comes through this node, and where the node lies then.
    pub fn film_through(&self, root: GraphId, node: ItemId) -> Option<(FilmId, Spot)> {
        self.films(root).into_iter().find_map(|film| {
            let way = Flat::of_film(self, &film)?.way_to(&film.output)?;
            let at = way.into_iter().chain([film.output.clone()]).find(|s| s.node == node)?;
            Some((film, at))
        })
    }

    /// Is this what a node lets through, whatever kind it is?
    pub(crate) fn passes_all(kind: &str) -> bool {
        matches!(kind, kind::REROUTE | kind::NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crop_is_the_largest_frame_of_its_shape() {
        let shape = |code| crop_shape(code).unwrap();
        assert_eq!(largest([1920, 1080], shape("9_16")), [608, 1080]);
        assert_eq!(largest([1080, 1920], shape("16_9")), [1080, 608]);
        assert_eq!(largest([1920, 1080], shape("1_1")), [1080, 1080]);
        assert_eq!(crop_shape("own"), None);
    }
}
