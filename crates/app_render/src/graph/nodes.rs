//! The nodes that are not effects, drawn for every pixel. What they make of plain numbers is in
//! `app_project::graph::logic`; a test holds the two against each other.

use super::kept::Exact;
use super::place::Frame;
use super::{Made, Walk, key_of};
use crate::compose::Stage;
use crate::passes::{Onto, Shader, shader};
use crate::picture::Picture;
use crate::recorded::Texture;
use app_project::graph::{IN, Spot, logic_table};
use app_project::schema::{COMPARE, MATH};
use app_project::{ParamKey, Value};
use std::sync::Arc;

/// How finely a curve is written down for the card.
const FINE: u32 = 4096;
const RANGE_BETWEEN: &[&str] = &["linear", "stepped", "smooth", "smoother"];

/// Up to four numbers of a node, each the same all over or from a picture.
struct Taken {
    values: [f64; 4],
    pictures: [Option<Made>; 4],
}

impl Taken {
    fn all(&self) -> Vec<&Picture> {
        self.pictures.iter().flatten().map(|m| &m.picture).collect()
    }

    fn key(&self) -> u64 {
        key_of(&(Exact(&self.values), self.pictures.each_ref().map(|p| p.as_ref().map(|m| m.key))))
    }

    /// The first two rows of every shader that reads numbers: the values, and which of them come from a picture.
    fn rows(&self) -> [[f64; 4]; 2] {
        [self.values, self.pictures.each_ref().map(|p| f64::from(u8::from(p.is_some())))]
    }
}

fn number_of(code: &str, all: &[&str]) -> f64 {
    all.iter().position(|c| *c == code).unwrap_or(0) as f64
}

impl Stage<'_> {
    /// The numbers that come from pictures side by side in one, and their alphas in another, right over `frame`.
    fn side_by_side(&mut self, taken: &Taken, frame: &Frame) -> [Arc<Texture>; 2] {
        let laid: Vec<_> = taken.pictures.iter().map(|p| Some(self.laid(&p.as_ref()?.picture, frame))).collect();
        let empty = self.passes.room([1, 1]);
        let from: Vec<&Texture> = laid.iter().map(|t| t.as_deref().unwrap_or(&empty)).collect();
        let [_, on] = taken.rows();
        [0.0, 1.0].map(|alphas| {
            let texture = self.passes.room(frame.size);
            self.passes.draw(shader!("node_side_by_side"), &[on, [alphas; 4]], &from, Onto::Nothing, &texture);
            texture
        })
    }

    fn node_pass(&mut self, shader: Shader, rows: &[[f64; 4]], from: &[&Texture], frame: &Frame) -> Option<Picture> {
        let texture = self.passes.room(frame.size);
        self.passes.draw(shader, rows, from, Onto::Nothing, &texture);
        Some(frame.holding(texture))
    }
}

impl Walk<'_, '_> {
    fn take(&self, spot: &Spot, keys: &[&str]) -> Taken {
        let picture = |key: &str| self.picture(&self.flat.picture_on(spot, &spot.socket(key))?);
        let value = |key: &str| match self.numbers.value(spot, key, self) {
            Some(Value::Bool(on)) => f64::from(u8::from(on)),
            value => value.and_then(|v| v.number()).unwrap_or(0.0),
        };
        let key = |i: usize| keys.get(i).copied();
        let pictures = std::array::from_fn(|i| key(i).and_then(picture));
        let number = |i: usize| if pictures.get(i).is_some_and(Option::is_some) { None } else { key(i).map(value) };
        Taken { values: std::array::from_fn(|i| number(i).unwrap_or(0.0)), pictures }
    }

