//! Synthetic BIFF8 fixtures written here, record by record: no real export enters the repository.
use super::read as read_xls;
use std::io::{Cursor, Write};

fn record(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend((data.len() as u16).to_le_bytes());
    out.extend(data);
    out
}

fn cp1252(text: &str) -> Vec<u8> {
    text.chars()
        .map(|ch| match ch {
            '–' => 0x96,
            '€' => 0x80,
            other => u8::try_from(u32::from(other)).expect("Latin-1 fixture text"),
        })
        .collect()
}

fn bof(version: u16, kind: u16) -> Vec<u8> {
    let mut data = version.to_le_bytes().to_vec();
    data.extend(kind.to_le_bytes());
    data.extend([0; 12]);
    record(0x0809, &data)
}

fn cell(row: u16, column: u16) -> Vec<u8> {
    [row.to_le_bytes(), column.to_le_bytes(), 0u16.to_le_bytes()].concat()
}

enum Value {
    Shared(u32),
    Number(f64),
    Rk(u32),
    Label(&'static str),
    /// NUMBER, RK, MULRK or numeric FORMULA pointing at an XF other than the default one.
    Styled(u16, f64),
    StyledRk(u16, u32),
    StyledMulRk(Vec<(u16, u32)>),
    StyledFormula(u16, f64),
}

/// Row, column and value of one cell record.
type Cell = (u16, u16, Value);

struct Fixture {
    version: u16,
    globals_extra: Vec<Vec<u8>>,
    sst: Vec<Vec<u8>>,
    sheets: Vec<(&'static str, Vec<Cell>)>,
}

impl Fixture {
    fn new() -> Self {
        Self { version: 0x0600, globals_extra: Vec::new(), sst: Vec::new(), sheets: Vec::new() }
    }

    fn stream(&self) -> Vec<u8> {
        let sheets: Vec<Vec<u8>> = self
            .sheets
            .iter()
            .map(|(_, cells)| {
                let mut out = bof(self.version, 0x0010);
                for (row, column, value) in cells {
                    let mut data = cell(*row, *column);
                    let kind = match value {
                        Value::Shared(index) => {
                            data.extend(index.to_le_bytes());
                            0x00FD
                        }
                        Value::Number(number) => {
                            data.extend(number.to_le_bytes());
                            0x0203
                        }
                        Value::Rk(raw) => {
                            data.extend(raw.to_le_bytes());
                            0x027E
                        }
                        Value::Styled(xf, number) => {
                            data[4..6].copy_from_slice(&xf.to_le_bytes());
                            data.extend(number.to_le_bytes());
                            0x0203
                        }
                        Value::StyledRk(xf, raw) => {
                            data[4..6].copy_from_slice(&xf.to_le_bytes());
                            data.extend(raw.to_le_bytes());
                            0x027E
                        }
                        Value::StyledMulRk(values) => {
                            data.truncate(4);
                            for (xf, raw) in values {
                                data.extend(xf.to_le_bytes());
                                data.extend(raw.to_le_bytes());
                            }
                            data.extend((*column + values.len() as u16 - 1).to_le_bytes());
                            0x00BD
                        }
                        Value::StyledFormula(xf, number) => {
                            data[4..6].copy_from_slice(&xf.to_le_bytes());
                            data.extend(number.to_le_bytes());
                            data.extend([0; 6]);
                            0x0006
                        }
                        Value::Label(text) => {
                            let bytes = cp1252(text);
                            data.extend((bytes.len() as u16).to_le_bytes());
                            data.push(0);
                            data.extend(bytes);
                            0x0204
                        }
                    };
                    out.extend(record(kind, &data));
                }
                out.extend(record(0x000A, &[]));
                out
            })
            .collect();
        let boundsheet = |offset: u32, name: &str| {
            let mut data = offset.to_le_bytes().to_vec();
            data.extend([0, 0, name.len() as u8, 0]);
            data.extend(cp1252(name));
            record(0x0085, &data)
        };
        let mut head = bof(self.version, 0x0005);
        head.extend(record(0x0042, &1252u16.to_le_bytes()));
        for extra in &self.globals_extra {
            head.extend(extra);
        }
        let mut tail = self.sst.concat();
        tail.extend(record(0x000A, &[]));
        let names_len: usize = self.sheets.iter().map(|(name, _)| boundsheet(0, name).len()).sum();
        let mut offset = head.len() + names_len + tail.len();
        let mut globals = head;
        for ((name, _), sheet) in self.sheets.iter().zip(&sheets) {
            globals.extend(boundsheet(offset as u32, name));
            offset += sheet.len();
        }
        globals.extend(tail);
        globals.extend(sheets.concat());
        globals
    }

