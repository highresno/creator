//! Names. The one renamed gives its name to everything of its kind that is picked with it; `#` in it counts them.

use crate::keys::Panel;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason, ViewRequest};
use app_project::{EditError, Family, Name, Thing};

pub fn commands() -> Vec<Command> {
    vec![
        Command::new("layer.rename", Need::Targets, ActsOn::NotLayers, |app| {
            let active = app.session.active.filter(|a| app.targets().contains(a)).or(app.targets().last().copied());
            app.requests.extend(active.map(|l| ViewRequest::Rename(Thing::Layer(l))));
            Ok(())
        }),
        Command::new("effect_name.rename", Need::Check(an_effect), ActsOn::NotLayers, |app| {
            let effect = app.target_parts(Family::Effect).first().map(|e| Thing::Item(e.id));
            let shown = app.shown_effect().map(Thing::Item).or(effect);
            app.requests.extend(shown.map(ViewRequest::Rename));
            Ok(())
        }),
        Command::new("name.reset", Need::Check(a_renamed_name), ActsOn::AllSelected, |app| {
            app.session.pointed.name.map_or(Ok(()), |name| app.reset_name(name))
        }),
        Command::new("name.number", Need::Check(several_to_number), ActsOn::AllSelected, |app| {
            let all = to_number(app);
            app.number_names(&all)
        }),
    ]
}

fn an_effect(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.target_parts(Family::Effect).is_empty(), "no_effect_selected")
}

fn a_renamed_name(app: &App) -> Result<(), Reason> {
    let name = app.session.pointed.name.ok_or(Reason("no_name_here"))?;
    let (all, project) = (app.same_name(name), app.store.project());
    when(!all.iter().any(|t| is_locked(app, *t)), "locked")?;
    // A part or a track has no name before he gives it one.
    let is_his = |t: &Thing| match t {
        Thing::Item(_) | Thing::Track(_) => project.name(*t).is_some(),
        _ => project.name(*t).is_some_and(Name::is_renamed),
    };
    when(all.iter().any(is_his), "not_renamed")
}

fn is_locked(app: &App, thing: Thing) -> bool {
    let project = app.store.project();
    let layer = match thing {
        Thing::Layer(id) => Some(id),
        Thing::Item(id) => match project.holder(id) {
            Some(Thing::Layer(id)) => Some(id),
            _ => None,
        },
        _ => None,
    };
    let Some(comp) = project.comp_of(thing) else { return false };
    layer.and_then(|l| comp.layer(l)).is_some_and(|l| comp.is_locked(l))
}

/// What the pointer is on when that is one of several, else the picked layers.
fn to_number(app: &App) -> Vec<Thing> {
    let pointed = app.session.pointed.name.map(|n| app.same_name(n)).filter(|all| all.len() > 1);
    pointed.unwrap_or_else(|| app.in_time_order())
}

fn several_to_number(app: &App) -> Result<(), Reason> {
    let all = to_number(app);
    when(all.len() > 1, "select_several")?;
    let project = app.store.project();
    let named = numbered(app, &all).into_iter().zip(&all).any(|(n, t)| n != app_labels::thing(project, *t));
    when(named, "already_numbered")
}

/// The names as they are, a number after each. A number that is already there is replaced.
fn numbered(app: &App, all: &[Thing]) -> Vec<String> {
    let name = |thing: &Thing| {
        let name = app_labels::thing(app.store.project(), *thing);
        let without = name.rsplit_once(' ').filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        without.map_or(name.clone(), |(before, _)| before.to_owned())
    };
    all.iter().enumerate().map(|(i, t)| format!("{} {}", name(t), i + 1)).collect()
}

/// `#` becomes the number, `##` the number with a zero in front.
fn counted(typed: &str, number: usize) -> String {
    let Some(start) = typed.find('#') else { return typed.to_owned() };
    let (before, rest) = typed.split_at(start);
    let after = rest.trim_start_matches('#');
    format!("{before}{number:0width$}{after}", width = rest.len() - after.len())
}

