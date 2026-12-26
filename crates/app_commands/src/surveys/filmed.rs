//! The camera that films as the one in the film did, and the film without the bend of its lens.

use super::Filmed;
use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_geom::space::FILM_WIDTH;
use app_project::content::{FilmLens, Survey};
use app_project::{Address, Edit, EditError, Family, ItemId, Layer, LayerId, LayerKind, Moment, Thing, Value};
use app_time::Frame;
use std::sync::Arc;

pub(super) const STRAIGHTEN: &str = "lens_straighten";
/// The film of each picked camera track is straightened too.
const ON_FILMS: ActsOn = ActsOn::Picked("films under camera tracks");
const FOCAL: &str = "focal";
/// Less than this at the corners nobody sees, as a part of the way out there.
const BENT: f64 = 0.0005;
/// Two focal lengths are the same one when they are this near, as a part of them.
const SAME: f64 = 1e-4;

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command::new("survey.camera", Need::Check(some_without), ON_FILMS, App::cameras_of_surveys),
        Command::new("survey.to_keys", Need::Check(some_following), ActsOn::AllSelected, App::cameras_to_keys),
    ]
}

fn some_without(app: &App) -> Result<(), Reason> {
    some_solved(app)?;
    when(!app.without_camera().is_empty(), "has_camera")
}

pub(super) fn some_solved(app: &App) -> Result<(), Reason> {
    let all = app.some_survey()?;
    when(all.iter().any(|id| app.is_solved(*id)), "not_solved")
}

fn some_following(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.following_cameras().is_empty(), "no_camera_follows")
}

