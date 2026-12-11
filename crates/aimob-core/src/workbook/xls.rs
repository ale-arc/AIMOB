//! Minimal BIFF8 reader: OLE2 container through `cfb`, then the records that carry cell values.
//!
//! Only values are read: no formulas, charts or macros. Of the formatting, only what tells a
//! date from a number.
use super::{MAX_WORKBOOK_BYTES, Sheet, Workbook};
use crate::{CoreError, Result};
use number_format::NumberFormats;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

mod number_format;

const BOF: u16 = 0x0809;
const EOF: u16 = 0x000A;
const FILEPASS: u16 = 0x002F;
const CODEPAGE: u16 = 0x0042;
const BOUNDSHEET: u16 = 0x0085;
const SST: u16 = 0x00FC;
const DATEMODE: u16 = 0x0022;
const FORMAT: u16 = 0x041E;
const XF: u16 = 0x00E0;
const CONTINUE: u16 = 0x003C;
const LABELSST: u16 = 0x00FD;
const LABEL: u16 = 0x0204;
const NUMBER: u16 = 0x0203;
const RK: u16 = 0x027E;
const MULRK: u16 = 0x00BD;
const FORMULA: u16 = 0x0006;
const STRING: u16 = 0x0207;
const BOOLERR: u16 = 0x0205;
const BIFF8: u16 = 0x0600;
const GLOBALS: u16 = 0x0005;
const WORKSHEET: u16 = 0x0010;
const MAX_COLUMNS: usize = 256;
const MAX_SHEETS: usize = 256;
/// Workbook-wide bounds: a small file can reference one long shared string from many cells.
const MAX_CELLS: usize = 2_000_000;
const MAX_TEXT_BYTES: usize = 64 * 1024 * 1024;

fn refused(cause: impl std::fmt::Display) -> CoreError {
    CoreError::invalid(format!("Arquivo .xls recusado: {cause}"))
}

fn corrupted() -> CoreError {
    refused("o arquivo está truncado ou corrompido.")
}

fn too_large() -> CoreError {
    refused("o conteúdo excede o limite de células ou de texto da importação.")
}

/// Cells and decoded text produced so far, across every sheet of the workbook.
#[derive(Default)]
struct Budget {
    cells: usize,
    text_bytes: usize,
}

impl Budget {
    fn text(&mut self, text: &str) -> Result<()> {
        self.text_bytes += text.len();
        if self.text_bytes > MAX_TEXT_BYTES { Err(too_large()) } else { Ok(()) }
    }

    fn grid(&mut self, rows: usize, columns: usize) -> Result<()> {
        self.cells = rows
            .checked_mul(columns)
            .and_then(|cells| self.cells.checked_add(cells))
            .filter(|cells| *cells <= MAX_CELLS)
            .ok_or_else(too_large)?;
        Ok(())
    }
}

pub(super) fn read(bytes: &[u8]) -> Result<Workbook> {
    if bytes.len() > MAX_WORKBOOK_BYTES {
        return Err(refused("o arquivo excede 8 MiB."));
    }
    let stream = workbook_stream(bytes)?;
    let records = records(&stream)?;
    let globals = globals(&records)?;
    let starts: BTreeMap<usize, usize> =
        records.iter().enumerate().map(|(index, record)| (record.offset, index)).collect();
    let mut budget = Budget::default();
    let sheets = globals
        .sheets
        .iter()
        .map(|(name, offset)| {
            let start = *starts
                .get(offset)
                .ok_or_else(|| refused(format!("início da aba {name} não encontrado.")))?;
            Ok(Sheet { name: name.clone(), rows: sheet(&records[start..], &globals, &mut budget)? })
        })
        .collect::<Result<Vec<_>>>()?;
    if sheets.is_empty() {
        return Err(refused("nenhuma planilha de dados encontrada."));
    }
    Ok(Workbook { sheets })
}

fn workbook_stream(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes))
        .map_err(|_| refused("não é um arquivo Excel 97–2003 (contêiner OLE2 ilegível)."))?;
    if file.is_stream("/EncryptionInfo") || file.is_stream("/EncryptedPackage") {
        return Err(refused("o arquivo está protegido por senha."));
    }
    if !file.is_stream("/Workbook") {
        return Err(if file.is_stream("/Book") {
            refused(
                "formato anterior ao Excel 97 (BIFF5 ou mais antigo); salve como Excel 97–2003 ou XLSX.",
            )
        } else {
            refused("o arquivo não contém uma pasta de trabalho do Excel.")
        });
    }
    let mut stream = Vec::new();
    file.open_stream("/Workbook")
        .and_then(|workbook| workbook.take(MAX_WORKBOOK_BYTES as u64 + 1).read_to_end(&mut stream))
        .map_err(|_| corrupted())?;
    if stream.len() > MAX_WORKBOOK_BYTES {
        return Err(corrupted());
    }
    Ok(stream)
}

