//! An effect as a node. Its values may come from wires, and a picture on a number counts for every pixel by itself.
//!
//! Most effects know nothing about that. They are drawn at a few levels between the lowest and the highest number in the
//! picture, and those are mixed pixel by pixel. So every effect can do it, and a new one needs nothing for it.
//! One that moves pixels reads the picture by itself (`effects::READ_BY_TEXEL`): mixed levels would show as ghosts.

use super::kept::{Exact, Written};
use super::nodes::Laid;
use super::place::Frame;
use super::{Made, Walk, is_adjustment, key_of};
use crate::compose::Stage;
use crate::effects::{self, Given, NumbersOn, Setting};
use crate::passes::{Onto, shader};
use crate::picture::Picture;
use crate::stack::Around;
use app_project::graph::{Carried, IN, Socket, Spot};
use app_project::schema::{PIN_TRACE, ParamSpec, Sizes, Unit};
use app_project::{Family, Item, Project, Thing, Value, schema};

/// A picture on one of its numbers.
struct Swept {
    param: &'static str,
    /// One of the two numbers of a pair.
    part: Option<u8>,
    map: Made,
    /// The numbers it is drawn at, as the value holds them.
    levels: Vec<f64>,
    /// 1 in the picture is this much in the value.
    scale: f64,
    /// Two blurs mixed by the square of their size look like the blur between them, so the levels do not show.
    is_size: bool,
}

/// A size is smaller than this many texels: nothing can be seen of it.
const SMALLEST: f64 = 0.45;

fn levels(low: f64, high: f64, is_size: bool, detail: f64, together: usize) -> Vec<f64> {
    if high - low < 1e-6 {
        return vec![high];
    }
    if is_size {
        let step = if together > 1 { 2.2 } else { 1.5 };
        let least = low.max(SMALLEST / detail);
        let mut out = vec![high];
        let mut next = high / step;
        while next > least {
            out.push(next);
            next /= step;
        }
        if out.last().is_some_and(|last| low < *last) {
            out.push(low);
        }
        out.reverse();
        return out;
    }
    let count = [9, 9, 5].get(together).copied().unwrap_or(3);
    (0..count).map(|i| low + (high - low) * f64::from(i) / f64::from(count - 1)).collect()
}

