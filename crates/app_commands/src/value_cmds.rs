//! What is done to the one value under the pointer: copied, made to follow another one, worked out by code. When its
//! layer is picked, all picked layers follow (`App::same_value`).

use crate::app::Copied;
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Notice, Part, Reason, ViewRequest};
use app_project::{Address, Driver, Edit, EditError, Expressions, LayerId, Project, Value};
use std::collections::BTreeSet;

pub fn commands() -> Vec<Command> {
    let one = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App) -> Result<(), EditError>| {
        Command::new(id, Need::Check(need), ActsOn::AllSelected, run)
    };
    let not_layers = |id: &'static str, need: fn(&App) -> Result<(), Reason>, run: fn(&mut App)| {
        Command::new(id, Need::Check(need), ActsOn::NotLayers, move |app| {
            run(app);
            Ok(())
        })
    };
    vec![
        not_layers("value.copy_value", can_copy, copy),
        one("value.paste_value", can_paste, paste),
        one("value.paste_driver", can_follow, follow),
        one("value.remove_driver", is_driven, stop_following),
        not_layers("value.select_driven", has_driven, |app| {
            let all = driven(app);
            app.pick(all);
        }),
        not_layers("value.expression", can_have_code, |app| app.requests.push(ViewRequest::EditExpression)),
        one("value.expression_toggle", has_code, |app| {
            let on = !pointed(app).is_ok_and(|at| code_is_on(app.store.project(), &at));
            app.on_pointed("value.expression_toggle", |e, at| app_expr::turn(e, at, on))
        }),
        one("value.expression_bake", has_code_on, |app| {
            let Some(runner) = app.expressions.clone() else { return Ok(()) };
            let runner: &dyn Expressions = runner.as_ref();
            let using = app.session.active;
            app.on_pointed("value.expression_bake", |e, at| app_expr::to_keys(e, at, runner, using))
        }),
        not_layers("value.copy_expression", can_copy_code, copy_code),
        one("value.paste_expression", can_paste_code, |app| {
            let (Ok(at), Some(code)) = (pointed(app), app.session.copied_code.clone()) else { return Ok(()) };
            app.write_code_as("value.paste_expression", &at, &code)
        }),
        one("value.expression_remove", has_code, |app| app.on_pointed("value.expression_remove", app_expr::remove)),
    ]
}

fn pointed(app: &App) -> Result<Address, Reason> {
    let at = app.session.pointed.value.clone().ok_or(Reason("no_value_here"))?;
    when(app.store.project().prop_or_new(&at).is_some(), "no_value_here")?;
    Ok(at)
}

/// The value under the pointer, when it may be changed.
fn open(app: &App) -> Result<Address, Reason> {
    let at = pointed(app)?;
    when(!app.is_locked(at.owner), "locked")?;
    Ok(at)
}

// ---------- copy and paste ----------

/// The number of `value` that is meant, when it is one of several.
fn part(value: &Value, component: Option<u8>) -> Option<u8> {
    component.filter(|_| value.pair().is_some())
}

/// A value that follows another one hands on the one it follows, so no chains are made.
fn copy(app: &mut App) {
    app.session.copied = to_copy(app);
    let spec = pointed(app).ok().and_then(|at| Some(app_labels::value(app.store.project().spec(&at)?.as_ref())));
    if let Some(name) = spec {
        app.notices.push(Notice::done("message.copied", name));
    }
}

fn to_copy(app: &App) -> Option<Copied> {
    let at = pointed(app).ok()?;
    let project = app.store.project();
    let value = app.eval().value(&at, app.now()?)?;
    let component = part(&value, app.session.pointed.component);
    let drivers = &project.prop(&at)?.drivers;
    let own = |d: &&Driver| d.component.is_none() || d.component == component || value.pair().is_none();
    let (from, component) = match drivers.iter().find(own) {
        Some(driver) if driver.component.is_none() => (driver.source.clone(), component),
        Some(driver) => (driver.source.clone(), driver.source_component),
        None => (at, component),
    };
    let value = app.eval().value(&from, app.now()?).unwrap_or(value);
    Some(Copied { value, from, component })
}

