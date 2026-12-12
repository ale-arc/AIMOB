//! Instants and civil dates of the domain, as the text it stores.
//!
//! The domain keeps dates as strings in SQLite, in sealed JSON and on the IPC wire, so their shape
//! is a contract. That shape is written here by hand, and the `time` crate only does the calendar
//! arithmetic. The shapes are the ones chrono 0.4 wrote before it left the project (#788):
//! - instant: RFC 3339 in UTC, offset `+00:00`, with 0, 3, 6 or 9 fraction digits, the fewest
//!   that hold the nanoseconds exactly;
//! - civil date: `AAAA-MM-DD`; a year outside `0..=9999` carries its sign and at least 4 digits.

use std::fmt;
use time::{Date, Month, OffsetDateTime, Time, UtcOffset};

/// Years a civil date accepted before #788 (the range of chrono 0.4's `NaiveDate`).
const MIN_YEAR: i32 = -262_143;
const MAX_YEAR: i32 = 262_142;

/// The current instant as RFC 3339 text.
pub fn now_rfc3339() -> String {
    rfc3339(OffsetDateTime::now_utc())
}

/// The current instant as `AAAAMMDD-HHMMSS` in UTC, for file names.
pub fn now_file_stamp() -> String {
    file_stamp(OffsetDateTime::now_utc())
}

pub(crate) fn rfc3339(instant: OffsetDateTime) -> String {
    let instant = instant.to_offset(UtcOffset::UTC);
    let (hour, minute, second, nano) = instant.to_hms_nano();
    let date = CivilDate::from_instant(instant);
    let fraction = match nano {
        0 => String::new(),
        _ if nano % 1_000_000 == 0 => format!(".{:03}", nano / 1_000_000),
        _ if nano % 1_000 == 0 => format!(".{:06}", nano / 1_000),
        _ => format!(".{nano:09}"),
    };
    format!("{date}T{hour:02}:{minute:02}:{second:02}{fraction}+00:00")
}

pub(crate) fn file_stamp(instant: OffsetDateTime) -> String {
    let instant = instant.to_offset(UtcOffset::UTC);
    let date = CivilDate::from_instant(instant);
    let (hour, minute, second) = instant.to_hms();
    format!(
        "{}{:02}{:02}-{hour:02}{minute:02}{second:02}",
        Year(date.year),
        u8::from(date.month),
        date.day
    )
}

/// The instant of a stamp written by [`file_stamp`]; `None` for any other text, even close to it.
pub(crate) fn parse_file_stamp(text: &str) -> Option<OffsetDateTime> {
    let (date, time) = text.split_once('-')?;
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if date.len() != 8 || time.len() != 6 || !all_digits(date) || !all_digits(time) {
        return None;
    }
    let two_digits = |part: &str| part.parse::<u8>().ok();
    let month = Month::try_from(two_digits(&date[4..6])?).ok()?;
    let date = Date::from_calendar_date(date[..4].parse().ok()?, month, two_digits(&date[6..])?);
    let time =
        Time::from_hms(two_digits(&time[..2])?, two_digits(&time[2..4])?, two_digits(&time[4..])?);
    Some(date.ok()?.with_time(time.ok()?).assume_utc())
}

/// A day of the proleptic Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDate {
    year: i32,
    month: Month,
    day: u8,
}