struct Record<'a> {
    offset: usize,
    kind: u16,
    data: &'a [u8],
}

fn records(stream: &[u8]) -> Result<Vec<Record<'_>>> {
    let mut out = Vec::new();
    let mut offset = 0;
    while offset + 4 <= stream.len() {
        let kind = u16::from_le_bytes([stream[offset], stream[offset + 1]]);
        let len = usize::from(u16::from_le_bytes([stream[offset + 2], stream[offset + 3]]));
        let data = stream.get(offset + 4..offset + 4 + len).ok_or_else(corrupted)?;
        out.push(Record { offset, kind, data });
        offset += 4 + len;
    }
    Ok(out)
}

struct Globals {
    sheets: Vec<(String, usize)>,
    strings: Vec<String>,
    codepage: Codepage,
    formats: NumberFormats,
}

fn bof(record: Option<&Record<'_>>, expected: u16) -> Result<()> {
    let record = record.filter(|record| record.kind == BOF).ok_or_else(corrupted)?;
    let version = le16(record.data, 0)?;
    if version != BIFF8 {
        return Err(refused(
            "formato anterior ao Excel 97 (BIFF5 ou mais antigo); salve como Excel 97–2003 ou XLSX.",
        ));
    }
    if le16(record.data, 2)? != expected {
        return Err(corrupted());
    }
    Ok(())
}

