//! Cell styles (XF) and number formats (FORMAT) of a BIFF8 workbook, as far as dates are
//! concerned; the date rule itself is the one of every workbook format.
use super::super::dates::{is_date_code, serial_date_text};
use std::collections::BTreeMap;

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
        if !self.is_date(format) {
            return None;
        }
        serial_date_text(serial, self.date1904)
    }

    fn is_date(&self, format: u16) -> bool {
        // The built-in date and time formats carry no FORMAT record.
        self.codes.get(&format).copied().unwrap_or(matches!(format, 14..=22 | 45..=47))
    }
}