/// A picture on a number that the effect reads by itself.
type Read = (&'static str, Option<u8>, Made);

/// Its values, those that are different from pixel to pixel, the pictures it takes besides the first, and those it reads
/// numbers from by itself.
type Parts<'a> = (&'a [(&'static str, Value)], &'a [Swept], &'a [(&'static str, Made)], &'a [Read]);

/// Sets a number, or one of the two in a pair. `None` = both.
fn put(values: &mut [(&'static str, Value)], (param, part): (&str, Option<u8>), number: f64) {
    for (_, value) in values.iter_mut().filter(|(key, _)| *key == param) {
        match value {
            Value::Number(n) => *n = number,
            Value::Pair([x, y]) => {
                *x = if part == Some(1) { *x } else { number };
                *y = if part == Some(0) { *y } else { number };
            }
            _ => {}
        }
    }
}

impl Walk<'_, '_> {
    pub(super) fn effect(&self, spot: &Spot, item: &Item) -> Option<Made> {
        let kind = item.kind.as_str();
        let spec = schema::item(Family::Node, kind)?;
        let main = Project::main_number(kind);
        let before = self.into(spot, IN).or_else(|| match main {
            Some(main) if !self.has_wire(spot, IN) => self.number_or_picture(spot, main),
            None if schema::makes_picture(kind) => self.nothing(),
            _ => None,
        })?;
        let (mut values, mut maps) = (Vec::new(), Vec::new());
        for param in schema::item_params(Family::Node, spec).filter(|p| Some(&*p.key) != main) {
            let map_on = |part| self.flat.picture_on(spot, &Socket { part, ..spot.socket(&param.key) });
            let map = |part| Some((param, part, self.picture(&map_on(part)?)?));
            let whole = if param.key == "amount" { None } else { map(None) };
            // How much of it there is comes last, by itself.
            let value = if param.key == "amount" && map_on(None).is_some() || whole.is_some() {
                param.default_value(Sizes::none())
            } else {
                self.numbers.value(spot, &param.key, self)?
            };
            values.push((&*param.key, value));
            maps.extend(whole.into_iter().chain([Some(0), Some(1)].into_iter().filter_map(map)));
        }
        self.lay_on_surface(&mut values);
        let (read, maps): (Vec<_>, Vec<_>) =
            maps.into_iter().partition(|(param, ..)| effects::READ_BY_TEXEL.contains(&(kind, &*param.key)));
        let mut numbers = Vec::new();
        for (param, part, map) in read {
            let far = self.measured(&map)?.range.map(|n| Carried::number_in(n, param).abs());
            put(&mut values, (&param.key, part), far[0].max(far[1]));
            numbers.push((&*param.key, part, map));
        }
        let together = maps.len();
        let detail = before.picture.detail;
        let swept: Option<Vec<_>> =
            maps.into_iter().map(|(param, part, map)| self.swept((param, part), map, detail, together)).collect();
        let swept = swept?;
        let more = effects::MORE_PICTURES.iter().filter(|(effect, _)| *effect == kind);
        let pictures: Vec<_> = more.filter_map(|(_, port)| Some((*port, self.into(spot, port)?))).collect();
        let after = self.drawn(kind, &before, (&values, &swept, &pictures, &numbers))?;
        if schema::item_params(Family::Node, spec).any(|p| p.key == "amount") {
            self.mixed(spot, (&before, &after), Laid::Instead)
        } else {
            Some(after)
        }
    }

    /// Corner Pin with a track: how far the corners have to go is added to what he has written.
    fn lay_on_surface(&self, values: &mut [(&'static str, Value)]) {
        let trace = values.iter().find(|(key, _)| *key == PIN_TRACE);
        let Some((_, Value::Ref(Some(Thing::Layer(trace))))) = trace else { return };
        let Some(layer) = self.site.layer else { return };
        let on_adjustment = is_adjustment(self.site.layer);
        let (both, area) = ((*trace, layer.id), self.site.around.area);
        let by = effects::surface_on(self.numbers.eval(), both, self.numbers.moment(), area, on_adjustment);
        for (param, by) in effects::CORNERS.iter().zip(by.into_iter().flatten()) {
            for (_, value) in values.iter_mut().filter(|(key, _)| key == param) {
                if let Value::Pair([x, y]) = value {
                    (*x, *y) = (*x + by[0], *y + by[1]);
                }
            }
        }
    }

    /// The layer's rectangle with nothing in it, for effects that make a picture.
    fn nothing(&self) -> Option<Made> {
        let frame = self.layer_frame();
        self.keep(key_of(&("nothing", &frame)), |stage| {
            let texture = stage.passes.room(frame.size);
            stage.passes.clear(&texture);
            Some(frame.holding(texture))
        })
    }

    fn swept(
        &self,
        (param, part): (&'static ParamSpec, Option<u8>),
        map: Made,
        detail: f64,
        together: usize,
    ) -> Option<Swept> {
        let [low, high] = self.measured(&map)?.range.map(|n| Carried::number_in(n, param));
        let is_size = param.unit == Unit::Pixels && param.min.is_some_and(|min| min >= 0.0);
        let scale = if param.unit == Unit::Percent { 100.0 } else { 1.0 };
        let levels = levels(low, high, is_size, detail, together);
        Some(Swept { param: &param.key, part, map, levels, scale, is_size })
    }

    fn drawn(&self, kind: &str, before: &Made, (values, swept, pictures, numbers): Parts<'_>) -> Option<Made> {
        let moment = self.numbers.moment();
        let frame = if effects::changes_with_time(kind) { moment.frame } else { 0.0 };
        let maps: Vec<_> = swept.iter().map(|s| (s.param, s.part, s.map.key)).collect();
        let more: Vec<_> = pictures.iter().map(|(name, made)| (*name, made.key)).collect();
        let read: Vec<_> = numbers.iter().map(|(param, part, map)| (*param, *part, map.key)).collect();
        let key = key_of(&(kind, before.key, Written(&values), maps, more, read, Exact(&[frame])));
        let Around { area, to_comp, comp, .. } = self.site.around;
        let key = if effects::follows_comp(kind) {
            let [a, b, c] = to_comp.0;
            key_of(&(key, Exact(&[a, b, c].concat()), Exact(&comp)))
        } else {
            key
        };
        let setting = Setting {
            moment,
            area,
            seen: None,
            to_comp,
            comp,
            on_adjustment: is_adjustment(self.site.layer),
            on_shape: false,
            whole: false,
        };
        let pictures: Vec<_> = pictures.iter().map(|(name, made)| (*name, made.picture.clone())).collect();
        let numbers: Vec<_> = numbers.iter().map(|(param, part, map)| (*param, *part, map.picture.clone())).collect();
        self.keep(key, |stage| {
            let mut values = values.to_vec();
            Some(stage.sweep((kind, setting), &before.picture, &mut values, swept, (&pictures, &numbers)))
        })
    }
}

impl Stage<'_> {
    /// Draws the effect at every level of the first picture, each of them at every level of the next one, and so on.
    fn sweep(
        &mut self,
        what: (&str, Setting),
        before: &Picture,
        values: &mut Vec<(&'static str, Value)>,
        swept: &[Swept],
        (pictures, numbers): (&[(&'static str, Picture)], &[NumbersOn]),
    ) -> Picture {
        let Some((first, rest)) = swept.split_first() else {
            let (kind, setting) = what;
            let given = Given { kind, values, pictures, numbers };
            return effects::draw_given(self.passes, &given, before, setting).unwrap_or_else(|| before.clone());
        };
        let mut out: Option<(f64, Picture)> = None;
        for level in &first.levels {
            put(values, (first.param, first.part), *level);
            let next = self.sweep(what, before, values, rest, (pictures, numbers));
            out = Some((
                *level,
                match &out {
                    None => next,
                    Some((below, last)) => self.step(first, [*below, *level], [last, &next], what.1.area),
                },
            ));
        }
        out.map_or_else(|| before.clone(), |(_, picture)| picture)
    }

    /// From one level to the next, where the picture says so.
    fn step(&mut self, swept: &Swept, levels: [f64; 2], pictures: [&Picture; 2], area: [f64; 4]) -> Picture {
        let [below, above] = pictures;
        let Some(frame) = Frame::all(&pictures, self.passes) else { return above.clone() };
        let [a, b] = pictures.map(|p| self.laid(p, &frame));
        let [low, high] = levels.map(|n| if swept.is_size { n * n } else { n });
        let [place, inside] = swept.map.picture.as_numbers((frame.origin, frame.covers()), area);
        let rows = [place, inside, [low, high, swept.scale, f64::from(u8::from(swept.is_size))]];
        let texture = self.passes.room(frame.size);
        self.passes.draw(shader!("node_step"), &rows, &[&a, &b, &swept.map.picture.texture], Onto::Nothing, &texture);
        Picture { loose: below.loose || above.loose, ..frame.holding(texture) }
    }
}

#[cfg(test)]
mod tests {
    use super::levels;

    #[test]
    fn sizes_go_in_steps_and_other_numbers_evenly() {
        assert_eq!(levels(3.0, 3.0, true, 1.0, 1), [3.0]);
        let sizes = levels(0.0, 30.0, true, 1.0, 1);
        assert_eq!((sizes.first(), sizes.last()), (Some(&0.0), Some(&30.0)));
        assert!(sizes.windows(2).skip(1).all(|w| (w[1] / w[0] - 1.5).abs() < 1e-9));
        assert_eq!(levels(-1.0, 1.0, false, 1.0, 1).len(), 9);
        assert_eq!(levels(-1.0, 1.0, false, 1.0, 3), [-1.0, 0.0, 1.0]);
        assert_eq!(levels(-1.0, 1.0, false, 1.0, 2), [-1.0, -0.5, 0.0, 0.5, 1.0]);
    }
}
