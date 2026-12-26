//! Things from his library that are linked: they are as the library has them, and locked here until he takes them as his
//! own. A newer version comes in when he asks for it, never by itself.

use super::Edit;
use crate::graph::AssetLink;
use crate::refs::Refs;
use crate::{Comp, EditError, Graph, Name, Project, Thing};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Project {
    /// The graphs and comps that can not be changed: those that are linked, and all that lies in them.
    pub fn linked(&self) -> BTreeSet<Thing> {
        let is_linked = |a: &Option<AssetLink>| a.as_ref().is_some_and(|a| a.linked);
        let graphs = self.graphs().filter(|g| is_linked(&g.asset)).map(|g| Thing::Graph(g.id));
        let comps = self.comps().filter(|c| is_linked(&c.asset)).map(|c| Thing::Comp(c.id));
        let mut seen = BTreeSet::new();
        let mut next: Vec<Thing> = graphs.chain(comps).collect();
        while let Some(thing) = next.pop() {
            if seen.insert(thing) {
                next.extend(self.made_of(thing).into_iter().filter(|t| matches!(t, Thing::Graph(_) | Thing::Comp(_))));
            }
        }
        seen
    }

    /// What a comp or a graph shows and uses, straight: files, comps and graphs.
    pub fn made_of(&self, thing: Thing) -> Vec<Thing> {
        let mut out = Vec::new();
        let mut see = |t: Thing| {
            if matches!(t, Thing::Graph(_) | Thing::Comp(_) | Thing::Media(_)) && !out.contains(&t) {
                out.push(t);
            }
        };
        match thing {
            Thing::Graph(id) => self.graph(id).into_iter().for_each(|g| g.refs(&mut see)),
            Thing::Comp(id) => {
                let comp = self.comp(id);
                comp.into_iter().flat_map(|c| c.layers()).for_each(|l| l.refs(&mut see));
                comp.into_iter().flat_map(|c| c.masks()).for_each(|m| m.refs(&mut see));
            }
            _ => {}
        }
        out
    }
}

impl Project {
    /// What ties a comp or a graph to his library.
    pub fn asset_of(&self, thing: Thing) -> Option<&AssetLink> {
        match thing {
            Thing::Graph(id) => self.graph(id)?.asset.as_ref(),
            Thing::Comp(id) => self.comp(id)?.asset.as_ref(),
            _ => None,
        }
    }

    /// Everything that is tied to it, linked or not.
    pub fn assets(&self) -> impl Iterator<Item = (Thing, &AssetLink)> {
        let comps = self.comps().map(|c| Thing::Comp(c.id));
        let all = comps.chain(self.graphs().map(|g| Thing::Graph(g.id)));
        all.filter_map(|t| Some((t, self.asset_of(t)?)))
    }
}

