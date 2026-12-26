//! Keyframes that are copied. They land at the playhead, on the same values of the picked layers.

use crate::app::same_kind;
use crate::needs::when;
use crate::places::follows;
use crate::timeline::PickedKey;
use crate::{App, Notice, Reason};
use app_project::{Address, CompId, EditError, Key, LayerId, Project, StoreId, Thing};
use std::sync::Arc;

/// Keyframes as they were when they were copied.
#[derive(Debug, Clone)]
pub struct CopiedKeys {
    /// Whose ids these are: another file has others with the same numbers.
    store: StoreId,
    project: Arc<Project>,
    comp: CompId,
    keys: Vec<PickedKey>,
}

impl CopiedKeys {
    /// The layer it is on. `None` = on a group of nodes, which belongs to no layer alone.
    fn layer(&self, at: &Address) -> Option<LayerId> {
        let owner = match at.owner {
            Thing::Item(id) => self.project.holder(id)?,
            other => other,
        };
        if let Thing::Layer(id) = owner { Some(id) } else { None }
    }

    /// The layers they are on, in the order of the comp.
    fn layers(&self) -> Vec<LayerId> {
        let mut all = Vec::new();
        for layer in self.keys.iter().filter_map(|k| self.layer(&k.at)) {
            if !all.contains(&layer) {
                all.push(layer);
            }
        }
        all
    }
}

impl App {
    pub(crate) fn copy_keys(&mut self) {
        let Some(comp) = self.session.comp else { return };
        let (store, project) = (self.store.id(), Arc::clone(self.store.project()));
        let copied = CopiedKeys { store, project, comp, keys: self.picked_keys() };
        let mut names: Vec<_> = Vec::new();
        for key in &copied.keys {
            let spec = copied.project.spec(&key.at);
            names.extend(spec.map(|s| app_labels::value(s.as_ref())).filter(|n| !names.contains(n)));
        }
        self.copied_names = Some(names.join("\n"));
        self.notices.push(Notice::of_all("message.copied", "message.items_copied", &names));
        self.copied_keys = Some(copied);
    }

    /// Keyframes are what he copied last.
    pub(crate) fn has_copied_keys(&self) -> bool {
        self.copied_keys.as_ref().is_some_and(|c| c.store == self.store.id())
    }

    pub(crate) fn can_paste_keys(&self) -> Result<(), Reason> {
        when(self.has_copied_keys(), "nothing_copied")?;
        let copied = self.copied_keys.as_ref().ok_or(Reason("nothing_copied"))?;
        let is_on_nodes = copied.layers().is_empty();
        when(is_on_nodes || !self.targets().is_empty(), "no_layer_selected")?;
        let landing = self.landing_keys();
        when(!landing.is_empty(), "another_kind")?;
        when(landing.iter().all(|(at, _)| self.shows_value(at)), "only_in_composite")
    }

    /// Where each of them comes, and what it is there. The first one comes at the playhead.
    fn landing_keys(&self) -> Vec<(Address, Key)> {
        let (Some(copied), Some(comp)) = (self.copied_keys.as_ref().filter(|_| self.has_copied_keys()), self.comp())
        else {
            return Vec::new();
        };
        // From a comp with another rate they keep their seconds.
        let is_other = copied.project.comp(copied.comp).is_some_and(|c| c.fps != comp.fps);
        let other = is_other.then(|| copied.project.with_rate(copied.comp, comp.fps).ok()).flatten();
        let from = other.as_ref().unwrap_or(&copied.project);
        let found = |k: &PickedKey| Some((k.at.clone(), from.prop(&k.at)?.key(k.key)?.clone()));
        let keys: Vec<_> = copied.keys.iter().filter_map(found).collect();
        let by = self.session.frame - keys.iter().map(|(_, k)| k.frame).min().unwrap_or_default();
        let targets = self.targets();
        let targets: Vec<_> = comp.layers().map(|l| l.id).filter(|l| targets.contains(l)).collect();
        let layers = copied.layers();
        let mut out = Vec::new();
        for (at, key) in keys {
            let here = match copied.layer(&at).and_then(|l| layers.iter().position(|o| *o == l)) {
                // From one layer they go to all, from several to as many, the first to the first.
                Some(place) => {
                    let mine = targets.iter().skip(place).step_by(layers.len().max(1));
                    mine.filter_map(|to| self.same_on(from, &at, *to)).collect()
                }
                None => vec![at],
            };
            for at in here.into_iter().filter(|at| self.takes(at, &key)) {
                out.push((at, Key { frame: key.frame + by, ..key.clone() }));
            }
        }
        out
    }

    /// The value on this layer that is the same as `at` was: the second blur there is the second blur here.
    fn same_on(&self, from: &Project, at: &Address, to: LayerId) -> Option<Address> {
        let owner = match at.owner {
            Thing::Item(id) => {
                let Some(Thing::Layer(layer)) = from.holder(id) else { return None };
                let (family, item) = from.items(Thing::Layer(layer))?.get(id)?;
                let place = same_kind(from.layer(layer)?, family, item).position(|i| i.id == id)?;
                Thing::Item(same_kind(self.store.project().layer(to)?, family, item).nth(place)?.id)
            }
            _ => Thing::Layer(to),
        };
        Some(Address { owner, param: at.param.clone() })
    }

    fn takes(&self, at: &Address, key: &Key) -> bool {
        let project = self.store.project();
        let is_free = project.prop(at).is_some_and(|p| !follows(p));
        is_free && project.spec(at).is_some_and(|s| s.keyable && s.accept(&key.value).is_some())
    }

    pub(crate) fn paste_keys(&mut self) -> Result<(), EditError> {
        let landing = self.landing_keys();
        let made = self.store.edit("key.paste", self.place(), |e| {
            landing.into_iter().map(|(at, key)| e.put_key(&at, key)).collect::<Result<Vec<_>, _>>()
        })?;
        self.session.keys = made.into_iter().collect();
        Ok(())
    }
}
