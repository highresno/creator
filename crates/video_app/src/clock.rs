//! The time on his clock, for dates in the names of films.

use app_project::graph::Clock;

#[cfg(windows)]
pub fn now() -> Clock {
    let time = winsafe::GetLocalTime();
    Clock {
        year: i32::from(time.wYear),
        month: time.wMonth as u8,
        day: time.wDay as u8,
        hour: time.wHour as u8,
        minute: time.wMinute as u8,
    }
}

/// Without his time zone: he has Windows, and this is for tests.
#[cfg(not(windows))]
pub fn now() -> Clock {
    use std::time::{SystemTime, UNIX_EPOCH};
    let minutes = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
    at((minutes / 1440) as i64, (minutes % 1440) as u32)
}

/// `days` since 1970 began.
#[cfg(not(windows))]
fn at(days: i64, minutes: u32) -> Clock {
    // Years are counted from March, so that the day a leap year has more is the last of one.
    let days = days + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let month_now = if month < 10 { month + 3 } else { month - 9 };
    Clock {
        year: (year + era * 400 + i64::from(month_now <= 2)) as i32,
        month: month_now as u8,
        day: (day - (153 * month + 2) / 5 + 1) as u8,
        hour: (minutes / 60) as u8,
        minute: (minutes % 60) as u8,
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_found_from_how_many_have_been() {
        let date = |days| (at(days, 0).year, at(days, 0).month, at(days, 0).day);
        assert_eq!([date(0), date(59), date(11_016)], [(1970, 1, 1), (1970, 3, 1), (2000, 2, 29)]);
        assert_eq!((date(20_813), at(0, 875).hour, at(0, 875).minute), ((2026, 12, 26), 14, 35));
    }
}
