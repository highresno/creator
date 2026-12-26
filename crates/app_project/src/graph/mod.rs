//! A graph: nodes with wires between them that work a picture or a value out.

mod carry;
mod flat;
mod framing;
mod logic;
mod names;
mod numbers;
mod output;
mod ports;
mod sources;

use crate::schema::{Choices, DefaultValue, ParamSpec, Unit};
use crate::{Family, GraphId, Item, ItemId, Items, Name, ParamKey, ThingKind, Value};
use app_time::Fps;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

pub use carry::Carried;
pub use flat::{Flat, Source, Spot};
pub use framing::{Framing, fitted};
pub use logic::{chance, compare, from_hsv, logic, logic_table, map_range, math, to_hsv};
pub use names::{Clock, NameFacts, ORIGINAL, PREVIOUS, RULES, labels as rule_labels, rules_for, saved_words};
pub use numbers::{NoPictures, Numbers, Pictures, Ran, Round, Values};
pub use output::{FilmFacts, FilmId, Lead, Timing};
pub use ports::{Port, Wiring};
pub use sources::{FRAME_AT, FRAMED, of_line, shown_by};

/// Nodes that work a picture or a value out. Shared by everything that points at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    pub id: GraphId,
    pub name: Name,
    /// The rate its own keys count in: it can be used in comps with different rates.
    pub fps: Fps,
    /// The nodes.
    #[serde(default)]
    pub items: Items,
    /// Where each node lies on the canvas.
    #[serde(default)]
    pub places: BTreeMap<ItemId, [f64; 2]>,
    #[serde(default)]
    pub links: Vec<Link>,
    /// The values it asks for from who uses it. Who uses it has a value for each, by its key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<GraphInput>,
    /// What a group gives. `None` = not a group: a picture in and a picture out, for an effect on a layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Vec<Entry>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
    /// How nodes are shown. Nothing in here changes the result.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub looks: BTreeMap<ItemId, NodeLook>,
    /// The lines of a menu switch, the comps or files of a source, the rules of a name, and what goes round in a repeat
    /// (kept on its first node).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lists: BTreeMap<ItemId, Vec<Entry>>,
    /// The first and last node of each repeat.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub repeats: BTreeMap<ItemId, ItemId>,
    /// What it is in his library, when it is kept there or comes from there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<AssetLink>,
    /// Comps come in and files go out: it belongs to no layer. With `outputs` it is a group for such graphs, else it is
    /// one that stands alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub makes_files: bool,
}

/// A wire between two nodes. An input has at most one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub from: Socket,
    pub to: Socket,
}

/// Where a wire begins or ends: a picture in, a value, or something a node gives.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Socket {
    pub node: ItemId,
    pub key: ParamKey,
    /// Which number of a pair, 0 = x.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<u8>,
}

/// What goes through a wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flow {
    /// Not known yet: a reroute with nothing in it.
    Any,
    Picture,
    /// A film that is packed: it can get a name and a place, and nothing else.
    File,
    Number,
    Switch,
    Color,
    Choice,
    Curves,
    Gradient,
    Media,
    Text,
    /// Something only the app itself sets.
    Other,
}

/// A line in a list of his: an output of a group, a line of a menu, something that goes round in a repeat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub key: ParamKey,
    pub name: Name,
    pub flow: Flow,
}

/// A value of a graph that is set by who uses it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphInput {
    /// `input.<number>`: never used again in this project.
    pub key: ParamKey,
    pub name: Name,
    /// What new users of the graph start with. `Ref(None)` = a picture.
    pub default: Value,
    #[serde(default)]
    pub range: InputRange,
    /// For a dropdown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<(ParamKey, Name)>,
    /// Points at a file, not at a layer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub media: bool,
    /// A film that is packed, from who uses the group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub file: bool,
    /// A layer comes as its own source, not as it is in the comp.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_source: bool,
    /// The key of its section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<ParamKey>,
    /// Decides how something is made: no keyframes, and only another one like it can feed it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setting: bool,
    /// Not in Properties.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// His own words about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// What ties something in a project to his library. It says nothing about graphs, so that comps can have one too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetLink {
    /// Its number in the library.
    pub number: Arc<str>,
    /// It is as the library has it: locked here, and it gets what is new there. If not, it only remembers where it is
    /// from.
    #[serde(default)]
    pub linked: bool,
    /// Which version this copy is of. Empty = not known.
    #[serde(default, skip_serializing_if = "str::is_empty")]
    pub version: Arc<str>,
}

