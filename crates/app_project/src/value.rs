use crate::content::{Curves, Drawing, Font, Gradient, Hints, Path, StyledText, Survey, Tags, Trace, tags_are_fine};
use crate::{Thing, ThingKind};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// One value of a parameter. Every value in the app is one of these, so a field, a key, a driver and undo
/// work the same for all of them. The big ones are shared, so copying a value is always cheap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    Bool(bool),
    Number(f64),
    /// Two numbers that belong together: position x and y.
    Pair([f64; 2]),
    /// Red, green, blue, alpha as shown on screen, 0..1. Above 1 = brighter than white.
    Color([f64; 4]),
    /// One of a list, by its code name.
    Choice(Arc<str>),
    Text(Arc<str>),
    /// Points at something in the project. Never save an id in a number or a text: only this one is known by delete,
    /// copy and paste.
    Ref(Option<Thing>),
    Path(Arc<Path>),
    Gradient(Arc<Gradient>),
    Curves(Arc<Curves>),
    StyledText(Arc<StyledText>),
    Font(Arc<Font>),
    /// Several codes at once, such as the features of a font.
    Tags(Tags),
    Drawing(Arc<Drawing>),
    Hints(Arc<Hints>),
    Trace(Arc<Trace>),
    Survey(Arc<Survey>),
}

/// What sort of value it is, and for a reference what it may point at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Bool,
    Number,
    Pair,
    Color,
    Choice,
    Text,
    Ref(Option<ThingKind>),
    Path,
    Gradient,
    Curves,
    StyledText,
    Font,
    Tags,
    Drawing,
    Hints,
    Trace,
    Survey,
}

impl Value {
    pub fn choice(name: &str) -> Self {
        Self::Choice(name.into())
    }

    pub fn kind(&self) -> ValueKind {
        match self {
            Self::Bool(_) => ValueKind::Bool,
            Self::Number(_) => ValueKind::Number,
            Self::Pair(_) => ValueKind::Pair,
            Self::Color(_) => ValueKind::Color,
            Self::Choice(_) => ValueKind::Choice,
            Self::Text(_) => ValueKind::Text,
            Self::Ref(to) => ValueKind::Ref(to.map(Thing::kind)),
            Self::Path(_) => ValueKind::Path,
            Self::Gradient(_) => ValueKind::Gradient,
            Self::Curves(_) => ValueKind::Curves,
            Self::StyledText(_) => ValueKind::StyledText,
            Self::Font(_) => ValueKind::Font,
            Self::Tags(_) => ValueKind::Tags,
            Self::Drawing(_) => ValueKind::Drawing,
            Self::Hints(_) => ValueKind::Hints,
            Self::Trace(_) => ValueKind::Trace,
            Self::Survey(_) => ValueKind::Survey,
        }
    }

    /// Same kind of value: a number may replace a number, never a text.
    pub fn same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    pub fn is_finite(&self) -> bool {
        match self {
            Self::Path(p) => p.is_finite(),
            Self::Gradient(g) => g.is_finite(),
            Self::Curves(c) => c.is_finite(),
            Self::StyledText(t) => t.is_finite(),
            Self::Font(f) => f.is_finite(),
            Self::Tags(t) => tags_are_fine(t),
            Self::Drawing(d) => d.is_finite(),
            Self::Hints(h) => h.is_fine(),
            Self::Trace(t) => t.is_fine(),
            Self::Survey(s) => s.is_fine(),
            _ => self.numbers().iter().all(|n| n.is_finite()),
        }
    }

    /// The numbers a field shows, empty for the kinds that are not made of them.
    pub fn numbers(&self) -> &[f64] {
        match self {
            Self::Number(n) => std::slice::from_ref(n),
            Self::Pair(p) => p,
            Self::Color(c) => c,
            _ => &[],
        }
    }

    pub fn number(&self) -> Option<f64> {
        if let Self::Number(n) = self { Some(*n) } else { None }
    }

    pub fn pair(&self) -> Option<[f64; 2]> {
        if let Self::Pair(p) = self { Some(*p) } else { None }
    }

    /// The same value with each number changed.
    #[must_use]
    pub fn map(&self, mut change: impl FnMut(usize, f64) -> f64) -> Self {
        let mut out = self.clone();
        let numbers: &mut [f64] = match &mut out {
            Self::Number(n) => std::slice::from_mut(n),
            Self::Pair(p) => p,
            Self::Color(c) => c,
            _ => &mut [],
        };
        for (i, n) in numbers.iter_mut().enumerate() {
            *n = change(i, *n);
        }
        out
    }

    /// Part of the way to `other`. What can not be mixed holds until the end.
    #[must_use]
    pub fn mix(&self, other: &Self, amount: f64) -> Self {
        let mixed = match (self, other) {
            (Self::Path(a), Self::Path(b)) => a.mix(b, amount).map(|p| Self::Path(p.into())),
            (Self::Gradient(a), Self::Gradient(b)) => Some(Self::Gradient(a.mix(b, amount).into())),
            (Self::Curves(a), Self::Curves(b)) => Some(Self::Curves(a.mix(b, amount).into())),
            _ if !self.numbers().is_empty() && self.same_kind(other) => {
                let to = other.numbers();
                Some(self.map(|i, from| to.get(i).map_or(from, |to| from + (to - from) * amount)))
            }
            _ => None,
        };
        mixed.unwrap_or_else(|| if amount < 1.0 { self.clone() } else { other.clone() })
    }
}
