//! Keeping something in the library.

use super::library::{AssetKind, Kept, Source, next_version, pack};
use super::{graphs_meant, linked_among, once};
use crate::keys::Panel;
use crate::needs::when;
use crate::{App, Notice, Reason};
use app_project::{EditError, Expressions, Thing};
use std::sync::Arc;

/// What he said when he kept it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SaveAs {
    /// Only when it is one: several keep the names they have.
    pub name: Option<String>,
    /// The folder in the library.
    pub folder: Option<Arc<str>>,
    /// The next version of what it is from, or of what has its name, not something new. See [`App::asset_before`].
    pub over: bool,
}

impl App {
    /// What would be kept now. Picked layers become a comp in the library; one that shows a comp is that comp.
    pub fn to_save(&self) -> Result<Vec<Source>, Reason> {
        let project = self.store.project();
        let things: Vec<Thing> = match self.panel {
            Some(Panel::Nodes | Panel::Render) => {
                let graphs = graphs_meant(self);
                when(!graphs.is_empty(), "no_nodes")?;
                graphs.into_iter().map(Thing::Graph).collect()
            }
            Some(Panel::Media) => {
                let comps = self.picked_media().into_iter().filter(|t| matches!(t, Thing::Comp(_)));
                let comps = once(comps);
                when(!comps.is_empty(), "pick_a_comp")?;
                comps
            }
            _ => {
                let picked = self.selected();
                let shown: Option<Vec<_>> = picked.iter().map(|l| l.shown_comp().map(Thing::Comp)).collect();
                match (picked.as_slice(), shown) {
                    ([], _) => vec![Thing::Comp(self.session.comp.ok_or(Reason("no_comp"))?)],
                    ([_], Some(comps)) => comps,
                    (layers, _) => {
                        let comp = self.session.comp.map(Thing::Comp).ok_or(Reason("no_comp"))?;
                        when(!project.linked().contains(&comp), "linked")?;
                        let layers = layers.iter().map(|l| l.id).collect();
                        return Ok(vec![Source::Layers(layers, self.session.frame)]);
                    }
                }
            }
        };
        when(linked_among(self, &things).is_empty(), "linked")?;
        Ok(things.into_iter().map(Source::Thing).collect())
    }

    /// The name it gets when he says nothing else.
    pub fn asset_name(&self, source: &Source) -> String {
        let project = self.store.project();
        match source {
            Source::Thing(thing) => app_labels::thing(project, *thing),
            Source::Layers(layers, _) => {
                layers.last().map(|l| app_labels::thing(project, Thing::Layer(*l))).unwrap_or_default()
            }
        }
    }

    /// The one that `source` would be the next version of: what it is from, else what has this name and is the same kind
    /// of thing.
    pub fn asset_before(&self, source: &Source, name: &str) -> Option<&Arc<str>> {
        let project = self.store.project();
        let kind = match source {
            Source::Thing(thing) => AssetKind::of(project, *thing)?,
            Source::Layers(..) => AssetKind::Comp,
        };
        let from = match source {
            Source::Thing(thing) => project.asset_of(*thing).and_then(|a| self.library.entry(&a.number)),
            Source::Layers(..) => None,
        };
        let named =
            || self.library.iter().find(|(_, k)| k.kind() == kind && k.name().eq_ignore_ascii_case(name.trim()));
        from.filter(|(_, k)| k.kind() == kind).or_else(named).map(|(number, _)| number)
    }

    /// Into the library: as something new, or as the next version of what is there.
    pub fn save_assets(&mut self, sources: &[Source], how: &SaveAs) -> Result<(), EditError> {
        let mut names = Vec::new();
        for source in sources {
            let (number, kept) = self.packed(source, how, sources.len() == 1)?;
            if let Some(before) = self.library.get(&number)
                && is_same(before, &kept)
            {
                self.notices.push(Notice::new("message.asset_same", before.name()));
                continue;
            }
            if let Source::Thing(thing) = source {
                // It is what is kept now. The name he gave it there is that of the asset.
                let link = kept.link(&number, false);
                self.store.edit("asset.save", self.place(), |e| {
                    *e.asset(*thing)? = Some(link);
                    Ok(())
                })?;
            }
            names.push(kept.name());
            self.library.put(Arc::clone(&number), kept);
            self.move_assets(&[number], how.folder.as_ref());
        }
        if !names.is_empty() {
            self.notices.push(Notice::of_all("message.asset_saved", "message.assets_saved", &names));
        }
        self.session.assets.view.save_in.clone_from(&how.folder);
        Ok(())
    }

    fn packed(&self, source: &Source, how: &SaveAs, alone: bool) -> Result<(Arc<str>, Kept), EditError> {
        let typed = how.name.as_deref().map(str::trim).filter(|n| alone && !n.is_empty());
        let called = typed.map_or_else(|| self.asset_name(source), str::to_owned);
        let over = self.asset_before(source, &called).filter(|_| how.over).cloned();
        let number = over.unwrap_or_else(|| self.library.free_number());
        let before = self.library.get(&number);
        let version = next_version(&before.map(Kept::version).unwrap_or_default());
        let name = match (typed, source) {
            (Some(typed), _) if typed != self.asset_name(source) => Some(typed.to_owned()),
            (None | Some(_), Source::Layers(..)) => Some(self.asset_name(source)),
            _ => None,
        };
        let runner = self.expressions.as_deref().map(|r| r as &dyn Expressions);
        Ok((Arc::clone(&number), pack(self.store.project(), source, (&number, &version), name.as_deref(), runner)?))
    }
}

/// Nothing but the version is new.
fn is_same(before: &Kept, now: &Kept) -> bool {
    let mut store = app_project::Store::open(Arc::unwrap_or_clone(Arc::clone(&now.project))).ok();
    let link = before.project.asset_of(before.thing).cloned();
    let same = store.as_mut().and_then(|s| {
        s.edit("step.library", app_project::Place::default(), |e| {
            *e.asset(now.thing)? = link;
            Ok(())
        })
        .ok()?;
        Some(s.project().same_content(&before.project))
    });
    before.thing == now.thing && same.unwrap_or(false)
}
