//! Everything in a project that points at something else, in one place. Delete, copy, paste, pre-compose and the check
//! all go through here, so none of them can forget a kind of pointer. A new field that holds an id must be added to
//! both functions of its type; the test at the end finds a difference between them.

use crate::{CompInput, Graph, Item, Items, Layer, LayerId, LayerKind, Mask, ParamSet, Prop, Thing, Value};

pub type See<'a> = &'a mut dyn FnMut(Thing);
/// What a pointer should point at instead. `None` = at nothing.
pub type Change<'a> = &'a dyn Fn(Thing) -> Option<Thing>;

pub trait Refs {
    fn refs(&self, see: See<'_>);
    fn change_refs(&mut self, to: Change<'_>);

    fn points_at(&self, wanted: impl Fn(Thing) -> bool) -> bool
    where
        Self: Sized,
    {
        let mut found = false;
        self.refs(&mut |thing| found |= wanted(thing));
        found
    }
}

fn change_layer(slot: &mut Option<LayerId>, to: Change<'_>) {
    *slot = slot.and_then(|id| match to(Thing::Layer(id)) {
        Some(Thing::Layer(new)) => Some(new),
        _ => None,
    });
}

impl Refs for Value {
    fn refs(&self, see: See<'_>) {
        if let Self::Ref(Some(thing)) = self {
            see(*thing);
        }
    }
    fn change_refs(&mut self, to: Change<'_>) {
        if let Self::Ref(slot) = self {
            *slot = slot.and_then(to);
        }
    }
}

impl Refs for Prop {
    fn refs(&self, see: See<'_>) {
        self.base.refs(see);
        self.keys.iter().for_each(|k| k.value.refs(see));
        self.drivers.iter().for_each(|d| see(d.source.owner));
        self.expression.iter().flat_map(|e| &e.refs).flatten().for_each(|t| see(*t));
    }
    fn change_refs(&mut self, to: Change<'_>) {
        self.values_mut().for_each(|value| value.change_refs(to));
        self.drivers.retain_mut(|d| match to(d.source.owner) {
            Some(owner) => {
                d.source.owner = owner;
                true
            }
            None => false,
        });
        self.expression.iter_mut().flat_map(|e| &mut e.refs).for_each(|slot| *slot = slot.and_then(to));
    }
}

impl Refs for ParamSet {
    fn refs(&self, see: See<'_>) {
        self.iter().for_each(|(_, p)| p.refs(see));
    }
    fn change_refs(&mut self, to: Change<'_>) {
        self.iter_mut().for_each(|(_, p)| p.change_refs(to));
    }
}

impl Refs for Item {
    fn refs(&self, see: See<'_>) {
        self.params.refs(see);
    }
    fn change_refs(&mut self, to: Change<'_>) {
        self.params.change_refs(to);
    }
}

impl Refs for Items {
    fn refs(&self, see: See<'_>) {
        self.all().for_each(|(_, i)| i.refs(see));
    }
    fn change_refs(&mut self, to: Change<'_>) {
        self.all_mut().for_each(|(_, i)| i.change_refs(to));
    }
}

impl Refs for Layer {
    fn refs(&self, see: See<'_>) {
        if let Some(parent) = self.parent {
            see(Thing::Layer(parent));
        }
        match self.kind {
            LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media } => {
                see(Thing::Media(media));
            }
            LayerKind::Comp { comp } => see(Thing::Comp(comp)),
            LayerKind::Solid
            | LayerKind::Empty
            | LayerKind::Adjustment
            | LayerKind::Text
            | LayerKind::Vector
            | LayerKind::Paint
            | LayerKind::Camera
            | LayerKind::Trace
            | LayerKind::Survey => {}
        }
        self.params.refs(see);
        self.items.refs(see);
    }
    /// What the layer shows can be changed but not taken away: the layer itself must go then.
    fn change_refs(&mut self, to: Change<'_>) {
        change_layer(&mut self.parent, to);
        match &mut self.kind {
            LayerKind::Image { media } | LayerKind::Video { media } | LayerKind::Audio { media } => {
                if let Some(Thing::Media(new)) = to(Thing::Media(*media)) {
                    *media = new;
                }
            }
            LayerKind::Comp { comp } => {
                if let Some(Thing::Comp(new)) = to(Thing::Comp(*comp)) {
                    *comp = new;
                }
            }
            LayerKind::Solid
            | LayerKind::Empty
            | LayerKind::Adjustment
            | LayerKind::Text
            | LayerKind::Vector
            | LayerKind::Paint
            | LayerKind::Camera
            | LayerKind::Trace
            | LayerKind::Survey => {}
        }
        self.params.change_refs(to);
        self.items.change_refs(to);
    }
}

impl Refs for CompInput {
    fn refs(&self, see: See<'_>) {
        see(self.of.owner);
    }
    /// The value it stands for can be another one but not nothing: the input itself must go then.
    fn change_refs(&mut self, to: Change<'_>) {
        if let Some(owner) = to(self.of.owner) {
            self.of.owner = owner;
        }
    }
}

impl Refs for Mask {
    fn refs(&self, see: See<'_>) {
        self.follows.iter().for_each(|l| see(Thing::Layer(*l)));
        self.params.refs(see);
        self.items.refs(see);
    }
    fn change_refs(&mut self, to: Change<'_>) {
        change_layer(&mut self.follows, to);
        self.params.change_refs(to);
        self.items.change_refs(to);
    }
}

impl Refs for Graph {
    fn refs(&self, see: See<'_>) {
        self.items.refs(see);
        self.places.keys().for_each(|n| see(Thing::Item(*n)));
        self.links.iter().flat_map(|l| [l.from.node, l.to.node]).for_each(|n| see(Thing::Item(n)));
        self.looks.keys().chain(self.lists.keys()).for_each(|n| see(Thing::Item(*n)));
        self.repeats.iter().flat_map(|(a, b)| [*a, *b]).for_each(|n| see(Thing::Item(n)));
        self.inputs.iter().for_each(|i| i.default.refs(see));
    }
    fn change_refs(&mut self, to: Change<'_>) {
        let node = |id| match to(Thing::Item(id)) {
            Some(Thing::Item(new)) => Some(new),
            _ => None,
        };
        self.items.change_refs(to);
        self.places = std::mem::take(&mut self.places).into_iter().filter_map(|(n, p)| Some((node(n)?, p))).collect();
        self.looks = std::mem::take(&mut self.looks).into_iter().filter_map(|(n, l)| Some((node(n)?, l))).collect();
        self.lists = std::mem::take(&mut self.lists).into_iter().filter_map(|(n, l)| Some((node(n)?, l))).collect();
        let repeats = std::mem::take(&mut self.repeats).into_iter();
        self.repeats = repeats.filter_map(|(a, b)| Some((node(a)?, node(b)?))).collect();
        self.inputs.iter_mut().for_each(|i| i.default.change_refs(to));
        self.links.retain_mut(|l| match (node(l.from.node), node(l.to.node)) {
            (Some(from), Some(to)) => {
                (l.from.node, l.to.node) = (from, to);
                true
            }
            _ => false,
        });
    }
}
