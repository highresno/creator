//! Effects that were copied from one layer, to be put on others: with their values, keyframes and names.

use crate::add_cmds::Effects;
use crate::needs::when;
use crate::value_rows::RowGroup;
use crate::{App, Notice, Reason};
use app_project::{CompId, EditError, Family, ItemId, LayerId, Project, StoreId, Thing};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct CopiedEffects {
    /// Whose ids these are: another file has others with the same numbers.
    store: StoreId,
    project: Arc<Project>,
    comp: CompId,
    layer: LayerId,
    effects: Vec<ItemId>,
}

impl App {
    /// The picked effects of one layer: the active one, or else the first that has some. With the same effect picked on
    /// three layers he means that effect, and not three of them.
    fn effects_to_copy(&self) -> Option<(LayerId, Vec<ItemId>)> {
        let project = self.store.project();
        let picked: Vec<_> = self.target_parts(Family::Effect).iter().map(|i| i.id).collect();
        let on = |layer: LayerId| {
            let effects = project.layer(layer)?.items.of(Family::Effect).iter().map(|i| i.id);
            let effects: Vec<_> = effects.filter(|id| picked.contains(id)).collect();
            (!effects.is_empty()).then_some((layer, effects))
        };
        self.session.active.into_iter().chain(self.targets()).find_map(on)
    }

    pub(crate) fn copy_effects(&mut self) {
        let (Some(comp), Some((layer, effects))) = (self.session.comp, self.effects_to_copy()) else { return };
        let (store, project) = (self.store.id(), Arc::clone(self.store.project()));
        let names: Vec<_> = effects.iter().map(|id| app_labels::thing(&project, Thing::Item(*id))).collect();
        self.notices.push(Notice::of_all("message.copied", "message.items_copied", &names));
        self.copied_effects = Some(CopiedEffects { store, project, comp, layer, effects });
    }

    /// Each layer with the effects that do something there.
    fn landing_effects(&self) -> Vec<(LayerId, Vec<ItemId>)> {
        let Some(copied) = self.copied_effects.as_ref().filter(|c| c.store == self.store.id()) else {
            return Vec::new();
        };
        let kind = |id: ItemId| copied.project.item(id).map(|i| i.kind.as_str().to_owned());
        let all = self.with_picture().into_iter().map(|layer| {
            let fits = |id: &ItemId| kind(*id).is_some_and(|kind| self.may_have_effect(&kind).contains(&layer));
            (layer, copied.effects.iter().copied().filter(fits).collect::<Vec<_>>())
        });
        all.filter(|(_, effects)| !effects.is_empty()).collect()
    }

    pub(crate) fn can_paste_effects(&self) -> Result<(), Reason> {
        when(self.copied_effects.is_some(), "nothing_copied")?;
        when(self.copied_effects.as_ref().is_some_and(|c| c.store == self.store.id()), "copied_elsewhere")?;
        when(!self.targets().is_empty(), "no_layer_selected")?;
        when(!self.landing_effects().is_empty(), "not_for_this_layer")
    }

    /// Last on every picked layer. The new ones are picked then.
    pub(crate) fn paste_effects(&mut self) -> Result<(), EditError> {
        let landing = self.landing_effects();
        let (Some(copied), Some(comp)) = (self.copied_effects.clone(), self.comp()) else { return Ok(()) };
        // From a comp with another rate the keyframes keep their seconds.
        let is_other = copied.project.comp(copied.comp).is_some_and(|c| c.fps != comp.fps);
        let other = is_other.then(|| copied.project.with_rate(copied.comp, comp.fps).ok()).flatten();
        let from = other.as_ref().unwrap_or(&copied.project);
        let made: Effects = self.store.edit("part.paste", self.place(), |e| {
            let put = |(layer, effects): (LayerId, Vec<ItemId>)| {
                Ok((layer, e.paste_effects(from, copied.layer, &effects, layer)?))
            };
            landing.into_iter().map(put).collect::<Result<_, EditError>>()
        })?;
        self.show_new_effects(made);
        Ok(())
    }

    /// Their values are what he wants next, and in Composite each has a row under its layer.
    pub(crate) fn show_new_effects(&mut self, new: Effects) {
        for (layer, effects) in &new {
            effects.iter().for_each(|item| self.open_group(*layer, RowGroup::Part(*item), false));
        }
        self.session.parts = new.into_iter().flat_map(|(_, effects)| effects).collect();
    }
}

#[cfg(test)]
mod tests {
    use crate::{App, Registry};
    use app_project::{Address, Family, Item, LayerId, Thing, Value};
    use app_time::Frame;

    fn effects(app: &App, layer: LayerId) -> Vec<Item> {
        app.store.project().layer(layer).unwrap().items.of(Family::Effect).to_vec()
    }

    #[test]
    fn a_copied_effect_comes_on_all_picked_layers_with_its_values_and_keyframes() {
        let (commands, mut app) = (Registry::default(), App::default());
        for id in ["layer.new_solid", "layer.new_empty", "layer.new_solid", "layer.new_solid"] {
            commands.run(id, &mut app).unwrap();
        }
        let all: Vec<_> = app.comp().unwrap().draw_order().iter().map(|l| l.id).collect();
        let [first, empty, late, other] = all[..] else { panic!("{all:?}") };
        app.store.edit("later", app.place(), |e| e.move_layer(late, Frame(40))).unwrap();
        app.pick([first]);
        assert!(commands.why_not("part.copy", &app).is_some() && commands.why_not("part.paste", &app).is_some());
        commands.run("effect.gaussian_blur", &mut app).unwrap();
        let blur = effects(&app, first)[0].id;
        let at = Address::new(Thing::Item(blur), "radius");
        app.store
            .edit("keys", app.place(), |e| {
                e.set_key(&at, Frame(10), &Value::Number(5.0))?;
                e.set_key(&at, Frame(20), &Value::Number(50.0))?;
                e.item(blur)?.enabled = false;
                Ok(())
            })
            .unwrap();
        commands.run("part.copy", &mut app).unwrap();
        commands.run("part.delete", &mut app).unwrap();
        app.pick([empty]);
        assert!(commands.why_not("part.paste", &app).is_some(), "it has no picture to blur");
        app.pick([empty, late, other]);
        let steps = app.store.steps();
        commands.run("part.paste", &mut app).unwrap();
        assert_eq!(app.store.steps(), steps + 1);
        assert_eq!([first, empty].map(|l| effects(&app, l).len()), [0, 0]);
        for (layer, frames) in [(late, [50, 60]), (other, [10, 20])] {
            let new = effects(&app, layer);
            assert_eq!((new.len(), new[0].enabled), (1, false));
            let keys = &new[0].params.get("radius").unwrap().keys;
            assert_eq!(keys.iter().map(|k| k.frame.0).collect::<Vec<_>>(), frames, "they stay with the clip");
            assert!(app.session.parts.contains(&new[0].id));
        }
        // Once more: a second one, last in the list.
        commands.run("part.paste", &mut app).unwrap();
        assert_eq!(effects(&app, late).len(), 2);
    }
}
