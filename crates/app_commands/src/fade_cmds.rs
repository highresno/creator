//! Fades at the ends of clips, and clips that go over into the next: from search and menus, and by the handles on the
//! clips. For all picked clips.

use crate::needs::when;
use crate::{ActsOn, App, Command, Need, OnFade, Reason};
use app_project::{Comp, EditError, End, Layer, LayerId};
use app_time::Frame;
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn commands() -> Vec<Command> {
    let all = ActsOn::AllSelected;
    vec![
        Command::new("fade.in", Need::Check(|a| may_fade(a, End::Start)), all, |a| fade(a, End::Start)),
        Command::new("fade.out", Need::Check(|a| may_fade(a, End::Finish)), all, |a| fade(a, End::Finish)),
        Command::new(
            "fade.cross",
            Need::Check(may_cross),
            ActsOn::Picked("the cuts between them, or beside one"),
            |a| {
                let (cuts, second) = (cuts(a), a.second());
                a.store.edit("fade.cross", a.place(), |e| {
                    cuts.into_iter().try_for_each(|[from, to]| e.set_cross(from, to, second))
                })
            },
        ),
        Command::new("fade.remove", Need::Check(may_remove), all, |a| {
            let layers = a.targets();
            a.store.edit("fade.remove", a.place(), |e| {
                for layer in layers {
                    let comp =
                        e.project().comp_of(app_project::Thing::Layer(layer)).ok_or(EditError::Missing("the comp"))?;
                    let own = comp.layer(layer).ok_or(EditError::Missing("the layer"))?;
                    for cross in [comp.cross_into(own), comp.cross_out_of(own)].into_iter().flatten() {
                        e.set_cross(cross.from, cross.to, Frame(0))?;
                    }
                    e.layer(layer)?.fades = Default::default();
                }
                Ok(())
            })
        }),
    ]
}

/// There is something of it to see or hear that can come and go.
pub fn can_fade(app: &App, layer: &Layer) -> bool {
    layer.kind.has_picture() || app.store.project().has_sound(&layer.kind)
}

/// Clips that lie right beside each other on a track, or go over into each other.
pub fn are_joined(comp: &Comp, from: &Layer, to: &Layer) -> bool {
    from.track == to.track && (from.span.end == to.span.start || comp.cross_into(to).is_some_and(|c| c.from == from.id))
}

/// The cuts between picked clips. With none of those, the ones beside the picked clips.
fn cuts(app: &App) -> Vec<[LayerId; 2]> {
    let Some(comp) = app.comp() else { return Vec::new() };
    let targets: BTreeSet<_> = app.targets().into_iter().collect();
    let mut found: Vec<[&Arc<Layer>; 2]> = Vec::new();
    for from in comp.layers().filter(|l| can_fade(app, l)) {
        let tos = comp.layers().filter(|to| can_fade(app, to) && are_joined(comp, from, to));
        found.extend(tos.map(|to| [from, to]));
    }
    let with = |least: usize| -> Vec<[LayerId; 2]> {
        let is_in = |cut: &&[&Arc<Layer>; 2]| cut.iter().filter(|l| targets.contains(&l.id)).count() >= least;
        found.iter().filter(is_in).map(|cut| cut.map(|l| l.id)).collect()
    };
    let between = with(2);
    if between.is_empty() { with(1) } else { between }
}

fn may_cross(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let cuts = cuts(app);
    when(!cuts.is_empty(), "no_cut_beside")?;
    let long = |project: &app_project::Project| -> Vec<_> {
        cuts.iter().map(|[from, to]| [from, to].map(|l| project.layer(*l).map(|l| (l.span, l.fades)))).collect()
    };
    let second = app.second();
    let tried = app.store.tried(|e| cuts.iter().try_for_each(|[from, to]| e.set_cross(*from, *to, second)));
    when(tried.is_ok_and(|p| long(&p) != long(app.store.project())), "no_more_film")
}

