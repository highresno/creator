//! Reading and writing time as people type it.

use crate::{Fps, Frame};

/// `HH:MM:SS:FF`, counted in the rounded rate (no drop-frame).
pub fn format_timecode(frame: Frame, fps: Fps) -> String {
    let base = fps.timecode_base();
    let sign = if frame.0 < 0 { "-" } else { "" };
    let total = frame.0.saturating_abs();
    let (seconds, frames) = (total / base, total % base);
    format!("{sign}{:02}:{:02}:{:02}:{frames:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// Whole seconds as people say them: `0:07`, `1:02:03`.
pub fn format_clock(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, m, s) => format!("{m}:{s:02}"),
        (h, m, s) => format!("{h}:{m:02}:{s:02}"),
    }
}

/// Reads frames (`48`, `12f`), units (`2s`, `1.5m`, `1h2m3s4f`) and clock time (`1:30`, `0:01:30`, `00:01:30:12`).
/// `None` when it is not a time.
pub fn parse_time(text: &str, fps: Fps) -> Option<Frame> {
    let text = text.trim().to_lowercase().replace(',', ".");
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.as_str()),
    };
    let frames = parse_unsigned(body, fps)?;
    if !frames.is_finite() || frames.abs() > 1e12 {
        return None;
    }
    let frames = frames.round() as i64;
    Some(Frame(if negative { -frames } else { frames }))
}

fn parse_unsigned(text: &str, fps: Fps) -> Option<f64> {
    if text.contains(':') { parse_clock(text, fps) } else { number(text).or_else(|| parse_units(text, fps)) }
}

/// Only digits and one point: Rust itself would also accept `inf`, `1e5` and `+3`.
fn number(text: &str) -> Option<f64> {
    let plain = text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || c == '.');
    if plain { text.parse().ok() } else { None }
}

fn parse_clock(text: &str, fps: Fps) -> Option<f64> {
    let parts = text.split(':').map(number).collect::<Option<Vec<f64>>>()?;
    // Timecode counts in the rounded rate, so what `format_timecode` writes reads back as the same frame.
    let base = fps.timecode_base() as f64;
    match parts.as_slice() {
        [h, m, s, f] => Some(((h * 60.0 + m) * 60.0 + s) * base + f),
        [h, m, s] => Some(((h * 60.0 + m) * 60.0 + s) * base),
        [m, s] => Some((m * 60.0 + s) * base),
        _ => None,
    }
}

fn parse_units(text: &str, fps: Fps) -> Option<f64> {
    let mut rest = text;
    let mut total = 0.0;
    let mut smallest = 4; // units must come from large to small, each at most once
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let (digits, tail) = rest.split_at(end);
        let unit = tail.chars().next()?;
        let (rank, frames) = match unit {
            'h' => (3, 3600.0 * fps.per_second()),
            'm' => (2, 60.0 * fps.per_second()),
            's' => (1, fps.per_second()),
            'f' => (0, 1.0),
            _ => return None,
        };
        if rank >= smallest {
            return None;
        }
        smallest = rank;
        total += number(digits)? * frames;
        rest = tail.get(1..)?.trim_start();
    }
    (smallest < 4).then_some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<i64> {
        parse_time(text, Fps::FPS_25).map(|f| f.0)
    }

    #[test]
    fn reads_what_the_prototype_reads() {
        for (text, frames) in [
            ("48", 48),
            ("12f", 12),
            ("2s", 50),
            ("1.5m", 2250),
            ("1,5m", 2250),
            ("2m30s", 3750),
            ("1:30", 2250),
            ("0:01:30", 2250),
            ("00:00:02:05", 55),
            ("1h 2m 3s 4f", 93_079),
            ("-10", -10),
        ] {
            assert_eq!(read(text), Some(frames), "{text}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_time() {
        for text in ["", "abc", "2x", "1:2:3:4:5", "s", "2s2s", "1f2s", "inf", "nan", "1e9", "--2", ":", "2é"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_typed_clock_lands_on_what_the_timecode_shows() {
        let film = Fps::new(24000, 1001).unwrap();
        assert_eq!(parse_time("1:30", film).map(|f| format_timecode(f, film)).as_deref(), Some("00:01:30:00"));
    }

    #[test]
    fn film_rates_count_to_24_and_seconds_are_real_ones() {
        let film = Fps::new(24000, 1001).unwrap();
        assert_eq!(format_timecode(Frame(24), film), "00:00:01:00");
        assert_eq!(format_timecode(Frame(23), film), "00:00:00:23");
        let ten_minutes = parse_time("600s", film).unwrap();
        assert!((film.seconds(ten_minutes) - 600.0).abs() < 0.05, "{ten_minutes:?}");
    }

    #[test]
    fn a_timecode_reads_back_as_the_same_frame() {
        for fps in [Fps::FPS_25, Fps::new(24000, 1001).unwrap(), Fps::new(60, 1).unwrap()] {
            for n in [-1500, -1, 0, 1, 24, 25, 1499, 90_000, 2_160_000] {
                assert_eq!(parse_time(&format_timecode(Frame(n), fps), fps), Some(Frame(n)));
            }
        }
    }
}