/// How the field of an input feels: taken from the value it was made for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputRange {
    pub unit: Unit,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub drag: f64,
    pub snap: f64,
    pub decimals: u8,
    /// He set its ends himself: it does not grow with what it drives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
}

/// Inputs that belong together, under one line that opens and closes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub key: ParamKey,
    pub name: Name,
    /// Closed until he opens it.
    #[serde(default)]
    pub closed: bool,
    /// The input that is its switch: it stands on the line itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switch: Option<ParamKey>,
}

/// How one node is shown.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NodeLook {
    /// Code name of a label colour, or `#RRGGBB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Arc<str>>,
    /// Set by hand. A frame has a height too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Only its header.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
    /// Without the sockets that are not used.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tidy: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub picture: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub time: bool,
    /// On an Inputs node: the one input it was made to show. `out` = the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub only: Option<ParamKey>,
    /// On a group: the sections that are the other way round than the group says.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turned: Vec<ParamKey>,
}

/// The kinds of node that are the graph itself, not something that is worked out.
pub mod kind {
    /// Shows the inputs of the graph. All of them are the same node, placed as often as he likes.
    pub const IN: &str = "in";
    pub const OUT: &str = "out";
    pub const REROUTE: &str = "reroute";
    pub const FRAME: &str = "frame";
    pub const GROUP: &str = "group";
    pub const REPEAT_IN: &str = "repeat_in";
    pub const REPEAT_OUT: &str = "repeat_out";
    pub const MENU: &str = "menu_switch";
    /// Whole comps. Only in a graph that makes files, so a comp can never hold itself.
    pub const COMP: &str = "comp_source";
    /// Films from files, whole.
    pub const MEDIA: &str = "media_source";
    pub const RESIZE: &str = "resize";
    pub const CROP: &str = "crop_frame";
    /// The picture becomes a film here.
    pub const ENCODE: &str = "encode";
    /// Decides what the film is called. It can stand anywhere on the way.
    pub const NAME: &str = "film_name";
    /// The end: everything that comes into it is put in a folder.
    pub const FILE: &str = "file_output";
    pub use crate::schema::GRAPH_EFFECT as EFFECT;

    /// The kinds that only a graph that makes files can have.
    pub fn is_for_files(kind: &str) -> bool {
        is_source(kind) || matches!(kind, RESIZE | CROP | ENCODE | NAME | FILE)
    }

    /// Films begin here: one for each line of its list.
    pub fn is_source(kind: &str) -> bool {
        matches!(kind, COMP | MEDIA)
    }

    /// The kinds with a list of their own.
    pub fn has_lines(kind: &str) -> bool {
        is_source(kind) || matches!(kind, MENU | NAME | FILE | REPEAT_IN | REPEAT_OUT)
    }
}

/// The picture on the header, and the socket of a node with one output.
pub const OUT: &str = "out";
/// The first picture into a node.
pub const IN: &str = "in";
/// The number of the round, from 0.
pub const ROUND: &str = "index";
/// Which line of a menu switch.
pub const PICK: &str = "menu_item";

/// A chain of reroutes this long is a fault.
const LONGEST: usize = 256;

impl Graph {
    pub(crate) fn empty(id: GraphId, name: Name, fps: Fps) -> Self {
        Self {
            id,
            name,
            fps,
            items: Items::default(),
            places: BTreeMap::new(),
            links: Vec::new(),
            inputs: Vec::new(),
            outputs: None,
            sections: Vec::new(),
            looks: BTreeMap::new(),
            lists: BTreeMap::new(),
            repeats: BTreeMap::new(),
            asset: None,
            makes_files: false,
        }
    }

    pub fn is_group(&self) -> bool {
        self.outputs.is_some()
    }

    /// Can this kind of node lie here? What makes files and stands alone has nothing from outside and no end of its own.
    pub fn may_hold(&self, kind: &str) -> bool {
        match (self.makes_files, self.is_group()) {
            (false, _) => !kind::is_for_files(kind),
            (true, false) => !matches!(kind, kind::IN | kind::OUT),
            (true, true) => true,
        }
    }

    pub fn nodes(&self) -> &[Item] {
        self.items.of(Family::Node)
    }

    pub fn node(&self, id: ItemId) -> Option<&Item> {
        self.nodes().iter().find(|n| n.id == id)
    }

