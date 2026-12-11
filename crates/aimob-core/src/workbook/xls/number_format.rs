//! Tells which numeric cells are dates and writes them as the XLSX read in the web does.
//!
//! Excel stores a date as a serial number; only the number format of the cell style (XF) says it
//! is one.
use crate::calendar::CivilDate;
use std::collections::BTreeMap;

const DAY_MILLISECONDS: f64 = 86_400_000.0;
/// Serial number of 1970-01-01 in the 1900 date system.
const UNIX_EPOCH_SERIAL: f64 = 25_569.0;
/// Days between the 1900 and the 1904 date systems.
const SYSTEM_1904_OFFSET: f64 = 1_462.0;
const LAST_YEAR: i32 = 9_999;

/// Cell styles of the workbook, as far as dates are concerned.
#[derive(Default)]
pub(super) struct NumberFormats {
    /// The workbook counts days from 1904 (DATEMODE record).
    pub(super) date1904: bool,
    /// Number format of each XF record, in file order: cells point at it by position.
    styles: Vec<u16>,
    /// Whether each FORMAT record shows a date; it takes precedence over the built-in meaning
    /// of its id.
    codes: BTreeMap<u16, bool>,
}

impl NumberFormats {
    pub(super) fn add_style(&mut self, format: u16) {
        self.styles.push(format);
    }

    pub(super) fn add_code(&mut self, format: u16, code: &str) {
        self.codes.insert(format, is_date_code(code));
    }

    /// `AAAA-MM-DD` of a number shown as a date; `None` when the cell is just a number.
    pub(super) fn date_text(&self, style: u16, serial: f64) -> Option<String> {
        let format = *self.styles.get(usize::from(style))?;
        if !self.is_date(format) || !serial.is_finite() || serial < 0.0 {
            return None;
        }
        let epoch = UNIX_EPOCH_SERIAL - if self.date1904 { SYSTEM_1904_OFFSET } else { 0.0 };
        let milliseconds = ((serial - epoch) * DAY_MILLISECONDS).round();
        let date = CivilDate::from_unix_millis(milliseconds as i64)?;
        (date.year() <= LAST_YEAR).then(|| date.to_string())
    }

    fn is_date(&self, format: u16) -> bool {
        // The built-in date and time formats carry no FORMAT record.
        self.codes.get(&format).copied().unwrap_or(matches!(format, 14..=22 | 45..=47))
    }
}

/// A format code shows a date or time when a date letter is left after removing literal text:
/// quoted strings, bracketed colors and locales, and the characters escaped by `\`, `_` or `*`.
fn is_date_code(code: &str) -> bool {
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
