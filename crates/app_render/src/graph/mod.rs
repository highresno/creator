//! The picture of a graph: from its end back to where the pictures come from. What a graph is, and all numbers in it, is
//! in `app_project::graph`; here is only what needs the card.

mod effect;
mod kept;
mod measure;
mod nodes;
mod output;
mod place;
mod repeat;
mod sources;
mod watch;

pub(crate) use kept::{Kept, key_of};
pub use watch::{SeenNode, Watched, WatchedNode};

use crate::compose::Stage;
use crate::paintings::is_paint;
use crate::passes::to_open_light;
use crate::picture::Picture;
use crate::stack::Around;
use crate::tapped::Tapped;
use app_project::graph::{Carried, Flat, Flow, Numbers, Pictures, Ran, Socket, Source, Spot, kind};
use app_project::{Family, Item, ItemId, Layer, LayerId, LayerKind, Moment, ParamKey, Project};
use kept::{Exact, Lines, Rounds, id_of};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// A look at a graph that is not the project's: nothing of it is saved or exported.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    /// These nodes and effects alone: others in the same graph or on the same layer do nothing.
    pub solo: BTreeSet<ItemId>,
    /// What comes out of this node is shown instead of the end of the graph that this effect has.
    pub shown: Option<(ItemId, Spot, ParamKey)>,
    /// What comes out of these is wanted too.
    pub watched: Option<Watched>,
    /// These effects are worked with: what goes in and comes out of them is wanted too.
    pub tapped: Vec<Tapped>,
}

impl Look {
    /// The effects of a layer that do something.
    pub(crate) fn effects<'l>(&self, layer: &'l Layer) -> impl Iterator<Item = &'l Item> + Clone + use<'l> {
        let all = layer.items.of(Family::Effect).iter();
        let alone: Vec<_> = all.clone().map(|i| i.id).filter(|id| self.solo.contains(id)).collect();
        // On a paint layer the paint is the layer: another effect alone still has it to work on.
        let is_picture = |i: &Item| layer.kind == LayerKind::Paint && is_paint(i);
        let keeps_paint = !all.clone().any(|i| alone.contains(&i.id) && is_paint(i));
        all.filter(move |i| i.enabled && (alone.is_empty() || alone.contains(&i.id) || keeps_paint && is_picture(i)))
    }
}

/// A picture and what it was made from.
#[derive(Debug, Clone)]
pub(crate) struct Made {
    pub picture: Picture,
    pub key: u64,
}

/// Where the graph is drawn.
#[derive(Clone, Copy)]
struct Site<'w> {
    /// The layer the effect is on. `None` = it makes a file.
    layer: Option<&'w Layer>,
    /// Films of image nodes are kept by it.
    id: LayerId,
    /// The frame where the films of image nodes begin.
    begins: f64,
    /// The effect that has the graph, or the Output.
    user: &'w Item,
    around: Around,
    /// The moment of the picture that is being made. A Time Offset looks at another one.
    now: Moment,
}

/// Pictures that are known in one round of a repeat. The first level is outside all of them.
#[derive(Default)]
struct Level {
    start: Option<Spot>,
    lines: Lines,
    made: HashMap<Source, Option<Made>>,
    ran: HashMap<Spot, Rc<Rounds>>,
}

pub(super) struct Walk<'w, 's> {
    stage: &'w RefCell<&'w mut Stage<'s>>,
    flat: &'w Flat<'w>,
    numbers: Numbers<'w>,
    site: Site<'w>,
    /// What goes into the effect.
    incoming: Made,
    levels: RefCell<Vec<Level>>,
    /// Being drawn, so nothing waits for itself.
    busy: RefCell<HashSet<(Source, usize)>>,
}

