//! XLSX reader through `calamine`: values, the result stored for each formula, merged cells and
//! hyperlinks. The date decision is the core's ([`super::dates`]), not the library's.
//!
//! Every bound is enforced before the memory it protects is spent: the declared size of the
//! package before any part is inflated, cells and text while the sheet streams, the grid before
//! it is allocated, and each merged region or link cell as it is written.
use super::dates::{is_date_code, serial_date_text};
use super::{MAX_CELLS, MAX_TEXT_BYTES, MAX_WORKBOOK_BYTES, Sheet, Workbook};
use crate::{CoreError, Result};
use calamine::{DataRef, Dimensions, Reader, Style, Xlsx};
use std::collections::BTreeMap;
use std::io::Cursor;

/// Inflated size of every part of the package together. The archive reader refuses to inflate
/// a part beyond the size it declares, so this bound holds for what is actually read.
const MAX_INFLATED_BYTES: u64 = 256 * 1024 * 1024;
/// Merged regions and hyperlinks of one sheet, each.
const MAX_REGIONS: usize = 10_000;
/// Longest hyperlink target kept; Excel itself stops at 2,079 characters.
const MAX_URL_BYTES: usize = 8 * 1024;

fn refused(cause: impl std::fmt::Display) -> CoreError {
    CoreError::invalid(format!("Arquivo XLSX recusado: {cause}"))
}

fn unreadable(error: impl std::fmt::Display) -> CoreError {
    refused(format!("o arquivo não é um XLSX legível ({error})."))
}

fn too_large() -> CoreError {
    refused("o conteúdo excede o limite de células da importação.")
}

fn too_many_regions() -> CoreError {
    refused("a aba tem células mescladas ou links demais.")
}

pub(super) fn read(bytes: &[u8]) -> Result<Workbook> {
    if bytes.len() > MAX_WORKBOOK_BYTES {
        return Err(refused("o arquivo excede 8 MiB."));
    }
    check_inflated_size(bytes)?;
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

/// Sums the sizes the central directory declares, so a small archive cannot inflate into
/// gigabytes of XML.
fn check_inflated_size(bytes: &[u8]) -> Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(unreadable)?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let size = archive.by_index_raw(index).map_err(unreadable)?.size();
        total = total.saturating_add(size);
        if total > MAX_INFLATED_BYTES {
            return Err(too_large());
        }
    }
    Ok(())
}

/// Cells, text and per-cell writes spent so far, across every sheet of the workbook.
#[derive(Default)]
struct Budget {
    cells: usize,
    text_bytes: usize,
    writes: usize,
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

    fn text(&mut self, bytes: usize) -> Result<()> {
        self.text_bytes = self.text_bytes.saturating_add(bytes);
        if self.text_bytes > MAX_TEXT_BYTES { Err(too_large()) } else { Ok(()) }
    }

    /// One cell written by a merged region or a link; bounds regions that overlap or repeat.
    fn write(&mut self) -> Result<()> {
        self.writes += 1;
        if self.writes > MAX_CELLS { Err(too_large()) } else { Ok(()) }
    }
}

/// Text of a cell and whether it holds a number, which keeps a link's URL out of it.
#[derive(Clone, Default)]
struct Content {
    text: String,
    numeric: bool,
}

/// A sheet as a dense grid from A1; a merged cell repeats the content of its first cell.
fn sheet(
    file: &mut Xlsx<Cursor<&[u8]>>,
    name: &str,
    date1904: bool,
    budget: &mut Budget,
) -> Result<Vec<Vec<String>>> {
    let merges = file.merge_cells_by_sheet_name(name).map_err(unreadable)?;
    if merges.len() > MAX_REGIONS {
        return Err(too_many_regions());
    }
    let links = links(file, name, budget)?;
    let cells = stream_cells(file, name, date1904, budget)?;

    let mut rows = 0;
    let mut columns = 0;
    for &(row, column) in cells.keys() {
        rows = rows.max(row as usize + 1);
        columns = columns.max(column as usize + 1);
    }
    for merge in &merges {
        rows = rows.max(merge.end.0 as usize + 1);
        columns = columns.max(merge.end.1 as usize + 1);
    }
    budget.grid(rows, columns)?;

    let mut grid = vec![vec![Content::default(); columns]; rows];
    for ((row, column), content) in cells {
        grid[row as usize][column as usize] = content;
    }
    for merge in &merges {
        let start = (merge.start.0 as usize, merge.start.1 as usize);
        let origin = grid[start.0][start.1].clone();
        for (row, column) in cells_of(merge, rows, columns) {
            if (row, column) != start {
                budget.write()?;
                budget.text(origin.text.len())?;
                grid[row][column] = origin.clone();
            }
        }
    }
    let targets = link_index(&links, rows, columns, budget)?;
    grid.into_iter()
        .enumerate()
        .map(|(row, cells)| {
            cells
                .into_iter()
                .enumerate()
                .map(|(column, content)| {
                    let url = targets[row * columns + column]
                        .map(|index| links[index as usize].1.as_str());
                    let before = content.text.len();
                    let text = with_link(content, url);
                    // The URL copied into each linked cell is text produced like any other.
                    budget.text(text.len() - before)?;
                    Ok(text.trim().to_owned())
                })
                .collect()
        })
        .collect()
}

