//! The points a camera track has found in the room, and what he does with those he has picked: floor, distance, layers on
//! them.

use super::filmed::some_solved;
use super::surveyed;
use crate::add_cmds::{NewLayer, add_new_layer};
use crate::needs::when;
use crate::{ActsOn, App, Command, Need, Reason};
use app_geom::space::{Spot, View};
use app_project::content::Survey;
use app_project::schema::{IN_SPACE, SURVEY_LENGTH};
use app_project::{Address, Edit, EditError, LayerId, LayerKind, Moment, Value};
use app_survey::{FIRST_MARK, is_floor, lay};
use app_time::Frame;
use std::collections::BTreeMap;

/// A solid on a point, in pixels of its own.
const SHEET: f64 = 200.0;

const POINTS: ActsOn = ActsOn::Picked("points of a camera track");

pub(super) fn commands() -> Vec<Command> {
    vec![
        Command::new("survey.floor", Need::Check(can_be_floor), POINTS, App::set_floor),
        Command::new("survey.distance", Need::Check(can_have_distance), POINTS, App::set_distance),
        Command::new("survey.put_empty", Need::Check(some_points), POINTS, |app| {
            app.put_on_points("survey.put_empty", &LayerKind::Empty)
        }),
        Command::new("survey.put_solid", Need::Check(some_points), POINTS, |app| {
            app.put_on_points("survey.put_solid", &LayerKind::Solid)
        }),
        Command::new("survey.put_text", Need::Check(one_point), POINTS, |app| {
            app.put_on_points("survey.put_text", &LayerKind::Text)?;
            let layer = app.session.active.ok_or(EditError::Missing("the text"))?;
            app.begin_typing(layer, None, None)
        }),
        Command::new("survey.move_to_point", Need::Check(can_move), ActsOn::AllSelected, App::move_to_point),
        Command::new("survey.delete_points", Need::Check(some_to_delete), POINTS, App::delete_room_points),
        Command::new("survey.restore_points", Need::Check(some_deleted), super::TRACKS, |app| {
            let mut all = app.surveys_at_hand();
            all.retain(|id| app.has_deleted(*id));
            app.change_surveys("survey.restore_points", &all, |_, survey| survey.dropped.clear())
        }),
    ]
}

fn some_points(app: &App) -> Result<(), Reason> {
    when(!app.room_points().is_empty(), "no_room_points")
}

fn some_to_delete(app: &App) -> Result<(), Reason> {
    when(!app.room_points_with_own().is_empty(), "no_room_points")
}

/// He types in one text at a time.
fn one_point(app: &App) -> Result<(), Reason> {
    some_points(app)?;
    when(app.room_points().values().map(Vec::len).sum::<usize>() == 1, "one_point")
}

fn can_be_floor(app: &App) -> Result<(), Reason> {
    some_points(app)?;
    let all = app.room_points();
    when(all.values().all(|points| points.len() >= 3), "three_points")?;
    let of = |id: &LayerId| app.filmed(*id).map(|on| on.survey.clone());
    when(all.iter().all(|(id, points)| of(id).is_some_and(|s| is_floor(&s, points))), "points_on_a_line")?;
    when(all.iter().any(|(id, points)| of(id).is_some_and(|s| s.floor != *points)), "already_there")
}

fn can_have_distance(app: &App) -> Result<(), Reason> {
    some_points(app)?;
    let all = app.room_points();
    when(all.values().all(|points| points.len() == 2), "two_points")?;
    let is_new = |(id, points): (&LayerId, &Vec<u32>)| {
        app.filmed(*id).is_some_and(|on| on.survey.length.is_none_or(|now| now.as_slice() != points.as_slice()))
    };
    when(all.iter().any(is_new), "already_there")
}

fn can_move(app: &App) -> Result<(), Reason> {
    Need::Targets.check(app)?;
    when(!app.for_space().is_empty(), "not_for_this_layer")?;
    one_point(app)
}

fn some_deleted(app: &App) -> Result<(), Reason> {
    some_solved(app)?;
    when(app.surveys_at_hand().iter().any(|id| app.has_deleted(*id)), "nothing_deleted")
}

