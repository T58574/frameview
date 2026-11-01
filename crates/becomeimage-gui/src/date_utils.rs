//! Zero-dependency Gregorian calendar date formatting for media timestamps.

/// Converts a Unix timestamp in seconds to Gregorian year, month (1-12), and day (1-31).
/// Based on Howard Hinnant's public-domain civil calendar algorithms.
pub fn timestamp_to_ymd(secs: u64) -> (i32, u32, u32) {
    let z = (secs / 86400) as i64 + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m, d)
}

/// Formats a timestamp into a human-readable string matching Windows 11 Photos
/// (e.g. "November 1, 2026", "October 30, 2026").
pub fn format_human_date(secs: u64) -> String {
    let (year, month, day) = timestamp_to_ymd(secs);
    let month_name = match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    };
    format!("{month_name} {day}, {year}")
}

/// Extracts the year as a u32 from a Unix timestamp in seconds.
pub fn timestamp_to_year(secs: u64) -> u32 {
    let (year, _, _) = timestamp_to_ymd(secs);
    year.max(0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_conversion_known_dates() {
        // Unix epoch: 1970-01-01
        assert_eq!(timestamp_to_ymd(0), (1970, 1, 1));
        assert_eq!(format_human_date(0), "January 1, 1970");
        assert_eq!(timestamp_to_year(0), 1970);

        // 2026-10-30 21:30:13 UTC
        let ts_2026 = 1793395813;
        assert_eq!(timestamp_to_ymd(ts_2026), (2026, 10, 30));
        assert_eq!(format_human_date(ts_2026), "October 30, 2026");
        assert_eq!(timestamp_to_year(ts_2026), 2026);

        // 2026-11-01 12:00:00 UTC
        let ts_nov1 = 1793534400;
        assert_eq!(timestamp_to_ymd(ts_nov1), (2026, 11, 1));
        assert_eq!(format_human_date(ts_nov1), "November 1, 2026");
        assert_eq!(timestamp_to_year(ts_nov1), 2026);
    }
}
