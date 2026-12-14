use super::layout::{Item, Layout, MAX_PAGES, Page, PageLimit, layout};
use super::*;
use crate::report::blocks::{Block, Figure, Table};
use crate::report::chart;

fn texts(page: &Page) -> Vec<(&str, bool, f32)> {
    page.items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, bold, baseline, .. } => Some((text.as_str(), *bold, *baseline)),
            _ => None,
        })
        .collect()
}

fn page_of(layout: &Layout, needle: &str) -> usize {
    layout
        .pages
        .iter()
        .position(|page| texts(page).iter().any(|(text, _, _)| text.contains(needle)))
        .unwrap_or_else(|| panic!("{needle} não aparece"))
}

fn paragraphs(count: usize) -> Vec<Block> {
    (0..count)
        .map(|index| Block::Paragraph(format!("Parágrafo de enchimento número {index} do laudo.")))
        .collect()
}

fn long_table(rows: usize) -> Table {
    Table {
        header: vec!["Coluna A".into(), "Coluna B".into()],
        rows: (0..rows)
            .map(|index| vec![format!("linha {index}"), format!("{index},00")])
            .collect(),
        first_column_bold: false,
    }
}

#[test]
fn tabela_longa_quebra_entre_paginas_e_repete_o_cabecalho() {
    let blocks = vec![Block::Table(long_table(200))];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    assert!(layout.pages.len() >= 3, "200 linhas não cabem em duas páginas");
    for (index, page) in layout.pages.iter().enumerate() {
        let texts = texts(page);
        let header = texts
            .iter()
            .find(|(text, bold, _)| *text == "Coluna A" && *bold)
            .unwrap_or_else(|| panic!("página {} sem cabeçalho", index + 1));
        let first_row = texts.iter().find(|(text, _, _)| text.starts_with("linha")).unwrap();
        assert!(header.2 < first_row.2, "o cabeçalho vem antes da primeira linha da página");
    }
    let all: Vec<&str> = layout.pages.iter().flat_map(texts).map(|(text, _, _)| text).collect();
    for index in 0..200 {
        let row = format!("linha {index}");
        assert_eq!(all.iter().filter(|text| **text == row).count(), 1, "{row}");
    }
}

#[test]
fn linha_de_tabela_mais_alta_que_a_pagina_continua_na_seguinte() {
    let tall = vec!["Item".to_string(), "palavra ".repeat(1500)];
    let blocks = vec![Block::Table(Table {
        header: vec!["Rótulo".into(), "Texto".into()],
        rows: vec![tall],
        first_column_bold: false,
    })];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    assert!(layout.pages.len() >= 2);
    for page in &layout.pages {
        assert!(texts(page).iter().any(|(text, bold, _)| *text == "Rótulo" && *bold));
    }
    let words: usize = layout
        .pages
        .iter()
        .flat_map(texts)
        .map(|(text, _, _)| text.matches("palavra").count())
        .sum();
    assert_eq!(words, 1500, "nenhuma palavra se perde na quebra da linha");
}

#[test]
fn titulo_de_secao_nunca_fica_sozinho_no_pe_da_pagina() {
    let followers = [
        Block::Paragraph("Corpo da seção".into()),
        Block::Table(long_table(3)),
        Block::Figure(Figure {
            png: chart::scatter_png(&[(1.0, 1.0)]),
            description: "Gráfico".into(),
            caption: Some("Legenda".into()),
        }),
    ];
    let first_text = ["Corpo da seção", "Coluna A", "Legenda"];
    for (follower, first) in followers.iter().zip(first_text) {
        let mut moved = false;
        for filler in 30..70 {
            let mut blocks = paragraphs(filler);
            blocks.push(Block::Heading("Seção de teste".into()));
            blocks.push(follower.clone());
            let layout = layout(&blocks, fonts::family()).expect("layout");
            let heading = page_of(&layout, "Seção de teste");
            assert_eq!(heading, page_of(&layout, first), "{filler} parágrafos antes de {first}");
            moved |= heading > page_of(&layout, &format!("número {} ", filler - 1));
        }
        assert!(moved, "algum caso levou o título para a página do bloco seguinte ({first})");
    }
}

#[test]
fn palavra_mais_larga_que_a_coluna_e_quebrada() {
    let word = "Ab".repeat(200);
    let blocks = vec![Block::Paragraph(word.clone())];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    let family = fonts::family();
    let pieces: Vec<&str> = texts(&layout.pages[0])
        .into_iter()
        .map(|(text, _, _)| text)
        .filter(|text| !text.contains(" / "))
        .collect();
    assert!(pieces.len() > 1, "a palavra ocupa mais de uma linha");
    for piece in &pieces {
        assert!(family.regular.width(piece, 11.0) <= 595.276 - 144.0 + 1e-3);
    }
    assert_eq!(pieces.concat(), word);
}

#[test]
fn rodape_mostra_pagina_sobre_total() {
    let blocks = paragraphs(200);
    let layout = layout(&blocks, fonts::family()).expect("layout");
    let total = layout.pages.len();
    assert!(total >= 3);
    for (index, page) in layout.pages.iter().enumerate() {
        let footer = texts(page).last().map(|(text, _, _)| text.to_string());
        assert_eq!(footer, Some(format!("{} / {total}", index + 1)));
    }
}