impl App {
    /// The points he has picked in this comp that are there and may be used, in the order they were found.
    pub fn room_points(&self) -> BTreeMap<LayerId, Vec<u32>> {
        self.picked_in_rooms(&|survey, point| survey.points.iter().any(|p| p.id == point))
    }

    /// Also those of his own that nobody has worked out yet.
    pub(crate) fn room_points_with_own(&self) -> BTreeMap<LayerId, Vec<u32>> {
        self.picked_in_rooms(&|survey, point| {
            survey.marks.contains_key(&point) || survey.points.iter().any(|p| p.id == point)
        })
    }

    fn picked_in_rooms(&self, is_there: &dyn Fn(&Survey, u32) -> bool) -> BTreeMap<LayerId, Vec<u32>> {
        let mut all: BTreeMap<LayerId, Vec<u32>> = BTreeMap::new();
        for (id, point) in &self.session.room_points {
            let Some(on) = self.filmed(*id).filter(|on| Some(on.comp.id) == self.session.comp) else { continue };
            if !on.comp.is_locked(on.layer) && is_there(on.survey, *point) {
                all.entry(*id).or_default().push(*point);
            }
        }
        all
    }

    /// Clicked on, or framed. `more` = the others stay picked, and one that was picked no longer is.
    pub fn pick_room_points(&mut self, points: &[(LayerId, u32)], more: bool) {
        let now = &mut self.session.room_points;
        if !more {
            now.clear();
        }
        for point in points {
            if !now.insert(*point) && more && points.len() == 1 {
                now.remove(point);
            }
        }
    }

    fn has_deleted(&self, survey: LayerId) -> bool {
        self.filmed(survey).is_some_and(|on| !on.survey.dropped.is_empty())
    }

    fn set_floor(&mut self) -> Result<(), EditError> {
        let all = self.room_points();
        let sizes: BTreeMap<_, _> = all.keys().filter_map(|id| Some((*id, self.filmed(*id)?.sizes()))).collect();
        let ids: Vec<_> = all.keys().copied().collect();
        self.change_surveys("survey.floor", &ids, |id, survey| {
            let (Some(points), Some([film, comp])) = (all.get(&id), sizes.get(&id)) else { return };
            survey.floor.clone_from(points);
            survey.lay = lay(survey, *film, *comp);
        })
    }

    /// As long as it is now, so nothing moves before he says how long it is.
    fn set_distance(&mut self) -> Result<(), EditError> {
        let all = self.room_points();
        let spots: BTreeMap<_, _> = self.spots_of(&all).into_iter().map(|(id, point, at)| ((id, point), at)).collect();
        self.store.edit("survey.distance", self.place(), |e| {
            for (id, points) in &all {
                let [a, b] = points.as_slice() else { continue };
                let (Some(from), Some(to)) = (spots.get(&(*id, *a)), spots.get(&(*id, *b))) else { continue };
                let Some(old) = e.project().layer(*id).and_then(|l| l.survey()) else { continue };
                let new = Survey { length: Some([*a, *b]), ..Survey::clone(old) };
                let far = from.iter().zip(to).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
                e.change_value(&surveyed(*id), Frame(0), &Value::Survey(new.into()), false)?;
                e.change_value(&Address::layer(*id, SURVEY_LENGTH), Frame(0), &Value::Number(far), false)?;
            }
            Ok(())
        })
    }

    /// Where these are in the comp.
    fn spots_of(&self, points: &BTreeMap<LayerId, Vec<u32>>) -> Vec<(LayerId, u32, Spot)> {
        let mut out = Vec::new();
        for (id, points) in points {
            let Some((on, room)) = self.filmed(*id).and_then(|on| Some((on.layer.room_lay()?, on.survey))) else {
                continue;
            };
            out.extend(points.iter().filter_map(|point| Some((*id, *point, room.spot(&on, *point)?))));
        }
        out
    }

