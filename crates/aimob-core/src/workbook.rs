//! Spreadsheet workbook read for sample import: the same sheet/cell structure for every format.
//!
//! The web reads XLSX with `exceljs`; the binary `.xls` (BIFF8) is read here. Both deliver
//! [`Workbook`], so sheet choice, mapping, validation and decisions stay unique in the core.
use serde::{Deserialize, Serialize};

mod xls;

/// Largest accepted workbook file, the same bound as the CSV import.
pub const MAX_WORKBOOK_BYTES: usize = 8 * 1024 * 1024;

/// Sheets in file order, each as a dense grid of text cells.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
}

/// One sheet: rows from the first row of the sheet, cells from column A.
///
/// Empty cells are empty strings; numbers use the shortest decimal text that round-trips, in
/// pt-BR form (comma as decimal separator), and dates are `AAAA-MM-DD`, the same semantics as
/// the XLSX read in the web.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

/// Reads a binary Excel 97–2003 workbook (BIFF8) without modifying it.
///
/// Protected, corrupted or pre-BIFF8 files are refused with the cause.
pub fn read_xls(bytes: &[u8]) -> crate::Result<Workbook> {
    xls::read(bytes)
}