/// The two values of the effect that takes the bend out, as it shows them.
fn straight([bend, edge]: [f64; 2]) -> [(&'static str, Value); 2] {
    [("straight_bend", Value::Number(bend * 100.0)), ("straight_edge", Value::Number(edge * 100.0))]
}

pub(super) fn straightener(film: &Layer) -> Option<ItemId> {
    film.items.of(Family::Effect).iter().find(|e| e.enabled && e.kind.as_str() == STRAIGHTEN).map(|e| e.id)
}

impl App {
    pub(super) fn is_solved(&self, survey: LayerId) -> bool {
        self.filmed(survey).is_some_and(|on| on.survey.lay.is_some())
    }

    fn cameras_on(&self, survey: LayerId) -> Vec<LayerId> {
        let Some(comp) = self.store.project().comp_of(Thing::Layer(survey)) else { return Vec::new() };
        comp.layers().filter(|l| l.kind == LayerKind::Camera && l.parent == Some(survey)).map(|l| l.id).collect()
    }

    fn without_camera(&self) -> Vec<LayerId> {
        let mut all = self.surveys_at_hand();
        all.retain(|id| self.is_solved(*id) && self.has_no_camera(*id));
        all
    }

    pub(super) fn has_no_camera(&self, survey: LayerId) -> bool {
        self.cameras_on(survey).is_empty()
    }

    /// The cameras he has picked, and those on the camera tracks he has picked.
    fn following_cameras(&self) -> Vec<LayerId> {
        let Some(comp) = self.comp() else { return Vec::new() };
        let picked = self.targets();
        let is_survey = |id: LayerId| comp.layer(id).is_some_and(|l| l.kind == LayerKind::Survey);
        let is_meant = |l: &&Arc<Layer>| {
            let parent = l.parent.filter(|p| is_survey(*p));
            parent.is_some_and(|p| picked.contains(&l.id) || picked.contains(&p)) && !comp.is_locked(l)
        };
        comp.layers().filter(|l| l.kind == LayerKind::Camera).filter(is_meant).map(|l| l.id).collect()
    }

    /// The focal length of a camera in the comp that sees the film as it was filmed, however large it is shown.
    fn focal_of(&self, on: &Filmed<'_>, lens: FilmLens) -> f64 {
        let frame = self.session.frame.max(on.film.span.start).min(on.film.span.end - Frame(1));
        let [film, comp] = on.sizes();
        let place = self.eval().layer_matrix(on.film.id, Moment::new(on.comp.id, frame));
        let ([x, y], [u, v]) = (place.point([0.0, 0.0]), place.point([film[0], 0.0]));
        let wide = (u - x).hypot(v - y) / comp[0];
        lens.reach * FILM_WIDTH * if wide > 1e-6 { wide } else { 1.0 }
    }

    pub(super) fn cameras_of_surveys(&mut self) -> Result<(), EditError> {
        let all = self.without_camera();
        let made = self.new_cameras("survey.camera", &all, |_, _| Ok(()))?;
        self.pick_new(made);
        Ok(())
    }

    /// One on each of these, and the films lose the bend of their lens: a camera in the comp has none. `then` is done in
    /// the same step.
    pub(super) fn new_cameras(
        &mut self,
        step: &'static str,
        surveys: &[LayerId],
        then: impl FnOnce(&mut Edit<'_>, &mut Vec<LayerId>) -> Result<(), EditError>,
    ) -> Result<Vec<LayerId>, EditError> {
        struct Plan {
            survey: LayerId,
            film: LayerId,
            place: NewLayer,
            focal: f64,
            /// `None` = there is nothing to straighten, or it is done already.
            bend: Option<[f64; 2]>,
        }
        let frame = self.session.frame;
        let plan = |survey: &LayerId| {
            let on = self.filmed(*survey)?;
            let lens = on.survey.lens?;
            let place = NewLayer { comp: Some(on.comp.id), below: None, over: Some(on.film.span), from: None };
            let is_bent = lens.bend.iter().any(|n| n.abs() > BENT) && straightener(on.film).is_none();
            let bend = is_bent.then_some(lens.bend);
            Some(Plan { survey: *survey, film: on.film.id, place, focal: self.focal_of(&on, lens), bend })
        };
        let plans: Vec<_> = surveys.iter().filter_map(plan).collect();
        self.store.edit(step, self.place(), |e| {
            let mut made = Vec::new();
            for Plan { survey, film, place, focal, bend } in &plans {
                let (_, camera) = add_new_layer(e, *place, &LayerKind::Camera)?;
                e.set_parent(camera, Some(*survey), frame)?;
                // It is where the track is: nothing of its own.
                let zero =
                    ["position_z", "rotation_x", "rotation_y", "rotation"].map(|param| (param, Value::Number(0.0)));
                let own = [("position", Value::Pair([0.0; 2])), (FOCAL, Value::Number(*focal))];
                for (param, value) in zero.into_iter().chain(own) {
                    e.change_value(&Address::layer(camera, param), frame, &value, false)?;
                }
                if let Some(bend) = bend {
                    let effect = e.add_item(Thing::Layer(*film), Family::Effect, STRAIGHTEN)?;
                    // Before all others: the rest of them are done to a straight film.
                    let count = e.project().items(Thing::Layer(*film)).map_or(0, |i| i.of(Family::Effect).len());
                    let last = count.saturating_sub(1);
                    let order: Vec<_> = std::iter::once(last).chain(0..last).collect();
                    e.sort_items(Thing::Layer(*film), Family::Effect, &order)?;
                    for (param, value) in straight(*bend) {
                        e.change_value(&Address::new(Thing::Item(effect), param), frame, &value, false)?;
                    }
                }
                made.push(camera);
            }
            then(e, &mut made)?;
            Ok(made)
        })
    }

    fn cameras_to_keys(&mut self) -> Result<(), EditError> {
        let (all, frame) = (self.following_cameras(), self.session.frame);
        self.store.edit("survey.to_keys", self.place(), |e| all.iter().try_for_each(|id| e.free_camera(*id, frame)))
    }

    /// What was made with the lens as it was known gets the one that is known now. What he has changed himself stays.
    pub(super) fn lens_goes_along(&mut self, survey: LayerId, step: u64, asked: &Arc<Survey>) {
        let Some(on) = self.filmed(survey) else { return };
        let (Some(old), Some(new)) = (asked.lens, on.survey.lens) else { return };
        let [was, is] = [old, new].map(|lens| self.focal_of(&on, lens));
        let (cameras, effect) = (self.cameras_on(survey), straightener(on.film));
        let mut changes: Vec<(Address, Value, Value)> = Vec::new();
        changes.extend(cameras.iter().map(|c| (Address::layer(*c, FOCAL), Value::Number(was), Value::Number(is))));
        if let Some(effect) = effect {
            let both = straight(old.bend).into_iter().zip(straight(new.bend));
            let at = |param| Address::new(Thing::Item(effect), param);
            changes.extend(both.map(|((param, was), (_, is))| (at(param), was, is)));
        }
        for (at, was, is) in changes {
            self.store.fill_in(step, &at, |value| {
                let (now, was) = (value.number().unwrap_or(f64::NAN), was.number().unwrap_or(0.0));
                if (now - was).abs() <= SAME * was.abs().max(1.0) {
                    *value = is.clone();
                }
            });
        }
    }
}
