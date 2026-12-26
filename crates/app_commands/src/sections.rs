//! Several values of one thing that are changed together, in one step: those of a section, or those a colour from the
//! picture decides. As for one value, the same thing on every picked layer goes along.

use crate::App;
use app_geom::Point;
use app_project::schema::ParamSpec;
use app_project::{Address, Edit, EditError, ItemId, LayerKind, ParamKey, Thing, Value};

impl App {
    /// All of these with the same values on the other picked layers. What follows another value is left out.
    fn together<T: Copy>(&self, all: &[(Address, T)]) -> Vec<(Address, T)> {
        let free = all.iter().filter(|(at, _)| !self.follows(at, None));
        free.flat_map(|(at, to)| self.same_value(at).into_iter().map(move |at| (at, *to))).collect()
    }

    /// Each number so much more or less than it was when the drag began.
    pub fn drag_numbers(&mut self, all: &[(Address, f64)]) -> Result<(), EditError> {
        let (all, how) = (self.together(all), self.change());
        self.drag_as("step.value", |e| {
            let within = |e: &Edit<'_>, at: &Address, value: Value| {
                e.project().spec(at).map_or(value.clone(), |spec| value.map(|_, n| spec.held(n)))
            };
            all.iter().try_for_each(|(at, by)| {
                let was = e.project().value(at, how.frame).ok_or(EditError::Missing("the value"))?;
                let new = within(e, at, was.map(|_, n| (n + by).round()));
                how.put(e, at, &new)
            })
        })
    }

    pub fn set_numbers(&mut self, all: &[(Address, f64)]) -> Result<(), EditError> {
        let (all, how) = (self.together(all), self.change());
        self.store.edit("step.value", self.place(), |e| {
            all.iter().try_for_each(|(at, to)| how.put(e, at, &Value::Number(*to)))
        })
    }

    /// From a place in the comp to what goes into the effect. Under an adjustment layer that is the comp itself.
    pub fn before_effect(&self, effect: ItemId, at: Point) -> Option<Point> {
        let project = self.store.project();
        let Thing::Layer(layer) = project.holder(effect)? else { return None };
        if project.layer(layer)?.kind == LayerKind::Adjustment {
            return Some(at);
        }
        Some(self.seen_matrix(layer)?.inverse()?.point(at))
    }

    /// The values that stand in a section of an effect, but not its switch.
    pub fn in_section(&self, effect: ItemId, section: &ParamKey) -> Vec<Address> {
        let owner = Thing::Item(effect);
        let switch = app_project::schema::section(section.as_str()).and_then(|s| s.switch);
        let is_in = |spec: &ParamSpec| {
            spec.section == Some(section.as_str()) && switch.as_ref().is_none_or(|s| s.as_str() != spec.key)
        };
        let specs = self.store.project().specs(owner);
        specs.iter().filter(|s| is_in(s)).map(|s| Address::new(owner, &s.key)).collect()
    }

    pub fn is_section_as_new(&self, effect: ItemId, section: &ParamKey) -> bool {
        self.in_section(effect, section).iter().all(|at| self.is_as_new(at, None))
    }

    pub fn reset_section(&mut self, effect: ItemId, section: &ParamKey) -> Result<(), EditError> {
        let all: Vec<_> = self.in_section(effect, section).into_iter().map(|at| (at, ())).collect();
        let (all, how) = (self.together(&all), self.change());
        self.store.edit("step.reset_section", self.place(), |e| all.iter().try_for_each(|(at, ())| how.reset(e, at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;
    use app_project::Family;

    /// Two picked layers with a Grade each.
    fn two() -> (App, [ItemId; 2]) {
        let (mut app, commands) = (App::default(), Registry::default());
        for _ in 0..2 {
            commands.run("layer.new_solid", &mut app).unwrap();
        }
        commands.run("layer.select_all", &mut app).unwrap();
        commands.run("effect.grade", &mut app).unwrap();
        let project = app.store.project();
        let all = app.targets().into_iter().map(|l| project.layer(l).unwrap().items.of(Family::Effect)[0].id);
        let all: Vec<_> = all.collect();
        (app, all.try_into().unwrap())
    }

    fn number(app: &App, effect: ItemId, key: &str) -> f64 {
        app.store.project().value(&Address::new(Thing::Item(effect), key), app.session.frame).unwrap().numbers()[0]
    }

    #[test]
    fn values_change_together_on_all_that_are_picked_and_in_one_step() {
        let (mut app, [a, b]) = two();
        let at = |key: &str| Address::new(Thing::Item(a), key);
        app.set_numbers(&[(at("temperature"), 20.0), (at("tint"), -7.0)]).unwrap();
        for by in [10.0, 90.0] {
            app.drag_numbers(&[(at("temperature"), by), (at("tint"), by / 2.0)]).unwrap();
        }
        app.store.end_drag().unwrap();
        for effect in [a, b] {
            assert_eq!((number(&app, effect, "temperature"), number(&app, effect, "tint")), (100.0, 38.0));
        }
        app.store.undo();
        assert_eq!((number(&app, b, "temperature"), number(&app, b, "tint")), (20.0, -7.0));
        app.store.undo();
        assert_eq!((number(&app, b, "temperature"), number(&app, b, "tint")), (0.0, 0.0));
    }

    #[test]
    fn a_section_goes_back_to_how_it_came_and_the_others_stay() {
        let (mut app, [a, b]) = two();
        let at = |key: &str| Address::new(Thing::Item(a), key);
        app.set_numbers(&[(at("temperature"), 20.0), (at("contrast"), 9.0)]).unwrap();
        let color = ParamKey::new("color");
        assert!(!app.is_section_as_new(a, &color));
        app.reset_section(a, &color).unwrap();
        assert!(app.is_section_as_new(a, &color) && app.is_section_as_new(b, &color));
        assert_eq!((number(&app, b, "temperature"), number(&app, b, "contrast")), (0.0, 9.0));
    }
}