fn may_fade(app: &App, end: End) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.fading(end).is_empty(), "not_for_this_layer")?;
    let (fading, second) = (app.fading(end), app.second());
    let tried = app.store.tried(|e| fading.iter().try_for_each(|l| e.set_fade(*l, end, second)));
    let fades = |p: &app_project::Project| fading.iter().map(|l| p.layer(*l).map(|l| l.fades)).collect::<Vec<_>>();
    when(tried.is_ok_and(|p| fades(&p) != fades(app.store.project())), "already_so")
}

fn fade(app: &mut App, end: End) -> Result<(), EditError> {
    let (fading, second) = (app.fading(end), app.second());
    let step = if end == End::Start { "fade.in" } else { "fade.out" };
    app.store.edit(step, app.place(), |e| fading.into_iter().try_for_each(|l| e.set_fade(l, end, second)))
}

fn may_remove(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    let has = |l: &&Arc<Layer>| !l.fades.is_none() || app.comp().is_some_and(|c| c.cross_out_of(l).is_some());
    when(app.selected().iter().any(has), "no_fades")
}

impl App {
    /// As long as a new fade is: a second.
    pub fn second(&self) -> Frame {
        self.comp().map_or(Frame(1), |c| Frame(c.fps.per_second().round() as i64))
    }

    /// The picked clips that can have a fade at this end. Where one goes over into another it has none of its own.
    fn fading(&self, end: End) -> Vec<LayerId> {
        self.free_at(&self.targets(), end)
    }

    fn free_at(&self, layers: &[LayerId], end: End) -> Vec<LayerId> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let is_free = |l: &&Arc<Layer>| {
            let cross = if end == End::Start { comp.cross_into(l) } else { comp.cross_out_of(l) };
            can_fade(self, l) && cross.is_none()
        };
        layers.iter().filter_map(|l| comp.layer(*l)).filter(is_free).map(|l| l.id).collect()
    }

    /// The handles he pulls follow the pointer: each fade is so much longer than it was when the drag began.
    pub fn pull_fades(&mut self, layers: &[LayerId], end: End, by: Frame) -> Result<(), EditError> {
        if !self.begin_fading(by != Frame(0))? {
            return Ok(());
        }
        let free = self.free_at(layers, end);
        self.store.drag(|e| {
            for layer in &free {
                let was = e.layer(*layer)?.fades_now().at(end).long;
                e.set_fade(*layer, end, was + by)?;
            }
            Ok(())
        })
    }

    /// How the line goes over, at this end of all these clips.
    pub fn bend_fades(&mut self, layers: &[LayerId], end: End, bend: f64) -> Result<(), EditError> {
        self.begin_fading(true)?;
        self.store.drag(|e| layers.iter().try_for_each(|l| e.bend_fade(*l, end, bend)))
    }

    /// Two clips go over into each other for so long.
    pub fn pull_cross(&mut self, [from, to]: [LayerId; 2], long: Frame) -> Result<(), EditError> {
        self.begin_fading(true)?;
        self.store.drag(|e| e.set_cross(from, to, long))
    }

    fn begin_fading(&mut self, moved: bool) -> Result<bool, EditError> {
        if !self.store.is_dragging() {
            if !moved {
                return Ok(false);
            }
            self.store.begin_drag("step.fade", self.place())?;
        }
        Ok(true)
    }

    /// The clips a handle is for: all picked ones when this is one of them.
    pub fn faded_with(&self, layer: LayerId) -> Vec<LayerId> {
        if self.session.picked.contains(&layer) { self.targets() } else { vec![layer] }
    }

    /// Backspace over a handle: no fade there, a straight line again, or a plain cut.
    pub fn clear_fade(&mut self, on: OnFade) -> Result<(), EditError> {
        let layers = match on {
            OnFade::Long(layer, end) | OnFade::Bend(layer, end) => self.free_at(&self.faded_with(layer), end),
            OnFade::Cross(_) => Vec::new(),
        };
        self.store.edit("step.fade", self.place(), |e| match on {
            OnFade::Long(_, end) => layers.iter().try_for_each(|l| e.set_fade(*l, end, Frame(0))),
            OnFade::Bend(_, end) => layers.iter().try_for_each(|l| e.bend_fade(*l, end, 0.0)),
            OnFade::Cross([from, to]) => e.set_cross(from, to, Frame(0)),
        })
    }
}
