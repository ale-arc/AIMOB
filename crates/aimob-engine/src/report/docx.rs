//! Deterministic DOCX generation and OOXML/OPC validation for AIMOB.

use super::{
    chart::PNG_SIGNATURE,
    models::{ReportAssembly, ReportKind},
    sections::MediaPart,
};

pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn create_deterministic_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut sorted_entries = entries.to_vec();
    sorted_entries.sort_by(|a, b| a.0.cmp(b.0));

    let mut buffer = Vec::new();
    let mut central_directory = Vec::new();

    for (name, data) in &sorted_entries {
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;
        let data_len = data.len() as u32;
        let data_crc = crc32(data);
        let local_header_offset = buffer.len() as u32;

        // Local file header (30 bytes + name + data)
        buffer.extend_from_slice(&0x04034b50u32.to_le_bytes());
        buffer.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        buffer.extend_from_slice(&0u16.to_le_bytes()); // general flags
        buffer.extend_from_slice(&0u16.to_le_bytes()); // compression: STORE (0)
        buffer.extend_from_slice(&0u16.to_le_bytes()); // mod time (00:00:00)
        buffer.extend_from_slice(&0x0021u16.to_le_bytes()); // mod date (1980-01-01)
        buffer.extend_from_slice(&data_crc.to_le_bytes());
        buffer.extend_from_slice(&data_len.to_le_bytes()); // compressed size
        buffer.extend_from_slice(&data_len.to_le_bytes()); // uncompressed size
        buffer.extend_from_slice(&name_len.to_le_bytes());
        buffer.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        buffer.extend_from_slice(name_bytes);
        buffer.extend_from_slice(data);

        // Central directory entry (46 bytes + name)
        central_directory.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central_directory.extend_from_slice(&20u16.to_le_bytes()); // version made by: 2.0
        central_directory.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // general flags
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // compression: STORE
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central_directory.extend_from_slice(&0x0021u16.to_le_bytes()); // mod date
        central_directory.extend_from_slice(&data_crc.to_le_bytes());
        central_directory.extend_from_slice(&data_len.to_le_bytes());
        central_directory.extend_from_slice(&data_len.to_le_bytes());
        central_directory.extend_from_slice(&name_len.to_le_bytes());
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // extra field length
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // comment length
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // disk number start
        central_directory.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central_directory.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central_directory.extend_from_slice(&local_header_offset.to_le_bytes());
        central_directory.extend_from_slice(name_bytes);
    }

    let central_dir_offset = buffer.len() as u32;
    let central_dir_size = central_directory.len() as u32;
    let entry_count = sorted_entries.len() as u16;

    buffer.extend_from_slice(&central_directory);

    // End of central directory record (22 bytes)
    buffer.extend_from_slice(&0x06054b50u32.to_le_bytes());
    buffer.extend_from_slice(&0u16.to_le_bytes()); // disk number
    buffer.extend_from_slice(&0u16.to_le_bytes()); // disk start
    buffer.extend_from_slice(&entry_count.to_le_bytes());
    buffer.extend_from_slice(&entry_count.to_le_bytes());
    buffer.extend_from_slice(&central_dir_size.to_le_bytes());
    buffer.extend_from_slice(&central_dir_offset.to_le_bytes());
    buffer.extend_from_slice(&0u16.to_le_bytes()); // comment length

    buffer
}

