//! Report generation job dispatcher and assembly orchestration.

use std::collections::BTreeMap;

use super::models::{ReportAssembly, ReportKind, ReportProjectionItem};

use crate::EngineError;

pub fn is_safe_identifier(id: &str) -> bool {
    if id.is_empty() || id.len() > 128 {
        return false;
    }
    let mut chars = id.chars();
    let first = match chars.next() {
        Some(c) => c,
        None => return false,
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn parse_report_assembly(payload: &serde_json::Value) -> Result<ReportAssembly, EngineError> {
    let report_kind = match payload.get("report_kind").and_then(|v| v.as_str()) {
        Some("simplified") => ReportKind::Simplified,
        Some("projection") => ReportKind::Projection,
        _ => ReportKind::Full,
    };

    let report_id =
        payload.get("report_id").and_then(|v| v.as_str()).unwrap_or_default().to_string();

    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Laudo de Avaliação de Imóvel")
        .to_string();

    let requester =
        payload.get("requester").and_then(|v| v.as_str()).unwrap_or("Não informado").to_string();

    let appraisal_code =
        payload.get("appraisal_code").and_then(|v| v.as_str()).unwrap_or("AV-001").to_string();

    let revision = payload.get("revision").and_then(|v| v.as_i64()).unwrap_or(1) as i32;

    let prepared_at =
        payload.get("prepared_at").and_then(|v| v.as_str()).unwrap_or("2026-09-03").to_string();

    let purpose = payload
        .get("purpose")
        .and_then(|v| v.as_str())
        .unwrap_or("Determinação do valor de mercado")
        .to_string();

    let objective = payload
        .get("objective")
        .and_then(|v| v.as_str())
        .unwrap_or("Avaliação imobiliária")
        .to_string();

    let property_description = payload
        .get("property_description")
        .and_then(|v| v.as_str())
        .unwrap_or("Imóvel avaliando")
        .to_string();

    let market_diagnosis = payload
        .get("market_diagnosis")
        .and_then(|v| v.as_str())
        .unwrap_or("Mercado ativo")
        .to_string();

    let method = payload
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("Método Comparativo Direto de Dados de Mercado")
        .to_string();

    let sample_count = payload.get("sample_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;

    let unit_value =
        payload.get("unit_value").and_then(|v| v.as_str()).unwrap_or("0,00").to_string();

    let total_value =
        payload.get("total_value").and_then(|v| v.as_str()).unwrap_or("0,00").to_string();

    let currency = payload.get("currency").and_then(|v| v.as_str()).unwrap_or("BRL").to_string();

    let responsible_professional = payload
        .get("responsible_professional")
        .and_then(|v| v.as_str())
        .unwrap_or("Engenheiro Avaliador Responsável")
        .to_string();

    let professional_registration = payload
        .get("professional_registration")
        .and_then(|v| v.as_str())
        .unwrap_or("CREA/CAU")
        .to_string();

    let base_date =
        payload.get("base_date").and_then(|v| v.as_str()).unwrap_or("2026-09-03").to_string();

    let mut statistics = BTreeMap::new();
    if let Some(stats_obj) = payload.get("statistical_memory").and_then(|v| v.as_object()) {
        for (k, v) in stats_obj {
            statistics.insert(k.clone(), v.to_string().trim_matches('"').to_string());
        }
    }

    let mut projections = Vec::new();
    if let Some(proj_arr) = payload.get("named_projections").and_then(|v| v.as_array()) {
        for p in proj_arr {
            if let Some(p_obj) = p.as_object() {
                projections.push(ReportProjectionItem {
                    designation: p_obj
                        .get("designation")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    estimate: p_obj
                        .get("estimate")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    confidence_low: p_obj
                        .get("confidence_low")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    confidence_high: p_obj
                        .get("confidence_high")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                });
            }
        }
    }

    Ok(ReportAssembly {
        report_id,
        report_kind,
        title,
        requester,
        appraisal_code,
        revision,
        prepared_at,
        purpose,
        objective,
        property_description,
        market_diagnosis,
        method,
        sample_count,
        unit_value,
        total_value,
        currency,
        responsible_professional,
        professional_registration,
        base_date,
        statistics,
        projections,
        raw_payload: payload.clone(),
    })
}