fn can_copy(app: &App) -> Result<(), Reason> {
    pointed(app)?;
    let new = to_copy(app).ok_or(Reason("no_value_here"))?;
    when(app.session.copied.as_ref() != Some(&new), "already_copied")
}

/// What `was` becomes when the copied value is pasted on it. `None` = they do not go together.
fn pasted(copied: &Copied, was: &Value, component: Option<u8>) -> Option<Value> {
    let one = match (&copied.value, copied.component) {
        (value, Some(n)) => value.numbers().get(usize::from(n)).copied(),
        (value, None) => value.number(),
    };
    match (was, one) {
        (Value::Number(_), Some(n)) => Some(Value::Number(n)),
        (Value::Pair(_), Some(n)) => {
            Some(was.map(|i, old| if component.is_none_or(|c| usize::from(c) == i) { n } else { old }))
        }
        (Value::Pair(_), None) => {
            let to = copied.value.pair()?;
            let mine = |i: usize| component.is_none_or(|c| usize::from(c) == i);
            Some(was.map(|i, old| to.get(i).copied().filter(|_| mine(i)).unwrap_or(old)))
        }
        (Value::Number(_), None) => copied.value.numbers().first().map(|n| Value::Number(*n)).filter(|_| {
            // One number of a colour or of a pair says nothing by itself.
            copied.value.number().is_some()
        }),
        _ => copied.value.same_kind(was).then(|| copied.value.clone()),
    }
}

fn can_paste(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    let copied = app.session.copied.as_ref().ok_or(Reason("nothing_copied"))?;
    let project = app.store.project();
    let shown = |at: &Address| app.eval().value(at, app.now()?);
    let was = shown(&at).ok_or(Reason("no_value_here"))?;
    let new = |was: &Value| pasted(copied, was, part(was, app.session.pointed.component));
    let new_here = new(&was).and_then(|v| project.spec(&at)?.accept(&v)).ok_or(Reason("another_kind"))?;
    let component = part(&was, app.session.pointed.component);
    when(!app.follows(&at, component) && !code_is_on(project, &at), "follows_another")?;
    let changes = |at: &Address| {
        let was = shown(at)?;
        Some(new(&was).and_then(|v| project.spec(at)?.accept(&v))? != was)
    };
    when(new_here != was || app.same_value(&at).iter().any(|a| changes(a) == Some(true)), "already_there")
}

fn paste(app: &mut App) -> Result<(), EditError> {
    let (Ok(at), Some(copied)) = (pointed(app), app.session.copied.clone()) else { return Ok(()) };
    let component = app.session.pointed.component;
    let link = app.link_to_change(&at);
    app.set_value(&at, |was| {
        let component = part(was, component);
        let new = pasted(&copied, was, component).unwrap_or_else(|| was.clone());
        // On one number of a pair it is as if he typed it there: the other one goes along.
        match component.map(|c| if c == 0 { Part::X } else { Part::Y }) {
            Some(part) => part.read(&new).map_or(new, |n| part.write(was, n, link)),
            None => new,
        }
    })
}

// ---------- following another value ----------

/// How `at` would follow what was copied: the whole of it, or number by number.
fn drivers(app: &App, copied: &Copied, at: &Address) -> Vec<Driver> {
    let project = app.store.project();
    let (Some(to), Some(from)) = (project.prop_or_new(at), project.prop_or_new(&copied.from)) else {
        return Vec::new();
    };
    let component = part(&to.base, app.session.pointed.component);
    let driver = |component, source_component| Driver { component, source: copied.from.clone(), source_component };
    if component.is_none() && copied.component.is_none() && to.base.same_kind(&from.base) {
        return vec![driver(None, None)];
    }
    let all = (0..to.base.numbers().len() as u8).filter(|i| component.is_none_or(|c| c == *i));
    let single = matches!(from.base, Value::Number(_));
    match (&to.base, &from.base) {
        (Value::Number(_) | Value::Pair(_), Value::Number(_) | Value::Pair(_)) => {
            all.map(|i| driver(Some(i), copied.component.or((!single).then_some(i)))).collect()
        }
        _ => Vec::new(),
    }
}

