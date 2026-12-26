//! Where films begin: the lines of a Comps or a Media node, each a film of its own. A film that is made knows which line
//! it is of, and every source on its way shows that one.

use super::{Entry, Flat, Spot, kind};
use crate::schema::{DefaultValue, ParamSpec, Unit};
use crate::{
    AnyId, CompId, Family, Item, LayerKind, MediaId, Name, ParamKey, Project, Prop, Span, Thing, ThingKind, Value,
};
use app_time::Frame;
use std::collections::BTreeMap;
use std::sync::Arc;

/// He has moved the frame of a crop for this line alone.
pub const FRAMED: &str = "framed";
/// Where the frame lies then, in shares of the room there is.
pub const FRAME_AT: &str = "frame_at";

/// A value that belongs to a line of a list.
pub fn of_line(line: &ParamKey, of: &str) -> String {
    format!("{}.{of}", line.as_str())
}

/// Where a frame lies in a picture that is larger: 0 % = at the left or the top.
pub(crate) const MIDDLE: DefaultValue = DefaultValue::Pair(50.0, 50.0);

/// What a line of a source holds: what it shows, and how it is cropped.
pub(super) fn line_specs(kind: &ParamKey, line: &Entry) -> [ParamSpec; 3] {
    let to = if kind.as_str() == kind::COMP { ThingKind::Comp } else { ThingKind::Media };
    let made = |key: String, spec: ParamSpec| ParamSpec { key: key.into(), name: Some(line.name.clone()), ..spec };
    [
        made(line.key.as_str().to_owned(), ParamSpec::picker("", to).setting()),
        made(of_line(&line.key, FRAMED), ParamSpec::switch("", false).setting().hidden()),
        made(
            of_line(&line.key, FRAME_AT),
            ParamSpec::new("", MIDDLE).range(0.0, 100.0).unit(Unit::Percent).setting().hidden(),
        ),
    ]
}

impl Entry {
    /// A line of a source.
    pub(crate) fn source(key: ParamKey) -> Self {
        Self { key, name: Name::Word("port.source".into()), flow: super::Flow::Other }
    }
}

/// What a line of a source node shows, if it shows anything.
pub fn shown_by(node: &Item, line: &ParamKey) -> Option<Thing> {
    match node.params.get(line.as_str()).map(|p| &p.base) {
        Some(Value::Ref(thing)) => *thing,
        _ => None,
    }
}

impl Flat<'_> {
    /// The line of a source that this film is of. A shorter list goes on with its last one.
    pub fn line_at(&self, spot: &Spot) -> Option<&Entry> {
        self.item(spot).filter(|i| kind::is_source(i.kind.as_str()))?;
        let lines = self.graph(spot)?.list(spot.node);
        lines.get(self.line).or(lines.last())
    }

    fn shown_at(&self, spot: &Spot) -> Option<Thing> {
        shown_by(self.item(spot)?, &self.line_at(spot)?.key)
    }

    /// The comp a source shows in this film.
    pub fn comp_at(&self, spot: &Spot) -> Option<CompId> {
        if let Some(Thing::Comp(id)) = self.shown_at(spot) { Some(id) } else { None }
    }

    /// The file a source shows in this film.
    pub fn media_at(&self, spot: &Spot) -> Option<MediaId> {
        if let Some(Thing::Media(id)) = self.shown_at(spot) { Some(id) } else { None }
    }

    /// Where he has put the frame for the line of this source, when he has moved it there.
    pub(super) fn own_frame(&self, source: &Spot) -> Option<[f64; 2]> {
        let (item, line) = (self.item(source)?, self.line_at(source)?);
        let value = |of: &str| item.params.get(&of_line(&line.key, of)).map(|p| &p.base);
        match (value(FRAMED), value(FRAME_AT)) {
            (Some(Value::Bool(true)), Some(Value::Pair(at))) => Some(*at),
            _ => None,
        }
    }
}

/// The comps that stand in for files have their numbers from here on, far above any the app gives out. The same file has
/// the same numbers every time, so what is kept about it is found again.
const STAND_INS: u64 = 1 << 52;
const EACH: u64 = 16;

impl Project {
    /// The same project where every film in a Media node is a comp with that film in it. For making films and showing
    /// them only: such a project is never edited or saved. `None` = there are none.
    pub fn with_files_as_comps(&self) -> Option<Self> {
        let nodes = || {
            let graphs = self.graphs().filter(|g| g.makes_files);
            graphs.flat_map(|g| g.nodes()).filter(|n| n.kind.as_str() == kind::MEDIA)
        };
        let media = |p: &Prop| if let Value::Ref(Some(Thing::Media(id))) = p.base { Some(id) } else { None };
        let used: std::collections::BTreeSet<MediaId> =
            nodes().flat_map(|n| n.params.iter().filter_map(|(_, p)| media(p))).collect();
        if used.is_empty() {
            return None;
        }
        let mut new = self.clone();
        let next = new.next_id;
        let mut comps: BTreeMap<MediaId, CompId> = BTreeMap::new();
        for id in used {
            new.next_id = STAND_INS + id.number() * EACH;
            comps.extend(new.comp_of_file(id).map(|comp| (id, comp)));
        }
        new.next_id = next;
        for graph in new.graphs.values_mut().filter(|g| g.makes_files) {
            for node in Arc::make_mut(graph).items.of_mut(Family::Node).iter_mut() {
                if node.kind.as_str() != kind::MEDIA {
                    continue;
                }
                node.kind = ParamKey::new(kind::COMP);
                for (_, prop) in node.params.iter_mut() {
                    if let Some(id) = media(prop) {
                        prop.base = Value::Ref(comps.get(&id).copied().map(Thing::Comp));
                    }
                }
            }
        }
        Some(new)
    }

    fn comp_of_file(&mut self, id: MediaId) -> Option<CompId> {
        let item = Arc::clone(self.media_item(id)?);
        let fps = item.facts.fps?;
        let length = Frame(((item.facts.seconds * fps.per_second()).round() as i64).max(1));
        let mut edit = crate::edit::Edit::new(self);
        let comp = edit.add_comp(item.name.clone(), item.facts.size, fps, length);
        let track = edit.project().comp(comp)?.tracks.first()?.id;
        let span = Span { start: Frame(0), end: length };
        edit.add_layer(comp, track, span, LayerKind::Video { media: id }, Name::Source).ok()?;
        Some(comp)
    }
}
