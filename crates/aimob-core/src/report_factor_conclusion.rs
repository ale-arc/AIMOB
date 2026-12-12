//! Conclusão profissional do tratamento por fatores no laudo do caso (#47, montagem 8).
//!
//! Quando a decisão adota o IC80 qualificado de fatores, a memória de cálculo (10.1 k) traz a
//! qualificação, I, B e I∩B separados, a precisão por I, a adoção central e o enquadramento item a
//! item das Tabelas 3 e 4. A cobertura condicional vira limitação consignada. Nada é recalculado:
//! tudo vem da execução congelada que sustenta a decisão.

use crate::{
    CoreError, Result,
    adoption::{self, DecimalInterval},
    decisions::VerifiedDecision,
    factor_documentary_framing,
    models::ExecutionMethod,
    report_content::{paragraph, shown, table},
    report_text::fixed,
};
use serde_json::Value;

/// A decisão sustenta-se num IC80 de fatores (contrato próprio, não o tratamento legado).
pub fn applies(verified: &VerifiedDecision) -> bool {
    verified.frozen.execution.method == ExecutionMethod::Factors
        && verified.frozen.input.get("mean_interval_contract").is_some()
}

fn evidence(verified: &VerifiedDecision) -> Result<Value> {
    let subject = verified.decision.subject_id.to_string();
    let evidence = verified
        .frozen
        .recognized
        .factor_document_evidence(&subject)
        .map_err(|error| CoreError::invalid(error.to_string()))?;
    Ok(serde_json::json!({
        "contract": evidence.mean_interval_contract, "familyRef": evidence.family_ref,
        "meanInterval": evidence.mean_interval, "qualification": evidence.scientific_qualification,
    }))
}

/// Limitações que o laudo consigna: a cobertura condicional depois do saneamento.
pub fn limitations(verified: &VerifiedDecision) -> Result<Vec<String>> {
    if !applies(verified) {
        return Ok(Vec::new());
    }
    Ok(evidence(verified)?["qualification"]["limitations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect())
}

fn bounds(interval: Option<&DecimalInterval>) -> (String, String) {
    interval.map_or_else(
        || ("não disponível".into(), "não disponível".into()),
        |interval| (shown(&interval.low), shown(&interval.high)),
    )
}

fn state_label(state: &str) -> &str {
    match state {
        "pending" => "a comprovar pelo profissional",
        "computed_limited" => "calculado",
        "not_enquadrado" => "não enquadrado",
        "unavailable" => "indisponível",
        other => other,
    }
}

fn item_label(key: &str) -> &str {
    match key {
        "characterization" => "Caracterização do imóvel avaliando",
        "effective_data_count" => "Quantidade de dados efetivamente utilizados",
        "market_data_identification" => "Identificação dos dados de mercado",
        "adjustment_interval" => "Intervalo admissível de ajuste para o conjunto de fatores",
        other => other,
    }
}

/// Enquadramento pelo julgamento profissional que a decisão selou: os quatro itens com grau e
/// fundamento, os requisitos do grau III declarados e o grau final (#59).
fn judged_framing(review: &Value) -> Vec<Value> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let framing = &review["framing"];
    let mut rows: Vec<Vec<String>> = framing["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let professional = item["evaluation"] == "professional";
            vec![
                format!(
                    "{}. {}",
                    text(&item["id"]),
                    item_label(item["key"].as_str().unwrap_or_default())
                ),
                match (professional, item["candidate_grade"].is_string()) {
                    (true, true) => "avaliado pelo profissional",
                    (false, true) => state_label("computed_limited"),
                    (_, false) => "não atendido",
                }
                .to_owned(),
                item["candidate_grade"].as_str().unwrap_or("—").to_owned(),
                item["professional_evidence"]["justification"]
                    .as_str()
                    .unwrap_or("Calculado da execução congelada.")
                    .to_owned(),
            ]
        })
        .collect();
    rows.extend(review["additionalRequirements"].as_array().into_iter().flatten().map(
        |requirement| {
            vec![
                format!("Grau III: {}", requirement_label(&text(&requirement["key"]))),
                "declarado pelo profissional".to_owned(),
                "—".to_owned(),
                text(&requirement["justification"]),
            ]
        },
    ));
    let points = framing["points"].as_u64().unwrap_or_default();
    vec![
        paragraph(
            "Enquadramento item a item (NBR 14653-2:2011, Tabelas 3 e 4), pelo julgamento profissional selado na decisão:",
        ),
        table(vec!["Item".into(), "Situação".into(), "Grau".into(), "Fundamento".into()], rows),
        paragraph(match framing["final_grade"].as_str() {
            Some(grade) => {
                format!("Fundamentação: Grau {grade}, com {points} pontos na Tabela 3.")
            }
            None => format!("Fundamentação: sem grau, com {points} pontos na Tabela 3."),
        }),
    ]
}