/// Corpo das montagens anteriores ao laudo completo por seções (sem `full_report`).
fn legacy_body(body: &mut String, assembly: &ReportAssembly) {
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Método Avaliatório: </w:t></w:r><w:r><w:t>{} (Amostras: {})</w:t></w:r></w:p>"#,
        escape_xml(&assembly.method),
        assembly.sample_count
    ));
    if let Some(value) = assembly.raw_payload.get("adopted_value").and_then(|v| v.as_str()) {
        body.push_str(&format!(r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="26"/></w:rPr><w:t>Valor adotado ({}): {} {}</w:t></w:r></w:p>"#,
            escape_xml(assembly.raw_payload["dependent_label"].as_str().unwrap_or("Resultado")),escape_xml(value),escape_xml(assembly.raw_payload["adopted_unit"].as_str().unwrap_or(""))));
    } else {
        body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Valor Unitário: </w:t></w:r><w:r><w:t>{} {}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.currency),
        escape_xml(&assembly.unit_value)
    ));
        body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="26"/></w:rPr><w:t>Valor Total Avaliado: </w:t></w:r><w:r><w:rPr><w:b/><w:sz w:val="26"/></w:rPr><w:t>{} {}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.currency),
        escape_xml(&assembly.total_value)
    ));
    }
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Responsável Profissional: </w:t></w:r><w:r><w:t>{} ({})</w:t></w:r></w:p>"#,
        escape_xml(&assembly.responsible_professional),
        escape_xml(&assembly.professional_registration)
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Data-Base: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.base_date)
    ));

    if !assembly.statistics.is_empty() {
        body.push_str(r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="24"/></w:rPr><w:t>Indicadores Estatísticos</w:t></w:r></w:p>"#);
        body.push_str(r#"<w:tbl><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>"#);
        for (metric, val) in &assembly.statistics {
            body.push_str(&format!(
                r#"<w:tr><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>{}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc></w:tr>"#,
                escape_xml(match metric.as_str() {
                    "r_squared" => "R²",
                    "adjusted_r_squared" => "R² ajustado",
                    "f_statistic" => "Estatística F",
                    other => other,
                }),
                escape_xml(&val.replace('.', ","))
            ));
        }
        body.push_str(r#"</w:tbl>"#);
    }

    if !assembly.projections.is_empty() {
        body.push_str(r#"<w:p><w:r><w:rPr><w:b/><w:sz w:val="24"/></w:rPr><w:t>Projeções de Valor</w:t></w:r></w:p>"#);
        body.push_str(r#"<w:tbl><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4"/><w:left w:val="single" w:sz="4"/><w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/><w:insideH w:val="single" w:sz="4"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>"#);
        body.push_str(r#"<w:tr><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Designação</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Estimativa</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Intervalo</w:t></w:r></w:p></w:tc></w:tr>"#);
        for p in &assembly.projections {
            body.push_str(&format!(
                r#"<w:tr><w:tc><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{} a {}</w:t></w:r></w:p></w:tc></w:tr>"#,
                escape_xml(&p.designation),
                escape_xml(&p.estimate),
                escape_xml(&p.confidence_low),
                escape_xml(&p.confidence_high)
            ));
        }
        body.push_str(r#"</w:tbl>"#);
    }

    super::framing::render(body, &assembly.raw_payload);
}

pub fn render_docx(assembly: &ReportAssembly) -> Vec<u8> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:docDefaults>
    <w:rPrDefault>
      <w:rPr>
        <w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/>
        <w:sz w:val="22"/>
      </w:rPr>
    </w:rPrDefault>
  </w:docDefaults>
</w:styles>"#;

    let mut body = String::new();

    // Montagens anteriores à escolha da modalidade não declaram `report_kind`: título de antes.
    let declared = assembly.raw_payload.get("report_kind").is_some();
    let kind_label = match assembly.report_kind {
        ReportKind::Full if declared => "LAUDO DE AVALIAÇÃO COMPLETO",
        ReportKind::Full => "RELATÓRIO DE AVALIAÇÃO",
        ReportKind::Simplified => "LAUDO DE AVALIAÇÃO SIMPLIFICADO",
        ReportKind::Projection => "RELATÓRIO DE PROJEÇÃO DE VALOR",
    };

    body.push_str(&format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="32"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.title)
    ));
    body.push_str(&format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:i/><w:sz w:val="24"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        kind_label
    ));

    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Código da Avaliação: </w:t></w:r><w:r><w:t>{} (Revisão {})</w:t></w:r></w:p>"#,
        escape_xml(&assembly.appraisal_code),
        assembly.revision
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Solicitante: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.requester)
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Finalidade: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.purpose)
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Objetivo: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.objective)
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Descrição do Imóvel: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.property_description)
    ));
    body.push_str(&format!(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Diagnóstico de Mercado: </w:t></w:r><w:r><w:t>{}</w:t></w:r></w:p>"#,
        escape_xml(&assembly.market_diagnosis)
    ));
    let sections = assembly.raw_payload.get("full_report").map(|report| &report["sections"]);
    let media = match sections.filter(|sections| sections.is_array()) {
        Some(sections) => super::sections::render(&mut body, sections, |body, block| match block {
            super::sections::Embedded::Framing => {
                super::framing::render(body, &assembly.raw_payload)
            }
            super::sections::Embedded::Support => {
                super::support::render(body, &assembly.raw_payload)
            }
        }),
        None => {
            legacy_body(&mut body, assembly);
            Vec::new()
        }
    };
    for (key, label) in [
        ("limitations", "Limitações"),
        ("verification_url", "Verificação pública"),
        ("decision_hash", "SHA-256 da decisão"),
        ("result_hash", "SHA-256 do resultado"),
        // Rodapé técnico de versões (montagem 7, #778); ausente nas montagens anteriores.
        ("app_version", "Versão do AIMOB que gerou o laudo"),
        ("engine_version", "Versão do motor da execução que sustenta a decisão"),
    ] {
        if let Some(value) = assembly.raw_payload.get(key).and_then(|value| value.as_str()) {
            body.push_str(&format!(
                r#"<w:p><w:r><w:t>{}: {}</w:t></w:r></w:p>"#,
                escape_xml(label),
                escape_xml(value)
            ));
        }
    }
    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"{}>
  <w:body>
    {}
    <w:sectPr>
      <w:pgSz w:w="11906" w:h="16838"/>
      <w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/>
    </w:sectPr>
  </w:body>