    fn file(&self) -> Vec<u8> {
        container("/Workbook", &self.stream())
    }
}

fn container(stream: &str, bytes: &[u8]) -> Vec<u8> {
    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).expect("cfb");
    file.create_stream(stream).expect("stream").write_all(bytes).expect("write");
    file.flush().expect("flush");
    file.into_inner().into_inner()
}

fn sst(strings: &[&str]) -> Vec<u8> {
    let mut data = (strings.len() as u32).to_le_bytes().to_vec();
    data.extend((strings.len() as u32).to_le_bytes());
    for text in strings {
        let bytes = cp1252(text);
        data.extend((bytes.len() as u16).to_le_bytes());
        data.push(0);
        data.extend(bytes);
    }
    record(0x00FC, &data)
}

fn two_sheets() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.sst = vec![sst(&["id", "Endereço", "Rua São João – nº 1", "área"])];
    fixture.sheets = vec![
        ("Modelo", vec![(0, 0, Value::Label("Avaliação"))]),
        (
            "Dados",
            vec![
                (1, 1, Value::Shared(0)),
                (1, 2, Value::Shared(1)),
                (1, 3, Value::Shared(3)),
                (4, 1, Value::Label("E-1")),
                (4, 2, Value::Shared(2)),
                (4, 3, Value::Number(72.5)),
                (5, 1, Value::Label("E-2")),
                (5, 3, Value::Rk((80 << 2) | 0x02)),
            ],
        ),
    ];
    fixture
}

#[test]
fn reads_every_sheet_with_cp1252_text_numbers_and_empty_cells() {
    let workbook = read_xls(&two_sheets().file()).expect("xls");
    let names: Vec<_> = workbook.sheets.iter().map(|sheet| sheet.name.as_str()).collect();
    assert_eq!(names, ["Modelo", "Dados"]);
    assert_eq!(workbook.sheets[0].rows, vec![vec!["Avaliação".to_string()]]);
    let data = &workbook.sheets[1].rows;
    assert_eq!(data.len(), 6);
    assert_eq!(data[0], vec!["", "", "", ""]);
    assert_eq!(data[1], vec!["", "id", "Endereço", "área"]);
    assert_eq!(data[2], vec!["", "", "", ""]);
    assert_eq!(data[4], vec!["", "E-1", "Rua São João – nº 1", "72,5"]);
    assert_eq!(data[5], vec!["", "E-2", "", "80"]);
}

#[test]
fn decodes_rk_variants() {
    assert_eq!(super::rk((7 << 2) | 0x03), 0.07);
    assert_eq!(super::rk(((-3i32) << 2) as u32 | 0x02), -3.0);
    let double = (1.5f64.to_bits() >> 32) as u32;
    assert_eq!(super::rk(double), 1.5);
}

#[test]
fn shared_string_continues_in_the_next_record_with_its_own_width() {
    let mut fixture = Fixture::new();
    let mut first = 1u32.to_le_bytes().to_vec();
    first.extend(1u32.to_le_bytes());
    first.extend(4u16.to_le_bytes());
    first.push(0);
    first.extend(cp1252("Aç"));
    let mut rest = vec![1u8];
    for unit in "ão".encode_utf16() {
        rest.extend(unit.to_le_bytes());
    }
    fixture.sst = vec![record(0x00FC, &first), record(0x003C, &rest)];
    fixture.sheets = vec![("Dados", vec![(0, 0, Value::Shared(0))])];
    let workbook = read_xls(&fixture.file()).expect("xls");
    assert_eq!(workbook.sheets[0].rows, vec![vec!["Ação".to_string()]]);
}

