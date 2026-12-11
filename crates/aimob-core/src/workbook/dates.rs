//! When a numeric cell is a date, and how it is written: one rule for every workbook format.
//!
//! Excel stores a date as a serial number; only the number format of the cell says it is one.
use crate::calendar::CivilDate;

const DAY_MILLISECONDS: f64 = 86_400_000.0;
/// Serial number of 1970-01-01 in the 1900 date system.
const UNIX_EPOCH_SERIAL: f64 = 25_569.0;
/// Days between the 1900 and the 1904 date systems.
const SYSTEM_1904_OFFSET: f64 = 1_462.0;
const LAST_YEAR: i32 = 9_999;

/// `AAAA-MM-DD` of a serial number inside Excel's date range; `None` outside it, where the
/// cell keeps its number.
pub(super) fn serial_date_text(serial: f64, date1904: bool) -> Option<String> {
    if !serial.is_finite() || serial < 0.0 {
        return None;
    }
    let epoch = UNIX_EPOCH_SERIAL - if date1904 { SYSTEM_1904_OFFSET } else { 0.0 };
    let milliseconds = ((serial - epoch) * DAY_MILLISECONDS).round();
    let date = CivilDate::from_unix_millis(milliseconds as i64)?;
    (date.year() <= LAST_YEAR).then(|| date.to_string())
}

/// A format code shows a date or time when a date letter is left after removing literal text:
/// quoted strings, bracketed colors and locales, and the characters escaped by `\`, `_` or `*`.
pub(super) fn is_date_code(code: &str) -> bool {
    let mut chars = code.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                chars.find(|&next| next == '"');
            }
            '[' => {
                chars.find(|&next| next == ']');
            }
            '\\' | '_' | '*' => {
                chars.next();
            }
            _ if "ymdhs".contains(ch.to_ascii_lowercase()) => return true,
            _ => {}
        }
    }
    false
}
