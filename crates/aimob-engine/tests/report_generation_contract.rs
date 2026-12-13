use aimob_engine::{is_safe_identifier, render_docx, validate_docx_invariants};
#[test]
fn safe_identifier_validation() {
    assert!(is_safe_identifier("org_123"));
    assert!(is_safe_identifier("job-456"));
    assert!(is_safe_identifier("valid-ID_007"));

    assert!(!is_safe_identifier(""));
    assert!(!is_safe_identifier("-starts-with-hyphen"));
    assert!(!is_safe_identifier("../traversal"));
    assert!(!is_safe_identifier("has/slash"));
    assert!(!is_safe_identifier("has spaces"));
}

#[test]
fn docx_deterministic_generation_and_opc_invariants() {
    let assembly = aimob_engine::parse_report_assembly(&serde_json::json!({
        "report_id": "rep-001",
        "title": "Laudo Pericial de Imóvel Residencial",
        "requester": "Vara Cível de Exemplo",
        "appraisal_code": "AV-2026-001",
        "revision": 1,
        "prepared_at": "2026-09-03",
        "purpose": "Liquidação",
        "objective": "Valor de Mercado",
        "property_description": "Apartamento 101, Rua das Flores",
        "market_diagnosis": "Mercado aquecido e com liquidez normal",
        "method": "Método Comparativo Direto de Dados de Mercado",
        "sample_count": 25,
        "unit_value": "8.500,00",
        "total_value": "850.000,00",
        "currency": "BRL",
        "responsible_professional": "Engenheiro Alexandre",
        "professional_registration": "CREA 123456/D",
        "base_date": "2026-09-01",
        "statistical_memory": {
            "r_squared": "0.8950",
            "f_stat": "45.2"
        }
    }))
    .expect("Assembly parse should succeed");

    let docx1 = render_docx(&assembly);
    let docx2 = render_docx(&assembly);

    // Byte-deterministic generation
    assert_eq!(docx1, docx2, "DOCX deve ser byte-determinístico para a mesma montagem");

    // OPC / OOXML invariant validation
    assert!(validate_docx_invariants(&docx1).is_ok());

    // Fails on truncated/invalid ZIP
    assert!(validate_docx_invariants(&docx1[..100]).is_err());
}

#[test]
fn docx_invariants_reject_malicious_structures() {
    let valid_entries = [
        ("[Content_Types].xml", b"<Types/>".as_slice()),
        ("_rels/.rels", b"<Relationships/>".as_slice()),
        ("word/document.xml", b"<w:document/>".as_slice()),
    ];

    let valid_zip = aimob_engine::create_deterministic_zip(&valid_entries);
    assert!(validate_docx_invariants(&valid_zip).is_ok());

    // Path traversal attempt in entry
    let malicious_traversal = [
        ("[Content_Types].xml", b"<Types/>".as_slice()),
        ("_rels/.rels", b"<Relationships/>".as_slice()),
        ("word/document.xml", b"<w:document/>".as_slice()),
        ("../evil.sh", b"echo pwned".as_slice()),
    ];
    let zip_traversal = aimob_engine::create_deterministic_zip(&malicious_traversal);
    assert!(validate_docx_invariants(&zip_traversal).is_err());

    // Macro/executable payload
    let malicious_macro = [
        ("[Content_Types].xml", b"<Types/>".as_slice()),
        ("_rels/.rels", b"<Relationships/>".as_slice()),
        ("word/document.xml", b"<w:document/>".as_slice()),
        ("word/vbaProject.bin", b"\x00\x01".as_slice()),
    ];
    let zip_macro = aimob_engine::create_deterministic_zip(&malicious_macro);
    assert!(validate_docx_invariants(&zip_macro).is_err());

    // External target mode
    let malicious_external = [
        ("[Content_Types].xml", b"<Types/>".as_slice()),
        ("_rels/.rels", b"<Relationships><Relationship TargetMode=\"External\" Target=\"http://evil.com\"/></Relationships>".as_slice()),
        ("word/document.xml", b"<w:document/>".as_slice()),
    ];
    let zip_external = aimob_engine::create_deterministic_zip(&malicious_external);
    assert!(validate_docx_invariants(&zip_external).is_err());
}

