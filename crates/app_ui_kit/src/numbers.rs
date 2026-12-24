//! What a number field does with what is typed and how far it is dragged.

use app_project::schema::{ParamSpec, Unit};

/// Whole numbers without a point, the rest with as many figures as the value has.
pub fn shown(number: f64, decimals: u8) -> String {
    let places = usize::from(decimals);
    let text = format!("{number:.places$}");
    let whole = text.split_once('.').filter(|(_, rest)| rest.chars().all(|c| c == '0')).map(|(w, _)| w.to_owned());
    let text = whole.unwrap_or(text);
    if text == "-0" { "0".to_owned() } else { text }
}

pub fn unit(unit: Unit) -> &'static str {
    match unit {
        Unit::None => "",
        Unit::Pixels => app_labels::text("unit.pixels"),
        Unit::Percent => "%",
        Unit::Degrees => "\u{b0}",
        Unit::Frames => app_labels::text("unit.frames"),
        Unit::PerSecond => app_labels::text("unit.per_second"),
        Unit::Millimeters => app_labels::text("unit.millimeters"),
        Unit::Decibel => app_labels::text("unit.decibel"),
    }
}

/// A drag: where it is now, before it is rounded, so slow movements are not lost.
pub fn dragged(from: f64, by: f64, spec: &ParamSpec, fine: bool) -> f64 {
    let to = from + by * spec.drag * if fine { 0.1 } else { 1.0 };
    to.max(spec.min.unwrap_or(f64::MIN)).min(spec.max.unwrap_or(f64::MAX))
}

/// What is shown and kept: whole steps with Ctrl, else as fine as the value is counted.
pub fn rounded(number: f64, spec: &ParamSpec, steps: bool) -> f64 {
    let step = if steps { spec.snap } else { 10f64.powi(-i32::from(spec.decimals.max(1))) };
    // Dividing by a whole number gives 0.3, multiplying with 0.1 gives 0.30000000000000004.
    if step < 1.0 { (number / step).round() / (1.0 / step).round() } else { (number / step).round() * step }
}

/// `24`, `20*2`, `(3+4)/2`, and from what it is now: `+10`, `*2`, `/3`. A minus first is a negative number.
pub fn typed(text: &str, now: f64) -> Option<f64> {
    let mut clean: String = text.trim().replace(',', ".").to_lowercase();
    for unit in ["px", "%", "\u{b0}", "db"] {
        clean = clean.replace(unit, "");
    }
    let clean = if clean.starts_with(['+', '*', '/']) { format!("({now}){clean}") } else { clean };
    let mut reader = Reader { rest: clean.chars().filter(|c| !c.is_whitespace()).collect(), at: 0, depth: 0 };
    let number = reader.sum()?;
    (reader.at == reader.rest.len() && number.is_finite()).then_some(number)
}

/// A place typed in pixels, or as a part of the whole: `50%`.
pub fn typed_place(text: &str, now: f64, whole: f64) -> Option<f64> {
    match text.trim().strip_suffix('%') {
        Some(part) => Some(typed(part, now / whole.max(1.0) * 100.0)? * whole / 100.0),
        None => typed(text, now),
    }
}

struct Reader {
    rest: Vec<char>,
    at: usize,
    depth: usize,
}

impl Reader {
    fn next_is(&mut self, wanted: char) -> bool {
        let is = self.rest.get(self.at) == Some(&wanted);
        self.at += usize::from(is);
        is
    }

    fn sum(&mut self) -> Option<f64> {
        let mut total = self.product()?;
        loop {
            if self.next_is('+') {
                total += self.product()?;
            } else if self.next_is('-') {
                total -= self.product()?;
            } else {
                return Some(total);
            }
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut total = self.one()?;
        loop {
            if self.next_is('*') {
                total *= self.one()?;
            } else if self.next_is('/') {
                total /= self.one()?;
            } else {
                return Some(total);
            }
        }
    }

    fn one(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 100 {
            return None;
        }
        let number = if self.next_is('-') {
            self.one().map(|n| -n)
        } else if self.next_is('(') {
            self.sum().filter(|_| self.next_is(')'))
        } else {
            let from = self.at;
            while self.rest.get(self.at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                self.at += 1;
            }
            self.rest.get(from..self.at)?.iter().collect::<String>().parse().ok()
        };
        self.depth -= 1;
        number
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_can_be_a_sum() {
        let all = [
            ("24", 24.0),
            ("20*2", 40.0),
            ("+10", 15.0),
            ("*2", 10.0),
            ("-3", -3.0),
            ("(1+2)*3-1", 8.0),
            ("12,5 px", 12.5),
        ];
        for (text, wanted) in all {
            assert_eq!(typed(text, 5.0), Some(wanted), "{text}");
        }
        for text in ["", "abc", "1/0", "2+", "(1", "1..2", &"(".repeat(500)] {
            assert_eq!(typed(text, 5.0), None, "{text}");
        }
    }

    #[test]
    fn a_place_can_be_a_part_of_the_whole() {
        assert_eq!(typed_place("50%", 0.0, 1920.0), Some(960.0));
        assert_eq!(typed_place("100/4 %", 0.0, 1920.0), Some(480.0));
        assert_eq!(typed_place("+10", 100.0, 1920.0), Some(110.0));
    }

    #[test]
    fn numbers_are_short() {
        let all = [(100.0, 1, "100"), (12.34, 1, "12.3"), (-0.01, 1, "0"), (0.5, 0, "0"), (3.10, 2, "3.10")];
        for (number, decimals, wanted) in all {
            assert_eq!(shown(number, decimals), wanted);
        }
    }

    #[test]
    fn a_drag_stays_in_range_and_lands_on_round_numbers() {
        let spec = ParamSpec::number("a", 0.0).range(0.0, 100.0).feel(0.5, 5.0, 0);
        assert_eq!(dragged(10.0, 7.0, &spec, false), 13.5);
        assert_eq!(dragged(10.0, 10.0, &spec, true), 10.5);
        assert_eq!(dragged(90.0, 500.0, &spec, false), 100.0);
        assert_eq!(rounded(13.7, &spec, true), 15.0);
        assert_eq!(rounded(0.299_999, &spec, false), 0.3);
    }
}