impl Edit<'_> {
    pub fn asset(&mut self, thing: Thing) -> Result<&mut Option<AssetLink>, EditError> {
        match thing {
            Thing::Graph(id) => Ok(&mut self.graph(id)?.asset),
            Thing::Comp(id) => Ok(&mut self.comp(id)?.asset),
            _ => Err(EditError::Missing("what can be in the library")),
        }
    }

    /// A comp or a graph from the library, with what ties it to there. The same version is linked only once.
    pub fn bring_asset(&mut self, from: &Project, thing: Thing, link: AssetLink) -> Result<Thing, EditError> {
        let is_same = |(there, l): &(Thing, &AssetLink)| link.linked && **l == link && there.kind() == thing.kind();
        if let Some((there, _)) = self.project.assets().find(is_same) {
            return Ok(there);
        }
        let new = self.bring(from, thing)?;
        *self.asset(new)? = Some(link);
        Ok(new)
    }

    /// For a project that is only read from after this: what is linked or on a locked track may be changed too.
    pub fn unlock(&mut self, thing: Thing) {
        self.updated.extend(self.project.comes_with(thing));
    }

    /// The name as it is, not one that he typed.
    pub fn set_name(&mut self, thing: Thing, name: Name) -> Result<(), EditError> {
        match thing {
            Thing::Graph(id) => self.graph(id)?.name = name,
            Thing::Comp(id) => self.comp(id)?.name = name,
            _ => return Err(EditError::Missing("what can be in the library")),
        }
        Ok(())
    }

    /// Linked, or his own to change. It remembers where it is from.
    pub fn link_asset(&mut self, thing: Thing, linked: bool) -> Result<(), EditError> {
        let link = self.asset(thing)?.as_mut().ok_or(EditError::Missing("what it is linked to"))?;
        link.linked = linked;
        Ok(())
    }

    /// Another version in the place of the one that is here. Who uses it keeps the values he has given it: they go by
    /// the keys of its inputs, which are the same in every version.
    pub fn update_asset(
        &mut self,
        thing: Thing,
        from: &Project,
        source: Thing,
        link: AssetLink,
    ) -> Result<(), EditError> {
        if thing.kind() != source.kind() || !self.project.has(thing) {
            return Err(EditError::Missing("the same kind of thing"));
        }
        let is_part = |t: &Thing| *t != thing && matches!(t, Thing::Graph(_) | Thing::Comp(_));
        let parts: Vec<Thing> = self.project.comes_with(thing).into_iter().filter(is_part).collect();
        self.updated.insert(thing);
        self.updated.extend(&parts);
        let filing = if let Thing::Comp(id) = thing { self.project.comp(id).map(|c| c.filing.clone()) } else { None };
        // What followed something in the old version goes on as it did.
        let inside: Vec<Thing> = match thing {
            Thing::Comp(id) => {
                let comp = self.project.comp(id).ok_or(EditError::Missing("the comp"))?;
                let layers = comp.layers().map(|l| Thing::Layer(l.id));
                layers.chain(comp.masks().map(|m| Thing::Mask(m.id))).collect()
            }
            Thing::Graph(id) => {
                let graph = self.project.graph(id).ok_or(EditError::Missing("the graph"))?;
                graph.nodes().iter().map(|n| Thing::Item(n.id)).collect()
            }
            _ => Vec::new(),
        };
        self.remove(&inside, Frame(0))?;
        self.bring_as(from, source, Some(thing))?;
        // It is called what it is called in the library, and lies where he put it.
        let name = match source {
            Thing::Comp(id) => from.comp(id).map(|c| c.name.clone()),
            Thing::Graph(id) => from.graph(id).map(|g| g.name.clone()),
            _ => None,
        };
        self.set_name(thing, name.ok_or(EditError::Missing("its name"))?)?;
        if let (Thing::Comp(id), Some(filing)) = (thing, filing) {
            self.comp(id)?.filing = filing;
        }
        *self.asset(thing)? = Some(link);
        // From the outside in: what only the old version used goes with it.
        for old in parts {
            let is_used = |h: &Thing| *h != old && self.project.points_at(*h, |t| t == old);
            if !self.project.holders().iter().any(is_used) && self.project.asset_of(old).is_none() {
                self.remove(&[old], Frame(0))?;
            }
        }
        Ok(())
    }
}

/// What is linked is never changed here, whoever asks. It can go as a whole, become his own, or get another version. Where
/// a comp is filed is his own affair.
pub(crate) fn linked_are_left_alone(
    before: &Project,
    after: &Project,
    updated: &BTreeSet<Thing>,
) -> Result<(), EditError> {
    let is_other = |g: &&Arc<Graph>| after.graph(g.id).is_some_and(|new| !Arc::ptr_eq(g, new) && *g != new);
    let graphs = before.graphs().filter(is_other).map(|g| Thing::Graph(g.id));
    let is_other = |c: &&Arc<Comp>| {
        after.comp(c.id).is_some_and(|new| {
            let filed = || Comp { filing: c.filing.clone(), ..Comp::clone(new) };
            !Arc::ptr_eq(c, new) && *c != new && ***c != filed()
        })
    };
    let comps = before.comps().filter(is_other).map(|c| Thing::Comp(c.id));
    let changed: Vec<Thing> = graphs.chain(comps).filter(|t| !updated.contains(t)).collect();
    if changed.is_empty() {
        return Ok(());
    }
    let (was, is) = (before.linked(), after.linked());
    if changed.iter().any(|t| was.contains(t) && is.contains(t)) { Err(EditError::Linked) } else { Ok(()) }
}
