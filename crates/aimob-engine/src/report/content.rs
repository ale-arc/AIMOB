//! Compõe o corpo do laudo em blocos a partir da montagem selada. É a única fonte do conteúdo:
//! o DOCX e o PDF renderizam estes mesmos blocos, na mesma ordem.

use super::{
    blocks::{Block, Table, paragraph},
    models::{ReportAssembly, ReportKind},
};

fn field(blocks: &mut Vec<Block>, label: &str, value: String) {
    blocks.push(Block::Field { label: label.to_string(), value, emphasis: false });
}

/// Corpo das montagens anteriores ao laudo completo por seções (sem `full_report`).
fn legacy_body(blocks: &mut Vec<Block>, assembly: &ReportAssembly) {
    field(
        blocks,
        "Método Avaliatório",
        format!("{} (Amostras: {})", assembly.method, assembly.sample_count),
    );
    if let Some(value) = assembly.raw_payload.get("adopted_value").and_then(|v| v.as_str()) {
        blocks.push(Block::Highlight(format!(
            "Valor adotado ({}): {} {}",
            assembly.raw_payload["dependent_label"].as_str().unwrap_or("Resultado"),
            value,
            assembly.raw_payload["adopted_unit"].as_str().unwrap_or("")
        )));
    } else {
        field(blocks, "Valor Unitário", format!("{} {}", assembly.currency, assembly.unit_value));
        blocks.push(Block::Field {
            label: "Valor Total Avaliado".to_string(),
            value: format!("{} {}", assembly.currency, assembly.total_value),
            emphasis: true,
        });
    }
    field(
        blocks,
        "Responsável Profissional",
        format!("{} ({})", assembly.responsible_professional, assembly.professional_registration),
    );
    field(blocks, "Data-Base", assembly.base_date.clone());

    if !assembly.statistics.is_empty() {
        blocks.push(Block::Heading("Indicadores Estatísticos".to_string()));
        let rows = assembly
            .statistics
            .iter()
            .map(|(metric, value)| {
                let label = match metric.as_str() {
                    "r_squared" => "R²",
                    "adjusted_r_squared" => "R² ajustado",
                    "f_statistic" => "Estatística F",
                    other => other,
                };
                vec![label.to_string(), value.replace('.', ",")]
            })
            .collect();
        blocks.push(Block::Table(Table { header: Vec::new(), rows, first_column_bold: true }));
    }

    if !assembly.projections.is_empty() {
        blocks.push(Block::Heading("Projeções de Valor".to_string()));
        let rows = assembly
            .projections
            .iter()
            .map(|p| {
                vec![
                    p.designation.clone(),
                    p.estimate.clone(),
                    format!("{} a {}", p.confidence_low, p.confidence_high),
                ]
            })
            .collect();
        blocks.push(Block::Table(Table {
            header: ["Designação", "Estimativa", "Intervalo"].map(String::from).to_vec(),
            rows,
            first_column_bold: false,
        }));
    }

    super::framing::render(blocks, &assembly.raw_payload);
}

/// Todo o conteúdo do laudo, na ordem de leitura.
pub fn compose(assembly: &ReportAssembly) -> Vec<Block> {
    let mut blocks = Vec::new();

    // Montagens anteriores à escolha da modalidade não declaram `report_kind`: título de antes.
    let declared = assembly.raw_payload.get("report_kind").is_some();
    let kind_label = match assembly.report_kind {
        ReportKind::Full if declared => "LAUDO DE AVALIAÇÃO COMPLETO",
        ReportKind::Full => "RELATÓRIO DE AVALIAÇÃO",
        ReportKind::Simplified => "LAUDO DE AVALIAÇÃO SIMPLIFICADO",
        ReportKind::Projection => "RELATÓRIO DE PROJEÇÃO DE VALOR",
    };
    blocks.push(Block::Title(assembly.title.clone()));
    blocks.push(Block::Subtitle(kind_label.to_string()));

    field(
        &mut blocks,
        "Código da Avaliação",
        format!("{} (Revisão {})", assembly.appraisal_code, assembly.revision),
    );
    field(&mut blocks, "Solicitante", assembly.requester.clone());
    field(&mut blocks, "Finalidade", assembly.purpose.clone());
    field(&mut blocks, "Objetivo", assembly.objective.clone());
    field(&mut blocks, "Descrição do Imóvel", assembly.property_description.clone());
    field(&mut blocks, "Diagnóstico de Mercado", assembly.market_diagnosis.clone());

    let sections = assembly.raw_payload.get("full_report").map(|report| &report["sections"]);
    match sections.filter(|sections| sections.is_array()) {
        Some(sections) => {
            super::sections::render(&mut blocks, sections, |blocks, block| match block {
                super::sections::Embedded::Framing => {
                    super::framing::render(blocks, &assembly.raw_payload)
                }
                super::sections::Embedded::Support => {
                    super::support::render(blocks, &assembly.raw_payload)
                }
            })
        }
        None => legacy_body(&mut blocks, assembly),
    }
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
            paragraph(&mut blocks, &format!("{label}: {value}"));
        }
    }
    blocks
}
