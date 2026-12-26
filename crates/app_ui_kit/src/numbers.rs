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
        Unit::None | Unit::Folder => "",
        Unit::Pixels => app_labels::text("unit.pixels"),
        Unit::Percent => "%",
        Unit::Degrees => "\u{b0}",
        Unit::Frames => app_labels::text("unit.frames"),
        Unit::PerSecond => app_labels::text("unit.per_second"),
        Unit::Millimeters => app_labels::text("unit.millimeters"),
        Unit::Nanometers => app_labels::text("unit.nanometers"),
        Unit::Decibel => app_labels::text("unit.decibel"),
        Unit::Megabits => app_labels::text("unit.megabits"),
    }
}

/// The same with as many figures behind the point as `fits` has room for.
pub fn shown_within(number: f64, decimals: u8, fits: impl Fn(&str) -> bool) -> String {
    let all = (0..=decimals).rev().map(|places| shown(number, places));
    let mut last = String::new();
    for text in all {
        if fits(&text) {
            return text;
        }
        last = text;
    }
    last
}

/// A drag: where it is now, before it is rounded, so slow movements are not lost.
pub fn dragged(from: f64, by: f64, spec: &ParamSpec, fine: bool) -> f64 {
    spec.held(from + by * spec.drag * if fine { 0.1 } else { 1.0 })
}

/// What is shown and kept: whole steps with Ctrl, else as fine as the value is counted.
pub fn rounded(number: f64, spec: &ParamSpec, steps: bool) -> f64 {
    let step = if steps { spec.snap } else { 10f64.powi(-i32::from(spec.decimals)) };
    // Dividing by a whole number gives 0.3, multiplying with 0.1 gives 0.30000000000000004.
    if step < 1.0 { (number / step).round() / (1.0 / step).round() } else { (number / step).round() * step }
}

/// Typed in a field of this unit, which may be written behind it. A percent of something that is no percent is nothing.
pub fn typed_in(text: &str, now: f64, of: Unit) -> Option<f64> {
    if text.contains('%') && !matches!(of, Unit::Percent | Unit::None) {
        return None;
    }
    let text = text.trim().to_lowercase();
    let own = unit(of).to_lowercase();
    let written: &[&str] = match of {
        Unit::Pixels => &["pixels", "pixel"],
        Unit::Degrees => &["degrees", "degree", "deg", "\u{d7}", "x"],
        Unit::Frames => &["frames", "frame"],
        Unit::PerSecond => &["/s"],
        Unit::Millimeters => &["mm"],
        Unit::Nanometers => &["nm"],
        Unit::Megabits => &["mbit/s", "mbps", "mbit", "mb"],
        Unit::None | Unit::Percent | Unit::Decibel | Unit::Folder => &[],
    };
    let units = written.iter().copied().chain(Some(&*own).filter(|u| !u.is_empty()));
    let number = units.into_iter().find_map(|u| text.strip_suffix(u)).unwrap_or(&text);
    typed(number, now)
}

/// `24`, `20*2`, `(3+4)/2`, and from what it is now: `+10`, `*2`, `/3`. A minus first is a negative number.
pub fn typed(text: &str, now: f64) -> Option<f64> {
    let mut clean: String = text.trim().replace(',', ".").replace('\u{2212}', "-").to_lowercase();
    for unit in ["px", "%", "\u{b0}", "db"] {
        clean = clean.replace(unit, "");
    }
    let clean = if is_from_now(&clean) { format!("({now}){clean}") } else { clean };
    let mut reader = Reader { rest: clean.chars().filter(|c| !c.is_whitespace()).collect(), at: 0, depth: 0 };
    let number = reader.sum()?;
    (reader.at == reader.rest.len() && number.is_finite()).then_some(number)
}

/// It says what to do with the number that is there.
pub fn is_from_now(text: &str) -> bool {
    text.trim_start().starts_with(['+', '*', '/'])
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
    fn figures_behind_the_point_go_before_the_name_does() {
        let within = |letters: usize| shown_within(1234.567, 2, |text| text.chars().count() <= letters);
        assert_eq!([within(9), within(4)], [shown(1234.567, 2), shown(1234.567, 0)]);
        assert_eq!(within(1), shown(1234.567, 0), "and then it is cut where all see it");
    }

    #[test]
    fn the_unit_of_the_field_can_be_written() {
        let all = [
            ("35 mm", Unit::Millimeters, Some(35.0)),
            ("90 deg", Unit::Degrees, Some(90.0)),
            ("2\u{d7}", Unit::Degrees, Some(2.0)),
            ("12 frames", Unit::Frames, Some(12.0)),
            ("3 /s", Unit::PerSecond, Some(3.0)),
            ("\u{2212}5", Unit::None, Some(-5.0)),
            ("50%", Unit::Percent, Some(50.0)),
            ("50%", Unit::Pixels, None),
            ("35 mm", Unit::Pixels, None),
        ];
        for (text, unit, wanted) in all {
            assert_eq!(typed_in(text, 1.0, unit), wanted, "{text}");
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
        assert_eq!(rounded(13.7, &spec, false), 14.0);
        assert_eq!(rounded(0.299_999, &spec.feel(0.5, 5.0, 1), false), 0.3);
    }
}