/// External links of the sheet: the region each covers and its URL, charged to the text budget.
fn links(
    file: &mut Xlsx<Cursor<&[u8]>>,
    name: &str,
    budget: &mut Budget,
) -> Result<Vec<(Dimensions, String)>> {
    let links = file.hyperlinks_by_sheet_name(name).map_err(unreadable)?;
    if links.len() > MAX_REGIONS {
        return Err(too_many_regions());
    }
    let mut out = Vec::new();
    for link in links {
        let Some(target) = link.target else { continue };
        if target.len() > MAX_URL_BYTES {
            return Err(refused("um link excede o tamanho aceito."));
        }
        budget.text(target.len())?;
        out.push((link.range, target));
    }
    Ok(out)
}

/// Cells with content, read one at a time with the cell and text budgets checked as they come.
fn stream_cells(
    file: &mut Xlsx<Cursor<&[u8]>>,
    name: &str,
    date1904: bool,
    budget: &mut Budget,
) -> Result<BTreeMap<(u32, u32), Content>> {
    let mut reader = file.worksheet_cells_reader(name).map_err(unreadable)?;
    let mut cells = BTreeMap::new();
    while let Some((cell, style)) = reader.next_cell_with_style_id().map_err(unreadable)? {
        let value = cell.get_value();
        if matches!(value, DataRef::Empty) {
            continue;
        }
        if cells.len() >= MAX_CELLS {
            return Err(too_large());
        }
        let content = cell_content(value, number_format(reader.styles(), style), date1904)?;
        budget.text(content.text.len())?;
        cells.insert(cell.get_position(), content);
    }
    Ok(cells)
}

/// For each grid cell, in row-major order, the position in `links` of the last link over it.
fn link_index(
    links: &[(Dimensions, String)],
    rows: usize,
    columns: usize,
    budget: &mut Budget,
) -> Result<Vec<Option<u32>>> {
    let mut targets = vec![None; rows * columns];
    for (index, (range, _)) in links.iter().enumerate() {
        for (row, column) in cells_of(range, rows, columns) {
            budget.write()?;
            targets[row * columns + column] = Some(index as u32);
        }
    }
    Ok(targets)
}

/// Positions of a region that fall inside the grid.
fn cells_of(
    region: &Dimensions,
    rows: usize,
    columns: usize,
) -> impl Iterator<Item = (usize, usize)> {
    let row_range = region.start.0 as usize..(region.end.0 as usize + 1).min(rows);
    let column_range = region.start.1 as usize..(region.end.1 as usize + 1).min(columns);
    row_range.flat_map(move |row| column_range.clone().map(move |column| (row, column)))
}

fn number_format(styles: &[Style], style: usize) -> Option<&str> {
    styles.get(style)?.number_format.as_ref().map(|format| format.format_code.as_str())
}

/// Text of a cell with the semantics of the `.xls` reader: number in pt-BR decimal, date as
/// `AAAA-MM-DD` only when its format shows a date, and the error as Excel writes it.
fn cell_content(value: &DataRef<'_>, format: Option<&str>, date1904: bool) -> Result<Content> {
    let number = |serial: f64| -> Result<Content> {
        let text = format
            .filter(|code| is_date_code(code))
            .and_then(|_| serial_date_text(serial, date1904))
            .map_or_else(|| number_text(serial), Ok)?;
        Ok(Content { text, numeric: true })
    };
    let text = |text: String| Ok(Content { text, numeric: false });
    match value {
        DataRef::Empty => text(String::new()),
        DataRef::String(value) | DataRef::DurationIso(value) => text(value.clone()),
        DataRef::SharedString(value) => text((*value).to_owned()),
        DataRef::Int(integer) => number(*integer as f64),
        DataRef::Float(float) => number(*float),
        DataRef::DateTime(date) => number(date.as_f64()),
        DataRef::DateTimeIso(iso) => {
            Ok(Content { text: iso.get(..10).unwrap_or(iso).to_owned(), numeric: true })
        }
        DataRef::Bool(flag) => text(flag.to_string()),
        DataRef::Error(error) => text(error.to_string()),
    }
}

fn number_text(value: f64) -> Result<String> {
    crate::pt_br_decimal::write(value).ok_or_else(|| refused("número fora do intervalo aceito."))
}

/// A linked text keeps the URL after it; number, date and empty cells keep only their content,
/// so the column stays theirs.
fn with_link(content: Content, url: Option<&str>) -> String {
    match url {
        Some(url) if !content.numeric && !content.text.is_empty() && content.text != url => {
            format!("{} ({url})", content.text)
        }
        _ => content.text,
    }
}
