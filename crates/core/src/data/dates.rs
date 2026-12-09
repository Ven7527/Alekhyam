//! Date/time cells: recognising them in text files and printing them back.
//!
//! Only unambiguous ISO-style layouts are recognised — guessing between
//! day-first and month-first would silently scramble data.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Timelike};

const DATETIME_FORMATS: &[&str] = &[
    "%Y-%m-%d %H:%M:%S%.f",
    "%Y-%m-%dT%H:%M:%S%.f",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%dT%H:%M",
    "%Y/%m/%d %H:%M:%S%.f",
    "%Y/%m/%d %H:%M",
];
const DATE_FORMATS: &[&str] = &["%Y-%m-%d", "%Y/%m/%d"];

/// Parse a cell as a timestamp (epoch seconds), or None if it is not one.
pub fn parseTimestamp(raw: &str) -> Option<f64> {
    let s = raw.trim();
    // Cheap reject: every accepted layout starts with a 4-digit year.
    if s.len() < 8 || !s.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(toSeconds(dt.naive_utc()));
    }
    let trimmed = s.strip_suffix('Z').unwrap_or(s);
    for f in DATETIME_FORMATS {
        if let Ok(dt) = NaiveDateTime::parse_from_str(trimmed, f) {
            return Some(toSeconds(dt));
        }
    }
    for f in DATE_FORMATS {
        if let Ok(d) = NaiveDate::parse_from_str(trimmed, f) {
            return Some(toSeconds(d.and_hms_opt(0, 0, 0)?));
        }
    }
    None
}

fn toSeconds(dt: NaiveDateTime) -> f64 {
    let utc = dt.and_utc();
    utc.timestamp() as f64 + f64::from(utc.timestamp_subsec_nanos()) * 1e-9
}

pub fn toDateTime(seconds: f64) -> Option<NaiveDateTime> {
    if !seconds.is_finite() {
        return None;
    }
    let whole = seconds.floor();
    let nanos = ((seconds - whole) * 1e9).round().min(999_999_999.0) as u32;
    DateTime::from_timestamp(whole as i64, nanos).map(|d| d.naive_utc())
}

/// True when no value carries a time-of-day, so dates print without one.
pub fn allMidnight(values: &[f64]) -> bool {
    values.iter().filter(|v| v.is_finite()).all(|&v| v.rem_euclid(86_400.0) == 0.0)
}

pub fn formatTimestamp(seconds: f64, dateOnly: bool) -> String {
    match toDateTime(seconds) {
        None => String::new(),
        Some(dt) if dateOnly => dt.format("%Y-%m-%d").to_string(),
        Some(dt) if dt.nanosecond() != 0 => dt.format("%Y-%m-%d %H:%M:%S%.6f").to_string(),
        Some(dt) => dt.format("%Y-%m-%d %H:%M:%S").to_string(),
    }
}

/// strftime-style formatting for tick labels.
pub fn formatWith(seconds: f64, pattern: &str) -> String {
    toDateTime(seconds).map(|d| d.format(pattern).to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsesIsoLayouts() {
        assert_eq!(parseTimestamp("1970-01-02"), Some(86_400.0));
        assert_eq!(parseTimestamp("1970-01-01 00:01:00"), Some(60.0));
        assert_eq!(parseTimestamp("1970-01-01T00:00:01.5"), Some(1.5));
        assert_eq!(parseTimestamp("1970-01-01T01:00:00+01:00"), Some(0.0));
        assert_eq!(parseTimestamp("1970/01/01 00:02"), Some(120.0));
    }

    #[test]
    fn rejectsAmbiguousAndNumbers() {
        assert_eq!(parseTimestamp("01/02/2020"), None);
        assert_eq!(parseTimestamp("20200101"), None);
        assert_eq!(parseTimestamp("12.5"), None);
        assert_eq!(parseTimestamp("2020-13-01"), None);
    }

    #[test]
    fn formatsDateOnlyWhenAllMidnight() {
        let v = [86_400.0, f64::NAN, 172_800.0];
        assert!(allMidnight(&v));
        assert_eq!(formatTimestamp(v[0], true), "1970-01-02");
        assert_eq!(formatTimestamp(90.0, false), "1970-01-01 00:01:30");
        assert_eq!(formatTimestamp(f64::NAN, false), "");
    }
}
