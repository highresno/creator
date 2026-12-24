//! The way in to the comp he is in, through the comps it lies in. It stands still while he moves along it. A way to look,
//! never saved and never an undo step.

use crate::needs::{Reason, when};
use crate::{ActsOn, App, Command, Need, ViewRequest};
use app_project::{Comp, CompId, Layer, LayerId, LayerKind, Name, Thing};
use app_time::Frame;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A comp on the way, and the layer in the comp before it that shows it. The outermost has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub comp: CompId,
    pub layer: Option<LayerId>,
}

pub type Route = Vec<Step>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Routes {
    now: Route,
    /// The way he came the last time he was in each comp.
    seen: BTreeMap<CompId, Route>,
}

/// More than anybody makes, so a list of ways has an end.
const MOST: usize = 30;
const DEEPEST: usize = 32;

pub fn commands() -> Vec<Command> {
    let one = ActsOn::One("only one comp can be open in front");
    vec![
        Command::new("layer.open_comp", Need::Check(shows_a_comp), one, |app| {
            if let Some(layer) = app.session.active {
                app.enter(layer);
            }
            Ok(())
        }),
        Command::new("layer.precompose", Need::Targets, ActsOn::AllSelected, |app| {
            let (layers, frame) = (app.targets(), app.session.frame);
            let name = Name::next("comp", app.store.project().comps().map(|c| &c.name));
            let made = app
                .store
                .edit("layer.precompose", app.place(), |e| e.nest_layers(&layers, name, frame).map(|(_, layer)| layer));
            app.pick_new([made?]);
            Ok(())
        }),
        Command::new("comp.switch", Need::Check(another_comp), ActsOn::NotLayers, |app| {
            app.requests.push(ViewRequest::PickComp);
            Ok(())
        }),
        Command::new("comp.rename", Need::Comp, ActsOn::NotLayers, |app| {
            app.requests.extend(app.session.comp.map(|c| ViewRequest::Rename(Thing::Comp(c))));
            Ok(())
        }),
    ]
}

fn shows_a_comp(app: &App) -> Result<(), Reason> {
    let active = app.session.active.and_then(|l| app.store.project().layer(l)).ok_or(Reason("no_layer_selected"))?;
    when(matches!(active.kind, LayerKind::Comp { .. }), "not_a_comp")
}

fn another_comp(app: &App) -> Result<(), Reason> {
    let mut comps = app.store.project().comps();
    when(comps.any(|c| Some(c.id) != app.session.comp), "no_other_comp")
}

/// The frame inside at a frame outside.
fn inwards(outer: &Comp, layer: &Layer, inner: &Comp, frame: Frame) -> Frame {
    let inside = inner.frame_inside(layer.source_time(frame.0 as f64, outer.fps));
    Frame((inside + 1e-6).floor() as i64)
}

/// The first frame outside that shows this frame.
fn outwards(outer: &Comp, layer: &Layer, inner: &Comp, frame: Frame) -> Frame {
    let seconds = (frame - inner.range.start).0 as f64 / inner.fps.per_second() - layer.source_start;
    Frame((layer.span.start.0 as f64 + seconds * outer.fps.per_second() - 1e-6).ceil().max(0.0) as i64)
}

impl App {
    /// From the outermost comp to the deepest he has been in on this way. Empty when no comp is open.
    pub fn route(&self) -> Route {
        let Some(open) = self.session.comp.filter(|c| self.store.project().comp(*c).is_some()) else {
            return Vec::new();
        };
        let routes = &self.session.routes;
        let known = [Some(&routes.now), routes.seen.get(&open)].into_iter().flatten();
        let known = known.map(|r| self.that_holds(r)).find(|r| r.iter().any(|s| s.comp == open));
        self.to_the_top(known.unwrap_or_else(|| vec![Step { comp: open, layer: None }]))
    }

    /// After another comp was opened.
    pub(crate) fn keep_route(&mut self) {
        let route = self.route();
        if let Some(open) = self.session.comp {
            self.session.routes.seen.insert(open, route.clone());
        }
        self.session.routes.now = route;
    }