#[test]
fn quebra_de_linha_respeita_a_coluna_e_nao_perde_texto() {
    let text = "Laudo de avaliação com várias palavras ".repeat(40);
    let blocks = [Block::Paragraph(text.clone())];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    let lines: Vec<&str> = texts(&layout.pages[0]).into_iter().map(|(text, _, _)| text).collect();
    assert!(lines.len() > 5);
    let joined = lines[..lines.len() - 1].join(" ");
    assert_eq!(
        joined.split_whitespace().collect::<Vec<_>>(),
        text.split_whitespace().collect::<Vec<_>>()
    );
}

fn assembly() -> ReportAssembly {
    crate::report::parse_report_assembly(&serde_json::json!({
        "title": "Laudo de teste",
        "prepared_at": "2026-12-11T10:00:00Z",
        "full_report": {"sections": [{"title": "Memória", "blocks": [
            {"kind": "paragraph", "text": "Texto com acentuação: ação, ônus, R² e × e —."},
            {"kind": "chart", "points": [[1.0, 1.0], [2.0, 2.0]], "description": "G", "caption": "Legenda"}
        ]}]}
    }))
    .expect("montagem")
}

#[test]
fn a_mesma_montagem_da_os_mesmos_bytes_e_sai_pdf_a_2b() {
    let first = render_pdf(&assembly()).expect("pdf");
    assert_eq!(first, render_pdf(&assembly()).expect("pdf"));
    assert!(first.starts_with(b"%PDF-1.7"));
    let text = String::from_utf8_lossy(&first);
    assert!(text.contains("<pdfaid:part>2</pdfaid:part>"));
    assert!(text.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
    assert!(text.contains("2026-12-11"), "data dos metadados é a da montagem");
}

#[test]
fn outra_montagem_da_outro_identificador_de_documento() {
    // Mesmo título e mesma data: só o resto da montagem difere.
    let mut payload = assembly().raw_payload;
    payload["requester"] = serde_json::json!("Outro solicitante");
    let other = crate::report::parse_report_assembly(&payload).expect("montagem");
    let id = |bytes: &[u8]| {
        let text = String::from_utf8_lossy(bytes).into_owned();
        let start = text.find("<xmpMM:DocumentID>").expect("ID");
        let end = start + text[start..].find("</xmpMM:DocumentID>").expect("fim do ID");
        text[start..end].to_string()
    };
    let first = id(&render_pdf(&assembly()).unwrap());
    assert_eq!(first, id(&render_pdf(&assembly()).unwrap()));
    assert_ne!(first, id(&render_pdf(&other).unwrap()));
}

#[test]
fn imagem_com_interpolacao_e_recusada_na_geracao() {
    let blocks = compose(&assembly());
    let layout = layout(&blocks, fonts::family()).expect("layout");
    let metadata = metadata(&assembly()).unwrap();
    assert!(encode(&layout, &metadata, false).is_ok());
    let refused = encode(&layout, &metadata, true).expect_err("interpolação viola o PDF/A-2b");
    assert!(refused.to_string().contains("PDF/A-2b"), "{refused}");
}

#[test]
fn data_invalida_da_montagem_e_recusada() {
    for valid in [
        "2026-12-11",
        "2024-02-29",
        "2026-12-11T23:59:59-03:00",
        "2026-12-11T10:00:00Z",
        "2026-12-11T10:00:00.123456+05:30",
    ] {
        assert!(assembly_date(valid).is_ok(), "{valid}");
    }
    for invalid in [
        "",
        "11/12/2026",
        "2026-13-01",
        "2026-12-00",
        "2026-02-29",
        "2026-04-31",
        "2026-12-11T24:00:00Z",
        "2026-12-11T10:00:00",
        "2026-12-11T10:00:00+3:00",
        "2026-12-11 qualquer",
    ] {
        assert!(assembly_date(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn data_dos_metadados_leva_hora_e_fuso_da_montagem() {
    let mut payload = assembly().raw_payload;
    payload["prepared_at"] = serde_json::json!("2026-12-11T23:59:59-03:00");
    let assembly = crate::report::parse_report_assembly(&payload).expect("montagem");
    let pdf = String::from_utf8_lossy(&render_pdf(&assembly).expect("pdf")).into_owned();
    assert!(pdf.contains("2026-12-11T23:59:59-03:00"), "data do XMP com hora e fuso");
}

#[test]
fn cabecalho_que_toma_a_pagina_nao_trava_a_tabela() {
    let header = vec!["Cabeçalho ".repeat(900), "B".into()];
    let blocks = vec![Block::Table(Table {
        header,
        rows: vec![vec!["linha única".into(), "x".into()]],
        first_column_bold: false,
    })];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    let all: Vec<&str> = layout.pages.iter().flat_map(texts).map(|(text, _, _)| text).collect();
    assert!(all.contains(&"linha única"), "a linha sai mesmo sem espaço abaixo do cabeçalho");
    assert!(layout.pages.len() < 20);
}

#[test]
fn layout_para_com_erro_no_teto_de_paginas() {
    // Um laço que só abrisse páginas cresceria até tomar a memória; o teto o interrompe.
    let lines_per_page = 60;
    let blocks = vec![Block::Paragraph("x\n".repeat(MAX_PAGES * lines_per_page))];
    assert_eq!(layout(&blocks, fonts::family()).err(), Some(PageLimit));
}

#[test]
fn linhas_em_branco_tambem_passam_de_pagina() {
    let blocks = vec![Block::Paragraph("\n".repeat(200)), Block::Paragraph("depois".into())];
    let layout = layout(&blocks, fonts::family()).expect("layout");
    assert!(layout.pages.len() >= 2);
    for page in &layout.pages {
        for (_, _, baseline) in texts(page) {
            assert!(baseline <= 841.89, "nada abaixo da página");
        }
    }
    assert!(page_of(&layout, "depois") >= 1);
}
