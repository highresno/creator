//! What the effects share: their values, more room around a picture, smaller pictures, what lies outside.

use super::Effect;
use crate::passes::{Onto, Shader, shader};
use crate::picture::Picture;
use crate::pool::Texture;
use app_geom::Mat3;
use app_project::Value;
use app_project::content::{Curves, Gradient};
use std::sync::Arc;

/// Left, top, right, bottom.
pub type Sides = [f64; 4];

/// What an effect finds outside the picture. The numbers are known to `read_edge` in `effect_parts.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outside {
    Extend = 0,
    Mirror = 1,
    /// Nothing, and the effect may reach out there.
    Empty = 2,
    /// Nothing, and the effect stays inside the layer.
    Cut = 3,
}

impl Effect<'_> {
    pub fn number(&self, param: &str) -> f64 {
        self.value(param).and_then(|v| v.number()).unwrap_or(0.0)
    }

    /// For what is kept in percent.
    pub fn share(&self, param: &str) -> f64 {
        self.number(param) / 100.0
    }

    pub fn pair(&self, param: &str) -> [f64; 2] {
        self.value(param).and_then(|v| v.pair()).unwrap_or([0.0; 2])
    }

    pub fn color(&self, param: &str) -> [f64; 4] {
        if let Some(Value::Color(color)) = self.value(param) { color } else { [0.0; 4] }
    }

    pub fn switch(&self, param: &str) -> bool {
        matches!(self.value(param), Some(Value::Bool(true)))
    }

    /// 1 when it is on, for a shader.
    pub fn flag(&self, param: &str) -> f64 {
        f64::from(u8::from(self.switch(param)))
    }

    /// The code name of what is chosen.
    pub fn choice(&self, param: &str) -> String {
        if self.on_shape && param == "edges" {
            return "extend".to_owned(); // a layer that covers the comp stays whole at the comp's edge
        }
        if let Some(Value::Choice(code)) = self.value(param) { code.to_string() } else { String::new() }
    }

    /// Which one of these is chosen, for a shader.
    pub fn place_of(&self, param: &str, choices: &[&str]) -> f64 {
        let code = self.choice(param);
        choices.iter().position(|c| *c == code).unwrap_or(0) as f64
    }

    pub fn gradient(&self, param: &str) -> Arc<Gradient> {
        if let Some(Value::Gradient(g)) = self.value(param) { g } else { Gradient::black_to_white().into() }
    }

    pub fn curves(&self, param: &str) -> Arc<Curves> {
        if let Some(Value::Curves(c)) = self.value(param) { c } else { Curves::straight().into() }
    }

    // ---------- where things are ----------

    /// The layer's own area as shares of the texture.
    pub fn sides_in(&self, picture: &Picture) -> Sides {
        within(self.area, picture.origin, picture.covers())
    }

    pub fn size(&self) -> [f64; 2] {
        let [left, top, right, bottom] = self.area;
        [right - left, bottom - top]
    }

    pub fn middle(&self) -> [f64; 2] {
        let [left, top, right, bottom] = self.area;
        [f64::midpoint(left, right), f64::midpoint(top, bottom)]
    }

    /// What `read_edge` needs, for a texture of this size: two rows.
    pub fn edge_rows(&self, picture: &Picture, texture: &Texture, outside: Outside) -> [[f64; 4]; 2] {
        let [w, h] = texture.size().map(f64::from);
        [self.sides_in(picture), [0.5 / w, 0.5 / h, f64::from(outside as u8), 0.0]]
    }

    /// For an effect that stays where the picture is.
    pub fn edges(&self) -> Outside {
        match self.choice("edges").as_str() {
            "transparent" => Outside::Empty,
            "mirror" => Outside::Mirror,
            _ => Outside::Extend,
        }
    }

    /// For a blur, which has Clip to layer. Not clipped = nothing lies outside, whatever Edges says. On an adjustment
    /// layer Edges counts from the edge of the comp, and Clip is about the shape of the layer only.
    pub fn blur_edges(&self, picture: &Picture) -> Outside {
        match self.edges() {
            Outside::Empty if self.on_adjustment => Outside::Empty,
            _ if !self.on_adjustment && (picture.loose || !self.switch("clip")) => Outside::Empty,
            Outside::Empty => Outside::Cut,
            other => other,
        }
    }

    // ---------- drawing ----------

    /// Draws into a new texture of this size.
    pub fn draw(&mut self, shader: Shader, rows: &[[f64; 4]], from: &[&Texture], size: [u32; 2]) -> Arc<Texture> {
        let target = self.passes.room(size);
        self.passes.draw(shader, rows, from, Onto::Nothing, &target);
        target
    }

    /// A picture in the place of this one, drawn from it.
    pub fn changed(&mut self, shader: Shader, rows: &[[f64; 4]], picture: &Picture) -> Picture {
        self.changed_with(shader, rows, picture, &[])
    }

    pub fn changed_with(&mut self, shader: Shader, rows: &[[f64; 4]], picture: &Picture, more: &[&Texture]) -> Picture {
        let from: Vec<&Texture> = std::iter::once(&*picture.texture).chain(more.iter().copied()).collect();
        let texture = self.draw(shader, rows, &from, picture.texture.size());
        Picture { texture, ..picture.clone() }
    }

    /// Halved so many times across and down, by averages.
    pub fn halved(&mut self, texture: &Arc<Texture>, [across, down]: [u32; 2]) -> Arc<Texture> {
        let (mut now, [mut w, mut h]) = (texture.clone(), texture.size());
        for i in 0..across.max(down) {
            w = if i < across { w.div_ceil(2) } else { w };
            h = if i < down { h.div_ceil(2) } else { h };
            now = self.draw(shader!("copy"), &[], &[&now], [w, h]);
        }
        now
    }

    // ---------- room around a picture ----------

    /// The same picture with this much empty room around it, in pixels of the layer. Less where nobody can see it, and
    /// none on an adjustment layer: its picture is the whole comp.
    pub fn grown(&mut self, picture: &Picture, [x, y]: [f64; 2]) -> Picture {
        let [left, top, right, bottom] = picture.edges();
        let sides = self.worth_drawing(picture, [left - x, top - y, right + x, bottom + y]);
        self.framed(picture, sides)
    }

    /// `wanted` without what is too far away to be seen, and always with the picture itself.
    pub fn worth_drawing(&self, picture: &Picture, wanted: Sides) -> Sides {
        let own = picture.edges();
        if self.on_adjustment {
            return own;
        }
        let [w, h] = self.size();
        let [left, top, right, bottom] = own;
        // Nobody knows what is seen: then no more than twice the layer on each side.
        let end = self.seen.unwrap_or([left - 2.0 * w, top - 2.0 * h, right + 2.0 * w, bottom + 2.0 * h]);
        let ([wl, wt, wr, wb], [el, et, er, eb]) = (wanted, end);
        [wl.max(el).min(left), wt.max(et).min(top), wr.min(er).max(right), wb.min(eb).max(bottom)]
    }

    /// `picture` as it lies under `onto`: with room around it, or a part of it.
    pub fn moved(&mut self, picture: &Picture, onto: &Picture) -> Picture {
        if picture.texture.size() == onto.texture.size() && picture.origin == onto.origin {
            return picture.clone();
        }
        let [left, top, right, bottom] = within(picture.edges(), onto.origin, onto.covers());
        let place = [left, top, right - left, bottom - top];
        let texture = self.draw(shader!("place"), &[place], &[&picture.texture], onto.texture.size());
        Picture { texture, ..onto.clone() }
    }

    /// The same picture on a texture that covers this: larger, smaller or beside. Nothing is moved by less than a texel,
    /// so it stays as sharp as it was.
    pub fn framed(&mut self, picture: &Picture, sides: Sides) -> Picture {
        let frame = self.frame(picture, sides);
        if frame.size == picture.texture.size() && frame.origin == picture.origin {
            return picture.clone();
        }
        let [left, top, right, bottom] = within(picture.edges(), frame.origin, frame.covers());
        let place = [left, top, right - left, bottom - top];
        let texture = self.draw(shader!("place"), &[place], &[&picture.texture], frame.size);
        Picture { texture, origin: frame.origin, detail: frame.detail, loose: picture.loose }
    }

    /// A texture for these sides, on the same grid of texels as the picture. When the card can not hold it, or it would
    /// take very much of its memory, it is coarser.
    pub fn frame(&self, picture: &Picture, [left, top, right, bottom]: Sides) -> Frame {
        const MOST_TEXELS: f64 = 64e6;
        let far = |to: f64, from: f64, up: bool| {
            let texels = (to - from) * picture.detail;
            // What is a hair more than whole is whole.
            if up { (texels - 1e-3).ceil() } else { (texels + 1e-3).floor() }
        };
        let [x, y] = picture.origin;
        let (left, top) = (far(left, x, false), far(top, y, false));
        let size = [(far(right, x, true) - left).max(1.0), (far(bottom, y, true) - top).max(1.0)];
        let [w, h] = size;
        let less = (MOST_TEXELS / (w * h)).sqrt().min(self.passes.largest() / w.max(h)).min(1.0);
        Frame {
            origin: [x + left / picture.detail, y + top / picture.detail],
            size: size.map(|n| (n * less).floor().max(1.0) as u32),
            detail: picture.detail * less,
        }
    }
}

/// The bounding box of these sides after `matrix`, when all of it lies in front.
pub fn moved_sides(matrix: &Mat3, [left, top, right, bottom]: Sides) -> Option<Sides> {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for corner in [[left, top], [right, top], [right, bottom], [left, bottom]] {
        let [x, y] = matrix.point(corner);
        if !is_in_front(matrix, corner) {
            return None;
        }
        let [l, t, r, b] = out;
        out = [l.min(x), t.min(y), r.max(x), b.max(y)];
    }
    Some(out)
}

fn is_in_front(Mat3([_, _, [p, q, s]]): &Mat3, [x, y]: [f64; 2]) -> bool {
    p * x + q * y + s > 1e-3
}

/// Where a new texture lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub origin: [f64; 2],
    pub size: [u32; 2],
    pub detail: f64,
}

impl Frame {
    pub fn covers(&self) -> [f64; 2] {
        self.size.map(|n| f64::from(n) / self.detail)
    }
}

/// Sides in pixels of the layer as shares of what starts and covers this much.
pub fn within([left, top, right, bottom]: Sides, [x, y]: [f64; 2], [w, h]: [f64; 2]) -> Sides {
    [(left - x) / w, (top - y) / h, (right - x) / w, (bottom - y) / h]
}
