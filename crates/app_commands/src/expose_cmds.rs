//! Values of a comp that are set by who shows it: a title that says something else each time.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_project::{Address, CompId, EditError, LayerId, ParamKey, SOURCE_FILE, Thing};

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("value.expose", Need::Check(can_expose), ActsOn::WholeComp, |app| {
            let all = pointed(app);
            app.store.edit("value.expose", app.place(), |e| all.iter().try_for_each(|at| e.expose(at).map(|_| ())))
        }),
        Command::new("value.unexpose", Need::Check(can_unexpose), ActsOn::WholeComp, |app| {
            let all = pointed(app);
            app.stop_exposing("value.unexpose", &all)
        }),
        Command::new("layer.expose_file", Need::Check(can_expose_file), ActsOn::WholeComp, |app| {
            let all = files(app);
            app.store.edit("layer.expose_file", app.place(), |e| all.iter().try_for_each(|at| e.expose(at).map(|_| ())))
        }),
        Command::new("layer.unexpose_file", Need::Check(can_unexpose_file), ActsOn::WholeComp, |app| {
            let all = files(app);
            app.stop_exposing("layer.unexpose_file", &all)
        }),
        Command::new("layer.push_exposed", Need::Check(can_push), ActsOn::AllUsers, |app| {
            let all = pushed(app);
            app.store.edit("layer.push_exposed", app.place(), |e| all.iter().try_for_each(|l| e.push_exposed(*l)))
        }),
    ]
}

/// The value under the pointer, on all picked layers.
fn pointed(app: &App) -> Vec<Address> {
    let at = app.session.pointed.value.as_ref();
    let at = at.filter(|at| app.store.project().comp_of(at.owner).is_some());
    at.map(|at| app.same_value(at)).unwrap_or_default()
}

fn files(app: &App) -> Vec<Address> {
    let project = app.store.project();
    let has_file = |l: &LayerId| project.layer(*l).is_some_and(|l| l.kind.media().is_some());
    app.targets().into_iter().filter(has_file).map(|l| Address::layer(l, SOURCE_FILE)).collect()
}

fn may_expose(app: &App, all: &[Address]) -> Result<(), Reason> {
    when(all.iter().any(|at| !app.is_exposed(at)), "is_exposed")?;
    when(all.iter().all(|at| !app.is_linked_comp(at.owner)), "linked")
}

fn may_stop(app: &App, all: &[Address]) -> Result<(), Reason> {
    when(all.iter().any(|at| app.is_exposed(at)), "not_exposed")?;
    when(all.iter().all(|at| !app.is_linked_comp(at.owner)), "linked")
}

fn can_expose(app: &App) -> Result<(), Reason> {
    let all = pointed(app);
    when(!all.is_empty(), "no_value_here")?;
    when(all.iter().all(|at| app.store.project().can_be_set_outside(at)), "only_inside")?;
    may_expose(app, &all)
}

fn can_unexpose(app: &App) -> Result<(), Reason> {
    let all = pointed(app);
    when(!all.is_empty(), "no_value_here")?;
    may_stop(app, &all)
}

fn can_expose_file(app: &App) -> Result<(), Reason> {
    let all = files(app);
    when(!all.is_empty(), "no_file_on_layer")?;
    may_expose(app, &all)
}

fn can_unexpose_file(app: &App) -> Result<(), Reason> {
    let all = files(app);
    when(!all.is_empty(), "no_file_on_layer")?;
    may_stop(app, &all)
}

/// The picked layers that say something about the comp they show.
fn pushed(app: &App) -> Vec<LayerId> {
    let project = app.store.project();
    let says = |l: &LayerId| {
        let layer = project.layer(*l);
        layer.is_some_and(|l| {
            project.comp_specs(l).iter().any(|s| project.is_changed(&Address::layer(l.id, s.key.as_ref())))
        })
    };
    app.targets().into_iter().filter(says).collect()
}

fn can_push(app: &App) -> Result<(), Reason> {
    let project = app.store.project();
    let all = pushed(app);
    when(!all.is_empty(), "nothing_to_push")?;
    let comps = all.iter().filter_map(|l| project.layer(*l)?.shown_comp());
    when(comps.into_iter().all(|c| !app.is_linked_comp(Thing::Comp(c))), "linked")
}

impl App {
    /// Is this value of a comp set by who shows it?
    pub fn is_exposed(&self, at: &Address) -> bool {
        self.store.project().comp_of(at.owner).is_some_and(|c| c.input_of(at).is_some())
    }

    fn stop_exposing(&mut self, step: &'static str, all: &[Address]) -> Result<(), EditError> {
        self.store.edit(step, self.place(), |e| {
            for at in all {
                let Some(comp) = e.project().comp_of(at.owner) else { continue };
                if let Some((comp, key)) = comp.input_of(at).map(|i| (comp.id, i.key.clone())) {
                    e.remove_exposed(comp, key.as_str())?;
                }
            }
            Ok(())
        })
    }

    pub fn remove_exposed(&mut self, comp: CompId, key: &ParamKey) -> Result<(), EditError> {
        self.store.edit("value.unexpose", self.place(), |e| e.remove_exposed(comp, key.as_str()))
    }

    /// He typed another name for it.
    pub fn name_exposed(&mut self, comp: CompId, key: &ParamKey, typed: &str) -> Result<(), EditError> {
        self.store.edit("step.rename", self.place(), |e| {
            let input = e.exposed(comp, key.as_str())?;
            input.name = input.name.renamed(typed);
            Ok(())
        })
    }

    /// The order they stand in, for all who show the comp.
    pub fn sort_exposed(&mut self, comp: CompId, order: &[usize]) -> Result<(), EditError> {
        self.store.edit("step.sort_inputs", self.place(), |e| {
            let all = &mut e.comp(comp)?.inputs;
            let sorted: Vec<_> = order.iter().filter_map(|i| all.get(*i).cloned()).collect();
            if sorted.len() == all.len() {
                *all = sorted;
            }
            Ok(())
        })
    }
}