    /// Outer `None` = it is not one of these nodes.
    pub(super) fn own_node(&self, spot: &Spot, kind: &str, key: &ParamKey) -> Option<Option<Made>> {
        let choice = |key: &str| self.numbers.choice(spot, key, self);
        Some(match kind {
            "value" => self.number_or_picture(spot, "value"),
            "color" => self.number_or_picture(spot, "color"),
            "math" => self.math(spot),
            "compare" => {
                let operation = number_of(&choice("compare_operation"), COMPARE);
                let taken = self.take(spot, &["compare_a", "compare_b", "compare_slack"]);
                self.by_number(&taken, shader!("node_compare"), &[[operation, 0.0, 0.0, 0.0]])
            }
            "boolean_math" => {
                let table = logic_table(&choice("logic_operation")).map(|on| f64::from(u8::from(on)));
                self.by_number(&self.take(spot, &["logic_a", "logic_b"]), shader!("node_logic"), &[table])
            }
            "random" => {
                // The frame it is new on goes in as bits: the shader must get exactly the same number.
                let [.., frame] = self.numbers.chance_of(spot, self);
                let taken = self.take(spot, &["random_min", "random_max", "random_id", "random_seed"]);
                self.by_number(&taken, shader!("node_random"), &[[frame, 0.0, 0.0, 0.0]])
            }
            "combine_color" => {
                let is_hsv = f64::from(u8::from(&*choice("color_model") == "hsv"));
                let taken = self.take(spot, &["channel_1", "channel_2", "channel_3", "channel_alpha"]);
                self.by_number(&taken, shader!("node_combine"), &[[is_hsv, 0.0, 0.0, 0.0]])
            }
            // It is the one effect that is a number node too, so its numbers are read pixel by pixel, not in steps.
            "map_range" => {
                let taken = self.take(spot, &["from_min", "from_max", "to_min", "to_max"]);
                if taken.all().is_empty() {
                    return None;
                }
                self.mapped(spot, &taken)
            }
            "separate_color" => self.separated(spot, key),
            "number_curve" => self.curved(spot),
            "noise" => self.noise(spot),
            "coordinates" => self.coordinates(spot, key),
            "set_alpha" => self.with_alpha(spot),
            _ => return None,
        })
    }

    /// A node whose every pixel comes from the numbers there and nothing else.
    fn by_number(&self, taken: &Taken, shader: Shader, more: &[[f64; 4]]) -> Option<Made> {
        let frame = Frame::all(&taken.all(), self.stage.borrow().passes)?;
        let key = key_of(&(shader.name, taken.key(), more.iter().map(|row| key_of(&Exact(row))).collect::<Vec<_>>()));
        self.keep(key, |stage| {
            let [numbers, alphas] = stage.side_by_side(taken, &frame);
            let rows = [&taken.rows(), more].concat();
            stage.node_pass(shader, &rows, &[&numbers, &alphas], &frame)
        })
    }

    /// Red, green and blue each by themselves.
    fn math(&self, spot: &Spot) -> Option<Made> {
        let mut taken = self.take(spot, &["math_a", "math_b"]);
        if let Some(picture) = self.into(spot, IN) {
            taken.pictures = [Some(picture), taken.pictures[1].take(), None, None];
        }
        let operation = number_of(&self.numbers.choice(spot, "math_operation", self), MATH);
        let clamp = f64::from(u8::from(self.numbers.is_on(spot, "math_clamp", self)));
        let frame = Frame::all(&taken.all(), self.stage.borrow().passes)?;
        let key = key_of(&("math", taken.key(), Exact(&[operation, clamp])));
        self.keep(key, |stage| {
            let empty = stage.passes.room([1, 1]);
            let mut side = |i: usize| match taken.pictures.get(i) {
                Some(Some(made)) => stage.laid(&made.picture, &frame),
                _ => empty.clone(),
            };
            let (a, b) = (side(0), side(1));
            let [values, on] = taken.rows();
            stage.node_pass(shader!("node_math"), &[values, on, [operation, clamp, 0.0, 0.0]], &[&a, &b], &frame)
        })
    }