</w:document>"#,
        if media.is_empty() { "" } else { DRAWING_NAMESPACES },
        body.replace("<w:t>", "<w:t xml:space=\"preserve\">")
    );
    let content_types = with_media_types(content_types, &media);
    let doc_rels = with_media_relationships(doc_rels, &media);

    let mut entries = vec![
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
        ("word/document.xml", document_xml.as_bytes()),
    ];
    entries.extend(media.iter().map(|part| (part.part_name.as_str(), part.bytes.as_slice())));

    create_deterministic_zip(&entries)
}

const DRAWING_NAMESPACES: &str = r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#;
const PNG_CONTENT_TYPE: &str = r#"<Default Extension="png" ContentType="image/png"/>"#;

/// Sem imagem o pacote fica idêntico ao das montagens anteriores.
fn with_media_types(content_types: &str, media: &[MediaPart]) -> String {
    if media.is_empty() {
        return content_types.to_string();
    }
    content_types.replacen(
        "  <Default Extension=\"xml\"",
        &format!("  {PNG_CONTENT_TYPE}\n  <Default Extension=\"xml\""),
        1,
    )
}

fn with_media_relationships(doc_rels: &str, media: &[MediaPart]) -> String {
    let relationships: String = media
        .iter()
        .map(|part| {
            format!(
                "  <Relationship Id=\"{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"{}\"/>\n",
                part.relationship_id,
                part.part_name.trim_start_matches("word/")
            )
        })
        .collect();
    doc_rels.replacen("</Relationships>", &format!("{relationships}</Relationships>"), 1)
}