/// Does `from` follow `to`, by itself or through others?
fn leads_to(project: &Project, from: &Address, to: &Address) -> bool {
    let (mut seen, mut next) = (BTreeSet::new(), vec![from.clone()]);
    while let Some(at) = next.pop() {
        if at == *to {
            return true;
        }
        if let Some(prop) = project.prop(&at).filter(|_| seen.insert(at.clone())) {
            next.extend(prop.drivers.iter().map(|d| d.source.clone()));
        }
    }
    false
}

/// The values that can follow what was copied.
fn followers(app: &App) -> Vec<(Address, Vec<Driver>)> {
    let (Ok(at), Some(copied)) = (pointed(app), &app.session.copied) else { return Vec::new() };
    let free = |at: &Address| !leads_to(app.store.project(), &copied.from, at);
    let all = app.same_value(&at).into_iter().filter(free).map(|at| (at.clone(), drivers(app, copied, &at)));
    all.filter(|(_, drivers)| !drivers.is_empty()).collect()
}

fn can_follow(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    let copied = app.session.copied.as_ref().ok_or(Reason("nothing_copied"))?;
    when(!leads_to(app.store.project(), &copied.from, &at), "would_follow_itself")?;
    let all = followers(app);
    when(!all.is_empty(), "another_kind")?;
    let has = |(at, new): &(Address, Vec<Driver>)| {
        let now = app.store.project().prop(at).map(|p| &p.drivers);
        new.iter().all(|d| now.is_some_and(|n| n.contains(d)))
    };
    when(!all.iter().all(has), "already_there")
}

fn follow(app: &mut App) -> Result<(), EditError> {
    let all = followers(app);
    app.store.edit("value.paste_driver", app.place(), |e| {
        all.into_iter().try_for_each(|(at, new)| {
            let whole = new.iter().any(|d| d.component.is_none());
            let prop = e.prop(&at)?;
            prop.drivers.retain(|d| !whole && d.component.is_some());
            if whole {
                prop.keys.clear();
            }
            new.into_iter().try_for_each(|driver| e.add_driver(&at, driver))
        })
    })
}

fn is_driven(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    when(app.store.project().prop(&at).is_some_and(|p| !p.drivers.is_empty()), "no_driver")
}

/// It keeps what it shows now.
fn stop_following(app: &mut App) -> Result<(), EditError> {
    let (now, component) = (app.now(), app.session.pointed.component);
    let shown: Vec<_> = pointed(app).map(|at| app.same_value(&at)).unwrap_or_default();
    let shown: Vec<_> = shown.into_iter().filter_map(|at| Some((app.eval().value(&at, now?)?, at))).collect();
    app.store.edit("value.remove_driver", app.place(), |e| {
        shown.iter().try_for_each(|(value, at)| {
            let prop = e.prop(at)?;
            let mine = part(value, component).filter(|c| prop.drivers.iter().any(|d| d.component == Some(*c)));
            prop.base = match mine {
                Some(c) => prop.base.map(|i, n| {
                    let shown = value.numbers().get(i).copied().unwrap_or(n);
                    if i == usize::from(c) { shown } else { n }
                }),
                None => value.clone(),
            };
            prop.drivers.retain(|d| mine.is_some() && d.component != mine);
            Ok(())
        })
    })
}

/// The layers with something that follows this value, or that follows the same one as it does.
impl App {
    /// Does another value follow this one?
    pub fn leads(&self, at: &Address) -> bool {
        let now = Some(self.store.revision());
        let mut leaders = self.leaders.borrow_mut();
        if leaders.0 != now {
            let project = self.store.project();
            let on_layers = project.comps().flat_map(|c| c.layers()).flat_map(|l| l.param_sets());
            let sets = on_layers.chain(project.graphs().flat_map(|g| g.nodes()).map(|n| &n.params));
            let drivers = sets.flat_map(|set| set.iter()).flat_map(|(_, prop)| &prop.drivers);
            *leaders = (now, drivers.map(|d| d.source.clone()).collect());
        }
        leaders.1.contains(at)
    }
}