    fn mapped(&self, spot: &Spot, taken: &Taken) -> Option<Made> {
        let before = self.into(spot, IN).or_else(|| self.number_or_picture(spot, "range_value"))?;
        let way = number_of(&self.numbers.choice(spot, "range_between", self), RANGE_BETWEEN);
        let steps = self.numbers.number(spot, "steps", self).round();
        let clamp = f64::from(u8::from(self.numbers.is_on(spot, "clamp", self)));
        let row = [way, steps, clamp, 0.0];
        let after = self.keep(key_of(&("map_range", before.key, taken.key(), Exact(&row))), |stage| {
            let frame = Frame::of(&before.picture);
            let [numbers, _] = stage.side_by_side(taken, &frame);
            let [values, on] = taken.rows();
            let from = [&*numbers, &before.picture.texture];
            stage.node_pass(shader!("node_map_range"), &[values, on, row], &from, &frame)
        })?;
        self.mixed(spot, (&before, &after), Laid::Instead)
    }

    fn separated(&self, spot: &Spot, key: &ParamKey) -> Option<Made> {
        let made = self.into(spot, IN)?;
        let channel = number_of(key.as_str(), &["r", "g", "b", "a"]);
        let is_hsv = f64::from(u8::from(&*self.numbers.choice(spot, "color_model", self) == "hsv"));
        let row = [channel, is_hsv, 0.0, 0.0];
        self.keep(key_of(&("separate", made.key, Exact(&row))), |stage| {
            stage.node_pass(shader!("node_separate"), &[row], &[&made.picture.texture], &Frame::of(&made.picture))
        })
    }

    fn curved(&self, spot: &Spot) -> Option<Made> {
        let taken = self.take(spot, &["curve_value"]);
        let made = taken.pictures.iter().flatten().next()?;
        let Some(Value::Curves(curves)) = self.numbers.value(spot, "number_curve", self) else { return None };
        let [line, ..] = curves.lines();
        self.keep(key_of(&("curve", made.key, super::kept::Written(&curves))), |stage| {
            let heights: Vec<_> = (0..FINE).map(|i| [line.at(f64::from(i) / f64::from(FINE - 1)); 4]).collect();
            let steps = stage.passes.row_of(&heights);
            let frame = Frame::of(&made.picture);
            stage.node_pass(shader!("node_curve"), &[], &[&made.picture.texture, &steps], &frame)
        })
    }

    /// Nothing goes in, so it covers the layer. Also where a picture on one of its numbers ends.
    fn noise(&self, spot: &Spot) -> Option<Made> {
        let taken = self.take(spot, &["noise_scale", "noise_detail", "noise_roughness", "noise_evolution"]);
        let seed = self.take(spot, &["noise_seed"]);
        let frame = self.layer_frame();
        self.keep(key_of(&("noise", taken.key(), seed.key(), &frame)), |stage| {
            let [numbers, _] = stage.side_by_side(&taken, &frame);
            let [seeds, _] = stage.side_by_side(&seed, &frame);
            let [values, on] = taken.rows();
            let [[own, ..], [is_on, ..]] = seed.rows();
            let [w, h] = frame.covers();
            stage.node_pass(shader!("node_noise"), &[values, on, [own, is_on, w, h]], &[&numbers, &seeds], &frame)
        })
    }

    fn coordinates(&self, spot: &Spot, key: &ParamKey) -> Option<Made> {
        let units = ["normalized", "uniform", "pixels"];
        let unit = number_of(&self.numbers.choice(spot, "coordinate_unit", self), &units);
        let channel = number_of(key.as_str(), &["xy", "x", "y", "dist", "angle"]);
        let frame = self.layer_frame();
        self.keep(key_of(&("coordinates", Exact(&[unit, channel]), &frame)), |stage| {
            let [w, h] = frame.covers();
            stage.node_pass(shader!("node_coordinates"), &[[unit, channel, w, h]], &[], &frame)
        })
    }

    fn with_alpha(&self, spot: &Spot) -> Option<Made> {
        let made = self.into(spot, IN)?;
        let taken = self.take(spot, &["alpha_value"]);
        let is_on = |key| f64::from(u8::from(self.numbers.is_on(spot, key, self)));
        let by_alpha = f64::from(u8::from(&*self.numbers.choice(spot, "alpha_from", self) == "alpha"));
        let how = [by_alpha, is_on("alpha_invert"), is_on("alpha_keep"), 0.0];
        self.keep(key_of(&("alpha", made.key, taken.key(), Exact(&how))), |stage| {
            let frame = Frame::of(&made.picture);
            let empty = stage.passes.room([1, 1]);
            let from = match taken.pictures.iter().flatten().next() {
                Some(alpha) => stage.laid(&alpha.picture, &frame),
                None => empty,
            };
            let [values, on] = taken.rows();
            stage.node_pass(shader!("node_alpha"), &[values, on, how], &[&made.picture.texture, &from], &frame)
        })
    }