impl App {
    /// The picked layers that can be changed, the first in time first, from the top down.
    fn in_time_order(&self) -> Vec<Thing> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let place = |id| comp.tracks.iter().position(|t| t.id == id);
        let mut all: Vec<_> = self.targets().into_iter().filter_map(|l| comp.layer(l)).collect();
        all.sort_by_key(|l| (l.span.start, std::cmp::Reverse(place(l.track))));
        all.into_iter().map(|l| Thing::Layer(l.id)).collect()
    }

    /// Everything that gets the same name as this: the picked layers when it is one of them, the picked parts of its
    /// kind when it is one of those, or what is picked in the media.
    pub fn same_name(&self, thing: Thing) -> Vec<Thing> {
        let all = match thing {
            Thing::Layer(_) => self.in_time_order(),
            Thing::Item(id) => {
                let project = self.store.project();
                let family = project.holder(id).and_then(|h| project.items(h)?.get(id)).map(|(family, _)| family);
                let parts = family.map(|f| self.target_parts(f)).unwrap_or_default();
                parts.into_iter().map(|i| Thing::Item(i.id)).collect()
            }
            Thing::Media(_) => self.as_shown(self.picked_media()),
            // A comp has its name in a tab too, and there it is about that one alone.
            Thing::Comp(_) if self.panel == Some(Panel::Media) => self.as_shown(self.picked_media()),
            Thing::Bin(_) | Thing::SmartBin(_) => self.as_shown(self.picked_bins()),
            _ => Vec::new(),
        };
        if all.contains(&thing) { all } else { vec![thing] }
    }

    /// He typed a name for this. Nothing typed = its first name.
    pub fn rename(&mut self, thing: Thing, typed: &str) -> Result<(), EditError> {
        self.rename_all(&self.same_name(thing), typed)
    }

    /// The same for things that are picked in another way: media, bins.
    pub fn rename_all(&mut self, all: &[Thing], typed: &str) -> Result<(), EditError> {
        let several = all.len() > 1;
        let name = |i: usize| if several { counted(typed, i + 1) } else { typed.to_owned() };
        self.store.edit("step.rename", self.place(), |e| {
            all.iter().enumerate().try_for_each(|(i, thing)| e.rename(*thing, &name(i)))
        })
    }

    /// Back to the name each had first.
    pub fn reset_name(&mut self, thing: Thing) -> Result<(), EditError> {
        self.rename(thing, "")
    }

    pub fn number_names(&mut self, all: &[Thing]) -> Result<(), EditError> {
        let names = numbered(self, all);
        self.store.edit("name.number", self.place(), |e| {
            all.iter().zip(&names).try_for_each(|(thing, name)| e.rename(*thing, name))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn three() -> App {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["layer.new_solid", "layer.new_empty", "layer.new_solid", "layer.select_all"] {
            commands.run(id, &mut app).unwrap();
        }
        app
    }

    fn names(app: &App) -> Vec<String> {
        app.in_time_order().iter().map(|t| app_labels::thing(app.store.project(), *t)).collect()
    }

    #[test]
    fn one_name_goes_to_all_picked_and_a_sign_counts_them() {
        let mut app = three();
        let (first, before) = (app.in_time_order()[1], names(&app));
        app.rename(first, " Sky ").unwrap();
        assert_eq!(names(&app), ["Sky", "Sky", "Sky"]);
        app.rename(first, "Sky ## b").unwrap();
        assert_eq!(names(&app), ["Sky 01 b", "Sky 02 b", "Sky 03 b"]);
        app.reset_name(first).unwrap();
        assert_eq!(names(&app), before);
        app.store.undo();
        app.pick([]);
        app.rename(first, "#1").unwrap();
        let renamed = app_labels::thing(app.store.project(), first);
        assert_eq!(renamed, "#1", "a name alone is kept as it is written");
    }

    #[test]
    fn names_are_numbered_from_left_to_right() {
        let mut app = three();
        let first = app.in_time_order()[0];
        app.rename(first, "Sky").unwrap();
        Registry::default().run("name.number", &mut app).unwrap();
        assert_eq!(names(&app), ["Sky 1", "Sky 2", "Sky 3"]);
        assert_eq!(Registry::default().why_not("name.number", &app), Some(Reason("already_numbered")));
    }
}