    pub fn is_kind(&self, id: ItemId, kind: &str) -> bool {
        self.node(id).is_some_and(|n| n.kind.as_str() == kind)
    }

    pub fn input(&self, key: &str) -> Option<&GraphInput> {
        self.inputs.iter().find(|i| i.key.as_str() == key)
    }

    pub fn section(&self, key: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.key.as_str() == key)
    }

    /// What a socket gets, if it has a wire.
    pub fn link_to(&self, to: &Socket) -> Option<&Socket> {
        self.links.iter().find(|l| l.to == *to).map(|l| &l.from)
    }

    pub fn links_into(&self, node: ItemId) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(move |l| l.to.node == node)
    }

    pub fn links_from(&self, node: ItemId) -> impl Iterator<Item = &Link> {
        self.links.iter().filter(move |l| l.from.node == node)
    }

    pub fn place(&self, node: ItemId) -> [f64; 2] {
        self.places.get(&node).copied().unwrap_or([0.0; 2])
    }

    pub fn look(&self, node: ItemId) -> NodeLook {
        self.looks.get(&node).cloned().unwrap_or_default()
    }

    /// The other end of a repeat.
    pub fn mate(&self, node: ItemId) -> Option<ItemId> {
        let start = |(_, end): &(&ItemId, &ItemId)| **end == node;
        self.repeats.get(&node).copied().or_else(|| self.repeats.iter().find(start).map(|(start, _)| *start))
    }

    /// The lines of a menu, or what goes round in the repeat this node is an end of.
    pub fn list(&self, node: ItemId) -> &[Entry] {
        let own = self.lists.get(&node);
        own.or_else(|| self.lists.get(&self.mate(node)?)).map_or(&[], |l| l)
    }

    /// Everything that comes after a node, not itself.
    pub fn after(&self, node: ItemId) -> std::collections::BTreeSet<ItemId> {
        self.reach(node, |l| (l.from.node, l.to.node))
    }

    /// Everything a node needs, not itself.
    pub fn before(&self, node: ItemId) -> std::collections::BTreeSet<ItemId> {
        self.reach(node, |l| (l.to.node, l.from.node))
    }

    /// What is done again in the repeat that begins here: what lies between its ends.
    pub fn repeated(&self, start: ItemId) -> std::collections::BTreeSet<ItemId> {
        let Some(end) = self.repeats.get(&start) else { return Default::default() };
        let after = self.after(start);
        self.before(*end).into_iter().filter(|n| after.contains(n)).collect()
    }

    fn reach(&self, from: ItemId, way: impl Fn(&Link) -> (ItemId, ItemId)) -> std::collections::BTreeSet<ItemId> {
        // The two ends of a repeat hang together without a wire.
        let mut ways: BTreeMap<ItemId, Vec<ItemId>> = BTreeMap::new();
        self.links.iter().map(&way).for_each(|(a, b)| ways.entry(a).or_default().push(b));
        for (start, end) in &self.repeats {
            let socket = |node: ItemId| Socket::new(node, ROUND);
            let (a, b) = way(&Link { from: socket(*start), to: socket(*end) });
            ways.entry(a).or_default().push(b);
        }
        let (mut seen, mut next) = (std::collections::BTreeSet::new(), vec![from]);
        while let Some(node) = next.pop() {
            for other in ways.get(&node).into_iter().flatten() {
                if seen.insert(*other) {
                    next.push(*other);
                }
            }
        }
        seen.remove(&from);
        seen
    }
}

impl Socket {
    pub fn new(node: ItemId, key: &str) -> Self {
        Self { node, key: ParamKey::new(key), part: None }
    }

    pub fn part(node: ItemId, key: &str, part: u8) -> Self {
        Self { node, key: ParamKey::new(key), part: Some(part) }
    }
}

impl Flow {
    pub fn of(spec: &ParamSpec) -> Self {
        if spec.setting {
            return Self::Other;
        }
        Self::of_value(&spec.default_value(crate::schema::Sizes::none()), spec.kind())
    }

    /// The same for a value that decides how something is made, where that can be set from outside.
    pub(crate) fn of_setting(spec: &ParamSpec) -> Self {
        Self::of_value(&spec.default_value(crate::schema::Sizes::none()), spec.kind())
    }