    /// The Blend node: Top over Base, as much as its amount says, also for every pixel by itself.
    pub(super) fn blended(&self, spot: &Spot) -> Option<Made> {
        let (Some(base), Some(top)) = (self.into(spot, "a"), self.into(spot, "b")) else {
            return self.into(spot, "a").or_else(|| self.into(spot, "b"));
        };
        let is_kept = self.numbers.is_on(spot, "keep_shape", self);
        self.mixed(spot, (&base, &top), if is_kept { Laid::Inside } else { Laid::Over })
    }

    /// `after` on `before`, by the blend mode and the amount of the node.
    pub(super) fn mixed(&self, spot: &Spot, (before, after): (&Made, &Made), laid: Laid) -> Option<Made> {
        let mode = crate::blend::number(&self.numbers.choice(spot, "blend", self));
        let map = self.flat.picture_on(spot, &spot.socket("amount")).and_then(|s| self.picture(&s));
        let amount = if map.is_some() { 1.0 } else { self.numbers.number(spot, "amount", self) / 100.0 };
        if amount <= 0.0 {
            return Some(before.clone());
        }
        if amount >= 1.0 && mode == crate::blend::NORMAL && map.is_none() && laid == Laid::Instead {
            return Some(after.clone());
        }
        let area = self.site.around.area;
        let pictures = [&before.picture, &after.picture];
        let frame = Frame::all(&pictures, self.stage.borrow().passes)?;
        let row = [amount, mode as f64, f64::from(u8::from(map.is_some())), f64::from(laid as u8)];
        let keys = (before.key, after.key, map.as_ref().map(|m| m.key));
        self.keep(key_of(&("mix", keys, Exact(&row))), |stage| {
            let [below, above] = pictures.map(|p| stage.laid(p, &frame));
            let mask = map.as_ref().map(|m| stage.mask_from(&m.picture, &frame, area));
            let mut from: Vec<&Texture> = vec![&below, &above];
            from.extend(mask.as_deref());
            stage.node_pass(shader!("mix_effect"), &[row], &from, &frame)
        })
    }
}

/// How a picture without a blend mode of its own meets the one below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Laid {
    /// It takes its place.
    Instead = 0,
    Over = 1,
    /// Over it, and only where that one is.
    Inside = 2,
}

impl Stage<'_> {
    /// Numbers of a picture as the alpha of a mask. Outside the layer it goes on as it is at the edge, so what an effect
    /// adds around the layer is not lost.
    fn mask_from(&mut self, picture: &Picture, frame: &Frame, area: [f64; 4]) -> Arc<Texture> {
        let texture = self.passes.room(frame.size);
        let rows = map_rows(picture, frame, area);
        self.passes.draw(shader!("node_mask"), &rows, &[&picture.texture], Onto::Nothing, &texture);
        texture
    }
}

/// How a shader finds its place in a picture of numbers: where that lies in the frame, and which part of it counts.
pub(super) fn map_rows(picture: &Picture, frame: &Frame, area: [f64; 4]) -> [[f64; 4]; 2] {
    let [left, top, right, bottom] = picture.edges();
    let inside = [left.max(area[0]), top.max(area[1]), right.min(area[2]), bottom.min(area[3])];
    let inside = if inside[0] < inside[2] && inside[1] < inside[3] { inside } else { [left, top, right, bottom] };
    let [x, y, w, h] = Frame::of(picture).place_of(inside);
    let half = picture.texture.size().map(|n| 0.5 / f64::from(n));
    [frame.place_of(picture.edges()), [x + half[0], y + half[1], x + w - half[0], y + h - half[1]]]
}