fn full_report_assembly() -> aimob_engine::ReportAssembly {
    aimob_engine::parse_report_assembly(&serde_json::json!({
        "title": "Laudo completo",
        "full_report": {"sections": [
            {"title": "Método e procedimento (NBR 14653-2:2011, 10.1 g)", "blocks": [
                {"kind": "paragraph", "text": "Método: comparativo <direto>."}
            ]},
            {"title": "Especificação da avaliação", "blocks": [{"kind": "framing"}]},
            {"title": "Memória", "blocks": [
                {"kind": "table", "header": ["Variável", "Coeficiente"], "rows": [["Área", "29,99"]]},
                {"kind": "chart", "points": [[100.0, 101.0], [120.0, 119.0]],
                 "description": "Observados × estimados", "caption": "Legenda do gráfico."}
            ]}
        ]}
    }))
    .expect("assembly")
}

#[test]
fn secoes_do_laudo_completo_embutem_grafico_png_deterministico() {
    let assembly = full_report_assembly();
    let docx = render_docx(&assembly);
    assert_eq!(docx, render_docx(&assembly));
    assert!(validate_docx_invariants(&docx).is_ok());
    let text = String::from_utf8_lossy(&docx);
    let method = text.find("Método e procedimento").expect("seção g");
    let framing = text.find("Enquadramento, precisão e julgamento profissional").expect("h");
    let chart = text.find("r:embed=\"rIdGrafico1\"").expect("gráfico");
    assert!(method < framing && framing < chart);
    assert!(text.contains("comparativo &lt;direto&gt;."));
    assert!(text.contains("Target=\"media/grafico1.png\""));
    assert!(text.contains("<Default Extension=\"png\" ContentType=\"image/png\"/>"));
    assert!(text.contains("Legenda do gráfico."));
    assert!(!text.contains("Valor Total Avaliado"));
}

/// Sem espaços: a quebra de linha do PDF troca espaço por fim de linha, e a palavra mais larga
/// que a coluna é partida sem hífen.
fn compact(text: &str) -> String {
    text.chars().filter(|character| !character.is_whitespace()).collect()
}

#[test]
fn pdf_da_mesma_montagem_e_identico_byte_a_byte() {
    let assembly = full_report_assembly();
    let pdf = aimob_engine::render_pdf(&assembly).expect("pdf");
    assert_eq!(pdf, aimob_engine::render_pdf(&assembly).expect("pdf"));
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(String::from_utf8_lossy(&pdf).contains("<pdfaid:part>2</pdfaid:part>"));
}

#[test]
fn pdf_do_laudo_completo_traz_todo_o_texto_da_montagem_na_ordem() {
    let assembly = full_report_assembly();
    let pages = super::pdf_text::extract_pages(&aimob_engine::render_pdf(&assembly).expect("pdf"));
    let extracted = compact(&pages.concat());
    let mut cursor = 0;
    for block in aimob_engine::report::content::compose(&assembly) {
        for text in block.texts() {
            let wanted = compact(&text);
            let found = extracted[cursor..]
                .find(&wanted)
                .unwrap_or_else(|| panic!("ausente ou fora de ordem no PDF: {text}"));
            cursor += found + wanted.len();
        }
    }
    let total = pages.len();
    for (index, page) in pages.iter().enumerate() {
        assert!(page.trim_end().ends_with(&format!("{} / {total}", index + 1)));
    }
}

#[test]
fn invariantes_recusam_midia_que_nao_e_png_integro() {
    let content_types = b"<Types><Default Extension=\"png\" ContentType=\"image/png\"/></Types>";
    let rels = b"<Relationships><Relationship Target=\"media/a.png\"/></Relationships>";
    let parts = |name: &'static str, media: &'static [u8]| {
        aimob_engine::create_deterministic_zip(&[
            ("[Content_Types].xml", content_types.as_slice()),
            ("_rels/.rels", b"<Relationships/>".as_slice()),
            ("word/_rels/document.xml.rels", rels.as_slice()),
            ("word/document.xml", b"<w:document/>".as_slice()),
            (name, media),
        ])
    };
    let png = aimob_engine::report::chart::scatter_png(&[(1.0, 1.0)]);
    let valid = aimob_engine::create_deterministic_zip(&[
        ("[Content_Types].xml", content_types.as_slice()),
        ("_rels/.rels", b"<Relationships/>".as_slice()),
        ("word/_rels/document.xml.rels", rels.as_slice()),
        ("word/document.xml", b"<w:document/>".as_slice()),
        ("word/media/a.png", png.as_slice()),
    ]);
    assert!(validate_docx_invariants(&valid).is_ok());
    assert!(
        validate_docx_invariants(&parts("word/media/a.png", b"not a png at all......")).is_err()
    );
    assert!(validate_docx_invariants(&parts("word/media/a.svg", b"<svg/>")).is_err());
    assert!(validate_docx_invariants(&parts("word/media/b.png", b"x")).is_err());
}