impl Stage<'_> {
    /// `None` = the graph changes nothing.
    pub(crate) fn graph(
        &mut self,
        (layer, user): (&Layer, &Item),
        moment: Moment,
        picture: &Picture,
        around: Around,
    ) -> Option<Picture> {
        let flat = Flat::new(self.eval.project(), user.id, &self.look.solo)?;
        let source = match &self.look.shown {
            Some((effect, spot, key)) if *effect == user.id => flat.out_of(spot, key),
            _ => flat.result()?,
        };
        let eval = self.eval.used_by(layer.id);
        let key = id_of(picture);
        let incoming = Made { picture: picture.clone(), key };
        // Where the clip would have begun: a cut or a trim never moves the film.
        let fps = self.eval.project().comp(moment.comp).map_or(0.0, |c| c.fps.per_second());
        let begins = layer.span.start.0 as f64 - layer.source_start * fps;
        let site = Site { layer: Some(layer), id: layer.id, begins, user, around, now: moment };
        let numbers = Numbers::new(&flat, &eval, moment);
        let watched = self.look.watched.as_ref().filter(|w| w.effect == user.id).map(|w| w.nodes.clone());
        let stage = RefCell::new(self);
        let walk = Walk::new(&stage, &flat, numbers, site, incoming);
        let made = walk.picture(&source);
        walk.watch(&watched.unwrap_or_default());
        Some(made?.picture)
    }
}

impl<'w, 's> Walk<'w, 's> {
    fn new(
        stage: &'w RefCell<&'w mut Stage<'s>>,
        flat: &'w Flat<'w>,
        numbers: Numbers<'w>,
        site: Site<'w>,
        incoming: Made,
    ) -> Self {
        let levels = RefCell::new(vec![Level::default()]);
        Self { stage, flat, numbers, site, incoming, levels, busy: RefCell::default() }
    }