#[test]
fn refuses_a_small_file_that_repeats_a_long_shared_string_beyond_the_text_budget() {
    let mut fixture = Fixture::new();
    let long = "x".repeat(60_000);
    let mut data = 1u32.to_le_bytes().to_vec();
    data.extend(1u32.to_le_bytes());
    data.extend((long.len() as u16).to_le_bytes());
    data.push(0);
    data.extend(long.as_bytes());
    fixture.sst = vec![record(0x00FC, &data)];
    fixture.sheets = vec![("Dados", (0..1200).map(|row| (row, 0, Value::Shared(0))).collect())];
    let file = fixture.file();
    assert!(file.len() < 200_000);
    let error = read_xls(&file).expect_err("amplificação").to_string();
    assert!(error.contains("limite de células ou de texto"), "{error}");
}

#[test]
fn refuses_protected_truncated_and_older_files_with_the_cause() {
    let mut protected = two_sheets();
    protected.globals_extra = vec![record(0x002F, &[0, 0])];
    let error = read_xls(&protected.file()).expect_err("protected").to_string();
    assert!(error.contains("protegido por senha"), "{error}");

    let stream = two_sheets().stream();
    let truncated = container("/Workbook", &stream[..stream.len() - 7]);
    let error = read_xls(&truncated).expect_err("truncated").to_string();
    assert!(error.contains("truncado ou corrompido"), "{error}");

    let mut biff5 = two_sheets();
    biff5.version = 0x0500;
    let error = read_xls(&biff5.file()).expect_err("biff5").to_string();
    assert!(error.contains("anterior ao Excel 97"), "{error}");
    let error = read_xls(&container("/Book", &[0; 64])).expect_err("book").to_string();
    assert!(error.contains("anterior ao Excel 97"), "{error}");

    let error = read_xls(b"id;area\nE-1;10").expect_err("csv").to_string();
    assert!(error.contains("contêiner OLE2"), "{error}");
    let file = two_sheets().file();
    let error = read_xls(&file[..file.len() / 2]).expect_err("cut").to_string();
    assert!(error.starts_with("Arquivo .xls recusado"), "{error}");
}

/// XF 0 is General; XF `n` uses the `n`th format id given here.
fn styles(date1904: bool, custom: &[(u16, &str)], formats: &[u16]) -> Vec<Vec<u8>> {
    let mut records = vec![record(0x0022, &u16::from(date1904).to_le_bytes())];
    for (id, code) in custom {
        let mut data = id.to_le_bytes().to_vec();
        data.extend((code.len() as u16).to_le_bytes());
        data.push(0);
        data.extend(cp1252(code));
        records.push(record(0x041E, &data));
    }
    for format in std::iter::once(&0).chain(formats) {
        let mut data = [0u8; 20];
        data[2..4].copy_from_slice(&format.to_le_bytes());
        records.push(record(0x00E0, &data));
    }
    records
}

fn rk_integer(value: i32) -> u32 {
    (value << 2) as u32 | 0x02
}

fn first_row(fixture: &Fixture) -> Vec<String> {
    read_xls(&fixture.file()).expect("xls").sheets[0].rows[0].clone()
}

#[test]
fn date_formatted_numbers_come_out_as_iso_dates_in_every_numeric_record() {
    let mut fixture = Fixture::new();
    fixture.globals_extra = styles(false, &[(164, "dd/mm/yyyy")], &[14, 164, 22]);
    fixture.sheets = vec![(
        "Dados",
        vec![
            (0, 0, Value::Styled(1, 46296.0)),
            (0, 1, Value::StyledRk(2, rk_integer(46296))),
            (0, 2, Value::StyledMulRk(vec![(1, rk_integer(45351)), (0, rk_integer(45351))])),
            (0, 4, Value::StyledFormula(3, 46296.75)),
            (0, 5, Value::Number(46296.0)),
        ],
    )];
    assert_eq!(
        first_row(&fixture),
        ["2026-10-01", "2026-10-01", "2024-02-29", "45351", "2026-10-01", "46296"]
    );
}

#[test]
fn date1904_workbooks_shift_the_epoch() {
    let mut fixture = Fixture::new();
    fixture.globals_extra = styles(true, &[], &[14]);
    fixture.sheets = vec![("Dados", vec![(0, 0, Value::Styled(1, 44834.0))])];
    assert_eq!(first_row(&fixture), ["2026-10-01"]);
}

