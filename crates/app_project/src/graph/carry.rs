//! The one number logic: everything that goes through a wire is a number. Black is 0, white is 1, on is 1, 100 % is 1
//! and the first line of a dropdown is 0. So everything can go into everything, and it means the same everywhere.

use super::Flow;
use crate::schema::{ParamSpec, Unit};
use crate::{Value, ValueKind};

/// A value on its way through a wire.
#[derive(Debug, Clone, PartialEq)]
pub enum Carried {
    Number(f64),
    /// Red, green, blue. A color, or the average of a picture.
    Color([f64; 3]),
    /// A curve, a gradient or a file: it is only itself.
    Whole(Value),
}

/// How much brightness each color gives.
const LIGHT: [f64; 3] = [0.2126, 0.7152, 0.0722];

pub fn brightness(color: [f64; 3]) -> f64 {
    color.iter().zip(LIGHT).map(|(c, part)| c * part).sum()
}

/// 1 on a wire is this much in the value.
fn scale(spec: &ParamSpec) -> f64 {
    if spec.unit == Unit::Percent { 100.0 } else { 1.0 }
}

impl Carried {
    /// What leaves a value: `part` = which number of a pair.
    pub fn leaving(value: &Value, spec: &ParamSpec) -> Self {
        match value {
            Value::Number(n) => Self::Number(n / scale(spec)),
            Value::Pair([x, _]) => Self::Number(x / scale(spec)),
            Value::Bool(on) => Self::Number(f64::from(u8::from(*on))),
            Value::Color([r, g, b, _]) => Self::Color([*r, *g, *b]),
            Value::Choice(code) => {
                Self::Number(spec.choices.codes().iter().position(|c| **c == **code).unwrap_or(0) as f64)
            }
            other => Self::Whole(other.clone()),
        }
    }

    pub fn number(&self) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Color(c) => brightness(*c),
            Self::Whole(_) => 0.0,
        }
    }

    pub fn is_on(&self) -> bool {
        self.number() > 0.5
    }

    pub fn color(&self) -> [f64; 3] {
        match self {
            Self::Color(c) => *c,
            other => [other.number(); 3],
        }
    }

    /// A number as a value of this kind holds it: 1 is 100 %, and it stays in the range.
    pub fn number_in(number: f64, spec: &ParamSpec) -> f64 {
        let number = number * scale(spec);
        let number = spec.min.map_or(number, |min| number.max(min));
        spec.max.map_or(number, |max| number.min(max))
    }

    /// What arrives in a value. `own` = what it would be without the wire: the other number of a pair stays.
    /// `None` = this can not go in here.
    pub fn arriving(&self, spec: &ParamSpec, own: &Value, part: Option<u8>) -> Option<Value> {
        if let Self::Whole(value) = self {
            return spec.accept(value);
        }
        let number = self.number();
        let value = match spec.kind() {
            ValueKind::Number => Value::Number(Self::number_in(number, spec)),
            ValueKind::Pair => {
                let new = Self::number_in(number, spec);
                own.map(|i, old| if part.is_none_or(|p| usize::from(p) == i) { new } else { old })
            }
            ValueKind::Bool => Value::Bool(self.is_on()),
            ValueKind::Color => {
                let [r, g, b] = self.color();
                Value::Color([r, g, b, 1.0])
            }
            ValueKind::Choice => {
                let codes = spec.choices.codes();
                let last = codes.len().checked_sub(1)? as f64;
                Value::choice(codes.get(number.round().clamp(0.0, last) as usize)?)
            }
            _ => return None,
        };
        value.is_finite().then_some(value)
    }

    /// How it goes on through a node that only passes it on: as what the socket says it is.
    #[must_use]
    pub fn as_flow(self, flow: Flow) -> Self {
        match flow {
            Flow::Switch => Self::Number(f64::from(u8::from(self.is_on()))),
            Flow::Color => Self::Color(self.color()),
            Flow::Number => Self::Number(self.number()),
            _ => self,
        }
    }
}
