use super::text::AXIS;
use crate::{ParamSet, Value};

/// When a value means something, told by its neighbours: the size of a stroke only counts when there is a stroke.
/// Panels, timeline and search ask `Project::rows`, so they agree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shown {
    Always,
    /// A choice is one of these.
    Is(&'static str, &'static [&'static str]),
    /// A switch is on, or a number is not 0 all the time.
    Used(&'static str),
    /// A picker points at something.
    Points(&'static str),
    /// It points at a film. `Project::rows` looks at the file.
    Film(&'static str),
    /// It has a value for an axis of the font.
    HasAxes,
    All(&'static [Self]),
    Any(&'static [Self]),
}

impl Shown {
    pub fn holds(&self, values: &ParamSet) -> bool {
        match self {
            Self::Always => true,
            Self::Is(key, wanted) => {
                matches!(values.get(key).map(|p| &p.base), Some(Value::Choice(c)) if wanted.contains(&&**c))
            }
            Self::Used(key) => values.get(key).is_some_and(|p| {
                let on = |v: &Value| matches!(v, Value::Bool(true)) || v.numbers().iter().any(|n| *n != 0.0);
                on(&p.base) || p.keys.iter().any(|k| on(&k.value)) || !p.drivers.is_empty() || p.expression.is_some()
            }),
            Self::Points(key) => matches!(values.get(key).map(|p| &p.base), Some(Value::Ref(Some(_)))),
            Self::Film(key) => matches!(values.get(key).map(|p| &p.base), Some(Value::Ref(Some(_)))),
            Self::HasAxes => values.iter().any(|(k, _)| k.as_str().starts_with(AXIS)),
            Self::All(all) => all.iter().all(|s| s.holds(values)),
            Self::Any(any) => any.iter().any(|s| s.holds(values)),
        }
    }

    /// The values it looks at, and the choices it asks for.
    #[cfg(test)]
    pub fn asks(&self) -> Vec<(&'static str, &'static [&'static str])> {
        match self {
            Self::Always | Self::HasAxes => Vec::new(),
            Self::Is(key, wanted) => vec![(key, wanted)],
            Self::Used(key) | Self::Points(key) | Self::Film(key) => vec![(key, &[])],
            Self::All(list) | Self::Any(list) => list.iter().flat_map(Self::asks).collect(),
        }
    }
}
