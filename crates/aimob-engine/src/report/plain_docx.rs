//! Documento Word simples e determinístico das memórias de evidência: títulos, parágrafos, a
//! transcrição integral de fatos sob seus caminhos e o pacote mínimo. Compartilhado pela memória
//! de fatores e pelo laudo de cenários de renda, que precisam dos mesmos bytes para o mesmo texto.
use super::docx::{create_deterministic_zip, escape_xml};
use crate::EngineError;
use serde_json::Value;

/// Orçamento do XML do corpo; acima dele o documento é recusado em vez de truncado.
const MAX_XML_BYTES: usize = 40 * 1024 * 1024;

pub(super) fn heading(body: &mut String, text: &str) {
    body.push_str(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/><w:keepNext/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>",
        escape_xml(text)
    ));
}

pub(super) fn paragraph(body: &mut String, text: &str) {
    body.push_str(&format!(
        "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        escape_xml(text)
    ));
}

/// Every frozen fact is transcribed under its path; nothing is summarized away or recomputed.
pub(super) fn facts(body: &mut String, label: &str, value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                facts(body, &format!("{label} / {key}"), value)
            }
        }
        Value::Array(rows) => {
            if rows.is_empty() {
                paragraph(body, &format!("{label}: coleção vazia, sem inferir suficiência."));
            }
            for (index, row) in rows.iter().enumerate() {
                facts(body, &format!("{label} / {}", index + 1), row)
            }
        }
        Value::Null => paragraph(body, &format!("{label}: indisponível")),
        Value::String(text) => paragraph(body, &format!("{label}: {text}")),
        Value::Bool(flag) => {
            paragraph(body, &format!("{label}: {}", if *flag { "sim" } else { "não" }))
        }
        Value::Number(number) => paragraph(
            body,
            &format!(
                "{label}: {}",
                number.as_f64().map(decimal).unwrap_or_else(|| number.to_string())
            ),
        ),
    }
}

/// pt-BR decimal with up to eight places, or scientific notation outside the readable range.
pub(super) fn decimal(value: f64) -> String {
    if value != 0.0 && (value.abs() < 1e-8 || value.abs() >= 1e15) {
        return format!("{value:.12e}").replace('.', ",");
    }
    let text = format!("{value:.8}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    text.replace('.', ",")
}

/// Empacota o corpo num DOCX determinístico; recusa corpo acima do orçamento documental.
pub(super) fn package(body: &str, oversized: &str) -> Result<Vec<u8>, EngineError> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134"/></w:sectPr></w:body></w:document>"#
    );
    if xml.len() > MAX_XML_BYTES {
        return Err(EngineError::Domain(oversized.into()));
    }
    let types = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;
    let root = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;
    let styles = r#"<?xml version="1.0" encoding="UTF-8"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Liberation Sans" w:hAnsi="Liberation Sans"/><w:sz w:val="20"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:keepNext/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style></w:styles>"#;
    Ok(create_deterministic_zip(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", root.as_bytes()),
        ("word/document.xml", xml.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
    ]))
}