    /// The comps that lie in one, each once, the topmost first. One that is seen now goes before one that is not.
    pub fn comps_in(&self, comp: CompId) -> Route {
        let Some(comp) = self.store.project().comp(comp) else { return Vec::new() };
        let now = self.frame_in(comp);
        let mut out: Vec<(Step, bool)> = Vec::new();
        for layer in comp.draw_order().into_iter().rev() {
            let LayerKind::Comp { comp } = layer.kind else { continue };
            let (step, seen) = (Step { comp, layer: Some(layer.id) }, layer.span.contains(now));
            match out.iter_mut().find(|(s, _)| s.comp == comp) {
                None => out.push((step, seen)),
                Some(there) if seen && !there.1 => *there = (step, seen),
                Some(_) => {}
            }
        }
        out.into_iter().map(|(step, _)| step).collect()
    }

    /// Every way to a comp from one that lies in no other.
    pub fn ways_to(&self, comp: CompId) -> Vec<Route> {
        let (mut out, mut next) = (Vec::new(), vec![vec![Step { comp, layer: None }]]);
        while let Some(route) = next.pop().filter(|_| out.len() < MOST) {
            let mut around = self.around(route[0].comp);
            if around.is_empty() || route.len() >= DEEPEST {
                out.push(route);
                continue;
            }
            around.reverse();
            next.extend(around.into_iter().map(|step| further_out(step, &route)));
        }
        out
    }

    /// Into the comp a layer of the open comp shows.
    pub fn enter(&mut self, layer: LayerId) {
        let Some(LayerKind::Comp { comp }) = self.store.project().layer(layer).map(|l| l.kind.clone()) else { return };
        let mut route = self.route();
        let Some(at) = route.iter().position(|s| Some(s.comp) == self.session.comp) else { return };
        let step = Step { comp, layer: Some(layer) };
        if route.get(at + 1) != Some(&step) {
            route.truncate(at + 1);
            route.push(step);
        }
        self.go_along(route, at + 1);
    }

    /// To place `to` of a route, at the same moment: out to where the two ways part, then in.
    pub fn go_along(&mut self, route: Route, to: usize) {
        let (from, project) = (self.route(), Arc::clone(self.store.project()));
        let Some(target) = route.get(to).map(|s| s.comp) else { return };
        let mut frame = None;
        let start = from.iter().position(|s| Some(s.comp) == self.session.comp);
        if let Some(mut at) = start.filter(|_| from.first().map(|s| s.comp) == route.first().map(|s| s.comp)) {
            let same = from.iter().zip(&route).skip(1).take_while(|(a, b)| a == b).count();
            let parts = same.min(at).min(to);
            let mut now = self.session.frame;
            let mut step = |route: &Route, inner: usize, change: fn(&Comp, &Layer, &Comp, Frame) -> Frame| {
                let layer = route[inner].layer.and_then(|l| project.layer(l));
                if let (Some(o), Some(l), Some(i)) =
                    (project.comp(route[inner - 1].comp), layer, project.comp(route[inner].comp))
                {
                    now = change(o, l, i, now);
                }
            };
            while at > parts {
                step(&from, at, outwards);
                at -= 1;
            }
            while at < to {
                at += 1;
                step(&route, at, inwards);
            }
            frame = Some(now);
        }
        self.session.routes.now = route;
        if self.session.comp != Some(target) {
            self.open_comp(target);
            if let (Some(frame), Some(comp)) = (frame, project.comp(target)) {
                self.go_to(frame.clamp(comp.range.start, comp.range.end - Frame(1)));
            }
        }
        self.keep_route();
    }

    /// As much of a route as is still there, from the outside in.
    fn that_holds(&self, route: &Route) -> Route {
        let project = self.store.project();
        let mut out = Route::new();
        for step in route {
            let there = match (out.last(), step.layer) {
                (None, _) => project.comp(step.comp).is_some(),
                (Some(Step { comp, .. }), Some(layer)) => project
                    .comp(*comp)
                    .and_then(|c| c.layer(layer))
                    .is_some_and(|l| l.kind == LayerKind::Comp { comp: step.comp }),
                _ => false,
            };
            if !there {
                break;
            }
            out.push(*step);
        }
        out
    }