fn globals(records: &[Record<'_>]) -> Result<Globals> {
    bof(records.first(), GLOBALS)?;
    let mut codepage = Codepage::Windows1252;
    let mut sheets = Vec::new();
    let mut raw_sheets = Vec::new();
    let mut strings = Vec::new();
    let mut formats = NumberFormats::default();
    let mut index = 1;
    loop {
        let record = records.get(index).ok_or_else(corrupted)?;
        match record.kind {
            EOF => break,
            FILEPASS => return Err(refused("o arquivo está protegido por senha.")),
            CODEPAGE => codepage = Codepage::from_id(le16(record.data, 0)?)?,
            BOUNDSHEET => raw_sheets.push(record),
            DATEMODE => formats.date1904 = le16(record.data, 0)? == 1,
            FORMAT => {
                let code = Segments::new(vec![record.data.get(2..).ok_or_else(corrupted)?])
                    .unicode_string(codepage)?;
                formats.add_code(le16(record.data, 0)?, &code);
            }
            XF => formats.add_style(le16(record.data, 2)?),
            SST => {
                let continues = records[index + 1..]
                    .iter()
                    .take_while(|record| record.kind == CONTINUE)
                    .map(|record| record.data);
                let parts = std::iter::once(record.data.get(8..).ok_or_else(corrupted)?)
                    .chain(continues)
                    .collect();
                let unique = le32(record.data, 4)? as usize;
                strings = shared_strings(Segments::new(parts), unique, codepage)?;
            }
            _ => {}
        }
        index += 1;
    }
    if raw_sheets.len() > MAX_SHEETS {
        return Err(too_large());
    }
    for record in raw_sheets {
        // Only worksheets carry data; chart, macro and module sheets are skipped.
        if record.data.get(5).copied().ok_or_else(corrupted)? != 0 {
            continue;
        }
        let offset = le32(record.data, 0)? as usize;
        if sheets.iter().any(|(_, other)| *other == offset) {
            return Err(corrupted());
        }
        let length = usize::from(*record.data.get(6).ok_or_else(corrupted)?);
        let mut name = Segments::new(vec![record.data.get(7..).ok_or_else(corrupted)?]);
        let high_byte = name.u8()? & 1 != 0;
        sheets.push((name.chars(length, high_byte, codepage)?, offset));
    }
    Ok(Globals { sheets, strings, codepage, formats })
}

fn shared_strings(mut sst: Segments<'_>, unique: usize, codepage: Codepage) -> Result<Vec<String>> {
    let mut strings = Vec::with_capacity(unique.min(65536));
    for _ in 0..unique {
        strings.push(sst.unicode_string(codepage)?);
    }
    Ok(strings)
}

/// Cells of one sheet substream, which starts at its BOF record.
fn sheet(
    records: &[Record<'_>],
    globals: &Globals,
    budget: &mut Budget,
) -> Result<Vec<Vec<String>>> {
    bof(records.first(), WORKSHEET)?;
    let mut cells = BTreeMap::new();
    let mut put = |at: (usize, usize), text: String| -> Result<()> {
        budget.text(&text)?;
        cells.insert(at, text);
        Ok(())
    };
    let mut pending_string = None;
    for record in &records[1..] {
        let data = record.data;
        match record.kind {
            EOF => return grid(cells, budget),
            LABELSST => {
                let text = globals.strings.get(le32(data, 6)? as usize).ok_or_else(corrupted)?;
                put(position(data)?, text.clone())?;
            }
            LABEL => {
                let text = Segments::new(vec![data.get(6..).ok_or_else(corrupted)?])
                    .unicode_string(globals.codepage)?;
                put(position(data)?, text)?;
            }
            NUMBER => {
                let text = numeric_text(&globals.formats, le16(data, 4)?, f64_at(data, 6)?)?;
                put(position(data)?, text)?;
            }
            RK => {
                let text = numeric_text(&globals.formats, le16(data, 4)?, rk(le32(data, 6)?))?;
                put(position(data)?, text)?;
            }
            MULRK => {
                let (row, first) = position(data)?;
                let count = data.len().checked_sub(6).ok_or_else(corrupted)? / 6;
                for index in 0..count {
                    // Each entry is the XF index followed by the RK value.
                    let style = le16(data, 4 + index * 6)?;
                    let value = rk(le32(data, 6 + index * 6)?);
                    put((row, first + index), numeric_text(&globals.formats, style, value)?)?;
                }
            }
            FORMULA => {
                let at = position(data)?;
                let result = data.get(6..14).ok_or_else(corrupted)?;
                if result[6..8] == [0xFF, 0xFF] {
                    match result[0] {
                        0 => pending_string = Some(at),
                        1 => put(at, boolean(result[2]))?,
                        2 => put(at, error_text(result[2]))?,
                        _ => {}
                    }
                } else {
                    let text = numeric_text(&globals.formats, le16(data, 4)?, f64_at(data, 6)?)?;
                    put(at, text)?;
                }
            }
            STRING => {
                if let Some(at) = pending_string.take() {
                    put(at, Segments::new(vec![data]).unicode_string(globals.codepage)?)?;
                }
            }
            BOOLERR => {
                let value = *data.get(6).ok_or_else(corrupted)?;
                let text = if data.get(7) == Some(&1) { error_text(value) } else { boolean(value) };
                put(position(data)?, text)?;
            }
            _ => {}
        }
    }
    Err(corrupted())
}

fn grid(cells: BTreeMap<(usize, usize), String>, budget: &mut Budget) -> Result<Vec<Vec<String>>> {
    let rows = cells.keys().map(|(row, _)| row + 1).max().unwrap_or(0);
    let columns = cells.keys().map(|(_, column)| column + 1).max().unwrap_or(0);
    if columns > MAX_COLUMNS {
        return Err(corrupted());
    }
    budget.grid(rows, columns)?;
    let mut grid = vec![vec![String::new(); columns]; rows];
    for ((row, column), text) in cells {
        grid[row][column] = text;
    }
    Ok(grid)
}

fn position(data: &[u8]) -> Result<(usize, usize)> {
    Ok((usize::from(le16(data, 0)?), usize::from(le16(data, 2)?)))
}

fn le16(data: &[u8], at: usize) -> Result<u16> {
    let bytes = data.get(at..at + 2).ok_or_else(corrupted)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn le32(data: &[u8], at: usize) -> Result<u32> {
    let bytes = data.get(at..at + 4).ok_or_else(corrupted)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn f64_at(data: &[u8], at: usize) -> Result<f64> {
    let bytes: [u8; 8] =
        data.get(at..at + 8).ok_or_else(corrupted)?.try_into().map_err(|_| corrupted())?;
    Ok(f64::from_le_bytes(bytes))
}

/// RK: a compressed number, either a 30-bit integer or the high 30 bits of an IEEE double.
fn rk(raw: u32) -> f64 {
    let value = if raw & 0x02 != 0 {
        f64::from((raw as i32) >> 2)
    } else {
        f64::from_bits(u64::from(raw & 0xFFFF_FFFC) << 32)
    };
    if raw & 0x01 != 0 { value / 100.0 } else { value }
}

/// Text of a numeric cell, which is a date when its style says so.
fn numeric_text(formats: &NumberFormats, style: u16, value: f64) -> Result<String> {
    formats.date_text(style, value).map_or_else(|| number_text(value), Ok)
}

/// Shortest round-trip decimal in pt-BR form (comma, no exponent), the same text the web gives
/// an XLSX number, so the strict import reader takes it back unchanged.
fn number_text(value: f64) -> Result<String> {
    crate::pt_br_decimal::write(value).ok_or_else(corrupted)
}

fn boolean(value: u8) -> String {
    (value != 0).to_string()
}

fn error_text(code: u8) -> String {
    match code {
        0x00 => "#NULL!",
        0x07 => "#DIV/0!",
        0x0F => "#VALUE!",
        0x17 => "#REF!",
        0x1D => "#NAME?",
        0x24 => "#NUM!",
        _ => "#N/A",
    }
    .into()
}

/// Code page of the 8-bit ("compressed") strings of the file.
#[derive(Clone, Copy)]
enum Codepage {
    Windows1252,
}

impl Codepage {
    fn from_id(id: u16) -> Result<Self> {
        match id {
            // 1200 declares UTF-16: its 8-bit strings are Latin-1, a subset of cp1252 in print.
            1252 | 1200 | 367 | 28591 => Ok(Self::Windows1252),
            other => Err(refused(format!("página de código {other} não suportada."))),
        }
    }

    fn decode(self, bytes: &[u8]) -> String {
        match self {
            Self::Windows1252 => bytes.iter().map(|&byte| windows_1252(byte)).collect(),
        }
    }
}

fn windows_1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => HIGH[usize::from(byte - 0x80)],
        other => char::from(other),
    }
}

/// Byte reader over a record and its CONTINUE records.
struct Segments<'a> {
    parts: Vec<&'a [u8]>,
    part: usize,
    at: usize,
}

impl<'a> Segments<'a> {
    fn new(parts: Vec<&'a [u8]>) -> Self {
        Self { parts, part: 0, at: 0 }
    }

    fn current(&self) -> &'a [u8] {
        self.parts.get(self.part).copied().unwrap_or_default()
    }

    fn next_part(&mut self) -> Result<()> {
        if self.part + 1 >= self.parts.len() {
            return Err(corrupted());
        }
        self.part += 1;
        self.at = 0;
        Ok(())
    }

    fn u8(&mut self) -> Result<u8> {
        while self.at >= self.current().len() {
            self.next_part()?;
        }
        let byte = self.current()[self.at];
        self.at += 1;
        Ok(byte)
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes([self.u8()?, self.u8()?]))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes([self.u8()?, self.u8()?, self.u8()?, self.u8()?]))
    }

    fn skip(&mut self, mut count: usize) -> Result<()> {
        while count > 0 {
            while self.at >= self.current().len() {
                self.next_part()?;
            }
            let step = count.min(self.current().len() - self.at);
            self.at += step;
            count -= step;
        }
        Ok(())
    }

    /// XLUnicodeRichExtendedString (also valid for XLUnicodeString: no rich or extended data).
    fn unicode_string(&mut self, codepage: Codepage) -> Result<String> {
        let length = usize::from(self.u16()?);
        let flags = self.u8()?;
        let runs = if flags & 0x08 != 0 { usize::from(self.u16()?) } else { 0 };
        let extended = if flags & 0x04 != 0 { self.u32()? as usize } else { 0 };
        let text = self.chars(length, flags & 0x01 != 0, codepage)?;
        self.skip(runs * 4 + extended)?;
        Ok(text)
    }

    /// Characters may continue in the next record, which restarts with its own width flag.
    fn chars(
        &mut self,
        mut length: usize,
        mut high_byte: bool,
        codepage: Codepage,
    ) -> Result<String> {
        let mut text = String::new();
        while length > 0 {
            if self.at >= self.current().len() {
                self.next_part()?;
                high_byte = self.u8()? & 0x01 != 0;
            }
            let width = if high_byte { 2 } else { 1 };
            let take = length.min((self.current().len() - self.at) / width);
            if take == 0 {
                return Err(corrupted());
            }
            let bytes = &self.current()[self.at..self.at + take * width];
            if high_byte {
                let units: Vec<u16> =
                    bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
                text.push_str(&String::from_utf16_lossy(&units));
            } else {
                text.push_str(&codepage.decode(bytes));
            }
            self.at += take * width;
            length -= take;
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