impl CivilDate {
    /// The date of a year, month (1 to 12) and day, when it exists.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        let month = Month::try_from(month).ok()?;
        ((MIN_YEAR..=MAX_YEAR).contains(&year) && (1..=month.length(year)).contains(&day))
            .then_some(Self { year, month, day })
    }

    /// Reads `AAAA-MM-DD` as leniently as the domain always did: blanks before each number, a
    /// month or day of one digit, and a signed year of any length are accepted. Compare
    /// [`Self::to_string`] with the input to demand the canonical shape.
    pub fn parse(text: &str) -> Option<Self> {
        let (year, rest) = signed_year(text.trim_start())?;
        let (month, rest) = digits(rest.strip_prefix('-')?.trim_start(), 2)?;
        let (day, rest) = digits(rest.strip_prefix('-')?.trim_start(), 2)?;
        if !rest.is_empty() {
            return None;
        }
        Self::new(i32::try_from(year).ok()?, u8::try_from(month).ok()?, u8::try_from(day).ok()?)
    }

    /// The UTC day of a Unix time in milliseconds; `None` outside the years -9999 to 9999.
    pub fn from_unix_millis(milliseconds: i64) -> Option<Self> {
        let instant = OffsetDateTime::from_unix_timestamp(milliseconds.div_euclid(1_000)).ok()?;
        Some(Self::from_instant(instant))
    }

    pub fn year(self) -> i32 {
        self.year
    }

    fn from_instant(instant: OffsetDateTime) -> Self {
        let (year, month, day) = instant.to_calendar_date();
        Self { year, month, day }
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{:02}-{:02}", Year(self.year), u8::from(self.month), self.day)
    }
}

/// A year with 4 digits, or with its sign and at least 4 digits outside `0..=9999`.
struct Year(i32);

impl fmt::Display for Year {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if (0..=9_999).contains(&self.0) {
            write!(formatter, "{:04}", self.0)
        } else {
            write!(formatter, "{:+05}", self.0)
        }
    }
}

/// A year with an explicit sign and any number of digits, or 1 to 4 digits without one.
fn signed_year(text: &str) -> Option<(i64, &str)> {
    if let Some(rest) = text.strip_prefix('-') {
        digits(rest, usize::MAX).map(|(value, rest)| (-value, rest))
    } else if let Some(rest) = text.strip_prefix('+') {
        digits(rest, usize::MAX)
    } else {
        digits(text, 4)
    }
}