#[test]
fn only_date_formats_turn_numbers_into_dates() {
    let custom = [
        (164, r"#,##0.00\ \m"),
        (165, r#"0 "dias""#),
        (166, "[Red]#,##0;[$R$-416]0"),
        (167, "0_m;*h0"),
        (168, r#"[$-416]d "de" mmmm"#),
        (169, "DD/YY"),
    ];
    let mut fixture = Fixture::new();
    fixture.globals_extra = styles(false, &custom, &[164, 165, 166, 167, 4, 49, 168, 169]);
    fixture.sheets =
        vec![("Dados", (1..=8u16).map(|xf| (0, xf - 1, Value::Styled(xf, 46296.0))).collect())];
    let row = first_row(&fixture);
    assert_eq!(row[..6], ["46296"; 6]);
    assert_eq!(row[6..], ["2026-10-01"; 2]);
}

#[test]
fn a_date_format_over_a_number_that_is_no_date_keeps_the_number() {
    let mut fixture = Fixture::new();
    fixture.globals_extra = styles(false, &[], &[14]);
    fixture.sheets =
        vec![("Dados", vec![(0, 0, Value::Styled(1, -1.0)), (0, 1, Value::Styled(1, 1e12))])];
    assert_eq!(first_row(&fixture), ["-1", "1000000000000"]);
}

#[test]
fn spreadsheet_numbers_reach_the_strict_import_reader_unchanged() {
    use crate::sample_import::{
        self, ColumnMapping, ImportInput, Mapping, Mode, StateEncoding, Target,
    };
    let mut fixture = Fixture::new();
    fixture.sheets = vec![(
        "Dados",
        vec![
            (0, 0, Value::Label("id")),
            (0, 1, Value::Label("area")),
            (0, 2, Value::Label("preco")),
            (1, 0, Value::Label("E-1")),
            (1, 1, Value::Number(6500.25)),
            (1, 2, Value::Number(1_234_567.5)),
            (2, 0, Value::Label("E-2")),
            (2, 1, Value::Number(650.125)),
            (2, 2, Value::Number(1e21)),
        ],
    )];
    let rows = &read_xls(&fixture.file()).expect("xls").sheets[0].rows;
    assert_eq!(rows[1], vec!["E-1", "6500,25", "1234567,5"]);
    assert_eq!(rows[2], vec!["E-2", "650,125", "1000000000000000000000"]);
    let document: crate::domain::Document = serde_json::from_value(serde_json::json!({
        "title": "T", "purpose": "P", "objective": "O", "baseDate": "2026-12-10",
        "dependent": {"key": "preco", "label": "Preço", "unit": "R$", "representation": "quantitative"},
        "variables": [{"key": "area", "label": "Área", "unit": "m²", "representation": "quantitative"}],
        "subjects": [], "sample": [], "independentVariables": ["area"],
        "transformations": {"area": "identity"}, "dependentTransformation": "identity",
        "confidenceLevel": 0.8, "factors": null
    }))
    .expect("documento");
    let csv: Vec<String> = rows.iter().map(|row| row.join(";")).collect();
    let column =
        |column: &str, target: Target| ColumnMapping { column: column.into(), target, unit: None };
    let input = ImportInput {
        csv: csv.join("\n"),
        mapping: Mapping {
            version: sample_import::PER_COLUMN,
            id_column: String::new(),
            state_column: None,
            justification_column: None,
            state_encoding: StateEncoding::Asterisk,
            columns: vec![
                column("id", Target::Id),
                column("area", Target::Variable { key: "area".into() }),
                column("preco", Target::Variable { key: "preco".into() }),
            ],
        },
        mode: Mode::Replace,
        source: None,
    };
    let preview = sample_import::prepare(&document, &input).expect("prévia");
    let values: Vec<_> = preview
        .rows
        .iter()
        .map(|row| (row.incoming.values["area"], row.incoming.values["preco"]))
        .collect();
    assert_eq!(values, [(6500.25, 1_234_567.5), (650.125, 1e21)]);
}