fn requirement_label(key: &str) -> &str {
    match key {
        "full_report_modality" => "laudo na modalidade completa",
        "complete_address_and_source_identification" => {
            "identificação completa dos endereços e das fontes dos dados de mercado"
        }
        "adopted_value_equals_central_tendency_point_estimate" => {
            "valor final coincidente com a estimativa pontual de tendência central"
        }
        other => other,
    }
}

/// Blocos da conclusão de fatores ao fim da memória de cálculo (10.1 k).
pub fn blocks(verified: &VerifiedDecision) -> Result<Vec<Value>> {
    if !applies(verified) {
        return Ok(Vec::new());
    }
    let evidence = evidence(verified)?;
    let qualification = &evidence["qualification"];
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let mut blocks = vec![paragraph(format!(
        "Conclusão do tratamento por fatores: IC80 próprio da média dos preços homogeneizados (contrato {}, família {} {}), qualificado no escopo do estudo {} {} (selo {}).",
        text(&evidence["contract"]["version"]),
        text(&evidence["familyRef"]["familyId"]),
        text(&evidence["familyRef"]["familyVersion"]),
        text(&qualification["studyRef"]["studyId"]),
        text(&qualification["studyRef"]["studyVersion"]),
        text(&qualification["studyRef"]["studyHash"]),
    ))];
    blocks.push(paragraph(match qualification["coverage"].as_str() {
        Some("conditional") => format!(
            "Limitação: {}",
            qualification["limitations"][0].as_str().unwrap_or_default()
        ),
        _ => "Cobertura nominal de 80% sob o modelo do estudo: fatores externos e fixos, com proveniência, sem exclusões na amostra.".into(),
    }));
    let view = adoption::view(&verified.frozen, verified.decision.subject_id)?;
    let row = |label: &str, interval: Option<&DecimalInterval>, note: &str| {
        let (low, high) = bounds(interval);
        vec![label.to_owned(), low, high, note.to_owned()]
    };
    blocks.push(table(
        vec![
            "Objeto".into(),
            format!("Limite inferior ({})", view.unit),
            format!("Limite superior ({})", view.unit),
            "Observação".into(),
        ],
        vec![
            row(
                "Intervalo de confiança de 80% da média (I)",
                view.confidence_interval.as_ref(),
                "base da precisão",
            ),
            row(
                "Campo de arbítrio do perfil (B)",
                view.arbitration_interval.as_ref(),
                "campo de 8.2.1.5; não é intervalo de confiança",
            ),
            row(
                "Intervalo admissível (I∩B)",
                view.admissible_value_interval.market_value.as_ref(),
                "não herda a cobertura de 80%",
            ),
        ],
    ));
    let mean = &evidence["meanInterval"];
    let width = mean["originalRelativeWidthPercent"]["value"].as_f64();
    blocks.push(paragraph(format!(
        "Precisão (NBR 14653-2:2011, Tabela 5): {}, pela amplitude de I ({} da estimativa central); a interseção I∩B não melhora a precisão.",
        match mean["precision"]["qualifiedGrade"].as_str() {
            Some("not_enquadrado") | None => "não enquadrada".to_owned(),
            Some(grade) => format!("Grau {grade}"),
        },
        width.map_or_else(|| "não disponível".to_owned(), |w| format!("{} %", fixed(w, 2))),
    )));
    blocks.push(paragraph(format!(
        "Adoção central pontual: o valor adotado é a estimativa central C = {} {}, sem intervalo resultante. Preço, intervalo de predição e arbitramento não são suportados pelo IC80 da média.",
        shown(&view.point_estimate),
        view.unit
    )));
    let review = &verified.decision.document["framingReview"]["document"];
    if review.is_object() {
        blocks.extend(judged_framing(review));
        return Ok(blocks);
    }
    let framing = factor_documentary_framing::project(&verified.frozen)?;
    let mut rows: Vec<Vec<String>> = framing["table3"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            vec![
                format!(
                    "{}. {}",
                    text(&item["id"]),
                    item_label(item["key"].as_str().unwrap_or_default())
                ),
                state_label(item["state"].as_str().unwrap_or_default()).to_owned(),
                item["candidateGrade"].as_str().unwrap_or("—").to_owned(),
                item["reasons"][0].as_str().unwrap_or_default().to_owned(),
            ]
        })
        .collect();
    rows.extend(framing["table4"]["gradeIIIRequirements"].as_array().into_iter().flatten().map(
        |requirement| {
            vec![
                format!("Grau III: {}", text(&requirement["key"])),
                state_label(requirement["state"].as_str().unwrap_or_default()).to_owned(),
                "—".to_owned(),
                text(&requirement["reason"]),
            ]
        },
    ));
    blocks.push(paragraph(
        "Enquadramento item a item (NBR 14653-2:2011, Tabelas 3 e 4), lido da execução congelada:",
    ));
    blocks.push(table(
        vec!["Item".into(), "Situação".into(), "Grau".into(), "Fundamento".into()],
        rows,
    ));
    Ok(blocks)
}
