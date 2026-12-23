use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// One value of a parameter. Every value in the app is one of these, so a field, a key, a driver and undo
/// work the same for all of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Bool(bool),
    Number(f64),
    /// Two numbers that belong together: position x and y.
    Pair([f64; 2]),
    /// Red, green, blue, alpha as shown on screen, 0..1.
    Color([f64; 4]),
    /// One of a fixed list, by its code name.
    Choice(Arc<str>),
    Text(Arc<str>),
}

impl Value {
    pub fn choice(name: &str) -> Self {
        Self::Choice(name.into())
    }

    /// Same kind of value: a number may replace a number, never a text.
    pub fn same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    pub fn is_finite(&self) -> bool {
        self.numbers().iter().all(|n| n.is_finite())
    }

    /// The numbers in it, empty for the kinds that have none.
    pub fn numbers(&self) -> &[f64] {
        match self {
            Self::Number(n) => std::slice::from_ref(n),
            Self::Pair(p) => p,
            Self::Color(c) => c,
            Self::Bool(_) | Self::Choice(_) | Self::Text(_) => &[],
        }
    }

    /// The same value with each number changed.
    #[must_use]
    pub fn map(&self, mut change: impl FnMut(usize, f64) -> f64) -> Self {
        let mut out = self.clone();
        for (i, n) in out.numbers_mut().iter_mut().enumerate() {
            *n = change(i, *n);
        }
        out
    }

    /// Part of the way to `other`. Kinds without numbers hold until the end.
    #[must_use]
    pub fn mix(&self, other: &Self, amount: f64) -> Self {
        if !self.same_kind(other) || self.numbers().is_empty() {
            return if amount < 1.0 { self.clone() } else { other.clone() };
        }
        let to = other.numbers();
        self.map(|i, from| to.get(i).map_or(from, |to| from + (to - from) * amount))
    }

    fn numbers_mut(&mut self) -> &mut [f64] {
        match self {
            Self::Number(n) => std::slice::from_mut(n),
            Self::Pair(p) => p,
            Self::Color(c) => c,
            Self::Bool(_) | Self::Choice(_) | Self::Text(_) => &mut [],
        }
    }
}