    fn project(&self) -> &'w Project {
        self.flat.project
    }

    /// The picture that comes through a wire. A number or a colour fills one. `None` = nothing comes.
    fn picture(&self, source: &Source) -> Option<Made> {
        let level = self.level_of(source);
        if let Some(made) = self.levels.borrow().get(level).and_then(|l| l.made.get(source)) {
            let mut stage = self.stage.borrow_mut();
            if let Some(made) = made.as_ref().filter(|_| stage.graphs.is_timing) {
                // What goes into the node that is on the clock does not count.
                stage.passes.made(&made.picture.texture);
            }
            return made.clone();
        }
        let at = (source.clone(), self.levels.borrow().len());
        if !self.busy.borrow_mut().insert(at.clone()) {
            return None;
        }
        let made = self.seen(source);
        self.busy.borrow_mut().remove(&at);
        if let Some(level) = self.levels.borrow_mut().get_mut(level) {
            level.made.insert(source.clone(), made.clone());
        }
        made
    }

    /// What is not in a repeat is the same in all of its rounds.
    fn level_of(&self, source: &Source) -> usize {
        let Source::Node(spot, _) = source else { return 0 };
        let holds = |l: &Level| l.start.as_ref().is_some_and(|start| self.flat.is_in_repeat(start, spot));
        self.levels.borrow().iter().rposition(holds).unwrap_or(0)
    }

    fn is_going(&self, start: &Spot) -> bool {
        self.levels.borrow().iter().any(|l| l.start.as_ref() == Some(start))
    }

    /// Seen from outside a repeat, what is inside is as the last round left it.
    fn seen(&self, source: &Source) -> Option<Made> {
        if let Source::Node(spot, _) = source
            && let Some((start, end)) = self.flat.repeat_around(spot, &|s| self.is_going(s))
        {
            let rounds = self.rounds(&start, &end);
            if let Some(last) = &rounds.ran.last {
                return self.in_round(&start, last.clone(), rounds.last.clone(), || self.seen(source));
            }
        }
        if self.flat.flow(source) != Flow::Picture {
            return self.filled(&self.numbers.carried(source, self)?);
        }
        match source {
            Source::Incoming => Some(self.incoming.clone()),
            Source::Input { key, .. } => self.layer_input(key),
            Source::Node(spot, key) => self.node(spot, key),
            Source::Nothing => None,
        }
    }

    /// The picture on one of the ways into a node.
    fn into(&self, spot: &Spot, key: &str) -> Option<Made> {
        self.picture(&self.flat.into(spot, &Socket::new(spot.node, key))?)
    }

    fn has_wire(&self, spot: &Spot, key: &str) -> bool {
        self.flat.graph(spot).is_some_and(|g| g.link_to(&Socket::new(spot.node, key)).is_some())
    }

    fn node(&self, spot: &Spot, key: &ParamKey) -> Option<Made> {
        let item = self.flat.item(spot)?;
        let kind = item.kind.as_str();
        match kind {
            kind::REPEAT_IN => return self.line_in(spot, key),
            kind::REPEAT_OUT => return self.line_out(spot, key),
            _ if self.flat.is_off(spot) => return self.passed_on(spot, kind),
            _ => {}
        }
        match kind {
            "blend" => self.blended(spot),
            "switch" => {
                let on = self.numbers.is_on(spot, "switch_on", self);
                let (picture, number) = if on { ("b", "when_on") } else { ("a", "when_off") };
                let is_pictures = self.has_wire(spot, "a") || self.has_wire(spot, "b");
                // With pictures on it, its two numbers only count when they have a wire.
                let own =
                    || (!is_pictures || self.has_wire(spot, number)).then(|| self.number_or_picture(spot, number));
                self.into(spot, picture).or_else(|| own()?)
            }
            kind::MENU => self.number_or_picture(spot, &self.numbers.choice(spot, app_project::graph::PICK, self)),
            "time_offset" => self.offset(spot),
            "image" => self.media(spot),
            kind::COMP => self.whole_comp(spot),
            kind::RESIZE => self.resized(spot),
            kind::CROP => self.cropped(spot),
            // A name changes nothing in the picture.
            kind::NAME => self.into(spot, app_project::graph::IN),
            _ => self.own_node(spot, kind, key).unwrap_or_else(|| self.effect(spot, item)),
        }
    }

    /// A muted node gives what comes into it first.
    fn passed_on(&self, spot: &Spot, kind: &str) -> Option<Made> {
        let graph = self.flat.graph(spot)?;
        let ports = self.project().wiring(graph.id)?.ports_in(spot.node);
        let first = ports.first().and_then(|p| self.into(spot, p.key.as_str()));
        first.or_else(|| self.number_or_picture(spot, Project::number_passed_on(kind)?))
    }

    /// The picture that is wired to a value, or one filled with the value.
    fn number_or_picture(&self, spot: &Spot, key: &str) -> Option<Made> {
        let wired = self.flat.into(spot, &spot.socket(key)).filter(|s| self.flat.flow(s) == Flow::Picture);
        match wired {
            Some(source) => self.picture(&source),
            None => {
                let spec = self.numbers.spec(spot, key)?;
                self.filled(&Carried::leaving(&self.numbers.value(spot, key, self)?, &spec))
            }
        }
    }

    /// The layer's rectangle in one colour.
    fn filled(&self, carried: &Carried) -> Option<Made> {
        if matches!(carried, Carried::Whole(_)) {
            return None;
        }
        let [r, g, b] = carried.color().map(to_open_light);
        let frame = self.layer_frame();
        self.keep(key_of(&("fill", Exact(&[r, g, b]), &frame)), |stage| {
            let texture = stage.passes.room(frame.size);
            stage.passes.fill(&texture, [r, g, b, 1.0]);
            Some(frame.holding(texture))
        })
    }

    /// What is there already, or what `draw` gives now. In the rounds of a repeat nothing is kept: there may be a
    /// thousand of them.
    fn keep(&self, key: u64, draw: impl FnOnce(&mut Stage<'s>) -> Option<Picture>) -> Option<Made> {
        let mut stage = self.stage.borrow_mut();
        let known = if stage.graphs.is_timing { None } else { stage.graphs.picture(key) };
        let picture = match known {
            Some(picture) => picture,
            None => {
                let picture = draw(&mut stage);
                if self.levels.borrow().len() == 1 {
                    stage.graphs.keep(key, picture.clone());
                }
                picture
            }
        };
        picture.map(|picture| Made { picture, key })
    }
}

impl Pictures for Walk<'_, '_> {
    fn average(&self, picture: &Source) -> Option<[f64; 3]> {
        Some(self.measured(&self.picture(picture)?)?.average)
    }

    fn after_repeat(&self, end: &Spot) -> Option<Ran> {
        let start = self.numbers.start_of(end)?;
        Some(self.rounds(&start, end).ran.clone())
    }
}

fn is_adjustment(layer: Option<&Layer>) -> bool {
    layer.is_some_and(|l| l.kind == LayerKind::Adjustment)
}
