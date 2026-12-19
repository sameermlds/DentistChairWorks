//! Asia/Kolkata business dates, April–March financial year, and DD-MM-YYYY helpers.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};

const IST_OFFSET_SECS: i64 = 5 * 3600 + 30 * 60; // +05:30

pub fn now_utc_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

pub fn today_ist() -> NaiveDate {
    let ist = Utc::now() + Duration::seconds(IST_OFFSET_SECS);
    ist.date_naive()
}

pub fn today_ist_str() -> String {
    today_ist().format("%Y-%m-%d").to_string()
}

pub fn now_ist_hhmm() -> String {
    let ist = Utc::now() + Duration::seconds(IST_OFFSET_SECS);
    ist.format("%H:%M").to_string()
}

pub fn to_ist_date_str(utc_rfc3339: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(utc_rfc3339) {
        let ist = dt.with_timezone(&Utc) + Duration::seconds(IST_OFFSET_SECS);
        return ist.format("%Y-%m-%d").to_string();
    }
    utc_rfc3339.chars().take(10).collect()
}

/// Format YYYY-MM-DD as DD-MM-YYYY for Indian display.
pub fn format_dd_mm_yyyy(iso_date: &str) -> String {
    if let Ok(d) = NaiveDate::parse_from_str(iso_date, "%Y-%m-%d") {
        d.format("%d-%m-%Y").to_string()
    } else {
        iso_date.to_string()
    }
}

/// Compute Indian April–March financial year label, e.g. 2026-12-19 -> "2026-27".
pub fn financial_year_for_date(date: NaiveDate) -> String {
    let year = date.year();
    let start_year = if date.month() >= 4 { year } else { year - 1 };
    let end_short = (start_year + 1) % 100;
    format!("{start_year}-{end_short:02}")
}

pub fn financial_year_from_iso(iso_date: &str) -> String {
    NaiveDate::parse_from_str(iso_date, "%Y-%m-%d")
        .map(financial_year_for_date)
        .unwrap_or_else(|_| financial_year_for_date(today_ist()))
}

pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()
}

pub fn add_minutes_hhmm(start: &str, minutes: i64) -> Option<String> {
    let t = parse_hhmm(start)?;
    let total = t.hour_from_midnight() * 60 + t.minute_from_hour() + minutes;
    if !(0..=1440).contains(&total) {
        return None;
    }
    if total == 1440 {
        return Some("24:00".to_string());
    }
    Some(format!("{:02}:{:02}", total / 60, total % 60))
}

trait TimeParts {
    fn hour_from_midnight(&self) -> i64;
    fn minute_from_hour(&self) -> i64;
}

impl TimeParts for NaiveTime {
    fn hour_from_midnight(&self) -> i64 {
        use chrono::Timelike;
        self.hour() as i64
    }
    fn minute_from_hour(&self) -> i64 {
        use chrono::Timelike;
        self.minute() as i64
    }
}

pub fn day_of_week_mon0(iso_date: &str) -> Option<i64> {
    let d = NaiveDate::parse_from_str(iso_date, "%Y-%m-%d").ok()?;
    Some(d.weekday().num_days_from_monday() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_financial_year() {
        let d1 = NaiveDate::from_ymd_opt(2026, 3, 31).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 4, 1).unwrap();
        let d3 = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        assert_eq!(financial_year_for_date(d1), "2025-26");
        assert_eq!(financial_year_for_date(d2), "2026-27");
        assert_eq!(financial_year_for_date(d3), "2026-27");
    }
}