/// 1 to `max` leading ASCII digits and what follows them; `None` without a digit or on overflow.
fn digits(text: &str, max: usize) -> Option<(i64, &str)> {
    let length = text.bytes().take(max).take_while(u8::is_ascii_digit).count();
    if length == 0 {
        return None;
    }
    let value = text.bytes().take(length).try_fold(0_i64, |value, digit| {
        value.checked_mul(10)?.checked_add(i64::from(digit - b'0'))
    })?;
    Some((value, &text[length..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instant(unix_seconds: i64, nano: u32) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(unix_seconds).unwrap().replace_nanosecond(nano).unwrap()
    }

    /// 2026-12-10T13:45:07Z.
    const SECONDS: i64 = 1_796_910_307;

    #[test]
    fn rfc3339_keeps_the_shape_chrono_wrote() {
        let cases = [
            (0, "2026-12-10T13:45:07+00:00"),
            (120_000_000, "2026-12-10T13:45:07.120+00:00"),
            (1_000_000, "2026-12-10T13:45:07.001+00:00"),
            (123_456_000, "2026-12-10T13:45:07.123456+00:00"),
            (1_000, "2026-12-10T13:45:07.000001+00:00"),
            (123_456_700, "2026-12-10T13:45:07.123456700+00:00"),
            (1, "2026-12-10T13:45:07.000000001+00:00"),
        ];
        for (nano, expected) in cases {
            assert_eq!(rfc3339(instant(SECONDS, nano)), expected);
        }
    }

    #[test]
    fn rfc3339_writes_utc_whatever_the_offset() {
        let local = instant(SECONDS, 0).to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap());
        assert_eq!(rfc3339(local), "2026-12-10T13:45:07+00:00");
    }

    #[test]
    fn now_rfc3339_reads_back_as_an_instant_of_today() {
        let now = now_rfc3339();
        assert!(now.ends_with("+00:00"), "{now}");
        assert!(CivilDate::parse(&now[..10]).is_some(), "{now}");
    }

    #[test]
    fn file_stamp_keeps_the_shape_chrono_wrote() {
        assert_eq!(file_stamp(instant(SECONDS, 999_999_999)), "20261210-134507");
        assert_eq!(file_stamp(instant(0, 0)), "19700101-000000");
        assert_eq!(now_file_stamp().len(), "AAAAMMDD-HHMMSS".len());
    }

    #[test]
    fn file_stamp_reads_back_only_in_its_own_shape() {
        assert_eq!(parse_file_stamp("20261210-134507"), Some(instant(SECONDS, 0)));
        for text in [
            "",
            "20261210",
            "20261210134507",
            "20261210-1345",
            "20261210-134507 ",
            "20261310-134507",
            "20260230-134507",
            "20261210-244507",
            "+2026121-134507",
            "20261210-13450７",
            "20261210-134507-1",
        ] {
            assert_eq!(parse_file_stamp(text), None, "{text:?}");
        }
    }

    #[test]
    fn civil_date_writes_four_digit_and_signed_years() {
        let text = |year, month, day| CivilDate::new(year, month, day).unwrap().to_string();
        assert_eq!(text(2026, 2, 3), "2026-02-03");
        assert_eq!(text(7, 12, 31), "0007-12-31");
        assert_eq!(text(0, 1, 1), "0000-01-01");
        assert_eq!(text(-1, 1, 1), "-0001-01-01");
        assert_eq!(text(10_000, 1, 1), "+10000-01-01");
    }

    #[test]
    fn civil_date_exists_only_in_the_calendar_and_in_range() {
        assert!(CivilDate::new(2024, 2, 29).is_some());
        assert!(CivilDate::new(2023, 2, 29).is_none());
        assert!(CivilDate::new(1900, 2, 29).is_none());
        assert!(CivilDate::new(2000, 2, 29).is_some());
        assert!(CivilDate::new(2026, 0, 1).is_none());
        assert!(CivilDate::new(2026, 13, 1).is_none());
        assert!(CivilDate::new(2026, 4, 31).is_none());
        assert!(CivilDate::new(2026, 4, 0).is_none());
        assert!(CivilDate::new(MAX_YEAR, 12, 31).is_some());
        assert!(CivilDate::new(MAX_YEAR + 1, 1, 1).is_none());
        assert!(CivilDate::new(MIN_YEAR, 1, 1).is_some());
        assert!(CivilDate::new(MIN_YEAR - 1, 12, 31).is_none());
    }

    #[test]
    fn parse_accepts_what_the_domain_always_accepted() {
        let parsed = |text| CivilDate::parse(text).map(|date| date.to_string());
        for (text, expected) in [
            ("2026-12-10", "2026-12-10"),
            ("2026-1-5", "2026-01-05"),
            (" 2026- 01-\t05", "2026-01-05"),
            ("26-01-05", "0026-01-05"),
            ("+2026-01-05", "2026-01-05"),
            ("+0000000002026-01-05", "2026-01-05"),
            ("-0044-03-15", "-0044-03-15"),
            ("+10000-01-01", "+10000-01-01"),
            ("2024-02-29", "2024-02-29"),
        ] {
            assert_eq!(parsed(text).as_deref(), Some(expected), "{text:?}");
        }
    }

    #[test]
    fn parse_refuses_what_the_domain_always_refused() {
        for text in [
            "",
            "2026",
            "2026-01",
            "2026-01-",
            "2026-01-05 ",
            "2026-01-05T00:00:00",
            "20261-01-05",
            "2026-001-05",
            "2026-01-005",
            "2026/01/05",
            "2026-13-01",
            "2023-02-29",
            "2026-00-10",
            "2026-01-00",
            "+-2026-01-05",
            "+2147483648-01-01",
            "+99999999999999999999-01-01",
            "+262143-01-01",
            "-262144-12-31",
            "２０２６-01-05",
        ] {
            assert_eq!(CivilDate::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn from_unix_millis_takes_the_utc_day() {
        let day = |milliseconds| CivilDate::from_unix_millis(milliseconds).map(|d| d.to_string());
        assert_eq!(day(0).as_deref(), Some("1970-01-01"));
        assert_eq!(day(86_399_999).as_deref(), Some("1970-01-01"));
        assert_eq!(day(-1).as_deref(), Some("1969-12-31"));
        assert_eq!(day(-2_209_161_600_000).as_deref(), Some("1899-12-30"));
        assert_eq!(day(253_402_300_799_999).as_deref(), Some("9999-12-31"));
        assert_eq!(day(253_402_300_800_000), None);
        assert_eq!(day(i64::MAX), None);
    }
}
