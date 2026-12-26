//! When a file came into the project, as he would say it.

use app_labels::text;

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// Both in seconds since 1970.
pub fn when(then: u64, now: u64) -> String {
    match now.saturating_sub(then) {
        _ if then == 0 => String::new(),
        d if d < HOUR => text("when.now").to_owned(),
        d if d < DAY => format!("{} {}", (d + HOUR / 2) / HOUR, text("when.hours_ago")),
        d if d < 2 * DAY => text("when.yesterday").to_owned(),
        _ => {
            let (day, month, year) = date(then / DAY);
            let key = format!("month.{month}");
            let month = text(&key);
            // Of this year he knows it himself.
            if year == date(now / DAY).2 { format!("{day} {month}") } else { format!("{day} {month} {year}") }
        }
    }
}

/// The day of the month, the month and the year, counted from the first of January 1970. After Howard Hinnant's `civil_from_days`,
/// which begins each year in March, so the odd day is the last one.
fn date(days: u64) -> (u64, u64, u64) {
    let (era, of_era) = ((days + 719_468) / 146_097, (days + 719_468) % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = if from_march < 10 { from_march + 3 } else { from_march - 9 };
    (day, month, era * 400 + year + u64::from(month < 3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_right_also_in_leap_years() {
        for (days, day) in
            [(0, (1, 1, 1970)), (59, (1, 3, 1970)), (789, (29, 2, 1972)), (790, (1, 3, 1972)), (20_811, (24, 12, 2026))]
        {
            assert_eq!(date(days), day, "{days}");
        }
    }

    #[test]
    fn a_new_file_says_so_and_an_unknown_time_says_nothing() {
        let now = 1_800_000_000;
        assert_eq!(when(now - 10, now), text("when.now"));
        assert_eq!(when(now - 30 * HOUR, now), text("when.yesterday"));
        assert!(when(now - 5 * HOUR, now).starts_with('5'));
        assert!(when(now - 400 * DAY, now).ends_with(" 2025"), "with the year when it is another");
        assert_eq!(when(0, now), "");
    }
}
