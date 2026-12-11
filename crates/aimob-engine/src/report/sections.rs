//! Transcreve as seções do laudo completo montadas pelo núcleo (NBR 14653-2:2011, 10.1 g a m).
//!
//! O núcleo decide o conteúdo, a ordem e o texto de cada ausência; aqui só se escreve OOXML.
//! Nenhuma estatística é calculada e nenhum valor é decidido neste módulo.

use super::{chart, docx::escape_xml};
use serde_json::Value;

/// Imagem embutida no pacote: caminho da parte, identificador de relação e bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaPart {
    pub part_name: String,
    pub relationship_id: String,
    pub bytes: Vec<u8>,
}

const TABLE_PROPERTIES: &str = r#"<w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>"#;

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn heading(body: &mut String, text: &str) {
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="24"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(text)
    ));
}

fn paragraph(body: &mut String, text: &str) {
    body.push_str(&format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", escape_xml(text)));
}

fn cell(text: &str, bold: bool) -> String {
    let properties = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    format!("<w:tc><w:p><w:r>{properties}<w:t>{}</w:t></w:r></w:p></w:tc>", escape_xml(text))
}

fn table(body: &mut String, block: &Value) {
    body.push_str("<w:tbl>");
    body.push_str(TABLE_PROPERTIES);
    let header = strings(&block["header"]);
    if !header.is_empty() {
        body.push_str("<w:tr>");
        header.iter().for_each(|text| body.push_str(&cell(text, true)));
        body.push_str("</w:tr>");
    }
    for row in block["rows"].as_array().into_iter().flatten() {
        body.push_str("<w:tr>");
        strings(row).iter().for_each(|text| body.push_str(&cell(text, false)));
        body.push_str("</w:tr>");
    }
    body.push_str("</w:tbl>");
}

fn drawing(relationship_id: &str, index: usize, description: &str) -> String {
    let extent = chart::SIDE_EMU;
    let description = escape_xml(description);
    format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{extent}" cy="{extent}"/><wp:docPr id="{index}" name="Gráfico {index}" descr="{description}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{index}" name="grafico{index}.png"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{relationship_id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{extent}" cy="{extent}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#
    )
}

fn chart_block(body: &mut String, block: &Value, media: &mut Vec<MediaPart>) {
    let points: Vec<(f64, f64)> = block["points"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pair| Some((pair[0].as_f64()?, pair[1].as_f64()?)))
        .collect();
    let index = media.len() + 1;
    let part = MediaPart {
        part_name: format!("word/media/grafico{index}.png"),
        relationship_id: format!("rIdGrafico{index}"),
        bytes: chart::scatter_png(&points),
    };
    let description = block["description"].as_str().unwrap_or("Gráfico");
    body.push_str(&drawing(&part.relationship_id, index, description));
    media.push(part);
    if let Some(caption) = block["caption"].as_str() {
        paragraph(body, caption);
    }
}

/// Bloco das seções cujo conteúdo vem de outra parte da montagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embedded {
    Framing,
    Support,
}

/// Escreve as seções na ordem em que o núcleo as entregou e devolve as imagens a embutir.
/// `embedded` escreve, no ponto em que o núcleo o pediu, um bloco que tem renderizador próprio
/// fora das seções: o enquadramento (`framing`) e a memória do suporte (`support`).
pub fn render(
    body: &mut String,
    sections: &Value,
    embedded: impl Fn(&mut String, Embedded),
) -> Vec<MediaPart> {
    let mut media = Vec::new();
    for section in sections.as_array().into_iter().flatten() {
        if let Some(title) = section["title"].as_str() {
            heading(body, title);
        }
        for block in section["blocks"].as_array().into_iter().flatten() {
            match block["kind"].as_str() {
                Some("paragraph") => paragraph(body, block["text"].as_str().unwrap_or_default()),
                Some("table") => table(body, block),
                Some("chart") => chart_block(body, block, &mut media),
                Some("framing") => embedded(body, Embedded::Framing),
                Some("support") => embedded(body, Embedded::Support),
                _ => {}
            }
        }
    }
    media
}
