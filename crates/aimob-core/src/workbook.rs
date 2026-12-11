//! Spreadsheet workbook read for sample import: the same sheet/cell structure for every format.
//!
//! XLSX is read through `calamine` and the binary `.xls` (BIFF8) by the reader of this crate.
//! Both deliver [`Workbook`] with one date rule, so sheet choice, mapping, validation and
//! decisions stay unique in the core.
//!
//! The `.xls` stays out of `calamine` on purpose. For BIFF8, calamine reads every sheet at
//! open and copies a shared string into each cell that points at it, so a small file can ask
//! for gigabytes before any budget here sees a cell; and it does not expose the number formats,
//! so the date rule of `workbook/dates.rs` could not be applied. The BIFF8 reader charges each cell to the
//! text budget as it reads and decides dates by that rule.
use serde::{Deserialize, Serialize};

mod dates;
mod xls;
mod xlsx;

/// Largest accepted workbook file, the same bound as the CSV import.
pub const MAX_WORKBOOK_BYTES: usize = 8 * 1024 * 1024;
/// Workbook-wide bounds: a small file can reference one long shared string from many cells.
const MAX_CELLS: usize = 2_000_000;
const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;

/// Leading bytes of an OLE2 compound file, the container of the `.xls`.
const OLE2_SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// Leading bytes of a ZIP local file header, the container of the `.xlsx`.
const ZIP_SIGNATURE: [u8; 4] = *b"PK\x03\x04";

/// Sheets in file order, each as a dense grid of text cells.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
}

/// One sheet: rows from the first row of the sheet, cells from column A.
///
/// Empty cells are empty strings; numbers use the shortest decimal text that round-trips, in
/// pt-BR form (comma as decimal separator), and dates are `AAAA-MM-DD`.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

/// Reads an XLSX or a binary Excel 97–2003 (BIFF8) workbook without modifying it; the
/// container, not the file name, tells which.
///
/// Protected, corrupted, pre-BIFF8 and other files are refused with the cause.
pub fn read_workbook(bytes: &[u8]) -> crate::Result<Workbook> {
    if bytes.starts_with(&ZIP_SIGNATURE) {
        xlsx::read(bytes)
    } else if bytes.starts_with(&OLE2_SIGNATURE) {
        xls::read(bytes)
    } else {
        Err(crate::CoreError::invalid(
            "Formato não suportado: a planilha precisa ser XLSX ou Excel 97–2003 (.xls).",
        ))
    }
}

#[cfg(test)]
mod tests;
