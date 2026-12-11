//! Synthetic XLSX fixtures written here, part by part: no real export enters the repository.
use super::read_workbook;
use aimob_engine::report::create_deterministic_zip;

const LINK: &str = "https://example.com";

/// One worksheet: the cells of `<sheetData>` and what follows it (merges, hyperlinks).
struct Page<'a> {
    name: &'a str,
    rows: String,
    after: String,
    links: Vec<(&'a str, &'a str)>,
}

impl<'a> Page<'a> {
    fn new(name: &'a str, rows: &[&str]) -> Self {
        let rows = rows
            .iter()
            .enumerate()
            .map(|(index, cells)| format!(r#"<row r="{}">{cells}</row>"#, index + 1))
            .collect();
        Self { name, rows, after: String::new(), links: Vec::new() }
    }

    fn merge(mut self, range: &str) -> Self {
        self.after
            .push_str(&format!(r#"<mergeCells count="1"><mergeCell ref="{range}"/></mergeCells>"#));
        self
    }

    /// Links every cell in `refs` to [`LINK`].
    fn linked(mut self, refs: &[&'a str]) -> Self {
        self.links = refs.iter().map(|cell| (*cell, LINK)).collect();
        self
    }
}

/// A workbook: its sheets, the 1904 date system and, when present, the styles part. Style `n`
/// (the `s` attribute) uses the `n`-th entry of `formats`, after the default style 0.
struct Book<'a> {
    pages: Vec<Page<'a>>,
    date1904: bool,
    formats: Option<Vec<&'a str>>,
}

impl<'a> Book<'a> {
    fn new(pages: Vec<Page<'a>>) -> Self {
        Self { pages, date1904: false, formats: Some(Vec::new()) }
    }

    fn formats(mut self, formats: &[&'a str]) -> Self {
        self.formats = Some(formats.to_vec());
        self
    }

    fn file(&self) -> Vec<u8> {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut types = String::new();
        let mut sheets = String::new();
        let mut relations = String::new();
        for (index, page) in self.pages.iter().enumerate() {
            let number = index + 1;
            types.push_str(&format!(r#"<Override PartName="/xl/worksheets/sheet{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#));
            sheets.push_str(&format!(
                r#"<sheet name="{}" sheetId="{number}" r:id="rId{number}"/>"#,
                page.name
            ));
            relations.push_str(&format!(r#"<Relationship Id="rId{number}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{number}.xml"/>"#));
            let mut hyperlinks = String::new();
            let mut targets = String::new();
            for (link, (cell, url)) in page.links.iter().enumerate() {
                hyperlinks.push_str(&format!(r#"<hyperlink ref="{cell}" r:id="rIdL{link}"/>"#));
                targets.push_str(&format!(r#"<Relationship Id="rIdL{link}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{url}" TargetMode="External"/>"#));
            }
            if !hyperlinks.is_empty() {
                hyperlinks = format!("<hyperlinks>{hyperlinks}</hyperlinks>");
                parts.push((
                    format!("xl/worksheets/_rels/sheet{number}.xml.rels"),
                    relationships(&targets),
                ));
            }
            parts.push((
                format!("xl/worksheets/sheet{number}.xml"),
                format!(
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheetData>{}</sheetData>{}{hyperlinks}</worksheet>"#,
                    page.rows, page.after
                ),
            ));
        }
        if let Some(formats) = &self.formats {
            types.push_str(r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#);
            relations.push_str(r#"<Relationship Id="rIdS" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
            parts.push(("xl/styles.xml".into(), styles(formats)));
        }
        parts.push((
            "[Content_Types].xml".into(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>{types}</Types>"#
            ),
        ));
        parts.push((
            "_rels/.rels".into(),
            relationships(r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>"#),
        ));
        parts.push(("xl/_rels/workbook.xml.rels".into(), relationships(&relations)));
        parts.push((
            "xl/workbook.xml".into(),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><workbookPr date1904="{}"/><sheets>{sheets}</sheets></workbook>"#,
                u8::from(self.date1904)
            ),
        ));
        let entries: Vec<(&str, &[u8])> =
            parts.iter().map(|(name, xml)| (name.as_str(), xml.as_bytes())).collect();
        create_deterministic_zip(&entries)
    }
}

fn relationships(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

/// A format given as a number is a built-in id; any other text is a custom code.
fn styles(formats: &[&str]) -> String {
    let mut custom = String::new();
    let mut xfs = String::from(r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#);
    for (index, format) in formats.iter().enumerate() {
        let id = format.parse::<u32>().unwrap_or_else(|_| {
            let id = 164 + index as u32;
            let code = format.replace('&', "&amp;").replace('"', "&quot;");
            custom.push_str(&format!(r#"<numFmt numFmtId="{id}" formatCode="{code}"/>"#));
            id
        });
        xfs.push_str(&format!(r#"<xf numFmtId="{id}" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="{}">{custom}</numFmts><fonts count="1"><font/></fonts><fills count="1"><fill/></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="{}">{xfs}</cellXfs></styleSheet>"#,
        custom.matches("<numFmt ").count(),
        formats.len() + 1
    )
}

fn text(cell: &str, value: &str) -> String {
    format!(r#"<c r="{cell}" t="inlineStr"><is><t>{value}</t></is></c>"#)
}

fn number(cell: &str, value: &str, style: usize) -> String {
    format!(r#"<c r="{cell}" s="{style}"><v>{value}</v></c>"#)
}

/// A formula with the result stored in the file; `kind` is the `t` attribute of that result.
fn formula(cell: &str, kind: &str, result: &str, style: usize) -> String {
    let kind = if kind.is_empty() { String::new() } else { format!(r#" t="{kind}""#) };
    format!(r#"<c r="{cell}" s="{style}"{kind}><f>Z1</f><v>{result}</v></c>"#)
}

fn rows(book: &Book<'_>) -> Vec<Vec<String>> {
    read_workbook(&book.file()).expect("xlsx").sheets.remove(0).rows
}

fn first_row(book: &Book<'_>) -> Vec<String> {
    rows(book).remove(0)
}

fn strings(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|cell| (*cell).to_owned()).collect()
}

#[test]
fn reads_every_sheet_from_a1_with_the_semantics_of_the_xls_reader() {
    let book = Book::new(vec![
        Page::new("Modelo", &[&text("A1", "Resumo")]),
        Page::new(
            "Dados",
            &[
                "",
                &[text("B2", "id"), text("C2", "área")].concat(),
                &[text("B3", "E-1"), number("C3", "72.5", 0)].concat(),
                &[text("B4", "E-2"), formula("C4", "e", "#DIV/0!", 0)].concat(),
            ],
        ),
    ]);
    let workbook = read_workbook(&book.file()).expect("xlsx");
    let names: Vec<&str> = workbook.sheets.iter().map(|sheet| sheet.name.as_str()).collect();
    assert_eq!(names, ["Modelo", "Dados"]);
    assert_eq!(workbook.sheets[1].rows[2], strings(&["", "E-1", "72,5"]));
    assert_eq!(workbook.sheets[1].rows[3], strings(&["", "E-2", "#DIV/0!"]));
}

#[test]
fn writes_numbers_in_pt_br_without_exponent() {
    let book = Book::new(vec![Page::new(
        "Dados",
        &[
            &[number("A1", "6500.25", 0), number("B1", "1234567.5", 0)].concat(),
            &[number("A2", "650.125", 0), number("B2", "1E+21", 0)].concat(),
            &[number("A3", "1E-7", 0), number("B3", "0", 0)].concat(),
        ],
    )]);
    assert_eq!(
        rows(&book),
        [
            strings(&["6500,25", "1234567,5"]),
            strings(&["650,125", "1000000000000000000000"]),
            strings(&["0,0000001", "0"])
        ]
    );
}

#[test]
fn keeps_link_text_with_its_url_rich_text_native_dates_and_numbers() {
    let rich = r#"<c r="B1" t="inlineStr"><is><r><t xml:space="preserve">Fonte </t></r><r><t>profissional</t></r></is></c>"#;
    let mut page = Page::new(
        "Dados",
        &[&[
            text("A1", "Anúncio original"),
            rich.into(),
            number("C1", "46296", 1),
            number("D1", "1001", 0),
        ]
        .concat()],
    );
    page.links = vec![("A1", "https://example.com/imovel/1")];
    let book = Book::new(vec![page]).formats(&["14"]);
    assert_eq!(
        first_row(&book),
        strings(&[
            "Anúncio original (https://example.com/imovel/1)",
            "Fonte profissional",
            "2026-10-01",
            "1001"
        ])
    );
}

#[test]
fn an_escaped_unit_in_the_format_is_no_date_and_keeps_the_number() {
    let formats = [r"0\ \m", r"#,##0.00\ \m\²", "0_m", "0*m", r#"0" mm""#, "[Red]0"];
    let numbers: String = (0..formats.len())
        .map(|index| number(&format!("{}1", column(index)), "0.123456789012", index + 1))
        .collect();
    let results: String = (0..formats.len())
        .map(|index| formula(&format!("{}2", column(index)), "", "72.5", index + 1))
        .collect();
    let book = Book::new(vec![Page::new("Dados", &[&numbers, &results])]).formats(&formats);
    assert_eq!(rows(&book), [vec!["0,123456789012".to_owned(); 6], vec!["72,5".to_owned(); 6]]);
}

#[test]
fn date_and_time_formats_still_read_as_dates() {
    let formats = [
        "14",
        "dd/mm/yyyy",
        "yyyy-mm-dd",
        "dd/mm/yyyy hh:mm",
        r#"[$-416]d" de "mmmm\ yyyy"#,
        "DD/MM/YYYY",
        "YYYY",
    ];
    let cells: String = (0..formats.len())
        .map(|index| number(&format!("{}1", column(index)), "46296.5625", index + 1))
        .collect();
    let book = Book::new(vec![Page::new("Dados", &[&cells])]).formats(&formats);
    assert_eq!(first_row(&book), vec!["2026-10-01".to_owned(); formats.len()]);
}

#[test]
fn a_formula_result_that_is_no_number_stays_as_is_in_a_date_cell() {
    let cells = [
        formula("A1", "str", "a", 1),
        formula("B1", "str", "45000", 1),
        formula("C1", "str", "", 1),
        formula("D1", "b", "1", 1),
        formula("E1", "e", "#N/A", 1),
    ]
    .concat();
    let book = Book::new(vec![Page::new("Dados", &[&cells])]).formats(&["dd/mm/yyyy"]);
    assert_eq!(first_row(&book), strings(&["a", "45000", "", "true", "#N/A"]));
}

#[test]
fn a_number_outside_the_excel_date_range_keeps_the_number_in_a_date_cell() {
    let cells = [
        number("A1", "1000000000000", 1),
        number("B1", "-1", 1),
        number("C1", "2958466", 1),
        number("D1", "2958465", 1),
        number("E1", "0", 1),
        formula("F1", "", "1000000000000", 1),
    ]
    .concat();
    let book = Book::new(vec![Page::new("Dados", &[&cells])]).formats(&["dd/mm/yyyy"]);
    assert_eq!(
        first_row(&book),
        strings(&["1000000000000", "-1", "2958466", "9999-12-31", "1899-12-30", "1000000000000"])
    );
}

#[test]
fn the_1904_date_system_shifts_the_epoch_and_the_range() {
    let cells =
        [number("A1", "44834", 1), number("B1", "2957003", 1), number("C1", "2957004", 1)].concat();
    let mut book = Book::new(vec![Page::new("Dados", &[&cells])]).formats(&["dd/mm/yyyy"]);
    book.date1904 = true;
    assert_eq!(first_row(&book), strings(&["2026-10-01", "9999-12-31", "2957004"]));
}

#[test]
fn a_numeric_formula_result_in_a_date_cell_is_a_date() {
    let book = Book::new(vec![Page::new("Dados", &[&formula("A1", "", "46296", 1)])])
        .formats(&["dd/mm/yyyy"]);
    assert_eq!(first_row(&book), strings(&["2026-10-01"]));
}

#[test]
fn reads_empty_zero_and_false_results_also_across_a_merged_cell() {
    let cells =
        [formula("A1", "str", "", 0), formula("B1", "", "0", 0), formula("C1", "b", "0", 0)]
            .concat();
    let book = Book::new(vec![Page::new("Dados", &[&cells]).merge("B1:B2")]);
    assert_eq!(rows(&book), [strings(&["", "0", "false"]), strings(&["", "0", ""])]);
}

#[test]
fn a_linked_number_or_date_keeps_only_its_content() {
    let cells = [
        number("A1", "72.5", 0),
        number("B1", "46296", 1),
        formula("C1", "", "1234.5", 0),
        formula("D1", "", "46296", 1),
        formula("E1", "", "0", 0),
    ]
    .concat();
    let page = Page::new("Dados", &[&cells]).linked(&["A1", "B1", "C1", "D1", "E1"]);
    let book = Book::new(vec![page]).formats(&["dd/mm/yyyy"]);
    assert_eq!(first_row(&book), strings(&["72,5", "2026-10-01", "1234,5", "2026-10-01", "0"]));
}

#[test]
fn a_linked_text_error_or_rich_text_keeps_the_url_but_an_empty_cell_does_not() {
    let rich = r#"<c r="C1" t="inlineStr"><is><r><t xml:space="preserve">Fonte </t></r><r><t>profissional</t></r></is></c>"#;
    let cells = [
        formula("A1", "str", "Anúncio", 1),
        formula("B1", "e", "#DIV/0!", 0),
        rich.into(),
        formula("D1", "str", "", 0),
        text("E1", LINK),
    ]
    .concat();
    let page = Page::new("Dados", &[&cells]).linked(&["A1", "B1", "C1", "D1", "E1"]);
    let book = Book::new(vec![page]).formats(&["dd/mm/yyyy"]);
    assert_eq!(
        first_row(&book),
        strings(&[
            &format!("Anúncio ({LINK})"),
            &format!("#DIV/0! ({LINK})"),
            &format!("Fonte profissional ({LINK})"),
            "",
            LINK
        ])
    );
}

#[test]
fn opens_an_xlsx_without_the_optional_styles_part() {
    let mut book = Book::new(vec![Page::new(
        "Dados",
        &[&[text("A1", "E-1"), number("B1", "72.5", 0)].concat()],
    )]);
    book.formats = None;
    assert_eq!(rows(&book), [strings(&["E-1", "72,5"])]);
}

#[test]
fn refuses_a_grid_beyond_the_cell_budget() {
    // One cell at the last row and column makes the grid from A1 far larger than the budget.
    let far = Book::new(vec![Page {
        name: "Dados",
        rows: format!(r#"<row r="1048576">{}</row>"#, text("XFD1048576", "x")),
        after: String::new(),
        links: Vec::new(),
    }]);
    let error = read_workbook(&far.file()).expect_err("grade grande demais").to_string();
    assert!(error.contains("limite de células"), "{error}");
}

#[test]
fn the_container_decides_the_format_and_anything_else_is_refused() {
    let error = read_workbook(b"id;area\nE-1;10").expect_err("csv").to_string();
    assert!(error.contains("Formato não suportado"), "{error}");
    let error = read_workbook(b"PK\x03\x04 cortado").expect_err("zip").to_string();
    assert!(error.contains("Arquivo XLSX recusado"), "{error}");
    let ole2 = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0];
    let error = read_workbook(&ole2).expect_err("ole2").to_string();
    assert!(error.contains("Arquivo .xls recusado"), "{error}");
    let error = read_workbook(&[b"PK\x03\x04".as_slice(), &vec![0; 8 * 1024 * 1024]].concat())
        .expect_err("grande")
        .to_string();
    assert!(error.contains("excede 8 MiB"), "{error}");
}

#[test]
fn refuses_a_package_that_declares_more_inflated_bytes_than_the_budget() {
    let mut file = Book::new(vec![Page::new("Dados", &[&text("A1", "id")])]).file();
    // The uncompressed size of the first central directory entry, 24 bytes into it.
    let entry =
        file.windows(4).position(|window| window == b"PK\x01\x02").expect("central directory");
    file[entry + 24..entry + 28].copy_from_slice(&(300u32 * 1024 * 1024).to_le_bytes());
    let error = read_workbook(&file).expect_err("pacote inflado").to_string();
    assert!(error.contains("limite de células"), "{error}");
}

/// The inflated-size check sums declared sizes; it holds only because the archive reader stops
/// a part that inflates past its declared size. A part that lies is refused, not read.
#[test]
fn a_part_larger_than_its_declared_size_is_refused_not_read() {
    let mut file = Book::new(vec![Page::new("Dados", &[&text("A1", &"x".repeat(4_096))])]).file();
    let sheet = b"xl/worksheets/sheet1.xml";
    let mut at = 0;
    let entry = loop {
        let entry = at + file[at..].windows(4).position(|w| w == b"PK\x01\x02").expect("entry");
        let name_len = usize::from(u16::from_le_bytes([file[entry + 28], file[entry + 29]]));
        if &file[entry + 46..entry + 46 + name_len] == sheet {
            break entry;
        }
        at = entry + 4;
    };
    // Both headers declare 64 bytes, so they agree; the stored data is larger than that.
    let local =
        u32::from_le_bytes(file[entry + 42..entry + 46].try_into().expect("offset")) as usize;
    file[entry + 24..entry + 28].copy_from_slice(&64u32.to_le_bytes());
    file[local + 22..local + 26].copy_from_slice(&64u32.to_le_bytes());
    let error = read_workbook(&file).expect_err("parte maior que a declarada").to_string();
    assert!(error.contains("larger than its declared uncompressed size"), "{error}");
}

#[test]
fn a_long_url_copied_into_many_linked_cells_spends_the_text_budget() {
    // 9,000 merged text cells under one 8,000-byte link would produce about 72 MB of text.
    let url = format!("https://example.com/{}", "a".repeat(7_980));
    let mut page = Page::new("Dados", &[&text("A1", "x")]).merge("A1:A9000");
    page.links = vec![("A1:A9000", url.as_str())];
    let error = read_workbook(&Book::new(vec![page]).file()).expect_err("texto").to_string();
    assert!(error.contains("limite de células"), "{error}");
}

#[test]
fn overlapping_links_spend_the_write_budget_instead_of_running_unbounded() {
    // A merge makes the grid 1,000 × 1,000; three links over all of it write 3 million cells.
    let page = Page::new("Dados", &[&text("A1", "x")]).merge("A1:ALL1000").linked(&[
        "A1:ALL1000",
        "A1:ALL1000",
        "A1:ALL1000",
    ]);
    let error = read_workbook(&Book::new(vec![page]).file()).expect_err("links").to_string();
    assert!(error.contains("limite de células"), "{error}");
}

#[test]
fn refuses_more_merged_regions_or_links_than_the_sheet_bound() {
    let merges: String =
        (1..=10_001).map(|row| format!(r#"<mergeCell ref="A{row}:B{row}"/>"#)).collect();
    let mut page = Page::new("Dados", &[&text("A1", "x")]);
    page.after = format!(r#"<mergeCells count="10001">{merges}</mergeCells>"#);
    let error = read_workbook(&Book::new(vec![page]).file()).expect_err("mesclas").to_string();
    assert!(error.contains("mescladas ou links demais"), "{error}");

    let cells: Vec<String> = (1..=10_001).map(|row| format!("A{row}")).collect();
    let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
    let page = Page::new("Dados", &[&text("A1", "x")]).linked(&refs);
    let error = read_workbook(&Book::new(vec![page]).file()).expect_err("links").to_string();
    assert!(error.contains("mescladas ou links demais"), "{error}");
}

fn column(index: usize) -> char {
    char::from(b'A' + index as u8)
}