pub fn validate_docx_invariants(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 22 {
        return Err("Arquivo DOCX menor que o cabeçalho mínimo ZIP.".to_string());
    }

    // Locate end of central directory (0x06054b50) in last 1024 bytes
    let start_search = if bytes.len() > 1024 { bytes.len() - 1024 } else { 0 };
    let mut eocd_pos = None;
    for i in (start_search..=(bytes.len() - 22)).rev() {
        if bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            eocd_pos = Some(i);
            break;
        }
    }

    let eocd_idx =
        eocd_pos.ok_or_else(|| "Contêiner ZIP inválido: registro EOCD ausente.".to_string())?;

    let total_entries = u16::from_le_bytes([bytes[eocd_idx + 10], bytes[eocd_idx + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        bytes[eocd_idx + 12],
        bytes[eocd_idx + 13],
        bytes[eocd_idx + 14],
        bytes[eocd_idx + 15],
    ]) as usize;
    let cd_offset = u32::from_le_bytes([
        bytes[eocd_idx + 16],
        bytes[eocd_idx + 17],
        bytes[eocd_idx + 18],
        bytes[eocd_idx + 19],
    ]) as usize;

    if cd_offset + cd_size > eocd_idx {
        return Err(
            "Tabela de diretório central corrompida ou fora dos limites do arquivo.".to_string()
        );
    }

    let mut found_content_types = false;
    let mut found_root_rels = false;
    let mut found_document = false;
    let mut media = Vec::new();

    let mut cursor = cd_offset;
    for _ in 0..total_entries {
        if cursor + 46 > cd_offset + cd_size {
            return Err("Entrada de diretório central truncada.".to_string());
        }
        if bytes[cursor..cursor + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err("Assinatura de diretório central inválida.".to_string());
        }
        let name_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[cursor + 30], bytes[cursor + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[cursor + 32], bytes[cursor + 33]]) as usize;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        if name_end > cd_offset + cd_size {
            return Err("Nome de entrada ZIP corrompido ou truncado.".to_string());
        }
        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| "Nome de arquivo na entrada ZIP não é UTF-8 válido.".to_string())?;

        // Invariant: no path traversal or external escape
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            return Err(format!("Entrada ZIP com caminho inseguro ou de escape: {name}"));
        }

        // Invariant: no macros or executable content
        let lower = name.to_lowercase();
        if lower.ends_with(".docm") || lower.contains("vbaproject") || lower.ends_with(".bin") {
            return Err(format!("Entrada ZIP proibida detectada (macro/binário): {name}"));
        }

        if let Some(file) = name.strip_prefix("word/media/") {
            media.push(file.to_string());
            validate_media_entry(bytes, cursor, name)?;
        }

        if name == "[Content_Types].xml" {
            found_content_types = true;
        } else if name == "_rels/.rels" {
            found_root_rels = true;
        } else if name == "word/document.xml" {
            found_document = true;
        }

        cursor += 46 + name_len + extra_len + comment_len;
    }

    if !found_content_types {
        return Err("Parte obrigatória ausente: [Content_Types].xml".to_string());
    }
    if !found_root_rels {
        return Err("Parte obrigatória ausente: _rels/.rels".to_string());
    }
    if !found_document {
        return Err("Parte obrigatória ausente: word/document.xml".to_string());
    }

    // Inspect content to confirm no external target modes
    let text_repr = String::from_utf8_lossy(bytes);
    if text_repr.contains("TargetMode=\"External\"") {
        return Err("Invariante OPC violado: relações externas proibidas.".to_string());
    }
    if !media.is_empty() && !text_repr.contains(PNG_CONTENT_TYPE) {
        return Err("Mídia PNG sem tipo de conteúdo declarado.".to_string());
    }
    for file in &media {
        if !text_repr.contains(&format!("Target=\"media/{file}\"")) {
            return Err(format!("Mídia sem relação no documento: {file}"));
        }
    }

    Ok(())
}

/// Parte de mídia: só PNG armazenado, com assinatura e trailer IEND íntegros.
fn validate_media_entry(bytes: &[u8], cursor: usize, name: &str) -> Result<(), String> {
    let invalid = || format!("Mídia inválida no pacote: {name}");
    if !name.to_lowercase().ends_with(".png") {
        return Err(format!("Mídia de tipo não permitido: {name}"));
    }
    let read_u16 = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let read_u32 =
        |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let method = read_u16(cursor + 10).ok_or_else(invalid)?;
    let size = read_u32(cursor + 20).ok_or_else(invalid)? as usize;
    let local = read_u32(cursor + 42).ok_or_else(invalid)? as usize;
    let name_len = read_u16(local + 26).ok_or_else(invalid)? as usize;
    let extra_len = read_u16(local + 28).ok_or_else(invalid)? as usize;
    let start = local + 30 + name_len + extra_len;
    let data = bytes.get(start..start + size).ok_or_else(invalid)?;
    if method != 0
        || size < PNG_SIGNATURE.len() + 12
        || data[..8] != PNG_SIGNATURE
        || &data[size - 8..size - 4] != b"IEND"
    {
        return Err(invalid());
    }
    Ok(())
}
