//! The easing he keeps, for all his projects. One is only a shape: a keyframe that was given it has its own copy.

use app_project::{Ease, Name, Swing, SwingKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptEase {
    pub name: Name,
    /// One for all the numbers of a value, or one for each of them.
    pub eases: Vec<Ease>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EaseShelf {
    all: Vec<KeptEase>,
}

/// What a line becomes when he asks for a curve.
pub const SOFT: Ease = Ease::Curve([0.33, 0.0, 0.67, 1.0]);

impl Default for EaseShelf {
    fn default() -> Self {
        let first = [
            ("linear", Ease::LINEAR),
            ("soft", SOFT),
            ("strong", Ease::Curve([0.8, 0.0, 0.1, 1.0])),
            ("fast_start", Ease::Curve([0.1, 0.8, 0.2, 1.0])),
            ("fast_end", Ease::Curve([0.8, 0.0, 0.9, 0.2])),
            ("overshoot", Ease::Curve([0.5, 0.0, 0.2, 1.45])),
            ("wind_up", Ease::Curve([0.6, -0.45, 0.5, 1.0])),
            ("spring", Ease::Swing(Swing::new(SwingKind::Spring))),
            ("bounce", Ease::Swing(Swing::new(SwingKind::Bounce))),
            ("hold", Ease::Hold),
        ];
        let kept = |(code, ease)| KeptEase { name: Name::Word(format!("kept_ease.{code}").into()), eases: vec![ease] };
        Self { all: first.map(kept).to_vec() }
    }
}

impl EaseShelf {
    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(mut self) -> Self {
        self.all.retain(|kept| !kept.eases.is_empty() && kept.eases.iter().all(Ease::is_sound));
        self
    }

    pub fn all(&self) -> &[KeptEase] {
        &self.all
    }

    /// With the lowest number that is free, last or after another one. One that is the same for every number is one.
    pub fn add(&mut self, eases: &[Ease], after: Option<usize>) {
        let Some(first) = eases.first() else { return };
        let eases = if eases.iter().all(|e| e.is_like(first)) { vec![*first] } else { eases.to_vec() };
        let name = Name::next("ease", self.all.iter().map(|k| k.name.first()));
        let place = after.map_or(self.all.len(), |i| (i + 1).min(self.all.len()));
        self.all.insert(place, KeptEase { name, eases });
    }

    pub fn change(&mut self, at: usize, eases: &[Ease]) {
        if let Some(kept) = self.all.get_mut(at).filter(|_| !eases.is_empty()) {
            kept.eases = eases.to_vec();
        }
    }

    pub fn rename(&mut self, at: usize, name: Name) {
        if let Some(kept) = self.all.get_mut(at) {
            kept.name = name;
        }
    }

    pub fn copy(&mut self, at: usize) {
        if let Some(eases) = self.all.get(at).map(|k| k.eases.clone()) {
            self.add(&eases, Some(at));
        }
    }

    pub fn delete(&mut self, at: usize) {
        if at < self.all.len() {
            self.all.remove(at);
        }
    }

    /// The numbers of all of them in their new order.
    pub fn sort(&mut self, order: &[usize]) {
        let sorted: Vec<_> = order.iter().filter_map(|i| self.all.get(*i).cloned()).collect();
        if sorted.len() == self.all.len() {
            self.all = sorted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_ones_get_the_lowest_free_number_and_stand_where_he_wants_them() {
        let mut shelf = EaseShelf::default();
        shelf.add(&[SOFT, SOFT], None);
        shelf.copy(10);
        shelf.copy(0);
        let number = |i: usize| match &shelf.all()[i].name {
            Name::Numbered { number, .. } => *number,
            _ => 0,
        };
        assert_eq!([number(1), number(11), number(12)], [3, 1, 2]);
        assert_eq!(shelf.all()[11].eases, [SOFT], "the same for both is one");
        shelf.delete(1);
        shelf.sort(&[1, 0]);
        assert_eq!(shelf.all()[0], EaseShelf::default().all()[0], "half an order is none");
    }

    #[test]
    fn a_file_with_nonsense_in_it_does_no_harm() {
        let mut shelf = EaseShelf::default();
        shelf.add(&[Ease::Curve([f64::NAN; 4])], None);
        shelf.add(&[Ease::Curve([-1.0, 0.0, 0.5, 0.5])], None);
        assert_eq!(shelf.sound(), EaseShelf::default());
    }
}