    /// A new layer on each, upright, about as large in the picture as such a layer is when it is new. Without a camera
    /// it would not follow the film, so there is one after this.
    fn put_on_points(&mut self, step: &'static str, kind: &LayerKind) -> Result<(), EditError> {
        let points = self.room_points();
        let (spots, now) = (self.spots_of(&points), self.now());
        let sees = |id: &LayerId| Some(self.eval().space(*id, now?));
        let sizes: BTreeMap<_, _> =
            points.keys().filter_map(|id| Some((*id, (self.filmed(*id)?, sees(id)?)))).collect();
        let place = |(id, _, at): &(LayerId, u32, Spot)| {
            let (on, camera) = sizes.get(id)?;
            let away = (0..3).map(|i| camera.z[i] * (at[i] - camera.at[i])).sum::<f64>().abs().max(1.0);
            let still = View::distance_for(on.survey.lens?.reach * app_geom::space::FILM_WIDTH, on.sizes()[1][0]);
            let place =
                NewLayer { comp: Some(on.comp.id), below: Some(on.layer.id), over: Some(on.film.span), from: None };
            Some((place, *at, away / still * 100.0))
        };
        let new: Vec<_> = spots.iter().filter_map(place).collect();
        let missing: Vec<_> = points.keys().copied().filter(|id| self.has_no_camera(*id)).collect();
        let frame = self.session.frame;
        let made = self.new_cameras(step, &missing, |e, made| {
            made.clear();
            for (place, at, size) in &new {
                let (_, layer) = add_new_layer(e, *place, kind)?;
                let mut set = |param, value| e.change_value(&Address::layer(layer, param), frame, &value, false);
                set("scale", Value::Pair([*size; 2]))?;
                if *kind == LayerKind::Solid {
                    set("solid_size", Value::Pair([SHEET; 2]))?;
                }
                stand_at(e, layer, *at, frame, false)?;
                made.push(layer);
            }
            Ok(())
        })?;
        self.pick_new(made);
        Ok(())
    }

    /// The picked layers that can stand in space.
    fn for_space(&self) -> Vec<LayerId> {
        let project = self.store.project();
        let mut all = self.targets();
        all.retain(|id| project.layer(*id).is_some_and(|l| l.spec(IN_SPACE).is_some()));
        all
    }

    fn move_to_point(&mut self) -> Result<(), EditError> {
        let Some((_, _, at)) = self.spots_of(&self.room_points()).first().copied() else { return Ok(()) };
        let Some(now) = self.now() else { return Ok(()) };
        let (frame, auto_key) = (self.session.frame, self.session.auto_key);
        let own: Vec<_> = self.for_space().into_iter().map(|id| (id, self.under_parent(id, at, now))).collect();
        self.store.edit("survey.move_to_point", self.place(), |e| {
            own.iter().try_for_each(|(id, at)| stand_at(e, *id, *at, frame, auto_key))
        })
    }

    /// A place in the comp as the numbers of this layer say it.
    fn under_parent(&self, layer: LayerId, at: Spot, now: Moment) -> Spot {
        let parent = self.store.project().layer(layer).and_then(|l| l.parent);
        let above = parent.and_then(|p| self.eval().space(p, now).inverse());
        above.map_or(at, |above| above.point(at))
    }

    fn delete_room_points(&mut self) -> Result<(), EditError> {
        let all = self.room_points_with_own();
        let ids: Vec<_> = all.keys().copied().collect();
        self.change_surveys("survey.delete_points", &ids, |id, survey| {
            let Some(gone) = all.get(&id) else { return };
            survey.points.retain(|p| !gone.contains(&p.id));
            survey.marks.retain(|mark, _| !gone.contains(mark));
            survey.dropped.extend(gone.iter().filter(|p| **p < FIRST_MARK));
            survey.length = survey.length.filter(|ends| !ends.iter().any(|p| gone.contains(p)));
        })?;
        self.session.room_points.clear();
        Ok(())
    }
}

fn stand_at(e: &mut Edit<'_>, layer: LayerId, [x, y, z]: Spot, frame: Frame, auto_key: bool) -> Result<(), EditError> {
    let mut set = |param, value| e.change_value(&Address::layer(layer, param), frame, &value, auto_key);
    set(IN_SPACE, Value::Bool(true))?;
    set("position", Value::Pair([x, y]))?;
    set("position_z", Value::Number(z))
}