    /// The comps this one lies in: each with the layer in it that shows this one.
    fn around(&self, comp: CompId) -> Vec<Step> {
        let project = self.store.project();
        let shows = |c: &Arc<Comp>| self.comps_in(c.id).into_iter().find(|s| s.comp == comp);
        project.comps().filter_map(|c| Some(Step { comp: c.id, layer: shows(c)?.layer })).collect()
    }

    /// Up to a comp that lies in no other.
    fn to_the_top(&self, mut route: Route) -> Route {
        while route.len() < DEEPEST {
            let Some(outer) = self.around(route[0].comp).first().copied() else { break };
            route = further_out(outer, &route);
        }
        route
    }

    /// Where he is in a comp, or was when he left it.
    fn frame_in(&self, comp: &Comp) -> Frame {
        if self.session.comp == Some(comp.id) { self.session.frame } else { self.left_at(comp.id) }
    }
}

/// `outer` = a comp and the layer IN it that shows the first of the route.
fn further_out(outer: Step, route: &Route) -> Route {
    let mut out = vec![Step { comp: outer.comp, layer: None }];
    out.extend(route.iter().enumerate().map(|(i, s)| if i == 0 { Step { layer: outer.layer, ..*s } } else { *s }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    /// Three solids in a comp, the last two pre-composed, and the last of those once more.
    fn deep() -> (App, Registry, [CompId; 3]) {
        let (mut app, commands) = (App::default(), Registry::default());
        for id in ["comp.new", "layer.new_solid", "layer.new_solid", "layer.precompose"] {
            commands.run(id, &mut app).unwrap();
        }
        let main = app.session.comp.unwrap();
        let layer = app.session.active.unwrap();
        app.store.edit("later", app.place(), |e| e.move_layer(layer, Frame(10))).unwrap();
        app.go_to(Frame(25));
        commands.run("layer.open_comp", &mut app).unwrap();
        let scene = app.session.comp.unwrap();
        commands.run("layer.new_solid", &mut app).unwrap();
        commands.run("layer.precompose", &mut app).unwrap();
        commands.run("layer.open_comp", &mut app).unwrap();
        let deepest = app.session.comp.unwrap();
        (app, commands, [main, scene, deepest])
    }

    fn comps(route: &Route) -> Vec<CompId> {
        route.iter().map(|s| s.comp).collect()
    }

    #[test]
    fn the_way_stands_still_and_the_moment_stays() {
        let (mut app, _, all) = deep();
        assert_eq!((comps(&app.route()), app.session.frame), (all.to_vec(), Frame(15)));
        app.go_along(app.route(), 0);
        assert_eq!((app.session.comp, app.session.frame), (Some(all[0]), Frame(25)));
        assert_eq!(comps(&app.route()), all);
        app.go_to(Frame(30));
        app.go_along(app.route(), 2);
        assert_eq!((app.session.comp, app.session.frame), (Some(all[2]), Frame(20)));
        // A tab that has nothing to do with it has a way of its own, and he comes back to this one.
        app.open_comp(all[1]);
        assert_eq!(comps(&app.route()), all);
    }

    #[test]
    fn a_comp_that_lies_in_two_has_two_ways() {
        let (mut app, commands, all) = deep();
        assert_eq!(app.ways_to(all[2]).len(), 1);
        commands.run("comp.new", &mut app).unwrap();
        let other = app.session.comp.unwrap();
        let layer = app
            .store
            .edit("add", app.place(), |e| {
                let track = e.project().comp(other).unwrap().tracks[0].id;
                crate::place_media::add_media_layer(e, other, track, Frame(0), Thing::Comp(all[2]))
            })
            .unwrap();
        app.enter(layer);
        assert_eq!(comps(&app.route()), [other, all[2]]);
        let ways: Vec<_> = app.ways_to(all[2]).iter().map(comps).collect();
        assert_eq!(ways, [all.to_vec(), vec![other, all[2]]]);
        assert_eq!(comps(&app.comps_in(other)), [all[2]]);
        // Undo of the layer breaks the way.
        commands.run("edit.undo", &mut app).unwrap();
        app.open_comp(all[2]);
        assert_eq!(comps(&app.route()), all);
    }
}