    fn of_value(value: &Value, kind: crate::ValueKind) -> Self {
        use crate::ValueKind;
        match (value, kind) {
            (Value::Number(_) | Value::Pair(_), _) => Self::Number,
            (Value::Bool(_), _) => Self::Switch,
            (Value::Color(_), _) => Self::Color,
            (Value::Choice(_), _) => Self::Choice,
            (Value::Curves(_), _) => Self::Curves,
            (Value::Gradient(_), _) => Self::Gradient,
            (Value::Text(_), _) => Self::Text,
            (_, ValueKind::Ref(Some(ThingKind::Media))) => Self::Media,
            (_, ValueKind::Ref(Some(ThingKind::Layer))) => Self::Picture,
            _ => Self::Other,
        }
    }

    /// Everything that is one number, or one for every pixel.
    pub fn is_number(self) -> bool {
        matches!(self, Self::Picture | Self::Number | Self::Switch | Self::Color | Self::Choice)
    }

    /// The stream a graph is made of: a picture, or the film that is packed from it.
    pub fn is_stream(self) -> bool {
        matches!(self, Self::Picture | Self::File)
    }

    pub fn is_value(self) -> bool {
        !matches!(self, Self::Picture | Self::File | Self::Any)
    }

    /// May this go into that? Everything into everything; only a curve, a gradient and a file are not numbers.
    pub fn fits(self, into: Self) -> bool {
        let known = self != Self::Other && into != Self::Other;
        known && (self == Self::Any || into == Self::Any || self == into || self.is_number() && into.is_number())
    }

    /// The closer fit, for what is linked by itself and for what a list shows first.
    pub fn is_near(self, into: Self) -> bool {
        let plain = |f| matches!(f, Self::Number | Self::Switch | Self::Color);
        self == Self::Any || into == Self::Any || self == into || plain(self) && (plain(into) || into == Self::Picture)
    }

    /// For choosing one of several it fits: the lowest is the most natural. A choice from a list is the last thing a
    /// wire is meant for.
    pub fn distance(self, into: Self) -> u8 {
        match into {
            _ if self == into => 0,
            Self::Choice => 3,
            _ if self == Self::Any || into == Self::Any => 0,
            _ if self.is_near(into) => 1,
            _ => 2,
        }
    }

    /// The nearest of the kinds a list of his can hold.
    pub fn for_list(self) -> Self {
        match self {
            Self::Any | Self::Picture | Self::File => Self::Picture,
            Self::Switch | Self::Color => self,
            _ => Self::Number,
        }
    }

    pub fn start(self) -> Value {
        match self {
            Self::Switch => Value::Bool(false),
            Self::Color => Value::Color([1.0; 4]),
            _ => Value::Number(0.0),
        }
    }
}

impl Default for InputRange {
    fn default() -> Self {
        Self { unit: Unit::None, min: None, max: None, drag: 0.004, snap: 0.05, decimals: 3, own: false }
    }
}

impl InputRange {
    pub fn of(spec: &ParamSpec) -> Self {
        let ParamSpec { unit, drag, snap, decimals, .. } = *spec;
        let [min, max] = spec.ends();
        Self { unit, min, max, drag, snap, decimals, own: false }
    }
}

impl GraphInput {
    pub fn flow(&self) -> Flow {
        match &self.default {
            Value::Ref(_) if self.media => Flow::Media,
            Value::Ref(_) if self.file => Flow::File,
            Value::Ref(_) => Flow::Picture,
            value => Flow::of_value(value, value.kind()),
        }
    }

    /// The description of its value on who uses the graph.
    pub fn spec(&self) -> ParamSpec {
        let InputRange { unit, min, max, drag, snap, decimals, .. } = self.range;
        let default = match self.flow() {
            Flow::Picture | Flow::File => DefaultValue::Ref(ThingKind::Layer),
            Flow::Media => DefaultValue::Ref(ThingKind::Media),
            _ => DefaultValue::Own(self.default.clone()),
        };
        let keyable = !self.setting
            && !matches!(self.default, Value::Ref(_) | Value::Bool(_) | Value::Choice(_) | Value::Text(_));
        ParamSpec {
            key: self.key.as_str().to_owned().into(),
            name: Some(self.name.clone()),
            choices: Choices::Own(self.choices.clone().into()),
            per_pixel: self.flow() == Flow::Number && !self.setting,
            setting: self.setting,
            hidden: self.hidden,
            min,
            max,
            keyable,
            ..ParamSpec::new("", default).unit(unit).feel(drag, snap, decimals)
        }
    }
}
