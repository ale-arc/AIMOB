//! XLSX reader through `calamine`: values, the result stored for each formula, merged cells and
//! hyperlinks. The date decision is the core's ([`super::dates`]), not the library's.
use super::dates::{is_date_code, serial_date_text};
use super::{MAX_CELLS, MAX_TEXT_BYTES, MAX_WORKBOOK_BYTES, Sheet, Workbook};
use crate::{CoreError, Result};
use calamine::{Data, Dimensions, Reader, StyleRange, Xlsx};
use std::collections::BTreeMap;
use std::io::Cursor;

fn refused(cause: impl std::fmt::Display) -> CoreError {
    CoreError::invalid(format!("Arquivo XLSX recusado: {cause}"))
}

fn unreadable(error: impl std::fmt::Display) -> CoreError {
    refused(format!("o arquivo não é um XLSX legível ({error})."))
}

fn too_large() -> CoreError {
    refused("o conteúdo excede o limite de células da importação.")
}

pub(super) fn read(bytes: &[u8]) -> Result<Workbook> {
    if bytes.len() > MAX_WORKBOOK_BYTES {
        return Err(refused("o arquivo excede 8 MiB."));
    }
    let mut file = Xlsx::new(Cursor::new(bytes)).map_err(unreadable)?;
    let date1904 = file.has_1904_epoch();
    let mut budget = Budget::default();
    let sheets = file
        .sheet_names()
        .into_iter()
        .map(|name| {
            let rows = sheet(&mut file, &name, date1904, &mut budget)?;
            Ok(Sheet { name, rows })
        })
        .collect::<Result<Vec<_>>>()?;
    if sheets.is_empty() {
        return Err(CoreError::invalid("Planilha vazia."));
    }
    Ok(Workbook { sheets })
}

/// Cells and text produced so far, across every sheet of the workbook.
#[derive(Default)]
struct Budget {
    cells: usize,
    text_bytes: usize,
}

impl Budget {
    fn grid(&mut self, rows: usize, columns: usize) -> Result<()> {
        self.cells = rows
            .checked_mul(columns)
            .and_then(|cells| self.cells.checked_add(cells))
            .filter(|cells| *cells <= MAX_CELLS)
            .ok_or_else(too_large)?;
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<()> {
        self.text_bytes += text.len();
        if self.text_bytes > MAX_TEXT_BYTES { Err(too_large()) } else { Ok(()) }
    }
}

/// A sheet as a dense grid from A1; a merged cell repeats the content of its first cell.
fn sheet(
    file: &mut Xlsx<Cursor<&[u8]>>,
    name: &str,
    date1904: bool,
    budget: &mut Budget,
) -> Result<Vec<Vec<String>>> {
    let values = file.worksheet_range(name).map_err(unreadable)?;
    // The styles part is optional: without it every number is just a number.
    let styles = file.worksheet_style(name).unwrap_or_default();
    let merges = file.merge_cells_by_sheet_name(name).map_err(unreadable)?;
    let links = file.hyperlinks_by_sheet_name(name).map_err(unreadable)?;

    let mut end = values.end().map(|(row, column)| (row as usize + 1, column as usize + 1));
    for merge in &merges {
        let (rows, columns) = end.unwrap_or_default();
        end = Some((rows.max(merge.end.0 as usize + 1), columns.max(merge.end.1 as usize + 1)));
    }
    let (rows, columns) = end.unwrap_or_default();
    budget.grid(rows, columns)?;

    let origin = |row: usize, column: usize| -> (u32, u32) {
        merges
            .iter()
            .find(|merge| contains(merge, row, column))
            .map_or((row as u32, column as u32), |merge| merge.start)
    };
    let urls = link_targets(&links, rows, columns);
    let mut grid = vec![vec![String::new(); columns]; rows];
    for (row, cells) in grid.iter_mut().enumerate() {
        for (column, text) in cells.iter_mut().enumerate() {
            let at = origin(row, column);
            let Some(value) = values.get_value(at) else { continue };
            let content = cell_text(value, number_format(&styles, at), date1904)?;
            let url = urls.get(&(row, column)).map(String::as_str);
            *text = with_link(content, value, url).trim().to_owned();
            budget.text(text)?;
        }
    }
    Ok(grid)
}

fn contains(region: &Dimensions, row: usize, column: usize) -> bool {
    let (row, column) = (row as u32, column as u32);
    (region.start.0..=region.end.0).contains(&row)
        && (region.start.1..=region.end.1).contains(&column)
}

/// External URL of each linked cell inside the grid.
fn link_targets(
    links: &[calamine::Hyperlink],
    rows: usize,
    columns: usize,
) -> BTreeMap<(usize, usize), String> {
    let mut urls = BTreeMap::new();
    for link in links {
        let Some(target) = &link.target else { continue };
        let (start, end) = (link.range.start, link.range.end);
        for row in start.0 as usize..(end.0 as usize + 1).min(rows) {
            for column in start.1 as usize..(end.1 as usize + 1).min(columns) {
                urls.insert((row, column), target.clone());
            }
        }
    }
    urls
}

fn number_format(styles: &StyleRange, at: (u32, u32)) -> Option<&str> {
    styles.get(at)?.number_format.as_ref().map(|format| format.format_code.as_str())
}

/// Text of a cell with the semantics of the `.xls` reader: number in pt-BR decimal, date as
/// `AAAA-MM-DD` only when its format shows a date, and the error as Excel writes it.
fn cell_text(value: &Data, format: Option<&str>, date1904: bool) -> Result<String> {
    let number = |serial: f64| -> Result<String> {
        format
            .filter(|code| is_date_code(code))
            .and_then(|_| serial_date_text(serial, date1904))
            .map_or_else(|| number_text(serial), Ok)
    };
    Ok(match value {
        Data::Empty => String::new(),
        Data::String(text) | Data::DurationIso(text) => text.clone(),
        Data::Int(integer) => number(*integer as f64)?,
        Data::Float(float) => number(*float)?,
        Data::DateTime(date) => number(date.as_f64())?,
        Data::DateTimeIso(iso) => iso.get(..10).unwrap_or(iso).to_owned(),
        Data::Bool(flag) => flag.to_string(),
        Data::Error(error) => error.to_string(),
    })
}

fn number_text(value: f64) -> Result<String> {
    crate::pt_br_decimal::write(value).ok_or_else(|| refused("número fora do intervalo aceito."))
}

/// A linked text keeps the URL after it; number, date and empty cells keep only their content,
/// so the column stays theirs.
fn with_link(content: String, value: &Data, url: Option<&str>) -> String {
    let numeric =
        matches!(value, Data::Int(_) | Data::Float(_) | Data::DateTime(_) | Data::DateTimeIso(_));
    match url {
        Some(url) if !numeric && !content.is_empty() && content != url => {
            format!("{content} ({url})")
        }
        _ => content,
    }
}