fn driven(app: &App) -> Vec<LayerId> {
    let (Ok(at), Some(comp)) = (pointed(app), app.comp()) else { return Vec::new() };
    let project = app.store.project();
    let master = project.prop(&at).and_then(|p| p.drivers.first()).map_or(&at, |d| &d.source);
    let follows = |l: &&std::sync::Arc<app_project::Layer>| {
        l.param_sets().flat_map(|p| p.iter()).any(|(_, prop)| prop.drivers.iter().any(|d| d.source == *master))
    };
    comp.layers().filter(follows).map(|l| l.id).collect()
}

fn has_driven(app: &App) -> Result<(), Reason> {
    pointed(app)?;
    let all: BTreeSet<_> = driven(app).into_iter().collect();
    when(!all.is_empty(), "nothing_follows")?;
    when(app.session.picked != all, "already_selected")
}

// ---------- code ----------

fn can_have_code(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    when(app.store.project().spec(&at).is_some_and(|s| s.can_have_code()), "no_code_here")
}

fn code_is_on(project: &Project, at: &Address) -> bool {
    project.prop(at).and_then(|p| p.expression.as_ref()).is_some_and(|e| e.enabled)
}

fn has_code(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    when(app.store.project().prop(&at).is_some_and(|p| p.expression.is_some()), "no_expression")
}

fn has_code_on(app: &App) -> Result<(), Reason> {
    let at = open(app)?;
    has_code(app)?;
    when(code_is_on(app.store.project(), &at), "expression_is_off")?;
    when(app.store.project().spec(&at).is_some_and(|s| s.keyable), "no_keyframes_here")?;
    when(app.expressions.is_some(), "no_expression")
}

fn code_of(project: &Project, at: &Address) -> Option<String> {
    project.prop(at)?.expression.as_ref().map(|code| app_expr::shown(project, at, code))
}

fn copy_code(app: &mut App) {
    let Ok(at) = pointed(app) else { return };
    app.session.copied_code = code_of(app.store.project(), &at);
    app.notices.push(Notice::done("message.copied", app_labels::text("value.expression").to_owned()));
}

fn can_copy_code(app: &App) -> Result<(), Reason> {
    let code = code_of(app.store.project(), &pointed(app)?).ok_or(Reason("no_expression"))?;
    when(app.session.copied_code.as_ref() != Some(&code), "already_copied")
}

fn can_paste_code(app: &App) -> Result<(), Reason> {
    can_have_code(app)?;
    let copied = app.session.copied_code.as_ref().ok_or(Reason("nothing_copied"))?;
    let all = pointed(app).map(|at| app.same_value(&at))?;
    let has = |at: &Address| code_of(app.store.project(), at).as_ref() == Some(copied);
    when(!all.iter().all(has), "already_there")
}

impl App {
    fn on_pointed(
        &mut self,
        step: &'static str,
        change: impl Fn(&mut Edit<'_>, &Address) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let all = pointed(self).map(|at| self.same_value(&at)).unwrap_or_default();
        self.store.edit(step, self.place(), |e| all.iter().try_for_each(|at| change(e, at)))
    }

    /// The code as he writes it, one step in the end (`Store::end_drag`).
    pub fn drag_code(&mut self, at: &Address, code: &str) -> Result<(), EditError> {
        if !self.store.is_dragging() {
            self.store.begin_drag("value.expression", self.place())?;
        }
        let (all, using) = (self.same_value(at), self.session.active);
        self.store.drag(|e| all.iter().try_for_each(|at| app_expr::set(e, at, code, using)))
    }

    pub fn turn_code(&mut self, at: &Address, on: bool) -> Result<(), EditError> {
        let all = self.same_value(at);
        self.store
            .edit("value.expression_toggle", self.place(), |e| all.iter().try_for_each(|at| app_expr::turn(e, at, on)))
    }

    /// He wrote code for a value. Nothing written takes it away.
    pub fn write_code(&mut self, at: &Address, code: &str) -> Result<(), EditError> {
        self.write_code_as("value.expression", at, code)
    }

    fn write_code_as(&mut self, step: &'static str, at: &Address, code: &str) -> Result<(), EditError> {
        let (all, using) = (self.same_value(at), self.session.active);
        self.store.edit(step, self.place(), |e| all.iter().try_for_each(|at| app_expr::set(e, at, code, using)))
    }
}
